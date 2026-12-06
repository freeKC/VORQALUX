//! LLR calibrés par bit et information mutuelle bit-métrique (GMI) (CODES.md §2).
//!
//! Un démodulateur du labo rend une valeur souple `y` par symbole (`Decision.soft`, dans
//! l'échelle propre à la modulation et, pour Haar, à l'étage). Pour décoder un code binaire à
//! décision souple, il faut un LLR par bit : `λ_j(y) = ln Σ_{x : bit_j(x) = 0} p(y | x) − ln
//! Σ_{x : bit_j(x) = 1} p(y | x)` (symboles émis équiprobables, bits rangés MSB d'abord comme
//! dans le mode codé ; PAM : bits du code de Gray). Le modèle `p(y | x)` est ESTIMÉ sur des
//! données d'étalonnage disjointes des données évaluées (voir `softcode`) :
//!
//! - [`LlrKind::Gauss`] : une gaussienne par symbole émis (moyenne et écart-type propres) ;
//! - [`LlrKind::Hist`] : histogramme par symbole émis sur la plage souple de la modulation,
//!   lissé (+½ par case), valeurs extérieures dans les cases extrêmes.
//!
//! Qualité de la calibration : [`GmiAccum`] estime, sur les données évaluées, l'information
//! mutuelle bit-métrique `GMI = Σ_j (1 − E[log2(1 + e^{−s·λ̃_j})])` où `λ̃_j = λ_j · (1 − 2 b_j)`
//! (LLR signé par le bit émis). À `s = 1`, c'est le débit qu'atteint un décodeur à métrique
//! binaire nourri de ces LLR ; le maximum sur `s` mesure ce qu'une meilleure mise à l'échelle
//! rendrait (`s_opt` ≈ 1 : LLR bien calibrés ; < 1 : trop confiants ; > 1 : trop prudents).

use serde::Serialize;

use crate::ldpc::{softplus, LLR_MAX};

/// Modèle de vraisemblance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LlrKind {
    /// Gaussienne par symbole émis.
    Gauss,
    /// Histogramme par symbole émis.
    Hist,
}

impl LlrKind {
    /// `gauss` ou `hist`.
    pub fn parse(s: &str) -> Option<LlrKind> {
        match s {
            "gauss" => Some(LlrKind::Gauss),
            "hist" => Some(LlrKind::Hist),
            _ => None,
        }
    }

    /// Nom.
    pub fn name(self) -> &'static str {
        match self {
            LlrKind::Gauss => "gauss",
            LlrKind::Hist => "hist",
        }
    }
}

/// Cases d'histogramme du modèle `Hist` pour un alphabet de `a` symboles.
pub fn hist_bins(alphabet: usize) -> usize {
    (32 * alphabet).clamp(128, 512)
}

/// Accumulateur d'étalonnage (statistiques par symbole émis).
#[derive(Clone, Debug)]
pub struct ModelFit {
    bits: u32,
    lo: f32,
    hi: f32,
    nbins: usize,
    n: Vec<f64>,
    sum: Vec<f64>,
    sum2: Vec<f64>,
    hist: Vec<u32>,
}

impl ModelFit {
    /// Accumulateur pour des symboles de `bits` bits (≤ 8), valeurs souples sur `range`.
    pub fn new(bits: u32, range: (f32, f32)) -> ModelFit {
        let a = 1usize << bits;
        let nbins = hist_bins(a);
        ModelFit {
            bits,
            lo: range.0,
            hi: if range.1 > range.0 {
                range.1
            } else {
                range.0 + 1.0
            },
            nbins,
            n: vec![0.0; a],
            sum: vec![0.0; a],
            sum2: vec![0.0; a],
            hist: vec![0; a * nbins],
        }
    }

    #[inline]
    fn bin(&self, y: f32) -> usize {
        let t = (y - self.lo) / (self.hi - self.lo) * self.nbins as f32;
        (t.max(0.0) as usize).min(self.nbins - 1)
    }

    /// Ajoute une observation (valeur souple finie, symbole émis).
    #[inline]
    pub fn add(&mut self, y: f32, x: u16) {
        let x = usize::from(x) & ((1 << self.bits) - 1);
        let v = f64::from(y);
        self.n[x] += 1.0;
        self.sum[x] += v;
        self.sum2[x] += v * v;
        let b = self.bin(y);
        self.hist[x * self.nbins + b] += 1;
    }

    /// Observations accumulées.
    pub fn count(&self) -> u64 {
        self.n.iter().sum::<f64>() as u64
    }

    /// Modèle estimé ; `None` si un symbole a moins de 2 observations.
    pub fn model(&self, kind: LlrKind) -> Option<SymbolModel> {
        let a = self.n.len();
        if self.n.iter().any(|&c| c < 2.0) {
            return None;
        }
        let span = f64::from(self.hi - self.lo);
        let mut mu = vec![0.0; a];
        let mut inv2 = vec![0.0; a];
        let mut logs = vec![0.0; a];
        for x in 0..a {
            let m = self.sum[x] / self.n[x];
            let var = (self.sum2[x] / self.n[x] - m * m).max(0.0);
            // Plancher : 10⁻⁴ de la plage (un canal sans bruit donnerait des LLR infinis).
            let s = var.sqrt().max(1e-4 * span);
            mu[x] = m;
            inv2[x] = 0.5 / (s * s);
            logs[x] = s.ln();
        }
        let bits = self.bits as usize;
        let mut table = Vec::new();
        if kind == LlrKind::Hist {
            table = vec![0f32; self.nbins * bits];
            let mut ll = vec![0f64; a];
            for b in 0..self.nbins {
                for (x, l) in ll.iter_mut().enumerate() {
                    let c = f64::from(self.hist[x * self.nbins + b]) + 0.5;
                    *l = (c / (self.n[x] + 0.5 * self.nbins as f64)).ln();
                }
                bit_llrs(&ll, self.bits, &mut table[b * bits..(b + 1) * bits]);
            }
        }
        Some(SymbolModel {
            kind,
            bits: self.bits,
            mu,
            inv2,
            logs,
            lo: self.lo,
            hi: self.hi,
            nbins: self.nbins,
            table,
        })
    }
}

/// Modèle de vraisemblance calibré d'une classe de symboles.
#[derive(Clone, Debug)]
pub struct SymbolModel {
    /// Type.
    pub kind: LlrKind,
    bits: u32,
    mu: Vec<f64>,
    inv2: Vec<f64>,
    logs: Vec<f64>,
    lo: f32,
    hi: f32,
    nbins: usize,
    table: Vec<f32>,
}

impl SymbolModel {
    /// Bits par symbole.
    pub fn bits(&self) -> u32 {
        self.bits
    }

    /// Moyennes estimées par symbole émis.
    pub fn means(&self) -> &[f64] {
        &self.mu
    }

    /// LLR des `bits` bits (MSB d'abord) de la valeur souple `y` ; positif = bit 0 probable.
    pub fn llr(&self, y: f32, out: &mut [f32]) {
        let bits = self.bits as usize;
        match self.kind {
            LlrKind::Hist => {
                let t = (y - self.lo) / (self.hi - self.lo) * self.nbins as f32;
                let b = (t.max(0.0) as usize).min(self.nbins - 1);
                out[..bits].copy_from_slice(&self.table[b * bits..(b + 1) * bits]);
            }
            LlrKind::Gauss => {
                let mut ll = [0f64; 256];
                let a = self.mu.len();
                let y = f64::from(y);
                for x in 0..a {
                    let d = y - self.mu[x];
                    ll[x] = -d * d * self.inv2[x] - self.logs[x];
                }
                bit_llrs(&ll[..a], self.bits, &mut out[..bits]);
            }
        }
    }
}

/// LLR par bit (MSB d'abord) à partir des log-vraisemblances par symbole.
fn bit_llrs(ll: &[f64], bits: u32, out: &mut [f32]) {
    for (j, o) in out.iter_mut().enumerate().take(bits as usize) {
        let shift = bits as usize - 1 - j;
        let (mut m0, mut m1) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for (x, &l) in ll.iter().enumerate() {
            if (x >> shift) & 1 == 0 {
                m0 = m0.max(l);
            } else {
                m1 = m1.max(l);
            }
        }
        let (mut s0, mut s1) = (0.0, 0.0);
        for (x, &l) in ll.iter().enumerate() {
            if (x >> shift) & 1 == 0 {
                s0 += (l - m0).exp();
            } else {
                s1 += (l - m1).exp();
            }
        }
        let v = (m0 + s0.ln()) - (m1 + s1.ln());
        *o = if v.is_finite() {
            (v as f32).clamp(-LLR_MAX, LLR_MAX)
        } else if v > 0.0 {
            LLR_MAX
        } else if v < 0.0 {
            -LLR_MAX
        } else {
            0.0
        };
    }
}

/// Cases de l'histogramme des LLR signés (recherche de `s_opt`).
const GMI_BINS: usize = 4000;

/// Estimateur de GMI par bit sur des LLR signés par le bit émis.
#[derive(Clone, Debug)]
pub struct GmiAccum {
    bits: u32,
    /// Symboles comptés (chacun apporte `bits` LLR).
    pub symbols: u64,
    loss: Vec<f64>,
    hist: Vec<Vec<u64>>,
}

/// Résultat d'une estimation de GMI.
#[derive(Clone, Debug, Default, Serialize)]
pub struct GmiResult {
    /// GMI à `s = 1` (bits par symbole).
    pub gmi_bits: f64,
    /// GMI à `s = 1` par position de bit (MSB d'abord).
    pub per_bit: Vec<f64>,
    /// Facteur d'échelle maximisant la GMI.
    pub s_opt: f64,
    /// GMI à `s_opt` (bits par symbole).
    pub gmi_opt_bits: f64,
}

impl GmiAccum {
    /// Accumulateur pour des symboles de `bits` bits.
    pub fn new(bits: u32) -> GmiAccum {
        GmiAccum {
            bits,
            symbols: 0,
            loss: vec![0.0; bits as usize],
            hist: vec![vec![0; GMI_BINS]; bits as usize],
        }
    }

    /// Ajoute les LLR signés `signed[j] = λ_j · (1 − 2 b_j)` d'un symbole.
    #[inline]
    pub fn add(&mut self, signed: &[f32]) {
        self.symbols += 1;
        for (j, &v) in signed.iter().enumerate().take(self.bits as usize) {
            self.loss[j] += softplus(-f64::from(v));
            let t = (v + LLR_MAX) / (2.0 * LLR_MAX) * GMI_BINS as f32;
            self.hist[j][(t.max(0.0) as usize).min(GMI_BINS - 1)] += 1;
        }
    }

    /// Fusionne un autre accumulateur.
    pub fn merge(&mut self, o: &GmiAccum) {
        self.symbols += o.symbols;
        for j in 0..self.loss.len().min(o.loss.len()) {
            self.loss[j] += o.loss[j];
            for (a, b) in self.hist[j].iter_mut().zip(&o.hist[j]) {
                *a += b;
            }
        }
    }

    fn gmi_scaled(&self, s: f64) -> f64 {
        let n = self.symbols as f64;
        let w = 2.0 * f64::from(LLR_MAX) / GMI_BINS as f64;
        let mut total = 0.0;
        for h in &self.hist {
            let mut loss = 0.0;
            for (i, &c) in h.iter().enumerate() {
                if c > 0 {
                    let v = -f64::from(LLR_MAX) + (i as f64 + 0.5) * w;
                    loss += c as f64 * softplus(-s * v);
                }
            }
            total += 1.0 - loss / n / std::f64::consts::LN_2;
        }
        total
    }

    /// GMI estimée (`NaN` sans données).
    pub fn result(&self) -> GmiResult {
        if self.symbols == 0 {
            return GmiResult {
                gmi_bits: f64::NAN,
                per_bit: vec![f64::NAN; self.bits as usize],
                s_opt: f64::NAN,
                gmi_opt_bits: f64::NAN,
            };
        }
        let n = self.symbols as f64;
        let per_bit: Vec<f64> = self
            .loss
            .iter()
            .map(|l| 1.0 - l / n / std::f64::consts::LN_2)
            .collect();
        // Section dorée sur s ∈ [0, 4] (GMI concave en s).
        let g = 0.5 * (5f64.sqrt() - 1.0);
        let (mut a, mut b) = (0.0f64, 4.0f64);
        let (mut c, mut d) = (b - g * (b - a), a + g * (b - a));
        let (mut fc, mut fd) = (self.gmi_scaled(c), self.gmi_scaled(d));
        for _ in 0..40 {
            if fc > fd {
                b = d;
                d = c;
                fd = fc;
                c = b - g * (b - a);
                fc = self.gmi_scaled(c);
            } else {
                a = c;
                c = d;
                fc = fd;
                d = a + g * (b - a);
                fd = self.gmi_scaled(d);
            }
        }
        let s_opt = 0.5 * (a + b);
        GmiResult {
            gmi_bits: per_bit.iter().sum(),
            per_bit,
            s_opt,
            gmi_opt_bits: self.gmi_scaled(s_opt).max(0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ldpc::{biawgn_capacity, SplitMix};

    #[test]
    fn gaussian_binary_llr_reaches_biawgn_capacity() {
        // Valeur souple = ±1 + bruit σ (bit 1 → +1, comme les modulations du labo).
        let sigma = 0.8f64;
        let mut rng = SplitMix::new(9);
        let mut fit = ModelFit::new(1, (-3.0, 3.0));
        let draw = |rng: &mut SplitMix| {
            let x = (rng.next_u64() & 1) as u16;
            let y = if x == 1 { 1.0 } else { -1.0 } + sigma * rng.gaussian();
            (y as f32, x)
        };
        for _ in 0..200_000 {
            let (y, x) = draw(&mut rng);
            fit.add(y, x);
        }
        let cap = biawgn_capacity(sigma);
        for kind in [LlrKind::Gauss, LlrKind::Hist] {
            let m = fit.model(kind).unwrap();
            let mut acc = GmiAccum::new(1);
            let mut l = [0f32; 1];
            let mut r2 = SplitMix::new(10);
            for _ in 0..200_000 {
                let (y, x) = draw(&mut r2);
                m.llr(y, &mut l);
                // Bit 1 émis : le LLR (positif = 0) doit être négatif.
                let s = if x == 1 { -l[0] } else { l[0] };
                acc.add(&[s]);
            }
            let r = acc.result();
            assert!(
                (r.gmi_bits - cap).abs() < 0.01,
                "{kind:?} : GMI {} contre capacité {cap}",
                r.gmi_bits
            );
            assert!((r.s_opt - 1.0).abs() < 0.1, "{kind:?} s_opt {}", r.s_opt);
            assert!(r.gmi_opt_bits >= r.gmi_bits - 1e-3);
        }
    }

    #[test]
    fn overconfident_llr_is_detected_by_s_opt() {
        let sigma = 0.8f64;
        let mut rng = SplitMix::new(1);
        let mut acc = GmiAccum::new(1);
        for _ in 0..100_000 {
            let y = 1.0 + sigma * rng.gaussian();
            // LLR exact × 3 : trop confiant.
            acc.add(&[(3.0 * 2.0 * y / (sigma * sigma)) as f32]);
        }
        let r = acc.result();
        assert!(r.s_opt < 0.5, "{}", r.s_opt);
        assert!(r.gmi_opt_bits > r.gmi_bits + 0.05);
    }

    #[test]
    fn gray_pam4_bit_llrs_are_consistent() {
        // PAM-4 : symbole = gray(niveau) ; niveaux 0..3 ; valeur souple = niveau + bruit.
        let gray = |l: u16| l ^ (l >> 1);
        let mut rng = SplitMix::new(4);
        let mut fit = ModelFit::new(2, (-0.5, 3.5));
        for _ in 0..100_000 {
            let l = (rng.next_u64() & 3) as u16;
            fit.add(l as f32 + 0.15 * rng.gaussian() as f32, gray(l));
        }
        for kind in [LlrKind::Gauss, LlrKind::Hist] {
            let m = fit.model(kind).unwrap();
            let mut out = [0f32; 2];
            for l in 0..4u16 {
                m.llr(f32::from(l), &mut out);
                let s = gray(l);
                for (j, &v) in out.iter().enumerate() {
                    let bit = (s >> (1 - j)) & 1;
                    assert!(
                        (bit == 0 && v > 3.0) || (bit == 1 && v < -3.0),
                        "{kind:?} niveau {l} bit {j} : {v}"
                    );
                }
            }
        }
    }
}
