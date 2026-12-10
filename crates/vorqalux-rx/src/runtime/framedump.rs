//! Enregistreur d'images caméra : diagnostic **opt-in**, désactivé par défaut, purement local.
//!
//! Sur demande de l'application (`nativeStartFrameDump`), une image démodulée sur `every_n` est
//! copiée (plan Y sans le remplissage de fin de ligne) et écrite dans un dossier local en PGM
//! binaire (`P5`, 8 bits), avec une ligne par image dans `frames.jsonl` : dimensions, rotation,
//! horodatage capteur, pose, ISO et résultat de la démodulation de cette image.
//!
//! # Règles du thread caméra
//!
//! Le thread caméra n'écrit jamais sur disque et n'attend jamais : il copie le plan dans un
//! tampon d'une petite réserve recyclée (au plus [`QUEUE_SLOTS`] + 1 tampons alloués pour toute
//! la durée de l'enregistrement), puis le dépose par `try_send` dans un canal borné vers le
//! thread d'écriture `vq-frame-dump`. Canal plein ou aucun tampon libre : l'image est abandonnée
//! et comptée (`dropped_full`). Les plafonds en nombre d'images et en octets sont stricts : les
//! octets sont réservés avant l'envoi (PGM + [`JSONL_RESERVE`] octets pour la ligne JSONL), si
//! bien que le total écrit ne peut jamais dépasser `max_bytes`. `max_bytes` est fixé par
//! l'application (budget restant : cumul des enregistrements présents et espace libre), borné
//! par [`MAX_BYTES`].
//!
//! Les images contiennent ce que la caméra voit, donc l'écran émetteur (et visuellement les
//! données transmises) : rien n'est envoyé nulle part, l'utilisateur rapatrie ou supprime le
//! dossier lui-même.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use serde::Serialize;
use vq_phy::demod::{CaptureReport, CaptureStatus};

use super::error::FfiError;
use super::frame::FrameInput;
use super::util::lock;

/// Tampons en attente d'écriture au plus (canal borné).
pub const QUEUE_SLOTS: usize = 3;
/// Plafond strict d'octets d'un enregistrement (PGM + JSONL) : un budget demandé plus grand y
/// est ramené.
pub const MAX_BYTES: u64 = 1 << 30;
/// Plafond du nombre d'images demandé.
pub const MAX_FRAMES: u32 = 10_000;
/// Plus grand pas d'échantillonnage accepté (une image sur N).
pub const MAX_EVERY_N: u32 = 100_000;
/// Octets réservés par image pour sa ligne de `frames.jsonl` (une ligne en fait moins de 700).
pub const JSONL_RESERVE: u64 = 1024;
/// Nom de l'index des images.
pub const INDEX_FILE: &str = "frames.jsonl";

/// Résultat de la démodulation d'une image, recopié dans `frames.jsonl`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct FrameResult {
    /// `locked` (écran localisé) ou `no_screen`.
    pub status: &'static str,
    /// Marqueurs ArUco identifiés dans l'image.
    pub markers_found: u8,
    /// Masque des marqueurs utilisés pour le verrouillage (bit i = ID i), si verrouillé.
    pub markers_mask: Option<u8>,
    /// Paquets à CRC valide par voie (B, H, V, D).
    pub packets_valid: [u8; 4],
    /// Tuiles où RS + CRC a été tenté, par voie.
    pub tiles_attempted: [u8; 4],
    /// Tuiles où la voie est active (pilotes), par voie.
    pub tiles_active: [u8; 4],
    /// Taille projetée d'une macro-cellule (pixels capteur), si verrouillé.
    pub macro_cell_px: Option<f64>,
    /// Durée mesurée de la démodulation de cette image (ms).
    pub proc_ms: f64,
}

impl FrameResult {
    pub fn of(report: &CaptureReport, proc_ns: u64) -> FrameResult {
        let lanes = &report.lanes;
        FrameResult {
            status: match report.status {
                CaptureStatus::Locked => "locked",
                CaptureStatus::NoScreen { .. } => "no_screen",
                CaptureStatus::InvalidInput(_) => "invalid",
            },
            markers_found: u8::try_from(report.markers.len()).unwrap_or(u8::MAX),
            markers_mask: report.lock.map(|l| l.markers_mask),
            packets_valid: std::array::from_fn(|i| lanes[i].crc_ok),
            tiles_attempted: std::array::from_fn(|i| lanes[i].tiles_attempted),
            tiles_active: std::array::from_fn(|i| lanes[i].tiles_active),
            macro_cell_px: report.lock.map(|l| l.macro_cell_px),
            proc_ms: proc_ns as f64 / 1e6,
        }
    }
}

/// Ligne de `frames.jsonl`.
#[derive(Debug, Clone, Serialize)]
struct IndexLine<'a> {
    index: u64,
    file: &'a str,
    /// Numéro de l'image démodulée dans la session native (`FrameMeta::seq`).
    frame_seq: u64,
    /// Instant de la démodulation (ms depuis la création du handle).
    session_ms: u64,
    width: u32,
    height: u32,
    rotation_deg: u16,
    sensor_timestamp_ns: Option<u64>,
    exposure_ns: Option<u64>,
    iso: Option<u32>,
    frame_duration_ns: Option<u64>,
    readout_skew_ns: Option<u64>,
    demod: FrameResult,
}

/// Image à écrire (tampon possédé, rendu à la réserve après écriture).
struct Job {
    index: u64,
    frame_seq: u64,
    session_ms: u64,
    input: FrameInput,
    result: FrameResult,
    data: Vec<u8>,
}

/// Compteurs tenus par le thread d'écriture.
#[derive(Default)]
struct WriterShared {
    written: AtomicU64,
    bytes_written: AtomicU64,
    write_failures: AtomicU64,
    error: Mutex<Option<String>>,
}

/// État d'un enregistrement (instantané JSON, champ `frame_dump`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DumpStatus {
    /// Enregistrement en cours (sinon : bilan du dernier, arrêté).
    pub active: bool,
    /// Nom du dossier (dernier composant seulement, jamais le chemin complet).
    pub dir_name: String,
    pub every_n: u32,
    pub max_frames: u32,
    pub max_bytes: u64,
    /// Images démodulées vues depuis le début de l'enregistrement.
    pub seen: u64,
    /// Images retenues et confiées au thread d'écriture.
    pub queued: u64,
    /// Images écrites (PGM + ligne JSONL).
    pub written: u64,
    pub bytes_written: u64,
    /// Images échantillonnées abandonnées : canal plein ou aucun tampon libre.
    pub dropped_full: u64,
    /// Images échantillonnées non retenues : plafond d'images ou d'octets atteint.
    pub skipped_cap: u64,
    /// Images perdues par une erreur d'écriture.
    pub write_failures: u64,
    /// Plafond atteint : plus aucune image ne sera retenue.
    pub limit_reached: bool,
    pub error: Option<String>,
}

/// Enregistreur actif.
pub struct FrameDumper {
    dir: PathBuf,
    every_n: u32,
    max_frames: u32,
    max_bytes: u64,
    seen: u64,
    queued: u64,
    reserved_bytes: u64,
    dropped_full: u64,
    skipped_cap: u64,
    limit_reached: bool,
    tx: Option<SyncSender<Job>>,
    free: Receiver<Vec<u8>>,
    /// Tampon refusé par un canal plein, réutilisé à l'image suivante.
    spare: Option<Vec<u8>>,
    allocated: usize,
    shared: Arc<WriterShared>,
    thread: Option<JoinHandle<()>>,
}

/// Octets d'un PGM `P5` de `w`×`h` (en-tête compris).
pub fn pgm_len(w: u32, h: u32) -> u64 {
    pgm_header(w, h).len() as u64 + u64::from(w) * u64::from(h)
}

fn pgm_header(w: u32, h: u32) -> String {
    format!("P5\n{w} {h}\n255\n")
}

/// Nom du fichier de l'image `index`.
pub fn frame_file_name(index: u64) -> String {
    format!("frame_{index:06}.pgm")
}

/// Copie le plan Y décrit par `input` (déjà validé contre `plane`) dans `out`, sans le
/// remplissage de fin de ligne : `width × height` octets. `false` si la géométrie ne tient pas
/// dans le tampon (aucune copie partielle n'est alors conservée).
pub fn copy_plane(plane: &[u8], input: &FrameInput, out: &mut Vec<u8>) -> bool {
    out.clear();
    let (w, h) = (input.width as usize, input.height as usize);
    let (rs, ps) = (input.row_stride as usize, input.pixel_stride as usize);
    let Some(total) = w.checked_mul(h) else {
        return false;
    };
    out.reserve(total);
    for y in 0..h {
        let Some(start) = y.checked_mul(rs) else {
            out.clear();
            return false;
        };
        if ps == 1 {
            match start.checked_add(w).and_then(|end| plane.get(start..end)) {
                Some(row) => out.extend_from_slice(row),
                None => {
                    out.clear();
                    return false;
                }
            }
        } else {
            for x in 0..w {
                match x
                    .checked_mul(ps)
                    .and_then(|o| o.checked_add(start))
                    .and_then(|i| plane.get(i))
                {
                    Some(&v) => out.push(v),
                    None => {
                        out.clear();
                        return false;
                    }
                }
            }
        }
    }
    true
}

impl FrameDumper {
    /// Démarre un enregistrement dans `dir` (créé si absent ; `frames.jsonl` remplacé) : au plus
    /// `max_frames` images et `min(max_bytes, MAX_BYTES)` octets ; `max_bytes` nul refusé.
    pub fn start(
        dir: &Path,
        every_n: u32,
        max_frames: u32,
        max_bytes: u64,
    ) -> Result<FrameDumper, FfiError> {
        Self::start_with(dir, every_n, max_frames, max_bytes, Duration::ZERO)
    }

    /// Variante avec lenteur d'écriture simulée (tests).
    pub(crate) fn start_with(
        dir: &Path,
        every_n: u32,
        max_frames: u32,
        max_bytes: u64,
        write_delay: Duration,
    ) -> Result<FrameDumper, FfiError> {
        if every_n == 0 || every_n > MAX_EVERY_N {
            return Err(FfiError::InvalidArgument(format!(
                "everyN = {every_n} : attendu 1..={MAX_EVERY_N}"
            )));
        }
        if max_frames == 0 || max_frames > MAX_FRAMES {
            return Err(FfiError::InvalidArgument(format!(
                "maxFrames = {max_frames} : attendu 1..={MAX_FRAMES}"
            )));
        }
        if max_bytes == 0 {
            return Err(FfiError::InvalidArgument(
                "maxBytes = 0 : aucun budget disque pour les images".into(),
            ));
        }
        let max_bytes = max_bytes.min(MAX_BYTES);
        std::fs::create_dir_all(dir)
            .map_err(|e| FfiError::io("création du dossier d'images", e))?;
        let index = File::create(dir.join(INDEX_FILE))
            .map_err(|e| FfiError::io("création de frames.jsonl", e))?;
        let (tx, rx) = sync_channel::<Job>(QUEUE_SLOTS);
        let (free_tx, free_rx) = channel::<Vec<u8>>();
        let shared = Arc::new(WriterShared::default());
        let worker = Arc::clone(&shared);
        let out_dir = dir.to_path_buf();
        let thread = std::thread::Builder::new()
            .name("vq-frame-dump".into())
            .spawn(move || writer_loop(&out_dir, index, rx, free_tx, &worker, write_delay))
            .map_err(|e| FfiError::io("création du thread d'écriture d'images", e))?;
        Ok(FrameDumper {
            dir: dir.to_path_buf(),
            every_n,
            max_frames,
            max_bytes,
            seen: 0,
            queued: 0,
            reserved_bytes: 0,
            dropped_full: 0,
            skipped_cap: 0,
            limit_reached: false,
            tx: Some(tx),
            free: free_rx,
            spare: None,
            allocated: 0,
            shared,
            thread: Some(thread),
        })
    }

    /// Propose une image démodulée (thread caméra) : échantillonnage, plafonds, copie et dépôt
    /// non bloquant. Rend `true` si l'image a été confiée au thread d'écriture.
    pub fn offer(
        &mut self,
        plane: &[u8],
        input: &FrameInput,
        frame_seq: u64,
        session_ms: u64,
        result: FrameResult,
    ) -> bool {
        self.seen += 1;
        if (self.seen - 1) % u64::from(self.every_n) != 0 {
            return false;
        }
        let need = pgm_len(input.width, input.height).saturating_add(JSONL_RESERVE);
        if self.queued >= u64::from(self.max_frames)
            || self.reserved_bytes.saturating_add(need) > self.max_bytes
        {
            self.limit_reached = true;
            self.skipped_cap += 1;
            return false;
        }
        let Some(tx) = self.tx.as_ref() else {
            return false;
        };
        let buf = self.spare.take().or_else(|| self.free.try_recv().ok());
        let mut buf = match buf {
            Some(b) => b,
            None if self.allocated < QUEUE_SLOTS + 1 => {
                self.allocated += 1;
                Vec::new()
            }
            None => {
                self.dropped_full += 1;
                return false;
            }
        };
        if !copy_plane(plane, input, &mut buf) {
            self.spare = Some(buf);
            return false;
        }
        let job = Job {
            index: self.queued,
            frame_seq,
            session_ms,
            input: *input,
            result,
            data: buf,
        };
        match tx.try_send(job) {
            Ok(()) => {
                self.queued += 1;
                self.reserved_bytes += need;
                if self.queued >= u64::from(self.max_frames) {
                    self.limit_reached = true;
                }
                true
            }
            Err(TrySendError::Full(job)) => {
                self.spare = Some(job.data);
                self.dropped_full += 1;
                false
            }
            Err(TrySendError::Disconnected(job)) => {
                self.spare = Some(job.data);
                self.shared.write_failures.fetch_add(1, Ordering::Relaxed);
                false
            }
        }
    }

    /// État courant.
    pub fn status(&self) -> DumpStatus {
        DumpStatus {
            active: self.tx.is_some(),
            dir_name: self
                .dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            every_n: self.every_n,
            max_frames: self.max_frames,
            max_bytes: self.max_bytes,
            seen: self.seen,
            queued: self.queued,
            written: self.shared.written.load(Ordering::Acquire),
            bytes_written: self.shared.bytes_written.load(Ordering::Acquire),
            dropped_full: self.dropped_full,
            skipped_cap: self.skipped_cap,
            write_failures: self.shared.write_failures.load(Ordering::Acquire),
            limit_reached: self.limit_reached,
            error: lock(&self.shared.error).clone(),
        }
    }

    /// Arrête l'enregistrement : les images déjà confiées sont écrites (au plus
    /// [`QUEUE_SLOTS`] + 1), puis le thread d'écriture se termine. Rend le bilan.
    pub fn stop(mut self) -> DumpStatus {
        self.tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        self.status()
    }
}

impl Drop for FrameDumper {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn writer_loop(
    dir: &Path,
    index: File,
    rx: Receiver<Job>,
    free: Sender<Vec<u8>>,
    shared: &WriterShared,
    write_delay: Duration,
) {
    let mut index = BufWriter::new(index);
    let mut failed = false;
    for job in rx {
        if !write_delay.is_zero() {
            std::thread::sleep(write_delay);
        }
        if failed {
            shared.write_failures.fetch_add(1, Ordering::Relaxed);
        } else {
            match write_job(dir, &mut index, &job) {
                Ok(bytes) => {
                    shared.written.fetch_add(1, Ordering::Release);
                    shared.bytes_written.fetch_add(bytes, Ordering::Release);
                }
                Err(e) => {
                    // Disque plein ou dossier supprimé : on cesse d'écrire, sans réessayer.
                    failed = true;
                    shared.write_failures.fetch_add(1, Ordering::Relaxed);
                    *lock(&shared.error) = Some(e);
                }
            }
        }
        let _ = free.send(job.data);
    }
    let _ = index.flush();
}

/// Écrit le PGM puis la ligne d'index ; rend les octets écrits.
fn write_job(dir: &Path, index: &mut BufWriter<File>, job: &Job) -> Result<u64, String> {
    let i = &job.input;
    let name = frame_file_name(job.index);
    let header = pgm_header(i.width, i.height);
    let path = dir.join(&name);
    let mut f =
        BufWriter::new(File::create(&path).map_err(|e| format!("[IO] création de {name} : {e}"))?);
    f.write_all(header.as_bytes())
        .and_then(|()| f.write_all(&job.data))
        .and_then(|()| f.flush())
        .map_err(|e| format!("[IO] écriture de {name} : {e}"))?;
    let line = IndexLine {
        index: job.index,
        file: &name,
        frame_seq: job.frame_seq,
        session_ms: job.session_ms,
        width: i.width,
        height: i.height,
        rotation_deg: i.rotation_deg,
        sensor_timestamp_ns: i.timestamp_ns,
        exposure_ns: i.exposure_ns,
        iso: i.iso,
        frame_duration_ns: i.frame_duration_ns,
        readout_skew_ns: i.readout_skew_ns,
        demod: job.result,
    };
    let mut text =
        serde_json::to_string(&line).map_err(|e| format!("[INTERNAL] frames.jsonl : {e}"))?;
    text.push('\n');
    if text.len() as u64 > JSONL_RESERVE {
        return Err(format!(
            "[INTERNAL] ligne frames.jsonl de {} octets au-delà de la réserve",
            text.len()
        ));
    }
    index
        .write_all(text.as_bytes())
        .and_then(|()| index.flush())
        .map_err(|e| format!("[IO] écriture de frames.jsonl : {e}"))?;
    Ok(header.len() as u64 + job.data.len() as u64 + text.len() as u64)
}

/// Relit un PGM `P5` 8 bits écrit par cet enregistreur : (largeur, hauteur, pixels).
pub fn read_pgm(bytes: &[u8]) -> Option<(u32, u32, &[u8])> {
    let mut fields = Vec::with_capacity(4);
    let mut pos = 0usize;
    while fields.len() < 4 {
        while bytes.get(pos)?.is_ascii_whitespace() {
            pos += 1;
        }
        let start = pos;
        while !bytes.get(pos)?.is_ascii_whitespace() {
            pos += 1;
        }
        fields.push(std::str::from_utf8(&bytes[start..pos]).ok()?);
    }
    pos += 1; // un seul blanc après la valeur maximale
    if fields[0] != "P5" || fields[3] != "255" {
        return None;
    }
    let w: u32 = fields[1].parse().ok()?;
    let h: u32 = fields[2].parse().ok()?;
    let n = usize::try_from(u64::from(w) * u64::from(h)).ok()?;
    let data = bytes.get(pos..pos.checked_add(n)?)?;
    (pos + n == bytes.len()).then_some((w, h, data))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn input(w: u32, h: u32, rs: u32) -> FrameInput {
        FrameInput {
            width: w,
            height: h,
            row_stride: rs,
            pixel_stride: 1,
            rotation_deg: 90,
            timestamp_ns: Some(123_456_789),
            exposure_ns: Some(8_333_333),
            iso: Some(400),
            frame_duration_ns: Some(33_333_333),
            readout_skew_ns: None,
        }
    }

    /// Plan Y avec remplissage de fin de ligne (0xA5) et dernière ligne non complétée.
    fn plane(w: u32, h: u32, rs: u32, seed: u8) -> (Vec<u8>, Vec<u8>) {
        let (w, h, rs) = (w as usize, h as usize, rs as usize);
        let mut p = vec![0xA5u8; (h - 1) * rs + w];
        let mut expected = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let v = (x as u8).wrapping_mul(3) ^ (y as u8).wrapping_mul(7) ^ seed;
                p[y * rs + x] = v;
                expected.push(v);
            }
        }
        (p, expected)
    }

    fn result() -> FrameResult {
        FrameResult {
            status: "locked",
            markers_found: 4,
            markers_mask: Some(15),
            packets_valid: [18, 17, 16, 15],
            tiles_attempted: [18, 18, 18, 18],
            tiles_active: [18, 18, 18, 18],
            macro_cell_px: Some(5.25),
            proc_ms: 21.5,
        }
    }

    fn tmp(label: &str) -> tempfile::TempDir {
        let base = std::path::PathBuf::from("D:/dev/VORQALUX/work/ffi-tests");
        let base = if std::fs::create_dir_all(&base).is_ok() {
            base
        } else {
            std::env::temp_dir()
        };
        tempfile::Builder::new()
            .prefix(&format!("vqdump-{label}-"))
            .tempdir_in(base)
            .expect("répertoire temporaire")
    }

    #[test]
    fn copy_removes_stride_and_pgm_reads_back_identical() {
        let (w, h, rs) = (37u32, 11u32, 64u32);
        let (p, expected) = plane(w, h, rs, 9);
        let mut out = Vec::new();
        assert!(copy_plane(&p, &input(w, h, rs), &mut out));
        assert_eq!(out, expected);
        // Tampon trop court d'un octet : refus, rien de partiel.
        assert!(!copy_plane(&p[..p.len() - 1], &input(w, h, rs), &mut out));
        assert!(out.is_empty());
        // pixel_stride 2 (plan entrelacé).
        let mut i2 = input(3, 2, 8);
        i2.pixel_stride = 2;
        let src = [1u8, 0, 2, 0, 3, 0, 0, 0, 4, 0, 5, 0, 6];
        assert!(copy_plane(&src, &i2, &mut out));
        assert_eq!(out, vec![1, 2, 3, 4, 5, 6]);

        let dir = tmp("pgm");
        let mut d = FrameDumper::start(dir.path(), 1, 5, MAX_BYTES).expect("start");
        assert!(d.offer(&p, &input(w, h, rs), 7, 1_000, result()));
        let st = d.stop();
        assert_eq!((st.queued, st.written, st.dropped_full), (1, 1, 0));
        assert!(!st.active);
        let bytes = std::fs::read(dir.path().join(frame_file_name(0))).expect("pgm");
        assert_eq!(bytes.len() as u64, pgm_len(w, h));
        let (rw, rh, data) = read_pgm(&bytes).expect("PGM valide");
        assert_eq!((rw, rh), (w, h));
        assert_eq!(
            data,
            &expected[..],
            "PGM relu identique au plan sans stride"
        );
        let idx = std::fs::read_to_string(dir.path().join(INDEX_FILE)).expect("index");
        let v: serde_json::Value = serde_json::from_str(idx.lines().next().unwrap()).unwrap();
        assert_eq!(v["file"], "frame_000000.pgm");
        assert_eq!(v["width"], 37);
        assert_eq!(v["rotation_deg"], 90);
        assert_eq!(v["exposure_ns"], 8_333_333);
        assert_eq!(v["iso"], 400);
        assert_eq!(v["sensor_timestamp_ns"], 123_456_789);
        assert_eq!(v["frame_seq"], 7);
        assert_eq!(v["demod"]["status"], "locked");
        assert_eq!(
            v["demod"]["packets_valid"],
            serde_json::json!([18, 17, 16, 15])
        );
        assert_eq!(st.bytes_written, pgm_len(w, h) + idx.len() as u64);
    }

    #[test]
    fn sampling_and_frame_cap_are_strict() {
        let (w, h, rs) = (16u32, 8u32, 16u32);
        let (p, _) = plane(w, h, rs, 1);
        let dir = tmp("cap");
        let mut d = FrameDumper::start(dir.path(), 3, 4, MAX_BYTES).expect("start");
        let mut accepted = 0;
        for k in 0..40u64 {
            if d.offer(&p, &input(w, h, rs), k, k, result()) {
                accepted += 1;
            }
            // Laisse le thread d'écriture rendre les tampons (aucun abandon attendu ici).
            std::thread::sleep(Duration::from_millis(2));
        }
        let st = d.stop();
        assert_eq!(accepted, 4);
        assert_eq!(st.seen, 40);
        assert_eq!(st.written, 4);
        assert!(st.limit_reached);
        // Images échantillonnées 0, 3, 6, 9 retenues ; 12..39 (10 images) refusées par plafond.
        assert_eq!(st.skipped_cap, 10);
        let pgms = std::fs::read_dir(dir.path())
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .path()
                    .extension()
                    .is_some_and(|x| x == "pgm")
            })
            .count();
        assert_eq!(pgms, 4);
        let idx = std::fs::read_to_string(dir.path().join(INDEX_FILE)).unwrap();
        let seqs: Vec<u64> = idx
            .lines()
            .map(|l| {
                serde_json::from_str::<serde_json::Value>(l).unwrap()["frame_seq"]
                    .as_u64()
                    .unwrap()
            })
            .collect();
        assert_eq!(seqs, vec![0, 3, 6, 9]);
        // Arguments hors bornes.
        assert!(FrameDumper::start(dir.path(), 0, 4, MAX_BYTES).is_err());
        assert!(FrameDumper::start(dir.path(), 1, 0, MAX_BYTES).is_err());
        assert!(FrameDumper::start(dir.path(), 1, MAX_FRAMES + 1, MAX_BYTES).is_err());
        assert!(FrameDumper::start(dir.path(), 1, 4, 0).is_err());
        // Budget au-delà du plafond natif : ramené au plafond.
        let big = FrameDumper::start(dir.path(), 1, 4, u64::MAX).expect("start");
        assert_eq!(big.stop().max_bytes, MAX_BYTES);
    }

    #[test]
    fn byte_cap_is_strict() {
        let (w, h, rs) = (100u32, 50u32, 128u32);
        let (p, _) = plane(w, h, rs, 2);
        let per = pgm_len(w, h) + JSONL_RESERVE;
        let dir = tmp("bytes");
        // Place pour 2 images et demie.
        let mut d = FrameDumper::start_with(dir.path(), 1, 100, per * 5 / 2, Duration::ZERO)
            .expect("start");
        for k in 0..10u64 {
            d.offer(&p, &input(w, h, rs), k, k, result());
            std::thread::sleep(Duration::from_millis(2));
        }
        let st = d.stop();
        assert_eq!(st.written, 2);
        assert!(st.limit_reached);
        assert_eq!(st.skipped_cap, 8);
        assert!(st.bytes_written <= per * 5 / 2);
        let on_disk: u64 = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().metadata().unwrap().len())
            .sum();
        assert_eq!(
            on_disk, st.bytes_written,
            "octets comptés = octets sur disque"
        );
    }

    #[test]
    fn slow_writer_never_blocks_the_camera_thread() {
        let (w, h, rs) = (640u32, 360u32, 704u32);
        let (p, _) = plane(w, h, rs, 3);
        let dir = tmp("slow");
        // Écriture artificiellement lente (200 ms par image) : le thread caméra ne doit
        // jamais attendre, les images en trop sont abandonnées et comptées.
        let mut d =
            FrameDumper::start_with(dir.path(), 1, 1_000, MAX_BYTES, Duration::from_millis(200))
                .expect("start");
        let mut worst = Duration::ZERO;
        for k in 0..50u64 {
            let t0 = Instant::now();
            d.offer(&p, &input(w, h, rs), k, k, result());
            worst = worst.max(t0.elapsed());
        }
        let mid = d.status();
        assert_eq!(mid.seen, 50);
        assert!(mid.queued <= (QUEUE_SLOTS + 1) as u64, "{mid:?}");
        assert_eq!(mid.queued + mid.dropped_full, 50, "{mid:?}");
        assert!(d.allocated <= QUEUE_SLOTS + 1, "réserve de tampons bornée");
        assert!(
            worst < Duration::from_millis(50),
            "offre la plus lente {worst:?} : le thread caméra a attendu"
        );
        let st = d.stop();
        assert_eq!(st.written, st.queued, "tout ce qui a été accepté est écrit");
    }

    #[test]
    fn write_error_is_reported_not_fatal() {
        let (w, h, rs) = (8u32, 4u32, 8u32);
        let (p, _) = plane(w, h, rs, 4);
        let dir = tmp("err");
        // Un dossier occupe le nom de la première image : sa création échoue.
        std::fs::create_dir_all(dir.path().join(frame_file_name(0))).unwrap();
        let mut d = FrameDumper::start(dir.path(), 1, 10, MAX_BYTES).expect("start");
        for k in 0..3u64 {
            d.offer(&p, &input(w, h, rs), k, k, result());
            std::thread::sleep(Duration::from_millis(5));
        }
        let st = d.stop();
        assert_eq!(st.written, 0, "{st:?}");
        assert_eq!(st.queued, 3);
        assert_eq!(
            st.write_failures, 3,
            "la première en erreur, les suivantes abandonnées"
        );
        assert!(
            st.error.as_deref().is_some_and(|e| e.starts_with("[IO]")),
            "{st:?}"
        );
    }
}
