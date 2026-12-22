//! Outils communs des tests d'intégration de vq-ffi : émetteur P0 réel (TxSession +
//! Broadcaster + Modulator de vq-phy), canal optique synthétique vq-sim, plans Y transformés
//! (stride, rotation). Résultats de SIMULATION uniquement.

#![allow(dead_code)]

use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use vq_ffi::session::{codes, FrameInput, NativeSession};
use vq_phy::{FrameState, Modulator, ScreenLayout};
use vq_sched::{BroadcastConfig, Broadcaster, LaneSet, TxSession};
use vq_sim::{Channel, ChannelParams, LinearImage, LumaFrame, StaticScreen};

/// Fond extérieur en lumière linéaire (gris neutre, comme l'émetteur).
const BACKGROUND: f32 = 0.5;

// Inclus aussi par l'autre module commun (`common` ou `fast_common`) : un essai qui emploie
// les deux charge ce fichier deux fois, sans effet (fonctions sans état).
#[allow(clippy::duplicate_mod)]
#[path = "../../../testsupport/dossier_essais.rs"]
mod dossier_essais;

/// Répertoire temporaire, supprimé à la destruction : sous `VQ_TEST_TMP/ffi-tests` si la variable
/// est posée, sinon directement dans le dossier temporaire du système
/// (`crates/testsupport/dossier_essais.rs`).
pub fn temp_dir(label: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("vqffi-{label}-"))
        .tempdir_in(dossier_essais::dossier_de_suite("ffi-tests"))
        .expect("répertoire temporaire")
}

/// Fichier pseudo-aléatoire déterministe ; retourne son SHA-256 en hexadécimal.
pub fn random_file(path: &Path, len: u64, seed: u64) -> String {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path).expect("fichier"));
    let mut s = seed ^ 0x9E37_79B9_7F4A_7C15;
    let mut left = len;
    let mut h = Sha256::new();
    while left > 0 {
        s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = s;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let b = z.to_le_bytes();
        let n = left.min(8) as usize;
        f.write_all(&b[..n]).expect("écriture");
        h.update(&b[..n]);
        left -= n as u64;
    }
    f.flush().expect("écriture");
    hex(&h.finalize())
}

pub fn sha256_file(path: &Path) -> String {
    hex(&Sha256::digest(std::fs::read(path).expect("lecture")))
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Émetteur P0 réel + canal : une capture par état distinct présenté à l'écran. Avec
/// `channel = None`, la « capture » est l'image sRGB 8 bits que l'émetteur affiche
/// (`Modulator::write_gray`, comme `vorqalux-lab export-frames`) ; sinon le canal vq-sim.
pub struct TxFrames {
    bc: Broadcaster,
    modulator: Modulator,
    layout: ScreenLayout,
    channel: Option<Channel>,
    next_presentation: u64,
    last_state: Option<Arc<FrameState>>,
    seq: u64,
    pub manifest_id: String,
    pub file_sha256: String,
    pub file_size: u64,
    pub chunk_count: u32,
}

impl TxFrames {
    /// `screen` : écran émetteur ; le capteur a la résolution de `params.sensor`.
    pub fn new(file: &Path, screen: (u32, u32), params: ChannelParams) -> TxFrames {
        let tx = TxSession::open_default(file).expect("session TX");
        let manifest_id = hex(tx.manifest_id());
        let file_sha256 = hex(&tx.manifest().file_sha256);
        let file_size = tx.manifest().file_size;
        let chunk_count = tx.manifest().chunk_count;
        let bc = Broadcaster::new(tx, BroadcastConfig::p0_60hz(LaneSet::ALL)).expect("diffuseur");
        let layout = Modulator::layout(screen.0, screen.1).expect("placement");
        let channel = Some(Channel::new(params, screen.0, screen.1).expect("canal"));
        TxFrames {
            bc,
            modulator: Modulator::new(),
            layout,
            channel,
            next_presentation: 0,
            last_state: None,
            seq: 0,
            manifest_id,
            file_sha256,
            file_size,
            chunk_count,
        }
    }

    /// Image affichée par l'émetteur (sRGB 8 bits, `w × h`), sans canal : rapide, sert aux
    /// tests de logique de session.
    pub fn ideal(file: &Path, w: u32, h: u32) -> TxFrames {
        let mut t = TxFrames::new(file, (w, h), ChannelParams::ideal());
        t.channel = None;
        t
    }

    /// Préréglage « téléphone typique » de vq-sim (perspective, flou, bruit, gamma), `w × h`.
    pub fn typical(file: &Path, w: u32, h: u32) -> TxFrames {
        let mut p = ChannelParams::typical_phone();
        p.sensor.width = w;
        p.sensor.height = h;
        TxFrames::new(file, (w, h), p)
    }

    /// Saute `n` présentations (récepteur arrivé plus tard dans le carrousel).
    pub fn skip_presentations(&mut self, n: u64) {
        self.next_presentation += n;
        self.last_state = None;
    }

    fn linear(&mut self, state: &FrameState) -> LinearImage {
        let canvas = self.modulator.render(state);
        let l = self.layout;
        let (sw, sh) = (l.screen_w as usize, l.screen_h as usize);
        let (ox, oy, s) = (l.offset_x as usize, l.offset_y as usize, l.scale as usize);
        let mut data = vec![BACKGROUND; sw * sh];
        for cy in 0..canvas.height() as usize {
            let src = canvas.row(cy as u32).expect("ligne");
            for k in 0..s {
                let row = &mut data[(oy + cy * s + k) * sw..(oy + cy * s + k + 1) * sw];
                for (cx, &v) in src.iter().enumerate() {
                    row[ox + cx * s..ox + cx * s + s].fill(v);
                }
            }
        }
        LinearImage::new(l.screen_w, l.screen_h, data).expect("image")
    }

    /// Capture du prochain état distinct affiché.
    pub fn next_frame(&mut self) -> LumaFrame {
        let state = loop {
            let tick = self
                .bc
                .present(self.next_presentation)
                .expect("présentation");
            self.next_presentation += 1;
            let same = self
                .last_state
                .as_ref()
                .is_some_and(|s| Arc::ptr_eq(s, &tick.state));
            if !same {
                break tick.state;
            }
        };
        self.last_state = Some(Arc::clone(&state));
        let seq = self.seq;
        self.seq += 1;
        let mut f = match self.channel.is_some() {
            true => {
                let img = self.linear(&state);
                let ch = self.channel.as_ref().expect("canal");
                ch.capture_once(&StaticScreen(img), 0.0, seq)
                    .expect("capture")
            }
            false => {
                self.modulator.render(&state);
                let l = self.layout;
                let mut data = vec![0u8; l.gray_len().expect("taille")];
                self.modulator.write_gray(&l, &mut data).expect("rendu");
                LumaFrame {
                    seq,
                    width: l.screen_w,
                    height: l.screen_h,
                    stride: l.screen_w,
                    data,
                    timestamp_ns: 0,
                    exposure_ns: 0,
                    readout_ns: 0,
                }
            }
        };
        // Horodatage capteur : une image tous les 1/30 s (cadence de la caméra simulée).
        f.timestamp_ns = 1_000_000_000 + seq * 33_333_333;
        f
    }
}

/// Plan Y avec `pad` octets de bourrage par ligne (row_stride = width + pad) ; la dernière
/// ligne n'est pas complétée, comme le plan Y de Camera2.
pub fn padded(f: &LumaFrame, pad: u32) -> (Vec<u8>, FrameInput) {
    let stride = f.width + pad;
    let len = ((f.height - 1) * stride + f.width) as usize;
    let mut out = vec![0xA5u8; len];
    for y in 0..f.height {
        let src = f.row(y).expect("ligne");
        let o = (y * stride) as usize;
        out[o..o + f.width as usize].copy_from_slice(src);
    }
    let mut input = input_of(f);
    input.row_stride = stride;
    (out, input)
}

/// Plan tourné de 90° dans le sens antihoraire, avec `rotationDeg = 90` : c'est la situation
/// Camera2 d'un capteur d'orientation 90° (l'affichage tourne le plan de 90° dans le sens
/// horaire pour le redresser). Le plan fourni fait `height × width` ; après la rotation
/// d'affichage, on retrouve exactement l'image d'origine.
pub fn rotated90(f: &LumaFrame) -> (Vec<u8>, FrameInput) {
    let (w, h) = (f.width as usize, f.height as usize);
    // Plan de sortie : largeur h, hauteur w ; (x', y') = (y, w − 1 − x).
    let mut out = vec![0u8; w * h];
    for y in 0..h {
        let src = f.row(y as u32).expect("ligne");
        for (x, &v) in src.iter().enumerate() {
            out[(w - 1 - x) * h + y] = v;
        }
    }
    let mut input = input_of(f);
    input.width = f.height;
    input.height = f.width;
    input.row_stride = f.height;
    input.rotation_deg = 90;
    (out, input)
}

pub fn input_of(f: &LumaFrame) -> FrameInput {
    FrameInput {
        width: f.width,
        height: f.height,
        row_stride: f.stride,
        pixel_stride: 1,
        rotation_deg: 0,
        timestamp_ns: Some(f.timestamp_ns),
        exposure_ns: Some(8_333_333),
        iso: Some(100),
        frame_duration_ns: Some(33_333_333),
        readout_skew_ns: Some(20_000_000),
    }
}

/// Remet une image ; si la file d'ingestion est pleine, attend et réessaie (un test veut une
/// progression déterministe ; une vraie caméra perdrait simplement ces paquets).
pub fn feed(s: &NativeSession, plane: &[u8], input: &FrameInput) -> i32 {
    loop {
        let rc = s.process_frame(plane, input);
        if rc != codes::E_BACKLOG_FULL {
            return rc;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Instantané JSON analysé.
pub fn snap(s: &NativeSession) -> serde_json::Value {
    serde_json::from_str(&s.snapshot_json().expect("instantané")).expect("JSON")
}

/// Attend qu'une condition sur l'instantané devienne vraie (délai en secondes).
pub fn wait_for(
    s: &NativeSession,
    secs: u64,
    mut cond: impl FnMut(&serde_json::Value) -> bool,
) -> serde_json::Value {
    let t = Instant::now();
    loop {
        let v = snap(s);
        if cond(&v) {
            return v;
        }
        if t.elapsed() > Duration::from_secs(secs) {
            panic!("délai dépassé ; dernier instantané : {v:#}");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub fn state(v: &serde_json::Value) -> &str {
    v["state"].as_str().unwrap_or("?")
}
