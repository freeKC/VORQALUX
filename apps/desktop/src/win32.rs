//! Appels Win32 directs, seul endroit du programme où `unsafe` est autorisé.
//!
//! Chaque fonction exposée est **sûre** : elle encapsule un appel système documenté, vérifie
//! ses résultats et libère ses ressources (DC, bitmaps) avant de rendre la main. Aucun pointeur
//! ne sort de ce module. Les appels couverts :
//!
//! * `SetThreadExecutionState` : empêcher la mise en veille de l'écran pendant la diffusion,
//!   restaurer à la sortie ([`KeepAwake`]) ;
//! * `AttachConsole` / `CreateFileW("CONOUT$")` / `SetStdHandle` : rendre la sortie console
//!   utilisable en mode CLI alors que le binaire est lié au sous-système Windows ;
//! * `GetProcessTimes` : temps CPU réel du processus (mesures) ;
//! * `SetThreadPriority` : priorité des fils de présentation et de pré-calcul du profil rapide ;
//! * `QueryPerformanceCounter` / `QueryPerformanceFrequency` : horloge monotone des journaux
//!   d'émission (même base que les outils de présentation Windows) ;
//! * `QueryDisplayConfig` / `DisplayConfigGetDeviceInfo` : fréquence exacte (rationnelle) et
//!   état « couleur avancée » (HDR) de chaque écran actif ;
//! * `RegGetValueW` : réglage global « fréquence d'actualisation variable » de DirectX ;
//! * `GetDC` / `BitBlt` / `GetDIBits` : capture GDI du contenu réel de l'écran (auto-test) ;
//! * `OpenClipboard` / `EmptyClipboard` / `SetClipboardData` : « Copier » d'un texte ou d'un
//!   lien reçu ([`set_clipboard_text`], sur un geste seulement : ADR 0019) ;
//! * `ShellExecuteW` (verbe `open`) : « Ouvrir le lien » d'un lien reçu ([`open_web_address`],
//!   sur un geste seulement, adresse revalidée par le cœur juste avant : ADR 0019).
//!
//! Aucun de ces appels n'ouvre de connexion réseau ; `ShellExecuteW` confie l'adresse au
//! navigateur choisi par l'utilisateur, qui, lui, la charge.
#![allow(unsafe_code)]

use std::time::Duration;

use vorqalux_tx::runtime::{TxPlatform, TxSoftware, TxThread};

/// Garde RAII : tant qu'elle vit, Windows ne met ni l'écran ni le système en veille.
///
/// L'état est attaché au thread appelant (`ES_CONTINUOUS`) ; la garde doit donc être créée et
/// détruite sur le même thread (le thread principal de la boucle d'événements).
pub struct KeepAwake {
    active: bool,
    // Non `Send` : l'état d'exécution est propre au thread qui l'a posé.
    _not_send: std::marker::PhantomData<*const ()>,
}

impl KeepAwake {
    /// Demande l'affichage permanent. `active` est faux si l'appel a échoué.
    pub fn new() -> KeepAwake {
        #[cfg(windows)]
        {
            use windows_sys::Win32::System::Power::{
                SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
            };
            // SAFETY : fonction sans pointeur ; un retour nul signale l'échec.
            let prev = unsafe {
                SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED)
            };
            KeepAwake {
                active: prev != 0,
                _not_send: std::marker::PhantomData,
            }
        }
        #[cfg(not(windows))]
        KeepAwake {
            active: false,
            _not_send: std::marker::PhantomData,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }
}

impl Drop for KeepAwake {
    fn drop(&mut self) {
        #[cfg(windows)]
        if self.active {
            use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS};
            // SAFETY : `ES_CONTINUOUS` seul efface les exigences posées par `new`.
            unsafe {
                SetThreadExecutionState(ES_CONTINUOUS);
            }
        }
    }
}

/// Raccorde le processus (sous-système Windows) à la console de son parent, si elle existe,
/// et redirige stdout/stderr vers elle quand ils ne sont pas déjà redirigés (tube, fichier).
/// Retourne vrai si une console a été attachée.
pub fn attach_parent_console() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::Storage::FileSystem::{
            CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        };
        use windows_sys::Win32::System::Console::{
            AttachConsole, GetStdHandle, SetStdHandle, ATTACH_PARENT_PROCESS, STD_ERROR_HANDLE,
            STD_OUTPUT_HANDLE,
        };
        let valid =
            |h: windows_sys::Win32::Foundation::HANDLE| !h.is_null() && h != INVALID_HANDLE_VALUE;
        // SAFETY : appels sans pointeur, ou avec une chaîne UTF-16 terminée par NUL qui vit
        // pendant l'appel ; les handles obtenus restent ouverts pour la durée du processus.
        unsafe {
            // Handles déjà hérités (tube de Git Bash, redirection vers un fichier) : on les garde.
            let out_ok = valid(GetStdHandle(STD_OUTPUT_HANDLE));
            let err_ok = valid(GetStdHandle(STD_ERROR_HANDLE));
            if out_ok && err_ok {
                return false;
            }
            if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
                return false;
            }
            let name: Vec<u16> = "CONOUT$\0".encode_utf16().collect();
            let con = CreateFileW(
                name.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                std::ptr::null_mut(),
            );
            if valid(con) {
                if !out_ok {
                    SetStdHandle(STD_OUTPUT_HANDLE, con);
                }
                if !err_ok {
                    SetStdHandle(STD_ERROR_HANDLE, con);
                }
            }
            true
        }
    }
    #[cfg(not(windows))]
    false
}

/// Temps CPU cumulé du processus (noyau + utilisateur).
pub fn process_cpu_time() -> Option<Duration> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
        let mut c = FILETIME::default();
        let mut e = FILETIME::default();
        let mut k = FILETIME::default();
        let mut u = FILETIME::default();
        // SAFETY : quatre FILETIME locaux valides ; pseudo-handle du processus courant.
        let ok = unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u) };
        if ok == 0 {
            return None;
        }
        let ticks = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
        // Unités de 100 ns.
        Some(Duration::from_nanos(
            (ticks(k) + ticks(u)).saturating_mul(100),
        ))
    }
    #[cfg(not(windows))]
    None
}

/// Priorité du thread appelant (profil rapide FF1, lot L5) : `highest` = « la plus haute »
/// (présentation), sinon « au-dessus de la normale » (pré-calcul). Rend vrai si l'appel a
/// réussi ; best effort, jamais bloquant, sans effet hors Windows.
pub fn raise_current_thread_priority(highest: bool) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
            THREAD_PRIORITY_HIGHEST,
        };
        let p = if highest {
            THREAD_PRIORITY_HIGHEST
        } else {
            THREAD_PRIORITY_ABOVE_NORMAL
        };
        // SAFETY : pseudo-handle du thread courant, aucun pointeur.
        unsafe { SetThreadPriority(GetCurrentThread(), p) != 0 }
    }
    #[cfg(not(windows))]
    {
        let _ = highest;
        false
    }
}

/// Fréquence du compteur de performance (Hz), lue une fois. `None` hors Windows ou si l'appel
/// échoue (impossible depuis Windows XP d'après la documentation).
pub fn qpc_frequency() -> Option<u64> {
    #[cfg(windows)]
    {
        use std::sync::OnceLock;
        use windows_sys::Win32::System::Performance::QueryPerformanceFrequency;
        static FREQ: OnceLock<Option<u64>> = OnceLock::new();
        *FREQ.get_or_init(|| {
            let mut f = 0i64;
            // SAFETY : un entier local valide.
            let ok = unsafe { QueryPerformanceFrequency(&mut f) } != 0;
            (ok && f > 0).then_some(f as u64)
        })
    }
    #[cfg(not(windows))]
    None
}

/// Horloge monotone en nanosecondes : `QueryPerformanceCounter` converti par sa fréquence.
/// Hors Windows (ou en cas d'échec) : temps écoulé depuis le premier appel, par `Instant`.
/// Sans allocation, utilisable à chaque présentation.
pub fn qpc_ns() -> u64 {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Performance::QueryPerformanceCounter;
        if let Some(freq) = qpc_frequency() {
            let mut c = 0i64;
            // SAFETY : un entier local valide.
            if unsafe { QueryPerformanceCounter(&mut c) } != 0 && c >= 0 {
                return (u128::from(c as u64) * 1_000_000_000 / u128::from(freq)) as u64;
            }
        }
    }
    use std::sync::OnceLock;
    static ORIGIN: OnceLock<std::time::Instant> = OnceLock::new();
    ORIGIN
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_nanos() as u64
}

/// Services de l'émetteur Windows injectés dans le runtime d'émission (étape MIG-8b), seule
/// valeur passée à ses points d'entrée par l'application : horloge [`qpc_ns`] (celle que lisent
/// aussi les boucles de présentation, d'où une base commune pour `lead_ms`), fréquence
/// [`qpc_frequency`] et libellé des journaux, priorité « au-dessus de la normale » des fils de
/// pré-calcul et de rendu, identité du binaire (nom `vorqalux` depuis IND-I2-13, `vorqalux-tx`
/// avant ; pas celui du paquet `vorqalux-desktop` ; version du paquet).
pub const TX_PLATFORM: TxPlatform = TxPlatform {
    now_ns: qpc_ns,
    frequency_hz: qpc_frequency,
    clock_label: "QueryPerformanceCounter (ns)",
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

/// Description d'un chemin d'affichage actif (QueryDisplayConfig).
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayPath {
    /// Nom GDI de la source, ex. `\\.\DISPLAY1` (identique à `MonitorHandle::native_id`).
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

/// Extrait `VEN_xxxx` et `DEV_xxxx` (hexadécimal) d'un chemin de périphérique PCI.
pub fn parse_pci_ids(path: &str) -> Option<(u32, u32)> {
    let up = path.to_ascii_uppercase();
    let hex_after = |tag: &str| {
        let i = up.find(tag)? + tag.len();
        u32::from_str_radix(up.get(i..i + 4)?, 16).ok()
    };
    Some((hex_after("VEN_")?, hex_after("DEV_")?))
}

fn rational(num: u32, den: u32) -> Option<f64> {
    (den != 0 && num != 0).then(|| f64::from(num) / f64::from(den))
}

fn wide_to_string(w: &[u16]) -> String {
    let end = w.iter().position(|&c| c == 0).unwrap_or(w.len());
    String::from_utf16_lossy(&w[..end])
}

/// Chemins d'affichage actifs. Vide si l'API échoue.
pub fn display_paths() -> Vec<DisplayPath> {
    #[cfg(windows)]
    {
        display_paths_impl().unwrap_or_default()
    }
    #[cfg(not(windows))]
    Vec::new()
}

#[cfg(windows)]
fn display_paths_impl() -> Option<Vec<DisplayPath>> {
    use windows_sys::Win32::Devices::Display::{
        DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig,
        DISPLAYCONFIG_ADAPTER_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_ADAPTER_NAME,
        DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
        DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO, DISPLAYCONFIG_MODE_INFO,
        DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE, DISPLAYCONFIG_MODE_INFO_TYPE_TARGET,
        DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
        DISPLAYCONFIG_TARGET_DEVICE_NAME, QDC_ONLY_ACTIVE_PATHS,
    };
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;

    let mut n_paths = 0u32;
    let mut n_modes = 0u32;
    // SAFETY : deux compteurs locaux valides.
    let rc =
        unsafe { GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n_paths, &mut n_modes) };
    if rc != ERROR_SUCCESS {
        return None;
    }
    let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); n_paths as usize];
    let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); n_modes as usize];
    // SAFETY : tableaux de la taille annoncée ; l'API met à jour les compteurs.
    let rc = unsafe {
        QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut n_paths,
            paths.as_mut_ptr(),
            &mut n_modes,
            modes.as_mut_ptr(),
            std::ptr::null_mut(),
        )
    };
    if rc != ERROR_SUCCESS {
        return None;
    }
    paths.truncate(n_paths as usize);
    modes.truncate(n_modes as usize);

    let mut out = Vec::with_capacity(paths.len());
    for p in &paths {
        let mut src = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
        src.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
        src.header.size = std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
        src.header.adapterId = p.sourceInfo.adapterId;
        src.header.id = p.sourceInfo.id;
        // SAFETY : la structure commence par l'en-tête dont `size` décrit la taille réelle.
        let ok_src = unsafe { DisplayConfigGetDeviceInfo(&mut src.header) } == 0;
        if !ok_src {
            continue;
        }
        let mut tgt = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
        tgt.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
        tgt.header.size = std::mem::size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
        tgt.header.adapterId = p.targetInfo.adapterId;
        tgt.header.id = p.targetInfo.id;
        // SAFETY : idem.
        let friendly = if unsafe { DisplayConfigGetDeviceInfo(&mut tgt.header) } == 0 {
            wide_to_string(&tgt.monitorFriendlyDeviceName)
        } else {
            String::new()
        };
        let mut adapter = DISPLAYCONFIG_ADAPTER_NAME::default();
        adapter.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_ADAPTER_NAME;
        adapter.header.size = std::mem::size_of::<DISPLAYCONFIG_ADAPTER_NAME>() as u32;
        adapter.header.adapterId = p.targetInfo.adapterId;
        // SAFETY : idem.
        let adapter_pci = if unsafe { DisplayConfigGetDeviceInfo(&mut adapter.header) } == 0 {
            parse_pci_ids(&wide_to_string(&adapter.adapterDevicePath))
        } else {
            None
        };
        let mut color = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO::default();
        color.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO;
        color.header.size = std::mem::size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>() as u32;
        color.header.adapterId = p.targetInfo.adapterId;
        color.header.id = p.targetInfo.id;
        // SAFETY : idem.
        let color_ok = unsafe { DisplayConfigGetDeviceInfo(&mut color.header) } == 0;
        // SAFETY : lecture de l'union sous sa forme entière (champ de bits documenté).
        let bits = unsafe { color.Anonymous.value };

        // SAFETY (unions des index de mode) : sans QDC_VIRTUAL_MODE_AWARE, `modeInfoIdx` est
        // la vue valide des unions source/cible.
        let (src_idx, tgt_idx) = unsafe {
            (
                p.sourceInfo.Anonymous.modeInfoIdx,
                p.targetInfo.Anonymous.modeInfoIdx,
            )
        };
        let source_rect = modes.get(src_idx as usize).and_then(|m| {
            (m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE).then(|| {
                // SAFETY : `infoType` indique que l'union contient un mode source.
                let s = unsafe { m.Anonymous.sourceMode };
                (s.position.x, s.position.y, s.width, s.height)
            })
        });
        let signal_vsync_hz = modes.get(tgt_idx as usize).and_then(|m| {
            (m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_TARGET).then(|| {
                // SAFETY : `infoType` indique que l'union contient un mode cible.
                let t = unsafe { m.Anonymous.targetMode };
                rational(
                    t.targetVideoSignalInfo.vSyncFreq.Numerator,
                    t.targetVideoSignalInfo.vSyncFreq.Denominator,
                )
            })?
        });
        out.push(DisplayPath {
            gdi_name: wide_to_string(&src.viewGdiDeviceName),
            friendly_name: friendly,
            target_refresh_hz: rational(
                p.targetInfo.refreshRate.Numerator,
                p.targetInfo.refreshRate.Denominator,
            ),
            signal_vsync_hz,
            source_rect,
            advanced_color_supported: color_ok.then_some(bits & 1 != 0),
            advanced_color_enabled: color_ok.then_some(bits & 2 != 0),
            wide_color_enforced: color_ok.then_some(bits & 4 != 0),
            bits_per_channel: color_ok.then_some(color.bitsPerColorChannel),
            adapter_pci,
        });
    }
    Some(out)
}

/// Réglage DirectX « fréquence d'actualisation variable » (VRROptimizeEnable) de
/// l'utilisateur : `Some(true/false)` s'il est défini, `None` sinon.
pub fn vrr_user_setting() -> Option<bool> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Registry::{
            RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ,
        };
        let key: Vec<u16> = "Software\\Microsoft\\DirectX\\UserGpuPreferences\0"
            .encode_utf16()
            .collect();
        let value: Vec<u16> = "DirectXUserGlobalSettings\0".encode_utf16().collect();
        let mut buf = vec![0u16; 2048];
        let mut bytes = (buf.len() * 2) as u32;
        // SAFETY : chaînes terminées par NUL ; tampon de `bytes` octets.
        let rc = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buf.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        if rc != 0 {
            return None;
        }
        let s = wide_to_string(&buf[..(bytes as usize / 2).min(buf.len())]);
        s.split(';').find_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            (k.trim() == "VRROptimizeEnable").then(|| v.trim() == "1")
        })
    }
    #[cfg(not(windows))]
    None
}

/// Capture GDI d'un rectangle du bureau virtuel (pixels physiques ; le processus doit être
/// « per-monitor DPI aware », ce que winit configure). Retourne des pixels BGRA, lignes de haut
/// en bas, `w * h * 4` octets.
pub fn capture_screen_bgra(x: i32, y: i32, w: u32, h: u32) -> Result<Vec<u8>, String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Graphics::Gdi::{
            BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
            GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
            DIB_RGB_COLORS, SRCCOPY,
        };
        if w == 0 || h == 0 || w > 32_768 || h > 32_768 {
            return Err(format!("rectangle de capture invalide {w}x{h}"));
        }
        let (wi, hi) = (w as i32, h as i32);
        let mut out = vec![0u8; w as usize * h as usize * 4];
        // SAFETY : chaque ressource GDI créée est libérée sur tous les chemins ; `out` a la
        // taille exacte décrite par l'en-tête BITMAPINFO (32 bits, descendant).
        unsafe {
            let screen = GetDC(std::ptr::null_mut());
            if screen.is_null() {
                return Err("GetDC(NULL) a échoué".into());
            }
            let mem = CreateCompatibleDC(screen);
            if mem.is_null() {
                ReleaseDC(std::ptr::null_mut(), screen);
                return Err("CreateCompatibleDC a échoué".into());
            }
            let bmp = CreateCompatibleBitmap(screen, wi, hi);
            if bmp.is_null() {
                DeleteDC(mem);
                ReleaseDC(std::ptr::null_mut(), screen);
                return Err("CreateCompatibleBitmap a échoué".into());
            }
            let old = SelectObject(mem, bmp);
            let blt = BitBlt(mem, 0, 0, wi, hi, screen, x, y, SRCCOPY);
            SelectObject(mem, old);
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: wi,
                    biHeight: -hi, // négatif : lignes de haut en bas
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            let lines = if blt != 0 {
                GetDIBits(
                    mem,
                    bmp,
                    0,
                    h,
                    out.as_mut_ptr().cast(),
                    &mut info,
                    DIB_RGB_COLORS,
                )
            } else {
                0
            };
            DeleteObject(bmp);
            DeleteDC(mem);
            ReleaseDC(std::ptr::null_mut(), screen);
            if blt == 0 {
                return Err("BitBlt a échoué".into());
            }
            if lines != hi {
                return Err(format!("GetDIBits : {lines} lignes sur {h}"));
            }
        }
        Ok(out)
    }
    #[cfg(not(windows))]
    {
        let _ = (x, y, w, h);
        Err("capture d'écran disponible sous Windows uniquement".into())
    }
}

/// `text` au format `CF_UNICODETEXT` : unités UTF-16 terminées par un zéro. `None` si le texte
/// contient U+0000 : ce format s'arrête au premier, la copie serait coupée sans que rien ne le
/// dise. Seule source de ce que [`set_clipboard_text`] écrit.
pub fn clipboard_units(text: &str) -> Option<Vec<u16>> {
    (!text.contains('\0')).then(|| text.encode_utf16().chain(std::iter::once(0)).collect())
}

/// Met `text` dans le presse-papiers de Windows (format `CF_UNICODETEXT`) ; `owner` : fenêtre
/// de l'application (`HWND`), propriétaire du presse-papiers. Vrai si le texte entier y est ;
/// faux, sans toucher au presse-papiers, si le texte contient U+0000 ([`clipboard_units`]), si la
/// fenêtre est inconnue (`SetClipboardData` échouerait une fois le presse-papiers vidé) ou si la
/// mémoire manque. Le bloc est prêt avant l'ouverture du presse-papiers, qui est refermé sur tous
/// les chemins ; la mémoire n'est libérée ici que si le système ne l'a pas prise.
/// À n'appeler que dans le gestionnaire d'un geste (`crate::received`).
// Jamais appelée par une construction d'essai (`received::SystemGestures`).
#[cfg_attr(test, allow(dead_code))]
pub fn set_clipboard_text(owner: Option<isize>, text: &str) -> bool {
    let (Some(owner), Some(wide)) = (owner, clipboard_units(text)) else {
        return false;
    };
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::GlobalFree;
        use windows_sys::Win32::System::DataExchange::{
            CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
        };
        use windows_sys::Win32::System::Memory::{
            GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE,
        };
        // Format standard du texte Unicode (winuser.h), défini ici pour ne pas tirer une
        // fonctionnalité de plus de windows-sys.
        const CF_UNICODETEXT: u32 = 13;
        let bytes = wide.len() * 2;
        let hwnd = owner as windows_sys::Win32::Foundation::HWND;
        // SAFETY : le bloc alloué fait `bytes` octets, la copie en écrit exactement `bytes` ; un
        // `OpenClipboard` réussi est suivi de `CloseClipboard` ; après un `SetClipboardData`
        // réussi, le bloc appartient au système (pas de `GlobalFree`), sinon il est libéré ici.
        unsafe {
            let mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
            if mem.is_null() {
                return false;
            }
            let p = GlobalLock(mem).cast::<u16>();
            if p.is_null() {
                GlobalFree(mem);
                return false;
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
            GlobalUnlock(mem);
            // Le presse-papiers peut être tenu un instant par une autre application.
            let mut opened = false;
            for _ in 0..10 {
                if OpenClipboard(hwnd) != 0 {
                    opened = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            let ok =
                opened && EmptyClipboard() != 0 && !SetClipboardData(CF_UNICODETEXT, mem).is_null();
            if opened {
                CloseClipboard();
            }
            if !ok {
                GlobalFree(mem);
            }
            ok
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (owner, wide);
        false
    }
}

/// Garde de la frontière avec le système, plus large que la règle du cœur et qui ne la remplace
/// pas (la règle est `vorqalux_rx::delivered::parse_link`, rappelée dans le geste par
/// `crate::received`) : seule une chaîne qui commence par `http://` ou `https://` et n'est faite
/// que de caractères ASCII visibles autres que le guillemet droit est confiée au système. Sans
/// blanc ni guillemet, l'adresse reste un seul argument quand le système la place dans la ligne
/// de commande du navigateur.
pub fn launchable_web_address(url: &str) -> bool {
    (url.starts_with("http://") || url.starts_with("https://"))
        && url.bytes().all(|b| (0x21..=0x7E).contains(&b) && b != b'"')
}

/// Demande confiée à `ShellExecuteW` : le verbe et le fichier, rien d'autre. Il n'existe pas de
/// champ pour les paramètres ni pour le dossier : ils sont toujours nuls dans l'appel.
#[derive(Debug, PartialEq, Eq)]
pub struct ShellOpen {
    /// Toujours `open`.
    pub verb: &'static str,
    /// L'adresse, telle quelle (passée en `lpFile`).
    pub file: String,
}

/// Seule fabrique de la demande de [`open_web_address`] : `None` si `url` ne passe pas
/// [`launchable_web_address`] ; sinon le verbe `open` et l'adresse inchangée.
pub fn shell_open_request(url: &str) -> Option<ShellOpen> {
    launchable_web_address(url).then(|| ShellOpen {
        verb: "open",
        file: url.to_string(),
    })
}

/// Ouvre `url` dans le navigateur par défaut : `ShellExecuteW`, verbe `open`, l'adresse comme
/// seul fichier, AUCUN paramètre, aucun dossier, aucun interpréteur de commandes (pas de
/// `cmd /c start`, où `&` enchaînerait une commande et `%VAR%` serait développé), aucune
/// substitution de variables d'environnement. La demande vient de [`shell_open_request`] :
/// toute chaîne qui ne passe pas [`launchable_web_address`] est refusée (faux, sans appel).
/// Vrai si le système a pris l'adresse. À n'appeler que dans le gestionnaire du geste « Ouvrir
/// le lien », avec l'adresse que le cœur vient de revalider (`crate::received::CheckedUrl`).
// Jamais appelée par une construction d'essai (`received::SystemGestures`).
#[cfg_attr(test, allow(dead_code))]
pub fn open_web_address(url: &str) -> bool {
    let Some(req) = shell_open_request(url) else {
        return false;
    };
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let verb: Vec<u16> = req.verb.encode_utf16().chain(std::iter::once(0)).collect();
        let file: Vec<u16> = req.file.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY : chaînes larges terminées par un zéro, vivantes pendant l'appel ; paramètres
        // et dossier nuls ; aucune fenêtre parente (le navigateur s'ouvre à part).
        let r = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        // Valeur > 32 : réussite (convention documentée de ShellExecute).
        r as isize > 32
    }
    #[cfg(not(windows))]
    {
        let _ = req;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_time_increases() {
        let a = process_cpu_time().expect("GetProcessTimes");
        let mut x = 0u64;
        for i in 0..20_000_000u64 {
            x = x.wrapping_mul(31).wrapping_add(i);
        }
        std::hint::black_box(x);
        let b = process_cpu_time().expect("GetProcessTimes");
        assert!(b >= a);
    }

    #[test]
    fn qpc_is_monotonic_and_tracks_instant() {
        assert!(qpc_frequency().is_some_and(|f| f > 0));
        let t = std::time::Instant::now();
        let a = qpc_ns();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let b = qpc_ns();
        let dt = t.elapsed().as_nanos() as u64;
        assert!(b > a);
        // Même base de temps que `Instant` (QPC sous Windows) : écart borné.
        assert!(
            b - a >= 19_000_000 && b - a <= dt + 1_000_000,
            "{a} {b} {dt}"
        );
    }

    /// Plateforme passée au runtime d'émission par l'application (MIG-8b) : son horloge est
    /// QPC (lectures successives à moins d'1 ms de [`qpc_ns`] dans les deux ordres ; une horloge
    /// « depuis le premier appel » s'en écarterait de tout le temps de fonctionnement de la
    /// machine), sa fréquence celle de QPC, son crochet relève la priorité du fil appelant.
    #[test]
    fn tx_platform_is_qpc_and_raises_priority() {
        let a = (TX_PLATFORM.now_ns)();
        let b = qpc_ns();
        assert!(b >= a && b - a < 1_000_000, "{a} {b}");
        let c = qpc_ns();
        let d = (TX_PLATFORM.now_ns)();
        assert!(d >= c && d - c < 1_000_000, "{c} {d}");
        assert_eq!((TX_PLATFORM.frequency_hz)(), qpc_frequency());
        // Libellé et identité écrits dans les journaux avant l'injection, inchangés.
        assert_eq!(TX_PLATFORM.clock_label, "QueryPerformanceCounter (ns)");
        assert_eq!(TX_PLATFORM.software.name, "vorqalux");
        assert_eq!(TX_PLATFORM.software.version, env!("CARGO_PKG_VERSION"));
        // Sur un fil à part, pour ne pas changer la priorité du fil du test.
        let raised = std::thread::spawn(|| (TX_PLATFORM.on_thread_start)(TxThread::Render))
            .join()
            .unwrap();
        assert_eq!(raised, cfg!(windows));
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
        // L'application est bien lue (main.rs, win32.rs et les modules d'interface).
        assert!(app_files >= 2, "{app_files}");
    }

    #[test]
    fn display_paths_are_listed() {
        // Poste de développement : au moins un écran actif, avec un nom GDI.
        let paths = display_paths();
        assert!(!paths.is_empty());
        assert!(paths.iter().all(|p| p.gdi_name.starts_with("\\\\.\\")));
    }

    #[test]
    fn pci_ids() {
        assert_eq!(
            parse_pci_ids(r"\?\PCI#VEN_10DE&DEV_28E0&SUBSYS_0B111028&REV_A1#4&2#{5b45201d}"),
            Some((0x10de, 0x28e0))
        );
        assert_eq!(parse_pci_ids("ROOT#DISPLAY#0000"), None);
    }

    /// Garde de la frontière de « Ouvrir le lien » (essai pur : `ShellExecuteW` n'est jamais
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

    #[test]
    fn keep_awake_roundtrip() {
        let k = KeepAwake::new();
        assert!(k.is_active());
        drop(k);
    }
}
