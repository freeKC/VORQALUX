//! Réalisation ABSENTE de la caméra ([`crate::camera`], qui en fixe le contrat) : tout système autre
//! que Windows, en attendant la sienne. Chaque fonction refuse clairement ; seul le rejeu d'un jeu
//! enregistré fonctionne. Compilée sur tout système.

use std::sync::atomic::AtomicBool;

use crate::args::{CameraSel, CaptureRequest};
use crate::mode::NativeMode;
use crate::source::FrameSource;

/// Réponse de la capture.
pub const NO_CAPTURE: &str = "capture non disponible sur cette plateforme (Windows seulement) ; \
                              --sim DOSSIER rejoue un jeu vqlab-capture-1";

pub fn camera_names() -> Result<Vec<String>, String> {
    Err(NO_CAPTURE.into())
}

pub fn camera_modes(_sel: &CameraSel) -> Result<Vec<NativeMode>, String> {
    Err(NO_CAPTURE.into())
}

pub fn list(_only: Option<&CameraSel>) -> Result<serde_json::Value, String> {
    Err(NO_CAPTURE.into())
}

pub fn open(_req: &CaptureRequest) -> Result<Box<dyn FrameSource>, String> {
    Err(NO_CAPTURE.into())
}

/// L'interruption garde l'effet du système : le processus s'arrête, sans arrêt propre.
pub fn install_ctrl_c(_stop: &'static AtomicBool) -> Result<(), String> {
    Err("arrêt propre par Ctrl+C non disponible sur ce système".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_request_is_refused_with_the_reason() {
        static STOP: AtomicBool = AtomicBool::new(false);
        let sel = CameraSel::default();
        assert_eq!(camera_names().unwrap_err(), NO_CAPTURE);
        assert_eq!(camera_modes(&sel).unwrap_err(), NO_CAPTURE);
        assert_eq!(list(Some(&sel)).unwrap_err(), NO_CAPTURE);
        assert_eq!(
            open(&CaptureRequest::default()).err().as_deref(),
            Some(NO_CAPTURE)
        );
        assert!(install_ctrl_c(&STOP).is_err());
        assert!(NO_CAPTURE.contains("non disponible"));
    }
}
