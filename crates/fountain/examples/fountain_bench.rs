//! Mesures de dimensionnement (à lancer en --release) :
//! `cargo run -p vq-fountain --release --example fountain_bench [-- <F> <répétitions>]`
//!
//! - création d'un `BlockEncoder` (plan calculé / plan en cache) ;
//! - débit de génération de symboles sources et de réparation (ESI arbitraires) ;
//! - temps de décodage avec 0 %, 10 % et 100 % de symboles de réparation (exactement K
//!   symboles, complétés d'un symbole à la fois en cas d'échec de rang).

use std::hint::black_box;
use std::time::{Duration, Instant};

use vq_fountain::{BlockDecoder, BlockEncoder, EncodingPlan, MAX_ESI};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
}

fn stats(mut v: Vec<Duration>) -> String {
    v.sort();
    let ms = |d: Duration| d.as_secs_f64() * 1e3;
    format!(
        "min {:.2} ms, médiane {:.2} ms, max {:.2} ms (n={})",
        ms(v[0]),
        ms(v[v.len() / 2]),
        ms(v[v.len() - 1]),
        v.len()
    )
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let f: usize = args
        .get(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(262_144 + 32 * 16);
    let reps: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(10);
    let mut rng = Rng(0x00b1_0c4e);
    let record: Vec<u8> = (0..f).map(|_| rng.next() as u8).collect();

    // 1. Plan calculé à chaque fois (aucun cache) + application au record.
    let mut gen_plan = Vec::new();
    let mut with_fresh = Vec::new();
    for _ in 0..reps {
        let t = Instant::now();
        let k = record.len().div_ceil(256) as u32;
        let plan = EncodingPlan::generate(k).expect("K valide");
        gen_plan.push(t.elapsed());
        let enc = BlockEncoder::with_plan(&record, &plan).expect("record valide");
        with_fresh.push(t.elapsed());
        black_box(enc);
    }
    // 2. Plan en cache (le premier appel remplit le cache ; on l'exclut).
    let enc = BlockEncoder::new(&record).expect("record valide");
    let k = enc.k();
    let mut cached = Vec::new();
    for _ in 0..reps {
        let t = Instant::now();
        let e = BlockEncoder::new(&record).expect("record valide");
        cached.push(t.elapsed());
        black_box(e);
    }
    println!("F={f} K={k} K'={}", enc.params().k_prime());
    println!("plan seul (sans cache)             : {}", stats(gen_plan));
    println!("BlockEncoder sans cache (plan+bloc): {}", stats(with_fresh));
    println!("BlockEncoder plan en cache         : {}", stats(cached));

    // 3. Débits de génération.
    let n = 200_000u32;
    let t = Instant::now();
    let mut acc = 0u8;
    for i in 0..n {
        acc ^= black_box(enc.symbol(i % k))[0];
    }
    let d = t.elapsed();
    println!(
        "symboles sources  : {n} en {:.3} s = {:.0} symb/s ({:.1} Mo/s)",
        d.as_secs_f64(),
        f64::from(n) / d.as_secs_f64(),
        f64::from(n) * 256.0 / d.as_secs_f64() / 1e6
    );
    let esis: Vec<u32> = (0..n)
        .map(|_| k + (rng.next() % u64::from(MAX_ESI - k + 1)) as u32)
        .collect();
    let t = Instant::now();
    for &e in &esis {
        acc ^= black_box(enc.symbol(e))[0];
    }
    let d = t.elapsed();
    println!(
        "réparations (ESI aléatoires) : {n} en {:.3} s = {:.0} symb/s ({:.1} Mo/s)",
        d.as_secs_f64(),
        f64::from(n) / d.as_secs_f64(),
        f64::from(n) * 256.0 / d.as_secs_f64() / 1e6
    );
    let t = Instant::now();
    for e in k..k + n {
        acc ^= black_box(enc.symbol(e))[0];
    }
    let d = t.elapsed();
    println!(
        "réparations (ESI consécutifs): {n} en {:.3} s = {:.0} symb/s ({:.1} Mo/s)",
        d.as_secs_f64(),
        f64::from(n) / d.as_secs_f64(),
        f64::from(n) * 256.0 / d.as_secs_f64() / 1e6
    );
    black_box(acc);

    // 4. Décodage : exactement K symboles dont une fraction de réparations.
    for repair_pct in [0u32, 10, 100] {
        let mut times = Vec::new();
        let mut extra_total = 0u32;
        for rep in 0..reps {
            let n_repair = k * repair_pct / 100;
            // Sources perdues choisies de façon seedée ; réparations à des ESI distincts par essai.
            let mut src: Vec<u32> = (0..k).collect();
            for i in (1..src.len()).rev() {
                let j = (rng.next() % (i as u64 + 1)) as usize;
                src.swap(i, j);
            }
            src.truncate((k - n_repair) as usize);
            let base = k + rep as u32 * 4 * k;
            let mut esis: Vec<u32> = src;
            esis.extend(base..base + n_repair);
            // Symboles pré-calculés : seule la partie décodage est chronométrée.
            let syms: Vec<(u32, [u8; 256])> = esis.iter().map(|&e| (e, enc.symbol(e))).collect();
            let spare: Vec<(u32, [u8; 256])> = (base + n_repair..base + n_repair + 8)
                .map(|e| (e, enc.symbol(e)))
                .collect();
            let t = Instant::now();
            let mut dec = BlockDecoder::new(f as u64).expect("F valide");
            for (e, s) in &syms {
                dec.push(*e, s);
            }
            let mut out = dec.try_decode();
            let mut extra = 0;
            while out.is_none() && extra < spare.len() {
                dec.push(spare[extra].0, &spare[extra].1);
                extra += 1;
                out = dec.try_decode();
            }
            times.push(t.elapsed());
            extra_total += extra as u32;
            assert_eq!(out.as_deref(), Some(&record[..]), "décodage incorrect");
        }
        println!(
            "décodage {repair_pct:>3} % réparations (K symboles) : {} ; symboles supplémentaires cumulés = {extra_total}",
            stats(times)
        );
    }
}
