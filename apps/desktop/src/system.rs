//! Frontière unique entre l'application et le système d'exploitation (IND-I2-15, IND-I2-16).
//!
//! Tout ce que l'application demande au système hors de winit, wgpu et rfd passe par ce module :
//! écran maintenu allumé, horloge des journaux, priorité des fils, inventaire précis des écrans,
//! capture de l'écran, presse-papiers, navigateur, dossiers à ouvrir, moteur graphique. Il choisit
//! UNE réalisation à la compilation :
//!
//! * `win32.rs` (Windows) : seule réalisation complète ;
//! * `macos.rs` (macOS, IND-I2-46) : écran maintenu allumé, presse-papiers, lien et dossier à ouvrir ;
//!   le reste vient de `system_absent.rs`. Avec `win32.rs`, seul fichier où `unsafe` est admis ;
//! * `linux_desktop.rs` (Linux, IND-I2-44) : mêmes services par les outils du système, s'ils sont
//!   présents, et l'arrêt propre à sa demande ; le reste vient de `system_absent.rs` ;
//! * `system_absent.rs` (tout autre système) : compile et refuse avec un texte clair
//!   ([`unavailable`]), sans rien simuler.
//!
//! Le contrat commun (noms, types, règles) est fixé ici par la macro `contract!`, contrôlée à la
//! compilation sur la réalisation choisie et, dans les essais, sur la réalisation absente aussi.
//! Hors de ce module et de ses réalisations, aucun choix de système, sauf dans `main.rs` (sous-système
//! de l'exécutable et déclaration des modules) : garde textuelle, essai
//! `system_choices_stay_behind_the_frontier`.
//! Les dossiers de l'utilisateur sont dans [`crate::folders`] (règles pures, essayées pour les trois
//! familles de systèmes sur n'importe lequel).
//!
//! Règles du contrat :
//! * une fonction qui rend `Result` rend `Err` avec un texte lisible, jamais un succès à tort ;
//! * une fonction qui rend `Option` ou `bool` décrit un service facultatif : `None` ou faux veut dire
//!   « inconnu » ou « non fait », et l'appelant continue ;
//! * le presse-papiers et le navigateur ne sont appelés que dans le gestionnaire d'un geste
//!   (`crate::received`, ADR 0019).

use std::ffi::OsString;

use vorqalux_tx::runtime::{TxPlatform, TxSoftware, TxThread};

use crate::folders::Family;

#[cfg(target_os = "linux")]
use crate::linux_desktop as current;
#[cfg(target_os = "macos")]
use crate::macos as current;
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
use crate::system_absent as current;
#[cfg(windows)]
use crate::win32 as current;

pub use current::{
    attach_parent_console, capture_screen_bgra, clock_frequency_hz, display_paths, monitor_id,
    now_ns, open_folder, open_web_address, open_without_writers, process_cpu_time,
    raise_current_thread_priority, set_clipboard_text, vrr_user_setting, window_id,
    windowing_ready, with_taskbar_icon, KeepAwake, CLOCK_LABEL, FAMILY, GRAPHICS, KEEPS_SCREEN_ON,
};

/// Réponse de l'écran Recevoir quand ce programme n'a pas de capture pour ce système (la seule
/// comparaison de [`capture_absent`]). Une réalisation de la caméra ne la rend jamais.
use vq_webcam_rx::camera_absent::NO_CAPTURE;

/// Vrai si `error`, rendu par la liste des caméras, dit que la capture n'existe pas sur ce système :
/// brancher une caméra ou changer un réglage n'y ferait rien.
pub fn capture_absent(error: &str) -> bool {
    error == NO_CAPTURE
}

/// Phrase qui annonce la réception par la caméra (accueil, outils experts) : `hint`, sauf sous macOS,
/// seul système livré sans capture (IND-I2-47), où c'est [`unavailable`]. Un autre système sans capture
/// n'est pas traité ici. Le lot qui écrit la capture de macOS retire ce cas ; l'essai
/// `recv::tests::the_screen_says_macos_has_no_capture_yet` tombe alors.
pub fn reception_hint(service: &str, hint: &str) -> String {
    if cfg!(target_os = "macos") {
        unavailable(service)
    } else {
        hint.to_string()
    }
}

/// Arguments de lancement, à prendre avant toute analyse. macOS : le Finder ajoute parfois un premier
/// argument `-psn_…` (numéro de processus) à l'application qu'il ouvre ; pris pour une option inconnue,
/// il la fermerait sans rien montrer. Il est écarté. Ailleurs : inchangés.
pub fn launch_args(args: Vec<OsString>) -> Vec<OsString> {
    if cfg!(target_os = "macos") {
        without_process_serial(args)
    } else {
        args
    }
}

fn without_process_serial(mut args: Vec<OsString>) -> Vec<OsString> {
    if args
        .get(1)
        .is_some_and(|a| a.as_encoded_bytes().starts_with(b"-psn_"))
    {
        args.remove(1);
    }
    args
}

/// À l'ouverture de l'écran Envoyer : fait demander au bureau, sans attendre, s'il gardera l'écran allumé ;
/// `wake` est appelée à la réponse, que [`screen_may_sleep`] rend ensuite. Linux seulement.
pub fn ask_screen_ahead(wake: &std::sync::Arc<dyn Fn() + Send + Sync>) {
    #[cfg(target_os = "linux")]
    {
        current::ask_screen_ahead(wake)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = wake;
    }
}

/// L'écran peut s'éteindre pendant une émission : à dire avant de commencer. Linux : outil absent, ou
/// dernière réponse du bureau ; rien n'est lancé ici. Ailleurs : [`KEEPS_SCREEN_ON`].
pub fn screen_may_sleep() -> bool {
    #[cfg(target_os = "linux")]
    {
        current::screen_may_sleep()
    }
    #[cfg(not(target_os = "linux"))]
    {
        !KEEPS_SCREEN_ON
    }
}

/// Appelle `stop` si le système demande la fin de l'application. Linux seulement : sans cela, une
/// réception en cours laisserait la webcam sur ses réglages modifiés. Ailleurs, rien n'est branché.
pub fn on_stop_request(stop: impl FnOnce() + Send + 'static) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        current::on_stop_request(stop)
    }
    #[cfg(not(target_os = "linux"))]
    {
        drop(stop);
        Ok(())
    }
}

/// Message de winit quand aucune fenêtre n'est possible. Linux : traduit pour les causes courantes.
/// Ailleurs : inchangé.
pub fn windowing_error(e: String) -> String {
    #[cfg(target_os = "linux")]
    {
        current::windowing_error(e)
    }
    #[cfg(not(target_os = "linux"))]
    {
        e
    }
}

/// Après un choix de fichier sans résultat : pourquoi aucune fenêtre de choix n'a pu s'ouvrir, si c'est
/// le cas. Windows et macOS en ont toujours une.
pub fn file_dialog_missing() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        current::file_dialog_missing()
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// Cause d'un geste manqué (copie, lien, dossier) à montrer à l'écran, sous le message d'échec. Linux
/// seulement : ses causes sont écrites pour l'utilisateur. Ailleurs l'écran reste celui de la version
/// publiée, qui n'affirme aucune cause (ADR 0019).
pub fn shown_cause(cause: &str) -> Option<&str> {
    cfg!(target_os = "linux").then_some(cause)
}

/// Contrat d'une réalisation du système : chaque élément existe avec exactement ce type.
macro_rules! contract {
    ($($realisation:tt)+) => {
        const _: () = {
            use $($realisation)+ as s;
            // Règles de dossiers et de textes ; moteur graphique demandé à wgpu ; nom de l'horloge
            // de `now_ns`, écrit dans les journaux d'émission.
            let _: Family = s::FAMILY;
            let _: wgpu::Backends = s::GRAPHICS;
            let _: &'static str = s::CLOCK_LABEL;
            // Horloge monotone (ns) et sa fréquence, si elle a un sens.
            let _: fn() -> u64 = s::now_ns;
            let _: fn() -> Option<u64> = s::clock_frequency_hz;
            // Facultatifs : console du parent, temps processeur, priorité du fil appelant.
            let _: fn() -> bool = s::attach_parent_console;
            let _: fn() -> Option<std::time::Duration> = s::process_cpu_time;
            let _: fn(bool) -> bool = s::raise_current_thread_priority;
            // Fenêtres possibles : ce qui manque au système pour en ouvrir une, dit avant winit.
            let _: fn() -> Result<(), String> = s::windowing_ready;
            // Ce système sait-il garder l'écran allumé ? Sinon l'application prévient avant d'émettre
            // (`screen_may_sleep`, qui tient compte aussi d'un refus du bureau sous Linux).
            let _: bool = s::KEEPS_SCREEN_ON;
            // Écran maintenu allumé tant que la garde vit ; `is_active` faux si ce n'est pas le cas.
            let _: fn() -> s::KeepAwake = s::KeepAwake::new;
            let _: fn(&s::KeepAwake) -> bool = s::KeepAwake::is_active;
            // Écrans : complément de winit (vide si inconnu), identifiant stable d'un écran, réglage
            // global de fréquence variable, capture d'un rectangle (BGRA, de haut en bas).
            let _: fn() -> Vec<DisplayPath> = s::display_paths;
            let _: fn(&winit::monitor::MonitorHandle) -> String = s::monitor_id;
            let _: fn() -> Option<bool> = s::vrr_user_setting;
            let _: fn(i32, i32, u32, u32) -> Result<Vec<u8>, String> = s::capture_screen_bgra;
            // Fenêtre : poignée utile au presse-papiers, grande icône.
            let _: fn(&winit::window::Window) -> Option<isize> = s::window_id;
            let _: fn(
                winit::window::WindowAttributes,
                Option<winit::window::Icon>,
            ) -> winit::window::WindowAttributes = s::with_taskbar_icon;
            // Gestes : presse-papiers (texte entier ou rien), navigateur (adresse passée par
            // `shell_open_request`, jamais par un interpréteur de commandes), dossier.
            let _: fn(Option<isize>, &str) -> Result<(), String> = s::set_clipboard_text;
            let _: fn(&str) -> Result<(), String> = s::open_web_address;
            let _: fn(&std::path::Path) -> Result<(), String> = s::open_folder;
            // Lecture d'un fichier livré, en excluant les écrivains si le système le permet : la
            // sûreté de l'appelant ne doit pas en dépendre (`crate::received::read_verified`).
            let _: fn(&std::path::Path) -> std::io::Result<std::fs::File> = s::open_without_writers;
        };
    };
}

contract!(crate::system);
// Sous macOS et Linux aussi hors des essais : cette réalisation y est compilée, et sert en partie.
#[cfg(any(test, target_os = "macos", target_os = "linux"))]
contract!(crate::system_absent);

/// Fin du message d'un service absent. Sous Linux (IND-I2-44) et sous macOS (IND-I2-47), où ces
/// services sont prévus, le texte dit « pas encore ».
pub const NOT_AVAILABLE: &str = if cfg!(target_os = "linux") {
    "pas encore disponible sous Linux"
} else if cfg!(target_os = "macos") {
    "pas encore disponible sous macOS"
} else {
    "non disponible sur ce système"
};

/// Message d'un service que ce système n'a pas (encore) : « `service` : », puis [`NOT_AVAILABLE`].
pub fn unavailable(service: &str) -> String {
    format!("{service} : {NOT_AVAILABLE}")
}

/// Nom de l'horloge de [`instant_ns`] dans les journaux (même libellé que l'horloge portable de la
/// façade d'émission).
#[cfg_attr(windows, allow(dead_code))]
pub const INSTANT_LABEL: &str = "Instant (ns depuis la première lecture)";

/// Horloge portable : nanosecondes écoulées depuis le premier appel, par `Instant`. Sans allocation.
pub fn instant_ns() -> u64 {
    use std::sync::OnceLock;
    static ORIGIN: OnceLock<std::time::Instant> = OnceLock::new();
    ORIGIN
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_nanos() as u64
}

/// Services de l'application injectés dans le runtime d'émission (étape MIG-8b), seule
/// valeur passée à ses points d'entrée par l'application : horloge [`now_ns`] (celle que lisent
/// aussi les boucles de présentation, d'où une base commune pour `lead_ms`), fréquence
/// [`clock_frequency_hz`] et libellé des journaux ([`CLOCK_LABEL`], celui de l'horloge vraiment
/// lue), priorité « au-dessus de la normale » des fils de pré-calcul et de rendu, identité du binaire (nom `vorqalux` depuis IND-I2-13, `vorqalux-tx`
/// avant ; pas celui du paquet `vorqalux-desktop` ; version du paquet).
pub const TX_PLATFORM: TxPlatform = TxPlatform {
    now_ns,
    frequency_hz: clock_frequency_hz,
    clock_label: CLOCK_LABEL,
    on_thread_start: raise_tx_thread_priority,
    software: TxSoftware {
        name: env!("CARGO_BIN_NAME"),
        version: env!("CARGO_PKG_VERSION"),
    },
};

/// Crochet de [`TX_PLATFORM`] : priorité « au-dessus de la normale » pour tout fil de calcul du
/// runtime (pré-calcul et pool de rendu), comme avant l'injection.
fn raise_tx_thread_priority(_: TxThread) -> bool {
    raise_current_thread_priority(false)
}

/// Description d'un chemin d'affichage actif, au-delà de ce que winit en dit.
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayPath {
    /// Identifiant de la sortie, celui de [`monitor_id`] ; sous Windows, nom GDI de la source, ex.
    /// `\\.\DISPLAY1`.
    pub gdi_name: String,
    /// Nom convivial du moniteur (EDID), s'il est fourni.
    pub friendly_name: String,
    /// Fréquence de la cible (rationnelle) en Hz.
    pub target_refresh_hz: Option<f64>,
    /// Fréquence verticale du signal vidéo en Hz.
    pub signal_vsync_hz: Option<f64>,
    /// Position et taille de la source en pixels physiques du bureau virtuel.
    pub source_rect: Option<(i32, i32, u32, u32)>,
    /// Couleur avancée (HDR) prise en charge par l'écran.
    pub advanced_color_supported: Option<bool>,
    /// Couleur avancée (HDR) active.
    pub advanced_color_enabled: Option<bool>,
    /// Gestion automatique des couleurs / gamut étendu imposé en SDR.
    pub wide_color_enforced: Option<bool>,
    /// Profondeur par canal annoncée.
    pub bits_per_channel: Option<u32>,
    /// Identifiants PCI (fabricant, périphérique) de la carte graphique qui pilote la sortie,
    /// extraits du chemin de périphérique de l'adaptateur (`…VEN_10DE&DEV_28E0…`).
    pub adapter_pci: Option<(u32, u32)>,
}

/// `text` au format du presse-papiers de Windows (`CF_UNICODETEXT`) : unités UTF-16 terminées par un
/// zéro. `None` si le texte contient U+0000 : ce format s'arrête au premier, la copie serait coupée
/// sans que rien ne le dise. Seule source de ce que [`set_clipboard_text`] écrit sous Windows.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn clipboard_units(text: &str) -> Option<Vec<u16>> {
    (!text.contains('\0')).then(|| text.encode_utf16().chain(std::iter::once(0)).collect())
}

/// Garde de la frontière avec le système, plus large que la règle du cœur et qui ne la remplace
/// pas (la règle est `vorqalux_rx::delivered::parse_link`, rappelée dans le geste par
/// `crate::received`) : seule une chaîne qui commence par `http://` ou `https://` et n'est faite
/// que de caractères ASCII visibles autres que le guillemet droit est confiée au système. Sans
/// blanc ni guillemet, l'adresse reste un seul argument quand le système la place dans la ligne
/// de commande du navigateur.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn launchable_web_address(url: &str) -> bool {
    (url.starts_with("http://") || url.starts_with("https://"))
        && url.bytes().all(|b| (0x21..=0x7E).contains(&b) && b != b'"')
}

/// Demande d'ouverture confiée au système : le verbe et le fichier, rien d'autre. Il n'existe pas de
/// champ pour les paramètres ni pour le dossier : ils sont toujours nuls dans l'appel.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, PartialEq, Eq)]
pub struct ShellOpen {
    /// Toujours `open`.
    pub verb: &'static str,
    /// L'adresse, telle quelle, seul argument.
    pub file: String,
}

/// Seule fabrique de la demande de [`open_web_address`] : `None` si `url` ne passe pas
/// [`launchable_web_address`] ; sinon le verbe `open` et l'adresse inchangée.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn shell_open_request(url: &str) -> Option<ShellOpen> {
    launchable_web_address(url).then(|| ShellOpen {
        verb: "open",
        file: url.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le `-psn_…` du Finder est écarté en première place seulement, et sous macOS seulement.
    #[test]
    fn finder_process_serial_is_dropped_on_macos_only() {
        let os = |v: &[&str]| v.iter().map(OsString::from).collect::<Vec<_>>();
        let cases: [(&[&str], &[&str]); 5] = [
            (&["vorqalux", "-psn_0_12345"], &["vorqalux"]),
            (
                &["vorqalux", "-psn_0_12345", "--version"],
                &["vorqalux", "--version"],
            ),
            (&["vorqalux"], &["vorqalux"]),
            (&["vorqalux", "-p"], &["vorqalux", "-p"]),
            (
                &["vorqalux", "gui", "-psn_0_1"],
                &["vorqalux", "gui", "-psn_0_1"],
            ),
        ];
        for (given, kept) in cases {
            assert_eq!(without_process_serial(os(given)), os(kept), "{given:?}");
            let expected = if FAMILY == Family::MacOs { kept } else { given };
            assert_eq!(launch_args(os(given)), os(expected), "{given:?}");
        }
    }

    /// Plateforme passée au runtime d'émission par l'application (MIG-8b) : son horloge est
    /// celle du système (sous Windows, QPC ; lectures successives à moins d'1 ms de [`now_ns`] dans les deux ordres ; une horloge
    /// « depuis le premier appel » s'en écarterait de tout le temps de fonctionnement de la
    /// machine), sa fréquence est celle de cette horloge, son crochet relève la priorité du fil appelant.
    #[test]
    fn tx_platform_is_the_system_clock_and_raises_priority() {
        let a = (TX_PLATFORM.now_ns)();
        let b = now_ns();
        assert!(b >= a && b - a < 1_000_000, "{a} {b}");
        let c = now_ns();
        let d = (TX_PLATFORM.now_ns)();
        assert!(d >= c && d - c < 1_000_000, "{c} {d}");
        assert_eq!((TX_PLATFORM.frequency_hz)(), clock_frequency_hz());
        // Libellé et identité écrits dans les journaux avant l'injection, inchangés sous Windows ;
        // ailleurs, le libellé ne nomme pas une horloge qui n'y existe pas.
        if FAMILY == Family::Windows {
            assert_eq!(TX_PLATFORM.clock_label, "QueryPerformanceCounter (ns)");
        } else {
            assert_eq!(TX_PLATFORM.clock_label, INSTANT_LABEL);
        }
        assert_eq!(TX_PLATFORM.software.name, "vorqalux");
        assert_eq!(TX_PLATFORM.software.version, env!("CARGO_PKG_VERSION"));
        // Sur un fil à part, pour ne pas changer la priorité du fil du test.
        let raised = std::thread::spawn(|| (TX_PLATFORM.on_thread_start)(TxThread::Render))
            .join()
            .unwrap();
        assert_eq!(raised, FAMILY == Family::Windows);
    }

    /// Recherche textuelle (MIG-8b) : hors des modules de test, aucun fichier de l'application
    /// n'emploie le défaut portable du runtime d'émission (seule [`TX_PLATFORM`] est passée à
    /// ses points d'entrée) ; les modules du runtime ne nomment ni ce module ni le nom du
    /// binaire (identité fournie par l'hôte). Depuis MIG-8c, le runtime est dans la façade
    /// (`crates/vorqalux-tx/src/runtime`) : les deux dossiers sont lus, et tout fichier du
    /// runtime (`mod.rs` compris) est soumis au contrôle de `win32` et de `CARGO_BIN_NAME`.
    #[test]
    fn runtime_receives_only_the_application_platform() {
        const RUNTIME: [&str; 10] = [
            "fast_prod",
            "fast_present",
            "cadence",
            "emission",
            "txlog",
            "fast_log",
            "fast_offscreen",
            "offscreen",
            "prepare",
            "fast_settings",
        ];
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let app = manifest.join("src");
        let runtime = manifest.join("../../crates/vorqalux-tx/src/runtime");
        let mut seen = 0;
        let mut app_files = 0;
        for (dir, in_runtime) in [(&app, false), (&runtime, true)] {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.extension().is_none_or(|e| e != "rs") {
                    continue;
                }
                let name = path.file_stem().unwrap().to_string_lossy().into_owned();
                let text = std::fs::read_to_string(&path).unwrap();
                // Code hors module de test (`mod tests` ou `pub(crate) mod tests`, en fin de
                // fichier).
                let code = text.split("mod tests {").next().unwrap();
                if !(in_runtime && name == "cadence") {
                    for bad in [
                        "TxPlatform::PORTABLE",
                        "TxPlatform::default",
                        "EmissionMeta::default",
                        "portable_now_ns",
                    ] {
                        assert!(!code.contains(bad), "{name}.rs : {bad}");
                    }
                }
                if in_runtime {
                    // Aucun module du runtime ne reste dans l'application.
                    assert!(
                        !app.join(path.file_name().unwrap()).exists(),
                        "{name}.rs dans les deux dossiers"
                    );
                    if RUNTIME.contains(&name.as_str()) {
                        seen += 1;
                    }
                    let lower = text.to_lowercase();
                    assert!(!lower.contains("win32"), "{name}.rs nomme win32");
                    assert!(
                        !text.contains("CARGO_BIN_NAME"),
                        "{name}.rs : CARGO_BIN_NAME"
                    );
                } else {
                    app_files += 1;
                }
            }
        }
        assert_eq!(seen, RUNTIME.len());
        // L'application est bien lue (main.rs, system.rs et les modules d'interface).
        assert!(app_files >= 2, "{app_files}");
    }

    /// Garde de la frontière de « Ouvrir le lien » (essai pur : le navigateur n'est jamais
    /// appelé ici, ni le presse-papiers touché). Les adresses refusées par la règle du cœur que
    /// cette garde laisserait passer (par exemple `http://0x7f.1/`) n'arrivent pas jusqu'à elle :
    /// `received::CheckedUrl` ne se construit que par `parse_link`.
    #[test]
    fn only_plain_web_addresses_reach_the_system() {
        for ok in ["http://example.com/", "https://example.com/a?b=c&d=%41#x"] {
            assert!(launchable_web_address(ok), "{ok}");
        }
        for bad in [
            "",
            "javascript:alert(1)",
            "file:///etc/hosts",
            "file://serveur/partage/x.exe",
            "\\\\serveur\\partage\\x.exe",
            "notepad.exe",
            "..\\outil.exe",
            "HTTP://example.com/",
            "ms-settings:privacy",
            "https://example.com/\" --autre-argument",
            "https://example.com/ autre",
            "https://example.com/\tx",
            "https://example.com/\u{202E}x",
            " https://example.com/",
            // Un seul motif de refus à la fois : guillemet sans blanc, préfixe seul.
            "https://example.com/\"x",
            "https://example.com/?a=\"",
            "httpx://a/",
            "http:example.com",
            "http:/example.com",
            "https:\\\\a\\b",
            "https:example.com",
        ] {
            // `open_web_address` n'est volontairement pas appelée : si la garde était cassée,
            // l'essai ouvrirait quelque chose sur le poste.
            assert!(!launchable_web_address(bad), "{bad:?}");
        }
    }

    /// Ce que le presse-papiers recevrait : tout le texte, terminé par un seul zéro, ou rien si le
    /// format le couperait (U+0000).
    #[test]
    fn clipboard_units_hold_the_whole_text_or_nothing() {
        for t in ["", "a", "Bonjour,\r\nà demain 😀\n", "a\u{202E}b\u{FFFD}"] {
            let units = clipboard_units(t).expect(t);
            let (end, body) = units.split_last().unwrap();
            assert_eq!(*end, 0);
            assert!(!body.contains(&0));
            assert_eq!(String::from_utf16(body).unwrap(), t);
        }
        for t in ["\0", "debut\0fin", "fin\0", "\0debut"] {
            assert_eq!(clipboard_units(t), None, "{t:?}");
        }
    }

    /// La réalisation absente (celle de tout système sans la sienne) refuse clairement et ne fait
    /// jamais semblant : compilée et essayée sous Windows aussi. Aucun effet réel ici.
    #[test]
    fn the_absent_system_says_so_and_never_pretends() {
        use crate::system_absent as absent;
        let refusals = [
            absent::set_clipboard_text(Some(1), "texte").unwrap_err(),
            absent::open_web_address("https://example.com/").unwrap_err(),
            absent::open_folder(std::path::Path::new(".")).unwrap_err(),
            absent::capture_screen_bgra(0, 0, 8, 8).unwrap_err(),
        ];
        for e in &refusals {
            assert!(e.ends_with(&format!(" : {NOT_AVAILABLE}")), "{e}");
        }
        assert!(NOT_AVAILABLE.contains("disponible s"), "{NOT_AVAILABLE}");
        assert!(!absent::KeepAwake::new().is_active());
        assert_eq!(
            absent::KEEPS_SCREEN_ON,
            absent::KeepAwake::new().is_active()
        );
        assert!(!absent::attach_parent_console());
        assert!(!absent::raise_current_thread_priority(true));
        assert!(absent::display_paths().is_empty());
        assert_eq!(absent::process_cpu_time(), None);
        assert_eq!(absent::clock_frequency_hz(), None);
        assert_eq!(absent::vrr_user_setting(), None);
        assert_ne!(absent::FAMILY, Family::Windows);
        assert_ne!(absent::GRAPHICS, wgpu::Backends::DX12);
        // Le journal nomme l'horloge vraiment lue (défaut corrigé par ce lot : le nom de celle de
        // Windows était écrit partout).
        assert_eq!(absent::CLOCK_LABEL, INSTANT_LABEL);
        assert_eq!(INSTANT_LABEL, TxPlatform::PORTABLE.clock_label);
        let a = absent::now_ns();
        assert!(absent::now_ns() >= a);
    }

    /// Ce que la version publiée fait sous Windows : moteur, horloge et famille inchangés.
    #[cfg(windows)]
    #[test]
    fn windows_keeps_its_published_choices() {
        assert_eq!(FAMILY, Family::Windows);
        assert_eq!(GRAPHICS, wgpu::Backends::DX12);
        assert_eq!(CLOCK_LABEL, "QueryPerformanceCounter (ns)");
        let keeps: bool = KEEPS_SCREEN_ON;
        assert!(keeps);
        assert_eq!(windowing_ready(), Ok(()));
    }

    /// Linux (IND-I2-41, IND-I2-44) : moteur Vulkan, celui que le manifeste active pour cette seule
    /// cible, règles XDG, cause des échecs montrée, et refus qui nomment ce système. wgpu a bien ce
    /// moteur dans ce binaire : sans la fonctionnalité `vulkan`, aucune carte ne serait jamais trouvée.
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_asks_for_vulkan_and_names_itself() {
        assert_eq!(FAMILY, Family::Xdg);
        assert_eq!(GRAPHICS, wgpu::Backends::VULKAN);
        assert!(wgpu::Instance::enabled_backend_features().contains(GRAPHICS));
        let keeps: bool = KEEPS_SCREEN_ON;
        assert!(keeps);
        assert_eq!(shown_cause("cause"), Some("cause"));
        assert_eq!(
            unavailable("capture d'écran"),
            "capture d'écran : pas encore disponible sous Linux"
        );
    }

    /// Hors de Linux, ce que ce lot ajoute ne change rien : ni avertissement, ni cause à l'écran, ni
    /// arrêt branché.
    #[cfg(not(target_os = "linux"))]
    #[test]
    fn other_systems_get_nothing_from_the_linux_services() {
        assert_eq!(screen_may_sleep(), !KEEPS_SCREEN_ON);
        let wake: std::sync::Arc<dyn Fn() + Send + Sync> = std::sync::Arc::new(|| panic!("appelé"));
        ask_screen_ahead(&wake);
        assert_eq!(shown_cause("cause"), None);
        assert_eq!(file_dialog_missing(), None);
        assert_eq!(windowing_error("message".into()), "message");
        assert_eq!(on_stop_request(|| panic!("appelé")), Ok(()));
    }

    /// macOS (IND-I2-46) : moteur Metal, présent dans ce binaire, dossiers de la Bibliothèque,
    /// écran maintenu allumé, et refus qui nomment ce système.
    #[cfg(target_os = "macos")]
    #[test]
    fn macos_asks_for_metal_and_names_itself() {
        assert_eq!(FAMILY, Family::MacOs);
        assert_eq!(GRAPHICS, wgpu::Backends::METAL);
        assert!(wgpu::Instance::enabled_backend_features().contains(GRAPHICS));
        let keeps: bool = KEEPS_SCREEN_ON;
        assert!(keeps);
        assert_eq!(
            unavailable("capture d'écran"),
            "capture d'écran : pas encore disponible sous macOS"
        );
    }

    /// Hors des modules d'essai, le choix du système ne se fait que dans la frontière : la garde
    /// commune (`crates/testsupport/garde_systeme.rs`) relève les conditions de plateforme, les
    /// bibliothèques du système, les réalisations nommées directement, le moteur graphique, le
    /// dossier temporaire, les programmes lancés et les variables des dossiers. Les exceptions sont
    /// écrites en entier : une de plus, même dans ces fichiers, fait échouer l'essai.
    #[test]
    fn system_choices_stay_behind_the_frontier() {
        use crate::garde_systeme::{constats, controler_la_garde, sources};
        controler_la_garde();
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = 0;
        for f in sources(&src) {
            files += 1;
            let found = constats(
                &f.code,
                &[
                    "win32",
                    "macos",
                    "linux_desktop",
                    "system_absent",
                    "mf",
                    "linux",
                    "v4l2",
                    "camera_absent",
                ],
            );
            let expected: &[&str] = match f.nom.as_str() {
                "system.rs" | "system_absent.rs" | "win32.rs" | "macos.rs" | "linux_desktop.rs" => {
                    continue
                }
                // Sous-système de l'exécutable et déclaration des réalisations.
                "main.rs" => &[
                    "cfg_attr(windows,windows_subsystem=\"windows\")",
                    "cfg(target_os=\"linux\")",
                    "linux_desktop",
                    "cfg(target_os=\"macos\")",
                    "macos",
                    "cfg(any(not(windows),test))",
                    "system_absent",
                    "cfg(windows)",
                    "win32",
                ],
                // Règles de dossiers : les seules variables et le seul dossier temporaire.
                "folders.rs" => &[
                    "temp_dir",
                    "USERPROFILE",
                    "HOME",
                    "LOCALAPPDATA",
                    "HOME",
                    "HOME",
                    "XDG_CONFIG_HOME",
                    "XDG_DATA_HOME",
                    "XDG_DOWNLOAD_DIR",
                    "HOME",
                ],
                _ => &[],
            };
            assert_eq!(found, expected, "{}", f.nom);
        }
        assert!(files > 20, "{files}");
    }
}
