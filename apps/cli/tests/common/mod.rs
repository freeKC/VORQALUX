//! Outils partagés des tests de bout en bout : répertoires temporaires, fichiers
//! pseudo-aléatoires déterministes, lancement du binaire `vorqalux-lab` en sous-processus.

#![allow(dead_code)]

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

use sha2::{Digest, Sha256};
use vorqalux_cli::common::{hex, SplitMix64};

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// Répertoire temporaire propre à un test (sous CARGO_TARGET_TMPDIR), recréé vide.
pub fn temp_dir(label: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("vq-cli-{label}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("répertoire temporaire");
    dir
}

/// Écrit `len` octets pseudo-aléatoires (graine `seed`) en flux ; rend le SHA-256 hexadécimal.
pub fn random_file(path: &Path, len: u64, seed: u64) -> String {
    let mut w = BufWriter::with_capacity(1 << 20, File::create(path).expect("création"));
    let mut rng = SplitMix64(seed);
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut left = len;
    while left > 0 {
        let n = left.min(buf.len() as u64) as usize;
        rng.fill(&mut buf[..n]);
        h.update(&buf[..n]);
        w.write_all(&buf[..n]).expect("écriture");
        left -= n as u64;
    }
    w.flush().expect("flush");
    let mut out = [0u8; 32];
    out.copy_from_slice(&h.finalize());
    hex(&out)
}

/// Chemin du binaire compilé avec les tests (même profil que les tests).
pub fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_vorqalux-lab"))
}

/// Lance `vorqalux-lab args…` et attend la fin.
pub fn run(args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .output()
        .expect("lancement du binaire vorqalux-lab")
}

/// Lance la commande, exige le code `code`, rend le JSON de la sortie standard.
pub fn run_json(args: &[&str], code: i32) -> serde_json::Value {
    let out = run(args);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        out.status.code(),
        Some(code),
        "vorqalux-lab {args:?}\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}"
    );
    serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("JSON invalide ({e}) : {stdout}"))
}

/// Chemin en chaîne (les arguments du binaire sont des chaînes).
pub fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// Racine du dépôt (deux niveaux au-dessus de la crate).
pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("racine du dépôt")
        .to_path_buf()
}

/// Quantile empirique (méthode du rang le plus proche) d'un échantillon trié.
pub fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let rank = (q * sorted.len() as f64).ceil().max(1.0) as usize;
    sorted[rank.min(sorted.len()) - 1]
}
