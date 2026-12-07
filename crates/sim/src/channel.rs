//! Canal complet : paramètres sérialisables, capture d'une image, simulateur cadencé.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::clock::{CameraClock, CaptureKind, ClockParams};
use crate::display::{
    DisplayModel, DisplayParams, PwmParams, ScreenSource, SubpixelLayout, SubpixelOrder,
};
use crate::error::{check_range, SimError};
use crate::homography::{Homography, ScreenView};
use crate::image::{checked_pixels, LinearImage, LumaFrame};
use crate::optics::{
    axis_weights, blur_separable, gaussian_kernel, Aperture1D, Band, Footprint, PreparedFrame,
    DIRECT_MAX,
};
use crate::rng::{derive_key, gaussian, positioned_rng, GilbertElliott, DOMAIN_NOISE};
use crate::tone::{Quantizer, TransferCurve};

/// Géométrie écran -> capteur.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Geometry {
    /// Coordonnées écran = coordonnées capteur.
    Identity,
    /// Matrice explicite (écran -> capteur).
    Matrix { m: [[f64; 3]; 3] },
    /// Écran observé par une caméra sténopé (voir [`ScreenView`]).
    ScreenView(ScreenView),
}

/// Lumière parasite additive (reflets, éclairage ambiant), en unités de luminance relative,
/// constante pendant l'exposition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmbientParams {
    /// Fond uniforme.
    pub constant: f64,
    /// Variation linéaire d'un bord à l'autre (de -g à +g entre bord gauche et bord droit).
    pub gradient_x: f64,
    pub gradient_y: f64,
    /// Amplitude d'une tache spéculaire gaussienne (0 = absente).
    pub spot_amplitude: f64,
    /// Centre de la tache, en fraction de largeur/hauteur capteur.
    pub spot_x: f64,
    pub spot_y: f64,
    /// Écart-type de la tache, en fraction de la hauteur capteur.
    pub spot_radius: f64,
}

impl AmbientParams {
    pub fn none() -> Self {
        AmbientParams {
            constant: 0.0,
            gradient_x: 0.0,
            gradient_y: 0.0,
            spot_amplitude: 0.0,
            spot_x: 0.5,
            spot_y: 0.5,
            spot_radius: 0.1,
        }
    }

    fn validate(&self) -> Result<(), SimError> {
        check_range("ambient.constant", self.constant, 0.0, 10.0)?;
        check_range("ambient.gradient_x", self.gradient_x, -10.0, 10.0)?;
        check_range("ambient.gradient_y", self.gradient_y, -10.0, 10.0)?;
        check_range("ambient.spot_amplitude", self.spot_amplitude, 0.0, 100.0)?;
        check_range("ambient.spot_x", self.spot_x, -1.0, 2.0)?;
        check_range("ambient.spot_y", self.spot_y, -1.0, 2.0)?;
        check_range("ambient.spot_radius", self.spot_radius, 1e-4, 10.0)?;
        Ok(())
    }
}

/// Optique : flou, vignettage, gain spatial, lumière parasite.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpticsParams {
    /// Écart-type de la PSF gaussienne en pixels capteur (0 = pas de flou).
    pub psf_sigma_px: f64,
    /// Perte relative de gain aux coins : `gain = 1 - vignetting * r^2`, r = 1 au coin.
    pub vignetting: f64,
    /// Gain spatial linéaire (non-uniformité de l'éclairement), de -g à +g d'un bord à l'autre.
    pub gain_gradient_x: f64,
    pub gain_gradient_y: f64,
    pub ambient: AmbientParams,
}

impl OpticsParams {
    pub fn none() -> Self {
        OpticsParams {
            psf_sigma_px: 0.0,
            vignetting: 0.0,
            gain_gradient_x: 0.0,
            gain_gradient_y: 0.0,
            ambient: AmbientParams::none(),
        }
    }

    fn validate(&self) -> Result<(), SimError> {
        check_range("optics.psf_sigma_px", self.psf_sigma_px, 0.0, 10.0)?;
        check_range("optics.vignetting", self.vignetting, 0.0, 1.0)?;
        check_range("optics.gain_gradient_x", self.gain_gradient_x, -1.0, 1.0)?;
        check_range("optics.gain_gradient_y", self.gain_gradient_y, -1.0, 1.0)?;
        self.ambient.validate()
    }
}

/// Matrice de filtres colorés du capteur.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cfa {
    /// Capteur monochrome : un photosite par pixel de sortie, sensible à R, V, B selon les
    /// poids de luma BT.601 (0,299 ; 0,587 ; 0,114).
    Mono,
    /// Mosaïque de Bayer RGGB à deux fois la résolution de sortie, réduite 2 × 2 par l'ISP :
    /// chaque pixel de sortie combine ses quatre photosites (R en haut à gauche, V en haut à
    /// droite et en bas à gauche, B en bas à droite) avec les poids de luma BT.601. Chaque plan
    /// de couleur est donc échantillonné au pas d'un pixel de sortie, sans filtre passe-bas.
    BayerRggb,
}

/// Échantillonnage physique par photosites : le flou optique (`optics.psf_sigma_px`) est
/// appliqué AVANT l'échantillonnage, analytiquement, puis chaque photosite intègre la lumière
/// sur son ouverture. Activé aussi, en capteur mono à ouverture 1, par une structure de
/// sous-pixels de l'écran.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhotositeSampling {
    pub cfa: Cfa,
    /// Côté de la zone sensible d'un photosite, en fraction du pas (microlentilles comprises),
    /// dans `]0, 1]` ; une petite valeur approche l'échantillonnage ponctuel.
    pub aperture: f64,
}

impl PhotositeSampling {
    fn validate(&self) -> Result<(), SimError> {
        check_range("sensor.photosites.aperture", self.aperture, 0.001, 1.0)
    }
}

/// Traitements spatiaux de l'ISP, appliqués aux codes non linéaires (après la courbe de réponse,
/// avant la quantification 8 bits) : débruitage gaussien puis accentuation par masque flou
/// `c + amount * (c - flou(c))`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IspParams {
    /// Écart-type du débruitage (pixels capteur) ; 0 = aucun.
    pub denoise_sigma_px: f64,
    /// Gain d'accentuation ; 0 = aucune.
    pub sharpen_amount: f64,
    /// Écart-type du flou du masque d'accentuation (pixels capteur).
    pub sharpen_sigma_px: f64,
}

impl IspParams {
    fn validate(&self) -> Result<(), SimError> {
        check_range(
            "sensor.isp.denoise_sigma_px",
            self.denoise_sigma_px,
            0.0,
            5.0,
        )?;
        check_range("sensor.isp.sharpen_amount", self.sharpen_amount, 0.0, 5.0)?;
        check_range(
            "sensor.isp.sharpen_sigma_px",
            self.sharpen_sigma_px,
            0.3,
            5.0,
        )
    }
}

/// Bougé : vitesse apparente constante de l'image de l'écran sur le capteur pendant la capture
/// (main qui dérive). La position de référence (géométrie) est atteinte au milieu de la capture,
/// à `t0 + (readout + exposition) / 2`. Produit un flou de bougé pendant l'exposition et un
/// cisaillement par le rolling shutter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotionParams {
    /// Vitesse horizontale (pixels capteur par seconde).
    pub vx_px_s: f64,
    /// Vitesse verticale (pixels capteur par seconde).
    pub vy_px_s: f64,
}

impl MotionParams {
    fn validate(&self) -> Result<(), SimError> {
        check_range("motion.vx_px_s", self.vx_px_s, -100_000.0, 100_000.0)?;
        check_range("motion.vy_px_s", self.vy_px_s, -100_000.0, 100_000.0)
    }
}

/// Pas maximal (pixels capteur) entre deux positions successives du bougé pendant l'exposition.
const MOTION_STEP_PX: f64 = 0.25;
/// Nombre maximal de sous-fenêtres d'exposition pour le bougé (borne de coût).
const MAX_MOTION_STEPS: usize = 64;
/// Demi-largeur maximale (pixels écran) d'un noyau d'échantillonnage physique (borne de coût).
const MAX_PHYSICAL_SUPPORT: f64 = 128.0;
/// Poids de luma BT.601 (R, V, B).
const LUMA: [f64; 3] = [0.299, 0.587, 0.114];

/// Capteur : résolution, exposition, rolling shutter, bruit, réponse, quantification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SensorParams {
    pub width: u32,
    pub height: u32,
    /// Durée d'exposition de chaque ligne (s) ; 0 = échantillonnage instantané.
    pub exposure_s: f64,
    /// Décalage entre le début d'exposition de la première et de la dernière ligne (s) ;
    /// 0 = obturateur global. La ligne y démarre à `t0 + y * readout / H`.
    pub readout_s: f64,
    /// Gain global (exposition automatique) appliqué à la lumière moyenne reçue.
    pub exposure_gain: f64,
    /// Électrons correspondant à la pleine échelle (1.0) : fixe le bruit de grenaille,
    /// de variance `e / full_well_e` en unités normalisées. 0 = pas de bruit de grenaille.
    pub full_well_e: f64,
    /// Écart-type du bruit de lecture, en unités normalisées (pleine échelle = 1).
    pub read_noise: f64,
    /// Réponse non linéaire de la caméra (ISP), appliquée après saturation au puits plein.
    pub tone: TransferCurve,
    /// Échantillonnage physique par photosites ; `None` = intégration surfacique idéale de
    /// chaque pixel capteur (préfiltre boîte, PSF appliquée après). Absent du JSON = `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photosites: Option<PhotositeSampling>,
    /// Débruitage et accentuation de l'ISP ; `None` = aucun. Absent du JSON = `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub isp: Option<IspParams>,
}

impl SensorParams {
    fn validate(&self) -> Result<(), SimError> {
        if let Some(p) = &self.photosites {
            p.validate()?;
        }
        if let Some(i) = &self.isp {
            i.validate()?;
        }
        checked_pixels(self.width, self.height)?;
        check_range("sensor.exposure_s", self.exposure_s, 0.0, 1.0)?;
        check_range("sensor.readout_s", self.readout_s, 0.0, 1.0)?;
        check_range("sensor.exposure_gain", self.exposure_gain, 0.0, 100.0)?;
        check_range("sensor.full_well_e", self.full_well_e, 0.0, 1e7)?;
        if self.full_well_e > 0.0 && self.full_well_e < 1.0 {
            return Err(SimError::InvalidParam(
                "sensor.full_well_e doit être 0 ou >= 1".into(),
            ));
        }
        check_range("sensor.read_noise", self.read_noise, 0.0, 1.0)?;
        self.tone.validate()
    }
}

/// Ensemble des paramètres d'une simulation, sérialisable en JSON avec sa seed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChannelParams {
    /// Seed maîtresse : bruit, horloge et présentations manquées en dérivent par domaine.
    pub seed: u64,
    pub display: DisplayParams,
    pub geometry: Geometry,
    pub optics: OpticsParams,
    pub sensor: SensorParams,
    pub clock: ClockParams,
    /// Bougé pendant la capture ; `None` = géométrie figée. Absent du JSON = `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<MotionParams>,
}

impl ChannelParams {
    /// Canal parfait 1920x1080 : écran linéaire, homographie identité, aucun flou ni bruit,
    /// échantillonnage instantané, réponse linéaire. Seule reste la quantification 8 bits.
    pub fn ideal() -> Self {
        ChannelParams {
            seed: 0,
            display: DisplayParams::ideal(),
            geometry: Geometry::Identity,
            optics: OpticsParams::none(),
            sensor: SensorParams {
                width: 1920,
                height: 1080,
                exposure_s: 0.0,
                readout_s: 0.0,
                exposure_gain: 1.0,
                full_well_e: 0.0,
                read_noise: 0.0,
                tone: TransferCurve::Linear,
                photosites: None,
                isp: None,
            },
            clock: ClockParams::ideal(),
            motion: None,
        }
    }

    /// Smartphone de milieu de gamme tenu sur trépied devant un écran LCD 60 Hz, intérieur.
    /// Ordres de grandeur plausibles, non mesurés sur un appareil précis.
    pub fn typical_phone() -> Self {
        ChannelParams {
            seed: 1,
            display: DisplayParams {
                refresh_hz: 60.0,
                phase_s: 0.0031,
                response_time_s: 0.003,
                tx_encoding: TransferCurve::Srgb,
                quantize_8bit: true,
                panel_curve: TransferCurve::Gamma { gamma: 2.2 },
                peak: 0.85,
                black: 0.004,
                repeat_prob: 0.002,
                subpixels: None,
                pwm: None,
            },
            geometry: Geometry::ScreenView(ScreenView {
                occupancy: 0.85,
                rotation_deg: 2.0,
                yaw_deg: 6.0,
                pitch_deg: -4.0,
                offset_x_px: 12.0,
                offset_y_px: -8.0,
                hfov_deg: 70.0,
            }),
            optics: OpticsParams {
                psf_sigma_px: 1.0,
                vignetting: 0.25,
                gain_gradient_x: 0.03,
                gain_gradient_y: -0.02,
                ambient: AmbientParams {
                    constant: 0.02,
                    gradient_x: 0.01,
                    gradient_y: 0.005,
                    spot_amplitude: 0.04,
                    spot_x: 0.7,
                    spot_y: 0.3,
                    spot_radius: 0.15,
                },
            },
            sensor: SensorParams {
                width: 1920,
                height: 1080,
                exposure_s: 1.0 / 120.0,
                readout_s: 0.020,
                exposure_gain: 1.0,
                full_well_e: 6000.0,
                read_noise: 0.002,
                tone: TransferCurve::Srgb,
                photosites: None,
                isp: None,
            },
            clock: ClockParams {
                fps: 29.97,
                phase_s: 0.0047,
                jitter_s: 0.0003,
                clock_offset_s: 1234.5,
                drift_ppm: 20.0,
                loss: GilbertElliott {
                    p_good_to_bad: 0.01,
                    p_bad_to_good: 0.3,
                    loss_good: 0.002,
                    loss_bad: 0.3,
                },
                duplicate_prob: 0.002,
            },
            motion: None,
        }
    }

    /// Conditions difficiles : écran incliné et éloigné, flou fort, reflet spéculaire, faible
    /// lumière (bruit élevé), courbe d'ISP contrastée, réponse d'écran lente, pertes en rafale.
    pub fn harsh() -> Self {
        ChannelParams {
            seed: 2,
            display: DisplayParams {
                refresh_hz: 60.0,
                phase_s: 0.0117,
                response_time_s: 0.008,
                tx_encoding: TransferCurve::Srgb,
                quantize_8bit: true,
                panel_curve: TransferCurve::Gamma { gamma: 2.5 },
                peak: 0.7,
                black: 0.02,
                repeat_prob: 0.02,
                subpixels: None,
                pwm: None,
            },
            geometry: Geometry::ScreenView(ScreenView {
                occupancy: 0.6,
                rotation_deg: 12.0,
                yaw_deg: 15.0,
                pitch_deg: -12.0,
                offset_x_px: -60.0,
                offset_y_px: 40.0,
                hfov_deg: 75.0,
            }),
            optics: OpticsParams {
                psf_sigma_px: 2.5,
                vignetting: 0.45,
                gain_gradient_x: 0.1,
                gain_gradient_y: -0.08,
                ambient: AmbientParams {
                    constant: 0.08,
                    gradient_x: 0.05,
                    gradient_y: 0.04,
                    spot_amplitude: 0.35,
                    spot_x: 0.3,
                    spot_y: 0.35,
                    spot_radius: 0.12,
                },
            },
            sensor: SensorParams {
                width: 1920,
                height: 1080,
                exposure_s: 0.02,
                readout_s: 0.033,
                exposure_gain: 1.1,
                full_well_e: 1500.0,
                read_noise: 0.006,
                tone: TransferCurve::Points {
                    points: vec![
                        [0.0, 0.0],
                        [0.05, 0.12],
                        [0.18, 0.45],
                        [0.5, 0.78],
                        [1.0, 1.0],
                    ],
                },
                photosites: None,
                isp: None,
            },
            clock: ClockParams {
                fps: 29.5,
                phase_s: 0.0021,
                jitter_s: 0.001,
                clock_offset_s: 98_765.432_1,
                drift_ppm: -80.0,
                loss: GilbertElliott {
                    p_good_to_bad: 0.05,
                    p_bad_to_good: 0.2,
                    loss_good: 0.02,
                    loss_bad: 0.6,
                },
                duplicate_prob: 0.02,
            },
            motion: None,
        }
    }

    /// Smartphone tenu en main devant une dalle à haute densité : base `typical_phone`, plus
    /// les mécanismes que le modèle idéal exclut : sous-pixels RGB en bandes (70 % de surface
    /// émissive) vus par une mosaïque de Bayer réduite 2 × 2 avec un flou optique faible appliqué
    /// avant échantillonnage (moiré), PWM 240 Hz à 50 % de profondeur avec une exposition de
    /// 1/100 s (bandes de rolling shutter), bougé de 40 / -25 px/s, débruitage et accentuation
    /// de l'ISP. Occupation 0,9 de la dimension limitante : une dalle 3200 × 2000 (16:10) y est
    /// vue à 0,9 × 1080 / 2000 = 0,486 pixel capteur par pixel écran. Ordres de grandeur plausibles, non mesurés sur un
    /// appareil précis ; l'amplitude du moiré dépend fortement de `optics.psf_sigma_px`.
    pub fn handheld_structured() -> Self {
        let mut p = ChannelParams::typical_phone();
        p.seed = 3;
        p.display.subpixels = Some(SubpixelLayout {
            order: SubpixelOrder::Rgb,
            fill_x: 0.85,
            fill_y: 0.82,
        });
        p.display.pwm = Some(PwmParams {
            freq_hz: 240.0,
            duty: 0.6,
            depth: 0.5,
            phase_s: 0.0013,
        });
        p.geometry = Geometry::ScreenView(ScreenView {
            occupancy: 0.9,
            rotation_deg: 2.0,
            yaw_deg: 6.0,
            pitch_deg: -4.0,
            offset_x_px: 6.0,
            offset_y_px: -4.0,
            hfov_deg: 70.0,
        });
        p.optics.psf_sigma_px = 0.2;
        p.sensor.exposure_s = 0.01;
        p.sensor.photosites = Some(PhotositeSampling {
            cfa: Cfa::BayerRggb,
            aperture: 0.95,
        });
        p.sensor.isp = Some(IspParams {
            denoise_sigma_px: 0.6,
            sharpen_amount: 0.8,
            sharpen_sigma_px: 1.2,
        });
        p.motion = Some(MotionParams {
            vx_px_s: 40.0,
            vy_px_s: -25.0,
        });
        p
    }

    pub fn validate(&self) -> Result<(), SimError> {
        self.display.validate()?;
        self.optics.validate()?;
        self.sensor.validate()?;
        self.clock.validate()?;
        if let Some(m) = &self.motion {
            m.validate()?;
        }
        match &self.geometry {
            Geometry::Identity => Ok(()),
            Geometry::Matrix { m } => Homography::from_matrix(*m).map(|_| ()),
            Geometry::ScreenView(v) => v.validate(),
        }
    }

    pub fn to_json(&self) -> Result<String, SimError> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Lit et valide des paramètres JSON (champs inconnus refusés).
    pub fn from_json(s: &str) -> Result<Self, SimError> {
        let p: ChannelParams = serde_json::from_str(s)?;
        p.validate()?;
        Ok(p)
    }
}

/// Nombre maximal de présentations distinctes mélangées dans une capture (borne mémoire).
const MAX_PRESENTATIONS_PER_CAPTURE: usize = 64;

/// Cache des présentations préparées (lumière émise intégrée), réutilisées d'une capture à la
/// suivante. À n'utiliser qu'avec UNE source : les entrées sont indexées par numéro de
/// présentation seulement.
pub struct PresentationCache {
    entries: HashMap<i64, Arc<PreparedFrame>>,
    capacity: usize,
}

impl Default for PresentationCache {
    fn default() -> Self {
        PresentationCache::new(6)
    }
}

impl PresentationCache {
    /// `capacity` : nombre d'entrées conservées hors besoins de la capture courante.
    pub fn new(capacity: usize) -> Self {
        PresentationCache {
            entries: HashMap::new(),
            capacity,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Mémoire occupée par les tables (octets).
    pub fn mem_bytes(&self) -> usize {
        self.entries.values().map(|e| e.mem_bytes()).sum()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    fn evict(&mut self, needed: &BTreeSet<i64>) {
        // Le temps avance : une présentation antérieure à toutes celles de la capture courante
        // ne resservira plus (sauf boucle, où elle sera simplement recalculée).
        if let Some(&min_needed) = needed.first() {
            self.entries
                .retain(|k, _| needed.contains(k) || *k > min_needed);
        }
        while self.entries.len() > self.capacity.max(needed.len()) {
            let victim = self
                .entries
                .keys()
                .copied()
                .filter(|k| !needed.contains(k))
                .min();
            match victim {
                Some(k) => {
                    self.entries.remove(&k);
                }
                None => break,
            }
        }
    }
}

/// Cartes spatiales séparables (gain et lumière parasite), précalculées par colonne et ligne.
#[derive(Clone, Debug)]
struct SpatialMaps {
    /// `xn^2`, gradient de gain, gradient ambiant, tache : par colonne.
    x_r2: Vec<f32>,
    x_gain: Vec<f32>,
    x_amb: Vec<f32>,
    x_spot: Vec<f32>,
    y_r2: Vec<f32>,
    y_gain: Vec<f32>,
    y_amb: Vec<f32>,
    y_spot: Vec<f32>,
}

impl SpatialMaps {
    fn new(o: &OpticsParams, w: u32, h: u32) -> SpatialMaps {
        let a = &o.ambient;
        let (wf, hf) = (w as f64, h as f64);
        let sr = a.spot_radius * hf;
        let norm = |i: u32, n: f64| (i as f64 + 0.5) / n - 0.5;
        let spot = |p: f64, c: f64| (-(p - c).powi(2) / (2.0 * sr * sr)).exp() as f32;
        SpatialMaps {
            x_r2: (0..w).map(|x| (norm(x, wf).powi(2) / 0.5) as f32).collect(),
            x_gain: (0..w)
                .map(|x| (2.0 * o.gain_gradient_x * norm(x, wf)) as f32)
                .collect(),
            x_amb: (0..w)
                .map(|x| (2.0 * a.gradient_x * norm(x, wf)) as f32)
                .collect(),
            x_spot: (0..w)
                .map(|x| spot(x as f64 + 0.5, a.spot_x * wf))
                .collect(),
            y_r2: (0..h).map(|y| (norm(y, hf).powi(2) / 0.5) as f32).collect(),
            y_gain: (0..h)
                .map(|y| (2.0 * o.gain_gradient_y * norm(y, hf)) as f32)
                .collect(),
            y_amb: (0..h)
                .map(|y| (2.0 * a.gradient_y * norm(y, hf)) as f32)
                .collect(),
            y_spot: (0..h)
                .map(|y| spot(y as f64 + 0.5, a.spot_y * hf))
                .collect(),
        }
    }
}

/// Résultat interne d'un rendu en lumière : irradiance par pixel + présentations vues.
struct Rendered {
    data: Vec<f32>,
    presentations: Vec<i64>,
}

/// Photosite d'un pixel de sortie (échantillonnage physique).
#[derive(Clone, Debug)]
struct Site {
    /// Centre, en pixels de sortie depuis le coin haut-gauche du pixel.
    dx: f64,
    dy: f64,
    /// Pas du photosite en pixels de sortie (1 en mono, 1/2 en Bayer).
    pitch: f64,
    /// Bandes émissives horizontales vues par ce photosite (couleur et densité comprises).
    bands_x: Vec<Band>,
    /// Poids dans la valeur de sortie.
    weight: f64,
}

/// Échantillonnage physique : PSF avant échantillonnage, structure de sous-pixels, photosites.
#[derive(Clone, Debug)]
struct PhysicalSampling {
    sites: Vec<Site>,
    band_y: [Band; 1],
    aperture: f64,
    /// Écart-type de la PSF en pixels de sortie.
    sigma: f64,
}

impl PhysicalSampling {
    /// `None` si le modèle idéal (pixels pleins, intégration surfacique) est demandé.
    fn new(params: &ChannelParams) -> Option<PhysicalSampling> {
        let sub = params.display.subpixels.as_ref();
        let sampling = params.sensor.photosites.clone();
        if sub.is_none() && sampling.is_none() {
            return None;
        }
        let sampling = sampling.unwrap_or(PhotositeSampling {
            cfa: Cfa::Mono,
            aperture: 1.0,
        });
        // Bandes horizontales d'une couleur (pixels pleins : bande unique de densité 1).
        let color_band = |c: usize, weight: f64| -> Band {
            match sub {
                Some(s) => {
                    let (start, end) = s.stripe(c);
                    Band {
                        start,
                        end,
                        density: weight * 3.0 / s.fill_x,
                    }
                }
                None => Band {
                    start: 0.0,
                    end: 1.0,
                    density: weight,
                },
            }
        };
        let full = |weight: f64| Band {
            start: 0.0,
            end: 1.0,
            density: weight,
        };
        let sites = match sampling.cfa {
            Cfa::Mono => vec![Site {
                dx: 0.5,
                dy: 0.5,
                pitch: 1.0,
                bands_x: match sub {
                    Some(_) => (0..3).map(|c| color_band(c, LUMA[c])).collect(),
                    None => vec![full(1.0)],
                },
                weight: 1.0,
            }],
            Cfa::BayerRggb => [
                (0.25, 0.25, 0usize, LUMA[0]),
                (0.75, 0.25, 1, 0.5 * LUMA[1]),
                (0.25, 0.75, 1, 0.5 * LUMA[1]),
                (0.75, 0.75, 2, LUMA[2]),
            ]
            .into_iter()
            .map(|(dx, dy, c, weight)| Site {
                dx,
                dy,
                pitch: 0.5,
                bands_x: vec![color_band(c, 1.0)],
                weight,
            })
            .collect(),
        };
        let band_y = match sub {
            Some(s) => {
                let (start, end) = s.rows();
                Band {
                    start,
                    end,
                    density: 1.0 / s.fill_y,
                }
            }
            None => full(1.0),
        };
        Some(PhysicalSampling {
            sites,
            band_y: [band_y],
            aperture: sampling.aperture,
            sigma: params.optics.psf_sigma_px,
        })
    }

    /// Noyaux (x, y) d'un photosite de pas `pitch` dont le pixel de sortie a pour demi-côtés
    /// écran `(hx, hy)`.
    fn apertures(&self, pitch: f64, hx: f64, hy: f64) -> (Aperture1D, Aperture1D) {
        let k = pitch * self.aperture;
        (
            Aperture1D::new(hx * k, 2.0 * hx * self.sigma),
            Aperture1D::new(hy * k, 2.0 * hy * self.sigma),
        )
    }
}

/// Sous-fenêtre d'exposition d'une ligne : décalage de bougé (pixels capteur) et poids des
/// présentations.
#[derive(Clone, Debug)]
struct SubWindow {
    dx: f64,
    dy: f64,
    frames: Vec<(i64, f64)>,
}

/// Canal instancié pour une taille d'écran donnée.
#[derive(Clone, Debug)]
pub struct Channel {
    params: ChannelParams,
    display: DisplayModel,
    screen_w: u32,
    screen_h: u32,
    to_sensor: Homography,
    /// Capteur -> écran, orientée pour que w > 0 devant la caméra.
    to_screen: Homography,
    kernel: Vec<f32>,
    tone: Quantizer,
    noise_key: [u8; 32],
    maps: SpatialMaps,
    /// La géométrie réduit assez l'écran pour que des empreintes dépassent `DIRECT_MAX` pixels :
    /// on construit alors la table des sommes cumulées de chaque présentation.
    need_sat: bool,
    /// Échantillonnage physique (sous-pixels, photosites, PSF avant échantillonnage).
    physical: Option<PhysicalSampling>,
}

/// Empreinte du pixel capteur centré en `(px, py)` sur l'écran : centre `(sx, sy)` et
/// demi-côtés `(hx, hy)`. Boîte alignée de côtés égaux aux normes des lignes de la jacobienne
/// de l'homographie inverse : exacte (aire comprise) pour échelle + rotation pure,
/// approximation au premier ordre en perspective. `None` si le rayon ne rencontre pas l'écran
/// devant la caméra.
#[inline]
fn footprint(m: &[[f64; 3]; 3], px: f64, py: f64) -> Option<(f64, f64, f64, f64)> {
    let q0 = m[0][0] * px + m[0][1] * py + m[0][2];
    let q1 = m[1][0] * px + m[1][1] * py + m[1][2];
    let q2 = m[2][0] * px + m[2][1] * py + m[2][2];
    if q2 <= 1e-12 || !q2.is_finite() {
        return None;
    }
    let inv_w = 1.0 / q2;
    let (sx, sy) = (q0 * inv_w, q1 * inv_w);
    let j00 = (m[0][0] - sx * m[2][0]) * inv_w;
    let j01 = (m[0][1] - sx * m[2][1]) * inv_w;
    let j10 = (m[1][0] - sy * m[2][0]) * inv_w;
    let j11 = (m[1][1] - sy * m[2][1]) * inv_w;
    // sqrt plutôt que hypot : pas de risque de débordement à ces échelles, et bien plus rapide.
    let hx = 0.5 * (j00 * j00 + j01 * j01).sqrt().max(1e-3);
    let hy = 0.5 * (j10 * j10 + j11 * j11).sqrt().max(1e-3);
    Some((sx, sy, hx, hy))
}

impl Channel {
    /// Valide les paramètres et précalcule homographie, noyau, tables de quantification.
    pub fn new(params: ChannelParams, screen_w: u32, screen_h: u32) -> Result<Self, SimError> {
        params.validate()?;
        checked_pixels(screen_w, screen_h)?;
        let s = &params.sensor;
        let to_sensor = match &params.geometry {
            Geometry::Identity => Homography::IDENTITY,
            Geometry::Matrix { m } => Homography::from_matrix(*m)?,
            Geometry::ScreenView(v) => {
                Homography::screen_view(screen_w, screen_h, s.width, s.height, v)?
            }
        };
        let inv = to_sensor
            .inverse()
            .ok_or_else(|| SimError::DegenerateHomography("non inversible".into()))?;
        let (cx, cy) = to_sensor
            .apply(screen_w as f64 / 2.0, screen_h as f64 / 2.0)
            .ok_or_else(|| SimError::DegenerateHomography("centre de l'écran à l'infini".into()))?;
        let to_screen = inv.oriented_positive_at(cx, cy);
        // Taille d'empreinte maximale sur une grille de 8 pixels : seulement une décision de
        // performance, le chemin direct restant exact (par repli) si la grille en manque une.
        let mut need_sat = false;
        let step = 8usize;
        'scan: for y in (0..s.height as usize)
            .step_by(step)
            .chain([s.height as usize - 1])
        {
            for x in (0..s.width as usize)
                .step_by(step)
                .chain([s.width as usize - 1])
            {
                if let Some((sx, sy, hx, hy)) =
                    footprint(&to_screen.m, x as f64 + 0.5, y as f64 + 0.5)
                {
                    let visible = sx + hx > 0.0
                        && sy + hy > 0.0
                        && sx - hx < screen_w as f64
                        && sy - hy < screen_h as f64;
                    if visible && 2.0 * hx.max(hy) > (DIRECT_MAX - 1) as f64 - 0.5 {
                        need_sat = true;
                        break 'scan;
                    }
                }
            }
        }
        let physical = PhysicalSampling::new(&params);
        if let Some(ph) = &physical {
            // Le noyau d'échantillonnage physique grandit avec la réduction et le flou : borne
            // de coût vérifiée sur la même grille.
            let mut worst = 0.0f64;
            for y in (0..s.height as usize)
                .step_by(step)
                .chain([s.height as usize - 1])
            {
                for x in (0..s.width as usize)
                    .step_by(step)
                    .chain([s.width as usize - 1])
                {
                    if let Some((_, _, hx, hy)) =
                        footprint(&to_screen.m, x as f64 + 0.5, y as f64 + 0.5)
                    {
                        let (ax, ay) = ph.apertures(1.0, hx, hy);
                        worst = worst.max(ax.support()).max(ay.support());
                    }
                }
            }
            if worst > MAX_PHYSICAL_SUPPORT {
                return Err(SimError::InvalidParam(format!(
                    "échantillonnage physique : noyau de {worst:.0} pixels écran de demi-largeur \
                     (max {MAX_PHYSICAL_SUPPORT}) ; réduire optics.psf_sigma_px ou la réduction \
                     écran -> capteur"
                )));
            }
        }
        Ok(Channel {
            // Chemin physique : pas de table cumulée, et la PSF est intégrée à l'échantillonnage.
            need_sat: need_sat && physical.is_none(),
            kernel: if physical.is_some() {
                vec![1.0]
            } else {
                gaussian_kernel(params.optics.psf_sigma_px)
            },
            physical,
            display: DisplayModel::new(params.display.clone(), params.seed)?,
            tone: Quantizer::for_curve(&s.tone),
            noise_key: derive_key(params.seed, DOMAIN_NOISE),
            maps: SpatialMaps::new(&params.optics, s.width, s.height),
            screen_w,
            screen_h,
            to_sensor,
            to_screen,
            params,
        })
    }

    pub fn params(&self) -> &ChannelParams {
        &self.params
    }

    pub fn display(&self) -> &DisplayModel {
        &self.display
    }

    /// Homographie écran -> capteur effectivement utilisée.
    pub fn homography(&self) -> &Homography {
        &self.to_sensor
    }

    /// Instant de début d'exposition de la ligne `y` pour une capture démarrant à `t0_s`.
    pub fn row_start(&self, t0_s: f64, y: u32) -> f64 {
        let s = &self.params.sensor;
        t0_s + y as f64 * s.readout_s / s.height as f64
    }

    /// Poids temporels (présentation, poids) de chaque ligne capteur, sur toute l'exposition
    /// (bougé ignoré). La somme d'une ligne vaut 1, sauf PWM (facteur d'émission moyen).
    pub fn row_weights(&self, t0_s: f64) -> Vec<Vec<(i64, f64)>> {
        let s = &self.params.sensor;
        let mut memo = HashMap::new();
        (0..s.height)
            .map(|y| {
                self.display
                    .exposure_weights(self.row_start(t0_s, y), s.exposure_s, &mut memo)
            })
            .collect()
    }

    /// Sous-fenêtres d'exposition de chaque ligne. Sans bougé : une seule, identique à
    /// [`Channel::row_weights`]. Avec bougé : l'exposition est découpée en `n` tranches égales
    /// (pas de déplacement <= `MOTION_STEP_PX`, au plus `MAX_MOTION_STEPS`), chacune vue à la
    /// position de son instant médian.
    fn row_plan(&self, t0_s: f64) -> Vec<Vec<SubWindow>> {
        let s = &self.params.sensor;
        let mut memo = HashMap::new();
        let Some(mv) = &self.params.motion else {
            return (0..s.height)
                .map(|y| {
                    vec![SubWindow {
                        dx: 0.0,
                        dy: 0.0,
                        frames: self.display.exposure_weights(
                            self.row_start(t0_s, y),
                            s.exposure_s,
                            &mut memo,
                        ),
                    }]
                })
                .collect();
        };
        let speed = mv.vx_px_s.hypot(mv.vy_px_s);
        let n =
            ((speed * s.exposure_s / MOTION_STEP_PX).ceil() as usize).clamp(1, MAX_MOTION_STEPS);
        let slice = s.exposure_s / n as f64;
        let t_ref = t0_s + 0.5 * (s.readout_s + s.exposure_s);
        (0..s.height)
            .map(|y| {
                let a = self.row_start(t0_s, y);
                (0..n)
                    .map(|k| {
                        let start = a + k as f64 * slice;
                        let dt = start + 0.5 * slice - t_ref;
                        let mut frames = self.display.exposure_weights(start, slice, &mut memo);
                        for f in &mut frames {
                            f.1 /= n as f64;
                        }
                        SubWindow {
                            dx: mv.vx_px_s * dt,
                            dy: mv.vy_px_s * dt,
                            frames,
                        }
                    })
                    .collect()
            })
            .collect()
    }

    fn prepare(
        &self,
        source: &dyn ScreenSource,
        needed: &BTreeSet<i64>,
        cache: &mut PresentationCache,
    ) -> Result<HashMap<i64, Arc<PreparedFrame>>, SimError> {
        if source.dimensions() != (self.screen_w, self.screen_h) {
            return Err(SimError::ImageSize(format!(
                "source {:?} au lieu de {}x{}",
                source.dimensions(),
                self.screen_w,
                self.screen_h
            )));
        }
        let mut out = HashMap::with_capacity(needed.len());
        for &k in needed {
            let pf = match cache.entries.get(&k) {
                Some(pf) if pf.has_sat() || !self.need_sat => Arc::clone(pf),
                _ => {
                    let img = source.presentation(k, self.display.slot_start(k));
                    if (img.width, img.height) != (self.screen_w, self.screen_h) {
                        return Err(SimError::ImageSize(format!(
                            "présentation {k} de {}x{} au lieu de {}x{}",
                            img.width, img.height, self.screen_w, self.screen_h
                        )));
                    }
                    let light = self.display.emitted(&img)?;
                    let pf = Arc::new(PreparedFrame::new(
                        light,
                        self.screen_w as usize,
                        self.screen_h as usize,
                        self.need_sat,
                    ));
                    cache.entries.insert(k, Arc::clone(&pf));
                    pf
                }
            };
            out.insert(k, pf);
        }
        cache.evict(needed);
        Ok(out)
    }

    /// Rendu en lumière : rolling shutter + exposition, homographie avec intégration surfacique,
    /// PSF, lumière parasite, gain spatial. Résultat en unités normalisées du capteur
    /// (1.0 = puits plein), avant bruit et saturation.
    fn render(
        &self,
        source: &dyn ScreenSource,
        t0_s: f64,
        cache: &mut PresentationCache,
    ) -> Result<Rendered, SimError> {
        if !t0_s.is_finite() {
            return Err(SimError::InvalidParam("t0_s non fini".into()));
        }
        let s = &self.params.sensor;
        let (w, h) = (s.width as usize, s.height as usize);
        let plan = self.row_plan(t0_s);
        let needed: BTreeSet<i64> = plan
            .iter()
            .flatten()
            .flat_map(|sw| sw.frames.iter().map(|e| e.0))
            .collect();
        if needed.len() > MAX_PRESENTATIONS_PER_CAPTURE {
            return Err(SimError::InvalidParam(format!(
                "{} présentations dans une capture (max {MAX_PRESENTATIONS_PER_CAPTURE}) : \
                 exposition + readout trop longs pour la cadence écran",
                needed.len()
            )));
        }
        let frames = self.prepare(source, &needed, cache)?;
        // Par ligne : (décalage de bougé, [(présentation préparée, poids)]).
        type RowPlan<'a> = Vec<(f64, f64, Vec<(&'a PreparedFrame, f64)>)>;
        let row_frames: Vec<RowPlan<'_>> = plan
            .iter()
            .map(|r| {
                r.iter()
                    .map(|sw| {
                        let fr = sw
                            .frames
                            .iter()
                            .filter_map(|(k, wgt)| frames.get(k).map(|f| (f.as_ref(), *wgt)))
                            .collect::<Vec<_>>();
                        (sw.dx, sw.dy, fr)
                    })
                    .filter(|(_, _, fr)| !fr.is_empty())
                    .collect()
            })
            .collect();

        let (sw, sh) = (self.screen_w as usize, self.screen_h as usize);
        let m = self.to_screen.m;
        let mut data = vec![0f32; checked_pixels(s.width, s.height)?];
        match &self.physical {
            None => data.par_chunks_mut(w).enumerate().for_each(|(y, out)| {
                let rf = &row_frames[y];
                let py = y as f64 + 0.5;
                for (dx, dy, frs) in rf {
                    for (x, o) in out.iter_mut().enumerate() {
                        let Some((sx, sy, hx, hy)) = footprint(&m, x as f64 + 0.5 - dx, py - dy)
                        else {
                            continue;
                        };
                        let Some(fp) = Footprint::new(sw, sh, sx - hx, sy - hy, sx + hx, sy + hy)
                        else {
                            continue; // hors de l'écran : cadre noir
                        };
                        // Mélange temporel de la ligne (rolling shutter) : une intégrale par
                        // présentation.
                        let mut acc = 0.0f64;
                        for (f, wgt) in frs {
                            acc += wgt * f.integral(&fp);
                        }
                        *o += (acc / (4.0 * hx * hy)) as f32;
                    }
                }
            }),
            Some(ph) => data.par_chunks_mut(w).enumerate().for_each_init(
                || (Vec::new(), Vec::new()),
                |(wx, wy), (y, out)| {
                    for (dx, dy, frs) in &row_frames[y] {
                        for (x, o) in out.iter_mut().enumerate() {
                            let mut acc = 0.0f64;
                            for site in &ph.sites {
                                let px = x as f64 + site.dx - dx;
                                let py = y as f64 + site.dy - dy;
                                let Some((sx, sy, hx, hy)) = footprint(&m, px, py) else {
                                    continue;
                                };
                                let (ax, ay) = ph.apertures(site.pitch, hx, hy);
                                let x0 = axis_weights(sx, &ax, sw, &site.bands_x, wx);
                                if wx.is_empty() {
                                    continue;
                                }
                                let y0 = axis_weights(sy, &ay, sh, &ph.band_y, wy);
                                if wy.is_empty() {
                                    continue;
                                }
                                for (f, wgt) in frs {
                                    acc += site.weight * wgt * f.weighted_sum(x0, wx, y0, wy);
                                }
                            }
                            *o += acc as f32;
                        }
                    }
                },
            ),
        }

        // PSF en lumière linéaire, AVANT toute non-linéarité caméra. Elle est appliquée à l'image
        // déjà intégrée temporellement : l'écart avec un flou par présentation est d'ordre
        // sigma * dw/dy, négligeable car les poids temporels varient sur des centaines de lignes.
        blur_separable(&mut data, w, h, &self.kernel);

        let gain = self.params.sensor.exposure_gain as f32;
        let o = &self.params.optics;
        let (vig, amb_c, spot_a) = (
            o.vignetting as f32,
            o.ambient.constant as f32,
            o.ambient.spot_amplitude as f32,
        );
        let mp = &self.maps;
        data.par_chunks_mut(w).enumerate().for_each(|(y, out)| {
            let (yr2, yg, ya, ys) = (mp.y_r2[y], mp.y_gain[y], mp.y_amb[y], mp.y_spot[y]);
            for (x, v) in out.iter_mut().enumerate() {
                let g =
                    (1.0 - vig * (mp.x_r2[x] + yr2)).max(0.0) * (1.0 + mp.x_gain[x] + yg).max(0.0);
                let amb = (amb_c + mp.x_amb[x] + ya + spot_a * mp.x_spot[x] * ys).max(0.0);
                *v = gain * g * (*v + amb);
            }
        });
        Ok(Rendered {
            data,
            presentations: needed.into_iter().collect(),
        })
    }

    /// Irradiance normalisée reçue par le capteur (avant bruit, saturation et réponse caméra).
    pub fn irradiance(
        &self,
        source: &dyn ScreenSource,
        t0_s: f64,
        cache: &mut PresentationCache,
    ) -> Result<LinearImage, SimError> {
        let r = self.render(source, t0_s, cache)?;
        let s = &self.params.sensor;
        LinearImage::new(s.width, s.height, r.data)
    }

    /// Capture complète d'une image démarrant (ligne 0) à `t0_s`. `capture_index` sélectionne
    /// le flux de bruit : même seed + même index = mêmes octets.
    pub fn capture(
        &self,
        source: &dyn ScreenSource,
        t0_s: f64,
        capture_index: u64,
        cache: &mut PresentationCache,
    ) -> Result<LumaFrame, SimError> {
        self.capture_inner(source, t0_s, capture_index, cache)
            .map(|(f, _)| f)
    }

    /// Capture isolée, sans cache persistant.
    pub fn capture_once(
        &self,
        source: &dyn ScreenSource,
        t0_s: f64,
        capture_index: u64,
    ) -> Result<LumaFrame, SimError> {
        self.capture(source, t0_s, capture_index, &mut PresentationCache::new(0))
    }

    fn capture_inner(
        &self,
        source: &dyn ScreenSource,
        t0_s: f64,
        capture_index: u64,
        cache: &mut PresentationCache,
    ) -> Result<(LumaFrame, Vec<i64>), SimError> {
        let rendered = self.render(source, t0_s, cache)?;
        let s = &self.params.sensor;
        let w = s.width as usize;
        let inv_fw = if s.full_well_e > 0.0 {
            1.0 / s.full_well_e
        } else {
            0.0
        };
        let read_var = s.read_noise * s.read_noise;
        let noisy = inv_fw > 0.0 || read_var > 0.0;
        let mut out = vec![0u8; rendered.data.len()];
        if let Some(isp) = &s.isp {
            // ISP : codes non linéaires en flottant (bruit tiré exactement comme sans ISP),
            // débruitage, accentuation, puis quantification 8 bits.
            let h = s.height as usize;
            let mut codes = vec![0f32; rendered.data.len()];
            codes
                .par_chunks_mut(w)
                .zip(rendered.data.par_chunks(w))
                .enumerate()
                .for_each(|(y, (dst, src))| {
                    let mut rng = positioned_rng(&self.noise_key, capture_index, (y as u128) << 32);
                    for (d, &e) in dst.iter_mut().zip(src) {
                        let e = e as f64;
                        let v = if noisy {
                            let z = gaussian(&mut rng);
                            let sigma = (e.max(0.0) * inv_fw + read_var).sqrt();
                            e + sigma * z
                        } else {
                            e
                        };
                        *d = s.tone.encode(v.clamp(0.0, 1.0)) as f32;
                    }
                });
            blur_separable(&mut codes, w, h, &gaussian_kernel(isp.denoise_sigma_px));
            if isp.sharpen_amount > 0.0 {
                let mut low = codes.clone();
                blur_separable(&mut low, w, h, &gaussian_kernel(isp.sharpen_sigma_px));
                let k = isp.sharpen_amount as f32;
                codes
                    .par_iter_mut()
                    .zip(low.par_iter())
                    .for_each(|(c, l)| *c += k * (*c - l));
            }
            out.par_iter_mut()
                .zip(codes.par_iter())
                .for_each(|(o, &c)| {
                    *o = (255.0 * c.clamp(0.0, 1.0)).round() as u8;
                });
        } else {
            self.quantize_plain(&rendered.data, &mut out, capture_index, inv_fw, read_var);
        }
        let ns = |v: f64| {
            let n = (v * 1e9).round();
            if n.is_finite() && n > 0.0 {
                n as u64
            } else {
                0
            }
        };
        let frame = LumaFrame {
            seq: capture_index,
            width: s.width,
            height: s.height,
            stride: s.width,
            data: out,
            timestamp_ns: ns(t0_s),
            exposure_ns: ns(s.exposure_s),
            readout_ns: ns(s.readout_s),
        };
        Ok((frame, rendered.presentations))
    }

    /// Bruit, saturation, réponse et quantification exacte, sans traitement spatial d'ISP.
    fn quantize_plain(
        &self,
        data: &[f32],
        out: &mut [u8],
        capture_index: u64,
        inv_fw: f64,
        read_var: f64,
    ) {
        let w = self.params.sensor.width as usize;
        let noisy = inv_fw > 0.0 || read_var > 0.0;
        out.par_chunks_mut(w)
            .zip(data.par_chunks(w))
            .enumerate()
            .for_each(|(y, (dst, src))| {
                if !noisy {
                    for (d, &e) in dst.iter_mut().zip(src) {
                        *d = self.tone.code(e);
                    }
                    return;
                }
                // Un flux ChaCha par (capture, ligne) : résultat indépendant du découpage rayon.
                let mut rng = positioned_rng(&self.noise_key, capture_index, (y as u128) << 32);
                for (d, &e) in dst.iter_mut().zip(src) {
                    let z = gaussian(&mut rng);
                    let e = e as f64;
                    // Grenaille : approximation gaussienne de Poisson, variance e/full_well.
                    let sigma = (e.max(0.0) * inv_fw + read_var).sqrt();
                    // Saturation au puits plein puis réponse non linéaire et quantification.
                    *d = self.tone.code((e + sigma * z).clamp(0.0, 1.0) as f32);
                }
            });
    }
}

/// Vérité terrain d'une image délivrée par le simulateur (pour les tests et rapports).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FrameTruth {
    /// Créneau d'horloge caméra (pertes comprises).
    pub clock_index: u64,
    /// Début réel d'exposition de la ligne 0 (temps de simulation).
    pub t_start_s: f64,
    /// `Some(seq)` si l'image est la redélivrance de l'image `seq`.
    pub duplicate_of: Option<u64>,
    /// Créneaux perdus juste avant cette image.
    pub dropped_before: u64,
    /// Présentations écran ayant contribué (au moins une ligne).
    pub presentations: Vec<i64>,
}

/// Image délivrée + vérité terrain.
#[derive(Clone, Debug)]
pub struct SimFrame {
    pub frame: LumaFrame,
    pub truth: FrameTruth,
}

/// Simulation cadencée : horloge caméra indépendante + canal + source écran.
pub struct Simulator<S: ScreenSource> {
    channel: Channel,
    source: S,
    clock: CameraClock,
    cache: PresentationCache,
    last: Option<(LumaFrame, FrameTruth)>,
    next_seq: u64,
}

/// Au-delà, le modèle de pertes est considéré comme bloquant (taux effectif de 100 %).
const MAX_CONSECUTIVE_DROPS: u64 = 100_000;

impl<S: ScreenSource> Simulator<S> {
    pub fn new(params: ChannelParams, source: S) -> Result<Self, SimError> {
        let (sw, sh) = source.dimensions();
        let clock = CameraClock::new(params.clock.clone(), params.seed)?;
        let channel = Channel::new(params, sw, sh)?;
        Ok(Simulator {
            channel,
            source,
            clock,
            cache: PresentationCache::default(),
            last: None,
            next_seq: 0,
        })
    }

    pub fn channel(&self) -> &Channel {
        &self.channel
    }

    pub fn source(&self) -> &S {
        &self.source
    }

    /// Prochaine image délivrée (les pertes sont sautées, les doublons redélivrés).
    pub fn next_frame(&mut self) -> Result<SimFrame, SimError> {
        let mut dropped = 0u64;
        loop {
            let ev = self.clock.next().ok_or(SimError::Starved(dropped))?;
            match ev.kind {
                CaptureKind::Dropped => {
                    dropped += 1;
                    if dropped >= MAX_CONSECUTIVE_DROPS {
                        return Err(SimError::Starved(dropped));
                    }
                }
                CaptureKind::Duplicate if self.last.is_some() => {
                    let (mut frame, prev) = self.last.clone().ok_or(SimError::Starved(0))?;
                    let truth = FrameTruth {
                        clock_index: ev.index,
                        t_start_s: ev.t_start_s,
                        duplicate_of: Some(prev.duplicate_of.unwrap_or(frame.seq)),
                        dropped_before: dropped,
                        presentations: prev.presentations.clone(),
                    };
                    frame.seq = self.next_seq;
                    frame.timestamp_ns = ev.timestamp_ns;
                    self.next_seq += 1;
                    return Ok(SimFrame { frame, truth });
                }
                _ => {
                    let (mut frame, presentations) = self.channel.capture_inner(
                        &self.source,
                        ev.t_start_s,
                        ev.index,
                        &mut self.cache,
                    )?;
                    frame.seq = self.next_seq;
                    frame.timestamp_ns = ev.timestamp_ns;
                    self.next_seq += 1;
                    let truth = FrameTruth {
                        clock_index: ev.index,
                        t_start_s: ev.t_start_s,
                        duplicate_of: None,
                        dropped_before: dropped,
                        presentations,
                    };
                    self.last = Some((frame.clone(), truth.clone()));
                    return Ok(SimFrame { frame, truth });
                }
            }
        }
    }
}
