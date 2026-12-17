//! Statistiques à mémoire bornée (intervalles de présentation, temps de rendu).

use serde::Serialize;

/// Quantiles d'une série de durées (ms).
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Quantiles {
    pub count: u64,
    pub min_ms: f64,
    pub mean_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub p999_ms: f64,
    pub max_ms: f64,
}

/// Histogramme par pas de 0,05 ms jusqu'à 200 ms (au-delà : dernière case ; min, max et
/// moyenne restent exacts).
#[derive(Debug, Clone)]
pub struct Histogram {
    bins: Vec<u64>,
    count: u64,
    sum: f64,
    min: f64,
    max: f64,
}

const BIN_MS: f64 = 0.05;

impl Default for Histogram {
    fn default() -> Self {
        Histogram::new()
    }
}

impl Histogram {
    pub fn new() -> Histogram {
        Histogram {
            bins: vec![0; 4001],
            count: 0,
            sum: 0.0,
            min: f64::INFINITY,
            max: 0.0,
        }
    }

    pub fn push(&mut self, ms: f64) {
        if !ms.is_finite() {
            return;
        }
        let i = ((ms.max(0.0) / BIN_MS) as usize).min(self.bins.len() - 1);
        self.bins[i] += 1;
        self.count += 1;
        self.sum += ms;
        self.min = self.min.min(ms);
        self.max = self.max.max(ms);
    }

    pub fn count(&self) -> u64 {
        self.count
    }

    fn quantile(&self, q: f64) -> f64 {
        if self.count == 0 {
            return 0.0;
        }
        let target = ((self.count as f64) * q).ceil().max(1.0) as u64;
        let mut acc = 0;
        for (i, &n) in self.bins.iter().enumerate() {
            acc += n;
            if acc >= target {
                // Centre de la case, borné par les extrêmes exacts.
                return ((i as f64 + 0.5) * BIN_MS).clamp(self.min, self.max);
            }
        }
        self.max
    }

    pub fn quantiles(&self) -> Quantiles {
        if self.count == 0 {
            return Quantiles::default();
        }
        Quantiles {
            count: self.count,
            min_ms: self.min,
            mean_ms: self.sum / self.count as f64,
            p50_ms: self.quantile(0.5),
            p95_ms: self.quantile(0.95),
            p99_ms: self.quantile(0.99),
            p999_ms: self.quantile(0.999),
            max_ms: self.max,
        }
    }
}

/// Format décimal français (virgule) à `n` chiffres.
pub fn fr(v: f64, n: usize) -> String {
    format!("{v:.n$}").replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn histogram_quantiles() {
        let mut h = Histogram::new();
        for _ in 0..990 {
            h.push(8.33);
        }
        for _ in 0..10 {
            h.push(16.67);
        }
        let s = h.quantiles();
        assert_eq!(s.count, 1000);
        assert!((s.p50_ms - 8.33).abs() < 0.03, "{}", s.p50_ms);
        assert!((s.p99_ms - 8.33).abs() < 0.03);
        assert!((s.p999_ms - 16.67).abs() < 0.03);
        assert!((s.max_ms - 16.67).abs() < 1e-9);
        assert!((s.mean_ms - (990.0 * 8.33 + 10.0 * 16.67) / 1000.0).abs() < 1e-9);
        h.push(1000.0);
        assert_eq!(h.quantiles().max_ms, 1000.0);
        assert_eq!(Histogram::new().quantiles(), Quantiles::default());
        assert_eq!(fr(2.5, 2), "2,50");
    }
}
