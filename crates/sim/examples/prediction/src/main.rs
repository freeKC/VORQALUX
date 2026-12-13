//! Campagne de PRÉDICTION du premier transfert physique : tout résultat de ce programme est une
//! SIMULATION (canal optique synthétique `vq-sim`), jamais une mesure physique.
//!
//! Chaîne exécutée, identique à `vorqalux-lab sim` mais paramétrée pour les écrans et la caméra
//! réellement disponibles : `TxSession` (fichier réel) → `Broadcaster` (tenues calculées comme
//! l'émetteur Windows : `round(fréquence / cible)`) → `Modulator` placé à l'échelle entière sur
//! l'écran (3200×2000 ou 1920×1080, fréquence non entière acceptée) → `vq-sim` (réponse des
//! pixels, rolling shutter, exposition intégrée, homographie, flou, bruit, pertes) →
//! `Demodulator` (configuration de l'application Android) → [`RxDriver`] (récepteur persistant,
//! mode `transfer`).
//!
//! En plus des compteurs usuels, chaque capture est confrontée à la vérité terrain :
//! - **pureté temporelle** de chaque tuile pour chaque voie : sur les lignes capteur couvertes par
//!   la tuile, part minimale de l'exposition occupée par un seul état de la voie (1 = la tuile a
//!   vu un seul état ; 0,5 = deux états à parts égales). Calculée à partir des poids temporels
//!   exacts du simulateur (`Channel::row_weights` : exposition, rolling shutter, réponse des
//!   pixels, rafraîchissements manqués) ;
//! - **paquets distincts** : chaque paquet validé (RS + CRC) est rapproché du mot réellement
//!   émis dans cette tuile et cette voie (lot de 18 paquets d'une mise à jour de voie). Un paquet
//!   validé qui ne correspond à aucun mot émis est compté comme erreur non détectée.
//!
//! Usage : `vq-prediction key=value ...` ; une ligne JSON par exécution sur la sortie standard.
//! Clés : voir [`Cfg::parse`].

// Le rapport JSON d'une exécution dépasse la profondeur par défaut de la macro `json!`.
#![recursion_limit = "256"]

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use serde_json::json;
use vorqalux_cli::common::hex;
use vorqalux_cli::rxdrive::RxDriver;
use vq_phy::demod::{CaptureStatus, DemodConfig, Demodulator};
use vq_phy::frame::{FrameMeta, FrameTimestamp, SourceKind, TimestampOrigin};
use vq_phy::profile::{CANVAS_H, CANVAS_W, SUB, TILE_COLS, TILE_COUNT, TILE_ORIGIN, TILE_SIZE};
use vq_phy::{FrameState, Lane, Modulator, ScreenLayout};
use vq_rx::Limits;
use vq_sched::{BroadcastConfig, Broadcaster, LaneSet, TxSession};
use vq_sim::{
    Cfa, ChannelParams, GilbertElliott, Geometry, Homography, IspParams, LinearImage, LumaFrame,
    MotionParams, PhotositeSampling, PwmParams, ScreenSource, ScreenView, Simulator,
    SubpixelLayout, SubpixelOrder, TransferCurve,
};

type AnyError = Box<dyn std::error::Error + Send + Sync>;

/// Fond extérieur au canvas (gris neutre en lumière linéaire), comme l'émetteur.
const BACKGROUND: f32 = 0.5;
/// Index « aucun état » (présentation antérieure au début ou voie inactive).
const NONE: u64 = u64::MAX;
/// Bornes des classes de pureté temporelle (voir l'en-tête).
const PURITY_EDGES: [f64; 4] = [0.98, 0.9, 0.75, 0.5];
/// Mises à jour gardées par voie pour rapprocher les paquets validés des mots émis.
const KEEP_UPDATES: usize = 160;
/// Présentations récentes gardées (images rendues).
const KEEP_PRESENTATIONS: usize = 48;

#[derive(Clone, Debug)]
struct Cfg {
    tag: String,
    screen: String,
    res: (u32, u32),
    fps: f64,
    occ: f64,
    sigma: f64,
    noise: String,
    expo: f64,
    readout: Option<f64>,
    lanes: String,
    cadence: String,
    seconds: f64,
    seed: u64,
    vx: f64,
    vy: f64,
    structured: bool,
    pwm_hz: f64,
    scale: Option<u32>,
    resp: f64,
    mode: String,
    max_seconds: f64,
    gamma: f64,
    black: f64,
    peak: f64,
    rot: f64,
    yaw: f64,
    pitch: f64,
    loss: Option<f64>,
    work: PathBuf,
    file_bytes: u64,
}

impl Cfg {
    /// Clés `key=value` :
    /// - `screen=A|B` : A = 3200×2000 à 120 Hz, B = 1920×1080 à 74,973 Hz ;
    /// - `res=1080|2160` (capteur 1920×1080 ou 3840×2160), `fps=30|60` ;
    /// - `occ` : fraction de la LARGEUR de l'image caméra occupée par l'écran entier (vue de face) ;
    /// - `sigma` : écart-type de la PSF en pixels caméra ;
    /// - `noise=low|typ|high` : bruit de référence à 1/120 s, couplé à l'exposition ;
    /// - `expo` (s), `readout` (s, défaut selon le mode) ;
    /// - `lanes=b|bhvd|…`, `cadence=normal|slow`, `seconds` (mode rates), `seed` ;
    /// - `vx`, `vy` : bougé (px caméra/s) ; `structured=1` : sous-pixels + Bayer + ISP ;
    ///   `pwm` : fréquence PWM (Hz, 0 = aucune) ; `scale` : échelle imposée ; `resp` : temps de
    ///   réponse des pixels (s) ; `gamma`, `black`, `peak` : courbe du panneau ;
    /// - `rot`, `yaw`, `pitch` (degrés) ; `loss` : pertes d'images indépendantes ;
    /// - `mode=rates|transfer`, `max_seconds`, `work` (répertoire de travail), `file_bytes`.
    fn parse(args: &[String]) -> Result<Cfg, AnyError> {
        let mut c = Cfg {
            tag: String::new(),
            screen: "A".into(),
            res: (1920, 1080),
            fps: 30.0,
            occ: 0.7,
            sigma: 1.0,
            noise: "typ".into(),
            expo: 1.0 / 120.0,
            readout: None,
            lanes: "bhvd".into(),
            cadence: "normal".into(),
            seconds: 5.0,
            seed: 1,
            vx: 0.0,
            vy: 0.0,
            structured: false,
            pwm_hz: 0.0,
            scale: None,
            resp: 0.003,
            mode: "rates".into(),
            max_seconds: 1200.0,
            gamma: 2.2,
            black: 0.004,
            peak: 0.85,
            rot: 2.0,
            yaw: 6.0,
            pitch: -4.0,
            loss: None,
            work: PathBuf::from("work"),
            file_bytes: 1_048_576,
        };
        for a in args {
            let (k, v) = a
                .split_once('=')
                .ok_or_else(|| format!("argument « {a} » : key=value attendu"))?;
            let f = || -> Result<f64, AnyError> { Ok(v.parse::<f64>()?) };
            match k {
                "tag" => c.tag = v.into(),
                "screen" => c.screen = v.to_ascii_uppercase(),
                "res" => {
                    c.res = match v {
                        "1080" => (1920, 1080),
                        "2160" => (3840, 2160),
                        "720" => (1280, 720),
                        _ => return Err(format!("res={v} inconnue").into()),
                    }
                }
                "fps" => c.fps = f()?,
                "occ" => c.occ = f()?,
                "sigma" => c.sigma = f()?,
                "noise" => c.noise = v.into(),
                "expo" => c.expo = f()?,
                "readout" => c.readout = Some(f()?),
                "lanes" => c.lanes = v.to_ascii_lowercase(),
                "cadence" => c.cadence = v.into(),
                "seconds" => c.seconds = f()?,
                "seed" => c.seed = v.parse()?,
                "vx" => c.vx = f()?,
                "vy" => c.vy = f()?,
                "structured" => c.structured = v == "1",
                "pwm" => c.pwm_hz = f()?,
                "scale" => c.scale = Some(v.parse()?),
                "resp" => c.resp = f()?,
                "mode" => c.mode = v.into(),
                "max_seconds" => c.max_seconds = f()?,
                "gamma" => c.gamma = f()?,
                "black" => c.black = f()?,
                "peak" => c.peak = f()?,
                "rot" => c.rot = f()?,
                "yaw" => c.yaw = f()?,
                "pitch" => c.pitch = f()?,
                "loss" => c.loss = Some(f()?),
                "work" => c.work = PathBuf::from(v),
                "file_bytes" => c.file_bytes = v.parse()?,
                _ => return Err(format!("clé « {k} » inconnue").into()),
            }
        }
        Ok(c)
    }

    /// (largeur, hauteur, fréquence) de l'écran.
    fn screen_def(&self) -> Result<(u32, u32, f64), AnyError> {
        match self.screen.as_str() {
            "A" => Ok((3200, 2000, 120.0)),
            "B" => Ok((1920, 1080, 74.973)),
            s => Err(format!("écran {s} inconnu (A, B)").into()),
        }
    }

    /// Tenues (B, détails) comme `apps/desktop/src/cadence.rs` : arrondi de fréquence / cible.
    fn holds(&self, refresh: f64) -> Result<(u32, u32), AnyError> {
        let (tb, td) = match self.cadence.as_str() {
            "normal" => (10.0, 20.0),
            "slow" => (5.0, 10.0),
            c => return Err(format!("cadence {c} inconnue").into()),
        };
        let hold = |t: f64| ((refresh / t).round() as u32).max(1);
        Ok((hold(tb), hold(td)))
    }

    fn lane_set(&self) -> Result<LaneSet, AnyError> {
        let mut v = Vec::new();
        for ch in self.lanes.chars() {
            v.push(match ch {
                'b' => Lane::B,
                'h' => Lane::H,
                'v' => Lane::V,
                'd' => Lane::D,
                _ => return Err(format!("voie « {ch} » inconnue").into()),
            });
        }
        Ok(LaneSet::from_lanes(&v))
    }

    /// Rolling shutter par défaut (HYPOTHÈSE, non mesurée sur le S24+) : 20 ms en 1080p30,
    /// 28 ms en 2160p30, 12 ms en 1080p60.
    fn readout_s(&self) -> f64 {
        self.readout.unwrap_or(if self.res.1 >= 2160 {
            0.028
        } else if self.fps > 45.0 {
            0.012
        } else {
            0.020
        })
    }

    /// Bruit couplé à l'exposition (HYPOTHÈSE de modèle) : à luminance d'écran fixe, le nombre
    /// d'électrons est proportionnel au temps d'exposition et l'AE compense par le gain. En unités
    /// normalisées : puits effectif ∝ exposition, bruit de lecture ∝ 1 / exposition. Référence
    /// à 1/120 s : low (20 000 e-, 0,001), typ (6000 e-, 0,002 = préréglage typical), high
    /// (1500 e-, 0,006).
    fn noise(&self) -> Result<(f64, f64), AnyError> {
        let (fw, rn) = match self.noise.as_str() {
            "low" => (20_000.0, 0.001),
            "typ" => (6000.0, 0.002),
            "high" => (1500.0, 0.006),
            "none" => return Ok((0.0, 0.0)),
            n => return Err(format!("bruit {n} inconnu").into()),
        };
        let k = self.expo * 120.0;
        Ok(((fw * k).max(1.0), (rn / k).min(1.0)))
    }
}

fn frac(x: f64) -> f64 {
    x - x.floor()
}

/// Paramètres du canal pour la configuration.
fn build_params(c: &Cfg, sw: u32, sh: u32, refresh: f64) -> Result<(ChannelParams, f64), AnyError> {
    let mut p = ChannelParams::typical_phone();
    p.seed = c.seed;
    let (w, h) = c.res;
    p.display.refresh_hz = refresh;
    p.display.phase_s = frac(c.seed as f64 * 0.618_033_988_7) / refresh;
    p.display.response_time_s = c.resp;
    p.display.panel_curve = TransferCurve::Gamma { gamma: c.gamma };
    p.display.peak = c.peak;
    p.display.black = c.black;
    // Pixels caméra par pixel écran visés (vue de face) puis occupation au sens de ScreenView.
    let s_target = c.occ * w as f64 / sw as f64;
    let occupancy = s_target / (w as f64 / sw as f64).min(h as f64 / sh as f64);
    let k = w as f64 / 1920.0;
    p.geometry = Geometry::ScreenView(ScreenView {
        occupancy,
        rotation_deg: c.rot,
        yaw_deg: c.yaw,
        pitch_deg: c.pitch,
        offset_x_px: 12.0 * k,
        offset_y_px: -8.0 * k,
        hfov_deg: 70.0,
    });
    p.optics.psf_sigma_px = c.sigma;
    p.sensor.width = w;
    p.sensor.height = h;
    p.sensor.exposure_s = c.expo;
    p.sensor.readout_s = c.readout_s();
    let (fw, rn) = c.noise()?;
    p.sensor.full_well_e = fw;
    p.sensor.read_noise = rn;
    p.clock.fps = c.fps;
    p.clock.phase_s = 0.25 + frac(c.seed as f64 * 0.414_213_562_4) / c.fps;
    if let Some(l) = c.loss {
        p.clock.loss = GilbertElliott {
            p_good_to_bad: 0.0,
            p_bad_to_good: 1.0,
            loss_good: l,
            loss_bad: l,
        };
    }
    if c.structured {
        p.display.subpixels = Some(SubpixelLayout {
            order: SubpixelOrder::Rgb,
            fill_x: 0.85,
            fill_y: 0.82,
        });
        p.sensor.photosites = Some(PhotositeSampling {
            cfa: Cfa::BayerRggb,
            aperture: 0.95,
        });
        p.sensor.isp = Some(IspParams {
            denoise_sigma_px: 0.6,
            sharpen_amount: 0.8,
            sharpen_sigma_px: 1.2,
        });
    }
    if c.pwm_hz > 0.0 {
        p.display.pwm = Some(PwmParams {
            freq_hz: c.pwm_hz,
            duty: 0.6,
            depth: 0.5,
            phase_s: 0.0013,
        });
    }
    if c.vx != 0.0 || c.vy != 0.0 {
        p.motion = Some(MotionParams {
            vx_px_s: c.vx,
            vy_px_s: c.vy,
        });
    }
    p.validate()?;
    Ok((p, s_target))
}

/// Modulateur + placement entier centré.
struct Renderer {
    modulator: Modulator,
    layout: ScreenLayout,
}

impl Renderer {
    fn linear(&mut self, state: &FrameState) -> Result<LinearImage, AnyError> {
        let canvas = self.modulator.render(state);
        let l = &self.layout;
        let (sw, sh) = (l.screen_w as usize, l.screen_h as usize);
        let (cw, ch) = (canvas.width() as usize, canvas.height() as usize);
        let (ox, oy, s) = (l.offset_x as usize, l.offset_y as usize, l.scale as usize);
        let mut data = vec![BACKGROUND; sw * sh];
        for cy in 0..ch {
            let Some(src) = canvas.row(cy as u32) else {
                continue;
            };
            let row_start = (oy + cy * s) * sw;
            {
                let first = &mut data[row_start..row_start + sw];
                for (cx, &v) in src.iter().enumerate().take(cw) {
                    let x0 = ox + cx * s;
                    first[x0..x0 + s].fill(v);
                }
            }
            for k in 1..s {
                data.copy_within(row_start..row_start + sw, row_start + k * sw);
            }
        }
        Ok(LinearImage::new(l.screen_w, l.screen_h, data)?)
    }
}

struct TxState {
    bc: Broadcaster,
    renderer: Renderer,
    next: u64,
    recent: VecDeque<(u64, Arc<FrameState>, Arc<LinearImage>)>,
    /// Présentation -> index de mise à jour affiché par voie.
    lane_idx: HashMap<u64, [u64; 4]>,
    /// Par voie : (index de mise à jour, état contenant les 18 mots de ce lot).
    updates: [VecDeque<(u64, Arc<FrameState>)>; 4],
    error: Option<String>,
    rendered: u64,
}

impl TxState {
    fn image(&mut self, k: u64) -> Option<Arc<LinearImage>> {
        while self.next <= k {
            let tick = match self.bc.present(self.next) {
                Ok(t) => t,
                Err(e) => {
                    self.error = Some(e.to_string());
                    return None;
                }
            };
            let c = tick.counters.lane_updates;
            let idx: [u64; 4] = std::array::from_fn(|i| if c[i] > 0 { c[i] - 1 } else { NONE });
            for (i, q) in self.updates.iter_mut().enumerate() {
                if tick.updated[i] {
                    q.push_back((idx[i], Arc::clone(&tick.state)));
                    while q.len() > KEEP_UPDATES {
                        q.pop_front();
                    }
                }
            }
            self.lane_idx.insert(self.next, idx);
            if self.next >= 4096 {
                let lim = self.next - 4096;
                if self.next % 1024 == 0 {
                    self.lane_idx.retain(|&kk, _| kk >= lim);
                }
            }
            let img = match self.recent.back() {
                Some((_, s, img)) if Arc::ptr_eq(s, &tick.state) => Arc::clone(img),
                _ => match self.renderer.linear(&tick.state) {
                    Ok(img) => {
                        self.rendered += 1;
                        Arc::new(img)
                    }
                    Err(e) => {
                        self.error = Some(e.to_string());
                        return None;
                    }
                },
            };
            self.recent.push_back((self.next, tick.state, img));
            while self.recent.len() > KEEP_PRESENTATIONS {
                self.recent.pop_front();
            }
            self.next += 1;
        }
        self.recent
            .iter()
            .rev()
            .find(|e| e.0 == k)
            .map(|e| Arc::clone(&e.2))
    }

    fn lane_state(&self, k: i64) -> [u64; 4] {
        if k < 0 {
            return [NONE; 4];
        }
        self.lane_idx.get(&(k as u64)).copied().unwrap_or([NONE; 4])
    }

    /// Index de la mise à jour (la plus récente) dont la tuile `tile` porte ce mot sur `lane`.
    fn match_word(&self, lane: Lane, tile: usize, wire: &[u8; 96]) -> Option<u64> {
        self.updates[lane.index()]
            .iter()
            .rev()
            .find(|(_, st)| st.word(tile, lane).is_some_and(|w| w == wire))
            .map(|(u, _)| *u)
    }
}

struct TxScreen {
    width: u32,
    height: u32,
    idle: LinearImage,
    state: RefCell<TxState>,
}

impl ScreenSource for TxScreen {
    fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn presentation(&self, index: i64, _t: f64) -> Cow<'_, LinearImage> {
        let Ok(k) = u64::try_from(index) else {
            return Cow::Borrowed(&self.idle);
        };
        let img = self.state.borrow_mut().image(k);
        match img {
            Some(img) => Cow::Owned((*img).clone()),
            None => {
                let mut st = self.state.borrow_mut();
                if st.error.is_none() {
                    st.error = Some(format!("présentation {k} hors de l'historique"));
                }
                Cow::Borrowed(&self.idle)
            }
        }
    }
}

fn meta_of(f: &LumaFrame) -> FrameMeta {
    let mut m = FrameMeta::packed8(f.seq, f.width, f.height, SourceKind::Synthetic);
    m.row_stride = f.stride;
    m.timestamp = Some(FrameTimestamp {
        ns: f.timestamp_ns,
        origin: TimestampOrigin::SourceMonotonic,
    });
    m.exposure_ns = Some(f.exposure_ns);
    m.readout_skew_ns = Some(f.readout_ns);
    m
}

/// Lignes capteur [y0, y1) couvertes par chaque tuile (vue de référence, sans bougé).
fn tile_rows(layout: &ScreenLayout, h: &Homography, sensor_h: u32) -> Vec<(usize, usize)> {
    (0..TILE_COUNT)
        .map(|t| {
            let col = t as u32 % TILE_COLS;
            let row = t as u32 / TILE_COLS;
            let mx0 = TILE_ORIGIN.0 + col * TILE_SIZE;
            let my0 = TILE_ORIGIN.1 + row * TILE_SIZE;
            let px = |m: u32| (layout.offset_x + m * SUB * layout.scale) as f64;
            let py = |m: u32| (layout.offset_y + m * SUB * layout.scale) as f64;
            let mut lo = f64::INFINITY;
            let mut hi = f64::NEG_INFINITY;
            for (x, y) in [
                (px(mx0), py(my0)),
                (px(mx0 + TILE_SIZE), py(my0)),
                (px(mx0), py(my0 + TILE_SIZE)),
                (px(mx0 + TILE_SIZE), py(my0 + TILE_SIZE)),
            ] {
                if let Some((_, v)) = h.apply(x, y) {
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
            let y0 = lo.floor().clamp(0.0, sensor_h as f64) as usize;
            let y1 = hi.ceil().clamp(0.0, sensor_h as f64) as usize;
            (y0, y1.max(y0))
        })
        .collect()
}

/// Pureté temporelle [voie][tuile] : part du signal de la tuile (somme des poids temporels sur
/// toutes ses lignes capteur) qui provient de l'état dominant de la voie. Capte à la fois le
/// mélange pendant l'exposition d'une ligne et le découpage spatial de la tuile par
/// l'obturateur déroulant (lignes du haut dans l'état n, lignes du bas dans l'état n + 1).
fn purity(
    rw: &[Vec<(i64, f64)>],
    rows: &[(usize, usize)],
    states: &HashMap<i64, [u64; 4]>,
) -> [[f64; TILE_COUNT]; 4] {
    let mut out = [[1.0f64; TILE_COUNT]; 4];
    let mut acc: Vec<(u64, f64)> = Vec::with_capacity(8);
    for (t, &(y0, y1)) in rows.iter().enumerate() {
        for (l, o) in out.iter_mut().enumerate() {
            acc.clear();
            let mut total = 0.0f64;
            for row in rw.iter().take(y1).skip(y0) {
                for &(k, w) in row {
                    total += w;
                    let s = states.get(&k).map_or(NONE, |v| v[l]);
                    match acc.iter_mut().find(|e| e.0 == s) {
                        Some(e) => e.1 += w,
                        None => acc.push((s, w)),
                    }
                }
            }
            if total > 0.0 {
                o[t] = acc.iter().map(|e| e.1).fold(0.0, f64::max) / total;
            }
        }
    }
    out
}

fn bucket(p: f64) -> usize {
    PURITY_EDGES
        .iter()
        .position(|&e| p >= e)
        .unwrap_or(PURITY_EDGES.len())
}

#[derive(Default, Clone)]
struct LaneAcc {
    crc_ok: u64,
    tiles_attempted: u64,
    tiles_active: u64,
    /// (tuiles, décodées) par classe de pureté.
    buckets: [(u64, u64); 5],
    clean_captures: u64,
    /// Captures dont au moins une tuile a une pureté < 0,9 sur cette voie.
    straddle_captures: u64,
    /// Captures dont toutes les tuiles ont une pureté < 0,9.
    all_mixed_captures: u64,
    mixed_tiles: u64,
    captures_with_packet: u64,
    undetected: u64,
    snr_sum: f64,
    snr_n: u64,
}

/// Fichier source déterministe (splitmix64).
fn make_file(path: &Path, bytes: u64, seed: u64) -> Result<(), AnyError> {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut z = seed;
    let mut left = bytes;
    while left > 0 {
        z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut x = z;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^= x >> 31;
        let b = x.to_le_bytes();
        let n = left.min(8) as usize;
        f.write_all(&b[..n])?;
        left -= n as u64;
    }
    f.flush()?;
    Ok(())
}

fn run(c: &Cfg) -> Result<serde_json::Value, AnyError> {
    let t_wall = Instant::now();
    let (sw, sh, refresh) = c.screen_def()?;
    let (hold_b, hold_d) = c.holds(refresh)?;
    let lanes = c.lane_set()?;
    let (params, s_target) = build_params(c, sw, sh, refresh)?;
    let transfer = c.mode == "transfer";

    std::fs::create_dir_all(&c.work)?;
    let file = c.work.join(format!("source_{}.bin", c.file_bytes));
    if !file.exists() {
        // Écriture puis renommage atomique : plusieurs exécutions parallèles partagent le fichier.
        let tmp = c.work.join(format!("source_{}.{}.tmp", c.file_bytes, std::process::id()));
        make_file(&tmp, c.file_bytes, 20_261_202)?;
        std::fs::rename(&tmp, &file)?;
    }
    let tx = TxSession::open_default(&file)?;
    let manifest_id = *tx.manifest_id();
    let source_sha = hex(&tx.manifest().file_sha256);
    let chunk_count = tx.manifest().chunk_count;
    let k_sym = tx.geometry().k();
    let bc = Broadcaster::new(
        tx,
        BroadcastConfig {
            hold_b,
            hold_detail: hold_d,
            lanes,
            nominal_hz: refresh,
        },
    )?;
    let fit = Modulator::layout(sw, sh).map_err(|e| e.to_string())?;
    let scale = c.scale.unwrap_or(fit.scale);
    let layout = ScreenLayout::with_scale(CANVAS_W, CANVAS_H, sw, sh, scale)
        .map_err(|e| e.to_string())?;
    let mut renderer = Renderer {
        modulator: Modulator::new(),
        layout,
    };
    let idle = renderer.linear(&FrameState::inactive())?;
    let screen = TxScreen {
        width: sw,
        height: sh,
        idle,
        state: RefCell::new(TxState {
            bc,
            renderer,
            next: 0,
            recent: VecDeque::new(),
            lane_idx: HashMap::new(),
            updates: Default::default(),
            error: None,
            rendered: 0,
        }),
    };
    let mut sim = Simulator::new(params.clone(), screen)?;
    let rows = tile_rows(&layout, sim.channel().homography(), params.sensor.height);
    let store = c.work.join(format!("store_{}", if c.tag.is_empty() { "run" } else { &c.tag }));
    if store.exists() {
        std::fs::remove_dir_all(&store)?;
    }
    let mut driver = if transfer {
        Some(RxDriver::open(&store, Limits::default(), Some(manifest_id))?)
    } else {
        None
    };
    let mut demod = Demodulator::new(DemodConfig {
        parallel: true,
        ..DemodConfig::default()
    });

    let hold = |l: usize| if l == 0 { hold_b } else { hold_d };
    let active: Vec<usize> = lanes.iter().map(|l| l.index()).collect();
    let mut acc: [LaneAcc; 4] = Default::default();
    let mut distinct: HashSet<(usize, u64, usize)> = HashSet::new();
    let (mut delivered, mut dropped, mut duplicated, mut locked, mut nonscreen) =
        (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut nondup = 0u64;
    let mut first_lock: Option<f64> = None;
    let mut macro_sum = 0.0f64;
    let mut t_first: Option<f64> = None;
    let mut t_last = 0.0f64;
    let mut sim_time: f64;
    let mut demod_s = 0.0f64;
    let mut chunk_times: Vec<f64> = Vec::new();
    let mut last_verified = 0u32;
    let mut status = "INCOMPLETE";
    loop {
        let f = sim.next_frame()?;
        if let Some(e) = sim.source().state.borrow_mut().error.take() {
            return Err(format!("émetteur simulé : {e}").into());
        }
        let t0 = *t_first.get_or_insert(f.truth.t_start_s);
        sim_time = f.truth.t_start_s - t0;
        let limit = if transfer { c.max_seconds } else { c.seconds };
        if sim_time >= limit {
            break;
        }
        t_last = f.truth.t_start_s;
        delivered += 1;
        dropped += f.truth.dropped_before;
        let dup = f.truth.duplicate_of.is_some();
        let pur = if dup {
            duplicated += 1;
            None
        } else {
            nondup += 1;
            let rw = sim.channel().row_weights(f.truth.t_start_s);
            let st = sim.source().state.borrow();
            let mut states = HashMap::new();
            for row in &rw {
                for &(k, _) in row {
                    states.entry(k).or_insert_with(|| st.lane_state(k));
                }
            }
            Some(purity(&rw, &rows, &states))
        };
        let meta = meta_of(&f.frame);
        let report = demod.decode_capture(&f.frame.data, &meta);
        demod_s += report.timings.total.as_secs_f64();
        match &report.status {
            CaptureStatus::Locked => {
                locked += 1;
                if first_lock.is_none() {
                    first_lock = Some(sim_time);
                }
                if let Some(l) = &report.lock {
                    macro_sum += l.macro_cell_px;
                }
            }
            _ => nonscreen += 1,
        }
        for &l in &active {
            let a = &mut acc[l];
            let m = &report.lanes[l];
            a.crc_ok += u64::from(m.crc_ok);
            a.tiles_attempted += u64::from(m.tiles_attempted);
            a.tiles_active += u64::from(m.tiles_active);
            if m.crc_ok > 0 {
                a.captures_with_packet += 1;
            }
            if m.tiles_active > 0 {
                a.snr_sum += f64::from(m.snr);
                a.snr_n += 1;
            }
            if let Some(p) = &pur {
                let mut all_clean = true;
                let mut n_mixed = 0usize;
                for t in 0..TILE_COUNT {
                    let b = bucket(p[l][t]);
                    let ok = report.tiles.get(t).is_some_and(|tm| tm.decoded[l]);
                    a.buckets[b].0 += 1;
                    a.buckets[b].1 += u64::from(ok);
                    if b > 0 {
                        all_clean = false;
                    }
                    if b > 1 {
                        a.mixed_tiles += 1;
                        n_mixed += 1;
                    }
                }
                if all_clean {
                    a.clean_captures += 1;
                }
                if n_mixed > 0 {
                    a.straddle_captures += 1;
                }
                if n_mixed == TILE_COUNT {
                    a.all_mixed_captures += 1;
                }
            }
        }
        {
            let st = sim.source().state.borrow();
            for o in &report.observations {
                let l = o.lane.index();
                let wire = o.packet.try_to_wire()?;
                match st.match_word(o.lane, usize::from(o.tile), &wire) {
                    Some(u) => {
                        distinct.insert((l, u, usize::from(o.tile)));
                    }
                    None => acc[l].undetected += 1,
                }
            }
        }
        if let Some(d) = driver.as_mut() {
            for o in &report.observations {
                d.ingest(o.lane, &o.packet)?;
            }
            d.rx.set_time((sim_time * 1000.0) as u64);
            d.rx.poll()?;
            let (v, _) = d.verified();
            while last_verified < v {
                chunk_times.push(sim_time);
                last_verified += 1;
            }
            if d.is_complete() {
                status = "COMPLETE";
                break;
            }
            if d.blocked().is_some() {
                status = "BLOCKED";
                break;
            }
        }
    }
    let t0 = t_first.unwrap_or(0.0);
    // Fenêtre d'observation : lots entièrement affichés entre la première capture et la fin
    // de la dernière exposition.
    let t_end = t_last + params.sensor.readout_s + params.sensor.exposure_s;
    let span = (t_last - t0) + 1.0 / c.fps;
    let phase = params.display.phase_s;
    let mut lanes_out = Vec::new();
    for &l in &active {
        let h = f64::from(hold(l));
        let dur = h / refresh;
        let u_lo = ((t0 - phase) / dur).ceil().max(0.0) as u64;
        let u_hi_f = ((t_end - phase) / dur).floor() - 1.0;
        let u_hi = if u_hi_f < u_lo as f64 { u_lo } else { u_hi_f as u64 };
        let emitted_updates = if u_hi_f < u_lo as f64 { 0 } else { u_hi - u_lo + 1 };
        let got = distinct
            .iter()
            .filter(|(ll, u, _)| *ll == l && *u >= u_lo && *u <= u_hi)
            .count() as u64;
        let got_all = distinct.iter().filter(|(ll, _, _)| *ll == l).count() as u64;
        let emitted = emitted_updates * TILE_COUNT as u64;
        let a = &acc[l];
        let pps_emitted = TILE_COUNT as f64 * refresh / h;
        let coverage = if emitted > 0 { got as f64 / emitted as f64 } else { 0.0 };
        let buckets: Vec<_> = a
            .buckets
            .iter()
            .map(|&(n, ok)| json!({"tiles": n, "decoded": ok, "rate": if n > 0 { ok as f64 / n as f64 } else { f64::NAN }}))
            .collect();
        let name = ["B", "H", "V", "D"][l];
        lanes_out.push(json!({
            "lane": name,
            "hold": hold(l),
            "states_per_s": refresh / h,
            "pps_emitted": pps_emitted,
            "crc_ok": a.crc_ok,
            "tile_success": if nondup > 0 { a.crc_ok as f64 / ((delivered) as f64 * TILE_COUNT as f64) } else { 0.0 },
            "tiles_attempted": a.tiles_attempted,
            "tiles_active": a.tiles_active,
            "distinct_window": got,
            "distinct_all": got_all,
            "emitted_window": emitted,
            "coverage": coverage,
            "distinct_pps": coverage * pps_emitted,
            "captures_with_packet": a.captures_with_packet,
            "clean_capture_frac": if nondup > 0 { a.clean_captures as f64 / nondup as f64 } else { 0.0 },
            "straddle_capture_frac": if nondup > 0 { a.straddle_captures as f64 / nondup as f64 } else { 0.0 },
            "all_mixed_capture_frac": if nondup > 0 { a.all_mixed_captures as f64 / nondup as f64 } else { 0.0 },
            "mixed_tile_frac": if nondup > 0 { a.mixed_tiles as f64 / (nondup as f64 * TILE_COUNT as f64) } else { 0.0 },
            "purity_buckets": buckets,
            "undetected_errors": a.undetected,
            "snr_mean": if a.snr_n > 0 { a.snr_sum / a.snr_n as f64 } else { 0.0 },
        }));
    }
    let mut transfer_out = serde_json::Value::Null;
    if let Some(mut d) = driver {
        let fc = d.finish()?;
        let sha_ok = fc.as_ref().map(|f| f.sha256 == source_sha);
        let lane_stats: Vec<_> = lanes
            .iter()
            .map(|l| {
                let s = &d.lanes[l.index()];
                json!({"lane": s.lane, "packets": s.packets, "fragments_new": s.fragments_new, "symbols_new": s.symbols_new})
            })
            .collect();
        transfer_out = json!({
            "status": if sha_ok == Some(true) { "PASS" } else if sha_ok == Some(false) { "FAIL" } else { status },
            "complete": fc.is_some(),
            "sha_match": sha_ok,
            "simulated_seconds": sim_time,
            "chunk_times_s": chunk_times,
            "verified_chunks": last_verified,
            "lanes": lane_stats,
        });
        let _ = std::fs::remove_dir_all(&store);
    }
    let rendered = sim.source().state.borrow().rendered;
    Ok(json!({
        "kind": "SIMULATION vq-sim (aucune mesure physique)",
        "tag": c.tag,
        "mode": c.mode,
        "screen": c.screen,
        "screen_px": [sw, sh],
        "refresh_hz": refresh,
        "scale": scale,
        "macro_cell_screen_px": 2 * scale,
        "cadence": c.cadence,
        "holds": [hold_b, hold_d],
        "lanes_cfg": c.lanes,
        "sensor": [params.sensor.width, params.sensor.height],
        "fps": c.fps,
        "occ_width": c.occ,
        "screenview_occupancy": match &params.geometry { Geometry::ScreenView(v) => v.occupancy, _ => f64::NAN },
        "cam_px_per_screen_px": s_target,
        "macro_cell_cam_px_nominal": s_target * 2.0 * scale as f64,
        "macro_cell_cam_px_measured": if locked > 0 { macro_sum / locked as f64 } else { f64::NAN },
        "sigma": c.sigma,
        "noise": c.noise,
        "full_well_e": params.sensor.full_well_e,
        "read_noise": params.sensor.read_noise,
        "exposure_s": c.expo,
        "readout_s": params.sensor.readout_s,
        "response_s": c.resp,
        "motion": [c.vx, c.vy],
        "structured": c.structured,
        "pwm_hz": c.pwm_hz,
        "panel": {"gamma": c.gamma, "black": c.black, "peak": c.peak},
        "tilt": [c.rot, c.yaw, c.pitch],
        "seed": c.seed,
        "file_bytes": c.file_bytes,
        "chunk_count": chunk_count,
        "k": k_sym,
        "simulated_span_s": span,
        "captures": delivered,
        "captures_dropped": dropped,
        "captures_duplicated": duplicated,
        "locked": locked,
        "not_locked": nonscreen,
        "first_lock_s": first_lock,
        "lanes": lanes_out,
        "transfer": transfer_out,
        "presentations_rendered": rendered,
        "demod_s": demod_s,
        "wall_s": t_wall.elapsed().as_secs_f64(),
    }))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cfg = match Cfg::parse(&args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("erreur : {e}");
            std::process::exit(2);
        }
    };
    match run(&cfg) {
        Ok(v) => println!("{v}"),
        Err(e) => {
            println!(
                "{}",
                json!({"kind": "SIMULATION vq-sim", "tag": cfg.tag, "error": e.to_string()})
            );
            std::process::exit(1);
        }
    }
}
