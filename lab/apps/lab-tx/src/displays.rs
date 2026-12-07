//! Inventaire des écrans : winit (taille physique, position, échelle DPI) complété par
//! QueryDisplayConfig (fréquence exacte, HDR, GPU de sortie) et le réglage VRR de DirectX.
//! Repris de `apps/desktop/src/displays.rs` (sans dépendance), géométrie lab-frame en plus.

use serde::Serialize;
use vq_lab_core::LabLayout;
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;

use crate::win32;

/// Description d'un écran.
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
    /// Profondeur par canal annoncée par l'écran.
    pub bits_per_channel: Option<u32>,
    /// Identifiants PCI (fabricant, périphérique) du GPU qui pilote cette sortie.
    pub adapter_pci: Option<(u32, u32)>,
}

impl DisplayInfo {
    /// Fréquence retenue : exacte si connue, sinon winit.
    pub fn refresh_hz(&self) -> Option<f64> {
        self.refresh_hz_exact.or(self.refresh_hz_winit)
    }

    /// Libellé court.
    pub fn label(&self) -> String {
        let hz = self
            .refresh_hz()
            .map(|h| format!("{h:.3} Hz").replace('.', ","))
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

    /// Géométrie lab-frame à la résolution physique (module M, zone de données).
    pub fn lab_geometry(&self) -> String {
        match LabLayout::new(self.width, self.height) {
            Ok(l) => format!(
                "lab-frame : module M = {} px, zone de données {}×{} px",
                l.module,
                l.data.x1 - l.data.x0,
                l.data.y1 - l.data.y0
            ),
            Err(e) => format!("lab-frame impossible : {e}"),
        }
    }

    /// Avertissements (HDR, gestion des couleurs, VRR, fréquence dynamique), repris de
    /// l'émetteur `vorqalux-tx` ; ils sont aussi consignés dans le journal d'émission.
    pub fn warnings(&self, vrr: Option<bool>) -> Vec<String> {
        let mut w = Vec::new();
        match self.hdr_enabled {
            Some(true) => w.push(
                "HDR actif sur cet écran : Windows convertit l'image SDR (niveau de blanc SDR), \
                 les niveaux lumineux émis ne sont pas les octets sRGB affichés. Désactivez le \
                 HDR pour une photométrie interprétable."
                    .into(),
            ),
            Some(false) => {}
            None => w.push("État HDR non vérifié (API indisponible).".into()),
        }
        if self.wide_color_enforced == Some(true) {
            w.push(
                "Gestion automatique des couleurs active : l'écran transforme les couleurs \
                 après le tampon d'image (les rampes photométriques le mesurent)."
                    .into(),
            );
        }
        match vrr {
            Some(true) => w.push(
                "Fréquence variable (VRR) activée dans Windows : en plein écran, la cadence \
                 peut suivre l'application. Vérifiez la cadence mesurée ; désactivez la VRR en \
                 cas d'écart."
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
                bits_per_channel: path.and_then(|p| p.bits_per_channel),
                adapter_pci: path.and_then(|p| p.adapter_pci),
            };
            (info, m)
        })
        .collect()
}

#[cfg(windows)]
fn native_id(m: &MonitorHandle) -> String {
    use winit::platform::windows::MonitorHandleExtWindows;
    m.native_id()
}

#[cfg(not(windows))]
fn native_id(m: &MonitorHandle) -> String {
    m.name().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> DisplayInfo {
        DisplayInfo {
            index: 1,
            gdi_name: r"\\.\DISPLAY1".into(),
            friendly_name: String::new(),
            width: 3200,
            height: 2000,
            x: 0,
            y: 0,
            scale_factor: 2.0,
            primary: true,
            refresh_hz_winit: Some(120.0),
            refresh_hz_exact: Some(119.99988),
            signal_vsync_hz: Some(119.99988),
            hdr_enabled: Some(true),
            hdr_supported: Some(true),
            wide_color_enforced: Some(false),
            bits_per_channel: Some(10),
            adapter_pci: Some((0x8086, 0xa788)),
        }
    }

    #[test]
    fn warnings_and_geometry() {
        let d = info();
        let w = d.warnings(None);
        assert!(w.iter().any(|s| s.starts_with("HDR actif")), "{w:?}");
        assert!(w.iter().any(|s| s.contains("VRR")), "{w:?}");
        assert_eq!(d.refresh_hz(), Some(119.99988));
        assert!(
            d.lab_geometry().contains("module M = 20 px"),
            "{}",
            d.lab_geometry()
        );
        assert!(
            d.lab_geometry().contains("2800×1600"),
            "{}",
            d.lab_geometry()
        );
        let mut sdr = info();
        sdr.hdr_enabled = Some(false);
        assert!(sdr.warnings(Some(false)).is_empty());
    }
}
