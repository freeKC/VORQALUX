//! Tests internes nécessitant l'accès aux champs privés (collision de tag simulée). Chaque
//! scénario tourne sur le stockage en mémoire puis, avec la feature `fs`, sur le système de
//! fichiers.

use std::sync::atomic::AtomicBool;

use vq_fountain::BlockEncoder;
use vq_wire::{ManifestV1, PacketV1};

use crate::{
    IngestOutcome, Limits, ManifestOutcome, MemoryStorage, Receiver, RxError, RxState, Storage,
    SymbolOutcome,
};

/// Fabrique de stockages qui partagent le même contenu (réouverture d'un récepteur).
type Backend = Box<dyn Fn() -> Box<dyn Storage + Send>>;

/// Mémoire, puis système de fichiers sous `dir` (feature `fs`).
fn backends(dir: &std::path::Path) -> Vec<Backend> {
    let mem = MemoryStorage::new();
    #[cfg_attr(not(feature = "fs"), allow(unused_mut))]
    let mut v: Vec<Backend> = vec![Box::new(move || Box::new(mem.clone()))];
    #[cfg(feature = "fs")]
    {
        let root = dir.join("rx");
        v.push(Box::new(move || Box::new(crate::FsStorage::new(&root))));
    }
    #[cfg(not(feature = "fs"))]
    let _ = dir;
    v
}

struct Tx {
    manifest: ManifestV1,
    bytes: [u8; 256],
    tag: [u8; 8],
    encoder: BlockEncoder,
}

fn tx(dir: &std::path::Path, name: &str, data: &[u8]) -> Tx {
    let path = dir.join(format!("src-{name}"));
    std::fs::write(&path, data).expect("écriture source");
    let p = vq_content::prepare(&path, &mut |_, _| {}, &AtomicBool::new(false)).expect("prepare");
    let manifest =
        ManifestV1::new(p.file_size, p.file_sha256, p.merkle_root, name).expect("manifeste");
    let mut f = std::fs::File::open(&path).expect("source");
    let record = p.read_record(&mut f, 0).expect("record");
    Tx {
        bytes: manifest.to_bytes(),
        tag: manifest.tag(),
        encoder: BlockEncoder::new(&record).expect("encodeur"),
        manifest,
    }
}

fn manifest_packets(t: &Tx, tag: [u8; 8]) -> Vec<PacketV1> {
    (0..8u8)
        .map(|f| {
            let mut p = [0u8; 32];
            p.copy_from_slice(&t.bytes[usize::from(f) * 32..usize::from(f) * 32 + 32]);
            PacketV1::manifest(tag, f, p).expect("fragment")
        })
        .collect()
}

#[test]
fn simulated_tag_collision_suspends_sessions() {
    let dir = tempfile::tempdir().expect("tempdir");
    for storage in backends(dir.path()) {
        tag_collision(dir.path(), storage);
    }
}

fn tag_collision(dir: &std::path::Path, storage: Backend) {
    let a = tx(dir, "a.bin", &[1u8; 1000]);
    let b = tx(dir, "b.bin", &[2u8; 1000]);
    assert_ne!(a.manifest.id(), b.manifest.id());
    let mut rx = Receiver::with_storage(storage(), Limits::default()).expect("open");
    // Sans affaiblissement, un manifeste annoncé sous un autre tag est rejeté.
    let out = manifest_packets(&b, [0x55; 8])
        .iter()
        .map(|p| rx.ingest_v1(p))
        .last();
    assert_eq!(
        out,
        Some(IngestOutcome::Manifest(ManifestOutcome::Rejected(
            crate::ManifestReject::TagMismatch
        )))
    );
    // Collision simulée : le tag n'est plus comparé, deux manifestes valides partagent a.tag.
    rx.weaken_tag_check_for_tests(0);
    for p in manifest_packets(&a, a.tag) {
        rx.ingest_v1(&p);
    }
    let info = rx.pending_manifest().expect("manifeste a en attente");
    rx.confirm(info.manifest_id).expect("confirmation");
    for esi in 0..10 {
        let sym = a.encoder.symbol(esi);
        assert_eq!(
            rx.ingest_symbol(a.tag, 0, esi, &sym),
            IngestOutcome::Symbol(SymbolOutcome::Stored)
        );
    }
    // Un manifeste différent sous le même tag. Au niveau des fragments, ses copies sont
    // d'abord des conflits avec celles du manifeste a ; répété, il l'emporte au vote, est
    // assemblé puis validé : collision, session suspendue.
    let mut outcomes = Vec::new();
    for _ in 0..3 {
        for p in manifest_packets(&b, a.tag) {
            outcomes.push(rx.ingest_v1(&p));
        }
    }
    let collision = IngestOutcome::Manifest(ManifestOutcome::Collision);
    assert_eq!(outcomes.iter().filter(|o| **o == collision).count(), 1);
    // Fragments 0 à 3 diffèrent (empreintes, racine, nom) ; 4 à 7 sont des zéros communs.
    assert_eq!(rx.counters().fragment_conflicts, 4);
    assert_eq!(rx.state(), RxState::Error);
    let snap = rx.snapshot();
    assert_eq!(snap.counters.tag_collisions, 1);
    assert!(snap
        .error
        .as_deref()
        .is_some_and(|e| e.contains("collision")));
    // Les données de ce tag sont jetées (comptées), jamais attribuées.
    let sym = a.encoder.symbol(11);
    assert_eq!(
        rx.ingest_symbol(a.tag, 0, 11, &sym),
        IngestOutcome::Symbol(SymbolOutcome::DroppedCollision)
    );
    assert!(matches!(rx.finalize(), Err(RxError::Suspended(_))));
    drop(rx);
    // Au redémarrage, la session persistée est reprise ; une nouvelle collision la suspend.
    let mut rx = Receiver::with_storage(storage(), Limits::default()).expect("open");
    rx.weaken_tag_check_for_tests(0);
    assert_eq!(
        rx.ingest_manifest(a.tag, &b.bytes),
        IngestOutcome::Manifest(ManifestOutcome::Collision)
    );
    assert!(matches!(
        rx.resume_session(a.manifest.id()),
        Err(RxError::TagCollision)
    ));
}

/// Un fsync par lots en échec (disque plein) après l'écriture d'un symbole ne change pas
/// l'issue de ce symbole (déjà écrit et compté) et ne fait perdre aucun groupe à synchroniser.
#[test]
fn failed_batch_fsync_does_not_double_count_symbol() {
    let dir = tempfile::tempdir().expect("tempdir");
    for storage in backends(dir.path()) {
        failed_batch_fsync(dir.path(), storage);
    }
}

fn failed_batch_fsync(dir: &std::path::Path, storage: Backend) {
    let a = tx(dir, "s.bin", &[3u8; 5000]);
    let limits = Limits {
        fsync_interval_ms: 0,
        ..Limits::default()
    };
    let mut rx = Receiver::with_storage(storage(), limits).expect("open");
    rx.ingest_manifest(a.tag, &a.bytes);
    let info = rx.pending_manifest().expect("manifeste en attente");
    rx.confirm(info.manifest_id).expect("confirmation");
    crate::store::fault::fail_next_syncs(1);
    let sym = a.encoder.symbol(0);
    assert_eq!(
        rx.ingest_symbol(a.tag, 0, 0, &sym),
        IngestOutcome::Symbol(SymbolOutcome::Stored)
    );
    let c = rx.counters().clone();
    assert_eq!((c.symbols_unique, c.symbols_refused_low_storage), (1, 0));
    assert_eq!(c.io_errors, 1);
    assert_ne!(rx.state(), RxState::Error, "disque plein : récupérable");
    let synced = c.segment_fsyncs;
    // Le lot suivant rend durable le groupe resté en attente.
    let sym = a.encoder.symbol(1);
    rx.set_time(1);
    rx.ingest_symbol(a.tag, 0, 1, &sym);
    assert_eq!(rx.counters().segment_fsyncs, synced + 1);
}
