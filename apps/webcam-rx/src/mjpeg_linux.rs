//! Décodage de la luminance d'une image MJPEG sous Linux, par la bibliothèque `zune-jpeg` : seul module
//! du dépôt qui y soit lié. Sous Windows, le MJPEG est décodé par le système (module `mf`) et cette
//! bibliothèque n'entre pas dans le programme.
//!
//! La bibliothèque est prise sans ses fonctions vectorielles (`x86`, `neon`) : ni elle ni `zune-core` ne
//! contient alors de code non sûr. Des octets venus d'un périphérique ne sont donc lus par aucun code
//! non sûr, pour une à deux millisecondes de plus par image de 1920 × 1080 sur la machine d'essai.
//! Vérifié pour les versions 0.5.17 et 0.5.5, À REFAIRE À CHAQUE CHANGEMENT DE VERSION : `zune-jpeg`
//! porte bien `forbid(unsafe_code)`, mais cargo ne fait pas respecter cette interdiction pour une crate
//! du registre.
//!
//! Seule la luminance est reconstruite : la chrominance est lue pour avancer dans les données, jamais
//! transformée. Mode strict : une image incomplète est refusée, au lieu d'être complétée en gris, dans
//! presque tous les cas. Quelques coupes proches de la fin passent, quand les octets qui suivent se lisent
//! comme la fin de l'image : il ne manque alors, le plus souvent, que de la couleur ; au pire vu, les
//! huit dernières rangées sont fausses. Les contrôles d'intégrité de la réception sont en aval.

use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

use crate::mjpeg::decode_with;

/// Luminance de l'image `data`, attendue en `width` × `height`, dans `out` ([`crate::mjpeg::ToLuma`]).
pub fn decode(data: &[u8], width: u32, height: u32, out: &mut Vec<u8>) -> Result<(), String> {
    decode_with(luminance, data, width, height, out)
}

/// Appel de `zune-jpeg` sur une image déjà contrôlée.
fn luminance(data: &[u8], w: usize, h: usize, out: &mut Vec<u8>) -> Result<(), String> {
    let said = |e| format!("image MJPEG illisible (décodeur : {e})");
    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::Luma)
        .set_strict_mode(true)
        .set_max_width(w)
        .set_max_height(h);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(data), options);
    decoder.decode_headers().map_err(said)?;
    if decoder.output_buffer_size() != Some(w * h) {
        return Err("image MJPEG d'une autre taille que celle du mode".into());
    }
    out.resize(w * h, 0);
    decoder.decode_into(out).map_err(said)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mjpeg::tests::{scene, Jpeg, Random, ACCEPTED};

    /// Plus grand écart et écart quadratique moyen entre la luminance décodée et celle d'origine.
    fn gap(got: &[u8], want: &[u8]) -> (u8, f64) {
        assert_eq!(got.len(), want.len());
        let all = || got.iter().zip(want).map(|(a, b)| a.abs_diff(*b));
        let squares: f64 = all().map(|d| f64::from(d).powi(2)).sum();
        (all().max().unwrap(), (squares / want.len() as f64).sqrt())
    }

    /// Images de référence : chaque échantillonnage admis, tailles non multiples de 8 ni de 16, avec et
    /// sans tables de Huffman, avec et sans reprise. Sans quantification, l'écart ne vient que des
    /// arrondis des deux transformées : 2 niveaux sur 255 au plus.
    #[test]
    fn the_luminance_of_every_admitted_image_comes_back() {
        let mut out = Vec::new();
        for (w, h) in [
            (1, 1),
            (7, 5),
            (8, 8),
            (15, 17),
            (16, 16),
            (17, 33),
            (31, 3),
            (33, 40),
            (100, 75),
            (333, 77),
        ] {
            let luma = scene(w, h, 20);
            for factors in ACCEPTED {
                for (tables, restart) in [(true, 0), (false, 0), (true, 1), (false, 3)] {
                    let d = Jpeg {
                        factors,
                        tables,
                        restart,
                        ..Jpeg::new(w, h, &luma)
                    }
                    .encode();
                    let what = format!("{w}x{h} {factors:?} tables {tables} reprise {restart}");
                    decode(&d, w as u32, h as u32, &mut out)
                        .unwrap_or_else(|e| panic!("{what} : {e}"));
                    let (worst, _) = gap(&out, &luma);
                    assert!(worst <= 2, "{what} : écart {worst}");
                }
            }
        }
    }

    /// Compression ordinaire (table de l'annexe K divisée par deux) : la perte est celle du codage, et
    /// reste du même ordre que le bruit de la scène.
    #[test]
    fn ordinary_compression_keeps_the_scene() {
        let luma = scene(640, 360, 10);
        let d = Jpeg {
            quant: 50,
            tables: false,
            ..Jpeg::new(640, 360, &luma)
        }
        .encode();
        let mut out = Vec::new();
        decode(&d, 640, 360, &mut out).unwrap();
        let (worst, rms) = gap(&out, &luma);
        println!(
            "{} octets, écart {worst} au plus, {rms:.2} en moyenne",
            d.len()
        );
        assert!(worst <= 48 && rms <= 7.0, "{worst} {rms}");
    }

    /// Image coupée où que ce soit : refusée si rien ne suit, ou seulement une marque de fin. Suivie
    /// d'autres octets, quelques coupes passent près de la fin (limite connue). Après des zéros, il ne
    /// manque alors que de la couleur (image en couleur) ; sinon, seule la dernière bande de blocs peut être fausse.
    #[test]
    fn a_truncated_image_is_refused() {
        let (w, h) = (64, 48);
        let luma = scene(w, h, 20);
        let d = Jpeg::new(w, h, &luma).encode();
        let mut out = Vec::new();
        for (end, sound) in [
            (&[][..], None),
            (&[0xff, 0xd9], None),
            (&[0; 9], Some(h)),
            (&[0, 0xff, 0xd9], Some(h)),
            (&[0x55, 0xff, 0xd9], Some(h - 8)),
        ] {
            let (mut passed, mut missing) = (0, 0);
            for n in 0..d.len() - 4 {
                let cut = [&d[..n], end].concat();
                if decode(&cut, w as u32, h as u32, &mut out).is_err() {
                    continue;
                }
                let sound = w * sound.unwrap_or_else(|| panic!("{n} octets sur {}", d.len()));
                assert!(gap(&out[..sound], &luma[..sound]).0 <= 2, "{n} octets");
                (passed, missing) = (passed + 1, missing.max(d.len() - n));
            }
            println!(
                "suite {end:02x?} : {passed} coupes admises sur {}, {missing} octets manquants au plus",
                d.len()
            );
        }
        for end in [&[][..], &[0; 9]] {
            let cut = [&d[..d.len() - 2], end].concat();
            decode(&cut, 64, 48, &mut out).unwrap();
            assert!(gap(&out, &luma).0 <= 2);
        }
    }

    /// Images sans couleur, marque de fin ôtée, avec et sans remplissage du tampon : toutes sont lues, y
    /// compris celles dont le dernier octet codé est nul.
    #[test]
    fn grey_images_without_an_end_marker_are_all_read() {
        let mut out = Vec::new();
        let mut ends_with_zero = 0;
        for k in 0..800 {
            let (w, h) = (17 + k % 48, 9 + k % 31);
            let luma = scene(w, h, k as u32 % 60);
            let d = Jpeg {
                factors: ACCEPTED[k % 8],
                grey: true,
                ..Jpeg::new(w, h, &luma)
            }
            .encode();
            let cut = &d[..d.len() - 2];
            ends_with_zero += usize::from(cut.ends_with(&[0]));
            for data in [cut.to_vec(), [cut, &[0; 40]].concat()] {
                decode(&data, w as u32, h as u32, &mut out)
                    .unwrap_or_else(|e| panic!("image {k} ({w}x{h}) : {e}"));
                assert!(gap(&out, &luma).0 <= 2, "image {k}");
            }
        }
        println!("800 images lues, dont {ends_with_zero} finissent par un octet nul");
        assert!(ends_with_zero > 20, "{ends_with_zero}");
    }

    /// Images abîmées à graine fixe : acceptées ou refusées, jamais de panique (celle de la bibliothèque
    /// comprise, qui serait rendue sous un autre texte), et jamais d'autre taille que celle du mode.
    #[test]
    fn damaged_images_never_panic() {
        let mut r = Random(0x5eed);
        let mut out = Vec::new();
        let (mut read, mut refused) = (0, 0);
        for (k, factors) in ACCEPTED.iter().cycle().take(24).enumerate() {
            let (w, h) = [(16, 16), (33, 17), (64, 48)][k / 8];
            let luma = scene(w, h, 20);
            let d = Jpeg {
                factors,
                quant: 30,
                tables: k % 2 == 0,
                restart: k % 3,
                ..Jpeg::new(w, h, &luma)
            }
            .encode();
            for _ in 0..1500 {
                match decode(&r.spoil(&d), w as u32, h as u32, &mut out) {
                    Ok(()) => {
                        assert_eq!(out.len(), w * h);
                        read += 1;
                    }
                    Err(e) => {
                        assert!(!e.contains("a échoué"), "panique du décodeur");
                        refused += 1;
                    }
                }
            }
        }
        println!("{read} lues, {refused} refusées");
        assert!(read > 1000 && refused > 1000);
    }

    /// Temps par image, à lancer en version optimisée :
    /// `cargo test -p vq-webcam-rx --release --lib -- --ignored --nocapture decoding_time`.
    #[test]
    #[ignore = "mesure de temps, en version optimisée"]
    fn decoding_time() {
        let mut out = Vec::new();
        for (w, h) in [(1920, 1080), (1280, 720)] {
            for (factors, name) in [(ACCEPTED[4], "4:2:2"), (ACCEPTED[6], "4:2:0")] {
                for (noise, quant) in [(2, 100), (3, 50), (10, 50), (10, 25)] {
                    let luma = scene(w, h, noise);
                    let d = Jpeg {
                        factors,
                        quant,
                        tables: false,
                        ..Jpeg::new(w, h, &luma)
                    }
                    .encode();
                    let mut ms: Vec<f64> = (0..300)
                        .map(|_| {
                            let start = std::time::Instant::now();
                            decode(&d, w as u32, h as u32, &mut out).unwrap();
                            start.elapsed().as_secs_f64() * 1000.0
                        })
                        .collect();
                    ms.sort_by(f64::total_cmp);
                    println!(
                        "{w}x{h} {name} {:>4} Ko : médiane {:.2} ms, 99 % sous {:.2} ms, pire {:.2} ms",
                        d.len() / 1000,
                        ms[150],
                        ms[296],
                        ms[299]
                    );
                }
            }
        }
    }
}
