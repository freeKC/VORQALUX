//! `sim FILE --store DIR` : boucle optique SYNTHÉTIQUE complète.
//!
//! TxSession → Broadcaster (horloge de présentation, tenues 6/3 à 60 Hz) → Modulator → écran
//! simulé par `vq-sim` (réponse des pixels, rafraîchissements manqués) → caméra simulée à
//! horloge indépendante (phase, gigue, dérive, pertes et doublons d'images, rolling shutter,
//! exposition intégrée, homographie, flou, bruit) → Demodulator → Receiver → fichier final et
//! SHA-256.
//!
//! Tout ce que produit cette commande est un résultat de SIMULATION : aucune capture n'est
//! matérielle, aucun débit n'est mesuré sur un écran ou une caméra réels.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use serde::Serialize;
use vorqalux_rx::runtime::funnel::PacketWindow;
use vq_phy::demod::{DemodConfig, Demodulator};
use vq_phy::frame::{FrameMeta, FrameTimestamp, SourceKind, TimestampOrigin};
use vq_phy::{FrameState, Lane};
use vq_rx::Limits;
use vq_sched::{BroadcastConfig, Broadcaster, LaneSet, PolicyChoice};
use vq_sim::{ChannelParams, GilbertElliott, LinearImage, ScreenSource, Simulator};

use crate::common::{hex, lane_name, lanes_label, open_tx, CliError, IoCtx};
use crate::emission::{self, Emission, EmissionTracker};
use crate::inspect::holds_for_refresh;
use crate::optical::{ingest_report, OpticalStats};
use crate::rxdrive::{FinalCheck, LaneStats, RxCounters, RxDriver};
use crate::screen::ScreenRenderer;
use crate::trace::Trace;

/// Préréglages du canal (définis dans `vq-sim`, ordres de grandeur non mesurés).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Ideal,
    Typical,
    Harsh,
}

impl Preset {
    pub fn parse(s: &str) -> Result<Preset, String> {
        match s.to_ascii_lowercase().as_str() {
            "ideal" => Ok(Preset::Ideal),
            "typical" => Ok(Preset::Typical),
            "harsh" => Ok(Preset::Harsh),
            other => Err(format!(
                "préréglage « {other} » inconnu (ideal, typical, harsh)"
            )),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Preset::Ideal => "ideal",
            Preset::Typical => "typical",
            Preset::Harsh => "harsh",
        }
    }

    pub fn params(self) -> ChannelParams {
        match self {
            Preset::Ideal => ChannelParams::ideal(),
            Preset::Typical => ChannelParams::typical_phone(),
            Preset::Harsh => ChannelParams::harsh(),
        }
    }
}

/// Paramètres de la simulation optique.
#[derive(Debug, Clone)]
pub struct SimOptions {
    pub file: PathBuf,
    pub store: PathBuf,
    pub preset: Preset,
    /// Paramètres complets du canal en JSON (remplacent le préréglage).
    pub params_json: Option<PathBuf>,
    pub camera_fps: Option<f64>,
    pub resolution: Option<(u32, u32)>,
    /// Résolution de l'écran émetteur.
    pub screen: (u32, u32),
    pub refresh_hz: Option<u32>,
    pub lanes: LaneSet,
    /// Probabilité de perte indépendante de chaque image caméra (remplace le modèle du
    /// préréglage).
    pub frame_loss: Option<f64>,
    pub seed: Option<u64>,
    /// Écart-type de la PSF (pixels capteur), remplace celui du préréglage.
    pub blur: Option<f64>,
    /// Durée simulée maximale (s).
    pub max_seconds: f64,
    pub trace: Option<PathBuf>,
    /// Ligne de progression toutes les N secondes simulées (0 : jamais).
    pub progress_seconds: f64,
    /// Démodulation parallèle par tuile (rayon).
    pub parallel_demod: bool,
    /// Ordonnancement d'émission (P0 par défaut pour les commandes de laboratoire).
    pub schedule: PolicyChoice,
    /// Bilan d'émission (objet `emission`, docs/TRACE_FUNNEL.md §6.2) de l'émetteur simulé.
    pub tx_report: Option<PathBuf>,
    /// Journal par présentation de l'émetteur simulé (lignes `present`, §6.2).
    pub tx_log: Option<PathBuf>,
}

impl SimOptions {
    pub fn new(file: PathBuf, store: PathBuf) -> SimOptions {
        SimOptions {
            file,
            store,
            preset: Preset::Typical,
            params_json: None,
            camera_fps: None,
            resolution: None,
            screen: (1920, 1080),
            refresh_hz: None,
            lanes: LaneSet::ALL,
            frame_loss: None,
            seed: None,
            blur: None,
            max_seconds: 600.0,
            trace: None,
            progress_seconds: 0.0,
            parallel_demod: true,
            schedule: PolicyChoice::P0Carousel,
            tx_report: None,
            tx_log: None,
        }
    }
}

/// Paquets émis par voie et compteurs de l'émetteur (côté TX uniquement).
#[derive(Debug, Clone, Serialize)]
pub struct TxStats {
    pub presentations: u64,
    pub packets_per_lane: [u64; 4],
    /// Présentations à l'écran (rafraîchissements) dont le contenu a été réellement rendu.
    pub distinct_states_rendered: u64,
}

/// Rapport de simulation optique.
#[derive(Debug, Clone, Serialize)]
pub struct SimReport {
    pub mode: String,
    pub source: String,
    /// Ordonnancement d'émission (`PolicyChoice::name`).
    pub schedule: String,
    pub preset: String,
    pub channel: ChannelParams,
    pub screen: (u32, u32),
    pub lanes: String,
    pub file_size: u64,
    pub chunk_count: u32,
    pub k: u32,
    pub manifest_id: String,
    /// Temps simulé de la première capture à la vérification du dernier chunk (s).
    pub simulated_seconds: f64,
    /// Octets vérifiés PENDANT ce run (hors chunks déjà vérifiés à la reprise) / temps simulé
    /// (débit vérifié SIMULÉ) ; `null` sans durée simulée (aucune capture, ou une seule).
    pub simulated_verified_bytes_per_s: Option<f64>,
    /// Session reprise depuis le magasin et octets déjà vérifiés à ce moment.
    pub resumed: bool,
    pub verified_bytes_at_resume: u64,
    pub captures_delivered: u64,
    pub captures_dropped: u64,
    pub captures_duplicated: u64,
    pub optical: OpticalStats,
    /// Statistiques du récepteur par voie (fragments nouveaux = paquets distincts apportés).
    pub lanes_stats: Vec<LaneStats>,
    pub tx: TxStats,
    pub rx: RxCounters,
    pub verified_chunks: u32,
    pub verified_bytes: u64,
    pub complete: bool,
    pub final_file: Option<FinalCheck>,
    pub source_sha256: String,
    pub sha_match: Option<bool>,
    pub prepare_seconds: f64,
    pub wall_seconds: f64,
    /// PASS, FAIL, INCOMPLETE (durée simulée maximale atteinte), REFUSED (manifeste refusé)
    /// ou SUSPENDED (session suspendue).
    pub status: String,
    /// Motif quand la réception ne pouvait plus progresser (REFUSED, SUSPENDED).
    pub blocked_reason: Option<String>,
    /// Bilan de l'émetteur simulé au format `emission` (aussi écrit par `--tx-report`).
    pub emission: Emission,
}

/// Nombre de présentations récentes gardées : l'historique utile d'une capture (réponse des
/// pixels + exposition + rolling shutter) ne dépasse pas une douzaine de rafraîchissements.
const RECENT_PRESENTATIONS: usize = 48;

struct TxScreenState {
    bc: Broadcaster,
    renderer: ScreenRenderer,
    next: u64,
    recent: VecDeque<(u64, Arc<FrameState>, Arc<LinearImage>)>,
    error: Option<String>,
    rendered: u64,
    emission: EmissionTracker,
}

impl TxScreenState {
    /// Image de la présentation `k` : l'émetteur est avancé présentation par présentation
    /// (compteur monotone, comme un VSync réel) jusqu'à `k`.
    fn image(&mut self, k: u64) -> Option<Arc<LinearImage>> {
        while self.next <= k {
            let tick = match self.bc.present(self.next) {
                Ok(t) => t,
                Err(e) => {
                    self.error = Some(e.to_string());
                    return None;
                }
            };
            if let Err(e) = self.emission.on_present(&tick) {
                self.error = Some(e.to_string());
                return None;
            }
            // `recent` garde un clone de l'état : une mise à jour de voie produit donc
            // toujours un nouvel `Arc`, et un pointeur égal signifie « même état affiché ».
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
            while self.recent.len() > RECENT_PRESENTATIONS {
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
}

/// Écran piloté par l'émetteur : la présentation `k` est générée à la demande par le
/// diffuseur, dans l'ordre.
struct TxScreen {
    width: u32,
    height: u32,
    /// Avant la présentation 0, l'écran affiche le motif P0 sans données (toutes voies
    /// inactives) : géométrie fixe visible, aucun paquet.
    idle: LinearImage,
    state: RefCell<TxScreenState>,
}

impl ScreenSource for TxScreen {
    fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn presentation(&self, index: i64, _t_start_s: f64) -> Cow<'_, LinearImage> {
        let Ok(k) = u64::try_from(index) else {
            return Cow::Borrowed(&self.idle);
        };
        let img = self.state.borrow_mut().image(k);
        match img {
            // Copie de l'image : le simulateur ne la demande qu'une fois par présentation
            // (cache des présentations préparées).
            Some(img) => Cow::Owned((*img).clone()),
            None => {
                let mut st = self.state.borrow_mut();
                if st.error.is_none() {
                    st.error = Some(format!("présentation {k} hors de l'historique gardé"));
                }
                Cow::Borrowed(&self.idle)
            }
        }
    }
}

fn build_params(opts: &SimOptions) -> Result<ChannelParams, CliError> {
    let mut p = match &opts.params_json {
        Some(path) => {
            let s = std::fs::read_to_string(path).ctx(format!("lecture de {}", path.display()))?;
            ChannelParams::from_json(&s)?
        }
        None => opts.preset.params(),
    };
    if let Some(fps) = opts.camera_fps {
        p.clock.fps = fps;
    }
    if let Some((w, h)) = opts.resolution {
        p.sensor.width = w;
        p.sensor.height = h;
    }
    if let Some(r) = opts.refresh_hz {
        p.display.refresh_hz = f64::from(r);
    }
    if let Some(l) = opts.frame_loss {
        p.clock.loss = GilbertElliott {
            p_good_to_bad: 0.0,
            p_bad_to_good: 1.0,
            loss_good: l,
            loss_bad: l,
        };
    }
    if let Some(s) = opts.seed {
        p.seed = s;
    }
    if let Some(b) = opts.blur {
        p.optics.psf_sigma_px = b;
    }
    p.validate()?;
    Ok(p)
}

fn meta_of(f: &vq_sim::LumaFrame) -> FrameMeta {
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

pub fn run(opts: &SimOptions, out: &mut dyn Write) -> Result<SimReport, CliError> {
    let t_wall = Instant::now();
    if !(opts.max_seconds.is_finite() && opts.max_seconds > 0.0) {
        return Err(CliError::Usage("--max-seconds doit être > 0".into()));
    }
    let params = build_params(opts)?;
    let refresh = params.display.refresh_hz;
    if refresh.fract() != 0.0 {
        return Err(CliError::Usage(format!(
            "fréquence d'écran {refresh} Hz non entière"
        )));
    }
    let (hold_b, hold_detail) = holds_for_refresh(refresh as u32)?;
    let mut trace = Trace::open(opts.trace.as_deref(), "optical-sim", "P0", params.seed)?;

    let t_prep = Instant::now();
    let tx = open_tx(&opts.file, opts.schedule)?;
    let prepare_seconds = t_prep.elapsed().as_secs_f64();
    let manifest_id = *tx.manifest_id();
    let file_size = tx.manifest().file_size;
    let source_sha = tx.manifest().file_sha256;
    let chunk_count = tx.manifest().chunk_count;
    let k = tx.geometry().k();
    let emission_tracker = EmissionTracker::new(
        format!("tx-{}", trace.run_id()),
        opts.schedule.name(),
        hex(&manifest_id),
        k,
        refresh,
        std::array::from_fn(|i| Lane::from_index(i).is_some_and(|l| opts.lanes.contains(l))),
        opts.tx_log.as_deref(),
    )?;
    let bc = Broadcaster::new(
        tx,
        BroadcastConfig {
            hold_b,
            hold_detail,
            lanes: opts.lanes,
            nominal_hz: refresh,
        },
    )?;
    let (sw, sh) = opts.screen;
    let mut renderer = ScreenRenderer::fit(sw, sh)?;
    let idle = renderer.linear(&FrameState::inactive())?;
    let screen = TxScreen {
        width: sw,
        height: sh,
        idle,
        state: RefCell::new(TxScreenState {
            bc,
            renderer,
            next: 0,
            recent: VecDeque::new(),
            error: None,
            rendered: 0,
            emission: emission_tracker,
        }),
    };
    let mut sim = Simulator::new(params.clone(), screen)?;
    let mut driver = RxDriver::open(&opts.store, Limits::default(), Some(manifest_id))?;
    // Ligne `packets` à chaque relevé (identités des paquets remis, temps simulé) : seulement
    // si une trace avec relevés est demandée.
    if opts.trace.is_some() && opts.progress_seconds > 0.0 {
        driver.packet_window = Some(PacketWindow::new(0));
    }
    let verified_bytes_at_resume = if driver.resumed {
        driver.rx.snapshot().verified_bytes
    } else {
        0
    };
    let mut demod = Demodulator::new(DemodConfig {
        parallel: opts.parallel_demod,
        ..DemodConfig::default()
    });

    let mut start = trace.record("start");
    start.size = Some(file_size);
    start.expected_sha256 = Some(hex(&source_sha));
    start.reason = Some(format!(
        "simulation optique : préréglage {}, voies {}, écran {sw}x{sh} à {refresh} Hz, caméra {}x{} à {} i/s, seed {}",
        opts.preset.name(),
        lanes_label(opts.lanes),
        params.sensor.width,
        params.sensor.height,
        params.clock.fps,
        params.seed
    ));
    trace.write(&start)?;

    let mut stats = OpticalStats::new();
    let mut delivered = 0u64;
    let mut dropped = 0u64;
    let mut duplicated = 0u64;
    let mut t_first: Option<f64> = None;
    let mut sim_time = 0.0f64;
    let mut next_progress = opts.progress_seconds;
    let mut last_progress_lanes = [0u64; 4];
    let mut last_progress_t = 0.0f64;
    let mut last_progress_frames = 0u64;
    let mut blocked = None;
    while !driver.is_complete() {
        // Manifeste refusé ou session suspendue : plus aucune capture ne peut aider.
        blocked = driver.blocked();
        if blocked.is_some() {
            break;
        }
        let f = sim.next_frame()?;
        if let Some(e) = sim.source().state.borrow_mut().error.take() {
            return Err(CliError::Other(format!("émetteur simulé : {e}")));
        }
        if t_first.is_none() {
            // Relevé initial de l'entonnoir (temps simulé 0, avant la première capture) : les
            // débits globaux couvrent ainsi toute la fenêtre de réception.
            let snap = driver.rx.snapshot();
            if opts.progress_seconds > 0.0 {
                // Lignes par voie à 0 au même instant : les incréments par voie couvrent ainsi
                // la même fenêtre que l'entonnoir (Σ voies = phy_packets_valid).
                for lane in opts.lanes.iter() {
                    let mut r = trace.record("progress");
                    r.lane = Some(lane_name(lane).into());
                    r.frame_id = Some(f.frame.seq);
                    r.sim_time_ns = Some(0);
                    r.packets_valid = Some(0);
                    r.rs_failures = Some(0);
                    trace.write(&r)?;
                }
            }
            let mut r = trace.record("progress");
            r.frame_id = Some(f.frame.seq);
            r.sim_time_ns = Some(0);
            r.packets_valid = Some(0);
            r.unique_symbols = Some(snap.counters.symbols_unique);
            r.duplicate_symbols = Some(snap.counters.symbols_duplicate);
            r.verified_bytes = Some(snap.verified_bytes);
            r.partial_chunks = Some(snap.chunks.partial);
            r.verified_chunks = Some(snap.chunks.verified);
            r.rs_failures = Some(0);
            r.dropped_frames = Some(0);
            r.funnel = Some(driver.funnel(&snap, Some(&stats.phy_counters(0))));
            trace.write(&r)?;
        }
        let t0 = *t_first.get_or_insert(f.truth.t_start_s);
        sim_time = f.truth.t_start_s - t0;
        if sim_time > opts.max_seconds {
            break;
        }
        delivered += 1;
        dropped += f.truth.dropped_before;
        if f.truth.duplicate_of.is_some() {
            duplicated += 1;
        }
        let meta = meta_of(&f.frame);
        let report = demod.decode_capture(&f.frame.data, &meta);
        driver.rx.set_time((sim_time * 1000.0) as u64);
        if ingest_report(&mut driver, &report, &mut stats)? {
            let mut r = trace.record("lock");
            r.frame_id = Some(f.frame.seq);
            r.sim_time_ns = Some((sim_time * 1e9) as u64);
            trace.write(&r)?;
        }
        driver.rx.poll()?;
        if opts.progress_seconds > 0.0 && sim_time >= next_progress {
            next_progress += opts.progress_seconds;
            let snap = driver.rx.snapshot();
            let dt = (sim_time - last_progress_t).max(1e-9);
            let fps = (delivered - last_progress_frames) as f64 / dt;
            writeln!(
                out,
                "[simulation] t={sim_time:.1} s : {} captures ({} verrouillées), paquets CRC B/H/V/D = {}/{}/{}/{}, chunks vérifiés {}/{}",
                delivered,
                stats.locked,
                stats.lanes[0].crc_ok,
                stats.lanes[1].crc_ok,
                stats.lanes[2].crc_ok,
                stats.lanes[3].crc_ok,
                snap.chunks.verified,
                chunk_count
            )
            .ctx("sortie standard")?;
            for lane in opts.lanes.iter() {
                let i = lane.index();
                let mut r = trace.record("progress");
                r.lane = Some(lane_name(lane).into());
                r.frame_id = Some(f.frame.seq);
                r.sim_time_ns = Some((sim_time * 1e9) as u64);
                r.packets_valid = Some(stats.lanes[i].crc_ok - last_progress_lanes[i]);
                r.rs_failures = Some(stats.lanes[i].rs_failures);
                trace.write(&r)?;
                last_progress_lanes[i] = stats.lanes[i].crc_ok;
            }
            let mut r = trace.record("progress");
            r.frame_id = Some(f.frame.seq);
            r.sim_time_ns = Some((sim_time * 1e9) as u64);
            r.fps_effective = Some(fps);
            r.packets_valid = Some(stats.crc_ok_total());
            r.unique_symbols = Some(snap.counters.symbols_unique);
            r.duplicate_symbols = Some(snap.counters.symbols_duplicate);
            r.verified_bytes = Some(snap.verified_bytes);
            r.partial_chunks = Some(snap.chunks.partial);
            r.verified_chunks = Some(snap.chunks.verified);
            r.rs_failures = Some(stats.rs_failures_total());
            r.dropped_frames = Some(dropped);
            r.disk_temp_bytes = Some(snap.temp_disk_bytes);
            r.funnel = Some(driver.funnel(&snap, Some(&stats.phy_counters(0))));
            trace.write(&r)?;
            let mut t = trace.record("tiles");
            t.frame_id = Some(f.frame.seq);
            t.sim_time_ns = Some((sim_time * 1e9) as u64);
            t.tiles = Some(stats.tiles_view());
            trace.write(&t)?;
            if let Some(w) = driver.packet_window.as_mut() {
                let ns = (sim_time * 1e9) as u64;
                let mut p = trace.record("packets");
                p.frame_id = Some(f.frame.seq);
                p.sim_time_ns = Some(ns);
                p.packets = Some(w.close(ns));
                trace.write(&p)?;
            }
            last_progress_t = sim_time;
            last_progress_frames = delivered;
        }
    }
    let final_file = driver.finish()?;
    let snap = driver.rx.snapshot();
    let sha_match = final_file
        .as_ref()
        .map(|f| f.sha256 == hex(&source_sha) && f.manifest_sha256 == hex(&source_sha));
    let status = match (sha_match, &blocked) {
        (Some(true), _) => "PASS",
        (Some(false), _) => "FAIL",
        (None, Some(b)) => b.status(),
        (None, None) => "INCOMPLETE",
    };
    // Sans capture traitée, aucun temps simulé n'a été observé ; avec une seule, aucune
    // cadence ne peut être calculée : `null`, jamais 0.
    let observed_time = (delivered > 0).then_some(sim_time);
    let span = observed_time.filter(|&t| t > 0.0);
    let tx_stats = {
        let st = sim.source().state.borrow();
        let c = st.bc.counters();
        TxStats {
            presentations: c.presentations,
            packets_per_lane: c.packets,
            distinct_states_rendered: st.rendered,
        }
    };
    // Présentation 0 de l'écran simulé à `phase_s` (horloge absolue du simulateur) ; l'horloge
    // `sim_time_ns` du récepteur part de la première capture (`t_first`).
    let rx_clock_offset_s = t_first.map(|t0| params.display.phase_s - t0);
    let emission = sim
        .source()
        .state
        .borrow_mut()
        .emission
        .finish(rx_clock_offset_s)?;
    if let Some(path) = &opts.tx_report {
        emission::write_report(path, &emission)?;
    }
    if opts.progress_seconds > 0.0 && observed_time.is_some() {
        // Dernières lignes par voie : captures depuis la dernière ligne de progression, au
        // même instant que la ligne finale (complete / fail).
        for lane in opts.lanes.iter() {
            let i = lane.index();
            let mut r = trace.record("progress");
            r.lane = Some(lane_name(lane).into());
            r.sim_time_ns = observed_time.map(|t| (t * 1e9) as u64);
            r.packets_valid = Some(stats.lanes[i].crc_ok - last_progress_lanes[i]);
            r.rs_failures = Some(stats.lanes[i].rs_failures);
            trace.write(&r)?;
        }
    }
    if let Some(obs) = observed_time {
        let ns = (obs * 1e9) as u64;
        let mut t = trace.record("tiles");
        t.sim_time_ns = Some(ns);
        t.tiles = Some(stats.tiles_view());
        trace.write(&t)?;
        // Fenêtre `packets` entamée depuis le dernier relevé.
        if let Some(w) = driver.packet_window.as_mut() {
            let mut p = trace.record("packets");
            p.sim_time_ns = Some(ns);
            p.packets = Some(w.close(ns));
            trace.write(&p)?;
        }
    }
    let mut end = trace.record(if status == "PASS" { "complete" } else { "fail" });
    end.sim_time_ns = observed_time.map(|t| (t * 1e9) as u64);
    end.fps_effective = span.map(|t| delivered as f64 / t);
    end.packets_valid = Some(stats.crc_ok_total());
    end.unique_symbols = Some(snap.counters.symbols_unique);
    end.duplicate_symbols = Some(snap.counters.symbols_duplicate);
    end.verified_bytes = Some(snap.verified_bytes);
    end.verified_chunks = Some(snap.chunks.verified);
    end.partial_chunks = Some(snap.chunks.partial);
    end.rs_failures = Some(stats.rs_failures_total());
    end.dropped_frames = Some(dropped);
    end.disk_temp_bytes = Some(snap.temp_disk_bytes);
    end.size = Some(file_size);
    end.expected_sha256 = Some(hex(&source_sha));
    end.actual_sha256 = final_file.as_ref().map(|f| f.sha256.clone());
    end.status = Some(if status == "PASS" { "PASS" } else { "FAIL" }.into());
    end.funnel = Some(driver.funnel(&snap, Some(&stats.phy_counters(0))));
    if final_file.is_none() {
        end.reason = Some(match &blocked {
            Some(b) => b.reason().to_string(),
            None => format!("durée simulée maximale ({} s) atteinte", opts.max_seconds),
        });
    }
    trace.write(&end)?;
    trace.flush()?;
    let lanes_stats = opts
        .lanes
        .iter()
        .map(|l: Lane| driver.lanes[l.index()].clone())
        .collect();
    Ok(SimReport {
        schedule: opts.schedule.name(),
        mode: "optical-sim".into(),
        source: "simulation (canal optique synthétique vq-sim, aucune mesure matérielle)".into(),
        preset: if opts.params_json.is_some() {
            "json".into()
        } else {
            opts.preset.name().into()
        },
        channel: params,
        screen: opts.screen,
        lanes: lanes_label(opts.lanes),
        file_size,
        chunk_count,
        k,
        manifest_id: hex(&manifest_id),
        simulated_seconds: sim_time,
        simulated_verified_bytes_per_s: span
            .map(|t| snap.verified_bytes.saturating_sub(verified_bytes_at_resume) as f64 / t),
        resumed: driver.resumed,
        verified_bytes_at_resume,
        captures_delivered: delivered,
        captures_dropped: dropped,
        captures_duplicated: duplicated,
        optical: stats,
        lanes_stats,
        tx: tx_stats,
        rx: RxCounters::of(&driver.rx),
        verified_chunks: snap.chunks.verified,
        verified_bytes: snap.verified_bytes,
        complete: final_file.is_some(),
        final_file,
        source_sha256: hex(&source_sha),
        sha_match,
        prepare_seconds,
        wall_seconds: t_wall.elapsed().as_secs_f64(),
        status: status.into(),
        blocked_reason: blocked.map(|b| b.reason().to_string()),
        emission,
    })
}
