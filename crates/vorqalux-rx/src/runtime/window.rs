//! Fenêtre glissante de 5 s pour les débits et cadences instantanés.
//!
//! Le thread de réception enregistre un échantillon des compteurs cumulés toutes les 250 ms
//! (au plus 32 gardés, soit 8 s). Une grandeur instantanée est la différence entre les valeurs
//! courantes et l'échantillon le plus ancien de moins de 5 s, divisée par l'écart de temps
//! mesuré : aucun lissage, aucune extrapolation. Moins de 0,5 s d'historique → `None`.

use std::collections::VecDeque;

/// Longueur de la fenêtre (ms).
pub const WINDOW_MS: u64 = 5_000;
/// Période d'échantillonnage (ms).
pub const SAMPLE_PERIOD_MS: u64 = 250;
const CAPACITY: usize = 32;
/// Historique minimal d'une grandeur instantanée (ms).
pub const MIN_SPAN_MS: u64 = 500;

/// Compteurs cumulés à un instant.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sample {
    pub t_ms: u64,
    pub frames: u64,
    pub sensor_ts_ns: Option<u64>,
    pub proc_ns_sum: u64,
    pub lane_ok: [u64; 4],
    pub lane_attempted: [u64; 4],
    /// Session active et ses octets vérifiés (le débit n'est calculé que sur une même session).
    pub manifest_id: Option<[u8; 32]>,
    pub verified_bytes: u64,
    pub symbols_unique: u64,
    pub fragments_new: u64,
}

/// Grandeurs instantanées dérivées de la fenêtre.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rates {
    pub span_ms: u64,
    pub fps_processing: Option<f64>,
    pub fps_capture_sensor: Option<f64>,
    pub proc_ms_avg: Option<f64>,
    pub verified_bytes_per_s: Option<f64>,
    pub new_symbols_per_s: Option<f64>,
    pub new_fragment_bytes_per_s: Option<f64>,
    pub lane_packets_per_s: [Option<f64>; 4],
    pub lane_crc_rate: [Option<f64>; 4],
}

/// Échantillons récents.
#[derive(Debug, Clone)]
pub struct Window {
    samples: VecDeque<Sample>,
    last_push_ms: Option<u64>,
}

impl Default for Window {
    fn default() -> Window {
        Window {
            samples: VecDeque::with_capacity(CAPACITY),
            last_push_ms: None,
        }
    }
}

impl Window {
    /// Ajoute `s` si la période d'échantillonnage est écoulée.
    pub fn maybe_push(&mut self, s: Sample) {
        if self
            .last_push_ms
            .is_some_and(|t| s.t_ms < t.saturating_add(SAMPLE_PERIOD_MS))
        {
            return;
        }
        if self.samples.len() == CAPACITY {
            self.samples.pop_front();
        }
        self.samples.push_back(s);
        self.last_push_ms = Some(s.t_ms);
    }

    /// Grandeurs instantanées entre l'échantillon de base et `cur` (valeurs courantes).
    pub fn rates(&self, cur: &Sample) -> Rates {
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
        let frames = cur.frames.saturating_sub(base.frames);
        let fps_capture_sensor = match (cur.sensor_ts_ns, base.sensor_ts_ns) {
            (Some(c), Some(b)) if c > b && frames > 0 => {
                Some(frames as f64 / ((c - b) as f64 / 1e9))
            }
            _ => None,
        };
        let same_session = cur.manifest_id.is_some() && cur.manifest_id == base.manifest_id;
        Rates {
            span_ms: span,
            fps_processing: Some(frames as f64 / dt),
            fps_capture_sensor,
            proc_ms_avg: (frames > 0).then(|| {
                cur.proc_ns_sum.saturating_sub(base.proc_ns_sum) as f64 / frames as f64 / 1e6
            }),
            verified_bytes_per_s: if same_session {
                per_s(cur.verified_bytes, base.verified_bytes)
            } else {
                None
            },
            new_symbols_per_s: per_s(cur.symbols_unique, base.symbols_unique),
            new_fragment_bytes_per_s: per_s(cur.fragments_new, base.fragments_new)
                .map(|v| v * 32.0),
            lane_packets_per_s: std::array::from_fn(|i| per_s(cur.lane_ok[i], base.lane_ok[i])),
            lane_crc_rate: std::array::from_fn(|i| {
                let att = cur.lane_attempted[i].saturating_sub(base.lane_attempted[i]);
                let ok = cur.lane_ok[i].saturating_sub(base.lane_ok[i]);
                (att > 0).then(|| ok as f64 / att as f64)
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_use_measured_span_and_same_session_only() {
        let mut w = Window::default();
        let id = Some([1u8; 32]);
        for i in 0..40u64 {
            w.maybe_push(Sample {
                t_ms: i * 250,
                frames: i * 3,
                manifest_id: id,
                verified_bytes: i * 1000,
                lane_ok: [i, 0, 0, 0],
                lane_attempted: [2 * i, 0, 0, 0],
                ..Sample::default()
            });
        }
        assert!(w.samples.len() <= CAPACITY);
        let cur = Sample {
            t_ms: 40 * 250,
            frames: 120,
            manifest_id: id,
            verified_bytes: 40_000,
            lane_ok: [40, 0, 0, 0],
            lane_attempted: [80, 0, 0, 0],
            ..Sample::default()
        };
        let r = w.rates(&cur);
        assert_eq!(r.span_ms, 5_000);
        assert!((r.fps_processing.unwrap() - 12.0).abs() < 1e-9);
        assert!((r.verified_bytes_per_s.unwrap() - 4000.0).abs() < 1e-9);
        assert!((r.lane_crc_rate[0].unwrap() - 0.5).abs() < 1e-9);
        assert_eq!(r.lane_crc_rate[1], None);
        let other = Sample {
            manifest_id: Some([2u8; 32]),
            ..cur
        };
        assert_eq!(w.rates(&other).verified_bytes_per_s, None);
        assert_eq!(Window::default().rates(&cur), Rates::default());
    }
}
