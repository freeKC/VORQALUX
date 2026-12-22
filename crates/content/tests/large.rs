//! Test lourd : préparation d'un grand fichier synthétique, débit et mémoire bornée.
//!
//! Commande exacte (Git Bash, depuis la racine du dépôt) :
//! ```text
//! source tools/env.sh && export CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/content && \
//!   cargo test -p vq-content --release --test large -- --ignored --nocapture
//! ```
//! Variables facultatives : `VQ_LARGE_DIR` (répertoire du fichier ; sinon `VQ_TEST_TMP`, sinon le
//! dossier de construction `CARGO_TARGET_TMPDIR`, jamais le dossier temporaire du système ; vide
//! = absente, relative = échec : `crates/testsupport/dossier_essais.rs` ; `D:/dev/VORQALUX/work`
//! sur le poste avec `tools/env.sh`) et `VQ_LARGE_MIB` (taille en Mio, défaut 1024).

mod common;
#[path = "../../testsupport/dossier_essais.rs"]
mod dossier_essais;

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use vq_content::{prepare, verify_record};

/// Pic de mémoire résidente du processus, en octets, si la plateforme permet de le lire sans
/// `unsafe` (interdit dans la crate).
fn peak_rss_bytes() -> Option<u64> {
    if cfg!(target_os = "linux") {
        let status = fs::read_to_string("/proc/self/status").ok()?;
        let line = status.lines().find(|l| l.starts_with("VmHWM:"))?;
        let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
        return Some(kib * 1024);
    }
    if cfg!(windows) {
        // Interrogation locale du gestionnaire de processus : aucun accès réseau.
        let out = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!("(Get-Process -Id {}).PeakWorkingSet64", std::process::id()),
            ])
            .output()
            .ok()?;
        return String::from_utf8_lossy(&out.stdout).trim().parse().ok();
    }
    None
}

struct RemoveOnDrop(PathBuf);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn large_dir() -> PathBuf {
    dossier_essais::dossier_de_volume("VQ_LARGE_DIR", Path::new(env!("CARGO_TARGET_TMPDIR")))
}

// > 60 s en debug et plusieurs secondes d'E/S en release : exécution manuelle uniquement.
#[test]
#[ignore = "lourd : cargo test -p vq-content --release --test large -- --ignored --nocapture"]
fn prepare_large_synthetic_file() {
    let mib: u64 = std::env::var("VQ_LARGE_MIB")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1024);
    let size = mib * 1024 * 1024 + 12_345; // reste non aligné : dernier chunk partiel
    let dir = large_dir();
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("vq-content-large-{}.bin", std::process::id()));
    let _guard = RemoveOnDrop(path.clone());

    // Génération en flux (tampon 1 Mio) : le fichier n'est jamais en RAM.
    let t = Instant::now();
    {
        let mut w = BufWriter::with_capacity(1 << 20, File::create(&path).unwrap());
        let block = common::pseudo_random(1 << 20, 0xB16);
        let mut written = 0u64;
        let mut k = 0u8;
        while written < size {
            let n = (size - written).min(block.len() as u64) as usize;
            // Variation par bloc pour que les chunks ne soient pas tous identiques.
            let mut b = block[..n].to_vec();
            b[0] = k;
            k = k.wrapping_add(1);
            w.write_all(&b).unwrap();
            written += n as u64;
        }
        w.flush().unwrap();
        w.get_ref().sync_all().unwrap();
    }
    let gen_s = t.elapsed().as_secs_f64();
    let rss_before = peak_rss_bytes();

    let cancel = AtomicBool::new(false);
    let mut last = 0u64;
    let t = Instant::now();
    let p = prepare(&path, &mut |done, _| last = done, &cancel).unwrap();
    let secs = t.elapsed().as_secs_f64();
    let rss_after = peak_rss_bytes();

    assert_eq!(p.file_size, size);
    assert_eq!(last, size);
    let mib_s = size as f64 / (1024.0 * 1024.0) / secs;
    println!(
        "taille {size} octets ({mib} Mio + 12345), C = {}, d = {}, arbre {} octets",
        p.chunk_count,
        p.depth(),
        p.tree_bytes()
    );
    println!("génération {gen_s:.2} s ; prepare {secs:.2} s = {mib_s:.0} Mio/s");
    println!(
        "pic RSS avant prepare : {:?} Mio ; après : {:?} Mio",
        rss_before.map(|b| b / (1024 * 1024)),
        rss_after.map(|b| b / (1024 * 1024))
    );

    // Mémoire bornée : l'arbre fait ~64 o/chunk ; le pic du processus doit rester très loin
    // de la taille du fichier (marge large pour le runtime de test et le tampon de génération).
    assert!(p.tree_bytes() <= 64 * p.chunk_count as usize + 64 * 33);
    if let Some(peak) = rss_after {
        assert!(
            peak < 128 * 1024 * 1024,
            "pic RSS {peak} octets pour un fichier de {size} octets"
        );
    } else {
        println!("pic RSS : NON MESURÉ sur cette plateforme");
    }

    // Contrôle ponctuel : premier, milieu et dernier records vérifiés.
    let mut file = File::open(&path).unwrap();
    for index in [0, p.chunk_count / 2, p.chunk_count - 1] {
        let rec = p.read_record(&mut file, index).unwrap();
        let len = p.chunk_len(index).unwrap();
        verify_record(&rec, index, len, p.depth(), &p.merkle_root).unwrap();
    }
}
