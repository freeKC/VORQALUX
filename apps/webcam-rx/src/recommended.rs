//! Réglages de capture recommandés pour une webcam : seul endroit où ils sont écrits.
//!
//! Employés par le parcours simple de l'écran Recevoir de l'application de bureau (toujours) et
//! par le choix « Réglages recommandés pour webcam » de ses outils experts (sur demande) ; la
//! ligne de commande `vq-webcam-rx` garde ses défauts (aucune commande de la caméra changée).
//!
//! Origine : séance physique du 2026-12-13, téléphone vers la webcam intégrée d'un portable
//! (`research/reports/SEANCE_webcam_2026-12-13.md`). Avec ces trois réglages côté récepteur, le débit
//! est passé d'environ 1 Kio/s (étape 1 : 1280 × 720, pose automatique) à 36,7 Kio/s utiles
//! (étape 5 : 1920 × 1080, pose -7, gain 128), sans aucun changement du format optique. Une
//! seule webcam, une seule séance : valeurs de départ, à revoir avec d'autres caméras.

use crate::args::{CaptureRequest, Ctl};
use crate::mode::ModeRequest;

/// Taille demandée d'abord (séance, étapes 2 à 5 : en 1080p, c8:0 lu sur environ 98 % des
/// états émis après l'attache, contre 41 % des états robustes en 720p à l'étape 1).
pub const SIZE: (u32, u32) = (1920, 1080);

/// Taille de repli si la caméra n'annonce pas [`SIZE`] à [`FPS`] (ancien défaut de l'écran
/// Recevoir) ; sinon, le choix automatique (plus grand mode d'au moins 24,5 i/s).
pub const FALLBACK_SIZE: (u32, u32) = (1280, 720);

/// Cadence demandée (images par seconde) pour [`SIZE`] et [`FALLBACK_SIZE`] : celle de la
/// séance, qui couvre les 20 états par seconde de l'émetteur.
pub const FPS: f64 = 30.0;

/// Pose manuelle visée, en log2 secondes : -7, soit 7,8 ms (séance, étape 2 : la pose
/// automatique, trop longue, mêlait deux états successifs de 50 ms).
pub const EXPOSURE_LOG2: i32 = -7;

/// Pose la plus longue acceptée si le pilote n'admet pas [`EXPOSURE_LOG2`] : -6, soit 15,6 ms,
/// encore nettement sous la durée d'un état (50 ms). Si aucune valeur admise n'est à ce niveau
/// ou en dessous, la pose est laissée telle que le pilote la donne.
pub const EXPOSURE_AT_MOST_LOG2: i32 = -6;

/// Commande de pose recommandée : [`EXPOSURE_LOG2`], sinon la valeur admise la plus proche
/// parmi celles qui ne dépassent pas [`EXPOSURE_AT_MOST_LOG2`] (à égale distance, la plus
/// longue, qui donne plus de lumière).
pub const EXPOSURE: Ctl = Ctl::ManualNear {
    target: EXPOSURE_LOG2,
    at_most: EXPOSURE_AT_MOST_LOG2,
};

/// Commande de gain recommandée : le maximum de la plage du pilote (séance, étape 5 : gain 128,
/// maximum de cette webcam ; luminance moyenne 53,5 contre 25 au gain par défaut, image
/// nettement plus lisible, débit de 20,6 à 36,7 Kio/s utiles avec un programme adapté).
pub const GAIN: Ctl = Ctl::ManualMax;

/// Demande de mode et suite de replis : [`SIZE`] à [`FPS`], sinon [`FALLBACK_SIZE`] à [`FPS`],
/// sinon le choix automatique.
pub fn mode_requests() -> (ModeRequest, Vec<ModeRequest>) {
    let at = |size| ModeRequest {
        size: Some(size),
        fps: Some(FPS),
        format: None,
    };
    (at(SIZE), vec![at(FALLBACK_SIZE), ModeRequest::default()])
}

/// Applique les réglages recommandés à `c` : mode et replis, pose et gain ; la caméra, la mise
/// au point, les tampons et les horodatages ne changent pas.
pub fn apply(c: &mut CaptureRequest) {
    (c.mode, c.mode_fallbacks) = mode_requests();
    c.exposure = EXPOSURE;
    c.gain = GAIN;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recommended_settings_are_those_of_the_session() {
        let mut c = CaptureRequest::default();
        apply(&mut c);
        assert_eq!(c.mode.size, Some((1920, 1080)));
        assert_eq!(c.mode.fps, Some(30.0));
        assert_eq!(c.mode_fallbacks.len(), 2);
        assert_eq!(c.mode_fallbacks[0].size, Some((1280, 720)));
        assert_eq!(c.mode_fallbacks[0].fps, Some(30.0));
        assert_eq!(c.mode_fallbacks[1].label(), "automatique");
        assert_eq!(
            c.exposure,
            Ctl::ManualNear {
                target: -7,
                at_most: -6
            }
        );
        assert_eq!(c.gain, Ctl::ManualMax);
        assert_eq!(c.focus, Ctl::Unchanged, "mise au point non touchée");
    }
}
