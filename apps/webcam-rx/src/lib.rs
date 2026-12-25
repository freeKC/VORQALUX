//! Bibliothèque du récepteur VORQALUX par webcam (Windows, Media Foundation), EXPÉRIMENTAL.
//!
//! Capture par la caméra du système, derrière une frontière unique ([`camera`] : Media Foundation
//! sous Windows, module `mf` ; V4L2 sous Linux 64 bits, modules `v4l2` et `linux`, écrite et jamais
//! essayée sur une vraie webcam, non livrée ; refus clair ailleurs), ou source simulée qui rejoue un
//! jeu `vqlab-capture-1` par la même interface (module `sim`) ; `mf` et `linux` sont les seuls
//! modules à code non sûr, chacun sur son système ;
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
pub mod camera;
pub mod camera_absent;
pub mod console;
// Commandes de la caméra (réglage et remise en état) : employées par la capture, éprouvées par les
// tests sur toute plateforme.
pub mod controls;
#[cfg(test)]
#[path = "../../../crates/testsupport/garde_systeme.rs"]
mod garde_systeme;
#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
pub mod linux;
// Images MJPEG : contrôle éprouvé par les tests sur toute plateforme ; décodage sous Linux seulement.
pub mod mjpeg;
#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
pub mod mjpeg_linux;
// Conversion de luminance et choix du mode : employés par la capture, éprouvés par les tests sur
// toute plateforme.
pub mod luma;
#[cfg(windows)]
pub mod mf;
pub mod mode;
pub mod preview;
pub mod recommended;
pub mod record;
pub mod rx;
pub mod sim;
pub mod source;
pub mod timing;
// Capture V4L2, partie portable : employée sous Linux, éprouvée par les tests sur toute plateforme
// contre un faux pilote.
pub mod v4l2;

use source::FrameSource;

/// Ouvre la source demandée : jeu rejoué (`--sim`) ou caméra ([`camera::open`]). La caméra est
/// activée ici et fermée quand la source est détruite.
pub fn open_source(a: &args::Args) -> Result<Box<dyn FrameSource>, String> {
    if let Some(d) = &a.sim {
        return Ok(Box::new(sim::SimSource::open(d, a.sim_speed)?));
    }
    camera::open(&a.capture)
}
