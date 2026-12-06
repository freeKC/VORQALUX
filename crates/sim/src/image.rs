//! Images manipulées par le canal : entrée en lumière linéaire, sortie luma 8 bits.

use serde::{Deserialize, Serialize};

use crate::error::SimError;

/// Dimension maximale acceptée (par axe), pour borner toute allocation.
pub const MAX_DIM: u32 = 16_384;
/// Nombre maximal de pixels d'une image (64 Mi pixels).
pub const MAX_PIXELS: usize = 1 << 26;

/// Calcule `width * height` en vérifiant les bornes ; jamais de dépassement silencieux.
pub(crate) fn checked_pixels(width: u32, height: u32) -> Result<usize, SimError> {
    if width == 0 || height == 0 || width > MAX_DIM || height > MAX_DIM {
        return Err(SimError::ImageSize(format!(
            "dimensions {width}x{height} hors de 1..={MAX_DIM}"
        )));
    }
    let n = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| SimError::ImageSize("débordement width*height".into()))?;
    if n > MAX_PIXELS {
        return Err(SimError::ImageSize(format!("{n} pixels > {MAX_PIXELS}")));
    }
    Ok(n)
}

/// Image monochrome en lumière linéaire (0 = noir, 1 = blanc nominal), rangée par lignes.
///
/// Les champs sont publics pour l'interopérabilité ; toute fonction consommatrice revérifie
/// `data.len() == width * height` (voir [`LinearImage::validate`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinearImage {
    pub width: u32,
    pub height: u32,
    pub data: Vec<f32>,
}

impl LinearImage {
    /// Construit une image en vérifiant la cohérence du tampon.
    pub fn new(width: u32, height: u32, data: Vec<f32>) -> Result<Self, SimError> {
        let img = LinearImage {
            width,
            height,
            data,
        };
        img.validate()?;
        Ok(img)
    }

    /// Image uniforme.
    pub fn filled(width: u32, height: u32, value: f32) -> Result<Self, SimError> {
        let n = checked_pixels(width, height)?;
        Ok(LinearImage {
            width,
            height,
            data: vec![value; n],
        })
    }

    /// Image définie pixel par pixel par `f(x, y)`.
    pub fn from_fn(
        width: u32,
        height: u32,
        mut f: impl FnMut(u32, u32) -> f32,
    ) -> Result<Self, SimError> {
        let n = checked_pixels(width, height)?;
        let mut data = Vec::with_capacity(n);
        for y in 0..height {
            for x in 0..width {
                data.push(f(x, y));
            }
        }
        Ok(LinearImage {
            width,
            height,
            data,
        })
    }

    /// Vérifie les dimensions et la longueur du tampon.
    pub fn validate(&self) -> Result<(), SimError> {
        let n = checked_pixels(self.width, self.height)?;
        if self.data.len() != n {
            return Err(SimError::ImageSize(format!(
                "tampon de {} valeurs pour {}x{}",
                self.data.len(),
                self.width,
                self.height
            )));
        }
        Ok(())
    }

    /// Valeur du pixel `(x, y)`, `None` hors image.
    pub fn get(&self, x: u32, y: u32) -> Option<f32> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let i = (y as usize)
            .checked_mul(self.width as usize)?
            .checked_add(x as usize)?;
        self.data.get(i).copied()
    }

    /// Moyenne arithmétique des pixels (en f64 pour éviter la dérive d'accumulation).
    pub fn mean(&self) -> f64 {
        if self.data.is_empty() {
            return 0.0;
        }
        self.data.iter().map(|&v| v as f64).sum::<f64>() / self.data.len() as f64
    }
}

/// Image luma 8 bits délivrée par la caméra simulée (équivalent du plan Y d'un YUV_420_888).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LumaFrame {
    /// Numéro de séquence des images délivrées (doublons compris, pertes exclues).
    pub seq: u64,
    pub width: u32,
    pub height: u32,
    /// Pas de ligne en octets (`>= width`).
    pub stride: u32,
    pub data: Vec<u8>,
    /// Début d'exposition de la première ligne, horloge monotone propre à la caméra.
    pub timestamp_ns: u64,
    pub exposure_ns: u64,
    /// Décalage entre le début d'exposition de la première et de la dernière ligne.
    pub readout_ns: u64,
}

impl LumaFrame {
    /// Valeur du pixel `(x, y)`, `None` hors image ou tampon trop court.
    pub fn get(&self, x: u32, y: u32) -> Option<u8> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let i = (y as usize)
            .checked_mul(self.stride as usize)?
            .checked_add(x as usize)?;
        self.data.get(i).copied()
    }

    /// Ligne `y` (exactement `width` octets).
    pub fn row(&self, y: u32) -> Option<&[u8]> {
        if y >= self.height {
            return None;
        }
        let start = (y as usize).checked_mul(self.stride as usize)?;
        let end = start.checked_add(self.width as usize)?;
        self.data.get(start..end)
    }

    /// Moyenne des codes sur une région rectangulaire `[x0, x1) x [y0, y1)` (bornée à l'image).
    pub fn region_mean(&self, x0: u32, y0: u32, x1: u32, y1: u32) -> f64 {
        let (x1, y1) = (x1.min(self.width), y1.min(self.height));
        let mut sum = 0u64;
        let mut n = 0u64;
        for y in y0..y1 {
            if let Some(row) = self.row(y) {
                for &v in row.get(x0 as usize..x1 as usize).unwrap_or(&[]) {
                    sum += v as u64;
                    n += 1;
                }
            }
        }
        if n == 0 {
            0.0
        } else {
            sum as f64 / n as f64
        }
    }
}
