//! Outils d'ÉVALUATION (rejeu, jamais dans la chaîne de réception) : GMI des LLR signés par les
//! bits émis et intervalles de Wilson, recopiés du labo (`llr.rs::GmiAccum`,
//! `analyze.rs::states_wilson95`) pour que les chiffres se comparent à `codes/gmi.csv` et
//! `codes/codes.csv`. Placés dans l'outil de rejeu, hors de la crate produit `vq-fast`.

/// LLR maximal de l'histogramme de GMI (népers).
pub const LLR_MAX: f32 = 40.0;
const GMI_BINS: usize = 4000;

/// `ln(1 + eˣ)` stable.
pub fn softplus(x: f64) -> f64 {
    if x > 30.0 {
        x
    } else if x < -30.0 {
        x.exp()
    } else {
        x.exp().ln_1p()
    }
}

/// Estimateur de GMI d'un bit par cellule (binaire).
#[derive(Clone, Debug)]
pub struct Gmi {
    /// LLR comptés.
    pub n: u64,
    loss: f64,
    hist: Vec<u64>,
}

impl Default for Gmi {
    fn default() -> Self {
        Gmi {
            n: 0,
            loss: 0.0,
            hist: vec![0; GMI_BINS],
        }
    }
}

/// Résultat.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GmiResult {
    /// GMI à `s = 1` (bit par cellule observée).
    pub gmi: f64,
    /// Facteur d'échelle optimal sur `[0, 4]`.
    pub s_opt: f64,
    /// GMI à `s_opt`.
    pub gmi_opt: f64,
}

impl Gmi {
    /// Ajoute un LLR signé par le bit émis (`λ · (1 − 2b)`, népers).
    #[inline]
    pub fn add(&mut self, signed: f32) {
        self.n += 1;
        self.loss += softplus(-f64::from(signed));
        let t = (signed + LLR_MAX) / (2.0 * LLR_MAX) * GMI_BINS as f32;
        self.hist[(t.max(0.0) as usize).min(GMI_BINS - 1)] += 1;
    }

    /// Ajoute les LLR comptés par `o` (cumul par type d'une session mêlée).
    pub fn merge(&mut self, o: &Gmi) {
        self.n += o.n;
        self.loss += o.loss;
        for (a, b) in self.hist.iter_mut().zip(&o.hist) {
            *a += b;
        }
    }

    fn scaled(&self, s: f64) -> f64 {
        let w = 2.0 * f64::from(LLR_MAX) / GMI_BINS as f64;
        let mut loss = 0.0;
        for (i, &c) in self.hist.iter().enumerate() {
            if c > 0 {
                let v = -f64::from(LLR_MAX) + (i as f64 + 0.5) * w;
                loss += c as f64 * softplus(-s * v);
            }
        }
        1.0 - loss / self.n as f64 / std::f64::consts::LN_2
    }

    /// GMI et `s_opt` (section dorée, comme le labo).
    pub fn result(&self) -> GmiResult {
        if self.n == 0 {
            return GmiResult {
                gmi: f64::NAN,
                s_opt: f64::NAN,
                gmi_opt: f64::NAN,
            };
        }
        let gmi = 1.0 - self.loss / self.n as f64 / std::f64::consts::LN_2;
        let g = 0.5 * (5f64.sqrt() - 1.0);
        let (mut a, mut b) = (0.0f64, 4.0f64);
        let (mut c, mut d) = (b - g * (b - a), a + g * (b - a));
        let (mut fc, mut fd) = (self.scaled(c), self.scaled(d));
        for _ in 0..40 {
            if fc > fd {
                b = d;
                d = c;
                fd = fc;
                c = b - g * (b - a);
                fc = self.scaled(c);
            } else {
                a = c;
                c = d;
                fc = fd;
                d = a + g * (b - a);
                fd = self.scaled(d);
            }
        }
        let s_opt = 0.5 * (a + b);
        GmiResult {
            gmi,
            s_opt,
            gmi_opt: self.scaled(s_opt).max(0.0),
        }
    }
}

/// Wilson à 95 % d'une proportion `p` sur un effectif `n` (éventuellement non entier).
pub fn wilson95_eff(p: f64, n: f64) -> (f64, f64) {
    if !(n > 0.0 && p.is_finite()) {
        return (f64::NAN, f64::NAN);
    }
    let p = p.clamp(0.0, 1.0);
    let z = 1.959_963_984_540_054_f64;
    let den = 1.0 + z * z / n;
    let mid = (p + z * z / (2.0 * n)) / den;
    let half = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt() / den;
    ((mid - half).max(0.0), (mid + half).min(1.0))
}

/// Intervalle CONSERVATEUR par états (`analyze::states_wilson95` du labo) : Wilson sur
/// `m_eff = (Σn)² / Σn²` grappes `(réussis, blocs)` ; rend `(bas, haut, m_eff)`.
pub fn states_wilson95(clusters: &[(u64, u64)]) -> (f64, f64, f64) {
    let (mut k, mut n, mut n2) = (0f64, 0f64, 0f64);
    for &(a, b) in clusters {
        if b > 0 {
            k += a.min(b) as f64;
            n += b as f64;
            n2 += (b as f64) * (b as f64);
        }
    }
    if n <= 0.0 {
        return (f64::NAN, f64::NAN, 0.0);
    }
    let m_eff = n * n / n2;
    let (lo, hi) = wilson95_eff(k / n, m_eff);
    (lo, hi, m_eff)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_interval_matches_the_lab() {
        // CODES.md §2.7 : 6 états tout réussis → borne basse 6 / (6 + 1,96²) = 0,6097.
        let (lo, hi, m) = states_wilson95(&[(68, 68); 6]);
        let z2 = 1.959_963_984_540_054_f64.powi(2);
        assert!((lo - 6.0 / (6.0 + z2)).abs() < 1e-12, "{lo}");
        assert_eq!(hi, 1.0);
        assert!((m - 6.0).abs() < 1e-12);
    }

    #[test]
    fn perfect_llr_has_unit_gmi() {
        let mut g = Gmi::default();
        for _ in 0..1000 {
            g.add(39.0);
        }
        assert!((g.result().gmi - 1.0).abs() < 1e-9);
    }
}
