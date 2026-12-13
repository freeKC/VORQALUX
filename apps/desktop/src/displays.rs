//! Inventaire des écrans : winit (taille physique, position, échelle DPI) complété par
//! QueryDisplayConfig (fréquence exacte, HDR) et le réglage VRR de DirectX.

use serde::Serialize;
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;

use crate::layout::max_scale;
use crate::win32;

/// Description d'un écran, telle qu'affichée et utilisée pour la diffusion.
#[derive(Debug, Clone, Serialize)]
pub struct DisplayInfo {
    /// Index dans l'ordre d'énumération (option `--display N`).
    pub index: usize,
    /// Nom GDI (`\\.\DISPLAY1`).
    pub gdi_name: String,
    /// Nom du moniteur (EDID) si connu.
    pub friendly_name: String,
    /// Résolution physique.
    pub width: u32,
    pub height: u32,
    /// Position dans le bureau virtuel, pixels physiques.
    pub x: i32,
    pub y: i32,
    /// Facteur de mise à l'échelle Windows (2,0 = 200 %).
    pub scale_factor: f64,
    pub primary: bool,
    /// Fréquence annoncée par winit (EnumDisplaySettings, entière) en Hz.
    pub refresh_hz_winit: Option<f64>,
    /// Fréquence rationnelle exacte de la cible (QueryDisplayConfig) en Hz.
    pub refresh_hz_exact: Option<f64>,
    /// Fréquence verticale du signal vidéo (QueryDisplayConfig) en Hz.
    pub signal_vsync_hz: Option<f64>,
    /// HDR (« couleur avancée ») actif ; `None` = non vérifiable.
    pub hdr_enabled: Option<bool>,
    pub hdr_supported: Option<bool>,
    /// Gestion automatique des couleurs (gamut étendu en SDR) imposée.
    pub wide_color_enforced: Option<bool>,
    /// Échelle entière maximale du canvas P0 (marge minimale comprise).
    pub max_scale: u32,
    /// Identifiants PCI (fabricant, périphérique) du GPU qui pilote cette sortie.
    pub adapter_pci: Option<(u32, u32)>,
}

impl DisplayInfo {
    /// Fréquence retenue pour les tenues : exacte si connue, sinon winit.
    pub fn refresh_hz(&self) -> Option<f64> {
        self.refresh_hz_exact.or(self.refresh_hz_winit)
    }

    /// Libellé court pour les listes.
    pub fn label(&self) -> String {
        let hz = self
            .refresh_hz()
            .map(|h| format!("{h:.2} Hz").replace('.', ","))
            .unwrap_or_else(|| "fréquence inconnue".into());
        let name = if self.friendly_name.is_empty() {
            self.gdi_name.clone()
        } else {
            format!("{} ({})", self.friendly_name, self.gdi_name)
        };
        format!(
            "{} : {} - {}×{} px physiques, {}, échelle Windows {:.0} %{}",
            self.index,
            name,
            self.width,
            self.height,
            hz,
            self.scale_factor * 100.0,
            if self.primary { ", principal" } else { "" }
        )
    }

    /// Avertissements affichables (HDR, gestion des couleurs, VRR).
    pub fn warnings(&self, vrr: Option<bool>) -> Vec<String> {
        let mut w = Vec::new();
        match self.hdr_enabled {
            Some(true) => w.push(
                "HDR actif sur cet écran : Windows convertit l'image SDR (niveau de blanc SDR), \
                 les niveaux affichés ne seront pas les octets sRGB émis. Désactivez le HDR."
                    .into(),
            ),
            Some(false) => {}
            None => w.push("État HDR non vérifié (API indisponible).".into()),
        }
        if self.wide_color_enforced == Some(true) {
            w.push(
                "Gestion automatique des couleurs active : l'écran transforme les couleurs \
                 après le tampon d'image (mesurer la LUT côté récepteur)."
                    .into(),
            );
        }
        match vrr {
            Some(true) => w.push(
                "Fréquence variable (VRR) activée dans Windows : en plein écran, la cadence \
                 peut suivre l'application. La cadence mesurée est affichée ; désactivez la VRR \
                 en cas d'écart."
                    .into(),
            ),
            Some(false) => {}
            None => w.push(
                "Réglage VRR de Windows non défini : fréquence variable non vérifiée.".into(),
            ),
        }
        if let (Some(t), Some(s)) = (self.refresh_hz_exact, self.signal_vsync_hz) {
            if (t - s).abs() > 0.05 * t {
                w.push(format!(
                    "Fréquence de la cible ({t:.2} Hz) différente du signal ({s:.2} Hz) : \
                     fréquence dynamique probable."
                ));
            }
        }
        w
    }
}

/// Inventaire des écrans actifs (à appeler sur le thread de la boucle d'événements).
pub fn enumerate(event_loop: &ActiveEventLoop) -> Vec<(DisplayInfo, MonitorHandle)> {
    let paths = win32::display_paths();
    let primary = event_loop.primary_monitor();
    event_loop
        .available_monitors()
        .enumerate()
        .map(|(index, m)| {
            let gdi_name = native_id(&m);
            let path = paths.iter().find(|p| p.gdi_name == gdi_name);
            let size = m.size();
            let pos = m.position();
            let info = DisplayInfo {
                index,
                friendly_name: path.map(|p| p.friendly_name.clone()).unwrap_or_default(),
                gdi_name,
                width: size.width,
                height: size.height,
                x: pos.x,
                y: pos.y,
                scale_factor: m.scale_factor(),
                primary: primary.as_ref() == Some(&m),
                refresh_hz_winit: m
                    .refresh_rate_millihertz()
                    .map(|mhz| f64::from(mhz) / 1000.0),
                refresh_hz_exact: path.and_then(|p| p.target_refresh_hz),
                signal_vsync_hz: path.and_then(|p| p.signal_vsync_hz),
                // « Couleur avancée » active = HDR, sauf si le gamut étendu est imposé (gestion
                // automatique des couleurs en SDR).
                hdr_enabled: path.and_then(|p| {
                    Some(p.advanced_color_enabled? && !p.wide_color_enforced.unwrap_or(false))
                }),
                hdr_supported: path.and_then(|p| p.advanced_color_supported),
                wide_color_enforced: path.and_then(|p| p.wide_color_enforced),
                max_scale: max_scale(size.width, size.height),
                adapter_pci: path.and_then(|p| p.adapter_pci),
            };
            (info, m)
        })
        .collect()
}

/// Écran d'émission du parcours simple : celui dont le nom GDI est `current` (l'écran où se
/// trouve la fenêtre de l'application), sinon l'écran principal, sinon le premier énuméré.
pub fn auto_display(displays: &[DisplayInfo], current: Option<&str>) -> usize {
    current
        .and_then(|g| displays.iter().find(|d| d.gdi_name == g))
        .or_else(|| displays.iter().find(|d| d.primary))
        .or_else(|| displays.first())
        .map_or(0, |d| d.index)
}

/// Identifiant natif d'un écran (nom GDI sous Windows), celui de [`DisplayInfo::gdi_name`].
#[cfg(windows)]
pub fn native_id(m: &MonitorHandle) -> String {
    use winit::platform::windows::MonitorHandleExtWindows;
    m.native_id()
}

#[cfg(not(windows))]
pub fn native_id(m: &MonitorHandle) -> String {
    m.name().unwrap_or_default()
}
