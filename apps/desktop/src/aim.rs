//! Visée de l'écran Recevoir : couleur du cadre d'après ce que le récepteur sait déjà, et aide
//! à l'exposition d'après l'image d'aperçu. Calculs purs, sans horloge ni fichier.
//!
//! * Cadre : la seule information de position publiée par la session est la part des images de
//!   la dernière seconde où la trame a été vue (marqueurs verrouillés, `locked_last_s`) et où le
//!   bandeau a été lu (`banner_last_s`) ; aucune géométrie (quadrilatère, coins) n'est exposée.
//!   Le cadre est donc gris quand rien n'est vu, orangé quand la trame n'est vue que sur une
//!   partie des images, vert quand elle l'est sur la plupart. Rien n'est détecté ici.
//! * Exposition : faute de zone de trame connue, statistiques de l'IMAGE ENTIÈRE d'aperçu
//!   (luminance moyenne, part des pixels saturés, centile 99). Message seulement s'il persiste
//!   [`HOLD_FRAMES`] images d'aperçu (environ 0,65 s à 12,5 images par seconde), et jamais quand
//!   la réception va bien (bandeau lu sur au moins 90 % des images et signal bon). Aucun réglage
//!   de la caméra n'est changé.

use vq_webcam_rx::rx::ProgressSample;

use crate::progress::{Reading, Signal};

/// Ce que le récepteur voit de l'écran émetteur pendant la dernière seconde.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameSeen {
    /// Rien (ou pas encore de relevé) : cadre gris.
    Nothing,
    /// Trame vue sur une partie des images (moins de [`MOSTLY`]).
    Partly,
    /// Trame vue sur au moins [`MOSTLY`] des images.
    Mostly,
}

/// Part des images où la trame est vue au-delà de laquelle l'écran est « repéré ».
pub const MOSTLY: f64 = 0.6;

/// Lecture du dernier relevé.
pub fn frame_seen(sample: Option<&ProgressSample>) -> FrameSeen {
    match sample.and_then(|s| s.share(s.locked_last_s)) {
        Some(x) if x >= MOSTLY => FrameSeen::Mostly,
        Some(x) if x > 0.0 => FrameSeen::Partly,
        _ => FrameSeen::Nothing,
    }
}

/// La réception va bien : bandeau lu sur au moins 90 % des images de la dernière seconde, et,
/// si un fichier est en cours, signal bon. Les messages d'exposition sont alors tus.
pub fn going_well(sample: Option<&ProgressSample>, reading: Option<&Reading>) -> bool {
    let banner = sample
        .and_then(|s| s.share(s.banner_last_s))
        .is_some_and(|x| x >= 0.9);
    banner && reading.is_none_or(|r| r.signal == Signal::Good)
}

/// Niveau à partir duquel un pixel est compté saturé.
pub const CLIP_LEVEL: u8 = 250;
/// Trop clair : au moins cette part de pixels saturés…
pub const TOO_BRIGHT_CLIPPED: f64 = 0.20;
/// … ou une luminance moyenne d'au moins cette valeur.
pub const TOO_BRIGHT_MEAN: f64 = 210.0;
/// Trop sombre : luminance moyenne sous cette valeur…
///
/// 15 (30 auparavant, seuil non réglé). Mesure de la séance du 2026-12-13
/// (`research/reports/SEANCE_webcam_2026-12-13.md`) : avec la pose courte des réglages recommandés
/// (-7, soit 7,8 ms), la luminance moyenne de l'image entière était de 25 (gain par défaut,
/// étape 4) à 53,5 (gain au maximum, étape 5), et le fichier a été reconstruit dans les deux
/// cas. Le seuil reste nettement sous 25 pour que le parcours simple ne dise pas « image trop
/// sombre » à tort dans ce cas, même quand l'écran émetteur, peu lumineux en pose courte, ne
/// relève pas le centile 99 au-dessus de [`TOO_DARK_P99`].
pub const TOO_DARK_MEAN: f64 = 15.0;
/// … et rien de lumineux dans l'image (centile 99 sous cette valeur : l'écran émetteur, s'il est
/// visible, est la partie la plus claire de l'image).
pub const TOO_DARK_P99: u8 = 90;
/// Images d'aperçu consécutives exigées avant de changer le message.
pub const HOLD_FRAMES: u32 = 8;

/// Statistiques de luminance d'une image d'aperçu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LumaStats {
    /// Moyenne (0 à 255).
    pub mean: f64,
    /// Part des pixels d'au moins [`CLIP_LEVEL`].
    pub clipped: f64,
    /// Centile 99.
    pub p99: u8,
}

/// Statistiques d'un plan de luminance (`None` s'il est vide).
pub fn luma_stats(luma: &[u8]) -> Option<LumaStats> {
    if luma.is_empty() {
        return None;
    }
    let mut hist = [0u64; 256];
    for &v in luma {
        hist[usize::from(v)] += 1;
    }
    let n = luma.len() as u64;
    let sum: u64 = hist.iter().enumerate().map(|(v, c)| v as u64 * c).sum();
    let clipped: u64 = hist[usize::from(CLIP_LEVEL)..].iter().sum();
    // Centile 99 : plus petite valeur v telle qu'au moins 99 % des pixels soient ≤ v.
    let target = (n * 99).div_ceil(100);
    let mut acc = 0u64;
    let mut p99 = 255u8;
    for (v, c) in hist.iter().enumerate() {
        acc += c;
        if acc >= target {
            p99 = v as u8;
            break;
        }
    }
    Some(LumaStats {
        mean: sum as f64 / n as f64,
        clipped: clipped as f64 / n as f64,
        p99,
    })
}

/// Exposition d'une image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exposure {
    Fine,
    TooBright,
    TooDark,
}

/// Classement d'une image d'aperçu.
pub fn classify(s: &LumaStats) -> Exposure {
    if s.clipped >= TOO_BRIGHT_CLIPPED || s.mean >= TOO_BRIGHT_MEAN {
        Exposure::TooBright
    } else if s.mean < TOO_DARK_MEAN && s.p99 < TOO_DARK_P99 {
        Exposure::TooDark
    } else {
        Exposure::Fine
    }
}

/// Suivi de l'exposition sur les images d'aperçu successives (message stable).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExposureWatch {
    shown: Exposure,
    candidate: Exposure,
    run: u32,
    /// Statistiques de la dernière image (« Détails »).
    pub last: Option<LumaStats>,
}

impl Default for ExposureWatch {
    fn default() -> ExposureWatch {
        ExposureWatch {
            shown: Exposure::Fine,
            candidate: Exposure::Fine,
            run: 0,
            last: None,
        }
    }
}

impl ExposureWatch {
    /// Nouvelle image d'aperçu.
    pub fn push(&mut self, s: LumaStats) {
        let c = classify(&s);
        if c == self.candidate {
            self.run = self.run.saturating_add(1);
        } else {
            self.candidate = c;
            self.run = 1;
        }
        if self.run >= HOLD_FRAMES {
            self.shown = c;
        }
        self.last = Some(s);
    }

    /// État retenu.
    #[cfg(test)]
    pub fn exposure(&self) -> Exposure {
        self.shown
    }

    /// Message en langage courant, sauf si la réception va bien.
    pub fn hint(&self, going_well: bool) -> Option<&'static str> {
        if going_well {
            return None;
        }
        match self.shown {
            Exposure::Fine => None,
            Exposure::TooBright => Some(crate::plain::TOO_BRIGHT),
            Exposure::TooDark => Some(crate::plain::TOO_DARK),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(processed: u64, locked: u64, banner: u64) -> ProgressSample {
        ProgressSample {
            t_s: 1.0,
            images: processed,
            images_last_s: processed,
            lost: 0,
            refused: 0,
            processed_last_s: processed,
            locked_last_s: locked,
            banner_last_s: banner,
            states: 0,
            states_last_s: 0,
            types: Vec::new(),
            blocks_decoded: 0,
            blocks_shown: 0,
            verified_bytes: None,
            file_size: None,
            file_name: None,
            symbols_unique: 0,
            symbols_received: 0,
            symbols_needed: None,
            symbols_useful: None,
            fraction: None,
            rate_bytes_per_s: None,
            y_mean: 100.0,
            complete: false,
            pending_file: None,
        }
    }

    #[test]
    fn frame_colour_follows_what_the_receiver_reports() {
        assert_eq!(frame_seen(None), FrameSeen::Nothing);
        assert_eq!(frame_seen(Some(&sample(0, 0, 0))), FrameSeen::Nothing);
        assert_eq!(frame_seen(Some(&sample(30, 0, 0))), FrameSeen::Nothing);
        assert_eq!(frame_seen(Some(&sample(30, 10, 0))), FrameSeen::Partly);
        assert_eq!(frame_seen(Some(&sample(30, 18, 0))), FrameSeen::Mostly);
        assert_eq!(frame_seen(Some(&sample(30, 30, 30))), FrameSeen::Mostly);
        assert!(going_well(Some(&sample(30, 30, 27)), None));
        assert!(!going_well(Some(&sample(30, 30, 26)), None));
        assert!(!going_well(None, None));
        let lost = Reading {
            fraction: 0.5,
            remaining_s: None,
            signal: Signal::Lost,
        };
        assert!(!going_well(Some(&sample(30, 30, 30)), Some(&lost)));
    }

    #[test]
    fn luma_statistics() {
        assert!(luma_stats(&[]).is_none());
        let s = luma_stats(&[0, 255, 255, 2]).unwrap();
        assert!((s.mean - 128.0).abs() < 1e-9);
        assert!((s.clipped - 0.5).abs() < 1e-9);
        assert_eq!(s.p99, 255);
        let mut v = vec![10u8; 990];
        v.extend([200u8; 10]);
        assert_eq!(luma_stats(&v).unwrap().p99, 10);
        v.push(200);
        assert_eq!(luma_stats(&v).unwrap().p99, 200);
    }

    fn img(fill: u8, bright: usize, level: u8) -> Vec<u8> {
        let mut v = vec![fill; 1000];
        v[..bright].fill(level);
        v
    }

    /// Classement : écran saturé dans une pièce sombre (trop clair), pièce sombre sans écran
    /// lumineux (trop sombre), pièce sombre AVEC un écran visible (bien), image moyenne (bien).
    #[test]
    fn exposure_is_classified_from_the_whole_image() {
        let c = |v: Vec<u8>| classify(&luma_stats(&v).unwrap());
        assert_eq!(c(img(40, 300, 255)), Exposure::TooBright);
        assert_eq!(c(img(220, 0, 0)), Exposure::TooBright);
        assert_eq!(c(img(8, 5, 60)), Exposure::TooDark);
        assert_eq!(c(img(10, 50, 180)), Exposure::Fine);
        assert_eq!(c(img(110, 100, 252)), Exposure::Fine);
    }

    /// Pose courte de la séance du 2026-12-13 : luminance moyenne de 25 à 54 et réception
    /// réussie ; jamais « trop sombre », même sans partie claire au centile 99 (écran émetteur
    /// peu lumineux en pose de 7,8 ms). Sous le seuil, une image presque noire l'est toujours.
    #[test]
    fn short_exposure_of_the_session_is_not_too_dark() {
        let c = |v: Vec<u8>| classify(&luma_stats(&v).unwrap());
        for mean in [25u8, 40, 54] {
            assert_eq!(c(img(mean, 0, 0)), Exposure::Fine, "moyenne {mean}");
        }
        // Moyenne 23,2 et centile 99 à 80 : « trop sombre » avec l'ancien seuil (30).
        let s = luma_stats(&img(22, 20, 80)).unwrap();
        assert!(s.mean < 30.0 && s.p99 < TOO_DARK_P99, "{s:?}");
        assert_eq!(classify(&s), Exposure::Fine);
        assert_eq!(c(img(14, 0, 0)), Exposure::TooDark);
    }

    /// Le message ne change qu'après HOLD_FRAMES images d'aperçu concordantes, et se tait quand
    /// la réception va bien.
    #[test]
    fn hint_needs_a_steady_condition_and_stays_quiet_when_all_goes_well() {
        let bright = luma_stats(&img(40, 300, 255)).unwrap();
        let fine = luma_stats(&img(110, 0, 0)).unwrap();
        let mut w = ExposureWatch::default();
        for _ in 0..HOLD_FRAMES - 1 {
            w.push(bright);
        }
        assert_eq!(w.hint(false), None);
        w.push(fine);
        for _ in 0..HOLD_FRAMES - 1 {
            w.push(bright);
        }
        assert_eq!(w.hint(false), None, "série interrompue");
        w.push(bright);
        assert_eq!(w.exposure(), Exposure::TooBright);
        assert_eq!(w.hint(false), Some(crate::plain::TOO_BRIGHT));
        assert_eq!(w.hint(true), None);
        for _ in 0..HOLD_FRAMES - 1 {
            w.push(fine);
        }
        assert_eq!(w.hint(false), Some(crate::plain::TOO_BRIGHT), "pas encore");
        w.push(fine);
        assert_eq!(w.hint(false), None);
        let dark = luma_stats(&img(10, 0, 0)).unwrap();
        for _ in 0..HOLD_FRAMES {
            w.push(dark);
        }
        assert_eq!(w.hint(false), Some(crate::plain::TOO_DARK));
        assert_eq!(w.last, Some(dark));
    }
}
