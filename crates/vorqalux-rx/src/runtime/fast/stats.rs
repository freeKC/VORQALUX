//! Statistiques bornées de la session rapide : retards par étage (histogramme logarithmique
//! cumulé + anneau des derniers échantillons) et fenêtre glissante des débits.
//!
//! Mémoire FIXE quelle que soit la durée de la réception (essais de tenue de plusieurs heures) :
//! aucun vecteur d'échantillons qui grandit.

use std::collections::VecDeque;

use serde::Serialize;

/// Plus petit retard distingué (ms) ; en deçà, tout tombe dans la case 0.
const MIN_MS: f64 = 0.001;
/// Raison géométrique des cases : résolution relative de 2 %.
const RATIO: f64 = 1.02;
/// Cases : de 0,001 ms à plus de 10 s.
const BINS: usize = 900;
/// Derniers échantillons gardés pour les centiles « récents » exacts.
pub const RECENT: usize = 1024;

/// Retards d'un étage (ms).
#[derive(Clone, Debug)]
pub struct LatencyHist {
    bins: Vec<u32>,
    ring: Vec<f32>,
    pos: usize,
    n: u64,
    sum: f64,
    max: f64,
}

impl Default for LatencyHist {
    fn default() -> Self {
        LatencyHist {
            bins: vec![0; BINS],
            ring: Vec::with_capacity(RECENT),
            pos: 0,
            n: 0,
            sum: 0.0,
            max: 0.0,
        }
    }
}

fn bin_of(ms: f64) -> usize {
    if ms.is_nan() || ms <= MIN_MS {
        return 0;
    }
    let k = ((ms / MIN_MS).ln() / RATIO.ln()).floor();
    (k as usize + 1).min(BINS - 1)
}

/// Valeur représentative de la case `k` (milieu géométrique de `[MIN·r^(k−1), MIN·r^k)`).
fn bin_value(k: usize) -> f64 {
    if k == 0 {
        MIN_MS
    } else {
        MIN_MS * RATIO.powf(k as f64 - 0.5)
    }
}

/// Résumé d'un étage (ms).
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct LatencySummary {
    /// Échantillons depuis la création.
    pub n: u64,
    /// Moyenne (exacte).
    pub mean: f64,
    /// Maximum (exact).
    pub max: f64,
    /// Médiane cumulée (histogramme logarithmique, ±1 %).
    pub p50: f64,
    /// 95ᵉ centile cumulé (histogramme logarithmique, ±1 %).
    pub p95: f64,
    /// Échantillons récents (au plus 1 024 derniers).
    pub recent_n: usize,
    /// Médiane exacte des échantillons récents.
    pub recent_p50: f64,
    /// 95ᵉ centile exact des échantillons récents.
    pub recent_p95: f64,
    /// Maximum des échantillons récents.
    pub recent_max: f64,
}

impl LatencyHist {
    /// Ajoute un retard (ms) ; une valeur non finie ou négative est ramenée à 0.
    pub fn add(&mut self, ms: f64) {
        let ms = if ms.is_finite() && ms > 0.0 { ms } else { 0.0 };
        let k = bin_of(ms);
        self.bins[k] = self.bins[k].saturating_add(1);
        if self.ring.len() < RECENT {
            self.ring.push(ms as f32);
        } else {
            self.ring[self.pos] = ms as f32;
        }
        self.pos = (self.pos + 1) % RECENT;
        self.n += 1;
        self.sum += ms;
        self.max = self.max.max(ms);
    }

    /// Échantillons.
    pub fn count(&self) -> u64 {
        self.n
    }

    /// Ajoute les échantillons de `o` (cumul de plusieurs sources) : cases, nombre, somme et
    /// maximum exacts ; l'anneau des récents reçoit ceux de `o` tant qu'il a de la place (les
    /// centiles « récents » d'un cumul sont donc indicatifs).
    pub fn merge_from(&mut self, o: &LatencyHist) {
        for (a, b) in self.bins.iter_mut().zip(&o.bins) {
            *a = a.saturating_add(*b);
        }
        for &v in &o.ring {
            if self.ring.len() >= RECENT {
                break;
            }
            self.ring.push(v);
        }
        self.n += o.n;
        self.sum += o.sum;
        self.max = self.max.max(o.max);
    }

    fn quantile_hist(&self, q: f64) -> f64 {
        let total: u64 = self.bins.iter().map(|&c| u64::from(c)).sum();
        if total == 0 {
            return 0.0;
        }
        // Rang le plus proche : ⌈q·n⌉ (au moins 1).
        let rank = ((q * total as f64).ceil() as u64).clamp(1, total);
        let mut acc = 0u64;
        for (k, &c) in self.bins.iter().enumerate() {
            acc += u64::from(c);
            if acc >= rank {
                return bin_value(k).min(self.max);
            }
        }
        self.max
    }

    /// Résumé (centiles « récents » exacts, au rang le plus proche).
    pub fn summary(&self) -> LatencySummary {
        let mut r: Vec<f32> = self.ring.clone();
        r.sort_by(f32::total_cmp);
        let q = |p: f64| -> f64 {
            if r.is_empty() {
                return 0.0;
            }
            let rank = ((p * r.len() as f64).ceil() as usize).clamp(1, r.len());
            f64::from(r[rank - 1])
        };
        LatencySummary {
            n: self.n,
            mean: if self.n == 0 {
                0.0
            } else {
                self.sum / self.n as f64
            },
            max: self.max,
            p50: self.quantile_hist(0.5),
            p95: self.quantile_hist(0.95),
            recent_n: r.len(),
            recent_p50: q(0.5),
            recent_p95: q(0.95),
            recent_max: r.last().map_or(0.0, |&v| f64::from(v)),
        }
    }
}

/// Compteurs cumulés à un instant (base des débits sur fenêtre glissante).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RateSample {
    /// Instant (ms de session).
    pub t_ms: u64,
    /// Images soumises.
    pub submitted: u64,
    /// Images traitées par le front.
    pub processed: u64,
    /// Horodatage capteur de la dernière image traitée.
    pub sensor_ts_ns: Option<i64>,
    /// États décodés ingérés.
    pub states: u64,
    /// Blocs décodés ingérés.
    pub blocks: u64,
    /// Session active et ses octets vérifiés.
    pub manifest_id: Option<[u8; 32]>,
    /// Octets vérifiés (Merkle) de la session active.
    pub verified_bytes: u64,
    /// Symboles nouveaux (session ou tampon avant manifeste).
    pub new_symbols: u64,
}

/// Débits sur la fenêtre (null : moins de 0,5 s d'historique).
#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq)]
pub struct Rates {
    /// Largeur réelle de la fenêtre (ms).
    pub span_ms: u64,
    /// Images soumises par seconde (horloge de la session).
    pub fps_submitted: Option<f64>,
    /// Images traitées par seconde (horloge de la session).
    pub fps_processed: Option<f64>,
    /// Images traitées par seconde d'horloge capteur.
    pub fps_sensor: Option<f64>,
    /// États décodés par seconde.
    pub states_per_s: Option<f64>,
    /// Blocs décodés par seconde.
    pub blocks_per_s: Option<f64>,
    /// Octets prouvés par seconde (même session aux deux bouts seulement).
    pub verified_bytes_per_s: Option<f64>,
    /// Symboles nouveaux par seconde.
    pub new_symbols_per_s: Option<f64>,
}

/// Fenêtre glissante : un relevé toutes les 250 ms, débits sur ≤ 5 s.
#[derive(Clone, Debug, Default)]
pub struct RateWindow {
    samples: VecDeque<RateSample>,
}

/// Largeur de la fenêtre (ms).
pub const WINDOW_MS: u64 = 5_000;
const PERIOD_MS: u64 = 250;
const KEPT: usize = 32;
const MIN_SPAN_MS: u64 = 500;

impl RateWindow {
    /// Ajoute `s` si la période est écoulée.
    pub fn maybe_push(&mut self, s: RateSample) {
        if self
            .samples
            .back()
            .is_some_and(|b| s.t_ms < b.t_ms.saturating_add(PERIOD_MS))
        {
            return;
        }
        if self.samples.len() == KEPT {
            self.samples.pop_front();
        }
        self.samples.push_back(s);
    }

    /// Débits entre le relevé le plus ancien de moins de 5 s et `cur`.
    pub fn rates(&self, cur: &RateSample) -> Rates {
        let Some(base) = self
            .samples
            .iter()
            .find(|b| cur.t_ms.saturating_sub(b.t_ms) <= WINDOW_MS)
        else {
            return Rates::default();
        };
        let span = cur.t_ms.saturating_sub(base.t_ms);
        if span < MIN_SPAN_MS {
            return Rates {
                span_ms: span,
                ..Rates::default()
            };
        }
        let dt = span as f64 / 1000.0;
        let per_s = |a: u64, b: u64| Some(a.saturating_sub(b) as f64 / dt);
        let frames = cur.processed.saturating_sub(base.processed);
        let fps_sensor = match (cur.sensor_ts_ns, base.sensor_ts_ns) {
            (Some(c), Some(b)) if c > b && frames > 0 => {
                Some(frames as f64 / ((c - b) as f64 / 1e9))
            }
            _ => None,
        };
        let same = cur.manifest_id.is_some() && cur.manifest_id == base.manifest_id;
        Rates {
            span_ms: span,
            fps_submitted: per_s(cur.submitted, base.submitted),
            fps_processed: per_s(cur.processed, base.processed),
            fps_sensor,
            states_per_s: per_s(cur.states, base.states),
            blocks_per_s: per_s(cur.blocks, base.blocks),
            verified_bytes_per_s: if same {
                per_s(cur.verified_bytes, base.verified_bytes)
            } else {
                None
            },
            new_symbols_per_s: per_s(cur.new_symbols, base.new_symbols),
        }
    }
}

/// Chronométrage du collecteur multi-sources (EXPÉRIMENTAL, INSTABLE ; backlog ACC-02) : durée
/// des appels de `MultiCollector::ingest_state` dans le fil d'ingestion (la fusion proprement
/// dite, puis `Ff1Ingest` et le récepteur `vq-rx` qu'elle appelle), lue par
/// [`FastSession::fusion_timing`](super::FastSession::fusion_timing).
///
/// Toujours actif : deux lectures de l'horloge monotone par état remis au collecteur, aucune
/// allocation, aucun verrou de plus. Accessible en Rust SEULEMENT : ni l'instantané JSON, ni la
/// trace JSONL, ni le résultat de la finalisation ne le portent (formats figés).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FusionTiming {
    /// Appels chronométrés (un par état remis au collecteur).
    pub calls: u64,
    /// Durée cumulée des appels (ns, saturée à `u64::MAX`).
    pub total_ns: u64,
    /// Durée du plus long appel (ns).
    pub max_ns: u64,
}

impl FusionTiming {
    /// Compte un appel de durée `d`.
    pub fn record(&mut self, d: std::time::Duration) {
        let ns = u64::try_from(d.as_nanos()).unwrap_or(u64::MAX);
        self.calls += 1;
        self.total_ns = self.total_ns.saturating_add(ns);
        self.max_ns = self.max_ns.max(ns);
    }

    /// Durée moyenne d'un appel (ns), `None` sans appel.
    pub fn mean_ns(&self) -> Option<f64> {
        (self.calls > 0).then(|| self.total_ns as f64 / self.calls as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fusion_timing_counts_calls_and_keeps_total_above_max() {
        use std::time::Duration;
        let mut t = FusionTiming::default();
        assert_eq!(t.mean_ns(), None);
        for ns in [300u64, 1_200, 50] {
            t.record(Duration::from_nanos(ns));
        }
        assert_eq!(
            t,
            FusionTiming {
                calls: 3,
                total_ns: 1_550,
                max_ns: 1_200
            }
        );
        assert!(t.total_ns >= t.max_ns);
        assert_eq!(t.mean_ns(), Some(1_550.0 / 3.0));
        // Saturation : le cumul ne déborde pas.
        t.record(Duration::from_secs(u64::MAX));
        assert_eq!((t.calls, t.total_ns, t.max_ns), (4, u64::MAX, u64::MAX));
    }

    #[test]
    fn histogram_quantiles_are_within_two_percent_and_memory_is_fixed() {
        let mut h = LatencyHist::default();
        for i in 1..=10_000u32 {
            h.add(f64::from(i) * 0.01);
        }
        let s = h.summary();
        assert_eq!(s.n, 10_000);
        assert!((s.mean - 50.005).abs() < 1e-6);
        assert!((s.max - 100.0).abs() < 1e-9);
        assert!((s.p50 / 50.0 - 1.0).abs() < 0.02, "{}", s.p50);
        assert!((s.p95 / 95.0 - 1.0).abs() < 0.02, "{}", s.p95);
        // Anneau : les 1 024 derniers échantillons (89,77 à 100 ms).
        assert_eq!(s.recent_n, RECENT);
        assert!((s.recent_max - 100.0).abs() < 1e-4);
        assert!(s.recent_p50 > 89.7 && s.recent_p50 < 100.0);
        assert_eq!(h.bins.len(), BINS);
        assert_eq!(h.ring.capacity(), RECENT);
        // Valeurs dégénérées : comptées, jamais de panique.
        h.add(f64::NAN);
        h.add(-3.0);
        h.add(1e12);
        assert_eq!(h.count(), 10_003);
        assert_eq!(LatencyHist::default().summary(), LatencySummary::default());
    }

    #[test]
    fn rates_need_half_a_second_and_the_same_session() {
        let mut w = RateWindow::default();
        let id = Some([7u8; 32]);
        for i in 0..40u64 {
            w.maybe_push(RateSample {
                t_ms: i * 250,
                submitted: i * 8,
                processed: i * 7,
                sensor_ts_ns: Some(i as i64 * 250_000_000),
                manifest_id: id,
                verified_bytes: i * 1000,
                ..RateSample::default()
            });
        }
        let cur = RateSample {
            t_ms: 40 * 250,
            submitted: 320,
            processed: 280,
            sensor_ts_ns: Some(40 * 250_000_000),
            manifest_id: id,
            verified_bytes: 40_000,
            ..RateSample::default()
        };
        let r = w.rates(&cur);
        assert_eq!(r.span_ms, 5_000);
        assert!((r.fps_submitted.unwrap() - 32.0).abs() < 1e-9);
        assert!((r.fps_processed.unwrap() - 28.0).abs() < 1e-9);
        assert!((r.fps_sensor.unwrap() - 28.0).abs() < 1e-9);
        assert!((r.verified_bytes_per_s.unwrap() - 4000.0).abs() < 1e-9);
        let other = RateSample {
            manifest_id: None,
            ..cur
        };
        assert_eq!(w.rates(&other).verified_bytes_per_s, None);
        assert_eq!(RateWindow::default().rates(&cur), Rates::default());
    }
}
