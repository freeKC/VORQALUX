//! Persistance bornée des fragments V1 (DOSSIER §8 : journal des fragments) : un fragment
//! d'un symbole source incomplet survit à l'éviction du LRU d'assemblage, à la revisite du
//! bloc et au redémarrage ; les conflits restent détectés ; les compteurs sont exacts.

mod common;

use std::path::Path;

use common::{announce, random_bytes, Tx};
use vq_rx::{ChunkState, FragmentOutcome, IngestOutcome, Limits, Receiver, SymbolOutcome};

/// Fichier d'un seul chunk : K = 1024.
fn one_chunk(dir: &Path, seed: u64) -> (Vec<u8>, Tx) {
    let data = random_bytes(200_000, seed);
    let tx = Tx::from_bytes(dir, "frag.bin", &data);
    assert_eq!(tx.k(), 1024);
    (data, tx)
}

fn small_assembly() -> Limits {
    Limits {
        assembly_capacity: 16,
        ..Limits::default()
    }
}

/// Envoie les fragments `frags` des symboles `esis` du bloc 0 ; retourne les issues.
fn send(
    rx: &mut Receiver,
    tx: &mut Tx,
    esis: std::ops::Range<u32>,
    frags: &[u8],
) -> Vec<IngestOutcome> {
    let mut out = Vec::new();
    for esi in esis {
        let s = tx.symbol(0, esi);
        let all = Tx::fragments(tx.tag, 0, esi, &s);
        for &f in frags {
            out.push(rx.ingest_v1(&all[usize::from(f)]));
        }
    }
    out
}

fn stored(out: &[IngestOutcome]) -> usize {
    out.iter()
        .filter(|o| **o == IngestOutcome::Symbol(SymbolOutcome::Stored))
        .count()
}

#[test]
fn partial_sources_survive_eviction_and_complete_on_revisit() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (_, mut tx) = one_chunk(dir.path(), 1);
    let mut rx = Receiver::open(&dir.path().join("rx"), small_assembly()).expect("open");
    announce(&mut rx, &tx);
    // Visite 1 : la moitié des fragments de 64 sources ; le LRU (16) en évince 48.
    send(&mut rx, &mut tx, 0..64, &[0, 2, 4, 6]);
    let c = rx.counters().clone();
    assert_eq!(c.assembly_evictions_incomplete, 48);
    assert_eq!(c.fragments_persisted, 48 * 4, "{c:?}");
    assert_eq!(c.fragment_records_written, 48);
    assert_eq!(c.fragments_evicted, 0, "aucun fragment perdu");
    assert_eq!(rx.chunk_state(0), Some(ChunkState::Partial));
    // Visite 2 : l'autre moitié ; chaque symbole est complété grâce aux fragments persistés.
    let out = send(&mut rx, &mut tx, 0..64, &[1, 3, 5, 7]);
    assert_eq!(stored(&out), 64);
    let c = rx.counters().clone();
    assert_eq!(c.symbols_unique, 64);
    // Les 48 premiers ont été évincés puis restaurés ; les 16 derniers, évincés par les
    // 16 premiers de la visite 2, aussi.
    assert_eq!(c.symbols_completed_from_persisted, 64, "{c:?}");
    assert_eq!(c.fragments_restored, 64 * 4);
    assert_eq!(c.fragments_evicted, 0);
    assert!(c.fragment_index_loads >= 1);
}

#[test]
fn persisted_fragments_survive_restart() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (data, mut tx) = one_chunk(dir.path(), 2);
    let root = dir.path().join("rx");
    let mut rx = Receiver::open(&root, Limits::default()).expect("open");
    announce(&mut rx, &tx);
    // Sources 0..K : fragments pairs seulement, tous encore en RAM (LRU de 4096).
    let k = tx.k();
    send(&mut rx, &mut tx, 0..k, &[0, 2, 4, 6]);
    assert_eq!(rx.counters().fragments_persisted, 0);
    // Fermeture : les assemblages incomplets sont écrits.
    drop(rx);

    let mut rx = Receiver::open(&root, Limits::default()).expect("réouverture");
    announce(&mut rx, &tx);
    assert_eq!(rx.chunk_state(0), Some(ChunkState::Partial));
    let out = send(&mut rx, &mut tx, 0..k, &[1, 3, 5, 7]);
    assert_eq!(stored(&out), k as usize);
    let c = rx.counters().clone();
    assert_eq!(c.symbols_completed_from_persisted, u64::from(k));
    assert_eq!(c.fragments_restored, 4 * u64::from(k));
    rx.run_until_idle().expect("décodage");
    let done = rx.finalize().expect("finalisation");
    assert!(std::fs::read(&done.path).expect("lecture") == data);
}

#[test]
fn conflict_with_persisted_fragment_is_detected() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (data, mut tx) = one_chunk(dir.path(), 3);
    let mut rx = Receiver::open(&dir.path().join("rx"), small_assembly()).expect("open");
    announce(&mut rx, &tx);
    let s = tx.symbol(0, 3);
    let good = Tx::fragments(tx.tag, 0, 3, &s);
    let mut bad = good[1];
    bad.payload[7] ^= 0x40;
    // Version fausse du fragment 1, puis éviction (persistée).
    rx.ingest_v1(&good[0]);
    rx.ingest_v1(&bad);
    send(&mut rx, &mut tx, 100..120, &[0]);
    assert!(rx.counters().fragments_persisted >= 2);
    // Revisite : la bonne copie du fragment 1 contredit la copie persistée.
    assert_eq!(
        rx.ingest_v1(&good[1]),
        IngestOutcome::Fragment(FragmentOutcome::Conflict)
    );
    // Jamais « premier arrivé gagne » : symbole retenu jusqu'à majorité.
    let out: Vec<_> = (2..8).map(|f| rx.ingest_v1(&good[f])).collect();
    assert_eq!(stored(&out), 0, "{out:?}");
    assert!(rx.counters().assembly_quarantined_symbols >= 1);
    rx.ingest_v1(&good[1]);
    assert_eq!(
        rx.ingest_v1(&good[1]),
        IngestOutcome::Symbol(SymbolOutcome::Stored)
    );
    for esi in (0..tx.k()).filter(|&e| e != 3) {
        let s = tx.symbol(0, esi);
        rx.ingest_symbol(tx.tag, 0, esi, &s);
    }
    rx.run_until_idle().expect("décodage");
    assert_eq!(rx.counters().merkle_failures, 0);
    let done = rx.finalize().expect("finalisation");
    assert!(std::fs::read(&done.path).expect("lecture") == data);
}

#[test]
fn repair_fragments_are_not_persisted_and_are_counted_lost() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (_, mut tx) = one_chunk(dir.path(), 4);
    let mut rx = Receiver::open(&dir.path().join("rx"), small_assembly()).expect("open");
    announce(&mut rx, &tx);
    let k = tx.k();
    send(&mut rx, &mut tx, k..k + 32, &[0, 1, 2]);
    let c = rx.counters().clone();
    assert_eq!(c.assembly_evictions_incomplete, 16);
    assert_eq!(c.fragments_persisted, 0);
    assert_eq!(c.fragments_evicted, 16 * 3);
}

#[test]
fn disabled_persistence_keeps_previous_behaviour() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (_, mut tx) = one_chunk(dir.path(), 5);
    let limits = Limits {
        persist_fragments: false,
        ..small_assembly()
    };
    let mut rx = Receiver::open(&dir.path().join("rx"), limits).expect("open");
    announce(&mut rx, &tx);
    send(&mut rx, &mut tx, 0..64, &[0, 2, 4, 6]);
    let c = rx.counters().clone();
    assert_eq!(c.fragments_persisted, 0);
    assert_eq!(c.fragments_evicted, 48 * 4);
    let out = send(&mut rx, &mut tx, 0..64, &[1, 3, 5, 7]);
    assert_eq!(stored(&out), 0);
}

#[test]
fn fragment_records_are_bounded_by_the_temp_cap() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (_, mut tx) = one_chunk(dir.path(), 6);
    // Plafond temporaire de 64 Kio : au plus 16 Kio de fragments (≈ 61 enregistrements).
    let limits = Limits {
        temp_cap: Some(64 * 1024),
        ..small_assembly()
    };
    let mut rx = Receiver::open(&dir.path().join("rx"), limits).expect("open");
    announce(&mut rx, &tx);
    send(&mut rx, &mut tx, 0..200, &[0, 2, 4, 6]);
    let c = rx.counters().clone();
    assert!(c.fragment_records_written <= 16 * 1024 / 268, "{c:?}");
    assert!(c.fragments_refused_cap > 0);
    assert_eq!(
        c.fragments_persisted + c.fragments_evicted,
        184 * 4,
        "chaque fragment évincé est persisté ou compté perdu"
    );
    assert!(rx.snapshot().temp_disk_bytes <= 64 * 1024);
}
