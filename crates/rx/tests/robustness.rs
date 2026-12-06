//! Entrées arbitraires : fichiers persistés corrompus et adresses de symboles quelconques ne
//! provoquent jamais de panique ; les rejets sont comptés.

mod common;

use std::fs;

use common::{announce, random_bytes, Rng, Tx};
use vq_rx::{ChunkState, IngestOutcome, Limits, Receiver, RxState};

#[test]
fn garbage_in_persisted_files_never_panics() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = random_bytes(3 * 262_144, 1);
    let mut tx = Tx::from_bytes(dir.path(), "g.bin", &data);
    let root = dir.path().join("rx");
    let mut rx = Receiver::open(&root, Limits::default()).expect("open");
    announce(&mut rx, &tx);
    for b in 0..2 {
        for esi in 0..tx.k() {
            let s = tx.symbol(b, esi);
            rx.ingest_symbol(tx.tag, b, esi, &s);
        }
    }
    for esi in 0..300 {
        let s = tx.symbol(2, esi);
        rx.ingest_symbol(tx.tag, 2, esi, &s);
    }
    rx.run_until_idle().expect("décodage");
    let session = rx.session_dir().expect("session");
    drop(rx);
    let log = session.join("commits.log");
    let original_log = fs::read(&log).expect("journal");
    let seg = session.join("symbols").join("seg-00000000.seg");
    let original_seg = fs::read(&seg).expect("segment");

    let mut rng = Rng::new(99);
    for round in 0..40u64 {
        // Journal : en-tête intact, corps aléatoire ; ou fichier entièrement aléatoire.
        let mut l = original_log.clone();
        let keep = if round % 4 == 0 { 0 } else { 52 };
        let len = l.len();
        rng.fill(&mut l[keep.min(len)..]);
        fs::write(&log, &l).expect("écriture");
        // Segment : octets aléatoires à des positions aléatoires.
        let mut s = original_seg.clone();
        for _ in 0..(1 + rng.below(64)) {
            let i = rng.below(s.len() as u64) as usize;
            s[i] = rng.next_u64() as u8;
        }
        s.truncate(rng.below(s.len() as u64 + 1) as usize);
        fs::write(&seg, &s).expect("écriture");
        let mut rx = Receiver::open(&root, Limits::default()).expect("open");
        rx.resume_session(tx.id()).expect("reprise");
        assert!(matches!(
            rx.state(),
            RxState::Receiving | RxState::FinalVerify
        ));
        // Le journal corrompu ne peut pas inventer de chunk vérifié : au plus les blocs 0 et 1.
        assert_ne!(rx.chunk_state(2), Some(ChunkState::Verified));
        rx.run_until_idle().expect("décodage");
        drop(rx);
        fs::write(&log, &original_log).expect("restauration");
    }

    // manifest.bin illisible : session ignorée (comptée), aucune panique.
    let mut m = fs::read(session.join("manifest.bin")).expect("manifeste");
    m[100] ^= 0xff;
    fs::write(session.join("manifest.bin"), &m).expect("écriture");
    let rx = Receiver::open(&root, Limits::default()).expect("open");
    assert!(rx.sessions().is_empty());
    assert_eq!(rx.counters().manifests_rejected, 1);
}

#[test]
fn arbitrary_symbol_addresses_never_panic() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut tx = Tx::from_bytes(dir.path(), "a.bin", &random_bytes(1000, 2));
    let mut rx = Receiver::open(&dir.path().join("rx"), Limits::default()).expect("open");
    announce(&mut rx, &tx);
    let mut rng = Rng::new(5);
    let mut sym = [0u8; 256];
    let mut invalid = 0;
    for i in 0..5000u32 {
        rng.fill(&mut sym);
        let block = match i % 4 {
            0 => u32::MAX,
            1 => rng.next_u64() as u32,
            _ => 0,
        };
        let esi = if i % 3 == 0 {
            rng.next_u64() as u32
        } else {
            (rng.next_u64() as u32) & 0xff_ffff
        };
        let tag = if i % 5 == 0 { tx.tag } else { [i as u8; 8] };
        if rx.ingest_symbol(tag, block, esi, &sym) == IngestOutcome::Invalid {
            invalid += 1;
        }
        if i % 500 == 0 {
            rx.poll().expect("poll");
        }
    }
    assert_eq!(rx.counters().packets_invalid, invalid);
    // Les vrais symboles finissent toujours le fichier malgré le bruit.
    for esi in 0..tx.k() + 30 {
        let s = tx.symbol(0, esi);
        rx.ingest_symbol(tx.tag, 0, esi, &s);
    }
    rx.run_until_idle().expect("décodage");
    // Le bruit adressé au bloc 0 porte des ESI de réparation aléatoires : les K sources
    // exactes suffisent (concaténation prouvée par Merkle), le bruit n'est jamais utilisé.
    assert_eq!(rx.chunk_state(0), Some(ChunkState::Verified));
    let done = rx.finalize().expect("final");
    assert_eq!(done.sha256, tx.manifest.file_sha256);
}
