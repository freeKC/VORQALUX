//! Icône de l'application : le « V » du kit graphique (`assets/brand/app-icon-dark.png`,
//! 512 × 512, fond Deep Space à coins arrondis), embarqué dans le binaire et posé à l'exécution
//! sur chaque fenêtre de l'application : petite icône (barre de titre) de [`SMALL`] pixels et
//! grande icône (barre des tâches, Alt+Tab) de [`BIG`] pixels, réduites par moyenne de zone.
//!
//! L'icône du fichier `.exe` dans l'Explorateur est une ressource Windows posée à la
//! construction par `build.rs` (même image), seulement si le compilateur de ressources de
//! l'outillage Windows est présent ; sinon le binaire est construit sans elle.

use std::sync::OnceLock;

use winit::window::{Icon, WindowAttributes};

use crate::icon_pixels::{decode, downscale};

/// Image source (PNG RGBA 8 bits).
pub const PNG: &[u8] = include_bytes!("../../../assets/brand/app-icon-dark.png");
/// Côté de la petite icône (barre de titre).
pub const SMALL: u32 = 32;
/// Côté de la grande icône (barre des tâches, Alt+Tab).
pub const BIG: u32 = 64;

/// Petite et grande icônes (RGBA), décodées une fois ; `None` si l'image embarquée est
/// illisible (la fenêtre garde alors l'icône par défaut).
fn icons() -> Option<&'static (Vec<u8>, Vec<u8>)> {
    static ICONS: OnceLock<Option<(Vec<u8>, Vec<u8>)>> = OnceLock::new();
    ICONS
        .get_or_init(|| {
            let (w, h, rgba) = decode(PNG).ok()?;
            Some((downscale(&rgba, w, h, SMALL), downscale(&rgba, w, h, BIG)))
        })
        .as_ref()
}

/// Attributs d'une fenêtre avec l'icône de l'application (barre de titre et, sous Windows,
/// barre des tâches).
pub fn with_icons(attrs: WindowAttributes) -> WindowAttributes {
    let Some((small, big)) = icons() else {
        return attrs;
    };
    let attrs = attrs.with_window_icon(Icon::from_rgba(small.clone(), SMALL, SMALL).ok());
    #[cfg(windows)]
    {
        use winit::platform::windows::WindowAttributesExtWindows;
        attrs.with_taskbar_icon(Icon::from_rgba(big.clone(), BIG, BIG).ok())
    }
    #[cfg(not(windows))]
    {
        let _ = big;
        attrs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// L'image embarquée est celle du kit (512 × 512, coins transparents, fond Deep Space
    /// opaque au centre) ; les réductions gardent fond et coins ; les icônes sont acceptées.
    #[test]
    fn embedded_brand_icon_decodes_and_scales() {
        let (w, h, rgba) = decode(PNG).unwrap();
        assert_eq!((w, h, rgba.len()), (512, 512, 512 * 512 * 4));
        assert_eq!(rgba[3], 0, "coin transparent");
        let deep = crate::brand::DEEP_SPACE;
        for size in [SMALL, BIG] {
            let s = downscale(&rgba, w, h, size);
            assert_eq!(s.len(), (size * size * 4) as usize);
            assert_eq!(s[3], 0, "coin transparent ({size})");
            // Haut du fond, au-dessus du V (rangées 0 à 140 de 512) : Deep Space opaque.
            let at = |x: u32, y: u32| {
                let i = ((y * size + x) * 4) as usize;
                [s[i], s[i + 1], s[i + 2], s[i + 3]]
            };
            let p = at(size / 2, size / 10);
            assert_eq!(p[3], 255, "{size} : {p:?}");
            for (v, r) in [(p[0], deep.r()), (p[1], deep.g()), (p[2], deep.b())] {
                assert!(v.abs_diff(r) <= 2, "{size} : {p:?}");
            }
            assert!(Icon::from_rgba(s, size, size).is_ok());
        }
        let a = with_icons(WindowAttributes::default());
        assert!(a.window_icon.is_some());
    }
}
