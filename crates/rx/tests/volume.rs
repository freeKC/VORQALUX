//! Test de volume (lourd, ignoré par défaut) : fichier logique de 1 Gio généré en flux par
//! PRNG seedé, symboles injectés avec 10 % de pertes, mesures d'ingestion.
//!
//! Commande exacte :
//! `cargo test -p vq-rx --release --test volume -- --ignored --nocapture`
//!
//! Répertoire de travail : `VQ_RX_WORK_DIR`, sinon `VQ_TEST_TMP`, sinon le dossier de construction
//! (`CARGO_TARGET_TMPDIR`), jamais le dossier temporaire du système (souvent en mémoire hors
//! Windows) ; vide = absente, relative = échec (`crates/testsupport/dossier_essais.rs`) ;
//! `D:/dev/VORQALUX/work` sur le poste avec `tools/env.sh`. Tout ce qui y est créé est supprimé
//! à la fin.

mod common;
#[path = "../../testsupport/dossier_essais.rs"]
mod dossier_essais;

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::{Rng, Tx};
use vq_rx::{ChunkState, Limits, Receiver, GIB, MIB};

fn work_dir() -> PathBuf {
    dossier_essais::dossier_de_volume("VQ_RX_WORK_DIR", Path::new(env!("CARGO_TARGET_TMPDIR")))
        .join(format!("vq-rx-volume-{}", std::process::id()))
}

/// Pic de mémoire résidente du processus, si le système permet de le lire sans `unsafe`.
fn peak_rss_bytes() -> Option<u64> {
    if let Ok(status) = fs::read_to_string("/proc/self/status") {
        let line = status.lines().find(|l| l.starts_with("VmHWM:"))?;
        let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
        return Some(kb * 1024);
    }
    if cfg!(windows) {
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

fn dir_bytes(dir: &Path) -> u64 {
    fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| e.metadata().ok())
                .filter(|m| m.is_file())
                .map(|m| m.len())
                .sum()
        })
        .unwrap_or(0)
}

#[test]
#[ignore = "1 Gio sur disque, plusieurs minutes : cargo test -p vq-rx --release --test volume -- --ignored --nocapture"]
fn volume_1_gib_with_10_percent_loss() {
    let size: u64 = GIB;
    let work = work_dir();
    fs::create_dir_all(&work).expect("répertoire de travail");
    let source = work.join("source.bin");

    // Source générée en flux (tampon de 1 Mio), jamais entière en RAM.
    let t = Instant::now();
    {
        let mut w = BufWriter::with_capacity(MIB as usize, File::create(&source).expect("source"));
        let mut rng = Rng::new(0x1_0000_0000);
        let mut buf = vec![0u8; MIB as usize];
        for _ in 0..size / MIB {
            rng.fill(&mut buf);
            w.write_all(&buf).expect("écriture");
        }
        w.flush().expect("flush");
    }
    let gen_time = t.elapsed();
    let t = Instant::now();
    let mut tx = Tx::from_file(&source, "volume-1gio.bin");
    let prepare_time = t.elapsed();
    let c = tx.c();
    let k = tx.k();

    let limits = Limits {
        worker_threads: 2,
        ..Limits::default()
    };
    let root = work.join("rx");
    let mut rx = Receiver::open(&root, limits).expect("open");
    common::announce(&mut rx, &tx);
    let session = rx.session_dir().expect("session");

    let mut rng = Rng::new(42);
    let mut rx_time = Duration::ZERO;
    let mut tx_time = Duration::ZERO;
    let mut injected = 0u64;
    let mut max_temp = 0u64;
    let mut max_segments = 0u64;
    let mut clock = 0u64;
    let mut cycles = 0;
    let mut batch: Vec<(u32, [u8; 256])> = Vec::with_capacity(2 * k as usize);
    for e in 0..4u32 {
        cycles = e + 1;
        for b in 0..c {
            if rx.chunk_state(b) == Some(ChunkState::Verified) {
                continue;
            }
            let t = Instant::now();
            batch.clear();
            for esi in tx.visit_esis(e).collect::<Vec<_>>() {
                if !rng.chance(0.10) {
                    batch.push((esi, tx.symbol(b, esi)));
                }
            }
            tx_time += t.elapsed();
            let t = Instant::now();
            for (esi, s) in &batch {
                clock += 1;
                rx.set_time(clock / 8);
                rx.ingest_symbol(tx.tag, b, *esi, s);
            }
            rx.poll().expect("poll");
            rx_time += t.elapsed();
            injected += batch.len() as u64;
            if b % 64 == 0 {
                let snap = rx.snapshot();
                max_temp = max_temp.max(snap.temp_disk_bytes);
                max_segments = max_segments.max(dir_bytes(&session.join("symbols")));
            }
        }
        let t = Instant::now();
        rx.run_until_idle().expect("décodage");
        rx_time += t.elapsed();
        if rx.chunk_counts().verified == c {
            break;
        }
    }
    let snap = rx.snapshot();
    max_temp = max_temp.max(snap.temp_disk_bytes);
    assert_eq!(snap.chunks.verified, c, "{:?}", snap.chunks);
    let log_len = fs::metadata(session.join("commits.log"))
        .map(|m| m.len())
        .unwrap_or(0);
    let t = Instant::now();
    let done = rx.finalize().expect("finalisation");
    let final_time = t.elapsed();
    assert_eq!(done.size, size);
    assert_eq!(done.sha256, tx.prepared.file_sha256);
    let mem = rx.memory_report();
    let counters = rx.counters().clone();
    let rss = peak_rss_bytes();
    drop(rx);

    let mb = |b: u64| b as f64 / MIB as f64;
    println!("=== volume 1 Gio, pertes 10 %, 2 threads de décodage ===");
    println!("C = {c} chunks, K = {k}, cycles = {cycles}");
    println!(
        "génération source : {:.1} s ; prepare (SHA + Merkle) : {:.1} s",
        gen_time.as_secs_f64(),
        prepare_time.as_secs_f64()
    );
    println!(
        "émetteur simulé (records + encodage) : {:.1} s",
        tx_time.as_secs_f64()
    );
    println!(
        "récepteur (ingestion + poll + décodages) : {:.1} s pour {injected} symboles = {:.0} symboles/s = {:.1} Mio/s de symboles",
        rx_time.as_secs_f64(),
        injected as f64 / rx_time.as_secs_f64(),
        mb(injected * 256) / rx_time.as_secs_f64()
    );
    println!(
        "hachage final + publication : {:.1} s",
        final_time.as_secs_f64()
    );
    println!(
        "données temporaires max (échantillonnées tous les 64 blocs) : {:.1} Mio (segments seuls : {:.1} Mio) ; commits.log final : {:.2} Mio",
        mb(max_temp),
        mb(max_segments),
        mb(log_len)
    );
    println!(
        "mémoire bornée estimée en fin : {:.2} Mio ; {mem:?}",
        mb(mem.estimated_bytes)
    );
    match rss {
        Some(r) => println!(
            "pic RSS du processus (émetteur simulé inclus) : {:.1} Mio",
            mb(r)
        ),
        None => println!("pic RSS : non mesurable sur cette plate-forme"),
    }
    println!(
        "décodages : jobs {} tentatives {} succès {} échecs FEC {} échecs Merkle {} ; symboles uniques {} doublons {}",
        counters.decode_jobs,
        counters.decode_attempts,
        counters.decode_successes,
        counters.decode_fec_failures,
        counters.merkle_failures,
        counters.symbols_unique,
        counters.symbols_duplicate
    );
    println!(
        "fsync : file.part {} commits {} segments {} ; compactions {} ; enregistrements récupérés {}",
        counters.part_fsyncs,
        counters.commit_fsyncs,
        counters.segment_fsyncs,
        counters.compactions,
        counters.records_reclaimed
    );
    fs::remove_dir_all(&work).expect("nettoyage");
}
