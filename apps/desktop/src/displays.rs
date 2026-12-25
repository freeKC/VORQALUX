//! Inventaire des écrans : winit (taille physique, position, échelle DPI) complété par
//! QueryDisplayConfig (fréquence exacte, HDR) et le réglage VRR de DirectX.

use serde::Serialize;
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;

use crate::folders::Family;
use crate::layout::max_scale;
use crate::system;

/// Textes de Windows, tels que la version publiée les affiche.
const WINDOWS: bool = matches!(system::FAMILY, Family::Windows);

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
            "{} : {} - {}×{} px physiques, {}, {} {:.0} %{}",
            self.index,
            name,
            self.width,
            self.height,
            hz,
            if WINDOWS {
                "échelle Windows"
            } else {
                "échelle"
            },
            self.scale_factor * 100.0,
            if self.primary { ", principal" } else { "" }
        )
    }

    /// Avertissements affichables (HDR, gestion des couleurs, VRR).
    pub fn warnings(&self, vrr: Option<bool>) -> Vec<String> {
        let mut w = Vec::new();
        match self.hdr_enabled {
            Some(true) => w.push(format!(
                "HDR actif sur cet écran : {} convertit l'image SDR (niveau de blanc SDR), \
                 les niveaux affichés ne seront pas les octets sRGB émis. Désactivez le HDR.",
                system::FAMILY.subject()
            )),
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
            Some(true) => w.push(format!(
                "Fréquence variable (VRR) activée dans {} : en plein écran, la cadence \
                 peut suivre l'application. La cadence mesurée est affichée ; désactivez la VRR \
                 en cas d'écart.",
                system::FAMILY.subject()
            )),
            Some(false) => {}
            None if WINDOWS => w.push(
                "Réglage VRR de Windows non défini : fréquence variable non vérifiée.".into(),
            ),
            None => w.push("Fréquence variable (VRR) non vérifiée.".into()),
        }
        if system::screen_may_sleep() {
            w.push(crate::plain::SCREEN_MAY_SLEEP.into());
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
    let paths = system::display_paths();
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
pub fn native_id(m: &MonitorHandle) -> String {
    system::monitor_id(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Écran d'essai nommé `name` : 3200 × 2000 à 120 Hz, échelle 200 %, principal, HDR actif.
    fn display(name: &str) -> DisplayInfo {
        DisplayInfo {
            index: 0,
            gdi_name: name.into(),
            friendly_name: String::new(),
            width: 3200,
            height: 2000,
            x: 0,
            y: 0,
            scale_factor: 2.0,
            primary: true,
            refresh_hz_winit: Some(120.0),
            refresh_hz_exact: Some(120.0),
            signal_vsync_hz: Some(120.0),
            hdr_enabled: Some(true),
            hdr_supported: Some(true),
            wide_color_enforced: Some(false),
            max_scale: 7,
            adapter_pci: None,
        }
    }

    /// Textes de la version publiée, entiers : libellé d'un écran et avertissements.
    #[cfg(windows)]
    #[test]
    fn windows_texts_are_those_of_the_published_version() {
        let d = display(r"\\.\DISPLAY1");
        assert_eq!(
            d.label(),
            r"0 : \\.\DISPLAY1 - 3200×2000 px physiques, 120,00 Hz, échelle Windows 200 %, principal"
        );
        let hdr = "HDR actif sur cet écran : Windows convertit l'image SDR (niveau de blanc SDR), \
                   les niveaux affichés ne seront pas les octets sRGB émis. Désactivez le HDR.";
        assert_eq!(
            d.warnings(Some(true)),
            [
                hdr,
                "Fréquence variable (VRR) activée dans Windows : en plein écran, la cadence peut \
                 suivre l'application. La cadence mesurée est affichée ; désactivez la VRR en cas \
                 d'écart."
            ]
        );
        assert_eq!(
            d.warnings(None),
            [
                hdr,
                "Réglage VRR de Windows non défini : fréquence variable non vérifiée."
            ]
        );
    }

    /// Hors de Windows, les mêmes textes ne nomment jamais Windows, et ce que winit ne dit pas (HDR,
    /// fréquence variable) est dit non vérifié, pas supposé absent.
    #[cfg(not(windows))]
    #[test]
    fn other_systems_texts_do_not_name_windows() {
        let mut d = display("DP-1");
        assert_eq!(
            d.label(),
            "0 : DP-1 - 3200×2000 px physiques, 120,00 Hz, échelle 200 %, principal"
        );
        for vrr in [None, Some(true)] {
            for w in d.warnings(vrr) {
                assert!(!w.contains("Windows"), "{w}");
            }
        }
        d.hdr_enabled = None;
        let mut expected = vec![
            "État HDR non vérifié (API indisponible).",
            "Fréquence variable (VRR) non vérifiée.",
        ];
        if system::screen_may_sleep() {
            expected.push(crate::plain::SCREEN_MAY_SLEEP);
        }
        assert_eq!(d.warnings(None), expected);
    }
}
