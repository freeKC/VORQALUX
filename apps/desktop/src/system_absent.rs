//! Réalisation ABSENTE de la frontière avec le système ([`crate::system`], qui en fixe le contrat) :
//! tout système qui n'a pas la sienne (IND-I2-15, IND-I2-16). `macos.rs` et `linux_desktop.rs` en
//! reprennent ce qu'ils ne réalisent pas eux-mêmes. Elle compile et
//! refuse clairement (sous Linux : « pas encore disponible sous Linux »), sans rien simuler ; ce qui
//! a un équivalent portable exact l'emploie (horloge `Instant`, nom d'écran de winit, ouverture
//! simple d'un fichier). Aucun code non sûr. Compilée aussi dans les essais sous Windows, pour que
//! le contrat soit contrôlé des deux côtés.

use std::path::Path;
use std::time::Duration;

use winit::monitor::MonitorHandle;
use winit::window::{Icon, Window, WindowAttributes};

use crate::folders::Family;
use crate::system::{instant_ns, unavailable, DisplayPath, INSTANT_LABEL};

/// Règles de dossiers et textes : macOS, sinon la norme XDG (Linux et les autres).
pub const FAMILY: Family = if cfg!(target_os = "macos") {
    Family::MacOs
} else {
    Family::Xdg
};

/// Moteur graphique à demander, activé pour sa seule cible par le manifeste. Linux : Vulkan
/// (IND-I2-41). macOS : Metal (IND-I2-46).
pub const GRAPHICS: wgpu::Backends = if cfg!(target_os = "macos") {
    wgpu::Backends::METAL
} else {
    wgpu::Backends::VULKAN
};

/// Horloge de [`now_ns`], telle que les journaux d'émission la nomment.
pub const CLOCK_LABEL: &str = INSTANT_LABEL;

/// L'écran peut s'éteindre pendant une émission : l'application le dit avant de commencer.
pub const KEEPS_SCREEN_ON: bool = false;

/// Garde sans effet : l'écran peut s'éteindre, et [`KeepAwake::is_active`] le dit.
pub struct KeepAwake {
    // Non `Send`, comme sous Windows : la garde reste sur le fil qui l'a créée.
    _not_send: std::marker::PhantomData<*const ()>,
}

impl KeepAwake {
    pub fn new() -> KeepAwake {
        KeepAwake {
            _not_send: std::marker::PhantomData,
        }
    }

    /// Toujours faux.
    pub fn is_active(&self) -> bool {
        false
    }
}

/// Rien à contrôler ici.
pub fn windowing_ready() -> Result<(), String> {
    Ok(())
}

/// Sans objet : la console du parent est déjà celle du processus.
pub fn attach_parent_console() -> bool {
    false
}

pub fn process_cpu_time() -> Option<Duration> {
    None
}

pub fn raise_current_thread_priority(_highest: bool) -> bool {
    false
}

/// `Instant` ne dit pas la fréquence de son compteur.
pub fn clock_frequency_hz() -> Option<u64> {
    None
}

pub fn now_ns() -> u64 {
    instant_ns()
}

/// Rien de plus que ce que winit dit déjà.
pub fn display_paths() -> Vec<DisplayPath> {
    Vec::new()
}

pub fn vrr_user_setting() -> Option<bool> {
    None
}

pub fn capture_screen_bgra(_x: i32, _y: i32, _w: u32, _h: u32) -> Result<Vec<u8>, String> {
    Err(unavailable("capture d'écran"))
}

/// À n'appeler que dans le gestionnaire d'un geste (`crate::received`).
pub fn set_clipboard_text(_owner: Option<isize>, _text: &str) -> Result<(), String> {
    Err(unavailable("presse-papiers"))
}

/// À n'appeler que dans le gestionnaire d'un geste (`crate::received`).
pub fn open_web_address(_url: &str) -> Result<(), String> {
    Err(unavailable("ouverture d'un lien"))
}

pub fn open_folder(_dir: &Path) -> Result<(), String> {
    Err(unavailable("ouverture d'un dossier"))
}

/// Ouverture simple : ce système n'exclut pas les écrivains. L'appelant ne doit se fier qu'aux
/// octets qu'il a lus.
pub fn open_without_writers(path: &Path) -> std::io::Result<std::fs::File> {
    std::fs::OpenOptions::new().read(true).open(path)
}

/// Nom que winit donne à l'écran.
pub fn monitor_id(m: &MonitorHandle) -> String {
    m.name().unwrap_or_default()
}

/// Aucune poignée utile : [`set_clipboard_text`] n'en emploie pas.
pub fn window_id(_window: &Window) -> Option<isize> {
    None
}

/// Pas de grande icône distincte : la petite, déjà posée, sert partout.
pub fn with_taskbar_icon(attrs: WindowAttributes, _icon: Option<Icon>) -> WindowAttributes {
    attrs
}
