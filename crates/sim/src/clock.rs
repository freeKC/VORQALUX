//! Horloge caméra indépendante de l'écran : cadence propre, phase, gigue, dérive,
//! pertes en rafale (Gilbert-Elliott) et images dupliquées.

use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::error::{check_prob, check_range, SimError};
use crate::rng::{
    derive_key, gaussian_pair, positioned_rng, uniform01, GilbertElliott, GilbertElliottState,
    DOMAIN_CLOCK,
};

/// Paramètres de l'horloge de capture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClockParams {
    /// Cadence nominale de la caméra (images/s), sans lien avec la cadence écran.
    pub fps: f64,
    /// Début d'exposition (ligne 0) de l'image 0, en temps de simulation (s).
    pub phase_s: f64,
    /// Écart-type de la gigue sur l'instant de capture (s), borné à ±45 % de la période.
    pub jitter_s: f64,
    /// Origine de l'horloge monotone de la caméra (s) : les horodatages n'ont aucune relation
    /// connue avec l'horloge de l'émetteur.
    pub clock_offset_s: f64,
    /// Dérive de l'horloge caméra (ppm) appliquée aux horodatages rapportés.
    pub drift_ppm: f64,
    /// Pertes d'images en rafale.
    pub loss: GilbertElliott,
    /// Probabilité qu'une image délivrée soit la répétition de la précédente.
    pub duplicate_prob: f64,
}

impl ClockParams {
    /// Caméra 30 i/s parfaitement régulière, sans perte.
    pub fn ideal() -> Self {
        ClockParams {
            fps: 30.0,
            phase_s: 0.0,
            jitter_s: 0.0,
            clock_offset_s: 0.0,
            drift_ppm: 0.0,
            loss: GilbertElliott::none(),
            duplicate_prob: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), SimError> {
        check_range("clock.fps", self.fps, 0.1, 1000.0)?;
        check_range("clock.phase_s", self.phase_s, -1e6, 1e6)?;
        check_range("clock.jitter_s", self.jitter_s, 0.0, 1.0)?;
        check_range("clock.clock_offset_s", self.clock_offset_s, 0.0, 1e7)?;
        check_range("clock.drift_ppm", self.drift_ppm, -1e4, 1e4)?;
        self.loss.validate()?;
        check_prob("clock.duplicate_prob", self.duplicate_prob)?;
        Ok(())
    }
}

/// Nature d'un créneau de capture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureKind {
    /// Image réellement exposée et délivrée.
    Captured,
    /// Image perdue (jamais délivrée).
    Dropped,
    /// Le pipeline redélivre le tampon précédent au lieu d'une nouvelle exposition.
    Duplicate,
}

/// Créneau de capture produit par l'horloge.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaptureEvent {
    /// Numéro du créneau nominal (pertes comprises).
    pub index: u64,
    /// Début réel d'exposition de la ligne 0, en temps de simulation.
    pub t_start_s: f64,
    /// Horodatage rapporté par la caméra (son horloge propre, dérive comprise).
    pub timestamp_ns: u64,
    pub kind: CaptureKind,
}

/// Générateur de créneaux de capture ; itérateur infini et reproductible.
#[derive(Clone, Debug)]
pub struct CameraClock {
    params: ClockParams,
    rng: ChaCha8Rng,
    ge: GilbertElliottState,
    next_index: u64,
}

impl CameraClock {
    pub fn new(params: ClockParams, seed: u64) -> Result<Self, SimError> {
        params.validate()?;
        Ok(CameraClock {
            rng: positioned_rng(&derive_key(seed, DOMAIN_CLOCK), 0, 0),
            params,
            ge: GilbertElliottState::default(),
            next_index: 0,
        })
    }

    pub fn params(&self) -> &ClockParams {
        &self.params
    }

    /// Horodatage rapporté pour un instant de simulation (saturé à 0 si négatif).
    pub fn timestamp_ns(&self, t_s: f64) -> u64 {
        let local = self.params.clock_offset_s + t_s * (1.0 + self.params.drift_ppm * 1e-6);
        let ns = (local * 1e9).round();
        if ns.is_finite() && ns > 0.0 {
            ns as u64
        } else {
            0
        }
    }
}

impl Iterator for CameraClock {
    type Item = CaptureEvent;

    fn next(&mut self) -> Option<CaptureEvent> {
        let index = self.next_index;
        self.next_index = self.next_index.checked_add(1)?;
        let p = &self.params;
        let period = 1.0 / p.fps;
        // Nombre de tirages constant par créneau : changer un taux ne décale pas les autres aléas.
        let (z, _) = gaussian_pair(&mut self.rng);
        let lost = self.ge.step(&p.loss, &mut self.rng);
        let u_dup = uniform01(&mut self.rng);
        let jitter = (z * p.jitter_s).clamp(-0.45 * period, 0.45 * period);
        let t_start_s = p.phase_s + index as f64 * period + jitter;
        let kind = if lost {
            CaptureKind::Dropped
        } else if index > 0 && u_dup < p.duplicate_prob {
            CaptureKind::Duplicate
        } else {
            CaptureKind::Captured
        };
        Some(CaptureEvent {
            index,
            t_start_s,
            timestamp_ns: self.timestamp_ns(t_start_s),
            kind,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regular_clock_and_timestamps() {
        let p = ClockParams {
            fps: 29.97,
            phase_s: 0.0123,
            clock_offset_s: 5000.0,
            ..ClockParams::ideal()
        };
        let mut c = CameraClock::new(p, 1).unwrap();
        let e0 = c.next().unwrap();
        let e1 = c.next().unwrap();
        assert!((e1.t_start_s - e0.t_start_s - 1.0 / 29.97).abs() < 1e-12);
        assert_eq!(e0.timestamp_ns, 5_000_012_300_000);
        assert_eq!(e0.kind, CaptureKind::Captured);
    }

    #[test]
    fn jitter_keeps_order() {
        let p = ClockParams {
            jitter_s: 0.01,
            ..ClockParams::ideal()
        };
        let c = CameraClock::new(p, 3).unwrap();
        let ev: Vec<_> = c.take(5000).collect();
        for w in ev.windows(2) {
            assert!(w[1].t_start_s > w[0].t_start_s);
            assert!(w[1].timestamp_ns > w[0].timestamp_ns);
        }
    }
}
