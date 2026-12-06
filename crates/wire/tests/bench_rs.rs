//! Micro-benchmark du décodage RS, sur un cœur. Ignoré par défaut ; à lancer en release :
//! `cargo test -p vq-wire --release --test bench_rs -- --ignored --nocapture`

mod common;

use std::hint::black_box;
use std::time::Instant;

use common::Rng;
use vq_wire::rs::{self, RsCodec};
use vq_wire::PacketV1;

/// Prépare `count` mots abîmés (erreurs + effacements) puis mesure leur décodage.
fn bench(label: &str, codec: &RsCodec, errors: usize, erasures: usize, count: usize) {
    let mut rng = Rng::new(0xbe9c_0000 ^ (errors * 1000 + erasures) as u64);
    let mut words = Vec::with_capacity(count);
    for _ in 0..count {
        let mut msg = vec![0u8; codec.k()];
        rng.fill(&mut msg);
        let mut word = codec.encode(&msg);
        let positions = rng.distinct_positions(codec.n(), errors + erasures);
        for &p in &positions[..errors] {
            word[p] ^= rng.nonzero_byte();
        }
        for &p in &positions[errors..] {
            word[p] = rng.byte();
        }
        words.push((word, positions[errors..].to_vec()));
    }
    let start = Instant::now();
    let mut ok = 0usize;
    for (word, list) in words.iter_mut() {
        if codec.decode(black_box(word), black_box(list)).is_ok() {
            ok += 1;
        }
    }
    let elapsed = start.elapsed().as_secs_f64();
    assert_eq!(ok, count, "{label} : tous les mots doivent être corrigés");
    println!(
        "{label:<38} {count:>7} mots  {:>9.0} mots/s  {:>7.2} µs/mot  {:>7.1} Mo/s de mots",
        count as f64 / elapsed,
        elapsed * 1e6 / count as f64,
        (count * codec.n()) as f64 / elapsed / 1e6
    );
}

#[test]
#[ignore = "micro-benchmark : cargo test -p vq-wire --release --test bench_rs -- --ignored --nocapture"]
fn rs_decode_throughput() {
    let v1 = rs::v1();
    let v2 = rs::v2_half();
    bench("RS(96,60) sans erreur", v1, 0, 0, 400_000);
    bench("RS(96,60) 1 erreur", v1, 1, 0, 100_000);
    bench("RS(96,60) 8 erreurs", v1, 8, 0, 100_000);
    bench("RS(96,60) 18 erreurs", v1, 18, 0, 50_000);
    bench("RS(96,60) 36 effacements", v1, 0, 36, 50_000);
    bench("RS(96,60) 10 erreurs + 16 effacements", v1, 10, 16, 50_000);
    bench("RS(192,144) sans erreur", v2, 0, 0, 200_000);
    bench("RS(192,144) 24 erreurs", v2, 24, 0, 30_000);

    // Chaîne complète d'un micro-paquet propre : RS + CRC + validation.
    let packet = PacketV1::data([1; 8], 3, 77, 2, [0x5a; 32]).expect("valide");
    let wire = packet.to_wire();
    let count = 400_000;
    let start = Instant::now();
    for _ in 0..count {
        let decoded = PacketV1::from_wire(black_box(&wire), &[]);
        assert!(black_box(decoded).is_ok());
    }
    let elapsed = start.elapsed().as_secs_f64();
    println!(
        "PacketV1::from_wire propre               {count:>7} mots  {:>9.0} mots/s",
        count as f64 / elapsed
    );
}
