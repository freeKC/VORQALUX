//! Préparation d'un fichier en thread de fond (SHA-256 + Merkle + manifeste + plan RaptorQ),
//! avec progression réelle (octets lus) et annulation.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

use serde::Serialize;
use vq_sched::{Geometry, TxConfig, TxError, TxSession};

/// Description d'un fichier préparé (côté émetteur uniquement).
#[derive(Debug, Clone, Serialize)]
pub struct FileInfo {
    pub path: PathBuf,
    /// Nom porté par le manifeste.
    pub name: String,
    pub size: u64,
    pub sha256_hex: String,
    pub merkle_root_hex: String,
    pub manifest_id_hex: String,
    pub chunk_count: u32,
    pub k: u32,
    pub r: u32,
    pub prepare_seconds: f64,
    #[serde(skip)]
    pub geometry: Geometry,
}

impl FileInfo {
    pub fn from_session(path: &Path, s: &TxSession, seconds: f64) -> FileInfo {
        let m = s.manifest();
        let g = *s.geometry();
        FileInfo {
            path: path.to_path_buf(),
            name: m.name.clone(),
            size: m.file_size,
            sha256_hex: hex(&m.file_sha256),
            merkle_root_hex: hex(&m.merkle_root),
            manifest_id_hex: hex(s.manifest_id()),
            chunk_count: g.chunk_count(),
            k: g.k(),
            r: g.repair_count(),
            prepare_seconds: seconds,
            geometry: g,
        }
    }

    /// manifest_id abrégé (16 premiers chiffres hexadécimaux).
    pub fn manifest_id_short(&self) -> &str {
        &self.manifest_id_hex[..16.min(self.manifest_id_hex.len())]
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Vrai si `a` et `b` désignent le même fichier : chemins canoniques s'ils existent tous deux,
/// sinon chemins absolus normalisés (casse ignorée sous Windows). Limite : deux liens physiques
/// distincts vers un même fichier ne sont pas reconnus.
pub fn same_file(a: &Path, b: &Path) -> bool {
    if let (Ok(x), Ok(y)) = (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        return x == y;
    }
    match (std::path::absolute(a), std::path::absolute(b)) {
        (Ok(x), Ok(y)) if cfg!(windows) => {
            x.to_string_lossy().to_lowercase() == y.to_string_lossy().to_lowercase()
        }
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Résultat d'une préparation.
pub type PrepResult = Result<(TxSession, FileInfo), String>;

/// Travail de préparation en cours.
pub struct PrepJob {
    pub path: PathBuf,
    pub done: Arc<AtomicU64>,
    pub total: Arc<AtomicU64>,
    cancel: Arc<AtomicBool>,
    result: Arc<Mutex<Option<PrepResult>>>,
    handle: Option<JoinHandle<()>>,
    pub started: Instant,
}

impl PrepJob {
    /// Lance la préparation ; `wake` est appelé à chaque étape de progression notable et à la fin.
    pub fn spawn(path: PathBuf, wake: Arc<dyn Fn() + Send + Sync>) -> PrepJob {
        let done = Arc::new(AtomicU64::new(0));
        let total = Arc::new(AtomicU64::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let result = Arc::new(Mutex::new(None));
        let handle = {
            let (done, total, cancel, result, path) = (
                done.clone(),
                total.clone(),
                cancel.clone(),
                result.clone(),
                path.clone(),
            );
            std::thread::Builder::new()
                .name("vq-tx-prepare".into())
                .spawn(move || {
                    let t = Instant::now();
                    let mut last_wake = Instant::now();
                    let r = TxSession::open(
                        &path,
                        &TxConfig::default(),
                        &mut |d, n| {
                            done.store(d, Ordering::Relaxed);
                            total.store(n, Ordering::Relaxed);
                            if last_wake.elapsed().as_millis() >= 100 {
                                last_wake = Instant::now();
                                wake();
                            }
                        },
                        &cancel,
                    );
                    let r = match r {
                        Ok(s) => {
                            let info = FileInfo::from_session(&path, &s, t.elapsed().as_secs_f64());
                            Ok((s, info))
                        }
                        Err(TxError::Cancelled) => Err("préparation annulée".into()),
                        Err(e) => Err(e.to_string()),
                    };
                    if let Ok(mut slot) = result.lock() {
                        *slot = Some(r);
                    }
                    wake();
                })
                .ok()
        };
        PrepJob {
            path,
            done,
            total,
            cancel,
            result,
            handle,
            started: Instant::now(),
        }
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Fraction lue (0..1) ; `None` tant que la taille n'est pas connue.
    pub fn fraction(&self) -> Option<f32> {
        let t = self.total.load(Ordering::Relaxed);
        (t > 0).then(|| self.done.load(Ordering::Relaxed) as f32 / t as f32)
    }

    /// Résultat si terminé.
    pub fn take_result(&mut self) -> Option<PrepResult> {
        let r = self.result.lock().ok()?.take()?;
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        Some(r)
    }
}

impl Drop for PrepJob {
    fn drop(&mut self) {
        self.cancel();
    }
}
