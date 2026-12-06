//! Transferts logiques complets en mémoire (vq-content + vq-fountain côté émetteur).

mod common;

use common::{announce, check_decode_counters, random_bytes, Feeder, Plan, Tx};
use vq_rx::{
    ChunkState, IngestOutcome, Limits, ManifestOutcome, Receiver, RxError, RxState, SymbolOutcome,
};

fn finish_and_check(rx: &mut Receiver, tx: &Tx, data: &[u8]) {
    assert_eq!(rx.state(), RxState::FinalVerify);
    let snap = rx.snapshot();
    assert_eq!(snap.verified_bytes, data.len() as u64);
    assert_eq!(snap.chunks.verified, tx.c());
    let done = rx.finalize().expect("finalisation");
    assert_eq!(rx.state(), RxState::Complete);
    assert_eq!(done.size, data.len() as u64);
    assert_eq!(done.sha256, vq_content::sha256(data));
    assert_eq!(done.sha256, tx.manifest.file_sha256);
    let got = std::fs::read(&done.path).expect("lecture du fichier final");
    assert!(got == data, "fichier final différent de la source");
    assert!(done.path.starts_with(rx.session_dir().expect("session")));
    // Les données temporaires sont supprimées après publication.
    assert!(!rx.session_dir().expect("session").join("symbols").exists());
    check_decode_counters(rx);
    // Idempotent : un second appel rend le même fichier.
    assert_eq!(rx.finalize().expect("finalisation répétée"), done);
}

fn transfer(size: usize, plan: Plan, limits: Limits) {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = random_bytes(size, size as u64 ^ plan.seed);
    let mut tx = Tx::from_bytes(dir.path(), "données.bin", &data);
    let mut rx = Receiver::open(&dir.path().join("rx"), limits).expect("open");
    let mut f = Feeder::new(&mut rx, &tx, plan);
    // Quelques symboles avant le manifeste : tampon borné, puis rattachement à la confirmation.
    for esi in 0..3 {
        let s = tx.symbol(0, esi);
        f.emit(0, esi, s);
    }
    f.flush();
    f.send_manifest();
    let pending = f.rx.pending_manifest().expect("manifeste en attente");
    assert_eq!(f.rx.state(), RxState::AwaitConfirmation);
    assert_eq!(pending.file_size, size as u64);
    assert_eq!(pending.name, "données.bin");
    // Aucune écriture massive avant l'accord : pas de répertoire de session.
    assert!(f.rx.session_dir().is_none());
    f.rx.confirm(pending.manifest_id).expect("confirmation");
    assert_eq!(f.rx.state(), RxState::Receiving);
    assert!(
        f.run(&mut tx),
        "transfert incomplet : {:?}",
        f.rx.snapshot().chunks
    );
    finish_and_check(&mut rx, &tx, &data);
}

fn lossy_v1(seed: u64) -> Plan {
    Plan {
        loss: 0.10,
        dup: 0.25,
        window: 48,
        seed,
        v1: true,
        ..Plan::default()
    }
}

#[test]
fn v1_sizes_small() {
    for (i, size) in [0usize, 1, 255, 256, 257].into_iter().enumerate() {
        transfer(size, lossy_v1(i as u64 + 1), Limits::default());
    }
}

#[test]
fn v1_sizes_chunk_boundary() {
    for (i, size) in [262_143usize, 262_144, 262_145].into_iter().enumerate() {
        transfer(size, lossy_v1(i as u64 + 11), Limits::default());
    }
}

#[test]
fn v1_five_chunks() {
    transfer(5 * 262_144 - 777, lossy_v1(21), Limits::default());
}

#[test]
fn bulk_five_chunks_random_order_with_workers() {
    let plan = Plan {
        loss: 0.15,
        dup: 0.3,
        window: 4096,
        seed: 31,
        ..Plan::default()
    };
    let limits = Limits {
        worker_threads: 2,
        ..Limits::default()
    };
    transfer(5 * 262_144, plan, limits);
}

#[test]
fn bulk_global_shuffle_two_cycles() {
    // Ordre entièrement aléatoire sur deux visites de chaque bloc, pertes 20 %, doublons.
    let dir = tempfile::tempdir().expect("tempdir");
    let data = random_bytes(3 * 262_144 + 5, 77);
    let mut tx = Tx::from_bytes(dir.path(), "shuffle.bin", &data);
    let mut items = Vec::new();
    for e in 0..2 {
        for b in 0..tx.c() {
            for esi in tx.visit_esis(e).collect::<Vec<_>>() {
                items.push((b, esi, tx.symbol(b, esi)));
            }
        }
    }
    let mut rng = common::Rng::new(5);
    rng.shuffle(&mut items);
    let mut rx = Receiver::open(&dir.path().join("rx"), Limits::default()).expect("open");
    announce(&mut rx, &tx);
    for (i, (b, esi, s)) in items.iter().enumerate() {
        if rng.chance(0.2) {
            continue;
        }
        rx.set_time(i as u64);
        rx.ingest_symbol(tx.tag, *b, *esi, s);
        if rng.chance(0.3) {
            assert!(matches!(
                rx.ingest_symbol(tx.tag, *b, *esi, s),
                IngestOutcome::Symbol(SymbolOutcome::Duplicate | SymbolOutcome::ForVerifiedChunk)
            ));
        }
        if i % 97 == 0 {
            rx.poll().expect("poll");
        }
    }
    rx.run_until_idle().expect("décodage");
    let c = rx.counters().clone();
    assert!(c.symbols_duplicate > 0 && c.symbols_unique > 0);
    finish_and_check(&mut rx, &tx, &data);
}

#[test]
fn empty_file_needs_proof_and_sha() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut tx = Tx::from_bytes(dir.path(), "vide", &[]);
    let mut rx = Receiver::open(&dir.path().join("rx"), Limits::default()).expect("open");
    announce(&mut rx, &tx);
    assert_eq!(rx.state(), RxState::Receiving);
    // Rien n'est complet sans preuve du bloc 0.
    assert!(matches!(
        rx.finalize(),
        Err(RxError::NotComplete {
            verified: 0,
            total: 1
        })
    ));
    for esi in 0..tx.k() {
        let s = tx.symbol(0, esi);
        rx.ingest_symbol(tx.tag, 0, esi, &s);
    }
    rx.run_until_idle().expect("décodage");
    assert_eq!(rx.chunk_state(0), Some(ChunkState::Verified));
    finish_and_check(&mut rx, &tx, &[]);
}

#[test]
fn progress_is_serializable_and_exact() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = random_bytes(2 * 262_144 + 100, 9);
    let mut tx = Tx::from_bytes(dir.path(), "p.bin", &data);
    let mut rx = Receiver::open(&dir.path().join("rx"), Limits::default()).expect("open");
    assert_eq!(rx.state(), RxState::Searching);
    // Un fragment de manifeste seul : MANIFEST_PENDING.
    rx.ingest_v1(&tx.manifest_packets()[0]);
    assert_eq!(rx.state(), RxState::ManifestPending);
    announce(&mut rx, &tx);
    for esi in 0..tx.k() {
        let s = tx.symbol(2, esi);
        rx.ingest_symbol(tx.tag, 2, esi, &s);
    }
    let s = tx.symbol(0, 0);
    rx.ingest_symbol(tx.tag, 0, 0, &s);
    rx.run_until_idle().expect("décodage");
    let snap = rx.snapshot();
    assert_eq!(
        snap.verified_bytes, 100,
        "seul le dernier chunk (100 octets) est vérifié"
    );
    assert_eq!(
        (
            snap.chunks.verified,
            snap.chunks.partial,
            snap.chunks.missing
        ),
        (1, 1, 1)
    );
    assert_eq!(snap.chunk_map.len(), 3);
    assert_eq!(snap.chunk_map[0].worst, ChunkState::Partial);
    assert_eq!(snap.chunk_map[1].worst, ChunkState::Missing);
    assert_eq!(snap.chunk_map[2].worst, ChunkState::Verified);
    assert_eq!(snap.counters.symbols_unique, u64::from(tx.k()) + 1);
    assert!(snap.temp_disk_bytes > 0 && snap.temp_disk_bytes <= snap.temp_disk_cap);
    let json = snap.to_json().expect("json");
    assert!(json.contains("\"state\":\"RECEIVING\""));
    assert!(json.contains(&format!(
        "\"manifest_id\":\"{}\"",
        tx.id()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    )));
    let v: serde_json::Value = serde_json::from_str(&json).expect("json valide");
    assert_eq!(v["counters"]["chunks_committed"], 1);
    // Pause : paquets comptés et ignorés.
    rx.pause();
    assert_eq!(rx.state(), RxState::Paused);
    assert_eq!(rx.ingest_symbol(tx.tag, 0, 1, &s), IngestOutcome::Paused);
    rx.resume();
    assert_eq!(rx.counters().packets_ignored_paused, 1);
}

#[test]
fn prebuffer_is_drained_into_session_on_confirm() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = random_bytes(1000, 3);
    let mut tx = Tx::from_bytes(dir.path(), "pre.bin", &data);
    let mut rx = Receiver::open(&dir.path().join("rx"), Limits::default()).expect("open");
    for esi in 0..tx.k() {
        let s = tx.symbol(0, esi);
        assert_eq!(
            rx.ingest_symbol(tx.tag, 0, esi, &s),
            IngestOutcome::Symbol(SymbolOutcome::Buffered)
        );
    }
    assert_eq!(rx.state(), RxState::ManifestPending);
    assert_eq!(
        rx.ingest_manifest(tx.tag, &tx.bytes),
        IngestOutcome::Manifest(ManifestOutcome::AwaitingConfirmation)
    );
    rx.confirm(tx.id()).expect("confirmation");
    assert_eq!(rx.counters().prebuffer_drained, u64::from(tx.k()));
    rx.run_until_idle().expect("décodage");
    finish_and_check(&mut rx, &tx, &data);
}
