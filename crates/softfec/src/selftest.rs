//! Vecteurs figés du décodeur entier : génération et vérification, sans dépendance externe (le
//! même contrôle tourne dans `tests/int_vectors.rs` et dans `softfec_bench selftest`, qui peut
//! être lancé sur un téléphone arm64 pour vérifier la reproductibilité inter-plateformes).
//!
//! Entrées : pour chaque code standard, trois blocs de LLR portables
//! ([`crate::awgn::portable_zero_word_llr`], σ = 0,80 / 0,90 / 1,00 × limite de Shannon),
//! quantifiés par [`crate::quantize_llr`] à [`crate::LLR_SCALE`] ; plus, sur LDPC(2016,1008),
//! trois entrées dégénérées (tout nul, tout à −127, moitié effacée) ; puis (lot L3 de l'ADR
//! 0012, lignes ajoutées à la fin) les trois codes FF1 à charge alignée, et après eux (lot
//! « hauts rendements », lignes ajoutées à la fin) les codes FF1 3 à 6. Sorties : convergence,
//! itérations, empreintes des décisions dures et des a posteriori `i16`.
//!
//! L'ENTRÉE est figée dans le fichier, pas seulement la sortie : chaque ligne porte `σ` en bits
//! `f64` (`sigma_bits`) et la graine (`llr_seed`). La limite de Shannon, calculée avec `exp` et
//! `ln_1p` de la bibliothèque mathématique de la plateforme, ne sert qu'à la GÉNÉRATION ; la
//! vérification reconstruit les LLR avec les seules opérations IEEE de base (addition,
//! multiplication, division, conversion), identiques partout. Le contrôle distingue une
//! différence d'ENTRÉE (empreinte des LLR `i8` : la reconstruction diffère, le décodeur n'est
//! pas en cause) d'une différence de SORTIE du décodeur.
//!
//! Empreinte : `h = 0x5346_4543_4856_3031` puis `h = mix64(h ^ v)` pour chaque valeur `v`
//! (convertie en `u64`) ; détecte une dérive, n'est pas une empreinte cryptographique.

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::awgn::{biawgn_sigma_limit, portable_zero_word_llr};
use crate::prng::mix64;
use crate::{quantize_llr, Ff1CodeSet, IntMinSum, IntScratch, LdpcCode, LLR_SCALE, STANDARD_CODES};

fn digest<I: IntoIterator<Item = u64>>(it: I) -> u64 {
    it.into_iter()
        .fold(0x5346_4543_4856_3031u64, |h, v| mix64(h ^ v))
}

/// Entrée d'un cas : bloc bruité (σ figé en bits, graine) ou entrée dégénérée nommée.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Input {
    Awgn { sigma: f64, seed: u64 },
    Zeros,
    AllWrong,
    HalfErased,
}

impl Input {
    /// LLR `i8` de l'entrée pour un code de longueur `n` (opérations IEEE de base seulement).
    fn llr(self, n: usize) -> Vec<i8> {
        match self {
            Input::Awgn { sigma, seed } => portable_zero_word_llr(sigma, n, seed)
                .iter()
                .map(|&x| quantize_llr(x, LLR_SCALE))
                .collect(),
            Input::Zeros => vec![0; n],
            Input::AllWrong => vec![-127; n],
            Input::HalfErased => (0..n).map(|j| if j % 2 == 0 { 0 } else { 40 }).collect(),
        }
    }
}

/// Cas à GÉNÉRER : (étiquette, code, entrée). Seul endroit où la limite de Shannon (libm) sert.
fn generated_cases() -> Vec<(String, LdpcCode, Input)> {
    let mut v = Vec::new();
    for (i, &(n, num, den)) in STANDARD_CODES.iter().enumerate() {
        let Ok(c) = LdpcCode::standard(n, num, den) else {
            continue;
        };
        let limit = biawgn_sigma_limit(c.rate());
        for (fi, f) in [0.80f64, 0.90, 1.00].iter().enumerate() {
            let seed = mix64(0x1A7E_0000_0000_0000 ^ ((i as u64) << 8) ^ fi as u64);
            let input = Input::Awgn {
                sigma: limit * f,
                seed,
            };
            v.push((format!("awgn{fi}"), c.clone(), input));
        }
        if (n, num, den) == (2016, 1, 2) {
            v.push(("zeros".into(), c.clone(), Input::Zeros));
            v.push(("all_wrong".into(), c.clone(), Input::AllWrong));
            v.push(("half_erased".into(), c.clone(), Input::HalfErased));
        }
    }
    // Codes FF1 à charge alignée (ADR 0012 D4), ajoutés APRÈS les cas d'origine (lot L3) : les
    // 39 premières lignes du fichier figé sont inchangées ; graines dans la suite des indices.
    // Lot « hauts rendements » : les codes 3 à 6 suivent (lignes ajoutées à la fin ; 3 décidé
    // depuis le 2026-12-03, 4 à 6 EXPÉRIMENTAUX) ; ce contrôle de l'arithmétique du décodeur
    // ne rend pas les codes 4 à 6 admissibles au produit. Ordre des lignes inchangé.
    for (j, c) in crate::ff1_codes_in(Ff1CodeSet::WithExperimental)
        .into_iter()
        .enumerate()
    {
        let i = STANDARD_CODES.len() + j;
        let limit = biawgn_sigma_limit(c.rate());
        for (fi, f) in [0.80f64, 0.90, 1.00].iter().enumerate() {
            let seed = mix64(0x1A7E_0000_0000_0000 ^ ((i as u64) << 8) ^ fi as u64);
            let input = Input::Awgn {
                sigma: limit * f,
                seed,
            };
            v.push((format!("awgn{fi}"), c.clone(), input));
        }
    }
    v
}

/// Partie « entrée » d'une ligne (identification du cas et empreinte des LLR).
fn input_fields(label: &str, c: &LdpcCode, input: Input, llr: &[i8]) -> String {
    let (sb, sd) = match input {
        Input::Awgn { sigma, seed } => (
            format!("{:#018x}", sigma.to_bits()),
            format!("{seed:#018x}"),
        ),
        _ => ("-".into(), "-".into()),
    };
    format!(
        "int n={} k={} case={label} sigma_bits={sb} llr_seed={sd} llr={:#018x}",
        c.n(),
        c.k(),
        digest(llr.iter().map(|&x| x as u8 as u64)),
    )
}

/// Partie « sortie » d'une ligne (issue du décodeur entier).
fn output_fields(c: &LdpcCode, llr: &[i8]) -> String {
    let dec = IntMinSum::default();
    let mut sc = IntScratch::for_code(c);
    let o = match dec.decode(c, llr, &mut sc) {
        Ok(o) => o,
        Err(e) => return format!("erreur {e}"),
    };
    format!(
        "converged={} iterations={} hard={:#018x} posterior={:#018x}",
        u8::from(o.converged),
        o.iterations,
        digest(sc.hard.iter().map(|&x| u64::from(x))),
        digest(sc.posterior().map(|x| x as u16 as u64)),
    )
}

/// Texte complet des vecteurs (écrit dans `tests/vectors/int_decoder_vectors.txt`).
pub fn generate_int_vectors() -> String {
    let mut out = String::from(
        "# vq-softfec : vecteurs FIGÉS du décodeur entier (IntMinSum::default, LLR_SCALE),\n\
         # produits par vq_softfec::selftest::generate_int_vectors. Format : src/selftest.rs.\n\
         # Entrée figée : sigma_bits (σ, bits f64) et llr_seed ; llr = empreinte des LLR i8.\n",
    );
    for (label, c, input) in generated_cases() {
        let llr = input.llr(c.n());
        let _ = writeln!(
            out,
            "{} {}",
            input_fields(&label, &c, input, &llr),
            output_fields(&c, &llr)
        );
    }
    out
}

fn parse_u64(s: &str) -> Option<u64> {
    u64::from_str_radix(s.strip_prefix("0x")?, 16).ok()
}

/// Reconstruit (étiquette, code, entrée) d'une ligne figée, sans aucun calcul de libm.
fn parse_case(line: &str) -> Result<(String, LdpcCode, Input), String> {
    let f: HashMap<&str, &str> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|t| t.split_once('='))
        .collect();
    let get = |k: &str| {
        f.get(k)
            .copied()
            .ok_or(format!("champ {k} absent : {line}"))
    };
    let n: usize = get("n")?
        .parse()
        .map_err(|_| format!("n illisible : {line}"))?;
    let k: usize = get("k")?
        .parse()
        .map_err(|_| format!("k illisible : {line}"))?;
    let c = STANDARD_CODES
        .iter()
        .copied()
        .chain(
            Ff1CodeSet::WithExperimental
                .entries()
                .map(|(_, n, a, b)| (n, a, b)),
        )
        .filter(|s| s.0 == n)
        .filter_map(|(n, a, b)| LdpcCode::standard(n, a, b).ok())
        .find(|c| c.k() == k)
        .ok_or(format!("code inconnu : {line}"))?;
    let label = get("case")?.to_string();
    let input = match label.as_str() {
        "zeros" => Input::Zeros,
        "all_wrong" => Input::AllWrong,
        "half_erased" => Input::HalfErased,
        _ => Input::Awgn {
            sigma: f64::from_bits(
                parse_u64(get("sigma_bits")?).ok_or(format!("sigma_bits illisible : {line}"))?,
            ),
            seed: parse_u64(get("llr_seed")?).ok_or(format!("llr_seed illisible : {line}"))?,
        },
    };
    Ok((label, c, input))
}

/// Vérifie `text` (vecteurs figés) contre le décodeur courant : nombre de cas vérifiés, ou la
/// liste des cas différents, chacun marqué ENTRÉE (LLR reconstruits différents : la
/// reconstruction de l'entrée est en cause, pas le décodeur) ou SORTIE (même entrée, issue du
/// décodeur différente).
pub fn check_int_vectors(text: &str) -> Result<usize, String> {
    let mut count = 0;
    let mut errors = String::new();
    for exp in text
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        count += 1;
        let (label, c, input) = parse_case(exp)?;
        let llr = input.llr(c.n());
        let inp = input_fields(&label, &c, input, &llr);
        let Some(exp_out) = exp.strip_prefix(inp.as_str()) else {
            let _ = writeln!(
                errors,
                "ENTRÉE différente :\n  attendu : {exp}\n  obtenu  : {inp}"
            );
            continue;
        };
        let out = output_fields(&c, &llr);
        if exp_out.trim_start() != out {
            let _ = writeln!(
                errors,
                "SORTIE du décodeur différente ({} case={label}) :\n  attendu : {}\n  obtenu  : {out}",
                c.name(),
                exp_out.trim_start()
            );
        }
    }
    if count != generated_cases().len() {
        let _ = writeln!(
            errors,
            "{} lignes figées, {} cas attendus",
            count,
            generated_cases().len()
        );
    }
    if errors.is_empty() {
        Ok(count)
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROZEN: &str = include_str!("../tests/vectors/int_decoder_vectors.txt");

    #[test]
    fn input_and_output_mismatches_are_reported_separately() {
        let line = FROZEN
            .lines()
            .find(|l| l.contains("case=awgn1"))
            .expect("ligne awgn");
        // σ altéré d'un ulp dans le fichier : l'entrée est reconstruite à partir du fichier,
        // donc l'empreinte des LLR change (ou non) : jamais une « SORTIE » à tort si elle change.
        let (_, c, input) = parse_case(line).unwrap();
        let Input::Awgn { sigma, seed } = input else {
            panic!("cas awgn attendu")
        };
        let bumped = line.replace(
            &format!("sigma_bits={:#018x}", sigma.to_bits()),
            &format!("sigma_bits={:#018x}", (sigma * 1.5).to_bits()),
        );
        assert_ne!(bumped, line);
        let e = check_int_vectors(&bumped).unwrap_err();
        assert!(e.starts_with("ENTRÉE"), "{e}");
        // Sortie altérée (itérations) : SORTIE.
        let o = output_fields(&c, &Input::Awgn { sigma, seed }.llr(c.n()));
        let it = o.split_whitespace().nth(1).unwrap();
        let tampered = line.replace(it, "iterations=999");
        let e = check_int_vectors(&tampered).unwrap_err();
        assert!(e.starts_with("SORTIE"), "{e}");
    }

    #[test]
    fn frozen_cases_are_the_generated_cases() {
        // Mêmes cas, mêmes graines ; σ figé égal à celui que calcule la libm à quelques ulp près
        // (égal exactement sur x86_64 ; une autre libm peut différer de quelques ulp sans effet
        // sur le contrôle, l'entrée venant du fichier).
        let frozen: Vec<&str> = FROZEN
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .collect();
        let gen = generated_cases();
        assert_eq!(frozen.len(), gen.len());
        for ((gl, gc, g), line) in gen.iter().zip(frozen) {
            let (pl, pc, p) = parse_case(line).unwrap();
            assert_eq!((gl, gc.n(), gc.k()), (&pl, pc.n(), pc.k()), "{line}");
            match (*g, p) {
                (Input::Awgn { sigma: a, seed: s }, Input::Awgn { sigma: b, seed: t }) => {
                    assert_eq!(s, t, "{line}");
                    assert!(a.to_bits().abs_diff(b.to_bits()) <= 64, "{line}");
                }
                (a, b) => assert_eq!(a, b, "{line}"),
            }
        }
    }
}
