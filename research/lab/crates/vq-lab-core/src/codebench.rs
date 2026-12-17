//! Banc SYNTHÉTIQUE des codes (CODES.md §4) : canaux à vérité connue (BI-AWGN, BSC), seuils de
//! décodage mesurés et comparés à la capacité, coût de décodage sur un fil, et équivalence
//! « mot nul + signes » contre « vrai mot de code encodé ».
//!
//! Nombres aléatoires communs : le bruit du bloc `b` dérive de `(graine, b)` seulement ; il est
//! le même à tous les points d'un balayage (la courbe du taux d'erreur de bloc en fonction du
//! bruit est monotone à bruit commun, ce qui stabilise la dichotomie).

use std::time::Instant;

use rayon::prelude::*;
use serde::Serialize;

use crate::analyze::wilson95;
use crate::ldpc::{
    biawgn_capacity, biawgn_sigma_limit, bsc_p_limit, h2, DecodeScratch, MinSum, SplitMix,
};
use crate::prng::mix64;
use crate::softcode::{decode_block, CodeSpec};

/// Canal synthétique.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    /// Entrée binaire ±1, bruit gaussien d'écart-type σ.
    Awgn,
    /// Canal binaire symétrique de probabilité p.
    Bsc,
}

impl Channel {
    /// Nom.
    pub fn name(self) -> &'static str {
        match self {
            Channel::Awgn => "awgn",
            Channel::Bsc => "bsc",
        }
    }

    /// Paramètre à capacité égale au rendement (limite de Shannon à entrée binaire).
    pub fn limit(self, rate: f64) -> f64 {
        match self {
            Channel::Awgn => biawgn_sigma_limit(rate),
            Channel::Bsc => bsc_p_limit(rate),
        }
    }

    /// Capacité au paramètre `x`.
    pub fn capacity(self, x: f64) -> f64 {
        match self {
            Channel::Awgn => biawgn_capacity(x),
            Channel::Bsc => 1.0 - h2(x),
        }
    }
}

/// Bloc ramené au mot nul : (LLR signés, erreurs dures).
fn zero_block(ch: Channel, x: f64, n: usize, seed: u64, b: u64) -> (Vec<f32>, Vec<u8>) {
    let mut rng = SplitMix::new(mix64(seed ^ mix64(b)));
    let mut llr = Vec::with_capacity(n);
    let mut err = Vec::with_capacity(n);
    match ch {
        Channel::Awgn => {
            for _ in 0..n {
                let y = 1.0 + x * rng.gaussian();
                llr.push((2.0 * y / (x * x)) as f32);
                err.push(u8::from(y < 0.0));
            }
        }
        Channel::Bsc => {
            let l = ((1.0 - x) / x).ln() as f32;
            for _ in 0..n {
                let flip = rng.unit() < x;
                llr.push(if flip { -l } else { l });
                err.push(u8::from(flip));
            }
        }
    }
    (llr, err)
}

/// Résultat d'un point : (blocs, corrects, non détectés, itérations, secondes de calcul).
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Point {
    /// Paramètre du canal.
    pub x: f64,
    /// Blocs.
    pub blocks: u64,
    /// Corrects.
    pub ok: u64,
    /// Convergés vers un autre mot.
    pub undetected: u64,
    /// Itérations cumulées.
    pub iterations: u64,
    /// Secondes de calcul cumulées (somme sur les fils).
    pub secs: f64,
}

impl Point {
    /// Taux d'erreur de bloc.
    pub fn bler(&self) -> f64 {
        1.0 - self.ok as f64 / self.blocks.max(1) as f64
    }
}

/// Décode `blocks` blocs ramenés au mot nul au paramètre `x`.
pub fn run_point(
    code: &CodeSpec,
    ch: Channel,
    x: f64,
    blocks: u64,
    seed: u64,
    dec: &MinSum,
) -> Point {
    let n = code.n_bits();
    let (ok, und, it, secs) = (0..blocks)
        .into_par_iter()
        .map_init(DecodeScratch::default, |sc, b| {
            let (llr, err) = zero_block(ch, x, n, seed, b);
            let (ok, und, it, t) = decode_block(code, &llr, &err, dec, sc);
            (u64::from(ok), u64::from(und), u64::from(it), t)
        })
        .reduce(
            || (0, 0, 0, 0.0),
            |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2, a.3 + b.3),
        );
    Point {
        x,
        blocks,
        ok,
        undetected: und,
        iterations: it,
        secs,
    }
}

/// Seuil mesuré : plus grand bruit (σ ou p) au taux d'erreur de bloc ≤ `target`, par dichotomie
/// géométrique entre `0,3 ×` et `1,1 ×` la limite de Shannon du rendement.
#[derive(Clone, Debug, Serialize)]
pub struct Threshold {
    /// Canal.
    pub channel: Channel,
    /// Code.
    pub code: String,
    /// Bits par mot.
    pub n: usize,
    /// Bits d'information.
    pub k: usize,
    /// Taux d'erreur de bloc visé.
    pub target: f64,
    /// Blocs par point.
    pub blocks: u64,
    /// Seuil mesuré (σ ou p) ; `NaN` si la cible n'est pas atteinte au plus petit bruit.
    pub threshold: f64,
    /// Limite de Shannon du rendement (σ* ou p*).
    pub limit: f64,
    /// Écart au seuil : AWGN `20 log10(σ*/σ)` (dB d'Es/N0) ; BSC `p*/p`.
    pub gap: f64,
    /// Es/N0 au seuil (dB, AWGN).
    pub esn0_db: f64,
    /// Eb/N0 au seuil (dB, AWGN).
    pub ebn0_db: f64,
    /// Capacité du canal au seuil (bit / bit codé).
    pub capacity_at_threshold: f64,
    /// Rendement / capacité au seuil.
    pub rate_over_capacity: f64,
    /// Point retenu.
    pub at: Point,
    /// Tous les points évalués.
    pub points: Vec<Point>,
    /// Revalidation au seuil avec un bruit INDÉPENDANT de celui de la dichotomie (autre graine,
    /// `4 ×` plus de blocs) : la dichotomie choisit le seuil sur le même bruit que celui qui le
    /// juge (nombres aléatoires communs) et est donc légèrement optimiste.
    pub check: Point,
    /// Intervalle de Wilson à 95 % du taux d'erreur de bloc de `check`.
    pub check_bler_ci95: (f64, f64),
    /// Seuil revalidé : plus grand `seuil × f^j` (`f` = 0,995 en σ, soit ≈ 0,044 dB ; 0,98 en p)
    /// dont le taux d'erreur de bloc à bruit indépendant est ≤ `target` (`NaN` si non trouvé).
    pub threshold_checked: f64,
    /// Écart à la limite du seuil revalidé (dB en AWGN, rapport en BSC).
    pub gap_checked: f64,
    /// Point de revalidation retenu.
    pub at_checked: Point,
}

/// Graine du bruit de revalidation (indépendante de celle de la dichotomie).
fn check_seed(seed: u64) -> u64 {
    mix64(seed ^ 0x0C4E_C4ED_5EED_0001)
}

/// Mesure le seuil d'un code.
pub fn threshold(
    code: &CodeSpec,
    ch: Channel,
    target: f64,
    blocks: u64,
    seed: u64,
    dec: &MinSum,
    steps: u32,
) -> Threshold {
    let rate = code.k_bits() as f64 / code.n_bits() as f64;
    let limit = ch.limit(rate);
    let mut hi = 1.1 * limit;
    if ch == Channel::Bsc {
        hi = hi.min(0.4999);
    }
    let mut lo = 0.3 * limit;
    let mut points = Vec::new();
    let mut at = run_point(code, ch, lo, blocks, seed, dec);
    points.push(at);
    // Codes loin de la capacité (RS dur sur BSC) : on descend jusqu'à atteindre la cible.
    for _ in 0..12 {
        if at.bler() <= target {
            break;
        }
        hi = lo;
        lo *= 0.5;
        at = run_point(code, ch, lo, blocks, seed, dec);
        points.push(at);
    }
    let mut found = at.bler() <= target;
    if found {
        let ph = run_point(code, ch, hi, blocks, seed, dec);
        points.push(ph);
        if ph.bler() <= target {
            at = ph;
            lo = hi;
        } else {
            for _ in 0..steps {
                let mid = (lo * hi).sqrt();
                let p = run_point(code, ch, mid, blocks, seed, dec);
                points.push(p);
                if p.bler() <= target {
                    lo = mid;
                    at = p;
                } else {
                    hi = mid;
                }
            }
        }
    }
    if !found {
        lo = f64::NAN;
    }
    found &= lo.is_finite();
    let thr = if found { lo } else { f64::NAN };
    let gap_of = |x: f64| match ch {
        Channel::Awgn => 20.0 * (limit / x).log10(),
        Channel::Bsc => limit / x,
    };
    let (gap, esn0, ebn0) = match ch {
        Channel::Awgn => {
            let es = 10.0 * (1.0 / (2.0 * thr * thr)).log10();
            (gap_of(thr), es, es - 10.0 * rate.log10())
        }
        Channel::Bsc => (gap_of(thr), f64::NAN, f64::NAN),
    };
    // Revalidation à bruit indépendant, puis recul par petits pas jusqu'à la cible.
    let (check, checked, at_checked) = if found {
        let cb = 4 * blocks;
        let cs = check_seed(seed);
        let c0 = run_point(code, ch, thr, cb, cs, dec);
        let f = match ch {
            Channel::Awgn => 0.995,
            Channel::Bsc => 0.98,
        };
        let (mut x, mut p) = (thr, c0);
        for _ in 0..40 {
            if p.bler() <= target {
                break;
            }
            x *= f;
            p = run_point(code, ch, x, cb, cs, dec);
        }
        let ok = p.bler() <= target;
        (c0, if ok { x } else { f64::NAN }, p)
    } else {
        (Point::default(), f64::NAN, Point::default())
    };
    let check_ci = if check.blocks > 0 {
        let (a, b) = wilson95(check.ok, check.blocks);
        (1.0 - b, 1.0 - a)
    } else {
        (f64::NAN, f64::NAN)
    };
    let cap = ch.capacity(thr);
    Threshold {
        channel: ch,
        code: code.name(),
        n: code.n_bits(),
        k: code.k_bits(),
        target,
        blocks,
        threshold: thr,
        limit,
        gap,
        esn0_db: esn0,
        ebn0_db: ebn0,
        capacity_at_threshold: cap,
        rate_over_capacity: rate / cap,
        at,
        points,
        check,
        check_bler_ci95: check_ci,
        threshold_checked: checked,
        gap_checked: gap_of(checked),
        at_checked,
    }
}

/// Débit de décodage sur le fil appelant (Mbit codés / s) et itérations moyennes.
pub fn single_thread_speed(
    code: &CodeSpec,
    ch: Channel,
    x: f64,
    blocks: u64,
    seed: u64,
    dec: &MinSum,
) -> (f64, f64, f64) {
    let n = code.n_bits();
    let data: Vec<(Vec<f32>, Vec<u8>)> = (0..blocks)
        .map(|b| zero_block(ch, x, n, seed ^ 0x5EED, b))
        .collect();
    let mut sc = DecodeScratch::default();
    let t = Instant::now();
    let (mut it, mut ok) = (0u64, 0u64);
    for (l, e) in &data {
        let o = decode_block(code, l, e, dec, &mut sc);
        it += u64::from(o.2);
        ok += u64::from(o.0);
    }
    let s = t.elapsed().as_secs_f64();
    (
        blocks as f64 * n as f64 / s / 1e6,
        it as f64 / blocks as f64,
        1.0 - ok as f64 / blocks as f64,
    )
}

/// Équivalence « mot nul + signes » contre « vrai mot de code » sur le canal gaussien.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Equivalence {
    /// σ du test.
    pub sigma: f64,
    /// Blocs.
    pub blocks: u64,
    /// Même bruit : issues (succès, itérations) différentes entre les deux décodages.
    pub same_noise_mismatches: u64,
    /// Bruits indépendants : blocs corrects en vrai mot.
    pub ok_codeword: u64,
    /// Bruits indépendants : blocs corrects en mot nul.
    pub ok_zero: u64,
    /// Intervalle de Wilson (taux d'erreur de bloc, vrai mot).
    pub bler_codeword_ci95: (f64, f64),
    /// Intervalle de Wilson (taux d'erreur de bloc, mot nul).
    pub bler_zero_ci95: (f64, f64),
}

/// Compare, sur `blocks` blocs au bruit `sigma`, le décodage de vrais mots de code (information
/// aléatoire, encodeur systématique) au décodage du mot nul : (a) avec le MÊME bruit ramené par
/// les signes (issues identiques attendues bloc à bloc), (b) avec des bruits indépendants (taux
/// d'erreur de bloc statistiquement égaux attendus).
pub fn equivalence(
    code: &crate::ldpc::LdpcCode,
    sigma: f64,
    blocks: u64,
    seed: u64,
    dec: &MinSum,
) -> Equivalence {
    let n = code.n;
    let res: Vec<(u64, u64, u64)> = (0..blocks)
        .into_par_iter()
        .map_init(DecodeScratch::default, |sc, b| {
            let mut rng = SplitMix::new(mix64(seed ^ 0xC0DE ^ mix64(b)));
            let info: Vec<u8> = (0..code.k).map(|_| (rng.next_u64() & 1) as u8).collect();
            let w = code.encode(&info);
            let llr: Vec<f32> = w
                .iter()
                .map(|&c| {
                    let y = if c == 0 { 1.0 } else { -1.0 } + sigma * rng.gaussian();
                    (2.0 * y / (sigma * sigma)) as f32
                })
                .collect();
            let o = dec.decode(code, &llr, sc);
            let ok_real = o.converged && sc.hard == w;
            let signed: Vec<f32> = llr
                .iter()
                .zip(&w)
                .map(|(&l, &c)| if c == 1 { -l } else { l })
                .collect();
            let o2 = dec.decode(code, &signed, sc);
            let ok_zero_same = o2.converged && o2.zero;
            let mismatch = u64::from(ok_real != ok_zero_same || o.iterations != o2.iterations);
            // Bruit indépendant pour le mot nul.
            let (lz, _) = zero_block(Channel::Awgn, sigma, n, seed ^ 0xFACE, b);
            let o3 = dec.decode(code, &lz, sc);
            (
                mismatch,
                u64::from(ok_real),
                u64::from(o3.converged && o3.zero),
            )
        })
        .collect();
    let mm = res.iter().map(|r| r.0).sum();
    let okc: u64 = res.iter().map(|r| r.1).sum();
    let okz: u64 = res.iter().map(|r| r.2).sum();
    let flip = |(a, b): (f64, f64)| (1.0 - b, 1.0 - a);
    Equivalence {
        sigma,
        blocks,
        same_noise_mismatches: mm,
        ok_codeword: okc,
        ok_zero: okz,
        bler_codeword_ci95: flip(wilson95(okc, blocks)),
        bler_zero_ci95: flip(wilson95(okz, blocks)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ldpc::LdpcCode;
    use std::sync::Arc;

    #[test]
    fn short_ldpc_threshold_is_between_limit_and_far() {
        // n = 2016, rendement 1/2, cible 10⁻¹ sur 120 blocs : le seuil doit se trouver sous la
        // limite de Shannon (impossible au-delà) et à moins de 3 dB d'elle (code plausible).
        let c = CodeSpec::Ldpc(Arc::new(LdpcCode::standard(2016, 1, 2).unwrap()));
        let t = threshold(&c, Channel::Awgn, 0.1, 120, 1, &MinSum::default(), 8);
        assert!(t.threshold.is_finite());
        assert!(t.gap > 0.0 && t.gap < 3.0, "écart {} dB", t.gap);
        let b = threshold(&c, Channel::Bsc, 0.1, 120, 1, &MinSum::default(), 8);
        assert!(
            b.threshold < b.limit && b.threshold > 0.3 * b.limit,
            "{b:?}"
        );
    }

    #[test]
    fn threshold_is_revalidated_on_independent_noise() {
        // Défaut relevé en relecture : seuil choisi et jugé sur le même bruit (légèrement
        // optimiste). La revalidation utilise une autre graine et 4 × plus de blocs, et le seuil
        // revalidé recule jusqu'à respecter la cible sur ce bruit-là.
        let c = CodeSpec::Ldpc(Arc::new(LdpcCode::standard(2016, 1, 2).unwrap()));
        let t = threshold(&c, Channel::Awgn, 0.1, 60, 1, &MinSum::default(), 6);
        assert_ne!(check_seed(1), 1);
        assert_eq!(t.check.blocks, 240);
        assert_eq!(t.check.x, t.threshold);
        assert!(t.check_bler_ci95.0 <= t.check.bler() && t.check.bler() <= t.check_bler_ci95.1);
        assert!(t.threshold_checked <= t.threshold, "{t:?}");
        assert_eq!(t.at_checked.x, t.threshold_checked);
        assert!(t.at_checked.bler() <= 0.1);
        assert!(t.gap_checked >= t.gap);
    }

    #[test]
    fn zero_word_equals_codeword_decoding() {
        let c = LdpcCode::standard(2016, 1, 2).unwrap();
        let s = crate::ldpc::biawgn_sigma_limit(0.5) * 0.85;
        let e = equivalence(&c, s, 64, 7, &MinSum::default());
        assert_eq!(e.same_noise_mismatches, 0, "{e:?}");
        assert!(e.ok_codeword > 0 && e.ok_zero > 0);
    }

    #[test]
    fn rs_reference_threshold_on_bsc_matches_bounded_distance() {
        // RS(255,191) dur sur BSC : échec dès que plus de 32 octets sont faux ; au p du seuil,
        // ≈ 32/255 octets faux en moyenne → 1 − (1 − p)^8 ≈ 0,125, p ≈ 0,0165 (± 25 %).
        let c = CodeSpec::RsHard(vq_wire::RsCodec::new(255, 191).unwrap());
        let t = threshold(&c, Channel::Bsc, 0.5, 200, 3, &MinSum::default(), 10);
        assert!((t.threshold - 0.0165).abs() < 0.004, "{}", t.threshold);
    }
}
