//! Accès au plan de luminance et échantillonnage sous-pixel.
//!
//! # Repère continu
//!
//! Le pixel `(i, j)` du plan couvre le carré `[i, i+1) × [j, j+1)` ; son centre est donc
//! `(i + 0,5, j + 0,5)`. C'est la convention de `vq-sim` (l'identité entre deux grilles de même
//! taille ne décale rien) ; OpenCV place le centre du pixel `i` à `i`, d'où un écart constant
//! de 0,5 pixel à retrancher pour comparer (voir [`crate::detect::to_opencv`]).
//!
//! Le démodulateur n'alloue rien par cellule : [`LumaView`] emprunte le plan fourni par la
//! caméra (ou une copie compacte réutilisée si les strides l'imposent).

use crate::frame::{FrameError, FrameMeta};

/// Vue en lecture seule sur un plan 8 bits compact par ligne (`pixel_stride = 1`).
#[derive(Clone, Copy, Debug)]
pub struct LumaView<'a> {
    data: &'a [u8],
    width: usize,
    height: usize,
    stride: usize,
}

impl<'a> LumaView<'a> {
    /// Vue validée : `stride >= width` et `data` couvre `(height−1)·stride + width` octets.
    pub fn new(data: &'a [u8], width: usize, height: usize, stride: usize) -> Option<Self> {
        if width == 0 || height == 0 || stride < width {
            return None;
        }
        let need = (height - 1).checked_mul(stride)?.checked_add(width)?;
        if data.len() < need {
            return None;
        }
        Some(LumaView {
            data,
            width,
            height,
            stride,
        })
    }

    /// Largeur en pixels.
    pub fn width(&self) -> usize {
        self.width
    }

    /// Hauteur en pixels.
    pub fn height(&self) -> usize {
        self.height
    }

    /// Pas de ligne en octets.
    pub fn stride(&self) -> usize {
        self.stride
    }

    /// Sous-vue `[x0, x0+w) × [y0, y0+h)` partageant le même pas ; `None` si elle déborde.
    pub fn sub_view(&self, x0: usize, y0: usize, w: usize, h: usize) -> Option<LumaView<'a>> {
        if x0.checked_add(w)? > self.width || y0.checked_add(h)? > self.height {
            return None;
        }
        let start = y0.checked_mul(self.stride)?.checked_add(x0)?;
        LumaView::new(self.data.get(start..)?, w, h, self.stride)
    }

    /// Ligne `y` (exactement `width` octets) ; `y` doit être `< height`.
    #[inline]
    pub fn row(&self, y: usize) -> &'a [u8] {
        let start = y * self.stride;
        &self.data[start..start + self.width]
    }

    /// Pixel `(x, y)` borné aux limites de l'image.
    #[inline]
    pub fn get_clamped(&self, x: isize, y: isize) -> u8 {
        let xc = x.clamp(0, self.width as isize - 1) as usize;
        let yc = y.clamp(0, self.height as isize - 1) as usize;
        self.data[yc * self.stride + xc]
    }

    /// Vrai si le point continu `(x, y)` est à au moins `margin` pixels des bords.
    #[inline]
    pub fn contains(&self, x: f64, y: f64, margin: f64) -> bool {
        x >= margin
            && y >= margin
            && x <= self.width as f64 - margin
            && y <= self.height as f64 - margin
    }

    /// Interpolation bilinéaire des codes au point continu `(x, y)` (centre de pixel en
    /// `i + 0,5`) ; `None` hors de l'image.
    #[inline]
    pub fn bilinear(&self, x: f64, y: f64) -> Option<f32> {
        self.bilinear_lut(x, y, None)
    }

    /// Interpolation bilinéaire après passage de chaque pixel par `lut` (code → lumière
    /// linéaire) : on interpole de la lumière, pas des codes gamma.
    #[inline]
    pub fn bilinear_lut(&self, x: f64, y: f64, lut: Option<&[f32; 256]>) -> Option<f32> {
        let fx = x - 0.5;
        let fy = y - 0.5;
        if !(fx > -0.5
            && fy > -0.5
            && fx < self.width as f64 - 0.5
            && fy < self.height as f64 - 0.5)
        {
            return None;
        }
        let x0 = fx.floor();
        let y0 = fy.floor();
        let ax = (fx - x0) as f32;
        let ay = (fy - y0) as f32;
        let xi = x0 as isize;
        let yi = y0 as isize;
        // Les voisins hors image sont bornés : à moins d'un demi-pixel du bord, la valeur du
        // pixel de bord est la meilleure estimation disponible.
        let (xa, xb) = (
            xi.clamp(0, self.width as isize - 1) as usize,
            (xi + 1).clamp(0, self.width as isize - 1) as usize,
        );
        let (ya, yb) = (
            yi.clamp(0, self.height as isize - 1) as usize,
            (yi + 1).clamp(0, self.height as isize - 1) as usize,
        );
        let ra = ya * self.stride;
        let rb = yb * self.stride;
        let (p00, p10, p01, p11) = (
            self.data[ra + xa],
            self.data[ra + xb],
            self.data[rb + xa],
            self.data[rb + xb],
        );
        let (v00, v10, v01, v11) = match lut {
            Some(t) => (
                t[usize::from(p00)],
                t[usize::from(p10)],
                t[usize::from(p01)],
                t[usize::from(p11)],
            ),
            None => (
                f32::from(p00),
                f32::from(p10),
                f32::from(p01),
                f32::from(p11),
            ),
        };
        let top = v00 + (v10 - v00) * ax;
        let bot = v01 + (v11 - v01) * ax;
        Some(top + (bot - top) * ay)
    }
}

/// Plan d'entrée préparé : emprunt direct si le format le permet, sinon copie compacte dans un
/// tampon réutilisé. Le recadrage éventuel est appliqué ; `origin` est la position du coin
/// haut-gauche de la vue dans le plan fourni.
pub(crate) struct PreparedInput {
    /// Décalage `(x, y)` de la vue dans le plan d'origine (recadrage).
    pub origin: (u32, u32),
    /// Copie compacte utilisée quand `pixel_stride != 1` ou `bit_depth > 8`.
    pub packed: Vec<u8>,
    /// Vrai si la vue doit être lue dans `packed`.
    pub use_packed: bool,
    /// Dimensions et pas de la vue.
    pub width: usize,
    pub height: usize,
    pub stride: usize,
    /// Début de la vue dans le plan emprunté (si `!use_packed`).
    pub offset: usize,
}

impl PreparedInput {
    pub(crate) fn new() -> Self {
        PreparedInput {
            origin: (0, 0),
            packed: Vec::new(),
            use_packed: false,
            width: 0,
            height: 0,
            stride: 0,
            offset: 0,
        }
    }

    /// Valide `meta` contre `luma` (arithmétique vérifiée) et prépare la vue.
    pub(crate) fn prepare(&mut self, luma: &[u8], meta: &FrameMeta) -> Result<(), FrameError> {
        let required = meta.required_len()?;
        if luma.len() < required {
            return Err(FrameError::BufferTooSmall {
                required,
                actual: luma.len(),
            });
        }
        let bps = meta.bytes_per_sample().ok_or(FrameError::Overflow)? as usize;
        let (cx, cy, cw, ch) = match meta.crop {
            Some(c) => (c.x, c.y, c.w, c.h),
            None => (0, 0, meta.width, meta.height),
        };
        self.origin = (cx, cy);
        self.width = cw as usize;
        self.height = ch as usize;
        let ps = meta.pixel_stride as usize;
        let rs = meta.row_stride as usize;
        // `required_len` a validé que toutes ces positions sont dans le tampon et sans débordement.
        let offset = (cy as usize)
            .checked_mul(rs)
            .and_then(|v| v.checked_add((cx as usize).checked_mul(ps)?))
            .ok_or(FrameError::Overflow)?;
        if ps == 1 && bps == 1 && meta.bit_depth == 8 {
            self.use_packed = false;
            self.stride = rs.max(self.width);
            self.offset = offset;
            if meta.height == 1 {
                self.stride = self.width;
            }
            return Ok(());
        }
        // Repli : copie compacte 8 bits (pixel_stride > 1, profondeur ≠ 8).
        let n = self
            .width
            .checked_mul(self.height)
            .ok_or(FrameError::Overflow)?;
        self.packed.clear();
        self.packed.resize(n, 0);
        let shift = u32::from(meta.bit_depth.saturating_sub(8));
        let up = u32::from(8u8.saturating_sub(meta.bit_depth));
        for y in 0..self.height {
            let row = offset + y * rs;
            let dst = &mut self.packed[y * self.width..(y + 1) * self.width];
            for (x, d) in dst.iter_mut().enumerate() {
                let i = row + x * ps;
                let v: u32 = if bps == 2 {
                    u32::from(luma[i]) | (u32::from(luma[i + 1]) << 8)
                } else {
                    u32::from(luma[i])
                };
                *d = if shift > 0 {
                    (v >> shift).min(255) as u8
                } else {
                    (v << up).min(255) as u8
                };
            }
        }
        self.use_packed = true;
        self.stride = self.width;
        self.offset = 0;
        Ok(())
    }

    /// Vue sur le plan préparé.
    pub(crate) fn view<'a>(&'a self, luma: &'a [u8]) -> Option<LumaView<'a>> {
        if self.use_packed {
            LumaView::new(&self.packed, self.width, self.height, self.stride)
        } else {
            LumaView::new(
                luma.get(self.offset..)?,
                self.width,
                self.height,
                self.stride,
            )
        }
    }
}

/// Paramètres d'échantillonnage des sous-cellules.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SamplingParams {
    /// Distance du point de mesure au centre de la macro-cellule, en sous-cellules, par axe :
    /// 0,5 = centre exact de la sous-cellule. Une valeur un peu plus faible éloigne la mesure des
    /// voisines (fuite de leur B par le flou) au prix d'un peu de contraste propre. Défaut 0,45 :
    /// compromis mesuré sur canal simulé (0,38 gagne sous flou fort mais perd la voie D sous
    /// bruit fort ; 0,5 l'inverse).
    pub center_offset: f64,
    /// Demi-largeur de la fenêtre de moyenne autour du point, en sous-cellules.
    pub window: f64,
}

impl Default for SamplingParams {
    fn default() -> Self {
        SamplingParams {
            center_offset: 0.45,
            window: 0.18,
        }
    }
}

/// Échantillonne toutes les positions intérieures d'une tuile et rend les coefficients Haar
/// `[B, h, v, d]` en lumière linéaire (`NaN` si un point sort de l'image).
///
/// `positions[k]` = coordonnées locales (macro-cellules) de la position `k`. Le centre de chaque
/// macro-cellule passe par la transformation locale de la tuile ; les quatre sous-cellules et
/// la fenêtre de moyenne s'en déduisent par la jacobienne locale (constante à mieux que 1 %
/// sur une macro-cellule). Retourne la taille projetée d'une sous-cellule (pixels).
pub fn sample_tile(
    view: &LumaView<'_>,
    warp: &crate::homography::TileWarp,
    lut: &[f32; 256],
    positions: &[(u8, u8)],
    params: &SamplingParams,
    out: &mut [[f32; 4]],
) -> f64 {
    let side = warp.ring.tile_side;
    let c = side / 2.0;
    let j = warp
        .h
        .jacobian(warp.origin.0 + c, warp.origin.1 + c)
        .unwrap_or([[0.0; 2]; 2]);
    let sub_px = (j[0][0] * j[1][1] - j[0][1] * j[1][0]).abs().sqrt();
    let w = params.window;
    let grid: &[(f64, f64)] = if sub_px < 1.6 {
        &[(0.0, 0.0)]
    } else if sub_px < 6.0 {
        &[(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
    } else {
        &[
            (-1.0, -1.0),
            (0.0, -1.0),
            (1.0, -1.0),
            (-1.0, 0.0),
            (0.0, 0.0),
            (1.0, 0.0),
            (-1.0, 1.0),
            (0.0, 1.0),
            (1.0, 1.0),
        ]
    };
    let inv_n = 1.0 / grid.len() as f32;
    let co = params.center_offset;
    // Décalages image des 4 sous-cellules et des points de fenêtre, précalculés une fois.
    let mut offs = [[(0.0f64, 0.0f64); 9]; 4];
    for (q, o) in offs.iter_mut().enumerate() {
        let qx = if q & 1 == 1 { co } else { -co };
        let qy = if q >> 1 == 1 { co } else { -co };
        for (g, &(gx, gy)) in o.iter_mut().zip(grid) {
            let dx = qx + gx * w;
            let dy = qy + gy * w;
            *g = (j[0][0] * dx + j[0][1] * dy, j[1][0] * dx + j[1][1] * dy);
        }
    }
    for (k, o) in out.iter_mut().enumerate().take(positions.len()) {
        let (lx, ly) = positions[k];
        let mx = 2.0 * f64::from(lx) + 1.0;
        let my = 2.0 * f64::from(ly) + 1.0;
        let Some((px, py)) = warp.map_local(mx, my) else {
            *o = [f32::NAN; 4];
            continue;
        };
        let mut p = [0f32; 4];
        let mut ok = true;
        'q: for (q, pq) in p.iter_mut().enumerate() {
            let mut s = 0.0f32;
            for &(dx, dy) in offs[q].iter().take(grid.len()) {
                match view.bilinear_lut(px + dx, py + dy, Some(lut)) {
                    Some(v) => s += v,
                    None => {
                        ok = false;
                        break 'q;
                    }
                }
            }
            *pq = s * inv_n;
        }
        *o = if ok {
            crate::haar::analyze_f32(p)
        } else {
            [f32::NAN; 4]
        };
    }
    sub_px
}

/// Réduction 2 × 2 par moyenne (boîte) : `dst` reçoit `(w/2) × (h/2)` pixels. Le pixel réduit
/// `(i, j)` couvre les pixels `[2i, 2i+2) × [2j, 2j+2)` : avec la convention de centre en
/// `i + 0,5`, une coordonnée continue réduite se multiplie simplement par 2.
pub(crate) fn downsample2(src: &LumaView<'_>, dst: &mut Vec<u8>) -> (usize, usize) {
    let w = src.width() / 2;
    let h = src.height() / 2;
    dst.clear();
    dst.resize(w * h, 0);
    for y in 0..h {
        let r0 = src.row(2 * y);
        let r1 = src.row(2 * y + 1);
        let out = &mut dst[y * w..(y + 1) * w];
        for (x, o) in out.iter_mut().enumerate() {
            let s = u16::from(r0[2 * x])
                + u16::from(r0[2 * x + 1])
                + u16::from(r1[2 * x])
                + u16::from(r1[2 * x + 1]);
            *o = ((s + 2) >> 2) as u8;
        }
    }
    (w, h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{CropRect, SourceKind};

    #[test]
    fn bilinear_follows_pixel_center_convention() {
        let data = [0u8, 100, 200, 0, 0, 0];
        let v = LumaView::new(&data, 3, 2, 3).unwrap();
        assert_eq!(v.bilinear(0.5, 0.5), Some(0.0));
        assert_eq!(v.bilinear(1.5, 0.5), Some(100.0));
        assert_eq!(v.bilinear(1.0, 0.5), Some(50.0));
        assert_eq!(v.bilinear(1.5, 1.0), Some(50.0));
        assert_eq!(v.bilinear(-0.1, 0.5), None);
        assert_eq!(v.bilinear(3.1, 0.5), None);
        assert!(LumaView::new(&data, 3, 3, 3).is_none());
    }

    #[test]
    fn prepared_input_handles_stride_crop_and_depth() {
        // 4 × 3, row_stride 6, pixel_stride 1.
        let mut luma = vec![0u8; 6 * 3];
        for y in 0..3 {
            for x in 0..4 {
                luma[y * 6 + x] = (10 * y + x) as u8;
            }
        }
        let mut meta = FrameMeta::packed8(0, 4, 3, SourceKind::Synthetic);
        meta.row_stride = 6;
        let mut p = PreparedInput::new();
        p.prepare(&luma, &meta).unwrap();
        let v = p.view(&luma).unwrap();
        assert_eq!(v.row(2), &[20, 21, 22, 23]);
        meta.crop = Some(CropRect {
            x: 1,
            y: 1,
            w: 2,
            h: 2,
        });
        p.prepare(&luma, &meta).unwrap();
        let v = p.view(&luma).unwrap();
        assert_eq!((v.width(), v.height()), (2, 2));
        assert_eq!(v.row(0), &[11, 12]);
        assert_eq!(p.origin, (1, 1));
        // pixel_stride 2 (plan Y entrelacé) : copie compacte.
        let inter: Vec<u8> = (0..8u8).flat_map(|i| [i, 0xEE]).collect();
        let mut m2 = FrameMeta::packed8(0, 4, 2, SourceKind::Synthetic);
        m2.pixel_stride = 2;
        m2.row_stride = 8;
        p.prepare(&inter, &m2).unwrap();
        let v = p.view(&inter).unwrap();
        assert_eq!(v.row(1), &[4, 5, 6, 7]);
        // 10 bits petit-boutiste : 1023 → 255.
        let deep = [0xFFu8, 0x03, 0x00, 0x02];
        let mut m3 = FrameMeta::packed8(0, 2, 1, SourceKind::Synthetic);
        m3.bit_depth = 10;
        m3.pixel_stride = 2;
        m3.row_stride = 4;
        p.prepare(&deep, &m3).unwrap();
        assert_eq!(p.view(&deep).unwrap().row(0), &[255, 128]);
        // Tampon trop court : erreur, pas de panique.
        assert!(p.prepare(&luma[..5], &meta).is_err());
    }

    #[test]
    fn downsample_box() {
        let data: Vec<u8> = vec![0, 4, 8, 8, 0, 4, 8, 8];
        let v = LumaView::new(&data, 4, 2, 4).unwrap();
        let mut out = Vec::new();
        assert_eq!(downsample2(&v, &mut out), (2, 1));
        assert_eq!(out, vec![2, 8]);
    }
}
