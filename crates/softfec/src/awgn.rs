//! Outils de SIMULATION (canal gaussien à entrée binaire, BI-AWGN) pour les tests, le banc et
//! les vecteurs : capacité, limite de Shannon, tirage de blocs bruités. Rien ici ne sert au
//! décodage d'un bloc réel.
//!
//! Modèle : bit 0 → +1, bit 1 → −1, `y = x + σ z`, LLR exact `2y/σ²`. `Es/N0 = 1/(2σ²)`.

use crate::prng::{mix64, SplitMix};

/// Capacité BI-AWGN (bit/bit codé) au bruit `sigma`, par intégration numérique (trapèzes sur
/// ± 12 σ ; même méthode que le labo).
pub fn biawgn_capacity(sigma: f64) -> f64 {
    if sigma <= 0.0 {
        return 1.0;
    }
    let s2 = sigma * sigma;
    let n = 6000;
    let (lo, hi) = (-12.0 * sigma, 12.0 * sigma);
    let h = (hi - lo) / f64::from(n);
    let mut acc = 0.0;
    for i in 0..=n {
        let z = lo + h * f64::from(i);
        let pdf = (-z * z / (2.0 * s2)).exp() / (sigma * std::f64::consts::TAU.sqrt());
        let llr = 2.0 * (1.0 + z) / s2;
        let w = if i == 0 || i == n { 0.5 } else { 1.0 };
        acc += w * pdf * softplus(-llr) / std::f64::consts::LN_2;
    }
    (1.0 - acc * h).clamp(0.0, 1.0)
}

fn softplus(x: f64) -> f64 {
    if x > 30.0 {
        x
    } else if x < -30.0 {
        x.exp()
    } else {
        x.exp().ln_1p()
    }
}

/// `sigma` tel que la capacité BI-AWGN vaille `rate` (limite de Shannon à entrée binaire).
/// Dépend de `exp` / `ln_1p` de la plateforme (quelques ulp d'écart possibles) : un vecteur de
/// conformité doit figer le σ obtenu (en bits), jamais le recalculer à la vérification.
pub fn biawgn_sigma_limit(rate: f64) -> f64 {
    let (mut lo, mut hi) = (0.05f64, 20.0f64);
    for _ in 0..80 {
        let mid = (lo * hi).sqrt();
        if biawgn_capacity(mid) > rate {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo * hi).sqrt()
}

/// `Es/N0` en dB d'un bruit `sigma`.
pub fn esn0_db(sigma: f64) -> f64 {
    10.0 * (1.0 / (2.0 * sigma * sigma)).log10()
}

/// Bruit `sigma` décalé de `db` décibels d'`Es/N0` (positif = meilleur rapport signal/bruit).
pub fn sigma_shift_db(sigma: f64, db: f64) -> f64 {
    sigma / 10f64.powf(db / 20.0)
}

/// LLR flottants d'un bloc ramené au mot nul (`n` bits émis à 0), bloc `b` d'une graine :
/// nombres aléatoires communs (le bruit ne dépend que de `(seed, b)`, pas de `sigma` hors
/// échelle), Box-Muller.
pub fn zero_word_llr(sigma: f64, n: usize, seed: u64, b: u64, out: &mut Vec<f32>) {
    let mut rng = SplitMix::new(mix64(seed ^ mix64(b.wrapping_add(0x5EED))));
    out.clear();
    let s2 = sigma * sigma;
    out.extend((0..n).map(|_| {
        let y = 1.0 + sigma * rng.gaussian();
        (2.0 * y / s2) as f32
    }));
}

/// LLR flottants des bits `bits` (0/1) émis sur le canal, même tirage que [`zero_word_llr`].
pub fn word_llr(sigma: f64, bits: &[u8], seed: u64, b: u64, out: &mut Vec<f32>) {
    let mut rng = SplitMix::new(mix64(seed ^ mix64(b.wrapping_add(0x5EED))));
    out.clear();
    let s2 = sigma * sigma;
    out.extend(bits.iter().map(|&t| {
        let x = if t & 1 == 0 { 1.0 } else { -1.0 };
        let y = x + sigma * rng.gaussian();
        (2.0 * y / s2) as f32
    }));
}

/// LLR PORTABLES du mot nul (gaussienne d'Irwin-Hall, opérations IEEE de base seulement) :
/// identiques bit à bit sur toute plateforme. Formule des vecteurs de conformité :
/// `SplitMix(seed)`, pour chaque bit `y = 1 + σ·(Σ_{12} u − 6)`, `u = (next >> 11)·2⁻⁵³`,
/// `llr = (2y/σ²) as f32`.
pub fn portable_zero_word_llr(sigma: f64, n: usize, seed: u64) -> Vec<f32> {
    let mut rng = SplitMix::new(seed);
    let s2 = sigma * sigma;
    (0..n)
        .map(|_| {
            let y = 1.0 + sigma * rng.gaussian_portable();
            (2.0 * y / s2) as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_reference_values() {
        assert!((biawgn_capacity(0.1) - 1.0).abs() < 1e-6);
        assert!((biawgn_capacity(1.0) - 0.4859).abs() < 2e-3);
        let s = biawgn_sigma_limit(0.5);
        assert!((biawgn_capacity(s) - 0.5).abs() < 1e-6);
        assert!((sigma_shift_db(1.0, 20.0) - 0.1).abs() < 1e-12);
        assert!((esn0_db(std::f64::consts::FRAC_1_SQRT_2)).abs() < 1e-12);
    }
}
