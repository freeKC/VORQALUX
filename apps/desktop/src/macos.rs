//! Réalisation macOS de la frontière avec le système ([`crate::system`], qui en fixe le contrat)
//! (IND-I2-46). Faits ici, par des commandes du système ou des bibliothèques déjà tirées par rfd et
//! wgpu :
//!
//! * écran maintenu allumé pendant une émission : activité de `NSProcessInfo` ([`KeepAwake`]) ;
//! * presse-papiers : `NSPasteboard`, relu après l'écriture ([`set_clipboard_text`]) ;
//! * lien et dossier à ouvrir : programme `/usr/bin/open`, sans interpréteur de commandes, dont le
//!   code de retour est lu ([`open_web_address`], [`open_folder`]) ;
//! * identifiant d'écran distinct pour deux écrans du même modèle ([`monitor_id`]).
//!
//! Le reste vient de [`crate::system_absent`] : équivalent portable exact, ou refus « pas encore
//! disponible sous macOS » (capture d'écran). Le code non sûr se réduit à la fin de l'activité
//! ([`KeepAwake`]) ; l'essai `unsafe_isolated_and_no_network_api` en tient le compte.

use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Stdio};

use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2_app_kit::NSPasteboard;
use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};
use winit::monitor::MonitorHandle;
use winit::platform::macos::MonitorHandleExtMacOS;

use crate::system::shell_open_request;

pub use crate::system_absent::{
    attach_parent_console, capture_screen_bgra, clock_frequency_hz, display_paths, now_ns,
    open_without_writers, process_cpu_time, raise_current_thread_priority, vrr_user_setting,
    window_id, windowing_ready, with_taskbar_icon, CLOCK_LABEL, FAMILY, GRAPHICS,
};

/// [`KeepAwake`] est réalisée ici.
pub const KEEPS_SCREEN_ON: bool = true;

/// Raison de l'activité, lisible par `pmset -g assertions`.
const AWAKE_REASON: &str = "VORQALUX : émission à l'écran";

/// Écran maintenu allumé, et application non ralentie par le système, tant que la garde vit. Le
/// système y met fin de lui-même si le processus s'arrête.
pub struct KeepAwake {
    activity: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}

impl KeepAwake {
    pub fn new() -> KeepAwake {
        KeepAwake {
            activity: NSProcessInfo::processInfo().beginActivityWithOptions_reason(
                NSActivityOptions::UserInitiated | NSActivityOptions::IdleDisplaySleepDisabled,
                &NSString::from_str(AWAKE_REASON),
            ),
        }
    }

    /// Toujours vrai : l'activité a été demandée, et cette API ne rend jamais de refus. Ce n'est PAS
    /// un contrôle : rien n'est relu du système pour cette émission. L'essai de ce module prouve
    /// seulement, par `pmset`, que la demande agit sur la machine où il tourne.
    pub fn is_active(&self) -> bool {
        true
    }
}

impl Drop for KeepAwake {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY : l'objet est celui que `beginActivityWithOptions:reason:` a rendu, terminé une fois.
        unsafe { NSProcessInfo::processInfo().endActivity(&self.activity) }
    }
}

/// Met `text` dans le presse-papiers général. À n'appeler que dans le gestionnaire d'un geste
/// (`crate::received`).
// Jamais appelée par une construction d'essai (`received::SystemGestures`).
#[cfg_attr(test, allow(dead_code))]
pub fn set_clipboard_text(_owner: Option<isize>, text: &str) -> Result<(), String> {
    write_text(&NSPasteboard::generalPasteboard(), text)
}

/// Remplace le contenu de `board` par `text`. `Ok` seulement si le texte entier y est relu. Un texte
/// qui contient U+0000 est refusé sans toucher à `board` (même règle que sous Windows, ADR 0019) :
/// macOS le prendrait entier, mais l'application où il serait collé pourrait le couper là.
fn write_text(board: &NSPasteboard, text: &str) -> Result<(), String> {
    if text.contains('\0') {
        return Err("presse-papiers : texte qui contient U+0000".into());
    }
    // Valeur documentée de `NSPasteboardTypeString`.
    let kind = NSString::from_str("public.utf8-plain-text");
    let text = NSString::from_str(text);
    board.clearContents();
    if board.setString_forType(&text, &kind) && board.stringForType(&kind).as_ref() == Some(&text) {
        Ok(())
    } else {
        Err("presse-papiers : refusé par macOS".into())
    }
}

/// Essais seulement (`crate::received`) : ce que [`set_clipboard_text`] laisserait dans le
/// presse-papiers, par la même écriture, sur un presse-papiers privé.
#[cfg(test)]
pub fn copied_to_a_private_board(text: &str) -> Option<String> {
    let board = NSPasteboard::pasteboardWithUniqueName();
    let done = write_text(&board, text);
    let read = board.stringForType(&NSString::from_str("public.utf8-plain-text"));
    board.clearContents();
    done.ok().and(read).map(|s| s.to_string())
}

/// Ouvre `url` dans le navigateur par défaut. La demande vient de [`shell_open_request`] : toute
/// chaîne qui ne passe pas [`crate::system::launchable_web_address`] est refusée sans rien lancer.
/// À n'appeler que dans le gestionnaire du geste « Ouvrir le lien » (`crate::received`).
// Jamais appelée par une construction d'essai (`received::SystemGestures`).
#[cfg_attr(test, allow(dead_code))]
pub fn open_web_address(url: &str) -> Result<(), String> {
    run(web_command(url).ok_or("adresse refusée par la garde de l'application")?)
}

/// Ouvre `dir` dans le Finder.
pub fn open_folder(dir: &Path) -> Result<(), String> {
    run(folder_command(dir)?)
}

/// `open ADRESSE` : l'adresse, qui commence par `http`, est le seul argument.
fn web_command(url: &str) -> Option<Command> {
    shell_open_request(url).map(|r| open_command([r.file]))
}

/// `open -a Finder DOSSIER` : chemin absolu, donc jamais pris pour une option. Ce que fait le Finder
/// d'un dossier dont le nom finit par `.app` n'est pas établi (à essayer en séance, IND-I2-46).
fn folder_command(dir: &Path) -> Result<Command, String> {
    let dir = std::path::absolute(dir).map_err(|e| format!("dossier : {e}"))?;
    Ok(open_command([
        OsStr::new("-a"),
        OsStr::new("Finder"),
        dir.as_os_str(),
    ]))
}

fn open_command<A: AsRef<OsStr>>(args: impl IntoIterator<Item = A>) -> Command {
    let mut c = Command::new("/usr/bin/open");
    c.args(args).stdin(Stdio::null());
    c
}

/// Lance `open` et attend sa réponse : il rend la main dès que le système a pris la demande, et un
/// code non nul s'il la refuse (dossier absent, aucun navigateur).
fn run(mut command: Command) -> Result<(), String> {
    let out = command.output().map_err(|e| format!("open : {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    Err(format!(
        "open ({}) : {}",
        out.status,
        String::from_utf8_lossy(&out.stderr).trim()
    ))
}

/// Nom que winit donne à l'écran (son numéro de modèle), puis son numéro pour le système : deux
/// écrans du même modèle restent distincts.
pub fn monitor_id(m: &MonitorHandle) -> String {
    let name = m.name().unwrap_or_default();
    format!("{name} [{}]", m.native_id())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lignes de `pmset -g assertions` qui nomment ce processus, quelle que soit leur raison.
    fn assertions() -> Vec<String> {
        let out = Command::new("/usr/bin/pmset")
            .args(["-g", "assertions"])
            .output()
            .unwrap();
        assert!(out.status.success());
        let pid = format!("pid {}(", std::process::id());
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|l| l.contains(&pid))
            .map(str::to_string)
            .collect()
    }

    /// Le système tient vraiment l'écran allumé pendant la garde, et plus après.
    #[test]
    fn keep_awake_is_seen_by_the_system_and_released() {
        const DISPLAY: &str = "PreventUserIdleDisplaySleep";
        let held = |l: &[String]| l.iter().any(|l| l.contains(DISPLAY));
        assert!(!held(&assertions()), "{:?}", assertions());
        let k = KeepAwake::new();
        assert!(k.is_active());
        let during = assertions();
        assert!(held(&during), "{during:?}");
        drop(k);
        let after = assertions();
        assert!(!held(&after), "{after:?}");
    }

    /// Presse-papiers PRIVÉ, au nom unique : celui de l'utilisateur n'est jamais touché.
    #[test]
    fn a_private_pasteboard_holds_the_whole_text() {
        let board = NSPasteboard::pasteboardWithUniqueName();
        for t in ["a", "Bonjour,\r\nà demain 😀\n", "a\u{202E}b\u{FFFD}", ""] {
            assert_eq!(write_text(&board, t), Ok(()), "{t:?}");
            let read = board.stringForType(&NSString::from_str("public.utf8-plain-text"));
            assert_eq!(read.unwrap().to_string(), t);
        }
        // U+0000 : refusé avant d'effacer, le contenu précédent reste intact.
        assert_eq!(write_text(&board, "précédent"), Ok(()));
        for t in ["\0", "debut\0fin", "fin\0", "\0debut"] {
            assert!(write_text(&board, t).is_err(), "{t:?}");
            let read = board.stringForType(&NSString::from_str("public.utf8-plain-text"));
            assert_eq!(read.unwrap().to_string(), "précédent", "{t:?}");
        }
        // Le texte d'essai est effacé ; le presse-papiers privé, vide, n'est pas libéré.
        board.clearContents();
    }

    /// Commandes construites, JAMAIS lancées : rien ne s'ouvre pendant un essai.
    #[test]
    fn open_commands_are_exact_and_never_go_through_a_shell() {
        let args = |c: &Command| -> Vec<String> {
            assert_eq!(c.get_program(), "/usr/bin/open");
            c.get_args()
                .map(|a| a.to_string_lossy().into_owned())
                .collect()
        };
        let url = "https://example.com/a?b=c&d=$(id)";
        assert_eq!(args(&web_command(url).unwrap()), [url]);
        for bad in ["-a", "file:///etc/hosts", "https://a/ b", "/Applications"] {
            assert!(web_command(bad).is_none(), "{bad}");
        }
        let c = folder_command(Path::new("/Users/essai/un dossier")).unwrap();
        assert_eq!(args(&c), ["-a", "Finder", "/Users/essai/un dossier"]);
        // Un nom relatif, même en forme d'option, devient un chemin absolu.
        let c = folder_command(Path::new("-R")).unwrap();
        assert!(args(&c)[2].starts_with('/') && args(&c)[2].ends_with("/-R"));
    }

    /// Un refus de `open` se voit. Programmes sans effet à sa place.
    #[test]
    fn a_failed_command_is_an_error() {
        assert_eq!(run(Command::new("/usr/bin/true")), Ok(()));
        assert!(run(Command::new("/usr/bin/false")).is_err());
        assert!(run(Command::new("/n_existe/pas")).is_err());
    }
}
