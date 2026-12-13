//! Chronomètre privé des durées de diagnostic du démodulateur ([`crate::demod::StageTimings`]).
//!
//! Étape MIG-9d (`docs/product/SDK_ARCHITECTURE.md` § 17, règle DEP-3) : seule la feature
//! `timing` (active par défaut) lit l'horloge système ; sans elle, aucune lecture d'horloge et
//! toutes les durées valent zéro. Aucune décision du démodulateur ne dépend de ces durées : elles
//! ne sont que rapportées.

use std::time::Duration;

/// Instant de départ d'une mesure (horloge monotone sous `timing`).
#[cfg(feature = "timing")]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Chrono(std::time::Instant);

/// Instant de départ d'une mesure : sans la feature `timing`, aucune horloge, durées nulles.
#[cfg(not(feature = "timing"))]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Chrono;

#[cfg(feature = "timing")]
impl Chrono {
    /// Départ maintenant.
    pub(crate) fn start() -> Chrono {
        Chrono(std::time::Instant::now())
    }

    /// Durée écoulée depuis le départ.
    pub(crate) fn elapsed(&self) -> Duration {
        self.0.elapsed()
    }
}

#[cfg(not(feature = "timing"))]
impl Chrono {
    /// Départ (aucune lecture d'horloge).
    pub(crate) fn start() -> Chrono {
        Chrono
    }

    /// Durée nulle.
    pub(crate) fn elapsed(&self) -> Duration {
        Duration::ZERO
    }
}
