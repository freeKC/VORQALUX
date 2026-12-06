//! Statistique seedée du taux d'échec de décodage à exactement K, K+1, K+2 symboles aléatoires.
//!
//! Aucune promesse : les taux observés sont imprimés (`cargo test -p vq-fountain --test
//! statistics -- --nocapture`) ; seules des bornes très larges détectent une régression
//! grossière (ex. mauvais mapping ESI -> ISI, qui ferait échouer presque tous les essais).

mod common;

use std::collections::HashSet;

use common::{record, Rng};
use vq_fountain::{BlockDecoder, BlockEncoder, MAX_ESI};

#[derive(Clone, Copy)]
enum Pool {
    /// ESI distincts tirés dans [0, 4K) : environ un quart de sources.
    Mixed,
    /// ESI de réparation distincts tirés dans [K, 2^24).
    RepairOnly,
}

/// Retourne le nombre d'échecs à K, K+1, K+2 symboles.
fn failure_counts(f: usize, trials: u32, pool: Pool, seed: u64) -> [u32; 3] {
    let rec = record(f, seed);
    let enc = BlockEncoder::new(&rec).unwrap();
    let k = enc.k();
    let mut rng = Rng::new(seed.wrapping_mul(0x2545_f491_4f6c_dd1d));
    let mut fails = [0u32; 3];
    for _ in 0..trials {
        let esis: Vec<u32> = match pool {
            Pool::Mixed => {
                let mut all: Vec<u32> = (0..4 * k).collect();
                rng.shuffle(&mut all);
                all.truncate(k as usize + 2);
                all
            }
            Pool::RepairOnly => {
                let mut seen = HashSet::new();
                let mut v = Vec::with_capacity(k as usize + 2);
                while v.len() < k as usize + 2 {
                    let e = k + rng.below(u64::from(MAX_ESI - k) + 1) as u32;
                    if seen.insert(e) {
                        v.push(e);
                    }
                }
                v
            }
        };
        // Le rang ne peut que croître avec des symboles ajoutés : un succès à K+h implique un
        // succès à K+h+1, d'où un seul décodeur incrémental par essai.
        let mut dec = BlockDecoder::new(f as u64).unwrap();
        for &e in &esis[..k as usize] {
            dec.push(e, &enc.symbol(e));
        }
        let mut decoded = None;
        for (h, fail) in fails.iter_mut().enumerate() {
            if h > 0 {
                let e = esis[k as usize + h - 1];
                dec.push(e, &enc.symbol(e));
            }
            if decoded.is_none() {
                decoded = dec.try_decode();
            }
            match &decoded {
                Some(out) => assert_eq!(out, &rec),
                None => *fail += 1,
            }
        }
    }
    fails
}

fn report(label: &str, f: usize, trials: u32, pool: Pool, seed: u64) -> [u32; 3] {
    let fails = failure_counts(f, trials, pool, seed);
    let k = f.div_ceil(256);
    let pool_name = match pool {
        Pool::Mixed => "mixte [0,4K)",
        Pool::RepairOnly => "réparations [K,2^24)",
    };
    eprintln!(
        "{label}: F={f} K={k} pool={pool_name} essais={trials} échecs K={} ({:.2}%) K+1={} ({:.2}%) K+2={} ({:.2}%)",
        fails[0],
        100.0 * f64::from(fails[0]) / f64::from(trials),
        fails[1],
        100.0 * f64::from(fails[1]) / f64::from(trials),
        fails[2],
        100.0 * f64::from(fails[2]) / f64::from(trials),
    );
    fails
}

#[test]
fn failure_rate_small_k() {
    for (f, trials) in [(1024usize, 400u32), (10_240, 300)] {
        for pool in [Pool::Mixed, Pool::RepairOnly] {
            let fails = report("petit K", f, trials, pool, 0x51 + f as u64);
            // Garde-fou grossier seulement : à K+2 RaptorQ échoue très rarement.
            assert!(fails[2] * 10 < trials, "trop d'échecs à K+2 : {fails:?}");
            assert!(fails[0] >= fails[1] && fails[1] >= fails[2]);
        }
    }
}

/// En profil `test`, `raptorq` est compilé avec `debug_assertions` : son solveur exécute alors
/// des vérifications internes coûteuses (≈ 3 s par décodage à K=1026, contre ≈ 3 ms en
/// --release). D'où `#[ignore]` ; commande exacte :
/// `cargo test -p vq-fountain --release --test statistics -- --ignored --nocapture failure_rate_k1026`
#[test]
#[ignore]
fn failure_rate_k1026() {
    let f = 262_144 + 32 * 16;
    for pool in [Pool::Mixed, Pool::RepairOnly] {
        let fails = report("K=1026", f, 60, pool, 0x1026);
        assert!(fails[2] * 10 < 40, "trop d'échecs à K+2 : {fails:?}");
    }
}

/// Campagne longue (en --release) :
/// `cargo test -p vq-fountain --release --test statistics -- --ignored --nocapture failure_rate_long_campaign`
#[test]
#[ignore]
fn failure_rate_long_campaign() {
    for pool in [Pool::Mixed, Pool::RepairOnly] {
        report("long petit K", 1024, 20_000, pool, 0xa1);
        report("long petit K", 10_240, 10_000, pool, 0xa2);
        report("long K=1026", 262_144 + 32 * 16, 2000, pool, 0xa3);
    }
}
