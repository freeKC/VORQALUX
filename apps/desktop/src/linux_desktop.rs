//! Réalisation Linux de la frontière avec le système ([`crate::system`], qui en fixe le contrat)
//! (IND-I2-44). Aucun code non sûr, aucun socket ouvert ici : tout passe par des outils du système,
//! cherchés dans `PATH` ([`find_tool`]) et lancés directement, sans interpréteur de commandes. Un outil
//! absent est dit, jamais remplacé. Faits ici :
//!
//! * lien et dossier à ouvrir : `xdg-open`, sinon `gio open`, dont la réponse est lue
//!   ([`open_web_address`], [`open_folder`]) ;
//! * écran maintenu allumé pendant une émission, sous GNOME seulement : `gnome-session-inhibit`
//!   ([`KeepAwake`], [`ask_screen_ahead`], [`screen_may_sleep`]) ;
//! * presse-papiers : `wl-copy`, `xclip` ou `xsel`, relu après l'écriture ([`set_clipboard_text`]) ;
//! * demande de fin du système et fermeture du terminal : arrêt propre ([`on_stop_request`]) ;
//! * ce qui manque pour ouvrir une fenêtre ou choisir un fichier, dit en clair ([`windowing_ready`],
//!   [`windowing_error`], [`file_dialog_missing`]).
//!
//! Le reste vient de [`crate::system_absent`] : équivalent portable exact, ou refus « pas encore
//! disponible sous Linux » (capture d'écran).
//!
//! JAMAIS VU SUR UN VRAI BUREAU : les essais contrôlent les commandes sans lancer ces outils, et
//! exercent le reste (réponses, délais, relecture, fin) avec des programmes sans effet.

use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Once, OnceLock};
use std::time::{Duration, Instant};

use crate::system::shell_open_request;

pub use crate::system_absent::{
    attach_parent_console, capture_screen_bgra, clock_frequency_hz, display_paths, monitor_id,
    now_ns, open_without_writers, process_cpu_time, raise_current_thread_priority,
    vrr_user_setting, window_id, with_taskbar_icon, CLOCK_LABEL, FAMILY, GRAPHICS,
};

// ---------------------------------------------------------------------------------------------
// Écran maintenu allumé

/// [`KeepAwake`] est réalisée ici, sous GNOME seulement ; ailleurs [`screen_may_sleep`] le dit.
pub const KEEPS_SCREEN_ON: bool = true;

/// Outil de GNOME qui demande à la session de ne pas se dire inactive tant qu'une commande tourne : ni
/// extinction ni verrouillage automatiques de l'écran. Lu dans ses sources (versions 42 à 50) : si la
/// session refuse ou n'est pas GNOME, il s'arrête en erreur SANS lancer la commande.
///
/// Écartés, faute de pouvoir dire vrai (lu dans leur documentation et leurs sources, aucun essayé) :
/// * `systemd-inhibit --what=idle` : agit sur l'inactivité vue par logind. Rien n'établit que GNOME en
///   tienne compte pour éteindre l'écran, ni que KDE en tienne compte pour le verrouiller ;
/// * `kde-inhibit` : lance la commande même si le bureau refuse, et la lance par une bibliothèque qui lui
///   donne une autre entrée que la nôtre (déduit) : une chute de l'application laisserait l'écran allumé.
const INHIBITOR: &str = "gnome-session-inhibit";

/// Temps laissé à l'outil pour obtenir l'accord du bureau, puis pour s'arrêter.
const INHIBIT_LIMIT: Duration = Duration::from_secs(2);

/// Ce que l'on sait de l'accord du bureau, pour toute la vie de l'application.
static SCREEN: ScreenAnswer = ScreenAnswer::new();

/// Dernière réponse du bureau, et demande d'avance faite ou non. Chaque méthode reçoit la demande à faire :
/// les essais la remplacent par des programmes sans effet.
struct ScreenAnswer {
    /// [`UNKNOWN`] tant que le bureau n'a rien répondu.
    last: AtomicU8,
    ahead: Once,
}

const UNKNOWN: u8 = 0;
const ACCEPTED: u8 = 1;
const REFUSED: u8 = 2;

fn answer_of(asked: &Result<Held, String>) -> u8 {
    if asked.is_ok() {
        ACCEPTED
    } else {
        REFUSED
    }
}

impl ScreenAnswer {
    const fn new() -> ScreenAnswer {
        ScreenAnswer {
            last: AtomicU8::new(UNKNOWN),
            ahead: Once::new(),
        }
    }

    /// Début d'une émission : la réponse remplace la précédente, et reste pour l'émission suivante.
    fn ask_now(&self, ask: impl FnOnce() -> Result<Held, String>) -> Result<Held, String> {
        let asked = ask();
        self.last.store(answer_of(&asked), Ordering::Relaxed);
        asked
    }

    /// Demande d'avance, aussitôt rendue : une seule fois, sur un fil à part ; `wake` une fois la réponse
    /// connue.
    fn ask_ahead(
        &'static self,
        ask: impl FnOnce() -> Result<Held, String> + Send + 'static,
        wake: &Arc<dyn Fn() + Send + Sync>,
    ) {
        self.ahead.call_once(|| {
            let wake = wake.clone();
            std::thread::spawn(move || {
                let asked = ask();
                // Une émission a pu commencer entre-temps : sa réponse, plus récente, reste.
                let (known, now) = (Ordering::Relaxed, Ordering::Relaxed);
                let answer = answer_of(&asked);
                let _ = self.last.compare_exchange(UNKNOWN, answer, known, now);
                wake();
            });
        });
    }

    /// Refus, ou absence de réponse, à la dernière demande ; `absent` décide tant que rien n'est connu.
    fn may_sleep(&self, absent: impl FnOnce() -> bool) -> bool {
        match self.last.load(Ordering::Relaxed) {
            UNKNOWN => absent(),
            answer => answer == REFUSED,
        }
    }
}

/// Écran maintenu allumé tant que la garde vit.
///
/// Pas d'orphelin : la commande tenue par l'outil est `cat`, qui lit un tube dont l'application a
/// l'autre bout. Fin de l'émission, panique ou arrêt forcé (`SIGKILL`) : le noyau ferme ce bout, `cat`
/// s'arrête, l'outil aussi, et le bureau reprend la main.
pub struct KeepAwake {
    held: Option<Held>,
}

/// Outil en cours et bout du tube qui le fait vivre (`None` seulement pendant la fin).
struct Held {
    child: Child,
    life: Option<ChildStdin>,
}

impl KeepAwake {
    pub fn new() -> KeepAwake {
        // Un refus au moment d'émettre se dit aussi, et reste affiché pour l'émission suivante.
        let asked = SCREEN.ask_now(hold_screen);
        if let Err(e) = &asked {
            eprintln!("  ! écran non maintenu allumé : {e}");
        }
        KeepAwake { held: asked.ok() }
    }

    /// Vrai si le bureau a accepté la demande au début de l'émission. Ce n'est pas une preuve que
    /// l'écran reste allumé : rien n'en est relu ensuite.
    pub fn is_active(&self) -> bool {
        self.held.is_some()
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        drop(self.life.take());
        if finished(&mut self.child, Instant::now() + INHIBIT_LIMIT).is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

fn hold_screen() -> Result<Held, String> {
    // Aucun essai ne parle au bureau du poste.
    if cfg!(test) {
        panic!("essai : vrai bureau appelé");
    }
    hold(inhibit_command(&search_path())?, INHIBIT_LIMIT)
}

/// `gnome-session-inhibit … --inhibit idle /…/cat`.
fn inhibit_command(path: &OsStr) -> Result<Command, String> {
    let (Some(tool), Some(cat)) = (find_tool(INHIBITOR, path), find_tool("cat", path)) else {
        return Err(format!("{INHIBITOR} absent (bureau autre que GNOME)"));
    };
    let mut c = tool_command(tool);
    c.args(["--app-id", "com.vorqalux.app"])
        // En ASCII : l'outil refuserait des accents dans une session sans UTF-8.
        .args(["--reason", "VORQALUX : envoi en cours"])
        .args(["--inhibit", "idle"])
        .arg(cat);
    Ok(c)
}

/// Lance `command` et lui envoie une ligne : `cat` la renvoie, et l'outil ne lance `cat` qu'une fois la
/// demande acceptée. Rien d'autre, ni sa seule présence ni son lancement, ne vaut accord.
fn hold(mut command: Command, limit: Duration) -> Result<Held, String> {
    const LINE: &[u8] = b"vorqalux\n";
    let mut child = launch(command.stdin(Stdio::piped()).stdout(Stdio::piped()))?;
    let (mut life, out) = (child.stdin.take(), child.stdout.take());
    let (tx, rx) = mpsc::channel();
    if let (Some(Ok(())), Some(mut out)) = (life.as_mut().map(|p| p.write_all(LINE)), out) {
        std::thread::spawn(move || {
            let mut back = [0; LINE.len()];
            let _ = tx.send(out.read_exact(&mut back).is_ok() && back == LINE);
        });
    } else {
        let _ = tx.send(false);
    }
    let why = match rx.recv_timeout(limit) {
        Ok(true) => return Ok(Held { child, life }),
        Ok(false) => "refusé par le bureau",
        Err(_) => "le bureau ne répond pas",
    };
    // Arrêté aussitôt : la fenêtre, figée pendant l'attente, ne l'est pas une seconde fois pour la fin.
    abandon(child);
    Err(why.into())
}

/// Écran Envoyer ouvert : une vraie demande au bureau, aussitôt rendue, pour savoir s'il faut avertir
/// avant de démarrer. Une seule fois, hors du fil de l'interface ; `wake` redessine à la réponse, venue en
/// [`INHIBIT_LIMIT`] au plus, moins que le compte à rebours qui précède l'émission.
pub fn ask_screen_ahead(wake: &Arc<dyn Fn() + Send + Sync>) {
    // Aucun essai ne parle au bureau du poste.
    if cfg!(test) {
        return;
    }
    SCREEN.ask_ahead(hold_screen, wake);
}

/// L'écran peut s'éteindre pendant une émission : outil absent, ou bureau qui a refusé ou n'a pas répondu
/// à la dernière demande. Ne lance rien et n'attend rien : faux tant que l'outil est là et que rien ne lui
/// a été demandé.
pub fn screen_may_sleep() -> bool {
    static ABSENT: OnceLock<bool> = OnceLock::new();
    // Aucun essai ne dépend de ce qui est installé sur le poste.
    if cfg!(test) {
        return true;
    }
    SCREEN.may_sleep(|| *ABSENT.get_or_init(|| inhibit_command(&search_path()).is_err()))
}

// ---------------------------------------------------------------------------------------------
// Presse-papiers

/// Outil de presse-papiers : écriture (texte par l'entrée standard, jamais en argument, où tout le
/// monde le lirait), puis relecture sur la sortie standard.
struct Clipboard {
    write: (&'static str, &'static [&'static str]),
    read: (&'static str, &'static [&'static str]),
    /// Relecture à répéter jusqu'à l'échéance : l'outil d'écriture peut rendre la main avant de tenir le
    /// presse-papiers, dont on lirait encore l'ancien contenu.
    again: bool,
}

/// Commandes d'un [`Clipboard`] trouvé.
struct CopyTools {
    write: Command,
    read: Command,
    again: bool,
}

/// Session Wayland seulement. Le type est donné : sinon `wl-copy` lancerait un autre outil pour le
/// deviner. `wl-paste` ajouterait un saut de ligne.
const WAYLAND_CLIPBOARD: Clipboard = Clipboard {
    write: ("wl-copy", &["--type", "text/plain;charset=utf-8"]),
    read: (
        "wl-paste",
        &["--no-newline", "--type", "text/plain;charset=utf-8"],
    ),
    // Une seule lecture : sur certains bureaux, chaque `wl-paste` ouvre un instant une fenêtre qui prend
    // la main (dit par son manuel).
    again: false,
};

/// Session X11, ou Wayland par XWayland.
const X11_CLIPBOARDS: [Clipboard; 2] = [
    Clipboard {
        write: ("xclip", &["-selection", "clipboard", "-in"]),
        read: ("xclip", &["-selection", "clipboard", "-out"]),
        again: true,
    },
    Clipboard {
        write: ("xsel", &["--clipboard", "--input"]),
        read: ("xsel", &["--clipboard", "--output"]),
        again: true,
    },
];

/// Temps laissé à la copie entière, relecture comprise.
const COPY_LIMIT: Duration = Duration::from_secs(2);

/// Met `text` dans le presse-papiers par le premier outil présent. `Ok` seulement si le texte entier y
/// est relu, octet pour octet. À n'appeler que dans le gestionnaire d'un geste (`crate::received`).
///
/// Ces outils laissent derrière eux un processus à part qui sert le texte jusqu'à la copie suivante : il
/// ne dépend pas de l'application, et le texte reste à coller après sa fermeture. Après un échec dit, un
/// texte partiel ou entier peut y être resté.
// Jamais appelée par une construction d'essai (`received::SystemGestures`).
#[cfg_attr(test, allow(dead_code))]
pub fn set_clipboard_text(_owner: Option<isize>, text: &str) -> Result<(), String> {
    let commands = clipboard_commands(&|k| std::env::var_os(k));
    copy(commands, text, COPY_LIMIT)
}

/// Écriture et relecture par le premier outil dont les deux programmes sont là, selon la session que
/// décrit l'environnement `env`.
fn clipboard_commands(env: &dyn Fn(&str) -> Option<OsString>) -> Result<CopyTools, String> {
    let wayland = env("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
    let path = env("PATH").unwrap_or_default();
    let command = |(name, args): (&str, &[&str])| {
        let mut c = tool_command(find_tool(name, &path)?);
        c.args(args);
        Some(c)
    };
    wayland
        .then_some(&WAYLAND_CLIPBOARD)
        .into_iter()
        .chain(&X11_CLIPBOARDS)
        .find_map(|t| {
            Some(CopyTools {
                write: command(t.write)?,
                read: command(t.read)?,
                again: t.again,
            })
        })
        .ok_or_else(|| {
            "aucun outil de presse-papiers sur ce système : installez wl-clipboard, xclip ou xsel"
                .into()
        })
}

fn copy(commands: Result<CopyTools, String>, text: &str, limit: Duration) -> Result<(), String> {
    if text.contains('\0') {
        return Err("ce texte contient un caractère nul, qui couperait la copie".into());
    }
    let mut tools = commands?;
    let deadline = Instant::now() + limit;
    feed(tools.write, text, deadline)?;
    let mut why = "le texte n'a pas pu être relu";
    loop {
        // Un octet de plus que le texte : un contenu plus long se voit.
        match output(&mut tools.read, text.len() + 1, deadline)? {
            Some(held) if held == text.as_bytes() => return Ok(()),
            Some(_) => why = "le texte relu n'est pas le texte copié",
            None => {}
        }
        if !tools.again || Instant::now() >= deadline {
            return Err(why.into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Donne `text` à `command` par son entrée standard et attend sa réussite.
fn feed(mut command: Command, text: &str, deadline: Instant) -> Result<(), String> {
    const FAILED: &str = "l'outil de presse-papiers a échoué";
    let mut child = launch(command.stdin(Stdio::piped()))?;
    let (mut pipe, text) = (child.stdin.take().ok_or(FAILED)?, text.to_string());
    // Fil à part : un outil qui ne lit pas bloquerait l'écriture d'un long texte. Une écriture
    // incomplète se voit à la relecture.
    std::thread::spawn(move || pipe.write_all(text.as_bytes()));
    match finished(&mut child, deadline) {
        Some(status) if status.success() => Ok(()),
        Some(_) => Err(FAILED.into()),
        None => {
            abandon(child);
            Err("l'outil de presse-papiers ne répond pas".into())
        }
    }
}

/// Sortie de `command`, `max` octets au plus ; `None` s'il échoue ou ne finit pas à temps, `Err` s'il ne
/// se lance pas : recommencer n'y ferait rien.
fn output(command: &mut Command, max: usize, deadline: Instant) -> Result<Option<Vec<u8>>, String> {
    let mut child = launch(command.stdout(Stdio::piped()))?;
    let out = child.stdout.take().ok_or(NOT_LAUNCHED)?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let read = out.take(max as u64).read_to_end(&mut bytes);
        let _ = tx.send(read.map(|_| bytes));
    });
    let read = rx.recv_timeout(deadline.saturating_duration_since(Instant::now()));
    match (read, finished(&mut child, deadline)) {
        (Ok(Ok(bytes)), Some(status)) if status.success() => Ok(Some(bytes)),
        (_, Some(_)) => Ok(None),
        (_, None) => {
            abandon(child);
            Ok(None)
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Lien et dossier

/// Outils qui ouvrent un lien ou un dossier avec l'application choisie par l'utilisateur, et ce qui
/// précède l'adresse ou le chemin. Le premier trouvé sert.
const OPENERS: [(&str, &[&str]); 2] = [("xdg-open", &[]), ("gio", &["open"])];

/// Temps laissé à l'outil pour dire un échec.
const OPEN_LIMIT: Duration = Duration::from_secs(2);

/// Ouvre `url` dans le navigateur par défaut. La demande vient de [`shell_open_request`] : toute
/// chaîne qui ne passe pas [`crate::system::launchable_web_address`] est refusée sans rien lancer.
/// À n'appeler que dans le gestionnaire du geste « Ouvrir le lien » (`crate::received`).
// Jamais appelée par une construction d'essai (`received::SystemGestures`).
#[cfg_attr(test, allow(dead_code))]
pub fn open_web_address(url: &str) -> Result<(), String> {
    run(web_command(url, &search_path())?, OPEN_LIMIT)
}

/// Ouvre `dir` dans le gestionnaire de fichiers.
pub fn open_folder(dir: &Path) -> Result<(), String> {
    run(folder_command(dir, &search_path())?, OPEN_LIMIT)
}

fn search_path() -> OsString {
    std::env::var_os("PATH").unwrap_or_default()
}

/// `xdg-open ADRESSE` : l'adresse commence par `http`, elle ne peut pas être prise pour une option.
fn web_command(url: &str, path: &OsStr) -> Result<Command, String> {
    let request = shell_open_request(url).ok_or("adresse refusée par la garde de l'application")?;
    open_command(OsStr::new(&request.file), path)
}

/// `xdg-open DOSSIER` : chemin absolu, donc jamais pris pour une option ni pour une adresse. Ce qui
/// n'est pas un dossier est refusé : l'outil ouvrirait un fichier avec son application.
fn folder_command(dir: &Path, path: &OsStr) -> Result<Command, String> {
    let dir = std::path::absolute(dir).map_err(|_| "ce dossier est inconnu")?;
    if !dir.is_dir() {
        return Err("ce dossier n'existe plus".into());
    }
    open_command(dir.as_os_str(), path)
}

fn open_command(target: &OsStr, path: &OsStr) -> Result<Command, String> {
    let (tool, before) = OPENERS
        .iter()
        .find_map(|(name, before)| Some((find_tool(name, path)?, before)))
        .ok_or("aucun outil d'ouverture sur ce système (xdg-open ou gio)")?;
    let mut c = tool_command(tool);
    c.args(*before).arg(target);
    Ok(c)
}

/// Lancement direct de l'outil `tool`, sans entrée ni sortie sauf demande : un navigateur, ou le
/// processus qui sert le presse-papiers, les garderait ouvertes bien après la réponse. Groupe à part :
/// Ctrl+C dans le terminal de VORQALUX ne les ferme pas.
fn tool_command(tool: PathBuf) -> Command {
    let mut c = Command::new(tool);
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    c
}

const NOT_LAUNCHED: &str = "l'outil n'a pas pu être lancé";

/// Lance `command`. En échec, l'écran dit [`NOT_LAUNCHED`] ; le message du système, en anglais, va au
/// journal.
fn launch(command: &mut Command) -> Result<Child, String> {
    command.spawn().map_err(|e| {
        log::error!("{} : {e}", Path::new(command.get_program()).display());
        NOT_LAUNCHED.into()
    })
}

/// Fin de `child`, attendue jusqu'à `deadline` ; `None` s'il tourne encore.
fn finished(child: &mut Child, deadline: Instant) -> Option<ExitStatus> {
    loop {
        match child.try_wait() {
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(5));
            }
            other => return other.ok().flatten(),
        }
    }
}

/// Arrête un outil qui n'a pas répondu à temps.
fn abandon(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Premier fichier exécutable `name` des dossiers de `path`. Un dossier relatif (ou vide, qui vaut le
/// dossier courant) est ignoré : un fichier reçu n'y serait jamais pris pour l'outil. Un dossier absolu
/// où l'utilisateur peut écrire (`~/.local/bin`) est suivi, comme par tout terminal : qui peut y écrire,
/// ou changer `PATH`, agit déjà au nom de l'utilisateur.
fn find_tool(name: &str, path: &OsStr) -> Option<PathBuf> {
    std::env::split_paths(path)
        .filter(|d| d.is_absolute())
        .map(|d| d.join(name))
        .find(|p| {
            std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
}

/// Lance `command` et attend sa réponse, `limit` au plus. Passé ce délai, l'outil tourne encore : sur
/// certains bureaux il ne rend la main qu'à la fermeture du navigateur. Aucun échec n'est alors connu ;
/// l'écran, qui n'annonce jamais une ouverture réussie, ne dit rien.
fn run(mut command: Command, limit: Duration) -> Result<(), String> {
    let tool = Path::new(command.get_program())
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let mut child = launch(&mut command)?;
    match finished(&mut child, Instant::now() + limit) {
        Some(status) => answer(&tool, status),
        None => {
            std::thread::spawn(move || child.wait());
            Ok(())
        }
    }
}

/// Réponse de l'outil, d'après la page de manuel de `xdg-open` ; `gio` ne détaille pas ses échecs.
fn answer(tool: &str, status: ExitStatus) -> Result<(), String> {
    if status.success() {
        return Ok(());
    }
    let why = match (tool, status.code()) {
        ("xdg-open", Some(2)) => "introuvable",
        ("xdg-open", Some(3)) => "aucune application pour l'ouvrir",
        _ => "l'ouverture a échoué",
    };
    let number = status
        .code()
        .map_or("interrompu".into(), |c| format!("réponse {c}"));
    Err(format!("{why} ({tool}, {number})"))
}

// ---------------------------------------------------------------------------------------------
// Ce qui manque, dit en clair

/// Bibliothèques du clavier que winit charge à l'exécution (sans elles, il panique au lieu de rendre
/// une erreur), puis serveur d'affichage désigné (sans lui, son message est en anglais et cite un chemin
/// de construction). Le reste, il le signale lui-même : [`windowing_error`].
pub fn windowing_ready() -> Result<(), String> {
    for (name, found) in [
        ("libxkbcommon", xkbcommon_dl::xkbcommon_option().is_some()),
        (
            "libxkbcommon-x11",
            xkbcommon_dl::x11::xkbcommon_x11_option().is_some(),
        ),
    ] {
        if !found {
            return Err(format!(
                "bibliothèque {name} introuvable ; installez-la avec le gestionnaire de paquets \
                 du système"
            ));
        }
    }
    display_ready(&|k| std::env::var_os(k))
}

/// Message de winit, traduit pour les deux causes courantes.
pub fn windowing_error(e: String) -> String {
    if e.contains("Failed to open connection to X server") {
        "le serveur d'affichage ne répond pas, ou refuse cette application".into()
    } else if e.contains("Failed to load one of xlib's shared libraries") {
        "bibliothèque libX11 introuvable, ou l'une des siennes ; installez-la avec le gestionnaire de \
         paquets du système"
            .into()
    } else {
        e
    }
}

/// Serveur d'affichage désigné par l'environnement (mêmes règles que winit, X11 seul).
fn display_ready(env: &dyn Fn(&str) -> Option<OsString>) -> Result<(), String> {
    let set = |k: &str| env(k).is_some_and(|v| !v.is_empty());
    if set("DISPLAY") {
        Ok(())
    } else if set("WAYLAND_DISPLAY") || set("WAYLAND_SOCKET") {
        Err(
            "cette session Wayland n'a pas XWayland, dont VORQALUX a besoin pour ouvrir une \
             fenêtre"
                .into(),
        )
    } else {
        Err("aucun serveur d'affichage : ouvrez une session de bureau sur cet ordinateur".into())
    }
}

/// Après un choix de fichier ou de dossier sans résultat : dit pourquoi si aucune fenêtre de choix n'a
/// pu s'ouvrir, faute du portail du bureau et de `zenity` ; `None` si l'utilisateur a annulé, ou si rien
/// ne permet de le savoir.
pub fn file_dialog_missing() -> Option<String> {
    dialog_missing(&search_path(), &|mut c| {
        matches!(
            output(&mut c, 64, Instant::now() + PORTAL_LIMIT),
            Ok(Some(_))
        )
    })
}

/// `answers` : la commande rend une réponse, sans erreur.
fn dialog_missing(path: &OsStr, answers: &dyn Fn(Command) -> bool) -> Option<String> {
    if find_tool("zenity", path).is_some() || answers(portal_command(path)?) {
        return None;
    }
    Some(
        "Ce système n'a rien pour choisir un fichier : il faut le portail du bureau \
         (xdg-desktop-portal) ou zenity."
            .into(),
    )
}

const PORTAL_LIMIT: Duration = Duration::from_secs(2);

/// Demande au portail la version de son choix de fichier : une erreur s'il ne sait pas en proposer.
/// Lecture seule, par l'outil de systemd.
fn portal_command(path: &OsStr) -> Option<Command> {
    let mut c = tool_command(find_tool("busctl", path)?);
    c.args(["--user", "--timeout=1", "get-property"])
        .arg("org.freedesktop.portal.Desktop")
        .arg("/org/freedesktop/portal/desktop")
        .args(["org.freedesktop.portal.FileChooser", "version"]);
    Some(c)
}

// ---------------------------------------------------------------------------------------------
// Demande de fin

/// Temps laissé à l'arrêt propre : plus que les bornes de l'application (diffusion, puis réception).
const STOP_LIMIT: Duration = Duration::from_secs(15);

/// Code de sortie quand l'arrêt propre n'a pas abouti dans [`STOP_LIMIT`].
const EXIT_STOP_STUCK: i32 = 4;

/// Appelle `stop`, une fois, quand le système demande la fin (`SIGTERM`), que le terminal se ferme
/// (`SIGHUP`) ou au premier Ctrl+C ; un second Ctrl+C sort aussitôt. Les signaux sont branchés par la
/// bibliothèque du récepteur, qui les traite déjà ainsi pour l'outil en ligne de commande.
pub fn on_stop_request(stop: impl FnOnce() + Send + 'static) -> Result<(), String> {
    watch_stop(stop, STOP_LIMIT)
}

/// [`on_stop_request`], avec sortie forcée `limit` après la demande si l'application est encore là.
fn watch_stop(stop: impl FnOnce() + Send + 'static, limit: Duration) -> Result<(), String> {
    static ASKED: AtomicBool = AtomicBool::new(false);
    vq_webcam_rx::camera::install_ctrl_c(&ASKED)?;
    let watch = move || {
        while !ASKED.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(100));
        }
        stop();
        // Sans cette borne, une application figée ignorerait la demande du système.
        std::thread::sleep(limit);
        eprintln!("erreur : arrêt demandé, application figée ; sortie forcée");
        std::process::exit(EXIT_STOP_STUCK);
    };
    std::thread::Builder::new()
        .name("vq-arret".into())
        .spawn(watch)
        .map(drop)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const LIMIT: Duration = Duration::from_secs(5);

    /// Dossier d'essai neuf, retiré à la fin.
    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Dir {
            let d = std::env::temp_dir().join(format!("vq-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            Dir(d)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Outil factice exécutable `name` dans `dir` : vide, il ne pourrait rien faire même lancé.
    fn tool(dir: &Path, name: &str, mode: u32) -> PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let p = dir.join(name);
        std::fs::write(&p, b"").unwrap();
        std::fs::set_permissions(&p, PermissionsExt::from_mode(mode)).unwrap();
        p
    }

    fn line(c: &Command) -> Vec<OsString> {
        let mut l = vec![c.get_program().to_os_string()];
        l.extend(c.get_args().map(OsStr::to_os_string));
        l
    }

    fn words(w: &[&Path]) -> Vec<OsString> {
        w.iter().map(|p| p.as_os_str().to_os_string()).collect()
    }

    /// Commandes construites, JAMAIS lancées : programme absolu, arguments exacts, adresse et chemin
    /// passés tels quels en un seul argument.
    #[test]
    fn open_commands_are_exact_and_never_go_through_a_shell() {
        let d = Dir::new("ouvrir");
        let (a, b) = (d.0.join("a"), d.0.join("b"));
        let (gio, xdg) = (tool(&a, "gio", 0o755), tool(&b, "xdg-open", 0o755));
        let both = std::env::join_paths([&a, &b]).unwrap();
        let url = "https://example.com/a?b=c&d=$(id);`id`|x";
        let c = web_command(url, &both).unwrap();
        assert_eq!(line(&c), words(&[&xdg, Path::new(url)]));
        let c = web_command(url, a.as_os_str()).unwrap();
        assert_eq!(line(&c), words(&[&gio, Path::new("open"), Path::new(url)]));
        for bad in ["-a", "--help", "file:///etc/hosts", "https://a/ b", "/usr"] {
            assert!(web_command(bad, &both).is_err(), "{bad}");
        }
        let folder = d.0.join("un dossier $(id); --help");
        std::fs::create_dir(&folder).unwrap();
        let c = folder_command(&folder, &both).unwrap();
        assert_eq!(line(&c), words(&[&xdg, &folder]));
        // Un nom relatif devient un chemin absolu, même en forme d'option.
        let c = folder_command(Path::new("."), &both).unwrap();
        assert!(Path::new(&line(&c)[1]).is_absolute());
        for bad in ["--help", "absent"] {
            let e = folder_command(Path::new(bad), &both).unwrap_err();
            assert_eq!(e, "ce dossier n'existe plus");
        }
        // Un fichier à la place du dossier ne serait pas montré, mais ouvert : refusé.
        assert!(folder_command(&xdg, &both).is_err());
        let none = web_command(url, OsStr::new("")).unwrap_err();
        assert!(none.starts_with("aucun outil d'ouverture"), "{none}");
    }

    /// Recherche de l'outil : exécutable seulement, jamais dans un dossier relatif.
    #[test]
    fn tools_are_found_only_as_executables_in_absolute_folders() {
        let d = Dir::new("outils");
        let (a, b) = (d.0.join("a"), d.0.join("b"));
        tool(&a, "xdg-open", 0o644);
        std::fs::create_dir_all(a.join("gio")).unwrap();
        let good = tool(&b, "xdg-open", 0o755);
        let path = std::env::join_paths([&a, &b]).unwrap();
        assert_eq!(find_tool("xdg-open", &path), Some(good));
        assert_eq!(
            find_tool("gio", &path),
            None,
            "un dossier n'est pas un outil"
        );
        // Le même outil, désigné depuis le dossier courant : ignoré, bien que le fichier y soit.
        let up = std::env::current_dir().unwrap().components().count() - 1;
        let relative = PathBuf::from("../".repeat(up)).join(b.strip_prefix("/").unwrap());
        assert!(relative.join("xdg-open").is_file(), "{relative:?}");
        assert_eq!(find_tool("xdg-open", relative.as_os_str()), None);
        assert_eq!(find_tool("sh", OsStr::new("")), None);
        assert!(find_tool("sh", OsStr::new(".:/bin")).is_some_and(|p| p.is_absolute()));
    }

    /// Réponse de l'outil : lue, et dite. Programmes sans effet à sa place.
    #[test]
    fn a_failed_command_is_an_error() {
        let go = |program: &str, args: &[&str], ms: u64| {
            let mut c = Command::new(program);
            c.args(args);
            run(c, Duration::from_millis(ms))
        };
        assert_eq!(go("true", &[], 5_000), Ok(()));
        let e = go("false", &[], 5_000).unwrap_err();
        assert_eq!(e, "l'ouverture a échoué (false, réponse 1)");
        assert!(go("/n_existe/pas", &[], 5_000).is_err());
        // Un outil qui garde la main n'est pas attendu au-delà de la limite.
        let start = Instant::now();
        assert_eq!(go("sleep", &["2"], 100), Ok(()));
        assert!(start.elapsed() < Duration::from_millis(1_500));
        use std::os::unix::process::ExitStatusExt;
        let status = |code: i32| ExitStatus::from_raw(code << 8);
        for (code, why) in [
            (1, "l'ouverture a échoué"),
            (2, "introuvable"),
            (3, "aucune application pour l'ouvrir"),
            (4, "l'ouverture a échoué"),
        ] {
            let e = answer("xdg-open", status(code)).unwrap_err();
            assert_eq!(e, format!("{why} (xdg-open, réponse {code})"));
            crate::plain::assert_plain(&[e], "cause montrée");
        }
        let killed = answer("gio", ExitStatus::from_raw(9)).unwrap_err();
        assert_eq!(killed, "l'ouverture a échoué (gio, interrompu)");
    }

    fn program(name: &str, args: &[&str]) -> Command {
        let mut c = tool_command(name.into());
        c.args(args);
        c
    }

    /// Commande de l'outil de GNOME, JAMAIS lancée : inactivité de la session, et `cat` pour dernière
    /// donnée. Aucun autre outil ne passe pour lui.
    #[test]
    fn the_screen_is_held_only_by_the_gnome_tool() {
        let d = Dir::new("veille");
        for other in ["systemd-inhibit", "kde-inhibit", "xdg-screensaver", "cat"] {
            tool(&d.0, other, 0o755);
        }
        let e = inhibit_command(d.0.as_os_str()).unwrap_err();
        assert!(e.starts_with("gnome-session-inhibit absent"), "{e}");
        let gnome = tool(&d.0, INHIBITOR, 0o755);
        let c = inhibit_command(d.0.as_os_str()).unwrap();
        let mut want = words(&[&gnome]);
        assert!(c.get_args().all(|a| a.as_encoded_bytes().is_ascii()));
        want.extend(
            [
                "--app-id",
                "com.vorqalux.app",
                "--reason",
                "VORQALUX : envoi en cours",
                "--inhibit",
                "idle",
            ]
            .map(OsString::from),
        );
        want.extend(words(&[&d.0.join("cat")]));
        assert_eq!(line(&c), want);
    }

    /// L'accord ne vient que de la ligne renvoyée par la commande tenue. Programmes sans effet à la place
    /// de l'outil : `timeout` lance une commande et l'attend, comme lui.
    #[test]
    fn keep_awake_is_true_only_when_the_held_command_answers() {
        let k = KeepAwake {
            held: hold(program("timeout", &["60", "cat"]), LIMIT).ok(),
        };
        assert!(k.is_active());
        let start = Instant::now();
        drop(k);
        assert!(start.elapsed() < INHIBIT_LIMIT, "fin forcée");
        let short = Duration::from_millis(200);
        for (c, why) in [
            // Refus : l'outil s'arrête sans lancer la commande.
            (program("false", &[]), "refusé par le bureau"),
            (program("true", &[]), "refusé par le bureau"),
            (program("echo", &["autre chose"]), "refusé par le bureau"),
            // Lancé, présent, mais muet.
            (program("sleep", &["20"]), "le bureau ne répond pas"),
        ] {
            let start = Instant::now();
            let e = hold(c, short).map(drop).unwrap_err();
            assert_eq!(e, why);
            // L'attente donnée, et rien de plus : l'outil muet est arrêté aussitôt.
            assert!(start.elapsed() < Duration::from_secs(1), "{why}");
        }
        let absent = hold(program("/n_existe/pas", &[]), short).map(drop);
        assert_eq!(absent, Err(NOT_LAUNCHED.to_string()));
    }

    /// Accord et refus, par des programmes sans effet à la place de l'outil.
    fn accepted() -> Result<Held, String> {
        hold(program("timeout", &["60", "cat"]), LIMIT)
    }

    fn refused() -> Result<Held, String> {
        hold(program("false", &[]), LIMIT)
    }

    /// État neuf (celui de l'application est unique), et réveil qui note ce que l'écran lirait alors.
    fn new_screen() -> (
        &'static ScreenAnswer,
        Arc<dyn Fn() + Send + Sync>,
        mpsc::Receiver<bool>,
    ) {
        let screen: &'static ScreenAnswer = Box::leak(Box::new(ScreenAnswer::new()));
        let (tx, rx) = mpsc::channel();
        let wake = move || {
            let _ = tx.send(screen.may_sleep(|| panic!("réveil avant la réponse")));
        };
        (screen, Arc::new(wake), rx)
    }

    /// Avertissement avant l'émission : outil absent tant que rien n'est connu, puis la réponse du bureau,
    /// lue au réveil de l'écran. Un refus n'est jamais pris pour un accord, ni l'inverse.
    #[test]
    fn the_answer_asked_ahead_redraws_the_screen_and_tells_a_refusal() {
        for (ask, sleeps) in [
            (accepted as fn() -> Result<Held, String>, false),
            (refused, true),
        ] {
            let (screen, wake, woken) = new_screen();
            assert!(screen.may_sleep(|| true));
            assert!(!screen.may_sleep(|| false));
            screen.ask_ahead(ask, &wake);
            assert_eq!(woken.recv_timeout(LIMIT), Ok(sleeps), "réveil de l'écran");
            // Une émission redemande, et sa réponse remplace la précédente.
            assert!(screen.ask_now(refused).is_err());
            assert!(screen.may_sleep(|| false));
            assert!(screen.ask_now(accepted).is_ok());
            assert!(!screen.may_sleep(|| true));
        }
    }

    /// Appelée à chaque image de l'écran Envoyer : une seule demande, pendant l'attente comme après la
    /// réponse.
    #[test]
    fn the_desktop_is_asked_ahead_only_once() {
        let (screen, wake, woken) = new_screen();
        let (asked, count) = mpsc::channel();
        let frame = || {
            let asked = asked.clone();
            let ask = move || {
                asked.send(()).unwrap();
                accepted()
            };
            screen.ask_ahead(ask, &wake);
        };
        (0..5).for_each(|_| frame());
        assert_eq!(woken.recv_timeout(LIMIT), Ok(false));
        (0..5).for_each(|_| frame());
        assert!(woken.recv_timeout(Duration::from_millis(300)).is_err());
        assert_eq!(count.try_iter().count(), 1);
    }

    /// Émission commencée avant la réponse à la demande d'avance : l'interface n'attend pas celle-ci, et la
    /// réponse de l'émission, plus récente, reste.
    #[test]
    fn a_late_answer_never_replaces_the_one_of_a_transmission() {
        for (late, now, sleeps) in [
            (
                refused as fn() -> Result<Held, String>,
                accepted as fn() -> Result<Held, String>,
                false,
            ),
            (accepted, refused, true),
        ] {
            let (screen, wake, woken) = new_screen();
            let (go, gate) = mpsc::channel();
            let ask = move || {
                gate.recv_timeout(LIMIT).expect("interface bloquée");
                late()
            };
            screen.ask_ahead(ask, &wake);
            let held = screen.ask_now(now);
            assert_eq!(screen.may_sleep(|| !sleeps), sleeps);
            go.send(()).unwrap();
            assert_eq!(woken.recv_timeout(LIMIT), Ok(sleeps));
            drop(held);
        }
    }

    /// Ctrl+C dans le terminal ne va qu'au groupe de l'application : chaque outil a le sien.
    #[test]
    fn every_tool_runs_in_its_own_process_group() {
        let mut child = program("sleep", &["20"]).spawn().unwrap();
        let stat = std::fs::read_to_string(format!("/proc/{}/stat", child.id())).unwrap();
        child.kill().unwrap();
        child.wait().unwrap();
        // Après le nom entre parenthèses : état, parent, groupe.
        let group = stat.rsplit(')').next().unwrap().split_whitespace().nth(2);
        assert_eq!(group, Some(child.id().to_string().as_str()));
    }

    const HOLDER: &str = "VQ_ESSAI_VEILLE";

    /// Rôle du processus fils de l'essai suivant ; sans effet dans une suite ordinaire.
    #[test]
    fn holding_child() {
        let Some(file) = std::env::var_os(HOLDER) else {
            return;
        };
        let held = hold(program("timeout", &["60", "cat"]), LIMIT).unwrap();
        let (tmp, file) = (
            PathBuf::from(&file).with_extension("tmp"),
            PathBuf::from(file),
        );
        std::fs::write(&tmp, held.child.id().to_string()).unwrap();
        std::fs::rename(tmp, file).unwrap();
        std::thread::sleep(Duration::from_secs(60));
    }

    /// Application tuée net (`SIGKILL`, aucune destruction jouée) : l'outil et sa commande s'arrêtent
    /// d'eux-mêmes, rien ne garde l'écran allumé.
    #[test]
    fn a_killed_application_leaves_nothing_that_holds_the_screen() {
        let d = Dir::new("orphelin");
        let file = d.0.join("pid");
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "linux_desktop::tests::holding_child"])
            .env(HOLDER, &file)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let start = Instant::now();
        while !file.exists() {
            assert!(start.elapsed() < Duration::from_secs(20), "fils muet");
            std::thread::sleep(Duration::from_millis(10));
        }
        let pid = std::fs::read_to_string(&file).unwrap();
        // Vivant : le processus existe et n'est pas un défunt en attente.
        let alive = || {
            let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
            let state = stat.rsplit(')').next().unwrap().trim_start();
            !state.is_empty() && !state.starts_with('Z')
        };
        assert!(alive());
        child.kill().unwrap();
        child.wait().unwrap();
        let start = Instant::now();
        while alive() {
            assert!(start.elapsed() < LIMIT, "orphelin {pid}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Outil choisi selon la session et ce qui est présent ; texte jamais en argument.
    #[test]
    fn clipboard_commands_are_exact_and_never_carry_the_text() {
        let d = Dir::new("copier");
        let of = |wayland: &'static str| {
            clipboard_commands(&|k| match k {
                "WAYLAND_DISPLAY" => Some(wayland.into()),
                "PATH" => Some(d.0.clone().into_os_string()),
                other => panic!("{other}"),
            })
        };
        let lines = |wayland: bool| {
            let t = of(if wayland { "wayland-0" } else { "" }).unwrap();
            // Relecture répétée pour tous les outils, sauf ceux de Wayland.
            let tool = t.read.get_program().to_string_lossy();
            assert_eq!(t.again, !tool.ends_with("/wl-paste"), "{tool}");
            [line(&t.write), line(&t.read)].map(|l| {
                let words: Vec<String> = l.iter().map(|a| a.to_string_lossy().into()).collect();
                words.join(" ").replace(&format!("{}/", d.0.display()), "")
            })
        };
        let none = of("wayland-0").map(drop).unwrap_err();
        assert!(none.starts_with("aucun outil de presse-papiers"), "{none}");
        crate::plain::assert_plain(&[none], "copie impossible");
        tool(&d.0, "xsel", 0o755);
        assert_eq!(
            lines(true),
            ["xsel --clipboard --input", "xsel --clipboard --output"]
        );
        tool(&d.0, "xclip", 0o755);
        let xclip = [
            "xclip -selection clipboard -in",
            "xclip -selection clipboard -out",
        ];
        assert_eq!(lines(false), xclip);
        // Écrire sans pouvoir relire ne sert à rien : l'outil suivant est pris.
        tool(&d.0, "wl-copy", 0o755);
        assert_eq!(lines(true), xclip);
        tool(&d.0, "wl-paste", 0o755);
        assert_eq!(lines(false), xclip);
        assert_eq!(
            lines(true),
            [
                "wl-copy --type text/plain;charset=utf-8",
                "wl-paste --no-newline --type text/plain;charset=utf-8",
            ]
        );
    }

    /// Copie vers un fichier, par des programmes sans effet sur le bureau : écriture par l'entrée
    /// standard, relecture par la sortie.
    fn copy_to(file: &Path, read: Command, text: &str, limit: Duration) -> Result<(), String> {
        let mut write = program("dd", &["status=none"]);
        write.arg(format!("of={}", file.display()));
        copy(Ok(tools(write, read)), text, limit)
    }

    fn tools(write: Command, read: Command) -> CopyTools {
        CopyTools {
            write,
            read,
            again: true,
        }
    }

    fn cat(file: &Path) -> Command {
        program("cat", &[file.to_str().unwrap()])
    }

    /// Essais seulement (`crate::received`) : ce que laisserait la vraie copie de l'application, avec un
    /// fichier neuf pour presse-papiers ; `None` si la copie est refusée.
    pub(crate) fn copied_to_a_private_file(text: &str) -> Option<String> {
        let d = Dir::new("prive");
        let file = d.0.join("copie");
        copy_to(&file, cat(&file), text, LIMIT).ok()?;
        std::fs::read_to_string(file).ok()
    }

    /// Texte entier ou échec : long, vide, fins de ligne gardées ; U+0000 refusé avant toute écriture ;
    /// relecture courte, longue, en échec, muette, et écriture en échec ou muette.
    #[test]
    fn a_copy_is_done_only_when_the_whole_text_is_read_back() {
        let d = Dir::new("relire");
        let file = d.0.join("copie");
        let long = "é😀\r\n".repeat(8_000);
        for t in [
            "a",
            "Bonjour,\r\nà demain 😀\n",
            "a\u{202E}b\u{FFFD}",
            &long,
            "",
            "fin",
        ] {
            assert_eq!(
                copy_to(&file, cat(&file), t, LIMIT),
                Ok(()),
                "{} octets",
                t.len()
            );
            assert_eq!(std::fs::read(&file).unwrap(), t.as_bytes());
        }
        for t in ["\0", "debut\0fin", "fin\0", "\0debut"] {
            assert!(copy_to(&file, cat(&file), t, LIMIT).is_err(), "{t:?}");
            assert_eq!(std::fs::read(&file).unwrap(), b"fin", "{t:?}");
        }
        let short = Duration::from_millis(300);
        let name = file.to_str().unwrap();
        for (read, args) in [
            ("head", &["-c", "3", name][..]),
            ("cat", &[name, name]),
            // Trop long d'une seule écriture : l'outil réussit, seul le contenu le dit.
            ("printf", &["Texte en trop"]),
            ("true", &[]),
            ("false", &[]),
            ("cat", &[name, "/n_existe/pas"]),
            ("/n_existe/pas", &[]),
        ] {
            let r = copy_to(&file, program(read, args), "Texte", short);
            assert!(r.is_err(), "{read} {args:?}");
        }
        // Écriture en échec : dite, même si une copie d'avant donne le bon texte à relire.
        assert_eq!(copy_to(&file, cat(&file), "Texte", LIMIT), Ok(()));
        let failed = copy(Ok(tools(program("false", &[]), cat(&file))), "Texte", LIMIT);
        assert!(failed.is_err());
        for (write, read) in [
            (program("false", &[]), cat(&file)),
            (program("sleep", &["20"]), cat(&file)),
            (program("true", &[]), program("sleep", &["20"])),
        ] {
            let start = Instant::now();
            assert!(copy(Ok(tools(write, read)), &long, short).is_err());
            assert!(start.elapsed() < LIMIT);
        }
    }

    /// Outil qui rend la main avant de tenir le presse-papiers : l'ancien contenu est d'abord relu, puis
    /// le nouveau. La copie est dite faite, et pas avant que le texte y soit.
    #[test]
    fn a_slow_tool_is_read_again_until_the_text_is_there() {
        const LATE: Duration = Duration::from_millis(400);
        let d = Dir::new("lent");
        let (file, next) = (d.0.join("copie"), d.0.join("suite"));
        std::fs::write(&file, "ancien texte").unwrap();
        std::fs::write(&next, "Texte").unwrap();
        let start = Instant::now();
        let served = {
            let file = file.clone();
            std::thread::spawn(move || {
                std::thread::sleep(LATE);
                std::fs::rename(next, file).unwrap();
            })
        };
        let done = copy(Ok(tools(program("true", &[]), cat(&file))), "Texte", LIMIT);
        assert_eq!(done, Ok(()));
        assert!(start.elapsed() >= LATE);
        served.join().unwrap();
        // Jamais servi : dit à l'échéance, avec ce qui a été vu.
        let e = copy(
            Ok(tools(program("true", &[]), cat(&file))),
            "Autre",
            Duration::from_millis(200),
        );
        assert_eq!(e, Err("le texte relu n'est pas le texte copié".to_string()));
    }

    /// Sous Wayland, une copie manquée lance l'outil de relecture une fois, pas une série pendant 2 s ;
    /// ailleurs, plusieurs fois. Chaque lancement laisse une ligne dans un fichier.
    #[test]
    fn a_failed_copy_is_read_only_once_with_the_wayland_tool() {
        let d = Dir::new("une_fois");
        let runs = |again: bool| {
            let file = d.0.join(format!("lancements_{again}"));
            let mut read = program("dd", &["status=none", "oflag=append", "conv=notrunc"]);
            read.args(["if=/proc/sys/kernel/ostype".into(), {
                let mut of = OsString::from("of=");
                of.push(&file);
                of
            }]);
            let t = CopyTools {
                write: program("true", &[]),
                read,
                again,
            };
            assert!(copy(Ok(t), "Texte", Duration::from_millis(500)).is_err());
            std::fs::read_to_string(file).unwrap().lines().count()
        };
        assert_eq!(runs(false), 1);
        assert!(runs(true) > 1);
    }

    #[test]
    fn a_missing_display_is_said_in_plain_words() {
        let of = |vars: &'static [(&str, &str)]| {
            display_ready(&|k| {
                let found = vars.iter().find(|(n, _)| *n == k);
                found.map(|(_, v)| OsString::from(v))
            })
        };
        assert_eq!(of(&[("DISPLAY", ":0")]), Ok(()));
        assert_eq!(of(&[("DISPLAY", ":0"), ("WAYLAND_DISPLAY", "w")]), Ok(()));
        for vars in [&[][..], &[("DISPLAY", "")]] {
            assert!(of(vars).unwrap_err().contains("aucun serveur d'affichage"));
        }
        let e = of(&[("WAYLAND_DISPLAY", "wayland-0")]).unwrap_err();
        assert!(e.contains("XWayland"), "{e}");
        let other = "autre message".to_string();
        assert_eq!(windowing_error(other.clone()), other);
        let e = windowing_error("os error at x.rs:1: Failed to open connection to X server".into());
        assert!(e.starts_with("le serveur d'affichage ne répond pas"), "{e}");
    }

    /// Choix d'un fichier impossible : dit seulement quand ni le portail ni `zenity` n'est là.
    #[test]
    fn a_missing_file_dialog_is_told_apart_from_a_cancel() {
        let d = Dir::new("choix");
        tool(&d.0, "zenity", 0o755);
        let (with, without) = (d.0.as_os_str(), OsStr::new("/n_existe/pas"));
        assert_eq!(dialog_missing(with, &|_| panic!("zenity suffit")), None);
        // Rien pour interroger le portail : on ne sait pas, on ne dit rien.
        assert_eq!(dialog_missing(without, &|_| false), None);
        let b = d.0.join("bus");
        let busctl = tool(&b, "busctl", 0o755);
        assert_eq!(dialog_missing(b.as_os_str(), &|_| true), None);
        let e = dialog_missing(b.as_os_str(), &|_| false).unwrap();
        crate::plain::assert_plain(&[e], "choix impossible");
        let c = portal_command(b.as_os_str()).unwrap();
        let l = line(&c);
        assert_eq!(l[0], busctl.as_os_str());
        assert_eq!(l[3], "get-property", "lecture seule");
        assert_eq!(l.len(), 8);
    }

    const CHILD: &str = "VQ_ESSAI_ARRET";
    const STUCK: &str = "VQ_ESSAI_ARRET_FIGE";

    /// Rôle du processus fils de l'essai suivant ; sans effet dans une suite ordinaire.
    #[test]
    fn stop_child() {
        let Some(ready) = std::env::var_os(CHILD) else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        if std::env::var_os(STUCK).is_some() {
            // Application figée : la demande est reçue et rien ne la suit.
            watch_stop(|| (), Duration::from_millis(200)).unwrap();
        } else {
            on_stop_request(move || tx.send(()).unwrap()).unwrap();
        }
        std::fs::write(ready, b"").unwrap();
        if rx.recv_timeout(Duration::from_secs(20)).is_ok() {
            std::process::exit(42);
        }
        std::thread::sleep(Duration::from_secs(20));
    }

    /// Fin demandée par le système : l'arrêt propre est demandé, le processus n'est pas tué par le
    /// signal ; s'il ne s'arrête pas de lui-même, il sort de force. `SIGTERM` seul : lancée en
    /// arrière-plan, une suite d'essais ignore les deux autres (`SIGHUP` et Ctrl+C), essayés dans
    /// `apps/webcam-rx/src/linux.rs`.
    #[test]
    fn a_stop_request_reaches_the_application_or_ends_it() {
        let d = Dir::new("arret");
        for (stuck, code) in [(false, 42), (true, EXIT_STOP_STUCK)] {
            let ready = d.0.join(code.to_string());
            let mut child = Command::new(std::env::current_exe().unwrap());
            if stuck {
                child.env(STUCK, "1");
            }
            let mut child = child
                .args(["--exact", "linux_desktop::tests::stop_child"])
                .env(CHILD, &ready)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            let start = Instant::now();
            while !ready.exists() {
                assert!(start.elapsed() < Duration::from_secs(20), "fils muet");
                std::thread::sleep(Duration::from_millis(10));
            }
            let sent = Command::new("kill")
                .args(["-TERM", &child.id().to_string()])
                .status()
                .unwrap();
            assert!(sent.success());
            let start = Instant::now();
            assert_eq!(child.wait().unwrap().code(), Some(code));
            assert!(start.elapsed() < Duration::from_secs(10), "{code}");
        }
    }
}
