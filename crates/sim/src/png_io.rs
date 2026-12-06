//! Lecture/écriture PNG en niveaux de gris pour inspecter les captures.

use std::fs::File;
use std::io::{BufReader, BufWriter, Cursor, Write};
use std::path::Path;

use crate::error::SimError;
use crate::image::{checked_pixels, LinearImage, LumaFrame};
use crate::tone::{Quantizer, TransferCurve};

/// Image 8 bits niveaux de gris décodée, sans pas de ligne (stride = width).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrayImage {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// Plafond d'allocation du décodeur PNG (images capteur jusqu'à ~16 Mi pixels RGBA 16 bits).
const PNG_DECODE_LIMIT: usize = 256 * 1024 * 1024;

fn png_err(e: impl std::fmt::Display) -> SimError {
    SimError::Png(e.to_string())
}

/// Encode un tampon 8 bits (lignes de `stride` octets) en PNG niveaux de gris.
pub fn encode_png_gray(
    width: u32,
    height: u32,
    stride: u32,
    data: &[u8],
) -> Result<Vec<u8>, SimError> {
    let mut out = Vec::new();
    write_gray(&mut out, width, height, stride, data)?;
    Ok(out)
}

fn write_gray<W: Write>(
    w: W,
    width: u32,
    height: u32,
    stride: u32,
    data: &[u8],
) -> Result<(), SimError> {
    checked_pixels(width, height)?;
    if stride < width {
        return Err(SimError::ImageSize(format!(
            "stride {stride} < largeur {width}"
        )));
    }
    // Dernière ligne : seuls `width` octets sont exigés après son début.
    let needed = (height as usize - 1)
        .checked_mul(stride as usize)
        .and_then(|v| v.checked_add(width as usize))
        .ok_or_else(|| SimError::ImageSize("débordement de taille".into()))?;
    if data.len() < needed {
        return Err(SimError::ImageSize(format!(
            "tampon de {} octets, {needed} attendus",
            data.len()
        )));
    }
    let mut enc = png::Encoder::new(w, width, height);
    enc.set_color(png::ColorType::Grayscale);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(png_err)?;
    let packed: Vec<u8>;
    let pixels = if stride == width {
        &data[..needed]
    } else {
        packed = data
            .chunks(stride as usize)
            .take(height as usize)
            .flat_map(|row| row[..width as usize].iter().copied())
            .collect();
        &packed[..]
    };
    writer.write_image_data(pixels).map_err(png_err)?;
    writer.finish().map_err(png_err)?;
    Ok(())
}

/// Écrit une capture en PNG niveaux de gris.
pub fn write_png_gray(path: &Path, frame: &LumaFrame) -> Result<(), SimError> {
    let f = BufWriter::new(File::create(path)?);
    write_gray(f, frame.width, frame.height, frame.stride, &frame.data)
}

/// Écrit une image linéaire en PNG après encodage sRGB 8 bits (visualisation fidèle).
pub fn write_linear_png(path: &Path, img: &LinearImage) -> Result<(), SimError> {
    img.validate()?;
    let q = Quantizer::for_curve(&TransferCurve::Srgb);
    let data: Vec<u8> = img.data.iter().map(|&v| q.code(v)).collect();
    let f = BufWriter::new(File::create(path)?);
    write_gray(f, img.width, img.height, img.width, &data)
}

/// Décode un PNG quelconque (gris, gris+alpha, RGB, RGBA, palette, 1 à 16 bits) en luma 8 bits.
/// Les couleurs sont converties par la pondération BT.601 sur les codes (inspection seulement).
/// Ne panique jamais sur une entrée arbitraire ; allocation bornée.
pub fn decode_png_gray(bytes: &[u8]) -> Result<GrayImage, SimError> {
    decode_from(Cursor::new(bytes))
}

/// Lit un fichier PNG (voir [`decode_png_gray`]).
pub fn read_png_gray(path: &Path) -> Result<GrayImage, SimError> {
    decode_from(BufReader::new(File::open(path)?))
}

fn decode_from<R: std::io::BufRead + std::io::Seek>(r: R) -> Result<GrayImage, SimError> {
    let mut dec = png::Decoder::new_with_limits(
        r,
        png::Limits {
            bytes: PNG_DECODE_LIMIT,
        },
    );
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = dec.read_info().map_err(png_err)?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| SimError::Png("taille de sortie non représentable".into()))?;
    if size > PNG_DECODE_LIMIT {
        return Err(SimError::Png(format!("image trop grande ({size} octets)")));
    }
    let mut buf = vec![0u8; size];
    let info = reader.next_frame(&mut buf).map_err(png_err)?;
    let n = checked_pixels(info.width, info.height)?;
    let channels = match info.color_type {
        png::ColorType::Grayscale => 1usize,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => {
            return Err(SimError::Png("palette non développée".into()));
        }
    };
    if info.bit_depth != png::BitDepth::Eight {
        return Err(SimError::Png("profondeur non normalisée à 8 bits".into()));
    }
    let row_bytes = (info.width as usize)
        .checked_mul(channels)
        .ok_or_else(|| SimError::Png("débordement de ligne".into()))?;
    if info.line_size < row_bytes {
        return Err(SimError::Png("ligne de sortie incohérente".into()));
    }
    let mut data = Vec::with_capacity(n);
    for y in 0..info.height as usize {
        let start = y
            .checked_mul(info.line_size)
            .ok_or_else(|| SimError::Png("débordement".into()))?;
        let row = buf
            .get(start..start + row_bytes)
            .ok_or_else(|| SimError::Png("tampon tronqué".into()))?;
        for px in row.chunks_exact(channels) {
            let v = match channels {
                1 | 2 => px[0],
                _ => {
                    let l = 299 * px[0] as u32 + 587 * px[1] as u32 + 114 * px[2] as u32;
                    ((l + 500) / 1000) as u8
                }
            };
            data.push(v);
        }
    }
    Ok(GrayImage {
        width: info.width,
        height: info.height,
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_with_stride() {
        let (w, h, stride) = (7u32, 5u32, 9u32);
        let data: Vec<u8> = (0..stride * h).map(|i| (i * 37 % 256) as u8).collect();
        let png = encode_png_gray(w, h, stride, &data).unwrap();
        let img = decode_png_gray(&png).unwrap();
        assert_eq!((img.width, img.height), (w, h));
        for y in 0..h as usize {
            for x in 0..w as usize {
                assert_eq!(img.data[y * w as usize + x], data[y * stride as usize + x]);
            }
        }
    }

    #[test]
    fn garbage_never_panics() {
        let png = encode_png_gray(4, 4, 4, &[128u8; 16]).unwrap();
        assert!(decode_png_gray(&[]).is_err());
        assert!(decode_png_gray(b"\x89PNG\r\n\x1a\nxxxx").is_err());
        // Troncatures et altérations successives : erreur ou image, jamais de panique.
        for cut in 0..png.len() {
            let _ = decode_png_gray(&png[..cut]);
        }
        for i in 0..png.len() {
            let mut p = png.clone();
            p[i] ^= 0x5a;
            let _ = decode_png_gray(&p);
        }
        assert!(encode_png_gray(4, 4, 3, &[0u8; 16]).is_err());
        assert!(encode_png_gray(4, 4, 4, &[0u8; 15]).is_err());
    }
}
