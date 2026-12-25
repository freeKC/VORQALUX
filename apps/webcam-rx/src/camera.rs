//! Frontière unique entre le récepteur et la caméra du système (IND-I2-15, IND-I2-16). Cinq
//! fonctions, une réalisation choisie à la compilation : `mf` (Windows, Media Foundation), `linux`
//! (Linux 64 bits, V4L2, jamais essayée sur une vraie webcam), sinon [`crate::camera_absent`], qui
//! refuse clairement. Les signatures ci-dessous sont le contrat d'une réalisation à venir
//! (AVFoundation sous macOS) : elle fournit les mêmes cinq fonctions et remplace la réalisation
//! absente dans ce seul fichier.
//!
//! Règles communes à toute réalisation :
//! * **Rang.** L'ordre de [`names`] est celui de `CameraSel::Index` ; il est le même pour les cinq
//!   fonctions tant qu'aucune caméra n'est branchée ni retirée.
//! * **Activation.** [`names`] n'active aucune caméra (aucun voyant ne s'allume). [`modes`] et
//!   [`list`] l'activent le temps de lire ce qu'elle annonce, sans image, puis la referment. V4L2 ne
//!   connaît pas l'activation : lire un nom y ouvre le périphérique, sans démarrer de flux.
//! * **Confidentialité.** Seul le nom lisible de la caméra sort ; jamais son chemin, son lien
//!   symbolique ni son numéro de série.
//! * **Fils.** Chaque fonction peut être appelée de n'importe quel fil. La source rendue par
//!   [`open`] reste sur le fil qui l'a ouverte ; elle n'est pas `Send`.
//! * **Images.** La source livre la luminance compacte ([`FrameSource::next_frame`]), l'horodatage du
//!   pilote en nanosecondes et les pertes que le système signale. Elle regarde `stop` avant chaque
//!   image ; une réalisation nouvelle borne de plus son attente, pour s'arrêter même quand la caméra
//!   ne livre plus rien (celle de Windows attend l'image suivante : lecture synchrone).
//! * **Commandes** (pose, mise au point, gain). Une réalisation implémente
//!   [`crate::controls::CameraControls`] et confie les réglages à
//!   [`crate::controls::ControlGuard`], qui remet chaque commande changée dans son état d'avant, même
//!   pendant une panique. L'état lu et remis est TOUJOURS dans l'unité du pilote. Les demandes de
//!   pose ([`crate::args::Ctl`], [`crate::recommended`]) sont en log2 secondes, l'unité du pilote
//!   sous Windows : une réalisation dont le pilote compte autrement (V4L2 : pas de 100 µs) convertit la
//!   DEMANDE ([`crate::controls::CameraControls::request`]), jamais l'état lu, qui ne tomberait pas
//!   juste et serait mal rétabli ; elle publie l'état sous une clé qui dit son unité
//!   ([`crate::controls::CameraControls::key`]) et, si « automatique ou manuel » ne suffit pas à le
//!   décrire, le garde et le remet elle-même ([`crate::controls::CameraControls::restore`]).
//! * **À trancher avant d'écrire une réalisation**, sans quoi ces règles ne suffisent pas. macOS
//!   (IND-I2-47) : [`open`] est synchrone et rien ne dit qui demande l'autorisation de la caméra, sur
//!   quel fil on l'attend, ni si l'attente s'arrête sur demande.
//! * **Erreurs.** Un texte lisible en français. Une liste de caméras vide n'est pas une erreur ;
//!   l'ouverture d'une caméra absente en est une. Un refus de réglage n'en est jamais une.

use std::sync::atomic::AtomicBool;

use crate::args::{CameraSel, CaptureRequest};
use crate::mode::NativeMode;
use crate::source::FrameSource;

#[cfg(not(any(windows, all(target_os = "linux", target_pointer_width = "64"))))]
use crate::camera_absent as current;
#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
use crate::linux as current;
#[cfg(windows)]
use crate::mf as current;

/// Sous-types que la ligne de commande peut exiger (`--format`), selon ce que la capture reconnaît.
#[cfg(not(all(target_os = "linux", target_pointer_width = "64")))]
pub const FORMATS: &[&str] = &["nv12", "yuy2", "mjpg"];
/// Sous-types que la ligne de commande peut exiger (`--format`), selon ce que la capture reconnaît.
#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
pub const FORMATS: &[&str] = &["nv12", "yuy2", "grey", "mjpg"];

/// Complément de l'aide de la ligne de commande, propre à ce système.
#[cfg(not(all(target_os = "linux", target_pointer_width = "64")))]
pub const HELP_NOTE: &str = "";
/// Complément de l'aide de la ligne de commande, propre à ce système.
#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
pub const HELP_NOTE: &str = "
SOUS LINUX (V4L2, NON LIVRÉ, jamais essayé sur une vraie webcam) :
  --format nv12|yuy2|grey|mjpg
                          formats lus (MJPG : décodé par l'application, luminance seule)
  --max-buffers N         tampons partagés avec le pilote (défaut 4)
  --exposure auto|LOG2    arrondie au pas de 100 µs du pilote
  arrêt propre aussi à la fermeture du terminal et à la demande de fin (SIGTERM)
";

/// Noms lisibles des caméras, dans l'ordre de l'énumération, SANS en activer aucune.
pub fn names() -> Result<Vec<String>, String> {
    current::camera_names()
}

/// Modes annoncés par la caméra `sel`, activée le temps de les lire.
pub fn modes(sel: &CameraSel) -> Result<Vec<NativeMode>, String> {
    current::camera_modes(sel)
}

/// Vrai si la capture de ce système sait lire ce mode annoncé par [`modes`] : les autres sont à
/// montrer sans les proposer, [`open`] les refuse.
pub fn readable(m: &NativeMode) -> bool {
    #[cfg(all(target_os = "linux", target_pointer_width = "64"))]
    {
        crate::v4l2::readable(m)
    }
    #[cfg(not(all(target_os = "linux", target_pointer_width = "64")))]
    {
        m.subtype_rank().is_some()
    }
}

/// `--list` : imprime les caméras, leurs modes et leurs commandes, et rend le même relevé en JSON.
/// `only` : seule cette caméra est activée, les autres sont nommées.
pub fn list(only: Option<&CameraSel>) -> Result<serde_json::Value, String> {
    current::list(only)
}

/// Ouvre la caméra demandée : mode choisi parmi ceux qu'elle annonce
/// ([`crate::mode::choose_with_fallbacks`]), commandes réglées. Elle est refermée et remise en état
/// quand la source est détruite.
pub fn open(req: &CaptureRequest) -> Result<Box<dyn FrameSource>, String> {
    current::open(req)
}

/// Branche l'interruption du clavier (Ctrl+C) sur `stop` : la première demande l'arrêt propre, qui
/// remet la caméra en état ; la seconde arrête aussitôt. Sous Linux, la fermeture
/// du terminal et la demande de fin du système demandent aussi l'arrêt propre. Sous Windows, ce que
/// donne la fermeture de la console n'a pas été vérifié (IND-I2-51).
pub fn install_ctrl_c(stop: &'static AtomicBool) -> Result<(), String> {
    current::install_ctrl_c(stop)
}

/// Contrat d'une réalisation : les cinq fonctions existent avec exactement ces types.
macro_rules! contract {
    ($($realisation:tt)+) => {
        const _: () = {
            use $($realisation)+ as s;
            let _: fn() -> Result<Vec<String>, String> = s::camera_names;
            let _: fn(&CameraSel) -> Result<Vec<NativeMode>, String> = s::camera_modes;
            let _: fn(Option<&CameraSel>) -> Result<serde_json::Value, String> = s::list;
            let _: fn(&CaptureRequest) -> Result<Box<dyn FrameSource>, String> = s::open;
            let _: fn(&'static AtomicBool) -> Result<(), String> = s::install_ctrl_c;
        };
    };
}

// La réalisation absente est compilée sur tout système : le contrat est contrôlé des deux côtés.
#[cfg(windows)]
contract!(crate::mf);
#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
contract!(crate::linux);
contract!(crate::camera_absent);

#[cfg(test)]
mod tests {
    /// Hors des modules d'essai, le choix du système ne se fait que dans la frontière (garde commune,
    /// `crates/testsupport/garde_systeme.rs`). Les exceptions sont écrites en entier. Le verrou du
    /// magasin entre deux processus (`rx.rs`) garde le sien : ce n'est pas la caméra.
    #[test]
    fn system_choices_stay_behind_the_frontier() {
        use crate::garde_systeme::{constats, controler_la_garde, sources};
        controler_la_garde();
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        const LINUX: &str = "cfg(all(target_os=\"linux\",target_pointer_width=\"64\"))";
        let mut files = 0;
        for f in sources(&src) {
            files += 1;
            let found = constats(
                &f.code,
                &["mf", "linux", "v4l2", "mjpeg_linux", "camera_absent"],
            );
            let expected: &[&str] = match f.nom.as_str() {
                "mf.rs" | "linux.rs" => continue,
                "camera.rs" | "camera_absent.rs" => {
                    assert!(!found.iter().any(|m| m.starts_with("unsafe")), "{}", f.nom);
                    continue;
                }
                "lib.rs" => &[
                    "camera_absent",
                    LINUX,
                    "linux",
                    LINUX,
                    "mjpeg_linux",
                    "cfg(windows)",
                    "mf",
                    "v4l2",
                ],
                "rx.rs" => &[
                    LINUX,
                    "linux",
                    "cfg(not(all(target_os=\"linux\",target_pointer_width=\"64\")))",
                    "cfg(windows)",
                    "os",
                    "windows",
                    LINUX,
                    "linux",
                    "cfg(not(any(windows,all(target_os=\"linux\",target_pointer_width=\"64\"))))",
                ],
                _ => &[],
            };
            assert_eq!(found, expected, "{}", f.nom);
        }
        assert!(files > 10, "{files}");
    }
}
