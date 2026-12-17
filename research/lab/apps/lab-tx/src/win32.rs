//! Appels Win32 directs (repris de `apps/desktop/src/win32.rs`, sans dépendance vers lui).
//!
//! Chaque fonction exposée est **sûre** : elle encapsule un appel système documenté, vérifie
//! ses résultats et libère ses ressources (DC, bitmaps) avant de rendre la main. Aucun pointeur
//! ne sort de ce module. Appels couverts :
//!
//! * `SetThreadExecutionState` : empêcher la mise en veille pendant l'émission ([`KeepAwake`]) ;
//! * `QueryPerformanceCounter` / `QueryPerformanceFrequency` : horodatage du journal ;
//! * `SetThreadPriority` : priorité du thread de présentation ;
//! * `GetProcessTimes` : temps CPU réel du processus ;
//! * `QueryDisplayConfig` / `DisplayConfigGetDeviceInfo` : fréquence exacte (rationnelle), état
//!   « couleur avancée » (HDR) et GPU qui pilote chaque sortie ;
//! * `RegGetValueW` : réglage global « fréquence d'actualisation variable » de DirectX ;
//! * `GetDC` / `BitBlt` / `GetDIBits` : capture GDI du contenu réel de l'écran (auto-test) ;
//! * `DwmSetWindowAttribute` : coins carrés de la fenêtre d'essai (Windows 11 arrondit les
//!   coins des fenêtres décorées, ce qui masquerait des pixels de la zone cliente).
//!
//! Aucun de ces appels n'ouvre de connexion réseau.
#![allow(unsafe_code)]

use std::time::Duration;

/// Garde RAII : tant qu'elle vit, Windows ne met ni l'écran ni le système en veille.
///
/// L'état est attaché au thread appelant (`ES_CONTINUOUS`) ; la garde doit être créée et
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

/// Valeur courante du compteur de performance (QueryPerformanceCounter), en ticks.
pub fn qpc_now() -> i64 {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Performance::QueryPerformanceCounter;
        let mut v = 0i64;
        // SAFETY : pointeur vers un i64 local valide ; ne peut pas échouer depuis Windows XP.
        unsafe {
            QueryPerformanceCounter(&mut v);
        }
        v
    }
    #[cfg(not(windows))]
    {
        use std::sync::OnceLock;
        use std::time::Instant;
        static T0: OnceLock<Instant> = OnceLock::new();
        T0.get_or_init(Instant::now).elapsed().as_nanos() as i64
    }
}

/// Fréquence du compteur de performance (ticks par seconde).
pub fn qpc_frequency() -> i64 {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Performance::QueryPerformanceFrequency;
        let mut f = 0i64;
        // SAFETY : pointeur vers un i64 local valide.
        unsafe {
            QueryPerformanceFrequency(&mut f);
        }
        f
    }
    #[cfg(not(windows))]
    1_000_000_000
}

/// Monte la priorité du thread appelant à « la plus haute » (classe de processus normale).
/// Retourne vrai si l'appel a réussi.
pub fn raise_current_thread_priority() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
        };
        // SAFETY : pseudo-handle du thread courant, constante documentée.
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) != 0 }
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
    /// Couleur avancée (HDR) prise en charge par l'écran.
    pub advanced_color_supported: Option<bool>,
    /// Couleur avancée (HDR) active.
    pub advanced_color_enabled: Option<bool>,
    /// Gestion automatique des couleurs / gamut étendu imposé en SDR.
    pub wide_color_enforced: Option<bool>,
    /// Profondeur par canal annoncée.
    pub bits_per_channel: Option<u32>,
    /// Identifiants PCI (fabricant, périphérique) de la carte graphique qui pilote la sortie.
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

#[cfg_attr(not(windows), allow(dead_code))]
fn rational(num: u32, den: u32) -> Option<f64> {
    (den != 0 && num != 0).then(|| f64::from(num) / f64::from(den))
}

#[cfg_attr(not(windows), allow(dead_code))]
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
        DISPLAYCONFIG_MODE_INFO_TYPE_TARGET, DISPLAYCONFIG_PATH_INFO,
        DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME, QDC_ONLY_ACTIVE_PATHS,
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
        if unsafe { DisplayConfigGetDeviceInfo(&mut src.header) } != 0 {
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
        // SAFETY (union des index de mode) : sans QDC_VIRTUAL_MODE_AWARE, `modeInfoIdx` est la
        // vue valide de l'union cible.
        let tgt_idx = unsafe { p.targetInfo.Anonymous.modeInfoIdx };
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

/// Demande à DWM de ne pas arrondir les coins de la fenêtre `hwnd` (Windows 11). Sans effet
/// sur les versions qui ne connaissent pas l'attribut. Retourne vrai si l'appel a réussi.
pub fn disable_rounded_corners(hwnd: isize) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
        };
        let pref = DWMWCP_DONOTROUND;
        // SAFETY : `hwnd` est la fenêtre vivante de ce processus (fournie par winit) ; l'attribut
        // pointe vers un entier local de la taille annoncée.
        let hr = unsafe {
            DwmSetWindowAttribute(
                hwnd as *mut core::ffi::c_void,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                (&pref as *const i32).cast(),
                std::mem::size_of::<i32>() as u32,
            )
        };
        hr >= 0
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        false
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qpc_is_monotonic() {
        let f = qpc_frequency();
        assert!(f > 0);
        let a = qpc_now();
        std::thread::sleep(Duration::from_millis(5));
        let b = qpc_now();
        let dt = (b - a) as f64 / f as f64;
        assert!(dt > 0.004 && dt < 1.0, "{dt}");
    }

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

    #[test]
    fn keep_awake_roundtrip() {
        let k = KeepAwake::new();
        assert!(k.is_active());
        drop(k);
    }
}
