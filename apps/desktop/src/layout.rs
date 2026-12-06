//! Placement du canvas P0 sur l'écran physique et bandeau d'informations dans la marge.
//!
//! Un texel de sous-cellule = `scale` × `scale` pixels PHYSIQUES (entier), canvas centré, fond
//! gris neutre 0,5. L'échelle par défaut est la plus grande qui laisse au moins
//! [`MIN_MARGIN_PX`] pixels de fond de chaque côté (zone calme autour des marqueurs) :
//! 7 sur 3200 × 2000, 4 sur 1920 × 1080.

use vq_phy::profile::{Rect, CANVAS_H, CANVAS_W, SUB};
use vq_phy::{LayoutError, ScreenLayout};

/// Marge minimale de fond autour du canvas (pixels physiques).
pub const MIN_MARGIN_PX: u32 = 16;
/// Hauteur minimale d'un bandeau d'informations exploitable (pixels physiques).
pub const MIN_BAND_PX: u32 = 28;

/// Placement complet d'une diffusion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub layout: ScreenLayout,
    /// Bandeau d'informations sous le canvas, s'il y a la place ; jamais sur le canvas.
    pub info_band: Option<Rect>,
}

/// Plus grande échelle entière qui fait tenir le canvas avec la marge minimale.
pub fn max_scale(screen_w: u32, screen_h: u32) -> u32 {
    let avail_w = screen_w.saturating_sub(2 * MIN_MARGIN_PX);
    let avail_h = screen_h.saturating_sub(2 * MIN_MARGIN_PX);
    (avail_w / CANVAS_W).min(avail_h / CANVAS_H)
}

impl Placement {
    /// `scale = None` : échelle maximale ; sinon échelle imposée (≤ maximale).
    pub fn new(screen_w: u32, screen_h: u32, scale: Option<u32>) -> Result<Placement, LayoutError> {
        let max = max_scale(screen_w, screen_h);
        let scale = scale.unwrap_or(max);
        if scale == 0 || scale > max {
            return Err(LayoutError::ScreenTooSmall {
                screen_w,
                screen_h,
                canvas_w: CANVAS_W,
                canvas_h: CANVAS_H,
            });
        }
        let layout = ScreenLayout::with_scale(CANVAS_W, CANVAS_H, screen_w, screen_h, scale)?;
        Ok(Placement {
            layout,
            info_band: info_band(&layout),
        })
    }

    /// Taille d'une macro-cellule à l'écran (pixels physiques).
    #[cfg(test)]
    pub fn macro_cell_px(&self) -> u32 {
        self.layout.scale * SUB
    }

    /// Le pixel physique (x, y) appartient-il au bandeau d'informations ?
    pub fn in_band(&self, x: u32, y: u32) -> bool {
        self.info_band
            .is_some_and(|b| x >= b.x && x < b.x + b.w && y >= b.y && y < b.y + b.h)
    }
}

/// Bandeau dans la marge inférieure : séparé du canvas par au moins deux macro-cellules de
/// fond (zone calme des marqueurs), aligné sur la largeur du canvas.
fn info_band(l: &ScreenLayout) -> Option<Rect> {
    let canvas = l.canvas_rect();
    let bottom = canvas.y + canvas.h;
    let margin = l.screen_h - bottom;
    let gap = (2 * l.scale * SUB).max(margin / 4);
    let y0 = bottom + gap;
    let y1 = l.screen_h.saturating_sub(4);
    if y1 <= y0 || y1 - y0 < MIN_BAND_PX {
        return None;
    }
    Some(Rect {
        x: canvas.x,
        y: y0,
        w: canvas.w,
        h: y1 - y0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_of_real_screens() {
        assert_eq!(max_scale(3200, 2000), 7);
        assert_eq!(max_scale(1920, 1080), 4);
        assert_eq!(max_scale(2560, 1440), 6);
        assert_eq!(max_scale(1366, 768), 3);
        assert_eq!(max_scale(400, 200), 0);
        let p = Placement::new(3200, 2000, None).unwrap();
        assert_eq!(p.layout.scale, 7);
        assert_eq!((p.layout.offset_x, p.layout.offset_y), (144, 216));
        assert_eq!(p.macro_cell_px(), 14);
        let p = Placement::new(1920, 1080, None).unwrap();
        assert_eq!(
            (p.layout.scale, p.layout.offset_x, p.layout.offset_y),
            (4, 128, 92)
        );
        assert!(Placement::new(1920, 1080, Some(5)).is_err());
        assert!(Placement::new(1920, 1080, Some(0)).is_err());
        let p = Placement::new(1920, 1080, Some(2)).unwrap();
        assert_eq!(p.layout.scale, 2);
    }

    #[test]
    fn band_is_below_canvas_and_inside_screen() {
        for (w, h, s) in [
            (3200, 2000, None),
            (1920, 1080, None),
            (1920, 1080, Some(3)),
        ] {
            let p = Placement::new(w, h, s).unwrap();
            let c = p.layout.canvas_rect();
            let b = p.info_band.expect("bandeau");
            assert!(b.y >= c.y + c.h + 2 * p.macro_cell_px());
            assert!(b.y + b.h <= h);
            assert!(b.h >= MIN_BAND_PX);
            assert!(!p.in_band(c.x, c.y + c.h - 1));
            assert!(p.in_band(b.x, b.y));
        }
        // 1920 × 1080 à l'échelle 4 : marge de 92 px → bandeau 92 - 23 - 4 = 65 px.
        let p = Placement::new(1920, 1080, None).unwrap();
        let b = p.info_band.unwrap();
        assert_eq!((b.y, b.h), (988 + 23, 1076 - 1011));
        // Écran tout juste assez grand : pas de bandeau.
        let p = Placement::new(416 + 32, 224 + 32, None).unwrap();
        assert_eq!(p.info_band, None);
    }
}
