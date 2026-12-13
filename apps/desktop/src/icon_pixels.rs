//! Pixels de l'icône de l'application, sans dépendance à l'interface : décodage du PNG du kit
//! graphique et réduction par moyenne de zone. Partagé par l'application (module `icon` :
//! icônes des fenêtres) et par `build.rs` (icône du fichier `.exe`), qui l'inclut par son chemin.

/// PNG décodé en RGBA 8 bits non prémultiplié : (largeur, hauteur, pixels).
pub fn decode(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND);
    let mut reader = dec.read_info().map_err(|e| e.to_string())?;
    let size = reader
        .output_buffer_size()
        .ok_or("image trop grande pour la mémoire")?;
    let mut buf = vec![0; size];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(info.buffer_size());
    if info.bit_depth != png::BitDepth::Eight {
        return Err(format!(
            "profondeur {:?} non prise en charge",
            info.bit_depth
        ));
    }
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        t => return Err(format!("type de couleur {t:?} non pris en charge")),
    };
    Ok((info.width, info.height, rgba))
}

/// Réduction d'une image RGBA `w × h` en `size × size` par moyenne de zone (couleur pondérée
/// par l'opacité, pour que le fond transparent des coins ne noircisse pas les bords).
pub fn downscale(rgba: &[u8], w: u32, h: u32, size: u32) -> Vec<u8> {
    let (w, h, n) = (w as usize, h as usize, size as usize);
    let mut out = Vec::with_capacity(n * n * 4);
    for oy in 0..n {
        let (y0, y1) = (oy * h / n, ((oy + 1) * h / n).max(oy * h / n + 1));
        for ox in 0..n {
            let (x0, x1) = (ox * w / n, ((ox + 1) * w / n).max(ox * w / n + 1));
            let (mut c, mut a, mut k) = ([0u64; 3], 0u64, 0u64);
            for y in y0..y1.min(h) {
                for x in x0..x1.min(w) {
                    let p = &rgba[(y * w + x) * 4..(y * w + x) * 4 + 4];
                    let al = u64::from(p[3]);
                    for i in 0..3 {
                        c[i] += u64::from(p[i]) * al;
                    }
                    a += al;
                    k += 1;
                }
            }
            let px = |v: u64| (v + a / 2).checked_div(a).unwrap_or(0) as u8;
            let alpha = (a + k / 2).checked_div(k).unwrap_or(0) as u8;
            out.extend([px(c[0]), px(c[1]), px(c[2]), alpha]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downscale_averages_by_opacity() {
        // 2 × 2 -> 1 × 1 : un pixel blanc opaque, trois transparents noirs : blanc à 1/4.
        let px = [255, 255, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(downscale(&px, 2, 2, 1), vec![255, 255, 255, 64]);
        assert!(decode(b"pas une image").is_err());
    }
}
