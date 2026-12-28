//! Crate d'essai de vq-softfec (hors workspaces) :
//!
//! - `vectors <fichier>` : vecteurs de conformité produits par le CODE DU LABO
//!   (`vq_lab_core::ldpc`) : empreinte SHA-256 de la liste d'arêtes de H de chaque code standard,
//!   deux mots de code par code, issue du `MinSum` du labo sur trois blocs de LLR portables du
//!   mot nul et sur trois mots de code NON nuls avec NaN, ± inf, ± 0 et valeurs extrêmes
//!   injectés ;
//! - `vectors-ff1 <fichier>` : mêmes vecteurs pour les trois codes FF1 à charge alignée
//!   (ADR 0012 D4, lot L3 : LDPC(18720, 6240), (16576, 8288), (18088, 10336)) ;
//! - `vectors-ff1-hr <fichier>` : mêmes vecteurs pour les codes FF1 EXPÉRIMENTAUX de rendement
//!   élevé (identifiants 3 à 6 : LDPC(18576, 12384), (16512, 12384), (18040, 14432),
//!   (19776, 16480)) ;
//! - `speed <fichier.csv> [--passes P] [--n N]` : débit sur un fil du `MinSum` du labo, sur les
//!   MÊMES blocs de LLR que `softfec_bench speed` (générateur `vq_softfec::awgn::zero_word_llr`,
//!   même graine, mêmes points), avec le rapport au labo passe par passe (médiane, min, max).
//!
//! # Vecteurs figés de `crates/softfec/tests/vectors/`
//!
//! `tests/vectors/lab_ldpc_vectors.txt` est PRODUIT PAR LE CODE DU LABO (`vq-lab-core`), au
//! moyen de la présente crate d'essai (`crates/softfec/labref/`) : un workspace à elle seule (ni membre du
//! workspace principal ni du labo), qui dépend par chemin de `vq-lab-core` et de `vq-softfec`.
//! Pour régénérer les vecteurs (aucune modification de `research/lab/` n'est nécessaire) :
//!
//! ```text
//! source tools/env.sh
//! cd crates/softfec/labref
//! cp ../../../research/lab/Cargo.lock .        # mêmes versions que le labo, résolution hors ligne
//! CARGO_TARGET_DIR=../../../target/softfec-scratch \
//!     cargo run --release --offline -- vectors ../tests/vectors/lab_ldpc_vectors.txt
//! rm Cargo.lock                       # non versionné
//! git diff --stat ../tests/vectors    # vide tant que ni le labo ni la formule n'ont changé
//! ```
//!
//! Le fichier contient, pour chaque code standard : l'empreinte SHA-256 de la liste d'arêtes de
//! `H`, deux mots de code de charges pseudo-aléatoires, et l'issue du `MinSum` du labo
//! (convergence, itérations, empreinte des décisions) sur trois blocs de LLR portables du mot
//! nul (`awgn::portable_zero_word_llr`) et sur trois mots de code NON nuls dont les LLR
//! portent des valeurs spéciales injectées (NaN, ± inf, ± 0, ± 1e30, 1e-30). `speed` mesure
//! aussi le débit du décodeur du labo, entrelacé avec ceux de `vq-softfec`, avec le rapport au
//! labo passe par passe : `cargo run --release --offline -- speed <csv> [--n N]`.
//!
//! Les vecteurs figés du décodeur entier (`tests/vectors/int_decoder_vectors.txt`) sont produits
//! par `vq-softfec` : `cargo test -p vq-softfec --test int_vectors -- --ignored regenerate`. Ils
//! figent l'ENTRÉE (σ en bits, graine) autant que la sortie : leur vérification n'appelle aucune
//! fonction de la bibliothèque mathématique de la plateforme (voir le module `selftest`).
//!
//! Autres fichiers du labo : `lab_ldpc_ff1_vectors.txt` (codes FF1 0 à 2, commande `vectors-ff1`) et
//! `lab_ldpc_ff1_hr_vectors.txt` (codes 3 à 6, commande `vectors-ff1-hr`).

use std::fmt::Write as _;
use std::time::Instant;

use sha2::{Digest, Sha256};
use vq_lab_core::ldpc::{DecodeScratch, LdpcCode, MinSum, SplitMix};
use vq_lab_core::prng::{mix64, word};

const CODES: [(usize, u32, u32); 12] = [
    (2016, 1, 4),
    (2016, 1, 3),
    (2016, 1, 2),
    (2016, 2, 3),
    (2016, 3, 4),
    (2016, 5, 6),
    (16128, 1, 4),
    (16128, 1, 3),
    (16128, 1, 2),
    (16128, 2, 3),
    (16128, 3, 4),
    (16128, 5, 6),
];

/// Seuils BI-AWGN revalidés publiés par le labo (CODES.md §4.1), mêmes valeurs que
/// `softfec_bench` : points de mesure du débit.
const LAB_SIGMA: [f64; 12] = [
    1.2078, 1.0542, 0.8282, 0.6681, 0.5950, 0.5231, 1.2715, 1.1099, 0.8841, 0.7067, 0.6281, 0.5507,
];

/// Graine des blocs de mesure de débit (identique à `softfec_bench`).
const SPEED_SEED: u64 = 0x50F7_FEC0_5BEE_D001;

fn hex(b: &[u8]) -> String {
    let mut s = String::with_capacity(2 * b.len());
    for x in b {
        let _ = write!(s, "{x:02x}");
    }
    s
}

fn pack(bits: &[u8]) -> Vec<u8> {
    bits.chunks(8)
        .map(|c| c.iter().fold(0u8, |a, &b| (a << 1) | (b & 1)))
        .collect()
}

fn edges_sha(c: &LdpcCode) -> String {
    let mut h = Sha256::new();
    for r in 0..c.m() {
        for &col in c.row(r) {
            h.update((r as u32).to_le_bytes());
            h.update(col.to_le_bytes());
        }
    }
    hex(&h.finalize())
}

/// LLR portables du mot nul (formule documentée dans `vq_softfec::awgn::portable_zero_word_llr`,
/// RÉÉCRITE ici avec le générateur du labo).
fn portable_llr(sigma: f64, n: usize, seed: u64) -> Vec<f32> {
    let mut rng = SplitMix::new(seed);
    let s2 = sigma * sigma;
    (0..n)
        .map(|_| {
            let mut s = 0.0f64;
            for _ in 0..12 {
                s += (rng.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64);
            }
            let y = 1.0 + sigma * (s - 6.0);
            (2.0 * y / s2) as f32
        })
        .collect()
}

/// Codes FF1 à charge alignée (ADR 0012 D4), construits par `LdpcCode::standard` DU LABO :
/// `(n, num, den)`, identifiants 0, 1, 2. Leurs indices de graine suivent ceux de `CODES`.
const FF1_CODES: [(usize, u32, u32); 3] = [(18720, 1, 3), (16576, 1, 2), (18088, 4, 7)];

fn vectors(path: &str) {
    vectors_for(&CODES, 0, "", path);
}

/// Vecteurs des codes FF1 (lot L3 de l'ADR 0012), même format que `vectors`.
fn vectors_ff1(path: &str) {
    vectors_for(
        &FF1_CODES,
        CODES.len(),
        "# Codes FF1 à charge alignée (ADR 0012 D4, lot L3) : LdpcCode::standard du labo aux\n\
         # longueurs 18720 (1/3), 16576 (1/2), 18088 (4/7) ; indices de graine 12, 13, 14.\n",
        path,
    );
}

/// Codes FF1 EXPÉRIMENTAUX de rendement élevé (identifiants 3 à 6), construits par
/// `LdpcCode::standard` DU LABO ; indices de graine à la suite de `FF1_CODES`.
const FF1_HR_CODES: [(usize, u32, u32); 4] =
    [(18576, 2, 3), (16512, 3, 4), (18040, 4, 5), (19776, 5, 6)];

/// Vecteurs des codes FF1 de rendement élevé (lot « hauts rendements »), même format.
fn vectors_ff1_hr(path: &str) {
    vectors_for(
        &FF1_HR_CODES,
        CODES.len() + FF1_CODES.len(),
        "# Codes FF1 EXPÉRIMENTAUX de rendement élevé (identifiants 3 à 6, lot « hauts\n\
         # rendements ») : LdpcCode::standard du labo aux longueurs 18576 (2/3), 16512 (3/4),\n\
         # 18040 (4/5), 19776 (5/6) ; indices de graine 15, 16, 17, 18. Fichier produit par\n\
         # la commande `vectors-ff1-hr` (et non `vectors`, mention commune ci-dessus).\n",
        path,
    );
}

/// Écrit les vecteurs des codes `codes` ; `first` = indice de graine du premier code.
fn vectors_for(codes: &[(usize, u32, u32)], first: usize, extra: &str, path: &str) {
    let mut out = String::new();
    out.push_str(
        "# vq-softfec : vecteurs de conformité PRODUITS PAR LE CODE DU LABO\n\
         # (vq_lab_core::ldpc, LdpcCode::standard et MinSum::default), crate d'essai\n\
         # work/softfec/labref (copie : crates/softfec/labref/), commande `vectors`.\n\
         # code : edges_sha256 = SHA-256 de (r u32 LE, c u32 LE) pour r = 0..m, c = colonnes\n\
         #        triées de la ligne r.\n\
         # codeword : info bit i = (word(info_seed, i/64) >> (i % 64)) & 1, word(key, j) =\n\
         #        mix64(key + (j+1)·G) ; bits = mot de code entier, octets MSB d'abord.\n\
         # decode : LLR portables (Irwin-Hall, 12 uniformes, SplitMix(llr_seed)), σ = f64 de\n\
         #        bits sigma_bits ; llr_sha256 = SHA-256 des f32 LE ; hard_sha256 = SHA-256 des\n\
         #        décisions dures empaquetées MSB d'abord.\n\
         # decode_word : mot de code NON nul (info_seed, formule de codeword), LLR portables de\n\
         #        σ = sigma_bits et llr_seed, signe inversé où le bit du mot vaut 1, puis\n\
         #        valeurs injectées dans l'ordre (inject = position:bits f32 ; NaN, ± inf,\n\
         #        ± 0, ± 1e30, 1e-30) ; match = décisions égales au mot émis.\n",
    );
    out.push_str(extra);
    for (j, &(n, num, den)) in codes.iter().enumerate() {
        let i = first + j;
        let c = LdpcCode::standard(n, num, den).expect("code standard");
        let _ = writeln!(
            out,
            "code n={} k={} num={num} den={den} m={} edges={} max_row_degree={} seed={:#018x} alpha={} profile={} edges_sha256={}",
            c.n,
            c.k,
            c.m(),
            c.edges(),
            c.max_row_degree(),
            c.seed,
            c.alpha,
            vq_lab_core::ldpc::profile_string(&c.profile),
            edges_sha(&c)
        );
        for j in 0..2u64 {
            let info_seed =
                mix64(0xC0DE_0000_0000_0000 ^ ((n as u64) << 20) ^ ((c.k as u64) << 4) ^ j);
            let info: Vec<u8> = (0..c.k)
                .map(|b| ((word(info_seed, (b / 64) as u64) >> (b % 64)) & 1) as u8)
                .collect();
            let w = c.encode(&info);
            assert!(c.is_codeword(&w));
            let _ = writeln!(
                out,
                "codeword n={} k={} info_seed={info_seed:#018x} bits={}",
                c.n,
                c.k,
                hex(&pack(&w))
            );
        }
        let limit = vq_lab_core::ldpc::biawgn_sigma_limit(c.rate());
        let dec = MinSum::default();
        let mut sc = DecodeScratch::default();
        for (f_i, f) in [0.80f64, 0.90, 1.00].iter().enumerate() {
            let sigma = limit * f;
            let llr_seed = mix64(0x11A2_B000_0000_0000 ^ ((i as u64) << 8) ^ f_i as u64);
            let llr = portable_llr(sigma, c.n, llr_seed);
            let mut h = Sha256::new();
            for x in &llr {
                h.update(x.to_le_bytes());
            }
            let llr_sha = hex(&h.finalize());
            let o = dec.decode(&c, &llr, &mut sc);
            let hard_sha = hex(&Sha256::digest(pack(&sc.hard)));
            let _ = writeln!(
                out,
                "decode n={} k={} sigma_bits={:#018x} llr_seed={llr_seed:#018x} llr_sha256={llr_sha} converged={} iterations={} zero={} hard_sha256={hard_sha}",
                c.n,
                c.k,
                sigma.to_bits(),
                u8::from(o.converged),
                o.iterations,
                u8::from(o.zero)
            );
        }
        // Mots de code NON nuls, avec valeurs spéciales injectées (NaN, ± inf, ± 0, très grandes
        // et très petites) : fige l'équivalence du décodeur flottant au-delà du mot nul.
        // σ = 0,65 / 0,75 / 0,85 × limite : de facile à proche du seuil, pour avoir des
        // convergences (avec itérations) et des échecs.
        for (f_i, f) in [0.65f64, 0.75, 0.85].iter().enumerate() {
            let sigma = limit * f;
            let info_seed = mix64(0xD0DE_0000_0000_0000 ^ ((i as u64) << 8) ^ f_i as u64);
            let info: Vec<u8> = (0..c.k)
                .map(|b| ((word(info_seed, (b / 64) as u64) >> (b % 64)) & 1) as u8)
                .collect();
            let w = c.encode(&info);
            let llr_seed = mix64(0x11A2_C000_0000_0000 ^ ((i as u64) << 8) ^ f_i as u64);
            let mut llr = portable_llr(sigma, c.n, llr_seed);
            for (x, &b) in llr.iter_mut().zip(&w) {
                if b == 1 {
                    *x = -*x;
                }
            }
            let specials = [
                f32::NAN,
                f32::INFINITY,
                f32::NEG_INFINITY,
                0.0,
                -0.0,
                1e30,
                -1e30,
                1e-30,
            ];
            let mut inject = Vec::new();
            for (j, &v) in specials.iter().enumerate() {
                let pos = (mix64(llr_seed ^ (j as u64 + 1)) % c.n as u64) as usize;
                llr[pos] = v;
                inject.push(format!("{pos}:{:#010x}", v.to_bits()));
            }
            let mut h = Sha256::new();
            for x in &llr {
                h.update(x.to_le_bytes());
            }
            let llr_sha = hex(&h.finalize());
            let o = dec.decode(&c, &llr, &mut sc);
            let hard_sha = hex(&Sha256::digest(pack(&sc.hard)));
            let _ = writeln!(
                out,
                "decode_word n={} k={} info_seed={info_seed:#018x} sigma_bits={:#018x} llr_seed={llr_seed:#018x} inject={} llr_sha256={llr_sha} converged={} iterations={} match={} hard_sha256={hard_sha}",
                c.n,
                c.k,
                sigma.to_bits(),
                inject.join(";"),
                u8::from(o.converged),
                o.iterations,
                u8::from(sc.hard == w)
            );
        }
        eprintln!("{} : ok", c.name());
    }
    std::fs::write(path, out).expect("écriture des vecteurs");
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn speed(path: &str, passes: usize, only_n: Option<usize>) {
    let mut csv = String::from(
        "decoder,code,n,k,payload_bytes,point,sigma,esn0_db,blocks,passes,median_mbit_s,min_mbit_s,max_mbit_s,mean_iter,bler,median_kio_s_utiles,ratio_labo_median,ratio_labo_min,ratio_labo_max\n",
    );
    for (i, &(n, num, den)) in CODES.iter().enumerate() {
        if only_n.is_some_and(|x| x != n) {
            continue;
        }
        let c = LdpcCode::standard(n, num, den).expect("code standard");
        let payload = c.k / 8 - 4;
        let blocks: u64 = if n <= 2016 { 512 } else { 64 };
        for (point, db) in [("seuil", 0.0), ("+1dB", 1.0), ("+3dB", 3.0)] {
            let sigma = vq_softfec::awgn::sigma_shift_db(LAB_SIGMA[i], db);
            let mut data = Vec::with_capacity(blocks as usize);
            for b in 0..blocks {
                let mut v = Vec::new();
                vq_softfec::awgn::zero_word_llr(sigma, n, SPEED_SEED, b, &mut v);
                data.push(v);
            }
            let qdata: Vec<Vec<i8>> = data
                .iter()
                .map(|v| {
                    v.iter()
                        .map(|&x| vq_softfec::quantize_llr(x, vq_softfec::LLR_SCALE))
                        .collect()
                })
                .collect();
            let sfc = vq_softfec::LdpcCode::standard(n, num, den).expect("code");
            let dec = MinSum::default();
            let fdec = vq_softfec::FloatMinSum::default();
            let idec = vq_softfec::IntMinSum::default();
            let mut sc = DecodeScratch::default();
            let mut fs = vq_softfec::FloatScratch::for_code(&sfc);
            let mut is = vq_softfec::IntScratch::for_code(&sfc);
            let mut bs: vq_softfec::BatchScratch = vq_softfec::BatchScratch::for_code(&sfc);
            // Décodeurs mesurés ENTRELACÉS (une passe de chacun à tour de rôle) : une variation
            // de charge de la machine les touche tous de la même façon.
            let names = [
                "labo_f32",
                "softfec_flottant",
                "softfec_entier",
                "softfec_entier_lot",
            ];
            const D: usize = 4;
            let mut pass = |d: usize| -> (u64, u64) {
                let (mut ok, mut it) = (0u64, 0u64);
                match d {
                    0 => {
                        for l in &data {
                            let o = dec.decode(&c, l, &mut sc);
                            ok += u64::from(o.converged && o.zero);
                            it += u64::from(o.iterations);
                        }
                    }
                    1 => {
                        for l in &data {
                            let o = fdec.decode(&sfc, l, &mut fs).expect("n");
                            ok += u64::from(o.converged && fs.hard.iter().all(|&h| h == 0));
                            it += u64::from(o.iterations);
                        }
                    }
                    2 => {
                        for l in &qdata {
                            let o = idec.decode(&sfc, l, &mut is).expect("n");
                            ok += u64::from(o.converged && is.hard.iter().all(|&h| h == 0));
                            it += u64::from(o.iterations);
                        }
                    }
                    _ => {
                        for chunk in qdata.chunks(vq_softfec::BATCH) {
                            let refs: Vec<&[i8]> = chunk.iter().map(|v| v.as_slice()).collect();
                            let out = idec.decode_batch(&sfc, &refs, &mut bs).expect("n");
                            for (j, o) in out.iter().enumerate().take(chunk.len()) {
                                ok += u64::from(o.converged && bs.hard(j).iter().all(|&h| h == 0));
                                it += u64::from(o.iterations);
                            }
                        }
                    }
                }
                (ok, it)
            };
            let mut it = [0u64; D];
            let mut ok = [0u64; D];
            for d in 0..D {
                (ok[d], it[d]) = pass(d);
            }
            let mut rates = vec![Vec::with_capacity(passes); D];
            for _ in 0..passes {
                for (d, r) in rates.iter_mut().enumerate() {
                    let t = Instant::now();
                    std::hint::black_box(pass(d));
                    let s = t.elapsed().as_secs_f64();
                    r.push(blocks as f64 * n as f64 / s / 1e6);
                }
            }
            // Rapport au labo PASSE PAR PASSE (passes entrelacées, donc appariées dans le temps) :
            // médiane, minimum et maximum sur les `passes` passes.
            let ratios: Vec<(f64, f64, f64)> = (0..D)
                .map(|d| {
                    let mut r: Vec<f64> = (0..passes).map(|p| rates[d][p] / rates[0][p]).collect();
                    let (mn, mx) = r
                        .iter()
                        .fold((f64::INFINITY, 0.0f64), |a, &x| (a.0.min(x), a.1.max(x)));
                    (median(&mut r), mn, mx)
                })
                .collect();
            let mut meds = [0.0; D];
            for d in 0..D {
                let (mn, mx) = rates[d]
                    .iter()
                    .fold((f64::INFINITY, 0.0f64), |a, &r| (a.0.min(r), a.1.max(r)));
                let med = median(&mut rates[d]);
                meds[d] = med;
                let bler = 1.0 - ok[d] as f64 / blocks as f64;
                let kio = med * 1e6 / n as f64 * payload as f64 * (1.0 - bler) / 1024.0;
                let _ = writeln!(
                    csv,
                    "{},{},{n},{},{payload},{point},{sigma:.6},{:.3},{blocks},{passes},{med:.3},{mn:.3},{mx:.3},{:.2},{bler:.4},{kio:.1},{:.3},{:.3},{:.3}",
                    names[d],
                    format!("\"{}\"", c.name()),
                    c.k,
                    vq_softfec::awgn::esn0_db(sigma),
                    it[d] as f64 / blocks as f64,
                    ratios[d].0,
                    ratios[d].1,
                    ratios[d].2
                );
            }
            eprintln!(
                "{:<18} {point:<6} labo {:>7.2}  flottant {:>7.2}  entier {:>7.2}  lot {:>7.2} Mbit/s  entier/labo {:.2}  lot/labo {:.2}",
                c.name(),
                meds[0],
                meds[1],
                meds[2],
                meds[3],
                meds[2] / meds[0],
                meds[3] / meds[0]
            );
        }
    }
    std::fs::write(path, csv).expect("écriture du CSV");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| -> Option<String> {
        args.iter()
            .position(|a| a == k)
            .and_then(|p| args.get(p + 1).cloned())
    };
    match args.first().map(String::as_str) {
        Some("vectors") => vectors(args.get(1).expect("chemin de sortie")),
        Some("vectors-ff1") => vectors_ff1(args.get(1).expect("chemin de sortie")),
        Some("vectors-ff1-hr") => vectors_ff1_hr(args.get(1).expect("chemin de sortie")),
        Some("speed") => speed(
            args.get(1).expect("chemin du CSV"),
            get("--passes").and_then(|s| s.parse().ok()).unwrap_or(5),
            get("--n").and_then(|s| s.parse().ok()),
        ),
        _ => {
            eprintln!(
                "usage : softfec-labref vectors <fichier> | vectors-ff1 <fichier> | vectors-ff1-hr <fichier> | speed <csv> [--passes P] [--n N]"
            );
            std::process::exit(2);
        }
    }
}
