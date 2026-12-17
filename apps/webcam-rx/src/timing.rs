//! Horodatages et pertes d'images (étude `research/reports/RX_DESKTOP_webcam_etude.md` § 3.5, § 3.6
//! et § 5.2).
//!
//! * [`TsPolicy`] : la session ne reçoit que l'horodatage de la source (pilote, ou repli déclaré)
//!   s'il est présent et strictement croissant par rapport au dernier passé ; sinon `None`, cas
//!   compté par cause (absent, recul, égalité). L'instant d'arrivée n'est JAMAIS passé à sa place.
//! * [`LossCounter`] : images perdues déduites des horodatages retenus. Période de référence :
//!   médiane glissante des 31 derniers écarts dès qu'il y en a 5 (une webcam en pose
//!   automatique peut baisser sa cadence sans rien perdre) ; avant, aucune perte n'est déduite
//!   (la période nominale du mode est publiée, jamais employée seule).
//!   Tous les écarts entrent dans la fenêtre (une perte isolée ne déplace pas la médiane, une
//!   cadence durablement réduite la déplace). Un écart de plus de 1,5 période compte
//!   `round(écart / période) − 1` images perdues. Les trous signalés par la plateforme
//!   (`STREAMTICK`, discontinuité) sont comptés à part ; sans horodatage, un trou signalé compte
//!   pour une image.
//! * [`IntervalStats`] : cadence mesurée et régularité des horodatages (médiane, p95, maximum).

use std::collections::VecDeque;

/// Filtre des horodatages passés à la session.
#[derive(Debug, Default, Clone)]
pub struct TsPolicy {
    last: Option<i64>,
    /// Horodatages passés à la session.
    pub passed: u64,
    /// Images sans horodatage de la source.
    pub absent: u64,
    /// Horodatage antérieur au dernier passé (`None` passé).
    pub backwards: u64,
    /// Horodatage égal au dernier passé (`None` passé).
    pub equal: u64,
}

impl TsPolicy {
    /// Horodatage retenu pour une image dont la source donne `raw` (ns).
    pub fn retain(&mut self, raw: Option<i64>) -> Option<i64> {
        let Some(t) = raw else {
            self.absent += 1;
            return None;
        };
        match self.last {
            Some(l) if t < l => {
                self.backwards += 1;
                None
            }
            Some(l) if t == l => {
                self.equal += 1;
                None
            }
            _ => {
                self.last = Some(t);
                self.passed += 1;
                Some(t)
            }
        }
    }

    /// Bilan JSON.
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "regle": "horodatage de la source passé s'il est strictement croissant, sinon null ; \
                      jamais l'instant d'arrivée",
            "passes": self.passed,
            "absents": self.absent,
            "reculs": self.backwards,
            "egalites": self.equal,
        })
    }
}

/// Fenêtre de la médiane glissante des écarts.
const WINDOW: usize = 31;
/// Écarts nécessaires avant d'employer la médiane.
const MIN_FOR_MEDIAN: usize = 5;

/// Comptage des pertes d'images.
#[derive(Debug, Clone)]
pub struct LossCounter {
    nominal_ns: Option<i64>,
    window: VecDeque<i64>,
    last_ts: Option<i64>,
    /// Trous signalés par la plateforme.
    pub signalled: u64,
    /// Images perdues déduites des horodatages.
    pub deduced: u64,
    /// Écarts anormaux (au-delà de 1,5 période) rencontrés.
    pub gaps: u64,
}

impl LossCounter {
    /// `nominal_ns` : période nominale du mode (`None` si inconnue).
    pub fn new(nominal_ns: Option<i64>) -> LossCounter {
        LossCounter {
            nominal_ns: nominal_ns.filter(|p| *p > 0),
            window: VecDeque::with_capacity(WINDOW),
            last_ts: None,
            signalled: 0,
            deduced: 0,
            gaps: 0,
        }
    }

    /// Période de référence courante (ns) : médiane des écarts récents, `None` avant
    /// [`MIN_FOR_MEDIAN`] écarts. La période nominale n'est jamais employée seule : une webcam
    /// en pose automatique peut livrer d'emblée moins d'images que son mode ne l'annonce (essai
    /// de la webcam intégrée : environ 10 i/s pour un mode annoncé à 30 i/s), ce qui
    /// compterait des pertes fictives dès les premières images.
    pub fn reference_ns(&self) -> Option<i64> {
        if self.window.len() >= MIN_FOR_MEDIAN {
            let mut v: Vec<i64> = self.window.iter().copied().collect();
            v.sort_unstable();
            Some(v[v.len() / 2])
        } else {
            None
        }
    }

    /// Note un trou signalé par la plateforme (sans image).
    pub fn note_signalled(&mut self) {
        self.signalled += 1;
    }

    /// Image reçue d'horodatage retenu `ts` (`None` : inconnu) ; `signalled_before` : trous
    /// signalés depuis l'image précédente. Rend les images perdues avant celle-ci.
    pub fn on_frame(&mut self, ts: Option<i64>, signalled_before: u64) -> u64 {
        let Some(t) = ts else {
            return signalled_before.min(1);
        };
        let mut lost = 0;
        if let Some(l) = self.last_ts {
            let dt = t - l;
            if let Some(p) = self.reference_ns() {
                if dt * 2 > p * 3 {
                    lost = ((dt as f64 / p as f64).round() as u64)
                        .saturating_sub(1)
                        .max(1);
                    self.gaps += 1;
                }
            }
            // Tous les écarts entrent dans la fenêtre : une perte isolée ne déplace pas la
            // médiane, une cadence durablement réduite la déplace en 16 images.
            if dt > 0 {
                if self.window.len() == WINDOW {
                    self.window.pop_front();
                }
                self.window.push_back(dt);
            }
        }
        self.last_ts = Some(t);
        self.deduced += lost;
        lost
    }

    /// Bilan JSON.
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "regle": "écart > 1,5 période de référence : round(écart / période) − 1 images \
                      perdues ; période = médiane glissante des 31 derniers écarts (dès 5) ; \
                      aucune déduction avant",
            "periode_nominale_ns": self.nominal_ns,
            "periode_reference_ns": self.reference_ns(),
            "trous_signales_plateforme": self.signalled,
            "images_perdues_deduites": self.deduced,
            "ecarts_anormaux": self.gaps,
        })
    }
}

/// Cadence et régularité des horodatages retenus.
#[derive(Debug, Default, Clone)]
pub struct IntervalStats {
    first: Option<i64>,
    last: Option<i64>,
    n: u64,
    intervals: Vec<i64>,
}

/// Plafond d'écarts gardés pour les quantiles (au-delà, seuls les comptes avancent).
const MAX_INTERVALS: usize = 1 << 20;

impl IntervalStats {
    /// Ajoute un horodatage retenu (ns).
    pub fn add(&mut self, ts: i64) {
        if let Some(l) = self.last {
            if self.intervals.len() < MAX_INTERVALS {
                self.intervals.push(ts - l);
            }
        }
        self.first.get_or_insert(ts);
        self.last = Some(ts);
        self.n += 1;
    }

    /// Images par seconde sur l'horloge de la source.
    pub fn fps(&self) -> Option<f64> {
        match (self.first, self.last) {
            (Some(a), Some(b)) if b > a && self.n > 1 => {
                Some((self.n - 1) as f64 * 1e9 / (b - a) as f64)
            }
            _ => None,
        }
    }

    /// Durée couverte (s, horloge de la source).
    pub fn span_s(&self) -> Option<f64> {
        match (self.first, self.last) {
            (Some(a), Some(b)) => Some((b - a) as f64 * 1e-9),
            _ => None,
        }
    }

    fn quantile(sorted: &[i64], q: f64) -> Option<f64> {
        if sorted.is_empty() {
            return None;
        }
        let i = ((sorted.len() - 1) as f64 * q).round() as usize;
        Some(sorted[i] as f64 * 1e-6)
    }

    /// Bilan JSON (écarts en ms).
    pub fn json(&self) -> serde_json::Value {
        let mut v = self.intervals.clone();
        v.sort_unstable();
        serde_json::json!({
            "images_horodatees": self.n,
            "duree_s": self.span_s(),
            "cadence_mesuree_i_s": self.fps(),
            "ecart_ms_min": Self::quantile(&v, 0.0),
            "ecart_ms_mediane": Self::quantile(&v, 0.5),
            "ecart_ms_p95": Self::quantile(&v, 0.95),
            "ecart_ms_p99": Self::quantile(&v, 0.99),
            "ecart_ms_max": Self::quantile(&v, 1.0),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_strictly_increasing_source_timestamps_reach_the_session() {
        let mut p = TsPolicy::default();
        let got: Vec<Option<i64>> = [
            Some(100),
            Some(133),
            None,
            Some(120),
            Some(133),
            Some(166),
            Some(166),
            Some(-5),
            Some(200),
        ]
        .into_iter()
        .map(|t| p.retain(t))
        .collect();
        assert_eq!(
            got,
            vec![
                Some(100),
                Some(133),
                None,
                None,
                None,
                Some(166),
                None,
                None,
                Some(200)
            ]
        );
        assert_eq!((p.passed, p.absent, p.backwards, p.equal), (4, 1, 2, 2));
    }

    const P: i64 = 33_333_333;

    #[test]
    fn a_regular_stream_has_no_loss() {
        let mut c = LossCounter::new(Some(P));
        for k in 0..100 {
            assert_eq!(c.on_frame(Some(k * P + (k % 3) * 1_000_000), 0), 0);
        }
        assert_eq!((c.deduced, c.gaps, c.signalled), (0, 0, 0));
    }

    #[test]
    fn timestamp_holes_count_the_missing_frames() {
        let mut c = LossCounter::new(Some(P));
        let mut ts = 0;
        let mut got = Vec::new();
        for skip in [0, 0, 0, 0, 0, 0, 2, 0, 0, 1, 0, 5, 0] {
            ts += (skip + 1) * P;
            got.push(c.on_frame(Some(ts), 0));
        }
        assert_eq!(got, vec![0, 0, 0, 0, 0, 0, 2, 0, 0, 1, 0, 5, 0]);
        assert_eq!((c.deduced, c.gaps), (8, 3));
    }

    #[test]
    fn a_slower_cadence_without_loss_is_not_counted_as_loss() {
        // 30 i/s puis 15 i/s (pose automatique qui s'allonge) : la médiane suit la cadence ; les
        // premiers écarts longs sont comptés tant que la fenêtre garde la cadence rapide, puis
        // plus aucun.
        let mut c = LossCounter::new(Some(P));
        let mut ts = 0;
        for _ in 0..40 {
            ts += P;
            c.on_frame(Some(ts), 0);
        }
        let mut late = 0;
        for k in 0..200 {
            ts += 2 * P;
            let lost = c.on_frame(Some(ts), 0);
            if k >= 100 {
                late += lost;
            }
        }
        assert_eq!(late, 0, "pertes fictives à cadence réduite stable");
    }

    #[test]
    fn a_mode_slower_than_announced_from_the_start_has_no_fictive_loss() {
        // Mode annoncé à 30 i/s, images livrées toutes les 96 ms dès le départ.
        let mut c = LossCounter::new(Some(P));
        for k in 0..50 {
            assert_eq!(c.on_frame(Some(k * 96_000_000), 0), 0, "image {k}");
        }
        assert_eq!(c.deduced, 0);
    }

    #[test]
    fn without_timestamp_a_signalled_hole_counts_one_frame() {
        let mut c = LossCounter::new(None);
        c.note_signalled();
        assert_eq!(c.on_frame(None, 1), 1);
        assert_eq!(c.on_frame(None, 0), 0);
        assert_eq!(c.on_frame(Some(10), 3), 0);
        assert_eq!(c.signalled, 1);
        // Sans période nominale ni médiane, rien n'est déduit.
        assert_eq!(c.on_frame(Some(10 + 10 * P), 0), 0);
    }

    #[test]
    fn interval_stats_measure_the_cadence() {
        let mut s = IntervalStats::default();
        assert_eq!(s.fps(), None);
        for k in 0..31 {
            s.add(1_000 + k * 40_000_000);
        }
        assert!((s.fps().unwrap() - 25.0).abs() < 1e-9);
        let j = s.json();
        assert_eq!(j["ecart_ms_mediane"], 40.0);
        assert_eq!(j["images_horodatees"], 31);
    }
}
