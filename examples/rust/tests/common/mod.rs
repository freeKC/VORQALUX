//! Aides des tests des exemples : données déterministes, dossiers temporaires, SHA-256 calculé
//! par la façade d'émission (préparation du fichier), sans dépendance de plus.

#![allow(dead_code)] // chaque fichier de test n'emploie qu'une partie des aides

use std::path::Path;
use std::sync::atomic::AtomicBool;

pub fn tempdir(prefix: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("vorqalux-examples-{prefix}-"))
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .expect("dossier temporaire")
}

/// `len` octets pseudo-aléatoires (xorshift64).
pub fn data(len: usize, seed: u64) -> Vec<u8> {
    let mut x = seed | 1;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 32) as u8
        })
        .collect()
}

/// SHA-256 du fichier tel que l'émetteur le prépare (celui que porte le manifeste).
pub fn sha256_of_tx(path: &Path) -> [u8; 32] {
    let session = vorqalux_tx::TxSession::open(
        path,
        &vorqalux_tx::TxConfig::default(),
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .expect("préparation");
    session.prepared().file_sha256
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
