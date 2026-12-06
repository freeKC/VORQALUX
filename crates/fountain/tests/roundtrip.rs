//! Allers-retours encodeur -> décodeur : pertes, réparations seules, ESI extrêmes, ordre, doublons.

mod common;

use common::{decode_set, decode_stream, record, Rng};
use vq_fountain::{
    esi, BlockDecoder, BlockEncoder, DecodeStatus, EncodingPlan, FountainError, PushOutcome,
    MAX_ESI, SYMBOL_SIZE,
};

/// (F, K attendu) : petits records rapides, F non multiple de 256, et records du protocole
/// (d = 0 et d = 16).
const SIZES: [(usize, u32); 6] = [
    (4, 1),
    (1000, 4),
    (1024, 4),
    (10_240, 40),
    (262_144, 1024),
    (262_144 + 32 * 16, 1026),
];

#[test]
fn k_matches_record_length() {
    for (f, k) in SIZES {
        let enc = BlockEncoder::new(&record(f, 1)).unwrap();
        assert_eq!(enc.k(), k, "F={f}");
        assert_eq!(BlockDecoder::new(f as u64).unwrap().k(), k, "F={f}");
    }
}

#[test]
fn source_symbols_are_exact_record_slices() {
    for (f, k) in SIZES {
        let rec = record(f, 2);
        let enc = BlockEncoder::new(&rec).unwrap();
        for esi in 0..k {
            let start = esi as usize * SYMBOL_SIZE;
            let end = (start + SYMBOL_SIZE).min(f);
            let sym = enc.symbol(esi);
            assert_eq!(&sym[..end - start], &rec[start..end], "F={f} ESI={esi}");
            // Bourrage zéro du dernier symbole.
            assert!(
                sym[end - start..].iter().all(|&b| b == 0),
                "F={f} ESI={esi}"
            );
        }
    }
}

#[test]
fn sources_only_round_trip() {
    for (f, k) in SIZES {
        let rec = record(f, 3);
        let enc = BlockEncoder::new(&rec).unwrap();
        let mut dec = BlockDecoder::new(f as u64).unwrap();
        for esi in 0..k {
            assert_eq!(dec.status(), DecodeStatus::Collecting);
            assert_eq!(dec.try_decode(), None);
            assert_eq!(dec.push(esi, &enc.symbol(esi)), PushOutcome::Accepted);
        }
        assert_eq!(dec.status(), DecodeStatus::Ready);
        let out = dec.try_decode().expect("K sources suffisent");
        assert_eq!(out.len(), f);
        assert_eq!(out, rec, "F={f}");
        assert_eq!(dec.status(), DecodeStatus::Decoded);
        // Aucun nouveau symbole : pas de nouvelle tentative.
        assert_eq!(dec.try_decode(), None);
        assert_eq!(dec.stats().attempts, 1);
    }
}

/// Pertes aléatoires seedées sur les sources, compensées par des réparations, ordre mélangé.
fn losses(f: usize, loss: f64, seed: u64) -> u32 {
    let rec = record(f, seed);
    let enc = BlockEncoder::new(&rec).unwrap();
    let k = enc.k();
    let mut rng = Rng::new(seed ^ 0x5151);
    let mut kept: Vec<u32> = (0..k).filter(|_| !rng.chance(loss)).collect();
    let lost = k - kept.len() as u32;
    // Assez de réparations pour couvrir les pertes avec une marge ; l'ordre est aléatoire.
    kept.extend(k..k + lost + 16);
    rng.shuffle(&mut kept);
    let mut dec = BlockDecoder::new(f as u64).unwrap();
    let (out, used) = decode_stream(&enc, &mut dec, kept).expect("décodage avec réparations");
    assert_eq!(out, rec, "F={f} perte={loss}");
    eprintln!(
        "F={f} K={k} perte={:.0}% sources perdues={lost} symboles utilisés={used} (K+{})",
        loss * 100.0,
        used - k
    );
    used - k
}

#[test]
fn random_losses_small_records() {
    for (i, loss) in [0.05, 0.20, 0.50].into_iter().enumerate() {
        for f in [1000, 1024, 10_240] {
            for s in 0..10 {
                losses(f, loss, 100 + i as u64 * 1000 + s);
            }
        }
    }
}

#[test]
fn random_losses_protocol_records() {
    for (i, loss) in [0.05, 0.20, 0.50].into_iter().enumerate() {
        for f in [262_144, 262_144 + 32 * 16] {
            losses(f, loss, 7 + i as u64);
        }
    }
}

#[test]
fn repair_symbols_only() {
    for (f, k) in SIZES {
        let rec = record(f, 4);
        let enc = BlockEncoder::new(&rec).unwrap();
        let mut dec = BlockDecoder::new(f as u64).unwrap();
        let (out, used) = decode_stream(&enc, &mut dec, k..k + k + 32).expect("réparations seules");
        assert_eq!(out, rec, "F={f}");
        assert_eq!(dec.source_symbols_received(), 0);
        eprintln!("réparations seules F={f} K={k} : {used} symboles");
    }
}

#[test]
fn very_high_repair_esis() {
    for (f, k) in SIZES {
        let rec = record(f, 5);
        let enc = BlockEncoder::new(&rec).unwrap();
        // Les K+16 ESI les plus hauts, du plus grand au plus petit (0xffffff en premier).
        let esis = (0..k + 16).map(|i| MAX_ESI - i);
        let mut dec = BlockDecoder::new(f as u64).unwrap();
        let (out, _) = decode_stream(&enc, &mut dec, esis).expect("ESI proches de 0xffffff");
        assert_eq!(out, rec, "F={f}");

        // Mélange : moitié des sources + réparations très hautes.
        let mut dec = BlockDecoder::new(f as u64).unwrap();
        let esis = (0..k / 2).chain((0..k + 16).map(|i| MAX_ESI - 2 * i));
        let (out, _) = decode_stream(&enc, &mut dec, esis).expect("mélange sources/hauts ESI");
        assert_eq!(out, rec, "F={f}");
    }
}

#[test]
fn esi_domain_is_enforced() {
    let rec = record(1000, 6);
    let enc = BlockEncoder::new(&rec).unwrap();
    assert!(enc.try_symbol(MAX_ESI).is_ok());
    assert_eq!(
        enc.try_symbol(MAX_ESI + 1),
        Err(FountainError::EsiOutOfRange(MAX_ESI + 1))
    );
    assert_eq!(
        enc.try_symbol(u32::MAX),
        Err(FountainError::EsiOutOfRange(u32::MAX))
    );
    let mut dec = BlockDecoder::new(1000).unwrap();
    assert_eq!(
        dec.push(MAX_ESI + 1, &[0; SYMBOL_SIZE]),
        PushOutcome::InvalidEsi
    );
    assert_eq!(
        dec.push(u32::MAX, &[0; SYMBOL_SIZE]),
        PushOutcome::InvalidEsi
    );
    assert_eq!(dec.symbols_received(), 0);
    assert_eq!(dec.stats().invalid_esi, 2);
    // ESI lu sur le fil (3 octets big-endian) -> symbole.
    let wire = esi::to_be_bytes(0x00ab_cdef).unwrap();
    assert_eq!(
        enc.symbol(esi::from_be_bytes(wire)),
        enc.symbol(0x00ab_cdef)
    );
}

#[test]
#[should_panic(expected = "hors du domaine 24 bits")]
fn symbol_panics_beyond_24_bits() {
    let enc = BlockEncoder::new(&record(1000, 6)).unwrap();
    let _ = enc.symbol(1 << 24);
}

#[test]
fn random_order_mixed() {
    for (f, k) in SIZES {
        for seed in 0..3 {
            let rec = record(f, 10 + seed);
            let enc = BlockEncoder::new(&rec).unwrap();
            let mut rng = Rng::new(seed);
            let mut esis: Vec<u32> = (0..k).chain(k + 1000..k + 1000 + k).collect();
            rng.shuffle(&mut esis);
            let mut dec = BlockDecoder::new(f as u64).unwrap();
            let (out, _) = decode_stream(&enc, &mut dec, esis).expect("ordre aléatoire");
            assert_eq!(out, rec, "F={f} seed={seed}");
        }
    }
}

#[test]
fn duplicates_are_ignored_and_do_not_retrigger() {
    let f = 10_240;
    let rec = record(f, 20);
    let enc = BlockEncoder::new(&rec).unwrap();
    let k = enc.k();
    let mut dec = BlockDecoder::new(f as u64).unwrap();
    let mut rng = Rng::new(20);
    // K-1 symboles distincts, chacun poussé trois fois dans un ordre mélangé.
    let mut esis: Vec<u32> = (1..k).chain(1..k).chain(1..k).collect();
    rng.shuffle(&mut esis);
    let mut accepted = 0;
    for &e in &esis {
        match dec.push(e, &enc.symbol(e)) {
            PushOutcome::Accepted => accepted += 1,
            PushOutcome::Duplicate => {}
            other => panic!("résultat inattendu {other:?}"),
        }
    }
    assert_eq!(accepted, k - 1);
    assert_eq!(dec.symbols_received(), k - 1);
    assert_eq!(dec.stats().duplicates, 2 * u64::from(k - 1));
    assert_eq!(dec.try_decode(), None);
    assert_eq!(
        dec.stats().attempts,
        0,
        "moins de K symboles : aucune tentative"
    );

    // Le K-ième symbole distinct : une tentative.
    dec.push(k + 5, &enc.symbol(k + 5));
    let out = dec.try_decode();
    let attempts = dec.stats().attempts;
    assert_eq!(attempts, 1);
    if out.is_none() {
        assert_eq!(dec.status(), DecodeStatus::Failed);
    }
    // Doublons après tentative : aucune nouvelle tentative.
    for e in 1..k {
        assert_eq!(dec.push(e, &enc.symbol(e)), PushOutcome::Duplicate);
        assert_eq!(dec.try_decode(), None);
    }
    assert_eq!(dec.stats().attempts, attempts);
    // Un symbole nouveau relance une tentative (et un succès est de nouveau restitué).
    dec.push(0, &enc.symbol(0));
    assert_eq!(dec.try_decode().as_deref(), Some(&rec[..]));
    assert_eq!(dec.stats().attempts, attempts + 1);
}

#[test]
fn conflicting_symbol_keeps_first() {
    let rec = record(1024, 21);
    let enc = BlockEncoder::new(&rec).unwrap();
    let mut dec = BlockDecoder::new(1024).unwrap();
    let good = enc.symbol(2);
    let mut bad = good;
    bad[17] ^= 0x40;
    assert_eq!(dec.push(2, &good), PushOutcome::Accepted);
    assert_eq!(dec.push(2, &bad), PushOutcome::Conflict);
    assert_eq!(dec.stats().conflicts, 1);
    for e in [0, 1, 3] {
        dec.push(e, &enc.symbol(e));
    }
    assert_eq!(dec.try_decode().unwrap(), rec);
}

#[test]
fn symbol_limit_bounds_memory() {
    let rec = record(10_240, 22);
    let enc = BlockEncoder::new(&rec).unwrap();
    let k = enc.k();
    let mut dec = BlockDecoder::with_symbol_limit(10_240, k as usize + 2).unwrap();
    for e in 0..k + 2 {
        assert_eq!(dec.push(k + e, &enc.symbol(k + e)), PushOutcome::Accepted);
    }
    assert_eq!(dec.push(0, &enc.symbol(0)), PushOutcome::LimitReached);
    assert_eq!(dec.stats().refused_limit, 1);
    // Un plafond inférieur à K est relevé à K (sinon le décodage serait impossible).
    let mut dec = BlockDecoder::with_symbol_limit(10_240, 1).unwrap();
    for e in 0..k {
        assert_eq!(dec.push(e, &enc.symbol(e)), PushOutcome::Accepted);
    }
    assert_eq!(dec.try_decode().unwrap(), rec);
}

#[test]
fn nonzero_padding_is_reported_inconsistent_then_recovered() {
    // F = 1000 : le dernier symbole source porte 24 octets de bourrage.
    let f = 1000;
    let rec = record(f, 23);
    let enc = BlockEncoder::new(&rec).unwrap();
    let k = enc.k();
    let mut dec = BlockDecoder::new(f as u64).unwrap();
    for e in 0..k - 1 {
        dec.push(e, &enc.symbol(e));
    }
    let mut corrupted = enc.symbol(k - 1);
    corrupted[SYMBOL_SIZE - 1] = 0xff;
    dec.push(k - 1, &corrupted);
    assert_eq!(dec.try_decode(), None);
    assert_eq!(dec.status(), DecodeStatus::Inconsistent);
    assert_eq!(dec.stats().inconsistent, 1);
    // Quarantaine : retrait du symbole suspect puis réparations.
    assert!(dec.remove(k - 1));
    assert!(!dec.remove(k - 1));
    assert_eq!(dec.status(), DecodeStatus::Collecting);
    dec.push(k + 3, &enc.symbol(k + 3));
    dec.push(k + 4, &enc.symbol(k + 4));
    assert_eq!(dec.try_decode().unwrap(), rec);
}

#[test]
fn esis_between_k_and_k_prime_are_repair_symbols() {
    // K=1024, K'=1032 : les ESI 1024..1031 sont des réparations (ISI 1032..1039), pas les
    // symboles de bourrage internes (ISI 1024..1031), qui ne sont jamais transmis.
    let f = 262_144;
    let rec = record(f, 24);
    let enc = BlockEncoder::new(&rec).unwrap();
    let (k, kp) = (enc.params().k(), enc.params().k_prime());
    assert_eq!((k, kp), (1024, 1032));
    for e in k..kp {
        assert_ne!(enc.symbol(e), [0u8; SYMBOL_SIZE], "ESI {e}");
    }
    // Sources 0..1015 (8 perdues) + exactement les ESI K..K'-1.
    let mut esis: Vec<u32> = (0..k - 8).collect();
    esis.extend(k..kp);
    let out = decode_set(&enc, f as u64, &esis);
    // Un échec de rang à exactement K symboles reste possible : on complète si besoin.
    let out = out.or_else(|| {
        esis.extend(kp..kp + 4);
        decode_set(&enc, f as u64, &esis)
    });
    assert_eq!(out.unwrap(), rec);
}

#[test]
fn explicit_plan_matches_cached_plan() {
    let f = 262_144 + 32 * 16;
    let rec = record(f, 25);
    let a = BlockEncoder::new(&rec).unwrap();
    let plan = EncodingPlan::generate(a.k()).unwrap();
    let b = BlockEncoder::with_plan(&rec, &plan).unwrap();
    for e in [0, 1, 1025, 1026, 1027, 5000, 0x7f_ffff, MAX_ESI] {
        assert_eq!(a.symbol(e), b.symbol(e), "ESI {e}");
    }
    // Plan d'un autre K : refusé au lieu de laisser raptorq paniquer.
    let other = EncodingPlan::cached(40).unwrap();
    assert_eq!(
        BlockEncoder::with_plan(&rec, &other).unwrap_err(),
        FountainError::PlanMismatch {
            plan_k: 40,
            block_k: 1026
        }
    );
}

#[test]
fn rejects_invalid_records() {
    assert_eq!(
        BlockEncoder::new(&[]).unwrap_err(),
        FountainError::EmptyRecord
    );
    assert_eq!(
        BlockEncoder::new(&[0; 1001]).unwrap_err(),
        FountainError::UnalignedRecord(1001)
    );
    assert_eq!(
        BlockDecoder::new(0).unwrap_err(),
        FountainError::EmptyRecord
    );
    assert_eq!(
        BlockDecoder::new(262_146).unwrap_err(),
        FountainError::UnalignedRecord(262_146)
    );
    assert!(matches!(
        BlockDecoder::new(u64::MAX - 3),
        Err(FountainError::RecordTooLarge { .. })
    ));
}

#[test]
fn types_are_thread_safe() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<BlockEncoder>();
    assert_send_sync::<BlockDecoder>();
    assert_send_sync::<EncodingPlan>();
}
