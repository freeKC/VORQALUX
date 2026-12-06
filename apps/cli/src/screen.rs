//! Rendu d'un `FrameState` P0 sur un écran : canvas linéaire du modulateur placé à l'échelle
//! entière au plus proche voisin, centré, fond 0,5 (même placement que `ScreenLayout`).

use vq_phy::profile::{CANVAS_H, CANVAS_W};
use vq_phy::{FrameState, Modulator, ScreenLayout};
use vq_sim::LinearImage;

use crate::common::CliError;

/// Fond extérieur en lumière linéaire (DOSSIER §4.1 : gris neutre).
const BACKGROUND: f32 = 0.5;

/// Modulateur + placement à l'écran.
pub struct ScreenRenderer {
    modulator: Modulator,
    layout: ScreenLayout,
    gray: Vec<u8>,
}

impl ScreenRenderer {
    /// Plus grande échelle entière qui tient dans un écran `w × h` (cas d'un vrai écran).
    pub fn fit(screen_w: u32, screen_h: u32) -> Result<ScreenRenderer, CliError> {
        Ok(Self::with_layout(Modulator::layout(screen_w, screen_h)?))
    }

    /// Échelle imposée avec une marge de `pad` pixels de fond tout autour (export d'images :
    /// la zone calme autour des marqueurs facilite leur détection, comme le bord d'un écran).
    pub fn scaled(scale: u32, pad: u32) -> Result<ScreenRenderer, CliError> {
        let w = CANVAS_W
            .checked_mul(scale)
            .and_then(|v| v.checked_add(pad.checked_mul(2)?))
            .ok_or_else(|| CliError::Usage(format!("échelle {scale} trop grande")))?;
        let h = CANVAS_H
            .checked_mul(scale)
            .and_then(|v| v.checked_add(pad.checked_mul(2)?))
            .ok_or_else(|| CliError::Usage(format!("échelle {scale} trop grande")))?;
        if w > 16_384 || h > 16_384 {
            return Err(CliError::Usage(format!(
                "image {w}x{h} au-delà de 16384 pixels de côté"
            )));
        }
        let layout = ScreenLayout::with_scale(CANVAS_W, CANVAS_H, w, h, scale)?;
        Ok(Self::with_layout(layout))
    }

    fn with_layout(layout: ScreenLayout) -> ScreenRenderer {
        ScreenRenderer {
            modulator: Modulator::new(),
            layout,
            gray: Vec::new(),
        }
    }

    pub fn layout(&self) -> &ScreenLayout {
        &self.layout
    }

    /// Image d'écran en lumière linéaire voulue (entrée du simulateur).
    pub fn linear(&mut self, state: &FrameState) -> Result<LinearImage, CliError> {
        let canvas = self.modulator.render(state);
        let l = &self.layout;
        let (sw, sh) = (l.screen_w as usize, l.screen_h as usize);
        let (cw, ch) = (canvas.width() as usize, canvas.height() as usize);
        let (ox, oy, s) = (l.offset_x as usize, l.offset_y as usize, l.scale as usize);
        let mut data = vec![BACKGROUND; sw * sh];
        for cy in 0..ch {
            let Some(src) = canvas.row(cy as u32) else {
                continue;
            };
            let first = &mut data[(oy + cy * s) * sw..(oy + cy * s + 1) * sw];
            for (cx, &v) in src.iter().enumerate().take(cw) {
                let x0 = ox + cx * s;
                first[x0..x0 + s].fill(v);
            }
            // Les s − 1 lignes suivantes sont des copies exactes de la première.
            let row_start = (oy + cy * s) * sw;
            for k in 1..s {
                let dst = row_start + k * sw;
                data.copy_within(row_start..row_start + sw, dst);
            }
        }
        Ok(LinearImage::new(l.screen_w, l.screen_h, data)?)
    }

    /// Image d'écran en niveaux de gris sRGB 8 bits (ce qu'afficherait l'émetteur).
    pub fn srgb_gray(&mut self, state: &FrameState) -> Result<&[u8], CliError> {
        self.modulator.render(state);
        let len = self
            .layout
            .gray_len()
            .ok_or_else(|| CliError::Other("taille d'image hors limites".into()))?;
        self.gray.resize(len, 0);
        self.modulator.write_gray(&self.layout, &mut self.gray)?;
        Ok(&self.gray)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_matches_canvas_placement() {
        let mut r = ScreenRenderer::fit(1920, 1080).unwrap();
        let state = FrameState::inactive();
        let img = r.linear(&state).unwrap();
        let canvas = vq_phy::modulator::render_canvas(&state);
        let l = *r.layout();
        assert_eq!((l.scale, l.offset_x, l.offset_y), (4, 128, 92));
        assert_eq!(img.get(0, 0), Some(0.5));
        for (cx, cy) in [(0u32, 0u32), (3, 5), (415, 223), (200, 100)] {
            let v = canvas.get(cx, cy).unwrap();
            for (dx, dy) in [(0, 0), (3, 3), (1, 2)] {
                let x = l.offset_x + cx * 4 + dx;
                let y = l.offset_y + cy * 4 + dy;
                assert_eq!(img.get(x, y), Some(v), "({cx},{cy})");
            }
        }
    }

    #[test]
    fn scaled_layout_has_padding() {
        let mut r = ScreenRenderer::scaled(2, 16).unwrap();
        let l = *r.layout();
        assert_eq!((l.screen_w, l.screen_h), (416 * 2 + 32, 224 * 2 + 32));
        assert_eq!((l.offset_x, l.offset_y), (16, 16));
        let g = r.srgb_gray(&FrameState::inactive()).unwrap();
        assert_eq!(g.len(), (l.screen_w * l.screen_h) as usize);
        assert_eq!(g[0], vq_phy::srgb::NEUTRAL_FILL_SRGB8);
    }
}
