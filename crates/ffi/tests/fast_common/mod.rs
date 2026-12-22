//! Outils des tests de la session rapide FF1 (lot L8) : jeux `vqlab-capture-1` écrits par la
//! caméra SYNTHÉTIQUE `fast-synth` de la CLI (canal `vq-sim` non calibré : SIMULATION, ces
//! tests valident la CHAÎNE LOGICIELLE, pas le canal optique), relecture en flux par le lecteur
//! de la CLI, rejeu dans une `FastSession` comme le ferait le fil caméra.

#![allow(dead_code)]

use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use vorqalux_cli::capture::{CaptureReader, FrameRecord};
use vorqalux_cli::fastsynth::{self, FastSynthOptions, FastSynthReport};
use vq_fast::ff1::Ff1Format;
use vq_ffi::session::fast::{FastFrame, FastSession, FastSnapshot, FastSubmit};

/// Un seul jeu synthétique lourd à la fois (disque, mémoire et processeur partagés).
static HEAVY: Mutex<()> = Mutex::new(());

pub fn heavy() -> std::sync::MutexGuard<'static, ()> {
    HEAVY.lock().unwrap_or_else(|e| e.into_inner())
}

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
        .prefix(&format!("vqffi-fast-{label}-"))
        .tempdir_in(dossier_essais::dossier_de_suite("ffi-tests"))
        .expect("répertoire temporaire")
}

/// Petit format des tests de la CLI (`apps/cli/tests/ff1_decode.rs`) : écran 1280 × 800, M = 8,
/// c = 2 ; capteur 1408 × 880 ; légère perspective.
pub fn small(capture: &Path, code: u8, size: u64, seed: u64) -> FastSynthOptions {
    let mut o = FastSynthOptions::new(capture.to_path_buf());
    o.format = Ff1Format {
        width: 1280,
        height: 800,
        module: 8,
        cell_px: 2,
        code,
    };
    o.sensor = Some((1408, 880));
    o.yaw_deg = 2.0;
    o.pitch_deg = -1.5;
    o.size = Some(size);
    o.seed = seed;
    o.gen_seed = seed ^ 0x5EED;
    o.initial_counter = Some(0x7FFF_FFF0);
    o
}

/// Écrit le jeu synthétique.
pub fn synth(o: &FastSynthOptions) -> FastSynthReport {
    fastsynth::run(o, &mut std::io::sink()).expect("fast-synth")
}

/// Jeu relu en flux (plan Y d'une image à la fois).
pub struct Replay {
    reader: CaptureReader,
    buf: Vec<u8>,
    pub width: usize,
    pub height: usize,
}

impl Replay {
    pub fn open(dir: &Path) -> Replay {
        let reader = CaptureReader::open(dir).expect("jeu");
        Replay {
            width: reader.meta.width,
            height: reader.meta.height,
            reader,
            buf: Vec::new(),
        }
    }

    /// Image suivante (enregistrement, plan Y) ; `None` en fin de jeu.
    pub fn next(&mut self) -> Option<(FrameRecord, &[u8])> {
        loop {
            let rec = self.reader.next_record().expect("lecture")?;
            let Ok(rec) = rec else { continue };
            if self.reader.read_luma(&rec, &mut self.buf).is_ok() {
                return Some((rec, &self.buf));
            }
            return None;
        }
    }
}

/// Soumet une image d'un jeu.
pub fn submit(s: &FastSession, rec: &FrameRecord, luma: &[u8], w: usize, h: usize) -> FastSubmit {
    s.submit(&FastFrame {
        luma,
        width: w as u32,
        height: h as u32,
        row_stride: w as u32,
        pixel_stride: 1,
        timestamp_ns: rec.sensor_timestamp_ns,
        frame_number: Some(rec.index),
        dropped_before: Some(rec.dropped_before.unwrap_or(0)),
    })
}

/// Soumet tout le jeu sans cadence (« cadence libre ») ; rend le nombre d'images soumises et
/// les comptes rendus.
pub fn submit_all(s: &FastSession, dir: &Path) -> Vec<FastSubmit> {
    let mut r = Replay::open(dir);
    let (w, h) = (r.width, r.height);
    let mut out = Vec::new();
    while let Some((rec, luma)) = r.next() {
        out.push(submit(s, &rec, luma, w, h));
    }
    out
}

/// Attend que toutes les images acceptées aient été traitées par le front (événements reçus) ;
/// rend le dernier instantané.
pub fn wait_processed(s: &FastSession, timeout: Duration) -> FastSnapshot {
    let t = Instant::now();
    loop {
        let v = s.snapshot().expect("instantané");
        let done = v.frames.processed + v.pipeline.counters.evicted_predicted_covered
            >= v.frames.accepted
            && v.pipeline.stats_age_ms.is_some();
        if done || t.elapsed() > timeout {
            return v;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Attend une condition sur l'instantané.
pub fn wait_for(
    s: &FastSession,
    timeout: Duration,
    mut cond: impl FnMut(&FastSnapshot) -> bool,
) -> FastSnapshot {
    let t = Instant::now();
    loop {
        let v = s.snapshot().expect("instantané");
        if cond(&v) || t.elapsed() > timeout {
            return v;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// SHA-256 (hex) d'un fichier.
pub fn sha256_file(p: &Path) -> String {
    vq_ffi::session::fast::sha256_file(p).expect("lecture")
}
