//! Réexport du stockage en mémoire (2026-12-16, exemples des SDK) : `vorqalux_rx::MemoryStorage`
//! est le type d'origine de `vq-rx` (aucune enveloppe), et un récepteur s'ouvre dessus par
//! `Receiver::with_storage` sans système de fichiers (TEST). La réception complète sur ce
//! stockage est exercée par `examples/rust/tests/round_trip.rs`.

use vorqalux_rx::{Limits, MemoryStorage, Receiver, RxState};

#[test]
fn memory_storage_is_the_original_type() {
    let facade: MemoryStorage = MemoryStorage::new();
    let origine: vq_rx::MemoryStorage = facade;
    assert!(origine.files().is_empty());
}

#[test]
fn receiver_opens_on_memory_storage() {
    let storage = MemoryStorage::new();
    let rx = Receiver::with_storage(Box::new(storage), Limits::default()).expect("récepteur");
    assert_eq!(rx.state(), RxState::Searching);
}
