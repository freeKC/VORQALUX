//! Bibliothèque du récepteur VORQALUX par webcam (Windows, Media Foundation), EXPÉRIMENTAL.
//!
//! Capture Media Foundation (module `mf`, seul module à code non sûr, Windows seulement), ou
//! source simulée qui rejoue un jeu `vqlab-capture-1` par la même interface (module `sim`) ;
//! réception par la session rapide native de la façade `vorqalux-rx` (module `rx`), la même que
//! celle du téléphone. Aucun canal retour, aucun accès réseau.
//!
//! Deux clients, un seul chemin : le binaire `vq-webcam-rx` (ligne de commande, `src/main.rs`)
//! et l'écran Recevoir de l'application de bureau (`apps/desktop`), qui construit les mêmes
//! [`args::Args`], ouvre la source par [`open_source`] et reçoit par [`rx::run_with`] (le
//! binaire passe par [`rx::run`], qui imprime sur la console). L'écran ajoute deux points
//! facultatifs portés par son destinataire des messages ([`rx::Report`]), absents pour la
//! console : l'aperçu de la caméra pour viser ([`preview`], en mémoire seulement) et l'accord
//! de l'utilisateur au fichier annoncé ([`rx::Report::take_confirm`]).

pub mod args;
// Commandes de la caméra (réglage et remise en état) : employées par la capture (Windows),
// éprouvées par les tests sur toute plateforme.
#[cfg_attr(not(windows), allow(dead_code))]
pub mod controls;
// Conversion de luminance et choix du mode : employés par la capture (Windows), éprouvés par
// les tests sur toute plateforme.
#[cfg_attr(not(windows), allow(dead_code))]
pub mod luma;
#[cfg(windows)]
pub mod mf;
#[cfg_attr(not(windows), allow(dead_code))]
pub mod mode;
pub mod preview;
pub mod recommended;
pub mod record;
pub mod rx;
pub mod sim;
pub mod source;
pub mod timing;

use source::FrameSource;

/// Message hors Windows.
#[cfg(not(windows))]
pub const NO_CAPTURE: &str = "capture non disponible sur cette plateforme (Windows seulement) ; \
                              --sim DOSSIER rejoue un jeu vqlab-capture-1";

/// Ouvre la source demandée : jeu rejoué (`--sim`) ou caméra (Media Foundation). La caméra est
/// activée ici et fermée quand la source est détruite.
pub fn open_source(a: &args::Args) -> Result<Box<dyn FrameSource>, String> {
    if let Some(d) = &a.sim {
        return Ok(Box::new(sim::SimSource::open(d, a.sim_speed)?));
    }
    #[cfg(windows)]
    {
        Ok(Box::new(mf::WebcamSource::open(&a.capture)?))
    }
    #[cfg(not(windows))]
    {
        Err(NO_CAPTURE.into())
    }
}
