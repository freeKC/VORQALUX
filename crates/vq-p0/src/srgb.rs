//! Conversion sRGB 8 bits et placement à l'écran au plus proche voisin.
//!
//! Le modulateur travaille en lumière linéaire ; la conversion vers sRGB se fait **une seule
//! fois**, au niveau du canvas (une valeur par sous-cellule), jamais sur des pixels déjà
//! encodés en gamma. Le placement à l'écran ne fait ensuite que répliquer des octets : facteur
//! d'échelle entier, plus proche voisin, aucune interpolation, aucun antialiasing. Le GPU doit
//! donc recevoir une texture déjà encodée sRGB dans un format **non** sRGB (`R8Unorm` ou
//! `Rgba8Unorm`) échantillonnée en `Nearest`, faute de quoi le gamma serait appliqué deux fois.
//!
//! Formule : IEC 61966-2-1, `s = 12,92·v` si `v ≤ 0,0031308`, sinon `1,055·v^(1/2,4) − 0,055`,
//! calculée en `f64`, puis quantification `floor(255·s + 0,5)` (arrondi au plus proche, moitié
//! vers le haut, identique à l'oracle Python).

use std::sync::OnceLock;

use thiserror::Error;

/// Gris neutre 0,5 linéaire en sRGB 8 bits, utilisé pour le fond extérieur à la zone rendue.
pub const NEUTRAL_FILL_SRGB8: u8 = 188;

/// Erreurs de placement à l'écran.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum LayoutError {
    /// Le canvas ne tient pas, même à l'échelle 1.
    #[error("écran {screen_w}x{screen_h} trop petit pour un canvas {canvas_w}x{canvas_h}")]
    ScreenTooSmall {
        /// Largeur d'écran.
        screen_w: u32,
        /// Hauteur d'écran.
        screen_h: u32,
        /// Largeur de canvas.
        canvas_w: u32,
        /// Hauteur de canvas.
        canvas_h: u32,
    },
    /// Dimension nulle ou facteur d'échelle nul.
    #[error("dimension ou facteur d'échelle nul")]
    Empty,
    /// Débordement arithmétique sur une taille.
    #[error("taille hors limites")]
    Overflow,
    /// Tampon source ou destination de taille incorrecte.
    #[error("tampon de {actual} octets, {expected} attendus")]
    BufferSize {
        /// Taille attendue.
        expected: usize,
        /// Taille fournie.
        actual: usize,
    },
}

/// Conversion exacte d'une luminance linéaire en sRGB normalisé (0..1). Les valeurs hors
/// [0, 1] sont bornées ; NaN donne 0.
pub fn linear_to_srgb(v: f64) -> f64 {
    let v = if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
    if v <= 0.003_130_8 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// Quantification 8 bits de [`linear_to_srgb`].
pub fn linear_to_srgb8(v: f64) -> u8 {
    // La valeur est dans [0, 255,5) : la conversion ne peut pas déborder.
    (linear_to_srgb(v) * 255.0 + 0.5).floor().min(255.0) as u8
}

/// Table sRGB 8 bits des 1001 niveaux en millièmes (le modulateur ne produit que ceux-là).
pub fn srgb8_table() -> &'static [u8; 1001] {
    static TABLE: OnceLock<[u8; 1001]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t = [0u8; 1001];
        for (m, out) in t.iter_mut().enumerate() {
            *out = linear_to_srgb8(m as f64 / 1000.0);
        }
        t
    })
}

/// sRGB 8 bits d'un niveau en millièmes (borné à 1000).
pub fn srgb8_of_milli(milli: u16) -> u8 {
    srgb8_table()[usize::from(milli.min(1000))]
}

/// Placement entier et centré d'un canvas sur un écran.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenLayout {
    /// Largeur de l'écran (pixels).
    pub screen_w: u32,
    /// Hauteur de l'écran (pixels).
    pub screen_h: u32,
    /// Largeur du canvas (unités du canvas).
    pub canvas_w: u32,
    /// Hauteur du canvas.
    pub canvas_h: u32,
    /// Pixels écran par unité de canvas (entier ≥ 1).
    pub scale: u32,
    /// Décalage horizontal du canvas mis à l'échelle (centrage, arrondi vers la gauche).
    pub offset_x: u32,
    /// Décalage vertical (centrage, arrondi vers le haut).
    pub offset_y: u32,
}

impl ScreenLayout {
    /// Plus grand facteur entier qui fait tenir le canvas dans l'écran, centré.
    pub fn fit(
        canvas_w: u32,
        canvas_h: u32,
        screen_w: u32,
        screen_h: u32,
    ) -> Result<Self, LayoutError> {
        if canvas_w == 0 || canvas_h == 0 || screen_w == 0 || screen_h == 0 {
            return Err(LayoutError::Empty);
        }
        let scale = (screen_w / canvas_w).min(screen_h / canvas_h);
        if scale == 0 {
            return Err(LayoutError::ScreenTooSmall {
                screen_w,
                screen_h,
                canvas_w,
                canvas_h,
            });
        }
        Self::with_scale(canvas_w, canvas_h, screen_w, screen_h, scale)
    }

    /// Facteur imposé, centré ; erreur si le canvas déborde.
    pub fn with_scale(
        canvas_w: u32,
        canvas_h: u32,
        screen_w: u32,
        screen_h: u32,
        scale: u32,
    ) -> Result<Self, LayoutError> {
        if canvas_w == 0 || canvas_h == 0 || screen_w == 0 || screen_h == 0 || scale == 0 {
            return Err(LayoutError::Empty);
        }
        let w = canvas_w.checked_mul(scale).ok_or(LayoutError::Overflow)?;
        let h = canvas_h.checked_mul(scale).ok_or(LayoutError::Overflow)?;
        if w > screen_w || h > screen_h {
            return Err(LayoutError::ScreenTooSmall {
                screen_w,
                screen_h,
                canvas_w,
                canvas_h,
            });
        }
        // Les tailles de tampons doivent tenir dans l'espace d'adressage.
        let layout = ScreenLayout {
            screen_w,
            screen_h,
            canvas_w,
            canvas_h,
            scale,
            offset_x: (screen_w - w) / 2,
            offset_y: (screen_h - h) / 2,
        };
        layout.rgba_len().ok_or(LayoutError::Overflow)?;
        Ok(layout)
    }

    /// Taille d'une image écran en niveaux de gris (1 octet par pixel).
    pub fn gray_len(&self) -> Option<usize> {
        usize::try_from(self.screen_w)
            .ok()?
            .checked_mul(usize::try_from(self.screen_h).ok()?)
    }

    /// Taille d'une image écran RGBA8.
    pub fn rgba_len(&self) -> Option<usize> {
        self.gray_len()?.checked_mul(4)
    }

    /// Emprise écran (pixels) du canvas mis à l'échelle.
    pub fn canvas_rect(&self) -> crate::profile::Rect {
        crate::profile::Rect {
            x: self.offset_x,
            y: self.offset_y,
            w: self.canvas_w * self.scale,
            h: self.canvas_h * self.scale,
        }
    }

    /// Point écran continu correspondant au point continu `(x, y)` du canvas.
    pub fn canvas_to_screen(&self, x: f64, y: f64) -> (f64, f64) {
        let s = f64::from(self.scale);
        (
            f64::from(self.offset_x) + s * x,
            f64::from(self.offset_y) + s * y,
        )
    }

    fn check(&self, src: &[u8], out: &[u8], bpp: usize) -> Result<(), LayoutError> {
        let src_len = usize::try_from(self.canvas_w)
            .ok()
            .and_then(|w| w.checked_mul(usize::try_from(self.canvas_h).ok()?))
            .ok_or(LayoutError::Overflow)?;
        if src.len() != src_len {
            return Err(LayoutError::BufferSize {
                expected: src_len,
                actual: src.len(),
            });
        }
        let out_len = self
            .gray_len()
            .and_then(|n| n.checked_mul(bpp))
            .ok_or(LayoutError::Overflow)?;
        if out.len() != out_len {
            return Err(LayoutError::BufferSize {
                expected: out_len,
                actual: out.len(),
            });
        }
        Ok(())
    }

    /// Écrit l'écran complet en niveaux de gris : `src` = canvas sRGB 8 bits
    /// (`canvas_w × canvas_h`), `out` = `screen_w × screen_h`, fond extérieur 0,5 linéaire.
    pub fn blit_gray(&self, src: &[u8], out: &mut [u8]) -> Result<(), LayoutError> {
        self.check(src, out, 1)?;
        self.blit::<1>(src, out, |g| [g]);
        Ok(())
    }

    /// Même chose en RGBA8 (R = G = B = gris sRGB, A = 255), prêt pour une texture
    /// `Rgba8Unorm` (surtout pas `Rgba8UnormSrgb`).
    pub fn blit_rgba(&self, src: &[u8], out: &mut [u8]) -> Result<(), LayoutError> {
        self.check(src, out, 4)?;
        self.blit::<4>(src, out, |g| [g, g, g, 255]);
        Ok(())
    }

    /// Tailles validées par `check` : les indices ci-dessous restent dans les tampons.
    fn blit<const BPP: usize>(&self, src: &[u8], out: &mut [u8], px: impl Fn(u8) -> [u8; BPP]) {
        let fill = px(NEUTRAL_FILL_SRGB8);
        let sw = self.screen_w as usize;
        let row_bytes = sw * BPP;
        let scale = self.scale as usize;
        let (cw, ch) = (self.canvas_w as usize, self.canvas_h as usize);
        let (ox, oy) = (self.offset_x as usize, self.offset_y as usize);
        let y_end = oy + ch * scale;
        let x0 = ox * BPP;
        let x1 = (ox + cw * scale) * BPP;
        for (y, row) in out.chunks_exact_mut(row_bytes).enumerate() {
            if y < oy || y >= y_end {
                fill_pixels(row, &fill);
                continue;
            }
            let rel = y - oy;
            if rel % scale != 0 {
                continue; // recopiée plus bas depuis la première ligne du groupe
            }
            fill_pixels(&mut row[..x0], &fill);
            fill_pixels(&mut row[x1..], &fill);
            let src_row = &src[(rel / scale) * cw..(rel / scale + 1) * cw];
            for (dst, &g) in row[x0..x1].chunks_exact_mut(scale * BPP).zip(src_row) {
                fill_pixels(dst, &px(g));
            }
        }
        // Réplication verticale par copies de lignes entières (memcpy).
        for cy in 0..ch {
            let first = (oy + cy * scale) * row_bytes;
            for r in 1..scale {
                let dst = first + r * row_bytes;
                out.copy_within(first..first + row_bytes, dst);
            }
        }
    }
}

fn fill_pixels<const BPP: usize>(dst: &mut [u8], px: &[u8; BPP]) {
    if BPP == 1 {
        // Cas gris : `fill` se compile en memset, nettement plus rapide que des copies d'un octet.
        dst.fill(px[0]);
        return;
    }
    for chunk in dst.chunks_exact_mut(BPP) {
        chunk.copy_from_slice(px);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values() {
        assert_eq!(linear_to_srgb8(0.0), 0);
        assert_eq!(linear_to_srgb8(1.0), 255);
        assert_eq!(linear_to_srgb8(0.5), NEUTRAL_FILL_SRGB8);
        assert_eq!(srgb8_of_milli(500), 188);
        assert_eq!(linear_to_srgb8(f64::NAN), 0);
        assert_eq!(linear_to_srgb8(2.0), 255);
        // Monotonie de la table.
        let t = srgb8_table();
        assert!(t.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn layout_1080p() {
        let l = ScreenLayout::fit(416, 224, 1920, 1080).unwrap();
        assert_eq!((l.scale, l.offset_x, l.offset_y), (4, 128, 92));
        assert_eq!(ScreenLayout::fit(416, 224, 1664, 896).unwrap().offset_x, 0);
        assert!(matches!(
            ScreenLayout::fit(416, 224, 400, 300),
            Err(LayoutError::ScreenTooSmall { .. })
        ));
        assert_eq!(ScreenLayout::fit(0, 224, 400, 300), Err(LayoutError::Empty));
        assert!(ScreenLayout::with_scale(416, 224, 1920, 1080, 5).is_err());
        assert_eq!(
            ScreenLayout::with_scale(416, 224, u32::MAX, u32::MAX, u32::MAX),
            Err(LayoutError::Overflow)
        );
    }

    #[test]
    fn blit_nearest_and_fill() {
        let src = [10u8, 20, 30, 40, 50, 60]; // 3 x 2
        let l = ScreenLayout::fit(3, 2, 8, 5).unwrap();
        assert_eq!((l.scale, l.offset_x, l.offset_y), (2, 1, 0));
        let mut out = vec![0u8; 40];
        l.blit_gray(&src, &mut out).unwrap();
        let f = NEUTRAL_FILL_SRGB8;
        assert_eq!(&out[0..8], &[f, 10, 10, 20, 20, 30, 30, f]);
        assert_eq!(&out[8..16], &[f, 10, 10, 20, 20, 30, 30, f]);
        assert_eq!(&out[16..24], &[f, 40, 40, 50, 50, 60, 60, f]);
        assert_eq!(&out[24..32], &out[16..24].to_vec()[..]);
        assert_eq!(&out[32..40], &[f; 8]);
        let mut rgba = vec![0u8; 160];
        l.blit_rgba(&src, &mut rgba).unwrap();
        for (i, p) in rgba.chunks_exact(4).enumerate() {
            assert_eq!(p, &[out[i], out[i], out[i], 255]);
        }
        assert!(matches!(
            l.blit_gray(&src[..5], &mut out),
            Err(LayoutError::BufferSize { .. })
        ));
        assert!(matches!(
            l.blit_gray(&src, &mut out[..39]),
            Err(LayoutError::BufferSize { .. })
        ));
    }
}
