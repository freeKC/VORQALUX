//! Lot « étude fragments » : mesures RÉELLES (sur la machine qui exécute) du coût RaptorQ de
//! l'option T = 32 (un symbole par paquet V1, aucun fragment) face au profil actuel T = 256.
//!
//! Modes (premier argument) :
//! - `cli` : reproduit exactement la mesure `raptorq_decode_10pct_repair` de `vorqalux-lab bench`
//!   (vq-fountain, F = 262144 + 32·12, K = 1026, une source sur dix remplacée par une
//!   réparation, +2) pour étalonner le rapport PC / ARM de research/reports/M3_ffi_arm.md ;
//! - `decode` : temps de décodage d'un bloc (crate raptorq directe, SBN 0, Z = N = 1, Al = 4)
//!   pour T ∈ {256, 32}, C = 16 (d = 4) et C = 409600 (100 Gio, d = 19), avec 10, 25 et 40 %
//!   de sources perdues remplacées par des réparations aléatoires ;
//! - `overhead` : taux d'échec du décodage avec exactement K, K+1, K+2 symboles distincts tirés
//!   au hasard (25 % de sources perdues) ;
//! - `encode` : plan d'encodage, création d'un encodeur de bloc, génération de réparations ;
//! - `mem <T>` : un décodage à 25 % de pertes puis pic de mémoire du processus COMPLET (plan,
//!   encodeur et bloc source compris ; Windows, PeakWorkingSet64 lu par PowerShell) ;
//! - `memgen <T> <fichier>` : écrit dans un fichier les symboles reçus d'un décodage à 25 % de
//!   pertes (même tirage que `mem`) et une empreinte du bloc ;
//! - `memdec <fichier>` : dans un processus qui ne fait QUE décoder (comme le récepteur :
//!   ni plan ni encodeur), charge les symboles, lit l'ensemble de travail, décode, vérifie
//!   l'empreinte et lit le pic : surcoût mémoire propre au décodeur ;
//! - `all` : cli, encode, decode, overhead.

use std::hint::black_box;
use std::time::{Duration, Instant};

use raptorq::{
    EncodingPacket, ObjectTransmissionInformation, PayloadId, SourceBlockDecoder,
    SourceBlockEncoder, SourceBlockEncodingPlan,
};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

fn summary(mut v: Vec<Duration>) -> String {
    v.sort();
    format!(
        "min {:.2} ms, médiane {:.2} ms, max {:.2} ms (n={})",
        ms(v[0]),
        ms(v[v.len() / 2]),
        ms(v[v.len() - 1]),
        v.len()
    )
}

/// Un bloc RaptorQ : record de F octets bourré à K·T, OTI explicite comme vq-fountain.
struct Block {
    t: u16,
    k: u32,
    oti: ObjectTransmissionInformation,
    padded: Vec<u8>,
    enc: SourceBlockEncoder,
}

impl Block {
    fn new(f: u64, t: u16, plan: &SourceBlockEncodingPlan, rng: &mut Rng) -> Block {
        let k = f.div_ceil(u64::from(t)) as u32;
        let oti = ObjectTransmissionInformation::new(f, t, 1, 1, 4);
        let mut padded = vec![0u8; k as usize * t as usize];
        for b in padded[..f as usize].iter_mut() {
            *b = rng.next() as u8;
        }
        let enc = SourceBlockEncoder::with_encoding_plan(0, &oti, &padded, plan);
        Block {
            t,
            k,
            oti,
            padded,
            enc,
        }
    }

    fn source(&self, esi: u32) -> EncodingPacket {
        let t = self.t as usize;
        let s = esi as usize * t;
        EncodingPacket::new(PayloadId::new(0, esi), self.padded[s..s + t].to_vec())
    }

    fn repair(&self, esi: u32) -> EncodingPacket {
        let mut v = self.enc.repair_packets(esi - self.k, 1);
        v.pop().expect("un paquet")
    }

    /// Jeu de `n` symboles distincts : sources sauf une fraction `loss`, complété par des
    /// réparations d'ESI aléatoires dans [K, K + 4K) (comme plusieurs visites du carrousel).
    fn received_set(&self, loss: f64, extra: u32, rng: &mut Rng) -> Vec<EncodingPacket> {
        let mut pk = Vec::with_capacity(self.k as usize + extra as usize);
        let mut missing = 0u32;
        for esi in 0..self.k {
            if rng.unit() < loss {
                missing += 1;
            } else {
                pk.push(self.source(esi));
            }
        }
        let mut chosen = std::collections::BTreeSet::new();
        while chosen.len() < (missing + extra) as usize {
            chosen.insert(self.k + rng.below(4 * u64::from(self.k)) as u32);
        }
        for esi in chosen {
            pk.push(self.repair(esi));
        }
        pk
    }

    fn decode(&self, packets: Vec<EncodingPacket>) -> Option<Vec<u8>> {
        let mut dec = SourceBlockDecoder::new(0, &self.oti, self.padded.len() as u64);
        dec.decode(packets)
    }
}

fn plan_for(k: u32) -> (SourceBlockEncodingPlan, Duration) {
    let t = Instant::now();
    let p = SourceBlockEncodingPlan::generate(k as u16);
    (p, t.elapsed())
}

/// F du record V1 pour C chunks : 262144 + 32·ceil(log2 C).
fn record_len(c: u64) -> u64 {
    let d = if c <= 1 {
        0
    } else {
        64 - (c - 1).leading_zeros() as u64
    };
    262_144 + 32 * d
}

fn mode_cli() {
    use vq_fountain::{BlockDecoder, BlockEncoder, EncodingPlan};
    println!(
        "== cli : réplique de `vorqalux-lab bench` raptorq_decode_10pct_repair (vq-fountain, T=256) =="
    );
    let record_len: usize = 262_144 + 32 * 12;
    let mut rng = Rng(0x5eed);
    let record: Vec<u8> = (0..record_len).map(|_| rng.next() as u8).collect();
    let k = record_len.div_ceil(256) as u32;
    let plan = EncodingPlan::generate(k).expect("K");
    let encoder = BlockEncoder::with_plan(&record, &plan).expect("record");
    let mut samples = Vec::new();
    for rep in 0..10u64 {
        let mut dec = BlockDecoder::new(record_len as u64).expect("F");
        let mut extra = 0u32;
        for esi in 0..k {
            if (u64::from(esi) + rep) % 10 == 0 {
                extra += 1;
                continue;
            }
            dec.push(esi, &encoder.symbol(esi));
        }
        for j in 0..extra + 2 {
            dec.push(k + j, &encoder.symbol(k + j));
        }
        let t = Instant::now();
        let out = dec.try_decode();
        samples.push(t.elapsed());
        assert_eq!(out.as_deref(), Some(&record[..]), "décodage en échec");
    }
    println!("F={record_len} K={k} : {}", summary(samples));
}

fn mode_encode() {
    println!("== encode : coût émetteur ==");
    let mut rng = Rng(0xe1c0);
    for (c, t) in [(16u64, 256u16), (16, 32), (409_600, 256), (409_600, 32)] {
        let f = record_len(c);
        let k = f.div_ceil(u64::from(t)) as u32;
        let (plan, dp) = plan_for(k);
        let mut enc_t = Vec::new();
        let mut blk = None;
        for _ in 0..5 {
            let t0 = Instant::now();
            let b = Block::new(f, t, &plan, &mut rng);
            enc_t.push(t0.elapsed());
            blk = Some(b);
        }
        let b = blk.expect("bloc");
        let n = 20_000u32;
        let t0 = Instant::now();
        let mut acc = 0u8;
        for i in 0..n {
            acc ^= black_box(b.repair(b.k + i)).data()[0];
        }
        let dr = t0.elapsed();
        black_box(acc);
        println!(
            "C={c} F={f} T={t} K={k} : plan {:.1} ms ; encodeur de bloc (plan en cache, données comprises) {} ; \
             {:.0} symboles de réparation/s ({:.2} Mo/s)",
            ms(dp),
            summary(enc_t),
            f64::from(n) / dr.as_secs_f64(),
            f64::from(n) * f64::from(t) / dr.as_secs_f64() / 1e6
        );
    }
}

fn mode_decode() {
    println!("== decode : temps de décodage d'un bloc (exactement K symboles ; +1 si rang insuffisant) ==");
    let mut rng = Rng(0xdec0);
    for (c, t, reps) in [
        (16u64, 256u16, 15usize),
        (16, 32, 9),
        (409_600, 256, 9),
        (409_600, 32, 5),
    ] {
        let f = record_len(c);
        let k = f.div_ceil(u64::from(t)) as u32;
        let (plan, _) = plan_for(k);
        let b = Block::new(f, t, &plan, &mut rng);
        for loss in [0.10, 0.25, 0.40] {
            let mut v = Vec::new();
            let mut retries = 0;
            for _ in 0..reps {
                let mut extra = 0;
                loop {
                    let pk = b.received_set(loss, extra, &mut rng);
                    let t0 = Instant::now();
                    let out = b.decode(pk);
                    let d = t0.elapsed();
                    if let Some(o) = out {
                        assert!(o == b.padded, "décodage faux");
                        v.push(d);
                        break;
                    }
                    retries += 1;
                    extra += 1;
                }
            }
            println!(
                "C={c} T={t} K={k} pertes sources {:.0} % : {} (échecs de rang relancés : {retries}) ; \
                 {:.1} Mio/s",
                loss * 100.0,
                summary(v.clone()),
                {
                    let mut s = v.clone();
                    s.sort();
                    f as f64 / 1_048_576.0 / s[s.len() / 2].as_secs_f64()
                }
            );
        }
    }
}

fn mode_overhead(trials: usize) {
    println!("== overhead : échecs de décodage avec K+h symboles distincts aléatoires (25 % de sources perdues) ==");
    let mut rng = Rng(0x0e4d);
    for t in [256u16, 32] {
        let f = record_len(16);
        let k = f.div_ceil(u64::from(t)) as u32;
        let (plan, _) = plan_for(k);
        let b = Block::new(f, t, &plan, &mut rng);
        for h in 0..3u32 {
            let mut fails = 0;
            let t0 = Instant::now();
            for _ in 0..trials {
                let pk = b.received_set(0.25, h, &mut rng);
                if b.decode(pk).is_none() {
                    fails += 1;
                }
            }
            println!(
                "T={t} K={k} h={h} : {fails} échecs / {trials} essais ({:.2} %), {:.1} s",
                100.0 * fails as f64 / trials as f64,
                t0.elapsed().as_secs_f64()
            );
        }
    }
}

/// Lit une propriété mémoire du processus courant (Windows, via PowerShell) :
/// `WorkingSet64` (ensemble de travail actuel) ou `PeakWorkingSet64` (pic depuis le lancement).
fn process_mem(prop: &str) -> String {
    let pid = std::process::id();
    match std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            &format!("(Get-Process -Id {pid}).{prop}"),
        ])
        .output()
    {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        Err(e) => format!("lecture impossible ({e})"),
    }
}

/// Bloc et symboles reçus du mode `mem` (tirage déterministe, 25 % de sources perdues, +2).
/// Le plan d'encodage est rendu à l'appelant pour qu'il reste vivant s'il le faut (`mem`).
fn mem_case(t: u16) -> (SourceBlockEncodingPlan, Block, Vec<EncodingPacket>) {
    let mut rng = Rng(0x3e3);
    let f = record_len(16);
    let k = f.div_ceil(u64::from(t)) as u32;
    let (plan, _) = plan_for(k);
    let b = Block::new(f, t, &plan, &mut rng);
    let pk = b.received_set(0.25, 2, &mut rng);
    (plan, b, pk)
}

fn mode_mem(t: u16) {
    // Plan, bloc source et encodeur restent vivants pendant le décodage (mesure d'origine).
    let (plan, b, pk) = mem_case(t);
    let k = b.k;
    let out = b.decode(pk);
    assert!(out.is_some());
    println!(
        "mem T={t} K={k} : PeakWorkingSet64 = {} octets (processus complet : plan, bloc, encodeur, symboles reçus, décodeur)",
        process_mem("PeakWorkingSet64")
    );
    drop(plan);
}

/// Empreinte FNV-1a 64 bits (contrôle du décodage dans un processus séparé).
fn fnv64(data: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in data {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Fichier d'échange `memgen` → `memdec` : T (u16), F (u64), empreinte (u64), nombre de
/// paquets (u32), puis pour chaque paquet sa longueur (u32) et `EncodingPacket::serialize`.
fn encode_packets(t: u16, f: u64, digest: u64, pk: &[EncodingPacket]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&t.to_le_bytes());
    out.extend_from_slice(&f.to_le_bytes());
    out.extend_from_slice(&digest.to_le_bytes());
    out.extend_from_slice(&(pk.len() as u32).to_le_bytes());
    for p in pk {
        let s = p.serialize();
        out.extend_from_slice(&(s.len() as u32).to_le_bytes());
        out.extend_from_slice(&s);
    }
    out
}

fn decode_packets(buf: &[u8]) -> Option<(u16, u64, u64, Vec<EncodingPacket>)> {
    fn take<'a>(buf: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
        if buf.len() < n {
            return None;
        }
        let (a, b) = buf.split_at(n);
        *buf = b;
        Some(a)
    }
    let mut b = buf;
    let t = u16::from_le_bytes(take(&mut b, 2)?.try_into().ok()?);
    let f = u64::from_le_bytes(take(&mut b, 8)?.try_into().ok()?);
    let digest = u64::from_le_bytes(take(&mut b, 8)?.try_into().ok()?);
    let n = u32::from_le_bytes(take(&mut b, 4)?.try_into().ok()?) as usize;
    let mut pk = Vec::with_capacity(n);
    for _ in 0..n {
        let len = u32::from_le_bytes(take(&mut b, 4)?.try_into().ok()?) as usize;
        let s = take(&mut b, len)?;
        if len < 4 {
            return None;
        }
        pk.push(EncodingPacket::deserialize(s));
    }
    if !b.is_empty() {
        return None;
    }
    Some((t, f, digest, pk))
}

fn mode_memgen(t: u16, path: &str) {
    let (_plan, b, pk) = mem_case(t);
    let f = record_len(16);
    let buf = encode_packets(t, f, fnv64(&b.padded), &pk);
    std::fs::write(path, &buf).expect("écriture du fichier de symboles");
    println!(
        "memgen T={t} K={} : {} symboles écrits ({} octets) ; pic du processus générateur (plan + encodeur) = {} octets",
        b.k,
        pk.len(),
        buf.len(),
        process_mem("PeakWorkingSet64")
    );
}

fn mode_memdec(path: &str) {
    let buf = std::fs::read(path).expect("lecture du fichier de symboles");
    let (t, f, digest, pk) = decode_packets(&buf).expect("fichier de symboles invalide");
    drop(buf);
    let n = pk.len();
    let k = f.div_ceil(u64::from(t));
    let ws_loaded = process_mem("WorkingSet64");
    let peak_loaded = process_mem("PeakWorkingSet64");
    let oti = ObjectTransmissionInformation::new(f, t, 1, 1, 4);
    let mut dec = SourceBlockDecoder::new(0, &oti, k * u64::from(t));
    let out = dec.decode(pk).expect("décodage en échec");
    assert_eq!(fnv64(&out), digest, "décodage faux");
    drop(dec);
    println!(
        "memdec T={t} K={k} : {n} symboles chargés ; après chargement WorkingSet64 = {ws_loaded} octets, \
         PeakWorkingSet64 = {peak_loaded} octets ; après décodage PeakWorkingSet64 = {} octets \
         (processus de décodage seul : ni plan ni encodeur)",
        process_mem("PeakWorkingSet64")
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str).unwrap_or("all") {
        "cli" => mode_cli(),
        "encode" => mode_encode(),
        "decode" => mode_decode(),
        "overhead" => mode_overhead(args.get(2).and_then(|s| s.parse().ok()).unwrap_or(300)),
        "mem" => mode_mem(args.get(2).and_then(|s| s.parse().ok()).unwrap_or(256)),
        "memgen" => mode_memgen(
            args.get(2).and_then(|s| s.parse().ok()).unwrap_or(256),
            args.get(3).map(String::as_str).unwrap_or("symbols.bin"),
        ),
        "memdec" => mode_memdec(args.get(2).map(String::as_str).unwrap_or("symbols.bin")),
        "all" => {
            mode_cli();
            mode_encode();
            mode_decode();
            mode_overhead(args.get(2).and_then(|s| s.parse().ok()).unwrap_or(300));
        }
        m => eprintln!("mode inconnu : {m}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_len_matches_v1_record() {
        assert_eq!(record_len(1), 262_144);
        assert_eq!(record_len(16), 262_144 + 32 * 4);
        assert_eq!(record_len(409_600), 262_144 + 32 * 19);
    }

    #[test]
    fn packet_file_round_trip_decodes() {
        let (_plan, b, pk) = mem_case(256);
        let f = record_len(16);
        let buf = encode_packets(256, f, fnv64(&b.padded), &pk);
        let (t, f2, digest, back) = decode_packets(&buf).expect("fichier valide");
        assert_eq!((t, f2, back.len()), (256, f, pk.len()));
        let oti = ObjectTransmissionInformation::new(f, t, 1, 1, 4);
        let mut dec = SourceBlockDecoder::new(0, &oti, b.padded.len() as u64);
        let out = dec.decode(back).expect("décodage");
        assert_eq!(fnv64(&out), digest);
        // Fichier tronqué ou suivi d'octets en trop : refusé.
        assert!(decode_packets(&buf[..buf.len() - 1]).is_none());
        let mut longer = buf.clone();
        longer.push(0);
        assert!(decode_packets(&longer).is_none());
    }
}
