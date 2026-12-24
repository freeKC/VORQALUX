//! Extraction du plan de luminance (Y) d'une image NV12, YUY2 ou GREY, sans rééchelonnage ni
//! conversion de valeur : chaque octet Y du pilote est recopié tel quel, dans un plan compact
//! (`largeur × hauteur` octets, pas de ligne = largeur) que la session rapide prend avec un pas de
//! pixel de 1.
//!
//! | Format | Disposition (une rangée) | Luminance |
//! |---|---|---|
//! | NV12 | plan Y de `largeur` octets (puis, après les rangées Y, le plan UV entrelacé) | copie des `largeur` premiers octets de chaque rangée Y |
//! | YUY2 | `Y0 U Y1 V` répété, `2 × largeur` octets | un octet sur deux (rangs pairs) |
//! | GREY | plan Y seul, `largeur` octets | copie des `largeur` premiers octets de chaque rangée |

/// Format d'une image non compressée livrée par la capture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat {
    /// 4:2:0 biplanaire : plan Y puis plan UV.
    Nv12,
    /// 4:2:2 compact : `Y0 U Y1 V`.
    Yuy2,
    /// Luminance seule, un octet par pixel (V4L2).
    Grey,
}

impl PixelFormat {
    /// Octets utiles d'une rangée de `width` pixels (plan Y pour NV12).
    pub fn row_bytes(self, width: usize) -> usize {
        match self {
            PixelFormat::Nv12 | PixelFormat::Grey => width,
            PixelFormat::Yuy2 => width * 2,
        }
    }

    /// Nom court (sous-type Media Foundation ; `GREY` : V4L2).
    pub fn name(self) -> &'static str {
        match self {
            PixelFormat::Nv12 => "NV12",
            PixelFormat::Yuy2 => "YUY2",
            PixelFormat::Grey => "GREY",
        }
    }
}

/// Copie la luminance d'une rangée source `src` (au moins `row_bytes(dst.len())` octets) dans
/// `dst` (`largeur` octets).
pub fn luma_row(fmt: PixelFormat, src: &[u8], dst: &mut [u8]) {
    match fmt {
        PixelFormat::Nv12 | PixelFormat::Grey => dst.copy_from_slice(&src[..dst.len()]),
        PixelFormat::Yuy2 => {
            for (d, pair) in dst.iter_mut().zip(src.chunks_exact(2)) {
                *d = pair[0];
            }
        }
    }
}

/// Remplit `out` (redimensionné à `width × height`) avec la luminance de l'image dont la rangée
/// `y` est rendue par `row(y)`. Erreur si une rangée est trop courte.
pub fn extract_rows<'a>(
    fmt: PixelFormat,
    width: usize,
    height: usize,
    mut row: impl FnMut(usize) -> &'a [u8],
    out: &mut Vec<u8>,
) -> Result<(), String> {
    let need = fmt.row_bytes(width);
    out.resize(width * height, 0);
    for (y, dst) in out.chunks_exact_mut(width).enumerate() {
        let src = row(y);
        if src.len() < need {
            return Err(format!(
                "rangée {y} : {} octets, {need} attendus ({} {width} px)",
                src.len(),
                fmt.name()
            ));
        }
        luma_row(fmt, src, dst);
    }
    Ok(())
}

/// Variante sur un tampon contigu : rangée `y` à l'octet `y × stride` (`stride` ≥ octets utiles
/// d'une rangée) ; le tampon doit couvrir les `height` rangées du plan.
pub fn extract_plane(
    fmt: PixelFormat,
    data: &[u8],
    width: usize,
    height: usize,
    stride: usize,
    out: &mut Vec<u8>,
) -> Result<(), String> {
    let need = fmt.row_bytes(width);
    if width == 0 || height == 0 {
        return Err("dimensions nulles".into());
    }
    if stride < need {
        return Err(format!("pas de ligne {stride} < {need} octets utiles"));
    }
    let total = (height - 1) * stride + need;
    if data.len() < total {
        return Err(format!(
            "tampon de {} octets, {total} attendus ({} {width} × {height}, pas {stride})",
            data.len(),
            fmt.name()
        ));
    }
    extract_rows(
        fmt,
        width,
        height,
        |y| &data[y * stride..y * stride + need],
        out,
    )
}

/// Moyenne de la luminance d'un plan compact, échantillonnée un pixel sur `step` (aperçu de
/// l'exposition, sans valeur de mesure).
pub fn mean(plane: &[u8], step: usize) -> f64 {
    let step = step.max(1);
    let (mut s, mut n) = (0u64, 0u64);
    for v in plane.iter().step_by(step) {
        s += u64::from(*v);
        n += 1;
    }
    if n == 0 {
        0.0
    } else {
        s as f64 / n as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Image NV12 de test : Y(x, y) = (x + 7y) mod 256, UV = 0x80, pas de ligne `stride`.
    fn nv12(w: usize, h: usize, stride: usize) -> (Vec<u8>, Vec<u8>) {
        let mut buf = vec![0xEEu8; stride * h + stride * h / 2];
        let mut want = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let v = ((x + 7 * y) % 256) as u8;
                buf[y * stride + x] = v;
                want.push(v);
            }
        }
        for b in &mut buf[stride * h..] {
            *b = 0x80;
        }
        (buf, want)
    }

    #[test]
    fn nv12_luma_is_the_y_plane_byte_for_byte_with_padding_dropped() {
        for (w, h, stride) in [(8, 4, 8), (6, 4, 16), (640, 360, 640), (5, 3, 7)] {
            let (buf, want) = nv12(w, h, stride);
            let mut out = Vec::new();
            extract_plane(PixelFormat::Nv12, &buf, w, h, stride, &mut out).unwrap();
            assert_eq!(out, want, "{w}x{h} pas {stride}");
        }
    }

    #[test]
    fn yuy2_luma_takes_every_other_byte_and_ignores_chroma() {
        let (w, h) = (6, 3);
        for stride in [12, 16] {
            let mut buf = vec![0u8; stride * h];
            let mut want = Vec::new();
            for y in 0..h {
                for x in 0..w {
                    let v = (10 * y + x) as u8;
                    buf[y * stride + 2 * x] = v;
                    // Chrominance (U pour x pair, V pour x impair) : valeurs qui ne doivent pas
                    // apparaître dans la luminance.
                    buf[y * stride + 2 * x + 1] = 200 + (x % 2) as u8;
                    want.push(v);
                }
            }
            let mut out = Vec::new();
            extract_plane(PixelFormat::Yuy2, &buf, w, h, stride, &mut out).unwrap();
            assert_eq!(out, want, "pas {stride}");
        }
    }

    #[test]
    fn grey_luma_is_the_whole_image_with_padding_dropped() {
        let (w, h) = (5, 3);
        for stride in [5, 8] {
            let mut buf = vec![0xEEu8; stride * h];
            let want: Vec<u8> = (0..(w * h) as u8).collect();
            for (y, row) in want.chunks_exact(w).enumerate() {
                buf[y * stride..y * stride + w].copy_from_slice(row);
            }
            let mut out = Vec::new();
            extract_plane(PixelFormat::Grey, &buf, w, h, stride, &mut out).unwrap();
            assert_eq!(out, want, "pas {stride}");
        }
        assert!(extract_plane(PixelFormat::Grey, &[0; 14], w, h, w, &mut Vec::new()).is_err());
    }

    #[test]
    fn short_buffers_and_strides_are_refused_without_panic() {
        let mut out = Vec::new();
        assert!(extract_plane(PixelFormat::Nv12, &[0; 15], 4, 4, 4, &mut out).is_err());
        assert!(extract_plane(PixelFormat::Nv12, &[0; 16], 4, 4, 3, &mut out).is_err());
        assert!(extract_plane(PixelFormat::Yuy2, &[0; 31], 4, 4, 8, &mut out).is_err());
        assert!(extract_plane(PixelFormat::Yuy2, &[0; 32], 4, 4, 8, &mut out).is_ok());
        assert!(extract_plane(PixelFormat::Nv12, &[], 0, 4, 4, &mut out).is_err());
        let rows = [vec![1u8; 4], vec![2u8; 3]];
        assert!(extract_rows(PixelFormat::Nv12, 4, 2, |y| &rows[y][..], &mut out).is_err());
    }

    #[test]
    fn rows_given_bottom_up_are_read_in_the_order_asked() {
        // Image ascendante (pas négatif) : la rangée 0 de l'image est la dernière en mémoire.
        let (w, h) = (4, 3);
        let mem: Vec<u8> = (0..(w * h) as u8).collect();
        let mut out = Vec::new();
        extract_rows(
            PixelFormat::Nv12,
            w,
            h,
            |y| &mem[(h - 1 - y) * w..(h - y) * w],
            &mut out,
        )
        .unwrap();
        assert_eq!(out, vec![8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3]);
    }

    #[test]
    fn mean_samples_the_plane() {
        assert_eq!(mean(&[0, 255, 0, 255], 1), 127.5);
        assert_eq!(mean(&[10, 99, 30, 99], 2), 20.0);
        assert_eq!(mean(&[], 4), 0.0);
    }
}
