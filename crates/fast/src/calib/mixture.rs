//! Variante b — étalonnage AVEUGLE SANS RÉFÉRENCE DE DONNÉES : mélange de deux gaussiennes
//! ajusté (EM) sur la distribution des valeurs reçues des cellules de données elles-mêmes, par
//! zone et par nombre d'observations. Aucun bit connu, ni de donnée ni de pilote ; la seule
//! connaissance utilisée est la convention du format (bit 1 = cellule claire : la composante de
//! plus grande moyenne est le bit 1). LLR à priors égaux (données brouillées, bits
//! équiprobables).
//!
//! L'EM travaille sur un histogramme fin des valeurs (`bins` cases sur `[−1 ; 2)`) ; il utilise
//! `exp` et `ln` en `f64` : variante de mesure, à tabuler si elle était retenue pour le produit.

use super::{nobs_class, region_of, sat_i8, NOBS_CLASSES};
use crate::assemble::AssembledState;

/// Réglages de la variante b.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MixtureConfig {
    /// Zones horizontales.
    pub rx: u32,
    /// Zones verticales.
    pub ry: u32,
    /// Cases de l'histogramme d'ajustement.
    pub bins: usize,
    /// Itérations d'EM.
    pub iterations: usize,
}

/// Cases au plus de l'histogramme d'ajustement.
pub const MAX_BINS: usize = 1 << 16;

impl MixtureConfig {
    /// Réglages utilisables : zones `1..=64` par axe, `4..=`[`MAX_BINS`] cases.
    pub fn is_valid(&self) -> bool {
        super::zones_valid(self.rx, self.ry) && (4..=MAX_BINS).contains(&self.bins)
    }
}

impl Default for MixtureConfig {
    fn default() -> Self {
        MixtureConfig {
            rx: 1,
            ry: 1,
            bins: 600,
            iterations: 60,
        }
    }
}

const LO: f64 = -1.0;
const HI: f64 = 2.0;

/// Mélange ajusté : (poids, moyenne, variance) des deux composantes, moyenne croissante.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mixture {
    /// Poids.
    pub w: [f64; 2],
    /// Moyennes (la première est la plus basse : bit 0).
    pub mu: [f64; 2],
    /// Variances.
    pub var: [f64; 2],
}

impl Mixture {
    /// LLR `i8` (échelle 8) de la valeur `y`, priors égaux.
    pub fn llr(&self, y: f32) -> i8 {
        let y = f64::from(y);
        let l = (y - self.mu[1]).powi(2) / (2.0 * self.var[1])
            - (y - self.mu[0]).powi(2) / (2.0 * self.var[0])
            + 0.5 * (self.var[1] / self.var[0]).ln();
        sat_i8((8.0 * l).round() as i64)
    }
}

/// Ajuste un mélange sur un histogramme `h` (cases sur `[−1 ; 2)`).
pub fn fit_histogram(h: &[u64], iterations: usize) -> Option<Mixture> {
    let nb = h.len();
    let total: u64 = h.iter().sum();
    if nb < 4 || total < 16 {
        return None;
    }
    let x = |i: usize| LO + (i as f64 + 0.5) * (HI - LO) / nb as f64;
    // Initialisation par k-moyennes à deux classes.
    let (mut lo, mut hi) = (0.0, 1.0);
    let mut first = true;
    for _ in 0..50 {
        let t = if first {
            let m: f64 = h
                .iter()
                .enumerate()
                .map(|(i, &c)| c as f64 * x(i))
                .sum::<f64>()
                / total as f64;
            first = false;
            m
        } else {
            (lo + hi) / 2.0
        };
        let (mut s0, mut n0, mut s1, mut n1) = (0.0, 0.0, 0.0, 0.0);
        for (i, &c) in h.iter().enumerate() {
            let c = c as f64;
            if x(i) < t {
                s0 += c * x(i);
                n0 += c;
            } else {
                s1 += c * x(i);
                n1 += c;
            }
        }
        if n0 == 0.0 || n1 == 0.0 {
            return None;
        }
        lo = s0 / n0;
        hi = s1 / n1;
    }
    let mut m = Mixture {
        w: [0.5, 0.5],
        mu: [lo, hi],
        var: [0.01, 0.01],
    };
    let bw = (HI - LO) / nb as f64;
    let floor = bw * bw / 12.0;
    for _ in 0..iterations {
        let mut acc = [[0f64; 3]; 2];
        for (i, &c) in h.iter().enumerate() {
            if c == 0 {
                continue;
            }
            let xi = x(i);
            let mut p = [0f64; 2];
            for k in 0..2 {
                p[k] =
                    m.w[k] / m.var[k].sqrt() * (-(xi - m.mu[k]).powi(2) / (2.0 * m.var[k])).exp();
            }
            let s = p[0] + p[1];
            if s.is_nan() || s <= 0.0 {
                continue;
            }
            for k in 0..2 {
                let r = c as f64 * p[k] / s;
                acc[k][0] += r;
                acc[k][1] += r * xi;
                acc[k][2] += r * xi * xi;
            }
        }
        for k in 0..2 {
            if acc[k][0] <= 0.0 {
                return None;
            }
            m.w[k] = acc[k][0] / total as f64;
            m.mu[k] = acc[k][1] / acc[k][0];
            m.var[k] = (acc[k][2] / acc[k][0] - m.mu[k] * m.mu[k]).max(floor);
        }
    }
    if m.mu[0] > m.mu[1] {
        m.w.swap(0, 1);
        m.mu.swap(0, 1);
        m.var.swap(0, 1);
    }
    Some(m)
}

/// Diagnostic.
#[derive(Clone, Debug, Default)]
pub struct MixtureReport {
    /// Mélanges ajustés par `[classe][zone]` (None : trop peu de cellules).
    pub fits: Vec<Option<Mixture>>,
    /// Cellules laissées à LLR 0.
    pub erased_cells: usize,
}

/// LLR `i8` de chaque cellule de données de `st` ; `None` si les réglages sont invalides
/// ([`MixtureConfig::is_valid`]) ou si `st` est incohérent ([`AssembledState::is_consistent`]).
pub fn calibrate(st: &AssembledState, cfg: &MixtureConfig) -> Option<(Vec<i8>, MixtureReport)> {
    if !cfg.is_valid() || !st.is_consistent() {
        return None;
    }
    let z = (cfg.rx * cfg.ry) as usize;
    let nb = cfg.bins;
    let positions = st.grid.data_cell_positions();
    let mut hist = vec![0u64; NOBS_CLASSES * z * nb];
    let mut key = vec![usize::MAX; st.soft.len()];
    for (i, &y) in st.soft.iter().enumerate() {
        if !y.is_finite() || st.nobs[i] == 0 {
            continue;
        }
        let (cx, cy) = positions[i];
        let k = nobs_class(st.nobs[i]) * z + region_of(&st.grid, cx, cy, cfg.rx, cfg.ry);
        key[i] = k;
        let t = ((f64::from(y) - LO) / (HI - LO) * nb as f64).max(0.0) as usize;
        hist[k * nb + t.min(nb - 1)] += 1;
    }
    let fits: Vec<Option<Mixture>> = (0..NOBS_CLASSES * z)
        .map(|k| fit_histogram(&hist[k * nb..(k + 1) * nb], cfg.iterations))
        .collect();
    let mut rep = MixtureReport {
        fits,
        erased_cells: 0,
    };
    let mut out = vec![0i8; st.soft.len()];
    for (i, &y) in st.soft.iter().enumerate() {
        if key[i] == usize::MAX {
            continue;
        }
        match &rep.fits[key[i]] {
            Some(m) => out[i] = m.llr(y),
            None => rep.erased_cells += 1,
        }
    }
    Some((out, rep))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn em_recovers_two_components() {
        // Histogramme exact de deux gaussiennes (0 ; 0,15) et (1 ; 0,25), poids 0,5.
        let nb = 600;
        let h: Vec<u64> = (0..nb)
            .map(|i| {
                let x = LO + (i as f64 + 0.5) * (HI - LO) / nb as f64;
                let g = |m: f64, s: f64| (-(x - m).powi(2) / (2.0 * s * s)).exp() / s;
                (1e4 * (g(0.0, 0.15) + g(1.0, 0.25))).round() as u64
            })
            .collect();
        let m = fit_histogram(&h, 200).unwrap();
        assert!(
            (m.mu[0] - 0.0).abs() < 0.01 && (m.mu[1] - 1.0).abs() < 0.01,
            "{m:?}"
        );
        assert!((m.var[0].sqrt() - 0.15).abs() < 0.01, "{m:?}");
        assert!((m.var[1].sqrt() - 0.25).abs() < 0.01, "{m:?}");
        assert!(m.llr(-0.2) > 0 && m.llr(1.2) < 0);
    }

    /// Relecture L1b : `rx = 0` paniquait.
    #[test]
    fn invalid_settings_are_refused() {
        use crate::layout::{CellGrid, Rect};
        let grid = CellGrid::new(Rect::new(0, 0, 64, 64), 2, 8).unwrap();
        let st = AssembledState {
            cond: 0,
            state: 0,
            pos: 0,
            combine: crate::assemble::Combine::Best,
            frames: vec![0],
            grid,
            soft: vec![0.5; grid.data_cells()],
            nobs: vec![1; grid.data_cells()],
            pilot_soft: vec![0.5; grid.pilot_count()],
            pilot_nobs: vec![1; grid.pilot_count()],
            pilot_level: vec![0; grid.pilot_count()],
        };
        let ok = MixtureConfig::default();
        assert!(calibrate(&st, &ok).is_some());
        for bad in [
            MixtureConfig { rx: 0, ..ok },
            MixtureConfig { ry: 0, ..ok },
            MixtureConfig { bins: 3, ..ok },
        ] {
            assert!(calibrate(&st, &bad).is_none(), "{bad:?}");
        }
        let mut short = st.clone();
        short.nobs.pop();
        assert!(calibrate(&short, &ok).is_none());
    }
}
