//! Estimateurs de métriques (METRIQUES.md).
//!
//! # Information mutuelle
//!
//! Estimateur « plug-in » sur l'histogramme conjoint (symbole émis X, valeur souple reçue Y
//! quantifiée en `ny` cases sur `[lo, hi]`, valeurs hors plage rangées dans les cases extrêmes) :
//! `Î = Σ p(x,y) log2( p(x,y) / (p(x) p(y)) )`.
//!
//! Biais : l'estimateur plug-in surestime I d'environ `(mx − 1)(my − 1) / (2 N ln 2)` bits
//! (mx, my = cases non vides) ; la correction de Miller-Madow appliquée à chaque entropie
//! (`Ĥ + (m − 1) / (2 N)` nats) donne `Î_MM = Î − [(mxy − 1) − (mx − 1) − (my − 1)] / (2 N ln 2)`.
//! La quantification de Y ne peut que réduire l'information (inégalité de traitement des données) :
//! Î_MM est donc, à N grand, une borne INFÉRIEURE de l'information d'un récepteur exploitant la
//! même valeur souple sans quantification. Les tests valident l'estimateur sur des canaux de
//! capacité connue (sans bruit, binaire symétrique, indépendant, gaussien binaire).

/// Histogramme conjoint pour l'information mutuelle.
#[derive(Clone, Debug, PartialEq)]
pub struct MiHistogram {
    nx: usize,
    ny: usize,
    lo: f32,
    hi: f32,
    counts: Vec<u64>,
    n: u64,
}

impl MiHistogram {
    /// `nx` symboles, `ny` cases sur `[lo, hi]`.
    pub fn new(nx: usize, ny: usize, lo: f32, hi: f32) -> MiHistogram {
        let (nx, ny) = (nx.max(1), ny.max(1));
        MiHistogram {
            nx,
            ny,
            lo,
            hi: if hi > lo { hi } else { lo + 1.0 },
            counts: vec![0; nx * ny],
            n: 0,
        }
    }

    /// Ajoute une observation (symbole hors alphabet ignoré).
    #[inline]
    pub fn add(&mut self, x: usize, y: f32) {
        if x >= self.nx || !y.is_finite() {
            return;
        }
        let f = (y - self.lo) / (self.hi - self.lo);
        let b = ((f * self.ny as f32) as isize).clamp(0, self.ny as isize - 1) as usize;
        self.counts[x * self.ny + b] += 1;
        self.n += 1;
    }

    /// Fusionne un histogramme de mêmes dimensions.
    pub fn merge(&mut self, o: &MiHistogram) {
        if o.nx == self.nx && o.ny == self.ny {
            for (a, b) in self.counts.iter_mut().zip(&o.counts) {
                *a += b;
            }
            self.n += o.n;
        }
    }

    /// Observations.
    pub fn n(&self) -> u64 {
        self.n
    }

    /// (Î plug-in, Î Miller-Madow) en bits par symbole.
    pub fn mutual_information(&self) -> (f64, f64) {
        if self.n == 0 {
            return (0.0, 0.0);
        }
        let n = self.n as f64;
        let mut px = vec![0u64; self.nx];
        let mut py = vec![0u64; self.ny];
        for x in 0..self.nx {
            for y in 0..self.ny {
                let c = self.counts[x * self.ny + y];
                px[x] += c;
                py[y] += c;
            }
        }
        let mut i = 0.0;
        let mut mxy = 0usize;
        for x in 0..self.nx {
            for y in 0..self.ny {
                let c = self.counts[x * self.ny + y];
                if c == 0 {
                    continue;
                }
                mxy += 1;
                let pxy = c as f64 / n;
                i += pxy * (pxy / ((px[x] as f64 / n) * (py[y] as f64 / n))).log2();
            }
        }
        let mx = px.iter().filter(|&&c| c > 0).count();
        let my = py.iter().filter(|&&c| c > 0).count();
        let corr = (mxy as f64 - 1.0 - (mx as f64 - 1.0) - (my as f64 - 1.0))
            / (2.0 * n * std::f64::consts::LN_2);
        (i, i - corr)
    }
}

/// Moyenne et écart-type cumulés (Welford).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Running {
    /// Observations.
    pub n: u64,
    mean: f64,
    m2: f64,
}

impl Running {
    /// Ajoute une valeur.
    #[inline]
    pub fn add(&mut self, v: f64) {
        self.n += 1;
        let d = v - self.mean;
        self.mean += d / self.n as f64;
        self.m2 += d * (v - self.mean);
    }

    /// Fusion (Chan et al.).
    pub fn merge(&mut self, o: &Running) {
        if o.n == 0 {
            return;
        }
        if self.n == 0 {
            *self = *o;
            return;
        }
        let n = self.n + o.n;
        let d = o.mean - self.mean;
        self.mean += d * o.n as f64 / n as f64;
        self.m2 += o.m2 + d * d * self.n as f64 * o.n as f64 / n as f64;
        self.n = n;
    }

    /// Moyenne (NaN si vide).
    pub fn mean(&self) -> f64 {
        if self.n == 0 {
            f64::NAN
        } else {
            self.mean
        }
    }

    /// Écart-type (population ; NaN si vide).
    pub fn std(&self) -> f64 {
        if self.n == 0 {
            f64::NAN
        } else {
            (self.m2 / self.n as f64).sqrt()
        }
    }
}

/// Nombre de niveaux discernables (METRIQUES.md §4.3) à partir des moyennes et écarts-types
/// par niveau, triés par moyenne : `1 + Σ (μ_{l+1} − μ_l) / (z · (σ_l + σ_{l+1}))`, z = 3.
/// Nombre de niveaux qu'on pourrait placer avec une marge de 3 σ de part et d'autre de chaque
/// seuil, en supposant la courbe et le bruit interpolables entre les niveaux mesurés.
pub fn discernible_levels(means: &[f64], stds: &[f64]) -> f64 {
    let mut v: Vec<(f64, f64)> = means
        .iter()
        .zip(stds)
        .filter(|(m, s)| m.is_finite() && s.is_finite())
        .map(|(&m, &s)| (m, s.max(0.25)))
        .collect();
    if v.len() < 2 {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    1.0 + v
        .windows(2)
        .map(|w| (w[1].0 - w[0].0) / (3.0 * (w[0].1 + w[1].1)))
        .sum::<f64>()
}

/// Médiane (NaN si vide).
pub fn median(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prng::LabStream;

    fn uniform(s: &LabStream, i: u64) -> f64 {
        ((s.word(i) >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }

    fn gaussian(s: &LabStream, i: u64) -> f64 {
        let (u1, u2) = (uniform(s, 2 * i), uniform(s, 2 * i + 1));
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }

    fn h2(p: f64) -> f64 {
        -p * p.log2() - (1.0 - p) * (1.0 - p).log2()
    }

    #[test]
    fn noiseless_channel_gives_log2_l() {
        let s = LabStream::from_key(1);
        let mut h = MiHistogram::new(4, 64, -0.5, 3.5);
        for i in 0..40_000 {
            let x = (s.word(i) % 4) as usize;
            h.add(x, x as f32);
        }
        let (plug, mm) = h.mutual_information();
        assert!((plug - 2.0).abs() < 0.001, "{plug}");
        assert!((mm - 2.0).abs() < 0.001, "{mm}");
    }

    #[test]
    fn binary_symmetric_channel() {
        let s = LabStream::from_key(2);
        let p = 0.1;
        let mut h = MiHistogram::new(2, 2, -0.5, 1.5);
        let n = 200_000u64;
        for i in 0..n {
            let x = (s.word(3 * i) & 1) as usize;
            let flip = uniform(&s, 3 * i + 1) < p;
            h.add(x, (x ^ usize::from(flip)) as f32);
        }
        let (_, mm) = h.mutual_information();
        let c = 1.0 - h2(p);
        assert!((mm - c).abs() < 0.01, "BSC : {mm} contre {c}");
    }

    #[test]
    fn independent_bias_is_small_and_corrected() {
        // X et Y indépendants : I = 0. Biais plug-in ≈ (2−1)(64−1)/(2 N ln 2).
        let s = LabStream::from_key(3);
        let n = 200_000u64;
        let mut h = MiHistogram::new(2, 64, 0.0, 1.0);
        for i in 0..n {
            h.add((s.word(2 * i) & 1) as usize, uniform(&s, 2 * i + 1) as f32);
        }
        let (plug, mm) = h.mutual_information();
        let expected_bias = 63.0 / (2.0 * n as f64 * std::f64::consts::LN_2);
        assert!(
            plug > 0.0 && (plug - expected_bias).abs() < 0.6 * expected_bias,
            "{plug}"
        );
        assert!(
            mm.abs() < 0.5 * expected_bias,
            "{mm} (biais plug-in attendu {expected_bias})"
        );
    }

    #[test]
    fn binary_gaussian_channel_matches_numerical_integration() {
        // X ∈ {0, 1} équiprobable, Y = X + N(0, σ²). Référence : intégration numérique fine de
        // I = h(Y) − h(Y|X).
        let sigma = 0.35f64;
        let pdf = |y: f64, m: f64| {
            (-(y - m).powi(2) / (2.0 * sigma * sigma)).exp()
                / (sigma * (2.0 * std::f64::consts::PI).sqrt())
        };
        let mut i_ref = 0.0;
        let dy = 1e-4;
        let mut y = -3.0;
        while y < 4.0 {
            let (p0, p1) = (pdf(y, 0.0), pdf(y, 1.0));
            let py = 0.5 * (p0 + p1);
            for p in [p0, p1] {
                if p > 0.0 {
                    i_ref += 0.5 * p * (p / py).log2() * dy;
                }
            }
            y += dy;
        }
        let s = LabStream::from_key(4);
        let mut h = MiHistogram::new(2, 128, -1.5, 2.5);
        for i in 0..400_000u64 {
            let x = (s.word(1_000_000 + i) & 1) as usize;
            h.add(x, (x as f64 + sigma * gaussian(&s, i)) as f32);
        }
        let (_, mm) = h.mutual_information();
        assert!(
            mm <= i_ref + 0.005,
            "quantification : jamais au-dessus de la référence"
        );
        assert!((mm - i_ref).abs() < 0.01, "{mm} contre {i_ref}");
    }

    #[test]
    fn running_merge() {
        let mut a = Running::default();
        let mut b = Running::default();
        let mut all = Running::default();
        for i in 0..100 {
            let v = (i * i % 17) as f64;
            all.add(v);
            if i < 40 {
                a.add(v)
            } else {
                b.add(v)
            }
        }
        a.merge(&b);
        assert!((a.mean() - all.mean()).abs() < 1e-12);
        assert!((a.std() - all.std()).abs() < 1e-12);
    }

    #[test]
    fn discernible_levels_examples() {
        // Deux niveaux à 6σ d'écart : 1 + 1 = 2.
        assert!((discernible_levels(&[0.0, 6.0], &[1.0, 1.0]) - 2.0).abs() < 1e-12);
        // Bruit dix fois plus faible, borné au plancher de 0,25 code : 1 + 6 / 1,5 = 5 niveaux.
        assert!((discernible_levels(&[0.0, 6.0], &[0.1, 0.1]) - 5.0).abs() < 1e-12);
    }
}
