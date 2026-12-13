//! Démodulateur P0 : plan de luminance → paquets V1 validés (RS + CRC).
//!
//! # Étapes d'une capture
//!
//! 1. **Entrée** : validation de [`FrameMeta`] contre le tampon (arithmétique vérifiée),
//!    recadrage, copie compacte seulement si `pixel_stride ≠ 1` ou profondeur ≠ 8 bits.
//! 2. **Marqueurs** ([`crate::detect`]) : recherche complète (image réduite 2 × 2 au-delà de
//!    1600 lignes) ou, en suivi, dans des fenêtres autour des positions précédentes ;
//!    redétection complète périodique ou dès que la géométrie se dégrade.
//! 3. **Géométrie** ([`crate::homography`]) : homographie aux moindres carrés sur les coins des
//!    marqueurs (3 marqueurs suffisent), contrôle du résidu et de l'orientation ; l'orientation
//!    de l'écran dans l'image découle des IDs, quelle que soit la rotation de la caméra.
//! 4. **Photométrie** ([`crate::calib`]) : LUT par étalons haut/bas, puis second raffinement
//!    des coins en lumière linéaire (bord flou sans biais de gamma) et nouvel ajustement.
//! 5. **Tuiles**, en deux phases éventuellement parallèles (rayon) : raffinement local par
//!    l'anneau en damier, échantillonnage des centres de sous-cellules en lumière linéaire,
//!    analyse Haar, régression des pilotes ; puis mise en commun des a priori, modèle de canal
//!    complet (mélange + interférences), décisions avec confiance, RS(96,60) avec effacements
//!    puis CRC via [`PacketV1::from_wire`]. La voie B est tentée en premier, chaque voie de
//!    détail indépendamment. Si B échoue dans une tuile où ses pilotes sont actifs, un repli
//!    ajuste seuil et gain par bandes de lignes du capteur, ancrés sur l'anneau en damier
//!    (gradation PWM, scintillement sous obturateur roulant).
//!
//! Seuls les paquets dont le CRC est valide sont rendus ; une capture mixte (rolling shutter,
//! transition pendant l'exposition) fait simplement échouer RS ou CRC.
//!
//! Aucune allocation par cellule : les tampons de tuile sont alloués à la construction et
//! réutilisés ; une capture n'alloue que le vecteur d'observations du rapport (au plus 72
//! entrées) et quelques petits tableaux de géométrie.

// Boucles indexées : en algèbre linéaire dense et sur des grilles, `m[i][j]` reste plus lisible
// et plus sûr à relire que des chaînes d'itérateurs zippés.
#![allow(clippy::needless_range_loop)]

use std::time::Duration;

#[cfg(feature = "rayon")]
use rayon::prelude::*;
use vq_wire::PacketV1;

use crate::calib::{
    fit_pilots, read_etalons, LaneModel, LutSource, NormalAccumulator, ResponseModel, NEIGHBORS,
    REGRESSORS,
};
use crate::chrono::Chrono;
use crate::detect::{Detector, DetectorConfig, MarkerDetection, Region};
use crate::frame::FrameMeta;
use crate::homography::{Homography, HomographyFit, RingCorrection, TileWarp};
use crate::profile::Lane;
use crate::rxprofile::{RxProfile, TileSpec};
use crate::sample::{sample_tile, LumaView, PreparedInput, SamplingParams};

/// Paramètres du démodulateur. Les valeurs par défaut visent un smartphone 1080p–4K.
#[derive(Clone, Debug, PartialEq)]
pub struct DemodConfig {
    /// Détecteur de marqueurs.
    pub detector: DetectorConfig,
    /// La détection complète travaille sur l'image réduite 2 × 2 si la plus petite dimension
    /// atteint cette valeur (4K : oui ; 1080p : non).
    pub decimate_min_dim: usize,
    /// Nombre minimal de marqueurs pour verrouiller (3 : un marqueur peut être hors champ).
    pub min_markers: usize,
    /// Résidu de reprojection admis : `max_residual_px + max_residual_rel × taille d'une
    /// sous-cellule`.
    pub max_residual_px: f64,
    /// Voir `max_residual_px`.
    pub max_residual_rel: f64,
    /// Redétection complète au moins toutes les N images en suivi.
    pub redetect_interval: u32,
    /// Passes de raffinement par l'anneau sur une géométrie neuve (1 en suivi).
    pub ring_iterations: usize,
    /// Échantillonnage des sous-cellules.
    pub sampling: SamplingParams,
    /// Un bit dont l'amplitude normalisée |x̂| est sous ce seuil rend son octet effacé
    /// (première tentative RS).
    pub erasure_threshold: f32,
    /// Nombre maximal d'effacements de la première tentative (≤ 36).
    pub max_erasures: usize,
    /// Tentative supplémentaire en effaçant les rangées de faible confiance (captures mixtes).
    pub row_erasure_retry: bool,
    /// SNR minimal (1/σ de x̂) pour tenter le décodage d'une voie.
    pub min_decode_snr: f64,
    /// SNR sous lequel une voie est retirée de l'inversion (conditionnement).
    pub min_keep_snr: f64,
    /// Score z minimal du gain d'une voie sur les pilotes pour la déclarer active.
    pub pilot_z_min: f64,
    /// Gain minimal d'une voie active, en fraction du gain médian des tuiles de l'image.
    pub min_gain_fraction: f64,
    /// Passes de réestimation dirigée par les décisions (mélange + interférences).
    pub model_passes: usize,
    /// Poids de l'a priori (en nombre d'observations équivalentes) dans les régressions.
    pub ridge: f64,
    /// Pas de sous-échantillonnage des positions dans la régression complète (1 = toutes) :
    /// 25 paramètres par sortie restent bien déterminés avec une position sur deux.
    pub regression_stride: usize,
    /// Traitement des tuiles en parallèle (rayon). Sans la feature `rayon` : sans effet, tuiles
    /// traitées sur le fil appelant (mêmes résultats).
    pub parallel: bool,
    /// Repli de la voie B quand son décodage échoue : seuil et gain locaux par bandes de
    /// lignes du capteur, ancrés sur l'anneau en damier et les pilotes (gradation PWM ou
    /// éclairage 100/120 Hz filmés sous obturateur roulant).
    pub b_row_adaptive: bool,
    /// Profil de réception.
    pub profile: RxProfile,
}

impl Default for DemodConfig {
    fn default() -> Self {
        DemodConfig {
            detector: DetectorConfig::default(),
            decimate_min_dim: 1600,
            min_markers: 3,
            max_residual_px: 1.5,
            max_residual_rel: 0.35,
            redetect_interval: 30,
            ring_iterations: 2,
            sampling: SamplingParams::default(),
            erasure_threshold: 0.3,
            max_erasures: 30,
            row_erasure_retry: false,
            min_decode_snr: 1.2,
            min_keep_snr: 0.5,
            pilot_z_min: 4.0,
            min_gain_fraction: 0.25,
            model_passes: 2,
            ridge: 8.0,
            regression_stride: 1,
            parallel: false,
            b_row_adaptive: true,
            profile: RxProfile::p0(),
        }
    }
}

/// Paquet validé (RS puis CRC) observé dans une tuile et une voie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PacketObservation {
    /// Tuile (0..18).
    pub tile: u8,
    /// Voie.
    pub lane: Lane,
    /// Paquet décodé, CRC vérifié.
    pub packet: PacketV1,
    /// Octets modifiés par RS.
    pub rs_corrected: usize,
    /// Effacements déclarés à la tentative réussie.
    pub erasures: usize,
    /// Erreurs hors effacements corrigées par RS.
    pub errors: usize,
    /// Marge RS restante, en millièmes de la capacité : `1000·(36 − 2·erreurs − effacements)/36`
    /// (1000 = mot reçu intact, 0 = à la limite de la capacité).
    pub confidence: u16,
}

/// État de la capture.
#[derive(Clone, Debug, PartialEq)]
pub enum CaptureStatus {
    /// Entrée refusée (géométrie, tampon) : rien n'a été analysé.
    InvalidInput(String),
    /// Aucun écran localisé (moins de `min_markers` marqueurs cohérents).
    NoScreen {
        /// Marqueurs identifiés malgré tout.
        markers_found: u8,
    },
    /// Écran localisé ; voir [`ScreenLock`].
    Locked,
}

/// Localisation de l'écran.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenLock {
    /// Coins du canvas (haut-gauche, haut-droit, bas-droit, bas-gauche de l'écran émetteur)
    /// dans le plan fourni (recadrage compris), centre de pixel en `i + 0,5`.
    pub quad: [(f64, f64); 4],
    /// Les mêmes coins dans le repère d'affichage (rotation horaire `rotation_deg` de la vue
    /// recadrée, puis miroir horizontal si `mirror`).
    pub quad_display: [(f64, f64); 4],
    /// Homographie canvas (sous-cellules) → vue recadrée.
    pub homography: Homography,
    /// Masque des IDs de marqueurs utilisés (bit i = ID i).
    pub markers_mask: u8,
    /// Résidu de reprojection des coins (pixels, RMS).
    pub residual_rms_px: f64,
    /// Taille projetée d'une macro-cellule au centre de l'écran (pixels capteur).
    pub macro_cell_px: f64,
    /// Angle de l'axe x de l'écran dans le plan fourni (degrés, sens horaire, y vers le bas).
    pub screen_angle_deg: f64,
    /// Le même angle dans le repère d'affichage, arrondi au quart de tour (0/90/180/270).
    pub display_quadrant_deg: u16,
    /// Vrai si la géométrie vient du suivi (fenêtres autour des marqueurs précédents).
    pub tracked: bool,
    /// Origine de la LUT photométrique.
    pub lut_source: LutSource,
}

/// Métriques par voie pour une capture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LaneMetrics {
    /// Tuiles où la voie est active (pilotes).
    pub tiles_active: u8,
    /// Tuiles où le décodage RS a été tenté.
    pub tiles_attempted: u8,
    /// Paquets valides (CRC).
    pub crc_ok: u8,
    /// Gain moyen de la voie (lumière linéaire par unité de bit normalisé).
    pub contrast: f32,
    /// SNR moyen des tuiles actives (1/σ de x̂).
    pub snr: f32,
    /// Taux cumulé de CRC valides sur les tentatives depuis la création.
    pub crc_rate_cumulative: f32,
}

/// Métriques d'une tuile.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TileMetrics {
    /// La tuile est (au moins partiellement) dans le champ.
    pub visible: bool,
    /// Qualité de la mesure d'anneau (≈1 net, 0 illisible).
    pub ring_quality: f32,
    /// Taille projetée d'une sous-cellule (pixels).
    pub subcell_px: f32,
    /// SNR par voie (0 si inactive).
    pub snr: [f32; 4],
    /// Paquet valide par voie.
    pub decoded: [bool; 4],
}

/// Durées des étapes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StageTimings {
    /// Validation et préparation de l'entrée.
    pub input: Duration,
    /// Détection des marqueurs.
    pub detect: Duration,
    /// Homographie, LUT, second raffinement des coins.
    pub geometry: Duration,
    /// Raffinement d'anneau, échantillonnage, pilotes (phase 1 des tuiles).
    pub tiles_sample: Duration,
    /// Modèle de canal, décisions, RS + CRC (phase 2 des tuiles).
    pub tiles_decode: Duration,
    /// Total.
    pub total: Duration,
}

/// Rapport d'une capture.
#[derive(Clone, Debug, PartialEq)]
pub struct CaptureReport {
    /// Numéro de la capture (`FrameMeta::seq`).
    pub seq: u64,
    /// État.
    pub status: CaptureStatus,
    /// Localisation de l'écran, si verrouillé.
    pub lock: Option<ScreenLock>,
    /// Paquets valides.
    pub observations: Vec<PacketObservation>,
    /// Métriques par voie, indexées par `Lane::index()`.
    pub lanes: [LaneMetrics; 4],
    /// Métriques par tuile.
    pub tiles: Vec<TileMetrics>,
    /// Marqueurs détectés (coins dans le plan fourni, recadrage compris), pour diagnostic.
    pub markers: Vec<MarkerDetection>,
    /// Durées.
    pub timings: StageTimings,
}

impl CaptureReport {
    fn empty(seq: u64) -> CaptureReport {
        CaptureReport {
            seq,
            status: CaptureStatus::NoScreen { markers_found: 0 },
            lock: None,
            observations: Vec::new(),
            lanes: [LaneMetrics::default(); 4],
            tiles: Vec::new(),
            markers: Vec::new(),
            timings: StageTimings::default(),
        }
    }

    /// Vide le rapport sans libérer ses tampons.
    fn reset(&mut self, seq: u64) {
        self.seq = seq;
        self.status = CaptureStatus::NoScreen { markers_found: 0 };
        self.lock = None;
        self.observations.clear();
        self.lanes = [LaneMetrics::default(); 4];
        self.tiles.clear();
        self.markers.clear();
        self.timings = StageTimings::default();
    }
}

/// Tampons et résultats d'une tuile, réutilisés d'une image à l'autre.
struct TileWork {
    spec: TileSpec,
    warp: TileWarp,
    lut: Box<[f32; 256]>,
    coef: Vec<[f32; 4]>,
    xhat: Vec<[f32; 4]>,
    zbuf: Vec<[f32; NEIGHBORS]>,
    xmap: Vec<[f32; 4]>,
    pilot_m: [[f64; 4]; 4],
    pilot_c: [f64; 4],
    pilot_var: [f64; 4],
    pilots_ok: bool,
    pilot_count: usize,
    pilot_z: [f64; 4],
    active: [bool; 4],
    model: LaneModel,
    visible: bool,
    sub_px: f64,
    obs: [Option<PacketObservation>; 4],
    attempted: [bool; 4],
    /// Cellules de l'anneau interne (coordonnées locales) et leur B normalisé connu.
    ring_pos: Vec<(u8, u8)>,
    ring_x: Vec<f32>,
    /// Tampons du repli de la voie B par bandes de lignes.
    ring_coef: Vec<[f32; 4]>,
    rows: Vec<RowSample>,
    prefix: Vec<[f64; 5]>,
    xadj: Vec<[f32; 4]>,
}

/// Mesure B d'une cellule pour le repli par bandes de lignes : ordonnée capteur, valeur
/// (lumière linéaire), bit normalisé connu (anneau, pilotes) ou décidé, position.
#[derive(Clone, Copy, Debug)]
struct RowSample {
    y: f32,
    v: f32,
    x: f32,
    known: bool,
    /// Indice de position (`u32::MAX` pour une cellule d'anneau).
    k: u32,
}

impl TileWork {
    fn new(spec: TileSpec, profile: &RxProfile) -> TileWork {
        let n = profile.positions_len();
        let side = profile.bmap_side;
        let (ring_pos, ring_x): (Vec<(u8, u8)>, Vec<f32>) = profile
            .bmap_ring
            .iter()
            .enumerate()
            .filter(|(_, b)| b.is_finite())
            .filter_map(|(i, &b)| {
                let lx = u8::try_from(i % side + 1).ok()?;
                let ly = u8::try_from(i / side + 1).ok()?;
                Some(((lx, ly), b))
            })
            .unzip();
        let n_ring = ring_pos.len();
        TileWork {
            spec,
            warp: TileWarp::new(Homography::IDENTITY, spec.origin, profile.ring),
            lut: Box::new([0.0; 256]),
            coef: vec![[0.0; 4]; n],
            xhat: vec![[0.0; 4]; n],
            zbuf: vec![[0.0; NEIGHBORS]; n],
            xmap: profile
                .bmap_ring
                .iter()
                .map(|&b| [if b.is_finite() { b } else { 0.0 }, 0.0, 0.0, 0.0])
                .collect(),
            pilot_m: [[0.0; 4]; 4],
            pilot_c: [0.0; 4],
            pilot_var: [0.0; 4],
            pilots_ok: false,
            pilot_count: profile.pilot_count(),
            pilot_z: [0.0; 4],
            active: [false; 4],
            model: LaneModel::default(),
            visible: false,
            sub_px: 0.0,
            obs: [None; 4],
            attempted: [false; 4],
            ring_pos,
            ring_x,
            ring_coef: vec![[0.0; 4]; n_ring],
            rows: Vec::with_capacity(n + n_ring),
            prefix: Vec::with_capacity(n + n_ring + 1),
            xadj: vec![[0.0; 4]; n],
        }
    }
}

/// Contexte partagé (lecture seule) des phases de tuiles.
struct Shared<'a> {
    view: LumaView<'a>,
    h: Homography,
    response: &'a ResponseModel,
    cfg: &'a DemodConfig,
    prev: Option<&'a [RingCorrection]>,
    pilot_x: &'a [[f32; 4]],
}

/// Statistiques mises en commun entre tuiles (a priori des régressions).
#[derive(Clone, Copy, Debug)]
struct Pooled {
    m: [[f64; 4]; 4],
    c: [f64; 4],
    var: [f64; 4],
    /// Score z du gain de chaque voie sur l'ensemble des pilotes de l'image.
    z: [f64; 4],
    /// Gain médian de chaque voie sur les tuiles lisibles.
    median_gain: [f64; 4],
}

/// État de suivi d'image en image.
#[derive(Clone, Debug, Default)]
struct Track {
    markers: [Option<[(f64, f64); 4]>; 4],
    h: Option<Homography>,
    corrections: Vec<RingCorrection>,
    frames_since_full: u32,
    force_full: bool,
}

/// Démodulateur P0 (voir la documentation du module).
pub struct Demodulator {
    cfg: DemodConfig,
    detector: Detector,
    input: PreparedInput,
    tiles: Vec<TileWork>,
    detections: Vec<MarkerDetection>,
    track: Track,
    pilot_x: Vec<[f32; 4]>,
    cumulative: [(u64, u64); 4],
    profile_error: Option<String>,
}

impl Demodulator {
    /// Démodulateur configuré ; alloue tous les tampons de tuile.
    pub fn new(config: DemodConfig) -> Demodulator {
        let tiles = config
            .profile
            .tiles
            .iter()
            .map(|&s| TileWork::new(s, &config.profile))
            .collect();
        let pilot_x = config
            .profile
            .pilot_bits
            .iter()
            .map(|b| std::array::from_fn(|l| if b[l] { 1.0 } else { -1.0 }))
            .collect();
        Demodulator {
            detector: Detector::new(config.detector.clone()),
            input: PreparedInput::new(),
            tiles,
            detections: Vec::new(),
            track: Track::default(),
            pilot_x,
            cumulative: [(0, 0); 4],
            profile_error: config_error(&config),
            cfg: config,
        }
    }

    /// Paramètres.
    pub fn config(&self) -> &DemodConfig {
        &self.cfg
    }

    /// Compteurs du dernier passage du détecteur (diagnostic).
    pub fn detector_stats(&self) -> crate::detect::DetectStats {
        self.detector.last_stats()
    }

    /// Oublie le suivi (prochaine capture : détection complète).
    pub fn reset_tracking(&mut self) {
        self.track = Track::default();
    }

    /// Décode une capture et rend un rapport neuf.
    pub fn decode_capture(&mut self, luma: &[u8], meta: &FrameMeta) -> CaptureReport {
        let mut report = CaptureReport::empty(meta.seq);
        self.decode_capture_into(luma, meta, &mut report);
        report
    }

    /// Décode une capture dans `report` (ses tampons sont réutilisés).
    pub fn decode_capture_into(
        &mut self,
        luma: &[u8],
        meta: &FrameMeta,
        report: &mut CaptureReport,
    ) {
        let t_start = Chrono::start();
        report.reset(meta.seq);
        if let Some(e) = &self.profile_error {
            report.status = CaptureStatus::InvalidInput(format!("configuration : {e}"));
            return;
        }
        let mut input = std::mem::replace(&mut self.input, PreparedInput::new());
        if let Err(e) = input.prepare(luma, meta) {
            report.status = CaptureStatus::InvalidInput(e.to_string());
            report.timings.total = t_start.elapsed();
            self.input = input;
            return;
        }
        let Some(view) = input.view(luma) else {
            report.status = CaptureStatus::InvalidInput("vue invalide".into());
            self.input = input;
            return;
        };
        report.timings.input = t_start.elapsed();
        self.run(&view, meta, input.origin, report);
        // Coins des marqueurs rendus dans le plan d'origine, comme `ScreenLock::quad`.
        let (ox, oy) = (f64::from(input.origin.0), f64::from(input.origin.1));
        for m in report.markers.iter_mut() {
            for c in m.corners.iter_mut() {
                *c = (c.0 + ox, c.1 + oy);
            }
        }
        report.timings.total = t_start.elapsed();
        self.input = input;
    }

    fn run(
        &mut self,
        view: &LumaView<'_>,
        meta: &FrameMeta,
        origin: (u32, u32),
        report: &mut CaptureReport,
    ) {
        let t0 = Chrono::start();
        // --- Marqueurs ---
        let found = self.find_markers(view, meta.mirror);
        report.markers.extend(found.iter().flatten().copied());
        let n_found = found.iter().flatten().count();
        report.timings.detect = t0.elapsed();
        let t1 = Chrono::start();
        // --- Géométrie ---
        let tracked = self.track.h.is_some();
        let Some((mut fit, mask)) = self.fit_markers(&found, meta.mirror) else {
            report.status = CaptureStatus::NoScreen {
                markers_found: n_found as u8,
            };
            self.track = Track::default();
            report.timings.geometry = t1.elapsed();
            return;
        };
        // --- Photométrie : étalons → LUT ---
        let (black, white) = marker_levels(&found);
        let reading = read_etalons(view, &fit.h, &self.cfg.profile);
        let response = ResponseModel::build(&reading, &self.cfg.profile, black, white);
        // Second raffinement des coins en lumière linéaire : le niveau médian d'un bord flou
        // n'est sans biais qu'en lumière linéaire (un gamma caméra déplace le passage).
        let mut refined = found;
        let mut changed = false;
        for (id, slot) in refined.iter_mut().enumerate() {
            let Some(det) = slot else { continue };
            let spec_y = self
                .cfg
                .profile
                .markers
                .get(id)
                .map_or(0.0, |m| m.corners[0].1);
            let mut lut = [0f32; 256];
            response.lut_at(spec_y, &mut lut);
            if let Some(c) = self
                .detector
                .refine_corners(view, det.corners, Some(&lut), 0.12)
            {
                det.corners = c;
                changed = true;
            }
        }
        if changed {
            if let Some((f2, m2)) = self.fit_markers(&refined, meta.mirror) {
                if m2 == mask && f2.rms_px <= fit.rms_px * 1.5 + 0.05 {
                    fit = f2;
                    report.markers.clear();
                    report.markers.extend(refined.iter().flatten().copied());
                }
            }
        }
        let h = fit.h;
        report.timings.geometry = t1.elapsed();

        // --- Tuiles, phase 1 : anneau, échantillonnage, pilotes ---
        let t2 = Chrono::start();
        let reuse =
            tracked && !self.track.force_full && self.track.corrections.len() == self.tiles.len();
        let prev_corr = std::mem::take(&mut self.track.corrections);
        let shared = Shared {
            view: *view,
            h,
            response: &response,
            cfg: &self.cfg,
            prev: if reuse {
                Some(prev_corr.as_slice())
            } else {
                None
            },
            pilot_x: &self.pilot_x,
        };
        for_each_tile(&mut self.tiles, self.cfg.parallel, |i, t| {
            tile_phase1(t, i, &shared)
        });
        let pooled = pool_pilots(&self.tiles);
        report.timings.tiles_sample = t2.elapsed();

        // --- Tuiles, phase 2 : modèle, décisions, RS + CRC ---
        let t3 = Chrono::start();
        let cfg = &self.cfg;
        let pilot_x = &self.pilot_x;
        for_each_tile(&mut self.tiles, cfg.parallel, |_, t| {
            tile_phase2(t, cfg, pilot_x, &pooled)
        });
        // --- Tuiles, phase 3 : repli de la voie B par bandes de lignes (tuiles en échec) ---
        if cfg.b_row_adaptive {
            for_each_tile(&mut self.tiles, cfg.parallel, |_, t| {
                tile_phase3_b(t, &shared)
            });
        }
        report.timings.tiles_decode = t3.elapsed();

        // --- Rapport ---
        let mut snr_sum = [0.0f64; 4];
        let mut gain_sum = [0.0f64; 4];
        let mut qualities = [0f64; 64];
        let mut n_q = 0usize;
        for t in &self.tiles {
            let mut tm = TileMetrics {
                visible: t.visible,
                ring_quality: t.warp.quality as f32,
                subcell_px: t.sub_px as f32,
                ..TileMetrics::default()
            };
            if t.visible && n_q < qualities.len() {
                qualities[n_q] = t.warp.quality;
                n_q += 1;
            }
            for l in 0..4 {
                let lm = &mut report.lanes[l];
                if t.model.active[l] {
                    lm.tiles_active += 1;
                    let snr = if t.model.active[l] && t.model.x_sigma[l] > 0.0 {
                        1.0 / t.model.x_sigma[l]
                    } else {
                        0.0
                    };
                    tm.snr[l] = snr as f32;
                    snr_sum[l] += snr;
                    gain_sum[l] += t.model.m[l][l];
                }
                if t.attempted[l] {
                    lm.tiles_attempted += 1;
                    self.cumulative[l].1 += 1;
                }
                if let Some(o) = t.obs[l] {
                    lm.crc_ok += 1;
                    self.cumulative[l].0 += 1;
                    tm.decoded[l] = true;
                    report.observations.push(o);
                }
            }
            report.tiles.push(tm);
        }
        for l in 0..4 {
            let lm = &mut report.lanes[l];
            if lm.tiles_active > 0 {
                lm.snr = (snr_sum[l] / f64::from(lm.tiles_active)) as f32;
                lm.contrast = (gain_sum[l] / f64::from(lm.tiles_active)) as f32;
            }
            let (ok, att) = self.cumulative[l];
            lm.crc_rate_cumulative = if att > 0 { ok as f32 / att as f32 } else { 0.0 };
        }
        // B d'abord, puis H, V, D : ordre de priorité des voies.
        report
            .observations
            .sort_by_key(|o| (o.lane.index(), o.tile));

        let lock = make_lock(
            &h,
            &fit,
            mask,
            tracked,
            &response,
            view,
            meta,
            origin,
            &self.cfg.profile,
        );
        report.lock = Some(lock);
        report.status = CaptureStatus::Locked;

        // --- Suivi ---
        let mut corr: Vec<RingCorrection> = prev_corr;
        corr.clear();
        corr.extend(self.tiles.iter().map(|t| t.warp.corr));
        let mut markers = [None; 4];
        for (id, d) in refined.iter().enumerate() {
            markers[id] = d.map(|d| d.corners);
        }
        let limit = self.residual_limit(lock.macro_cell_px / 2.0);
        let q = &mut qualities[..n_q];
        q.sort_by(f64::total_cmp);
        let median_quality = if n_q > 0 { q[n_q / 2] } else { 0.0 };
        self.track = Track {
            markers,
            h: Some(h),
            corrections: corr,
            frames_since_full: if tracked {
                self.track.frames_since_full + 1
            } else {
                0
            },
            // Dérive : résidu proche de la limite ou anneaux mal lus sur la moitié des tuiles
            // visibles → redétection complète (une occultation locale ne suffit pas).
            force_full: fit.rms_px > 0.7 * limit || median_quality < 0.3,
        };
    }

    fn residual_limit(&self, subcell_px: f64) -> f64 {
        self.cfg.max_residual_px + self.cfg.max_residual_rel * subcell_px
    }

    /// Meilleure détection par ID (suivi par fenêtres si possible, sinon recherche complète).
    fn find_markers(&mut self, view: &LumaView<'_>, mirror: bool) -> [Option<MarkerDetection>; 4] {
        let tracking = self.track.h.is_some()
            && !self.track.force_full
            && self.track.frames_since_full < self.cfg.redetect_interval;
        self.detections.clear();
        if tracking {
            let regions = self.track_regions(view);
            for r in regions.into_iter().flatten() {
                self.detector
                    .detect(view, Some(r), 1, mirror, &mut self.detections);
            }
            let best = best_per_id(&self.detections);
            if best.iter().flatten().count() >= self.cfg.min_markers {
                return best;
            }
        }
        self.detections.clear();
        let decim = if view.width().min(view.height()) >= self.cfg.decimate_min_dim {
            2
        } else {
            1
        };
        self.detector
            .detect(view, None, decim, mirror, &mut self.detections);
        if best_per_id(&self.detections).iter().flatten().count() < 4 {
            // Seconde passe permissive (petits marqueurs flous).
            self.detector
                .detect_permissive(view, None, decim, mirror, &mut self.detections);
        }
        self.track.frames_since_full = 0;
        self.track.h = None;
        best_per_id(&self.detections)
    }

    /// Fenêtres de recherche autour des marqueurs précédents (ou prédits par l'homographie
    /// précédente pour un marqueur manquant).
    fn track_regions(&self, view: &LumaView<'_>) -> [Option<Region>; 4] {
        let mut out = [None; 4];
        let prof = &self.cfg.profile;
        for (id, slot) in out.iter_mut().enumerate() {
            let corners = match self.track.markers[id] {
                Some(c) => Some(c),
                None => self.track.h.and_then(|h| {
                    let spec = prof.markers.get(id)?;
                    let mut c = [(0.0, 0.0); 4];
                    for (k, p) in spec.corners.iter().enumerate() {
                        c[k] = h.apply(p.0, p.1)?;
                    }
                    Some(c)
                }),
            };
            let Some(c) = corners else { continue };
            let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for p in c {
                x0 = x0.min(p.0);
                y0 = y0.min(p.1);
                x1 = x1.max(p.0);
                y1 = y1.max(p.1);
            }
            let side = (x1 - x0).max(y1 - y0);
            let m = (0.8 * side).max(16.0);
            let (w, h) = (view.width() as f64, view.height() as f64);
            let r = (
                (x0 - m).clamp(0.0, w),
                (y0 - m).clamp(0.0, h),
                (x1 + m).clamp(0.0, w),
                (y1 + m).clamp(0.0, h),
            );
            if r.2 - r.0 < 16.0 || r.3 - r.1 < 16.0 {
                continue;
            }
            *slot = Some(Region {
                x0: r.0 as usize,
                y0: r.1 as usize,
                x1: r.2.ceil() as usize,
                y1: r.3.ceil() as usize,
            });
        }
        out
    }

    /// Homographie à partir des marqueurs, avec contrôle du résidu ; essaie les sous-ensembles
    /// de 3 marqueurs si les 4 ensemble sont incohérents (faux positif, marqueur déformé).
    fn fit_markers(
        &self,
        found: &[Option<MarkerDetection>; 4],
        mirror: bool,
    ) -> Option<(HomographyFit, u8)> {
        let prof = &self.cfg.profile;
        let ids: Vec<usize> = (0..4).filter(|&i| found[i].is_some()).collect();
        if ids.len() < self.cfg.min_markers.max(2) {
            return None;
        }
        let mut subsets: Vec<Vec<usize>> = vec![ids.clone()];
        if ids.len() == 4 && self.cfg.min_markers <= 3 {
            for skip in 0..4 {
                subsets.push(ids.iter().copied().filter(|&i| i != skip).collect());
            }
        }
        let mut best: Option<(HomographyFit, u8)> = None;
        for set in subsets {
            let mut src = Vec::with_capacity(16);
            let mut dst = Vec::with_capacity(16);
            let mut side = 0.0;
            for &id in &set {
                let (Some(det), Some(spec)) = (found[id], prof.markers.get(id)) else {
                    continue;
                };
                side += det.side_px();
                for k in 0..4 {
                    src.push(spec.corners[k]);
                    dst.push(det.corners[k]);
                }
            }
            let Ok(fit) = Homography::fit(&src, &dst) else {
                continue;
            };
            // Côté du marqueur = 12 sous-cellules (6 macro-cellules).
            let sub_px = side / set.len() as f64 / 12.0;
            if fit.rms_px > self.residual_limit(sub_px) || !orientation_ok(&fit.h, prof, mirror) {
                continue;
            }
            let mask = set.iter().fold(0u8, |m, &i| m | (1 << i));
            let better = match &best {
                None => true,
                Some((b, bm)) => {
                    let (n_new, n_old) = (mask.count_ones(), bm.count_ones());
                    n_new > n_old || (n_new == n_old && fit.rms_px < b.rms_px)
                }
            };
            if better {
                best = Some((fit, mask));
            }
            // Les 4 marqueurs cohérents : inutile d'essayer les sous-ensembles.
            if best.as_ref().is_some_and(|(_, m)| m.count_ones() == 4) {
                break;
            }
        }
        best
    }
}

/// Erreur de configuration rendant le démodulateur inutilisable, s'il y en a une.
fn config_error(cfg: &DemodConfig) -> Option<String> {
    if let Err(e) = cfg.profile.validate() {
        return Some(e);
    }
    if cfg.max_erasures > 36 {
        return Some("max_erasures > 36 (capacité de RS(96,60))".into());
    }
    if cfg.min_markers < 3 || cfg.min_markers > 4 {
        return Some("min_markers doit valoir 3 ou 4".into());
    }
    None
}

/// Orientation cohérente : le canvas vu par la caméra garde son sens de parcours (inversé pour
/// une image miroir) et reste un quadrilatère convexe.
fn orientation_ok(h: &Homography, prof: &RxProfile, mirror: bool) -> bool {
    let mut pts = [(0.0, 0.0); 4];
    for (k, c) in prof.canvas_corners().iter().enumerate() {
        match h.apply(c.0, c.1) {
            Some(p) => pts[k] = p,
            None => return false,
        }
    }
    let mut sign = 0.0f64;
    for k in 0..4 {
        let (a, b, c) = (pts[k], pts[(k + 1) % 4], pts[(k + 2) % 4]);
        let cr = (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0);
        if sign == 0.0 {
            sign = cr.signum();
        } else if cr.signum() != sign {
            return false;
        }
    }
    (sign > 0.0) != mirror
}

fn best_per_id(dets: &[MarkerDetection]) -> [Option<MarkerDetection>; 4] {
    let mut best: [Option<MarkerDetection>; 4] = [None; 4];
    for d in dets {
        if d.id >= 4 {
            continue;
        }
        let better = match &best[d.id] {
            None => true,
            Some(b) => (d.hamming, -(d.white - d.black)) < (b.hamming, -(b.white - b.black)),
        };
        if better {
            best[d.id] = Some(*d);
        }
    }
    best
}

fn marker_levels(found: &[Option<MarkerDetection>; 4]) -> (f32, f32) {
    let (mut b, mut w, mut n) = (0.0, 0.0, 0.0);
    for d in found.iter().flatten() {
        b += d.black;
        w += d.white;
        n += 1.0;
    }
    if n > 0.0 {
        (b / n, w / n)
    } else {
        (0.0, 255.0)
    }
}

#[allow(clippy::too_many_arguments)]
fn make_lock(
    h: &Homography,
    fit: &HomographyFit,
    mask: u8,
    tracked: bool,
    response: &ResponseModel,
    view: &LumaView<'_>,
    meta: &FrameMeta,
    origin: (u32, u32),
    prof: &RxProfile,
) -> ScreenLock {
    let (ox, oy) = (f64::from(origin.0), f64::from(origin.1));
    let (w, hh) = (view.width() as f64, view.height() as f64);
    let mut quad = [(0.0, 0.0); 4];
    let mut quad_display = [(0.0, 0.0); 4];
    for (k, c) in prof.canvas_corners().iter().enumerate() {
        let p = h.apply(c.0, c.1).unwrap_or((f64::NAN, f64::NAN));
        quad[k] = (p.0 + ox, p.1 + oy);
        quad_display[k] = to_display(p, w, hh, meta.rotation_deg, meta.mirror);
    }
    let (cx, cy) = (prof.canvas_w / 2.0, prof.canvas_h / 2.0);
    let j = h.jacobian(cx, cy).unwrap_or([[0.0; 2]; 2]);
    let sub_px = (j[0][0] * j[1][1] - j[0][1] * j[1][0]).abs().sqrt();
    let angle = j[1][0].atan2(j[0][0]).to_degrees();
    let a = h.apply(cx, cy).unwrap_or((0.0, 0.0));
    let b = h.apply(cx + 1.0, cy).unwrap_or((1.0, 0.0));
    let da = to_display(a, w, hh, meta.rotation_deg, meta.mirror);
    let db = to_display(b, w, hh, meta.rotation_deg, meta.mirror);
    let disp_angle = (db.1 - da.1).atan2(db.0 - da.0).to_degrees();
    let quadrant = ((disp_angle / 90.0).round() as i64).rem_euclid(4) as u16 * 90;
    ScreenLock {
        quad,
        quad_display,
        homography: *h,
        markers_mask: mask,
        residual_rms_px: fit.rms_px,
        macro_cell_px: 2.0 * sub_px,
        screen_angle_deg: angle,
        display_quadrant_deg: quadrant,
        tracked,
        lut_source: response.source,
    }
}

/// Point de la vue (w × h) vers le repère d'affichage : rotation horaire puis miroir.
fn to_display(p: (f64, f64), w: f64, h: f64, rotation_deg: u16, mirror: bool) -> (f64, f64) {
    let (x, y) = p;
    let (r, dw) = match rotation_deg {
        90 => ((h - y, x), h),
        180 => ((w - x, h - y), w),
        270 => ((y, w - x), h),
        _ => ((x, y), w),
    };
    if mirror {
        (dw - r.0, r.1)
    } else {
        r
    }
}

/// `f(rang, tuile)` sur chaque tuile : en parallèle (`rayon`) si `parallel`, sinon dans l'ordre
/// sur le fil appelant. Chaque tuile est traitée indépendamment : mêmes résultats dans les deux
/// modes. Sans la feature `rayon` (MIG-9d), toujours sur le fil appelant.
fn for_each_tile<F>(tiles: &mut [TileWork], parallel: bool, f: F)
where
    F: Fn(usize, &mut TileWork) + Sync + Send,
{
    #[cfg(feature = "rayon")]
    if parallel {
        tiles.par_iter_mut().enumerate().for_each(|(i, t)| f(i, t));
        return;
    }
    #[cfg(not(feature = "rayon"))]
    let _ = parallel;
    for (i, t) in tiles.iter_mut().enumerate() {
        f(i, t);
    }
}

/// Phase 1 d'une tuile : visibilité, transformation locale, LUT, échantillonnage, pilotes.
fn tile_phase1(t: &mut TileWork, index: usize, s: &Shared<'_>) {
    let prof = &s.cfg.profile;
    t.obs = [None; 4];
    t.attempted = [false; 4];
    t.active = [false; 4];
    t.pilots_ok = false;
    t.model = LaneModel::default();
    let side = prof.tile_side;
    let (ox, oy) = t.spec.origin;
    // Visibilité : au moins un coin de la zone intérieure dans l'image.
    let mut inside = 0;
    for (cx, cy) in [
        (4.0, 4.0),
        (side - 4.0, 4.0),
        (side - 4.0, side - 4.0),
        (4.0, side - 4.0),
    ] {
        if let Some((x, y)) = s.h.apply(ox + cx, oy + cy) {
            if s.view.contains(x, y, 1.0) {
                inside += 1;
            }
        }
    }
    t.visible = inside > 0;
    t.warp.h = s.h;
    if !t.visible {
        t.warp.corr = RingCorrection::default();
        t.warp.quality = 0.0;
        return;
    }
    let iterations = match s.prev.and_then(|p| p.get(index)) {
        Some(c) => {
            t.warp.corr = *c;
            1
        }
        None => {
            t.warp.corr = RingCorrection::default();
            s.cfg.ring_iterations
        }
    };
    t.warp.refine(&s.view, iterations);
    s.response.lut_at(oy + side / 2.0, &mut t.lut);
    t.sub_px = sample_tile(
        &s.view,
        &t.warp,
        &t.lut,
        &prof.positions,
        &s.cfg.sampling,
        &mut t.coef,
    );
    let pilots = &t.coef[prof.data_bits..prof.data_bits + prof.pilot_count()];
    if pilots.iter().any(|p| p.iter().any(|v| !v.is_finite())) {
        return;
    }
    let (m, c, var) = fit_pilots(pilots, s.pilot_x);
    t.pilot_m = m;
    t.pilot_c = c;
    t.pilot_var = var;
    t.pilots_ok = true;
    for l in 0..4 {
        // Erreur-type du gain estimé sur 16 pilotes ±1 : σ/4.
        let se = (var[l].max(1e-12)).sqrt() / (prof.pilot_count() as f64).sqrt();
        t.pilot_z[l] = m[l][l] / se;
        t.active[l] = m[l][l] > 0.0 && t.pilot_z[l] >= s.cfg.pilot_z_min;
    }
}

/// Moyenne des estimations de pilotes des tuiles lisibles (a priori commun).
fn pool_pilots(tiles: &[TileWork]) -> Pooled {
    let mut p = Pooled {
        m: [[0.0; 4]; 4],
        c: [0.0; 4],
        var: [0.0; 4],
        z: [0.0; 4],
        median_gain: [0.0; 4],
    };
    let mut n = 0.0;
    for t in tiles.iter().filter(|t| t.visible && t.pilots_ok) {
        for r in 0..4 {
            for l in 0..4 {
                p.m[r][l] += t.pilot_m[r][l];
            }
            p.c[r] += t.pilot_c[r];
            p.var[r] += t.pilot_var[r];
        }
        n += 1.0;
    }
    if n > 0.0 {
        for r in 0..4 {
            for l in 0..4 {
                p.m[r][l] /= n;
            }
            p.c[r] /= n;
            p.var[r] /= n;
        }
        let pilots = tiles.first().map_or(16, |t| t.pilot_count);
        for l in 0..4 {
            let se = p.var[l].max(1e-12).sqrt() / (n * pilots as f64).sqrt();
            p.z[l] = p.m[l][l] / se;
            let mut g = [0f64; 64];
            let mut k = 0;
            for t in tiles.iter().filter(|t| t.visible && t.pilots_ok) {
                if k < g.len() {
                    g[k] = t.pilot_m[l][l];
                    k += 1;
                }
            }
            let g = &mut g[..k];
            g.sort_by(f64::total_cmp);
            p.median_gain[l] = if k > 0 { g[k / 2] } else { 0.0 };
        }
    } else {
        p.var = [1.0; 4];
    }
    p
}

/// Phase 2 d'une tuile : modèle de canal, décisions, RS + CRC par voie.
fn tile_phase2(t: &mut TileWork, cfg: &DemodConfig, pilot_x: &[[f32; 4]], pooled: &Pooled) {
    if !t.visible || !t.pilots_ok {
        return;
    }
    // Consensus : une voie nettement active sur l'ensemble de l'image reste candidate dans une
    // tuile dont les 16 pilotes, bruités par l'interférence, sont seulement positifs. Le SNR
    // du modèle complet puis le CRC tranchent ; une voie réellement éteinte n'y survit pas.
    for l in 0..4 {
        if !t.active[l] && pooled.z[l] >= 2.0 * cfg.pilot_z_min && t.pilot_z[l] >= 1.5 {
            t.active[l] = true;
        }
        // Gain absolu : une voie éteinte a un bruit propre minuscule (surface uniforme), donc
        // un score z parfois élevé pour un gain quasi nul. On exige une fraction du gain
        // médian des tuiles.
        if t.active[l] && t.pilot_m[l][l] < cfg.min_gain_fraction * pooled.median_gain[l] {
            t.active[l] = false;
        }
    }
    if !t.active.iter().any(|&a| a) {
        return;
    }
    let prof = &cfg.profile;
    let n_pos = prof.positions_len();
    let n_pil = prof.pilot_count() as f64;
    // Modèle initial : pilotes de la tuile tirés vers la moyenne des tuiles.
    let lam = cfg.ridge;
    let mut theta = [[0.0; REGRESSORS]; 4];
    let mut var = [0.0; 4];
    for r in 0..4 {
        for l in 0..4 {
            theta[r][l] = (n_pil * t.pilot_m[r][l] + lam * pooled.m[r][l]) / (n_pil + lam);
        }
        theta[r][4] = (n_pil * t.pilot_c[r] + lam * pooled.c[r]) / (n_pil + lam);
        var[r] = (n_pil * t.pilot_var[r] + lam * pooled.var[r]) / (n_pil + lam);
    }
    t.model = LaneModel::from_params(&theta, &var, t.active, cfg.min_keep_snr, 1e-4);
    for z in t.zbuf.iter_mut() {
        *z = [0.0; NEIGHBORS];
    }
    estimate_all(t);
    let mut acc = NormalAccumulator::default();
    for _ in 0..cfg.model_passes {
        update_neighbors(t, prof, pilot_x);
        acc.clear();
        for k in (0..n_pos).step_by(cfg.regression_stride.max(1)) {
            let y = t.coef[k];
            if y.iter().any(|v| !v.is_finite()) {
                continue;
            }
            let mut phi = [0.0; REGRESSORS];
            if k >= prof.data_bits {
                let x = pilot_x[k - prof.data_bits];
                for l in 0..4 {
                    if t.active[l] {
                        phi[l] = f64::from(x[l]);
                    }
                }
            } else {
                for l in 0..4 {
                    if t.model.active[l] {
                        let v = t.xhat[k][l];
                        phi[l] = if v > 0.0 { 1.0 } else { -1.0 };
                    } else if t.active[l] {
                        // Voie présente mais non inversible : sa contribution reste inconnue.
                        phi[l] = 0.0;
                    }
                }
            }
            phi[4] = 1.0;
            for (p, z) in phi[5..].iter_mut().zip(&t.zbuf[k]) {
                *p = f64::from(*z);
            }
            acc.add(
                &phi,
                &[
                    f64::from(y[0]),
                    f64::from(y[1]),
                    f64::from(y[2]),
                    f64::from(y[3]),
                ],
            );
        }
        let mut lambda = [1.0; REGRESSORS];
        let mut prior = [[0.0; REGRESSORS]; 4];
        for l in 0..4 {
            lambda[l] = if t.active[l] { lam } else { 1e9 };
        }
        for r in 0..4 {
            prior[r][..4].copy_from_slice(&theta[r][..4]);
            prior[r][4] = theta[r][4];
        }
        let Some((th, v)) = acc.solve(&lambda, &prior) else {
            break;
        };
        t.model = LaneModel::from_params(&th, &v, t.active, cfg.min_keep_snr, 1e-4);
        estimate_all(t);
    }
    // Décisions et RS + CRC : B d'abord, puis chaque détail indépendamment.
    for lane in Lane::ALL {
        let l = lane.index();
        if !t.model.active[l] {
            continue;
        }
        let snr = 1.0 / t.model.x_sigma[l];
        if snr.is_nan() || snr < cfg.min_decode_snr {
            continue;
        }
        t.attempted[l] = true;
        if let Some(o) = decode_lane(&t.xhat, l, prof, cfg) {
            t.obs[l] = Some(PacketObservation {
                tile: t.spec.index as u8,
                lane,
                ..o
            });
        }
    }
}

/// Phase 3 d'une tuile : repli de la voie B quand elle est active (pilotes) mais que son
/// décodage a échoué.
///
/// Le modèle de canal de la tuile ne connaît qu'un décalage et un gain constants sur ses
/// 32 × 32 macro-cellules. Une modulation de luminance par bandes de lignes du capteur
/// (gradation PWM, éclairage 100/120 Hz sous obturateur roulant) déplace le niveau absolu
/// des cellules d'une bande à l'autre : les détails, différentiels dans la macro-cellule, y
/// survivent, mais pas la décision B, qui compare un niveau absolu à un seuil unique.
///
/// Les bandes suivent toujours les lignes du plan fourni (ordre de lecture du capteur, quelle
/// que soit la rotation d'affichage). Pour chaque cellule, on ajuste donc `v = β + α·x` sur
/// les cellules dont l'ordonnée capteur est proche (±0,75 macro-cellule) : l'anneau en damier
/// (0,25/0,75 connus) et les pilotes ancrent l'ajustement (toute bande de lignes traverse
/// l'anneau des deux côtés, quelle que soit l'orientation de l'écran), puis les décisions
/// sur les données l'affinent (deux passes). `x = (v − β)/α` remplace l'estimation de B et
/// passe par la même chaîne effacements + RS + CRC : seul un paquet au CRC valide est rendu.
fn tile_phase3_b(t: &mut TileWork, s: &Shared<'_>) {
    const B: usize = 0;
    if !t.visible || !t.pilots_ok || !t.active[B] || t.obs[B].is_some() {
        return;
    }
    let prof = &s.cfg.profile;
    let macro_px = 2.0 * t.sub_px;
    if !(macro_px.is_finite() && macro_px > 0.0) {
        return;
    }
    sample_tile(
        &s.view,
        &t.warp,
        &t.lut,
        &t.ring_pos,
        &s.cfg.sampling,
        &mut t.ring_coef,
    );
    let row_of = |w: &TileWarp, (lx, ly): (u8, u8)| -> Option<f32> {
        let (_, y) = w.map_local(2.0 * f64::from(lx) + 1.0, 2.0 * f64::from(ly) + 1.0)?;
        y.is_finite().then_some(y as f32)
    };
    t.rows.clear();
    for (k, (&pos, c)) in prof.positions.iter().zip(&t.coef).enumerate() {
        let (v, Some(y)) = (c[B], row_of(&t.warp, pos)) else {
            continue;
        };
        if !v.is_finite() {
            continue;
        }
        let known = k >= prof.data_bits;
        let x = if known {
            s.pilot_x[k - prof.data_bits][B]
        } else {
            0.0
        };
        t.rows.push(RowSample {
            y,
            v,
            x,
            known,
            k: k as u32,
        });
    }
    for ((&pos, c), &x) in t.ring_pos.iter().zip(&t.ring_coef).zip(&t.ring_x) {
        let (v, Some(y)) = (c[B], row_of(&t.warp, pos)) else {
            continue;
        };
        if v.is_finite() {
            t.rows.push(RowSample {
                y,
                v,
                x,
                known: true,
                k: u32::MAX,
            });
        }
    }
    if t.rows.len() < 16 {
        return;
    }
    t.rows.sort_by(|a, b| a.y.total_cmp(&b.y));
    for (dst, src) in t.xadj.iter_mut().zip(&t.xhat) {
        *dst = *src;
        dst[B] = 0.0;
    }
    // Passe 0 : cellules connues seules (fenêtre élargie, elles sont rares) ; passes 1 et 2 :
    // cellules connues et données décidées.
    for (pass, half) in [
        (0, 1.5 * macro_px),
        (1, 0.75 * macro_px),
        (2, 0.75 * macro_px),
    ] {
        let rows = &mut t.rows;
        t.prefix.clear();
        let mut acc = [0.0f64; 5];
        t.prefix.push(acc);
        for r in rows.iter() {
            let use_it = r.known || (pass > 0 && r.x != 0.0);
            if use_it {
                let (x, v) = (f64::from(r.x), f64::from(r.v));
                acc[0] += 1.0;
                acc[1] += x;
                acc[2] += x * x;
                acc[3] += v;
                acc[4] += x * v;
            }
            t.prefix.push(acc);
        }
        let half = half as f32;
        let (mut a, mut b) = (0usize, 0usize);
        for i in 0..rows.len() {
            let yi = rows[i].y;
            while rows[a].y < yi - half {
                a += 1;
            }
            while b < rows.len() && rows[b].y <= yi + half {
                b += 1;
            }
            if rows[i].known {
                continue;
            }
            let (p, q) = (t.prefix[a], t.prefix[b]);
            let sw = q[0] - p[0];
            let sx = q[1] - p[1];
            let sxx = q[2] - p[2];
            let sv = q[3] - p[3];
            let sxv = q[4] - p[4];
            let den = sw * sxx - sx * sx;
            let k = rows[i].k as usize;
            // Au moins deux niveaux distincts dans la fenêtre, gain positif.
            let x = if sw >= 2.0 && den > 1e-9 * sw * sw {
                let alpha = (sw * sxv - sx * sv) / den;
                let beta = (sv - alpha * sx) / sw;
                if alpha > 0.0 {
                    ((f64::from(rows[i].v) - beta) / alpha) as f32
                } else {
                    0.0
                }
            } else {
                0.0
            };
            t.xadj[k][B] = x;
        }
        // Décisions de la passe pour les ajustements suivants (0 = indécidable, ignoré).
        for r in rows.iter_mut().filter(|r| !r.known) {
            let x = t.xadj[r.k as usize][B];
            r.x = if x > 0.0 {
                1.0
            } else if x < 0.0 {
                -1.0
            } else {
                0.0
            };
        }
    }
    t.attempted[B] = true;
    if let Some(o) = decode_lane(&t.xadj, B, prof, s.cfg) {
        t.obs[B] = Some(PacketObservation {
            tile: t.spec.index as u8,
            lane: Lane::B,
            ..o
        });
    }
}

fn estimate_all(t: &mut TileWork) {
    for ((x, y), z) in t.xhat.iter_mut().zip(&t.coef).zip(&t.zbuf) {
        *x = if y.iter().all(|v| v.is_finite()) {
            t.model.estimate(y, z)
        } else {
            [f32::NAN; 4]
        };
    }
}

/// Carte des bits décidés (anneau connu, pilotes connus, données décidées) puis régresseurs
/// d'interférence de chaque position : 4 voies des voisines gauche, droite, haut, bas, puis B
/// des diagonales haut-gauche, haut-droite, bas-gauche, bas-droite.
fn update_neighbors(t: &mut TileWork, prof: &RxProfile, pilot_x: &[[f32; 4]]) {
    let side = prof.bmap_side;
    for (k, &(lx, ly)) in prof.positions.iter().enumerate() {
        let i = (usize::from(ly) - 1) * side + (usize::from(lx) - 1);
        let mut v = [0f32; 4];
        if k >= prof.data_bits {
            let x = pilot_x[k - prof.data_bits];
            for l in 0..4 {
                if t.active[l] {
                    v[l] = x[l];
                }
            }
        } else {
            for l in 0..4 {
                let e = t.xhat[k][l];
                if t.model.active[l] && e.is_finite() {
                    v[l] = if e > 0.0 { 1.0 } else { -1.0 };
                }
            }
        }
        t.xmap[i] = v;
    }
    for (k, &(lx, ly)) in prof.positions.iter().enumerate() {
        // Intérieur : 2..=29 ; voisines dans 1..=30, toujours dans la carte.
        let (x, y) = (usize::from(lx) - 1, usize::from(ly) - 1);
        let at = |xx: usize, yy: usize| t.xmap[yy * side + xx];
        let (l, r, u, d) = (at(x - 1, y), at(x + 1, y), at(x, y - 1), at(x, y + 1));
        let z = &mut t.zbuf[k];
        z[0..4].copy_from_slice(&l);
        z[4..8].copy_from_slice(&r);
        z[8..12].copy_from_slice(&u);
        z[12..16].copy_from_slice(&d);
        z[16] = at(x - 1, y - 1)[0];
        z[17] = at(x + 1, y - 1)[0];
        z[18] = at(x - 1, y + 1)[0];
        z[19] = at(x + 1, y + 1)[0];
    }
}

/// Décision dure d'une voie, effacements, RS(96,60) puis CRC. Plusieurs ensembles
/// d'effacements sont essayés ; le premier paquet valide est retenu.
fn decode_lane(
    xhat: &[[f32; 4]],
    lane: usize,
    prof: &RxProfile,
    cfg: &DemodConfig,
) -> Option<PacketObservation> {
    const N: usize = 96;
    if prof.word_bytes != N || prof.data_bits != N * 8 {
        return None;
    }
    let mut word = [0u8; N];
    let mut conf = [f32::INFINITY; N];
    for (k, x) in xhat.iter().enumerate().take(prof.data_bits) {
        let v = x[lane];
        let c = if v.is_finite() { v.abs() } else { 0.0 };
        let byte = k / 8;
        if v > 0.0 {
            word[byte] |= 0x80 >> (k % 8);
        }
        conf[byte] = conf[byte].min(c);
    }
    let mut order: [u8; N] = std::array::from_fn(|i| i as u8);
    order.sort_by(|&a, &b| conf[usize::from(a)].total_cmp(&conf[usize::from(b)]));
    let max_e = cfg.max_erasures.min(36);
    let mut set = [0usize; 36];
    let attempt =
        |set: &[usize]| -> Option<(PacketV1, usize)> { PacketV1::from_wire(&word, set).ok() };

    // Ensembles candidats, du plus probable au plus coûteux : octets dont un bit est sous le
    // seuil (au plus `max_erasures`), aucun effacement (18 erreurs corrigibles), puis les 18
    // et 34 octets les moins sûrs (marge laissée à 9 puis 1 erreur hors effacements).
    let thr_count = order
        .iter()
        .take_while(|&&i| conf[usize::from(i)] < cfg.erasure_threshold)
        .count()
        .min(max_e);
    let plans: [usize; 4] = [thr_count, 0, 18, 34];
    for (i, &count) in plans.iter().enumerate() {
        if plans[..i].contains(&count) {
            continue;
        }
        for (s, &o) in set.iter_mut().zip(order.iter()).take(count) {
            *s = usize::from(o);
        }
        if let Some((pkt, corrected)) = attempt(&set[..count]) {
            return Some(observation(pkt, corrected, &word, &set[..count]));
        }
    }
    if cfg.row_erasure_retry {
        // Rangées de la tuile (28 positions chacune) dont la confiance moyenne s'effondre :
        // signature d'une transition d'état balayée par le rolling shutter.
        let row_len = prof.bmap_side.saturating_sub(2).max(1);
        let rows = prof.data_bits.div_ceil(row_len).min(32);
        let mut row_conf = [0f32; 32];
        for (r, rc) in row_conf.iter_mut().enumerate().take(rows) {
            let (a, b) = (r * row_len, ((r + 1) * row_len).min(prof.data_bits));
            let s: f32 = xhat[a..b]
                .iter()
                .map(|x| {
                    if x[lane].is_finite() {
                        x[lane].abs().min(2.0)
                    } else {
                        0.0
                    }
                })
                .sum();
            *rc = s / (b - a) as f32;
        }
        let mut sorted = row_conf;
        sorted[..rows].sort_by(f32::total_cmp);
        let median = sorted[rows / 2];
        let mut count = 0usize;
        let mut erased = [false; N];
        for r in 0..rows {
            if row_conf[r] < 0.6 * median {
                let (a, b) = (r * row_len, ((r + 1) * row_len).min(prof.data_bits));
                for byte in a / 8..b.div_ceil(8) {
                    erased[byte] = true;
                }
            }
        }
        for (i, &e) in erased.iter().enumerate() {
            if e && count < 36 {
                set[count] = i;
                count += 1;
            }
        }
        // Compléter par les octets les moins sûrs en gardant la moitié de la marge restante
        // pour des erreurs hors des rangées effacées.
        let target = count + 36usize.saturating_sub(count) / 2;
        for &o in order.iter() {
            if count >= target {
                break;
            }
            let o = usize::from(o);
            if !erased[o] {
                erased[o] = true;
                set[count] = o;
                count += 1;
            }
        }
        if count > 0 {
            if let Some((pkt, corrected)) = attempt(&set[..count]) {
                return Some(observation(pkt, corrected, &word, &set[..count]));
            }
        }
    }
    None
}

fn observation(
    pkt: PacketV1,
    corrected: usize,
    received: &[u8; 96],
    erasures: &[usize],
) -> PacketObservation {
    let fixed = pkt.to_wire();
    let mut erased = [false; 96];
    for &e in erasures {
        if e < 96 {
            erased[e] = true;
        }
    }
    let errors = (0..96)
        .filter(|&i| !erased[i] && fixed[i] != received[i])
        .count();
    let used = 2 * errors + erasures.len();
    let confidence = (1000 * 36usize.saturating_sub(used) / 36) as u16;
    PacketObservation {
        tile: 0,
        lane: Lane::B,
        packet: pkt,
        rs_corrected: corrected,
        erasures: erasures.len(),
        errors,
        confidence,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::SourceKind;

    #[test]
    fn display_transform_rotations() {
        let (w, h) = (100.0, 50.0);
        assert_eq!(to_display((10.0, 5.0), w, h, 0, false), (10.0, 5.0));
        assert_eq!(to_display((10.0, 5.0), w, h, 90, false), (45.0, 10.0));
        assert_eq!(to_display((10.0, 5.0), w, h, 180, false), (90.0, 45.0));
        assert_eq!(to_display((10.0, 5.0), w, h, 270, false), (5.0, 90.0));
        assert_eq!(to_display((10.0, 5.0), w, h, 0, true), (90.0, 5.0));
    }

    #[test]
    fn arbitrary_metadata_and_buffers_never_panic() {
        // Petit fuzzing déterministe : dimensions, strides, profondeur, rotation, recadrage et
        // longueur de tampon arbitraires (souvent incohérents).
        let mut d = Demodulator::new(DemodConfig::default());
        let mut s = 0x1234_5678_9abc_def0u64;
        let mut next = || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s
        };
        for i in 0..400u64 {
            let w = (next() % 300) as u32;
            let h = (next() % 200) as u32;
            let mut meta = FrameMeta::packed8(i, w, h, SourceKind::Synthetic);
            meta.row_stride = w.saturating_add((next() % 40) as u32);
            meta.pixel_stride = 1 + (next() % 3) as u32;
            meta.bit_depth = [8u8, 8, 10, 12, 16, 0, 17][(next() % 7) as usize];
            meta.rotation_deg = [0u16, 90, 180, 270, 45][(next() % 5) as usize];
            meta.mirror = next() % 2 == 0;
            if next() % 3 == 0 {
                meta.crop = Some(crate::frame::CropRect {
                    x: (next() % 100) as u32,
                    y: (next() % 100) as u32,
                    w: (next() % 200) as u32,
                    h: (next() % 200) as u32,
                });
            }
            let len = (next() % 200_000) as usize;
            let buf: Vec<u8> = (0..len).map(|k| (k as u64 ^ next()) as u8).collect();
            let r = d.decode_capture(&buf, &meta);
            assert!(r.observations.is_empty());
        }
        // Valeurs extrêmes : débordement de taille refusé proprement.
        let mut meta = FrameMeta::packed8(0, u32::MAX, u32::MAX, SourceKind::Synthetic);
        meta.row_stride = u32::MAX;
        let r = d.decode_capture(&[0u8; 64], &meta);
        assert!(matches!(r.status, CaptureStatus::InvalidInput(_)));
    }

    #[test]
    fn invalid_profile_is_reported_not_panicking() {
        let mut cfg = DemodConfig::default();
        cfg.profile.positions.truncate(10);
        let mut d = Demodulator::new(cfg);
        let meta = FrameMeta::packed8(1, 64, 48, SourceKind::Synthetic);
        let r = d.decode_capture(&[128u8; 64 * 48], &meta);
        assert!(matches!(r.status, CaptureStatus::InvalidInput(_)));
        let cfg = DemodConfig {
            max_erasures: 40,
            ..DemodConfig::default()
        };
        let r = Demodulator::new(cfg).decode_capture(&[128u8; 64 * 48], &meta);
        assert!(matches!(r.status, CaptureStatus::InvalidInput(_)));
    }

    #[test]
    fn invalid_and_empty_inputs_do_not_panic() {
        let mut d = Demodulator::new(DemodConfig::default());
        let meta = FrameMeta::packed8(1, 64, 48, SourceKind::Synthetic);
        let r = d.decode_capture(&[0u8; 10], &meta);
        assert!(matches!(r.status, CaptureStatus::InvalidInput(_)));
        let flat = vec![128u8; 64 * 48];
        let r = d.decode_capture(&flat, &meta);
        assert_eq!(r.status, CaptureStatus::NoScreen { markers_found: 0 });
        assert!(r.observations.is_empty());
        let mut noise = vec![0u8; 320 * 240];
        let mut s = 7u32;
        for v in noise.iter_mut() {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *v = (s >> 24) as u8;
        }
        let meta = FrameMeta::packed8(2, 320, 240, SourceKind::Synthetic);
        let r = d.decode_capture(&noise, &meta);
        assert!(r.lock.is_none() && r.observations.is_empty());
    }

    /// Empreinte FNV-1a 64 bits (contrôle d'égalité, sans dépendance).
    fn fnv(h: &mut u64, bytes: &[u8]) {
        for &b in bytes {
            *h ^= u64::from(b);
            *h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }

    /// Trois captures d'un état P0 porteur de vrais paquets V1 (graines fixes) par le canal
    /// « téléphone typique » de `vq-sim` ; rend l'empreinte des rapports hors durées.
    fn channel_reports_digest(parallel: bool) -> u64 {
        use crate::modulator::{FrameState, Modulator};
        use crate::profile::{Lane, TILE_COUNT};
        use vq_sim::{Channel, ChannelParams, LinearImage, StaticScreen};
        use vq_wire::PacketV1;

        let mut s = 0x9D9D_0001u64;
        let mut next = || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s
        };
        let mut state = FrameState::default();
        let tag = next().to_le_bytes();
        for tile in 0..TILE_COUNT {
            for lane in Lane::ALL {
                let mut payload = [0u8; 32];
                for b in payload.iter_mut() {
                    *b = next() as u8;
                }
                let (block, esi) = ((next() % 1000) as u32, (next() % 0xff_ffff) as u32);
                let p = PacketV1::data(tag, block, esi, (next() % 8) as u8, payload)
                    .expect("paquet valide");
                state.set(tile, lane, Some(p.to_wire()));
            }
        }
        let (w, h) = (1280u32, 720u32);
        let canvas = Modulator::new().render(&state).clone();
        let layout = Modulator::layout(w, h).expect("écran assez grand");
        let (sc, ox, oy) = (layout.scale, layout.offset_x, layout.offset_y);
        let screen = LinearImage::from_fn(w, h, |x, y| {
            if x < ox || y < oy {
                return 0.5;
            }
            canvas.get((x - ox) / sc, (y - oy) / sc).unwrap_or(0.5)
        })
        .expect("dimensions valides");
        let mut d = Demodulator::new(DemodConfig {
            parallel,
            ..DemodConfig::default()
        });
        let mut digest = 0xcbf2_9ce4_8422_2325u64;
        let mut packets = 0usize;
        for i in 0..3u64 {
            let mut params = ChannelParams::typical_phone();
            params.seed = 90 + i;
            let ch = Channel::new(params, w, h).expect("canal valide");
            let f = ch
                .capture_once(&StaticScreen(screen.clone()), 0.25, i)
                .expect("capture");
            let mut meta = FrameMeta::packed8(f.seq, f.width, f.height, SourceKind::Synthetic);
            meta.row_stride = f.stride;
            let mut r = d.decode_capture(&f.data, &meta);
            #[cfg(not(feature = "timing"))]
            assert_eq!(r.timings, StageTimings::default());
            r.timings = StageTimings::default();
            packets += r.observations.len();
            fnv(&mut digest, format!("{r:?}").as_bytes());
        }
        assert!(packets >= 3 * 60, "{packets} paquets");
        digest
    }

    /// MIG-9d : les features `rayon` et `timing` ne changent aucun rapport du démodulateur
    /// (paquets, métriques, marqueurs, suivi), hors durées. L'empreinte est comparée à une valeur
    /// fixe : le même test lancé avec et sans chaque feature (`cargo test -p vq-phy --lib`,
    /// `--no-default-features`, `--features …`) démontre l'égalité entre constructions ; le mode
    /// parallèle (`DemodConfig::parallel`) rend la même empreinte que le mode séquentiel.
    #[test]
    fn features_do_not_change_reports() {
        let d = channel_reports_digest(false);
        assert_eq!(channel_reports_digest(true), d);
        assert_eq!(d, CHANNEL_REPORTS_DIGEST, "empreinte {d:#018x}");
    }

    /// Empreinte de [`channel_reports_digest`] (relevée avec les features par défaut).
    const CHANNEL_REPORTS_DIGEST: u64 = 0x0628_e755_1309_5998;
}
