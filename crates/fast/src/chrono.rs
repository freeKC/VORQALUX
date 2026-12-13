//! Chronomètre privé des durées de diagnostic du front et du décodeur (champs `*_ms` des comptes
//! rendus : [`crate::front::FrameOutput`], [`crate::ff1::Ff1FrameOutput`],
//! [`crate::ff1::StateReport`], [`crate::ff1::BootstrapInfo`]).
//!
//! Étape MIG-9d (`docs/product/SDK_ARCHITECTURE.md` § 17, règle DEP-3) : seule la feature
//! `timing` (active par défaut) lit l'horloge système ; sans elle, aucune lecture d'horloge et
//! toutes les durées valent zéro. Aucune décision du front ni du décodeur hors ligne ne dépend de
//! ces durées : elles ne sont que rapportées (le pipeline temps réel, feature `threads`, mesure
//! ses propres durées).

use std::time::Instant;

/// Instant de départ d'une mesure (horloge monotone sous `timing`).
#[cfg(feature = "timing")]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Chrono(Instant);

/// Instant de départ d'une mesure : sans la feature `timing`, aucune horloge, durées nulles.
#[cfg(not(feature = "timing"))]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Chrono;

#[cfg(feature = "timing")]
impl Chrono {
    /// Départ maintenant.
    pub(crate) fn start() -> Chrono {
        Chrono(Instant::now())
    }

    /// Départ à un instant fourni par l'appelant.
    pub(crate) fn at(t: Instant) -> Chrono {
        Chrono(t)
    }

    /// Millisecondes écoulées depuis le départ.
    pub(crate) fn elapsed_ms(&self) -> f64 {
        self.0.elapsed().as_secs_f64() * 1e3
    }

    /// Millisecondes de `earlier` à `self`.
    pub(crate) fn ms_since(&self, earlier: &Chrono) -> f64 {
        (self.0 - earlier.0).as_secs_f64() * 1e3
    }
}

#[cfg(not(feature = "timing"))]
impl Chrono {
    /// Départ (aucune lecture d'horloge).
    pub(crate) fn start() -> Chrono {
        Chrono
    }

    /// Départ à un instant fourni par l'appelant (ignoré).
    pub(crate) fn at(_t: Instant) -> Chrono {
        Chrono
    }

    /// Durée nulle.
    pub(crate) fn elapsed_ms(&self) -> f64 {
        0.0
    }

    /// Durée nulle.
    pub(crate) fn ms_since(&self, _earlier: &Chrono) -> f64 {
        0.0
    }
}
