//! Conformité au labo : les vecteurs de `tests/vectors/lab_ldpc_vectors.txt` ont été produits
//! par le CODE DU LABO (`vq_lab_core::ldpc`, crate d'essai `labref/`, voir la documentation de
//! la crate). On vérifie ici que vq-softfec construit les mêmes matrices de parité (empreinte de
//! la liste d'arêtes), produit les mêmes mots de code, et que son décodeur flottant de référence
//! prend les mêmes décisions, au même nombre d'itérations, que le `MinSum` du labo : sur le mot
//! nul (lignes `decode`) et sur des mots de code NON nuls avec NaN, ± inf, ± 0 et valeurs
//! extrêmes injectés (lignes `decode_word`).

use std::collections::HashMap;

use sha2::{Digest, Sha256};
use vq_softfec::awgn::portable_zero_word_llr;
use vq_softfec::code::profile_string;
use vq_softfec::prng::word;
use vq_softfec::{FloatMinSum, FloatScratch, LdpcCode, FF1_CODES, STANDARD_CODES};

const VECTORS: &str = include_str!("vectors/lab_ldpc_vectors.txt");
const FF1_VECTORS: &str = include_str!("vectors/lab_ldpc_ff1_vectors.txt");
const FF1_HR_VECTORS: &str = include_str!("vectors/lab_ldpc_ff1_hr_vectors.txt");

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn pack(bits: &[u8]) -> Vec<u8> {
    bits.chunks(8)
        .map(|c| c.iter().fold(0u8, |a, &b| (a << 1) | (b & 1)))
        .collect()
}

fn fields(line: &str) -> (String, HashMap<String, String>) {
    let mut it = line.split_whitespace();
    let kind = it.next().unwrap_or_default().to_string();
    let map = it
        .filter_map(|t| t.split_once('='))
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    (kind, map)
}

fn num<T: std::str::FromStr>(m: &HashMap<String, String>, k: &str) -> T {
    m[k].parse()
        .unwrap_or_else(|_| panic!("champ {k} illisible : {}", m[k]))
}

fn hex_u64(m: &HashMap<String, String>, k: &str) -> u64 {
    u64::from_str_radix(m[k].trim_start_matches("0x"), 16).expect("hexadécimal")
}

fn code_of(codes: &[LdpcCode], m: &HashMap<String, String>) -> LdpcCode {
    let (n, k): (usize, usize) = (num(m, "n"), num(m, "k"));
    codes
        .iter()
        .find(|c| c.n() == n && c.k() == k)
        .cloned()
        .expect("code standard présent")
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

#[test]
fn parity_matrices_codewords_and_float_decisions_match_the_lab() {
    let codes = vq_softfec::standard_codes();
    assert_eq!(codes.len(), STANDARD_CODES.len());
    assert_eq!(
        check(VECTORS, &codes),
        (12, 24, 36, 36),
        "nombre de vecteurs"
    );
}

/// Codes FF1 à charge alignée (ADR 0012 D4, lot L3) : vecteurs produits par le code du labo
/// (`labref vectors-ff1`), mêmes contrôles que les codes standard.
#[test]
fn ff1_aligned_codes_match_the_lab() {
    let codes = vq_softfec::ff1_codes();
    assert_eq!(codes.len(), FF1_CODES.len());
    assert_eq!(
        check(FF1_VECTORS, &codes),
        (3, 6, 9, 9),
        "nombre de vecteurs"
    );
}

/// Codes FF1 de rendement élevé (identifiants 3 à 6, lot « hauts rendements » ; 3 décidé depuis
/// le 2026-12-03, 4 à 6 EXPÉRIMENTAUX) :
/// vecteurs produits par le code du labo (`labref vectors-ff1-hr`), mêmes contrôles.
#[test]
fn ff1_high_rate_codes_match_the_lab() {
    let codes = vq_softfec::ff1_codes_in(vq_softfec::Ff1CodeSet::WithExperimental);
    assert_eq!(codes.len(), 7);
    assert_eq!(
        check(FF1_HR_VECTORS, &codes),
        (4, 8, 12, 12),
        "nombre de vecteurs"
    );
}

/// Vérifie toutes les lignes de `text` ; rend (codes, mots, décodages du mot nul, décodages de
/// mots non nuls) vérifiés.
fn check(text: &str, codes: &[LdpcCode]) -> (usize, usize, usize, usize) {
    let (mut n_code, mut n_word, mut n_dec, mut n_word_dec) = (0, 0, 0, 0);
    let dec = FloatMinSum::default();
    let mut sc = FloatScratch::default();
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let (kind, m) = fields(line);
        match kind.as_str() {
            "code" => {
                let rebuilt =
                    LdpcCode::standard(num(&m, "n"), num(&m, "num"), num(&m, "den")).unwrap();
                // Le code de PRODUCTION (table `STANDARD_CODES` ou `FF1_CODES`) est contrôlé
                // lui-même, empreinte de `H` comprise, en plus de sa reconstruction.
                let prod = codes
                    .iter()
                    .find(|x| x.n() == rebuilt.n() && x.k() == rebuilt.k())
                    .unwrap_or_else(|| panic!("{} absent de la table", rebuilt.name()));
                for c in [&rebuilt, prod] {
                    assert_eq!(c.k(), num::<usize>(&m, "k"));
                    assert_eq!(c.m(), num::<usize>(&m, "m"));
                    assert_eq!(c.edges(), num::<usize>(&m, "edges"));
                    assert_eq!(c.max_row_degree(), num::<usize>(&m, "max_row_degree"));
                    assert_eq!(c.seed(), hex_u64(&m, "seed"));
                    assert_eq!(c.alpha(), num::<f32>(&m, "alpha"));
                    assert_eq!(profile_string(c.profile()), m["profile"]);
                    assert_eq!(edges_sha(c), m["edges_sha256"], "H de {}", c.name());
                }
                n_code += 1;
            }
            "codeword" => {
                let c = code_of(codes, &m);
                let seed = hex_u64(&m, "info_seed");
                let info: Vec<u8> = (0..c.k())
                    .map(|b| ((word(seed, (b / 64) as u64) >> (b % 64)) & 1) as u8)
                    .collect();
                let w = c.encode(&info).unwrap();
                assert!(c.is_codeword(&w));
                assert_eq!(hex(&pack(&w)), m["bits"], "mot de code de {}", c.name());
                n_word += 1;
            }
            "decode" => {
                let c = code_of(codes, &m);
                let sigma = f64::from_bits(hex_u64(&m, "sigma_bits"));
                let llr = portable_zero_word_llr(sigma, c.n(), hex_u64(&m, "llr_seed"));
                let mut h = Sha256::new();
                for x in &llr {
                    h.update(x.to_le_bytes());
                }
                assert_eq!(hex(&h.finalize()), m["llr_sha256"], "LLR portables");
                let o = dec.decode(&c, &llr, &mut sc).unwrap();
                assert_eq!(u8::from(o.converged), num::<u8>(&m, "converged"), "{line}");
                assert_eq!(o.iterations, num::<u32>(&m, "iterations"), "{line}");
                let zero = sc.hard.iter().all(|&h| h == 0);
                assert_eq!(u8::from(zero), num::<u8>(&m, "zero"), "{line}");
                assert_eq!(hex(&Sha256::digest(pack(&sc.hard))), m["hard_sha256"]);
                n_dec += 1;
            }
            "decode_word" => {
                // Mot de code NON nul, valeurs spéciales injectées (NaN, ± inf, ± 0, extrêmes).
                let c = code_of(codes, &m);
                let seed = hex_u64(&m, "info_seed");
                let info: Vec<u8> = (0..c.k())
                    .map(|b| ((word(seed, (b / 64) as u64) >> (b % 64)) & 1) as u8)
                    .collect();
                let w = c.encode(&info).unwrap();
                let sigma = f64::from_bits(hex_u64(&m, "sigma_bits"));
                let mut llr = portable_zero_word_llr(sigma, c.n(), hex_u64(&m, "llr_seed"));
                for (x, &b) in llr.iter_mut().zip(&w) {
                    if b == 1 {
                        *x = -*x;
                    }
                }
                let mut specials = 0;
                for item in m["inject"].split(';') {
                    let (pos, bits) = item.split_once(':').expect("position:bits");
                    let bits = u32::from_str_radix(bits.trim_start_matches("0x"), 16).unwrap();
                    llr[pos.parse::<usize>().unwrap()] = f32::from_bits(bits);
                    specials += 1;
                }
                assert_eq!(specials, 8, "{line}");
                assert!(llr.iter().any(|x| x.is_nan()) && llr.iter().any(|x| x.is_infinite()));
                let mut h = Sha256::new();
                for x in &llr {
                    h.update(x.to_le_bytes());
                }
                assert_eq!(hex(&h.finalize()), m["llr_sha256"], "LLR du mot {line}");
                let o = dec.decode(&c, &llr, &mut sc).unwrap();
                assert_eq!(u8::from(o.converged), num::<u8>(&m, "converged"), "{line}");
                assert_eq!(o.iterations, num::<u32>(&m, "iterations"), "{line}");
                assert_eq!(u8::from(sc.hard == w), num::<u8>(&m, "match"), "{line}");
                assert_eq!(hex(&Sha256::digest(pack(&sc.hard))), m["hard_sha256"]);
                n_word_dec += 1;
            }
            other => panic!("ligne inconnue : {other}"),
        }
    }
    (n_code, n_word, n_dec, n_word_dec)
}
