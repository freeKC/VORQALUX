//! Niveaux photométriques : conversions sRGB et jeux de niveaux des modulations multiniveaux.
//!
//! Le labo émet des codes sRGB 8 bits (ce que reçoit réellement la dalle). Les jeux de niveaux
//! sont définis par une plage de codes `[lo, hi]` et un espacement :
//! - `srgb` : codes équidistants (proche d'un espacement perceptuel, et en pratique proche d'un
//!   espacement uniforme dans les codes caméra, eux aussi gamma) ;
//! - `linear` : luminances linéaires équidistantes, converties en codes sRGB arrondis.

use serde::{Deserialize, Serialize};

/// Espacement des niveaux.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LevelSpace {
    /// Codes sRGB équidistants.
    #[default]
    Srgb,
    /// Luminances linéaires équidistantes.
    Linear,
}

/// sRGB normalisé (0..1) → lumière linéaire (0..1).
pub fn srgb_to_linear(c: f64) -> f64 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Code sRGB 8 bits → lumière linéaire.
pub fn code_to_linear(code: u8) -> f32 {
    LINEAR_OF_CODE.get_or_init(build_linear_table)[usize::from(code)]
}

static LINEAR_OF_CODE: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();

fn build_linear_table() -> [f32; 256] {
    let mut t = [0f32; 256];
    for (i, v) in t.iter_mut().enumerate() {
        *v = srgb_to_linear(i as f64 / 255.0) as f32;
    }
    t
}

/// Lumière linéaire → code sRGB 8 bits (arrondi au plus proche, borné).
pub fn linear_to_code(v: f64) -> u8 {
    vq_phy::srgb::linear_to_srgb8(v)
}

/// Jeu de niveaux d'une condition : codes sRGB émis et luminances linéaires correspondantes.
#[derive(Clone, Debug, PartialEq)]
pub struct LevelSet {
    /// Code sRGB 8 bits du niveau `l` (croissant).
    pub codes: Vec<u8>,
    /// Luminance linéaire voulue du niveau `l`.
    pub linear: Vec<f32>,
}

impl LevelSet {
    /// `n` niveaux (n ≥ 2) entre les codes `lo` et `hi` (lo < hi), selon `space`.
    pub fn new(n: usize, lo: u8, hi: u8, space: LevelSpace) -> LevelSet {
        let n = n.max(2);
        let mut codes = Vec::with_capacity(n);
        for l in 0..n {
            let f = l as f64 / (n - 1) as f64;
            let code = match space {
                LevelSpace::Srgb => {
                    (f64::from(lo) + f * (f64::from(hi) - f64::from(lo))).round() as u8
                }
                LevelSpace::Linear => {
                    let a = f64::from(code_to_linear(lo));
                    let b = f64::from(code_to_linear(hi));
                    linear_to_code(a + f * (b - a))
                }
            };
            codes.push(code);
        }
        let linear = codes.iter().map(|&c| code_to_linear(c)).collect();
        LevelSet { codes, linear }
    }

    /// Nombre de niveaux.
    pub fn len(&self) -> usize {
        self.codes.len()
    }

    /// Vrai si vide (jamais pour un jeu construit par [`LevelSet::new`]).
    pub fn is_empty(&self) -> bool {
        self.codes.is_empty()
    }

    /// Vrai si les codes sont strictement croissants (niveaux tous distincts une fois quantifiés).
    pub fn is_strictly_increasing(&self) -> bool {
        self.codes.windows(2).all(|w| w[0] < w[1])
    }
}

/// Luma BT.601 « pleine échelle » d'un triplet sRGB 8 bits, telle que la calculerait un
/// convertisseur RGB → YUV (JPEG/JFIF) ; sert au rendu des images de contrôle en niveaux de gris.
#[inline]
pub fn rgb_to_y(r: u8, g: u8, b: u8) -> u8 {
    let y = 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b);
    (y + 0.5).clamp(0.0, 255.0) as u8
}

/// Conversion RGB → (Y, U, V) BT.601 pleine échelle (JFIF), U et V centrés sur 128.
#[inline]
pub fn rgb_to_yuv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let y = 0.299 * r + 0.587 * g + 0.114 * b;
    let u = 128.0 - 0.168_736 * r - 0.331_264 * g + 0.5 * b;
    let v = 128.0 + 0.5 * r - 0.418_688 * g - 0.081_312 * b;
    (y, u, v)
}

/// Conversion (Y, U, V) BT.601 pleine échelle → RGB (non bornée : le bruit peut sortir de 0..255).
#[inline]
pub fn yuv_to_rgb(y: f32, u: f32, v: f32) -> [f32; 3] {
    let (u, v) = (u - 128.0, v - 128.0);
    [
        y + 1.402 * v,
        y - 0.344_136 * u - 0.714_136 * v,
        y + 1.772 * u,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srgb_roundtrip_codes() {
        for c in 0..=255u8 {
            assert_eq!(linear_to_code(f64::from(code_to_linear(c))), c);
        }
    }

    #[test]
    fn level_sets() {
        let s = LevelSet::new(4, 0, 255, LevelSpace::Srgb);
        assert_eq!(s.codes, vec![0, 85, 170, 255]);
        let l = LevelSet::new(16, 0, 255, LevelSpace::Linear);
        assert!(l.is_strictly_increasing());
        assert_eq!(l.codes[0], 0);
        assert_eq!(l.codes[15], 255);
        // Espacement linéaire : luminances équidistantes à la quantification près.
        for w in l.linear.windows(2) {
            assert!((w[1] - w[0] - 1.0 / 15.0).abs() < 0.01);
        }
        assert_eq!(
            LevelSet::new(2, 30, 200, LevelSpace::Srgb).codes,
            vec![30, 200]
        );
    }

    #[test]
    fn yuv_roundtrip() {
        for &(r, g, b) in &[(0.0, 0.0, 0.0), (255.0, 0.0, 0.0), (12.0, 200.0, 77.0)] {
            let (y, u, v) = rgb_to_yuv(r, g, b);
            let back = yuv_to_rgb(y, u, v);
            assert!((back[0] - r).abs() < 0.01 && (back[1] - g).abs() < 0.01);
            assert!((back[2] - b).abs() < 0.01);
        }
    }
}
