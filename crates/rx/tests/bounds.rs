//! Bornes : structures RAM plafonnées (mesurées) et plafond disque → LOW_STORAGE.

mod common;

use common::{announce, random_bytes, Tx};
use vq_rx::{
    ChunkState, IngestOutcome, Limits, Receiver, RxState, SymbolOutcome, MIB, SYMBOL_RECORD_LEN,
};

#[test]
fn ram_stays_bounded_with_many_partial_blocks() {
    let dir = tempfile::tempdir().expect("tempdir");
    let chunks = 64u32;
    let data = random_bytes(chunks as usize * 262_144, 1);
    let mut tx = Tx::from_bytes(dir.path(), "partiel.bin", &data);
    let limits = Limits {
        tracked_blocks: 16,
        active_decoders: 4,
        assembly_capacity: 256,
        ..Limits::default()
    };
    let mut rx = Receiver::open(&dir.path().join("rx"), limits).expect("open");
    announce(&mut rx, &tx);
    let half = tx.k() / 2;
    let mut after_16 = None;
    for b in 0..chunks {
        for esi in 0..half {
            let s = tx.symbol(b, esi);
            assert_eq!(
                rx.ingest_symbol(tx.tag, b, esi, &s),
                IngestOutcome::Symbol(SymbolOutcome::Stored)
            );
        }
        rx.poll().expect("poll");
        if b == 15 {
            after_16 = Some(rx.memory_report());
        }
    }
    let m16 = after_16.expect("mesure");
    let m64 = rx.memory_report();
    eprintln!("mémoire après 16 blocs partiels : {m16:?}");
    eprintln!("mémoire après 64 blocs partiels : {m64:?}");
    assert!(m64.tracked_blocks <= 16 && m64.hot_blocks <= 4);
    assert_eq!(m64.chunk_slots, u64::from(chunks));
    // Borne : 4 blocs actifs × (K + 1100) symboles de 264 octets + 16 ensembles d'ESI +
    // 12 octets par chunk + assemblage ; bien en deçà de 8 Mio.
    assert!(m64.estimated_bytes < 8 * MIB, "{m64:?}");
    // La mémoire ne croît pas avec le nombre de blocs partiels.
    assert!(
        m64.estimated_bytes <= m16.estimated_bytes + 64 * 1024,
        "{m16:?} -> {m64:?}"
    );
    let snap = rx.snapshot();
    assert_eq!(snap.chunks.partial, chunks);
    assert_eq!(snap.counters.symbols_unique, u64::from(chunks * half));
    assert!(snap.counters.tracker_evictions >= u64::from(chunks - 16));
    assert!(snap.counters.hot_evictions >= u64::from(chunks - 4));
    // Un bloc évincé est reconstruit depuis le disque : la déduplication reste exacte.
    let loads = snap.counters.block_loads;
    for esi in 0..half {
        let s = tx.symbol(0, esi);
        assert_eq!(
            rx.ingest_symbol(tx.tag, 0, esi, &s),
            IngestOutcome::Symbol(SymbolOutcome::Duplicate)
        );
    }
    assert_eq!(rx.counters().block_loads, loads + 1);
    // Le bloc 0 complété par ses sources se décode depuis le disque.
    for esi in half..tx.k() {
        let s = tx.symbol(0, esi);
        rx.ingest_symbol(tx.tag, 0, esi, &s);
    }
    rx.run_until_idle().expect("décodage");
    assert_eq!(rx.chunk_state(0), Some(ChunkState::Verified));
}

#[test]
fn interleaved_128_blocks_does_not_reload_segments_per_symbol() {
    let dir = tempfile::tempdir().expect("tempdir");
    let chunks = 128u32;
    let data = random_bytes(chunks as usize * 262_144, 3);
    let tx = Tx::from_bytes(dir.path(), "entrelacé.bin", &data);
    let mut rx = Receiver::open(&dir.path().join("rx"), Limits::default()).expect("open");
    announce(&mut rx, &tx);
    // Symboles sources lus directement dans le fichier (ESI < 1024 : octets réels du chunk).
    let sym = |b: u32, esi: u32| -> [u8; 256] {
        let o = b as usize * 262_144 + esi as usize * 256;
        data[o..o + 256].try_into().expect("256")
    };
    // Ordre entrelacé sur 128 blocs (vq_sched::InterleavedPolicy, DOSSIER §7.2 R&D P4).
    let per_block = 300u32;
    let t = std::time::Instant::now();
    for esi in 0..per_block {
        for b in 0..chunks {
            assert_eq!(
                rx.ingest_symbol(tx.tag, b, esi, &sym(b, esi)),
                IngestOutcome::Symbol(SymbolOutcome::Stored)
            );
        }
    }
    let elapsed = t.elapsed();
    let c = rx.counters().clone();
    eprintln!(
        "entrelacement 128 blocs : {} symboles en {elapsed:?}, block_loads={}, tracker_evictions={}",
        chunks * per_block,
        c.block_loads,
        c.tracker_evictions
    );
    assert!(c.block_loads <= 2 * u64::from(chunks), "{c:?}");
    // La déduplication reste exacte.
    for b in 0..chunks {
        assert_eq!(
            rx.ingest_symbol(tx.tag, b, 7, &sym(b, 7)),
            IngestOutcome::Symbol(SymbolOutcome::Duplicate)
        );
    }
    assert_eq!(rx.snapshot().chunks.partial, chunks);
}

#[test]
fn interleaving_beyond_tracked_blocks_reloads_whole_groups() {
    let dir = tempfile::tempdir().expect("tempdir");
    let chunks = 32u32;
    let data = random_bytes(chunks as usize * 262_144, 4);
    let tx = Tx::from_bytes(dir.path(), "entrelacé.bin", &data);
    let limits = Limits {
        tracked_blocks: 16,
        ..Limits::default()
    };
    let mut rx = Receiver::open(&dir.path().join("rx"), limits).expect("open");
    announce(&mut rx, &tx);
    let sym = |b: u32, esi: u32| -> [u8; 256] {
        let o = b as usize * 262_144 + esi as usize * 256;
        data[o..o + 256].try_into().expect("256")
    };
    let rounds = 20u32;
    for esi in 0..rounds {
        for b in 0..chunks {
            assert_eq!(
                rx.ingest_symbol(tx.tag, b, esi, &sym(b, esi)),
                IngestOutcome::Symbol(SymbolOutcome::Stored)
            );
        }
    }
    // Fenêtre (32) > LRU (16) : un balayage par groupe de 8 blocs, pas un par symbole.
    let loads = rx.counters().block_loads;
    assert!(loads <= u64::from(rounds * chunks / 8), "{loads}");
    for b in 0..chunks {
        assert_eq!(
            rx.ingest_symbol(tx.tag, b, 3, &sym(b, 3)),
            IngestOutcome::Symbol(SymbolOutcome::Duplicate)
        );
    }
}

#[test]
fn assembly_and_prebuffer_are_bounded_and_counted() {
    let dir = tempfile::tempdir().expect("tempdir");
    let limits = Limits {
        assembly_capacity: 256,
        ..Limits::default()
    };
    let mut rx = Receiver::open(&dir.path().join("rx"), limits).expect("open");
    // 2000 symboles dont il manque toujours un fragment.
    let tag = [7u8; 8];
    for esi in 0..2000u32 {
        for f in 0..7u8 {
            let p = vq_wire::PacketV1::data(tag, 0, esi, f, [f; 32]).expect("fragment");
            rx.ingest_v1(&p);
        }
    }
    let m = rx.memory_report();
    assert_eq!(m.assembly_entries, 256);
    let c = rx.counters().clone();
    assert_eq!(c.assembly_evictions_incomplete, 2000 - 256);
    assert_eq!(c.fragments_evicted, 7 * (2000 - 256));
    assert_eq!(c.fragments_new, 7 * 2000);
    // 20 000 symboles complets d'un tag inconnu : tampon de 4 Mio au plus.
    for esi in 0..20_000u32 {
        rx.ingest_symbol(tag, 1, esi, &[(esi % 251) as u8; 256]);
    }
    let m = rx.memory_report();
    let c = rx.counters().clone();
    assert!(m.prebuffer_symbols * 256 <= 4 * MIB);
    assert_eq!(c.prebuffer_buffered, 20_000);
    assert_eq!(c.prebuffer_overflow, 20_000 - m.prebuffer_symbols);
    assert_eq!(rx.state(), RxState::ManifestPending);
    // Au-delà de 30 s d'horloge appelant, le tampon est vidé.
    rx.set_time(30_001);
    rx.poll().expect("poll");
    assert_eq!(rx.memory_report().prebuffer_symbols, 0);
    assert_eq!(rx.counters().prebuffer_expired, m.prebuffer_symbols);
}

#[test]
fn disk_cap_reclaims_dead_records_then_reports_low_storage() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = random_bytes(3 * 262_144, 2);
    let mut tx = Tx::from_bytes(dir.path(), "cap.bin", &data);
    let k = tx.k();
    let rec = SYMBOL_RECORD_LEN as u64;
    // Plafond : un bloc complet avec réparations, plus une marge.
    let cap = 450 * 1024;
    let limits = Limits {
        temp_cap: Some(cap),
        ..Limits::default()
    };
    let mut rx = Receiver::open(&dir.path().join("rx"), limits).expect("open");
    announce(&mut rx, &tx);
    // Quelques symboles du bloc 1 d'abord : le segment du groupe 0 restera vivant.
    for esi in 0..10 {
        let s = tx.symbol(1, esi);
        rx.ingest_symbol(tx.tag, 1, esi, &s);
    }
    // Bloc 0 : sources + 200 réparations excédentaires, puis décodage.
    for esi in 0..k + 200 {
        let s = tx.symbol(0, esi);
        rx.ingest_symbol(tx.tag, 0, esi, &s);
    }
    rx.run_until_idle().expect("décodage");
    assert_eq!(rx.chunk_state(0), Some(ChunkState::Verified));
    let before = rx.snapshot();
    assert!(
        before.temp_disk_bytes > u64::from(k + 200) * rec,
        "morts encore sur disque"
    );
    // Le bloc 1 remplit le plafond : les enregistrements morts du bloc 0 sont récupérés
    // (réécriture du segment), aucun symbole utile n'est supprimé.
    for esi in 10..k {
        let s = tx.symbol(1, esi);
        assert_eq!(
            rx.ingest_symbol(tx.tag, 1, esi, &s),
            IngestOutcome::Symbol(SymbolOutcome::Stored)
        );
    }
    let c = rx.counters().clone();
    assert!(c.compactions >= 1);
    assert_eq!(c.records_reclaimed, u64::from(k + 200));
    assert_eq!(c.low_storage_events, 0);
    rx.run_until_idle().expect("décodage");
    assert_eq!(rx.chunk_state(1), Some(ChunkState::Verified));

    // Bloc 2 au-delà du plafond sans rien à récupérer : LOW_STORAGE, refus comptés.
    let mut refused = 0;
    for esi in k..3 * k {
        let s = tx.symbol(2, esi);
        if rx.ingest_symbol(tx.tag, 2, esi, &s)
            == IngestOutcome::Symbol(SymbolOutcome::RefusedLowStorage)
        {
            refused += 1;
        }
    }
    let snap = rx.snapshot();
    assert_eq!(snap.state, RxState::LowStorage);
    assert!(refused > 0);
    assert_eq!(snap.counters.symbols_refused_low_storage, refused);
    assert_eq!(snap.counters.low_storage_events, 1);
    assert!(
        snap.temp_disk_bytes <= cap,
        "{} > {cap}",
        snap.temp_disk_bytes
    );
    assert_eq!(snap.temp_disk_cap, cap);
}
