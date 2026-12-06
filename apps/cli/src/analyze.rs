//! `analyze-frames DIR [--json]` : diagnostic image par image d'un dossier d'images caméra
//! (enregistreur d'images du récepteur Android : PGM `P5` + `frames.jsonl` ; ou PNG d'un
//! `export-frames`), avec le démodulateur de `vq-phy`.
//!
//! Pour chaque image : état de détection, marqueurs trouvés (ID, niveaux noir/blanc), taille
//! d'une macro-cellule en pixels caméra, résidu de l'homographie, paquets valides et échecs
//! Reed-Solomon par voie et par tuile, niveaux des étalons, netteté ; puis un résumé global.
//!
//! Méthode, à lire avant d'interpréter les chiffres :
//!
//! * chaque image est analysée **seule** (suivi d'image en image réinitialisé avant chacune) :
//!   les images enregistrées sont échantillonnées (une sur N) et l'ordre ne doit pas influer ;
//!   sur le téléphone, le démodulateur suivait l'écran d'image en image, d'où des écarts
//!   possibles avec le résultat recopié dans `frames.jsonl` (rapporté à côté, champ `phone`) ;
//! * état d'une voie dans une tuile (même classement que la télémétrie du cœur natif,
//!   `crates/ffi/src/session/telemetry.rs`) : `ok` paquet CRC valide ; `rs_fail` voie active
//!   avec SNR ≥ `min_decode_snr`, RS + CRC tenté et en échec ; `low_snr` voie active sous le
//!   seuil (non tentée pour H, V, D ; pour B, le repli par bandes de lignes a pu la tenter) ;
//!   `inactive` voie non détectée par les pilotes ou tuile hors champ ;
//! * étalons : code moyen (moyenne tronquée, `vq_phy::calib::read_etalons`) de chacun des
//!   7 niveaux émis 0,05..0,95, rangées haute et basse, lus à travers l'homographie globale ;
//! * netteté : largeur de front 10–90 % mesurée en lumière linéaire (LUT des étalons) sur
//!   les bords verticaux des étalons 0,05 / 0,20 / 0,80 / 0,95 contre le fond 0,50, en pixels
//!   caméra et en macro-cellules ; un front parfait donne 0,8 px (interpolation bilinéaire),
//!   un flou gaussien d'écart-type σ donne ≈ 2,563·√(σ² + 1/6) px (vérifié par test sur des
//!   images floutées : écart ≤ 4 % pour σ = 1, 2, 3 px). La qualité de l'anneau en damier des
//!   tuiles (`ring_quality`, médiane et minimum sur les tuiles visibles) est rapportée à
//!   côté : elle dit si le raffinement local a pu lire l'anneau, ce n'est PAS une mesure de
//!   netteté (mesurée quasi constante, 1,01 à 1,10, pour σ de 0 à 3 px).
//!
//! Ce sont des mesures faites sur ce PC à partir d'images réelles (ou synthétiques pour un
//! export) : elles ne disent rien du temps de traitement sur le téléphone.

use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

use serde::Serialize;
use vq_phy::calib::{read_etalons, LutSource, ResponseModel};
use vq_phy::demod::{CaptureReport, CaptureStatus, DemodConfig, Demodulator, ScreenLock};
use vq_phy::homography::Homography;
use vq_phy::rxprofile::RxProfile;
use vq_phy::sample::LumaView;
use vq_phy::Lane;

use crate::common::{lane_name, CliError};
use crate::export::{FramesMeta, FRAMES_META};
use crate::framedir::{DumpDemod, Frame, FrameDir, FrameFormat, Next};

/// Paramètres de l'analyse.
#[derive(Debug, Clone)]
pub struct AnalyzeOptions {
    pub dir: PathBuf,
    /// Cadence déclarée (PNG, ou PGM sans horodatage) ; `None` : `frames.json`, sinon 30.
    pub fps: Option<f64>,
}

/// Marqueur ArUco identifié.
#[derive(Debug, Clone, Serialize)]
pub struct MarkerInfo {
    pub id: usize,
    /// Distance de Hamming de la lecture au motif attendu.
    pub hamming: u32,
    /// Niveau médian de la bordure noire (codes 0..255).
    pub black: f32,
    /// Niveau médian de l'anneau blanc (codes 0..255).
    pub white: f32,
}

/// Une voie dans une image.
#[derive(Debug, Clone, Serialize)]
pub struct LaneFrame {
    pub lane: &'static str,
    /// Tuiles où la voie est active (pilotes).
    pub tiles_active: u8,
    /// Tuiles où RS + CRC a été tenté.
    pub tiles_attempted: u8,
    /// Paquets à CRC valide.
    pub valid: u8,
    /// Tentatives sans paquet valide (RS ou CRC en échec).
    pub rs_fail: u8,
    /// Gain moyen de la voie (lumière linéaire par unité de bit normalisé).
    pub contrast: f32,
    /// SNR moyen des tuiles actives (1/σ de x̂).
    pub snr: f32,
}

/// Une tuile dans une image.
#[derive(Debug, Clone, Serialize)]
pub struct TileFrame {
    pub tile: u8,
    pub visible: bool,
    pub ring_quality: f32,
    /// Taille projetée d'une sous-cellule (pixels caméra).
    pub subcell_px: f32,
    /// SNR par voie B, H, V, D (0 : voie inactive).
    pub snr: [f32; 4],
    /// État par voie B, H, V, D : `ok`, `rs_fail`, `low_snr`, `inactive`.
    pub state: [&'static str; 4],
}

/// Lecture des étalons d'une image.
#[derive(Debug, Clone, Serialize)]
pub struct EtalonLevels {
    /// Niveaux linéaires émis (0,05..0,95).
    pub levels: Vec<f32>,
    /// Codes observés, rangée haute (`null` : hors image).
    pub top: Vec<Option<f32>>,
    /// Codes observés, rangée basse.
    pub bottom: Vec<Option<f32>>,
    /// Origine de la LUT retenue par le démodulateur : `both_rows`, `one_row`, `fallback`.
    pub lut_source: &'static str,
    /// Étalons lus en butée (code ≤ 1 ou ≥ 254).
    pub clipped: u8,
    /// Écart de codes entre les étalons 0,95 et 0,05 (moyenne des rangées lues).
    pub span: Option<f32>,
}

/// Netteté d'une image.
#[derive(Debug, Clone, Serialize)]
pub struct Sharpness {
    /// Fronts mesurés (au plus 16 : 4 étalons × 2 bords × 2 rangées).
    pub edges_measured: u8,
    /// Largeur de front 10–90 % médiane, pixels caméra.
    pub edge_10_90_px: Option<f64>,
    /// La même en macro-cellules.
    pub edge_10_90_macro: Option<f64>,
    /// Qualité médiane de l'anneau des tuiles visibles (lisibilité du damier, pas une
    /// mesure de netteté).
    pub ring_quality_median: Option<f64>,
    /// Qualité minimale.
    pub ring_quality_min: Option<f64>,
}

/// Analyse d'une image.
#[derive(Debug, Clone, Serialize)]
pub struct FrameAnalysis {
    /// Position dans l'ordre de lecture.
    pub position: u64,
    pub file: String,
    pub frame_seq: Option<u64>,
    pub sensor_timestamp_ns: Option<u64>,
    pub exposure_ns: Option<u64>,
    pub iso: Option<u32>,
    pub frame_duration_ns: Option<u64>,
    pub rotation_deg: u16,
    pub width: u32,
    pub height: u32,
    /// `locked`, `no_screen`, `invalid` ou `unreadable`.
    pub status: &'static str,
    pub error: Option<String>,
    /// Luminance moyenne du plan (codes).
    pub luma_mean: Option<f64>,
    pub markers_found: u8,
    pub markers: Vec<MarkerInfo>,
    /// Marqueurs retenus pour le verrouillage (bit i = ID i).
    pub markers_mask: Option<u8>,
    pub macro_cell_px: Option<f64>,
    pub residual_rms_px: Option<f64>,
    pub screen_angle_deg: Option<f64>,
    pub lanes: Vec<LaneFrame>,
    pub tiles: Vec<TileFrame>,
    pub etalons: Option<EtalonLevels>,
    pub sharpness: Option<Sharpness>,
    /// Résultat recopié de `frames.jsonl` (démodulation sur le téléphone, avec suivi).
    pub phone: Option<DumpDemod>,
    /// Durée de la démodulation sur ce PC (ms).
    pub pc_demod_ms: f64,
}

/// Statistiques d'une grandeur sur les images où elle est connue.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Stats {
    pub n: usize,
    pub min: Option<f64>,
    pub median: Option<f64>,
    pub p90: Option<f64>,
    pub max: Option<f64>,
}

impl Stats {
    fn of(mut v: Vec<f64>) -> Stats {
        v.retain(|x| x.is_finite());
        v.sort_by(f64::total_cmp);
        let n = v.len();
        if n == 0 {
            return Stats::default();
        }
        let q = |p: f64| v[((p * n as f64).ceil() as usize).clamp(1, n) - 1];
        Stats {
            n,
            min: Some(v[0]),
            median: Some(q(0.5)),
            p90: Some(q(0.9)),
            max: Some(v[n - 1]),
        }
    }
}

/// Totaux d'une voie.
#[derive(Debug, Clone, Default, Serialize)]
pub struct LaneSummary {
    pub lane: &'static str,
    pub tiles_active: u64,
    pub tiles_attempted: u64,
    pub valid: u64,
    pub rs_fail: u64,
    /// Tuiles actives sous le seuil de SNR, sans paquet valide.
    pub low_snr: u64,
    /// Paquets valides / tentatives.
    pub valid_per_attempt: Option<f64>,
    /// SNR moyen sur les images verrouillées où la voie était active.
    pub snr_mean: Option<f64>,
    /// Paquets distincts (message de 60 octets) parmi les paquets valides.
    pub unique_packets: u64,
}

/// Totaux d'une tuile (indices B, H, V, D).
#[derive(Debug, Clone, Default, Serialize)]
pub struct TileSummary {
    pub tile: u8,
    pub frames_visible: u64,
    pub valid: [u64; 4],
    pub rs_fail: [u64; 4],
    pub low_snr: [u64; 4],
}

/// Combinaison pose / ISO et nombre d'images.
#[derive(Debug, Clone, Serialize)]
pub struct ExposureCount {
    pub exposure_ns: Option<u64>,
    pub iso: Option<u32>,
    pub frames: u64,
}

/// Comparaison avec la démodulation faite sur le téléphone (`frames.jsonl`).
#[derive(Debug, Clone, Default, Serialize)]
pub struct PhoneComparison {
    /// Images analysées portant un résultat du téléphone.
    pub frames_compared: u64,
    /// Images où l'état (verrouillé ou non) est le même.
    pub status_agree: u64,
    /// Paquets valides par voie B, H, V, D selon le téléphone, sur ces images.
    pub phone_packets_valid: [u64; 4],
    /// Paquets valides par voie selon cette analyse, sur les mêmes images.
    pub pc_packets_valid: [u64; 4],
}

/// Résumé global.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Summary {
    pub frames_analyzed: u64,
    pub frames_unreadable: u64,
    pub locked: u64,
    pub no_screen: u64,
    pub invalid: u64,
    /// Images par nombre de marqueurs identifiés (0, 1, 2, 3, 4 et plus).
    pub markers_found_histogram: [u64; 5],
    pub macro_cell_px: Stats,
    pub residual_rms_px: Stats,
    pub edge_10_90_px: Stats,
    pub edge_10_90_macro: Stats,
    pub ring_quality_median: Stats,
    pub luma_mean: Stats,
    pub etalon_span: Stats,
    /// Images verrouillées dont au moins un étalon est en butée.
    pub frames_with_clipped_etalons: u64,
    /// Codes médians des étalons, rangées haute et basse, sur les images verrouillées.
    pub etalon_top_median: Vec<Option<f64>>,
    pub etalon_bottom_median: Vec<Option<f64>>,
    pub lanes: Vec<LaneSummary>,
    pub tiles: Vec<TileSummary>,
    pub exposures: Vec<ExposureCount>,
    pub phone: Option<PhoneComparison>,
    pub pc_demod_ms: Stats,
}

/// Rapport complet.
#[derive(Debug, Clone, Serialize)]
pub struct AnalyzeReport {
    pub source: String,
    pub dir: String,
    pub input_format: FrameFormat,
    pub frames_total: usize,
    /// Lignes de `frames.jsonl` ignorées.
    pub index_problems: Vec<String>,
    /// PGM présents mais absents de l'index (non analysés).
    pub pgm_not_indexed: u64,
    /// Seuil de SNR du démodulateur (classement `rs_fail` / `low_snr`).
    pub min_decode_snr: f64,
    pub frames: Vec<FrameAnalysis>,
    pub summary: Summary,
    pub wall_seconds: f64,
}

fn status_name(s: &CaptureStatus) -> &'static str {
    match s {
        CaptureStatus::Locked => "locked",
        CaptureStatus::NoScreen { .. } => "no_screen",
        CaptureStatus::InvalidInput(_) => "invalid",
    }
}

fn lut_name(s: LutSource) -> &'static str {
    match s {
        LutSource::BothRows => "both_rows",
        LutSource::OneRow => "one_row",
        LutSource::Fallback => "fallback",
    }
}

/// État d'une voie dans une tuile (classement de la télémétrie native).
fn tile_state(decoded: bool, snr: f32, min_decode_snr: f64) -> &'static str {
    if decoded {
        "ok"
    } else if snr > 0.0 {
        if f64::from(snr) >= min_decode_snr {
            "rs_fail"
        } else {
            "low_snr"
        }
    } else {
        "inactive"
    }
}

fn state_char(s: &str) -> char {
    match s {
        "ok" => 'o',
        "rs_fail" => 'x',
        "low_snr" => 's',
        _ => '.',
    }
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    v.retain(|x| x.is_finite());
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    Some(if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    })
}

/// Largeur 10–90 % d'un front vertical du canvas en `x = edge_x`, entre `y0` et `y1`
/// (sous-cellules), en pixels caméra. `None` si le profil sort de l'image ou si le contraste
/// est insuffisant.
fn edge_width_px(
    view: &LumaView<'_>,
    h: &Homography,
    lut: &[f32; 256],
    edge_x: f64,
    y0: f64,
    y1: f64,
) -> Option<f64> {
    const HALF: f64 = 4.0; // demi-longueur du profil (sous-cellules)
    const STEP: f64 = 0.125;
    const ROWS: usize = 5;
    let n = (2.0 * HALF / STEP) as usize + 1;
    let mut prof = Vec::with_capacity(n);
    for k in 0..n {
        let d = -HALF + k as f64 * STEP;
        let mut acc = 0.0f64;
        for j in 0..ROWS {
            let y = y0 + (y1 - y0) * (0.3 + 0.4 * j as f64 / (ROWS - 1) as f64);
            let (u, v) = h.apply(edge_x + d, y)?;
            acc += f64::from(view.bilinear_lut(u, v, Some(lut))?);
        }
        prof.push(acc / ROWS as f64);
    }
    let plateau = 8usize;
    let low = prof[..plateau].iter().sum::<f64>() / plateau as f64;
    let high = prof[n - plateau..].iter().sum::<f64>() / plateau as f64;
    let c = high - low;
    if c.abs() < 0.1 {
        return None;
    }
    let norm: Vec<f64> = prof.iter().map(|v| (v - low) / c).collect();
    let pos = |k: usize| -HALF + k as f64 * STEP;
    // Premier passage à 0,5, puis dernier point sous 0,1 avant lui et premier au-dessus de
    // 0,9 après lui (interpolation linéaire entre échantillons).
    let mid = norm.iter().position(|&v| v >= 0.5)?;
    if mid == 0 {
        return None;
    }
    let lo_k = (0..mid).rev().find(|&k| norm[k] < 0.1)?;
    let hi_k = (mid..n).find(|&k| norm[k] > 0.9)?;
    if hi_k == 0 || lo_k + 1 >= n {
        return None;
    }
    let cross = |a: usize, b: usize, t: f64| -> f64 {
        let (va, vb) = (norm[a], norm[b]);
        let f = if (vb - va).abs() > 1e-12 {
            ((t - va) / (vb - va)).clamp(0.0, 1.0)
        } else {
            0.5
        };
        pos(a) + f * STEP
    };
    let d10 = cross(lo_k, lo_k + 1, 0.1);
    let d90 = cross(hi_k - 1, hi_k, 0.9);
    let width_sub = (d90 - d10).max(0.0);
    // Échelle locale : pixels caméra par sous-cellule le long de x.
    let yc = 0.5 * (y0 + y1);
    let (ax, ay) = h.apply(edge_x - 0.5, yc)?;
    let (bx, by) = h.apply(edge_x + 0.5, yc)?;
    let scale = ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt();
    Some(width_sub * scale)
}

/// Étalons et netteté d'une image verrouillée.
fn photometry(
    frame: &Frame,
    lock: &ScreenLock,
    report: &CaptureReport,
    profile: &RxProfile,
) -> (Option<EtalonLevels>, Option<Sharpness>) {
    let w = frame.meta.width as usize;
    let Some(view) = LumaView::new(&frame.plane, w, frame.meta.height as usize, w) else {
        return (None, None);
    };
    let h = &lock.homography;
    let reading = read_etalons(&view, h, profile);
    let levels: Vec<f32> = profile.calib_top.iter().map(|p| p.level).collect();
    let clipped = reading
        .top
        .iter()
        .chain(reading.bottom.iter())
        .flatten()
        .filter(|&&c| !(1.0..254.0).contains(&c))
        .count() as u8;
    let span_of = |r: &[Option<f32>; 7]| match (r[0], r[6]) {
        (Some(a), Some(b)) => Some(b - a),
        _ => None,
    };
    let spans: Vec<f32> = [span_of(&reading.top), span_of(&reading.bottom)]
        .into_iter()
        .flatten()
        .collect();
    let span = (!spans.is_empty()).then(|| spans.iter().sum::<f32>() / spans.len() as f32);
    let (black, white) = {
        let n = report.markers.len().max(1) as f32;
        if report.markers.is_empty() {
            (0.0, 255.0)
        } else {
            (
                report.markers.iter().map(|m| m.black).sum::<f32>() / n,
                report.markers.iter().map(|m| m.white).sum::<f32>() / n,
            )
        }
    };
    let response = ResponseModel::build(&reading, profile, black, white);
    let etalons = EtalonLevels {
        levels,
        top: reading.top.to_vec(),
        bottom: reading.bottom.to_vec(),
        lut_source: lut_name(lock.lut_source),
        clipped,
        span,
    };
    // Fronts : étalons à au moins 0,29 du fond 0,50, bords gauche et droit, deux rangées.
    let mut widths = Vec::new();
    let mut lut = [0f32; 256];
    for p in profile.calib_top.iter().chain(profile.calib_bottom.iter()) {
        if (p.level - 0.5).abs() < 0.29 {
            continue;
        }
        response.lut_at(p.y + 0.5 * p.h, &mut lut);
        for x in [p.x, p.x + p.w] {
            if let Some(px) = edge_width_px(&view, h, &lut, x, p.y, p.y + p.h) {
                widths.push(px);
            }
        }
    }
    let rings: Vec<f64> = report
        .tiles
        .iter()
        .filter(|t| t.visible)
        .map(|t| f64::from(t.ring_quality))
        .collect();
    let edge = median(widths.clone());
    let sharp = Sharpness {
        edges_measured: widths.len() as u8,
        edge_10_90_px: edge,
        edge_10_90_macro: edge.map(|e| e / lock.macro_cell_px.max(1e-9)),
        ring_quality_median: median(rings.clone()),
        ring_quality_min: rings.iter().copied().reduce(f64::min),
    };
    (Some(etalons), Some(sharp))
}

fn luma_mean(plane: &[u8]) -> Option<f64> {
    if plane.is_empty() {
        return None;
    }
    let s: u64 = plane.iter().map(|&v| u64::from(v)).sum();
    Some(s as f64 / plane.len() as f64)
}

fn analyze_frame(
    demod: &mut Demodulator,
    frame: &Frame,
    profile: &RxProfile,
    min_snr: f64,
) -> (FrameAnalysis, CaptureReport) {
    demod.reset_tracking();
    let t = Instant::now();
    let report = demod.decode_capture(&frame.plane, &frame.meta);
    let pc_ms = t.elapsed().as_secs_f64() * 1e3;
    let lanes = Lane::ALL
        .iter()
        .map(|&l| {
            let m = &report.lanes[l.index()];
            LaneFrame {
                lane: lane_name(l),
                tiles_active: m.tiles_active,
                tiles_attempted: m.tiles_attempted,
                valid: m.crc_ok,
                rs_fail: m.tiles_attempted.saturating_sub(m.crc_ok),
                contrast: m.contrast,
                snr: m.snr,
            }
        })
        .collect();
    let tiles = report
        .tiles
        .iter()
        .enumerate()
        .map(|(i, t)| TileFrame {
            tile: i as u8,
            visible: t.visible,
            ring_quality: t.ring_quality,
            subcell_px: t.subcell_px,
            snr: t.snr,
            state: std::array::from_fn(|l| tile_state(t.decoded[l], t.snr[l], min_snr)),
        })
        .collect();
    let (etalons, sharpness) = match &report.lock {
        Some(lock) => photometry(frame, lock, &report, profile),
        None => (None, None),
    };
    let mut ids: Vec<&vq_phy::detect::MarkerDetection> = report.markers.iter().collect();
    ids.sort_by_key(|m| m.id);
    let rec = frame.record.as_ref();
    let a = FrameAnalysis {
        position: frame.position,
        file: frame.name.clone(),
        frame_seq: rec.and_then(|r| r.frame_seq),
        sensor_timestamp_ns: rec.and_then(|r| r.sensor_timestamp_ns),
        exposure_ns: frame.meta.exposure_ns,
        iso: frame.meta.iso,
        frame_duration_ns: frame.meta.frame_duration_ns,
        rotation_deg: frame.meta.rotation_deg,
        width: frame.meta.width,
        height: frame.meta.height,
        status: status_name(&report.status),
        error: match &report.status {
            CaptureStatus::InvalidInput(e) => Some(e.clone()),
            _ => None,
        },
        luma_mean: luma_mean(&frame.plane),
        markers_found: u8::try_from(report.markers.len()).unwrap_or(u8::MAX),
        markers: ids
            .iter()
            .map(|m| MarkerInfo {
                id: m.id,
                hamming: m.hamming,
                black: m.black,
                white: m.white,
            })
            .collect(),
        markers_mask: report.lock.map(|l| l.markers_mask),
        macro_cell_px: report.lock.map(|l| l.macro_cell_px),
        residual_rms_px: report.lock.map(|l| l.residual_rms_px),
        screen_angle_deg: report.lock.map(|l| l.screen_angle_deg),
        lanes,
        tiles,
        etalons,
        sharpness,
        phone: rec.and_then(|r| r.demod.clone()),
        pc_demod_ms: pc_ms,
    };
    (a, report)
}

fn unreadable_entry(name: String, position: u64, reason: String) -> FrameAnalysis {
    FrameAnalysis {
        position,
        file: name,
        frame_seq: None,
        sensor_timestamp_ns: None,
        exposure_ns: None,
        iso: None,
        frame_duration_ns: None,
        rotation_deg: 0,
        width: 0,
        height: 0,
        status: "unreadable",
        error: Some(reason),
        luma_mean: None,
        markers_found: 0,
        markers: Vec::new(),
        markers_mask: None,
        macro_cell_px: None,
        residual_rms_px: None,
        screen_angle_deg: None,
        lanes: Vec::new(),
        tiles: Vec::new(),
        etalons: None,
        sharpness: None,
        phone: None,
        pc_demod_ms: 0.0,
    }
}

/// Accumulateur du résumé.
struct Acc {
    sum: Summary,
    unique: [HashSet<[u8; 60]>; 4],
    snr_sum: [f64; 4],
    snr_n: [u64; 4],
    exposures: BTreeMap<(Option<u64>, Option<u32>), u64>,
    phone: PhoneComparison,
    top: Vec<Vec<f64>>,
    bottom: Vec<Vec<f64>>,
}

impl Acc {
    fn new() -> Acc {
        let mut sum = Summary {
            lanes: Lane::ALL
                .iter()
                .map(|&l| LaneSummary {
                    lane: lane_name(l),
                    ..LaneSummary::default()
                })
                .collect(),
            ..Summary::default()
        };
        sum.tiles = Vec::new();
        Acc {
            sum,
            unique: std::array::from_fn(|_| HashSet::new()),
            snr_sum: [0.0; 4],
            snr_n: [0; 4],
            exposures: BTreeMap::new(),
            phone: PhoneComparison::default(),
            top: vec![Vec::new(); 7],
            bottom: vec![Vec::new(); 7],
        }
    }

    fn add(&mut self, a: &FrameAnalysis, report: &CaptureReport) {
        let s = &mut self.sum;
        s.frames_analyzed += 1;
        match a.status {
            "locked" => s.locked += 1,
            "no_screen" => s.no_screen += 1,
            _ => s.invalid += 1,
        }
        s.markers_found_histogram[usize::from(a.markers_found).min(4)] += 1;
        *self.exposures.entry((a.exposure_ns, a.iso)).or_insert(0) += 1;
        for (i, l) in a.lanes.iter().enumerate() {
            let ls = &mut s.lanes[i];
            ls.tiles_active += u64::from(l.tiles_active);
            ls.tiles_attempted += u64::from(l.tiles_attempted);
            ls.valid += u64::from(l.valid);
            ls.rs_fail += u64::from(l.rs_fail);
            if a.status == "locked" && l.tiles_active > 0 {
                self.snr_sum[i] += f64::from(l.snr);
                self.snr_n[i] += 1;
            }
        }
        for o in &report.observations {
            self.unique[o.lane.index()].insert(o.packet.to_message());
        }
        if a.status == "locked" {
            for t in &a.tiles {
                let k = usize::from(t.tile);
                while s.tiles.len() <= k {
                    let tile = s.tiles.len() as u8;
                    s.tiles.push(TileSummary {
                        tile,
                        ..TileSummary::default()
                    });
                }
                let ts = &mut s.tiles[k];
                if t.visible {
                    ts.frames_visible += 1;
                }
                for l in 0..4 {
                    match t.state[l] {
                        "ok" => ts.valid[l] += 1,
                        "rs_fail" => ts.rs_fail[l] += 1,
                        "low_snr" => {
                            ts.low_snr[l] += 1;
                            s.lanes[l].low_snr += 1;
                        }
                        _ => {}
                    }
                }
            }
            if let Some(e) = &a.etalons {
                if e.clipped > 0 {
                    s.frames_with_clipped_etalons += 1;
                }
                for (i, c) in e.top.iter().enumerate().take(7) {
                    if let Some(c) = c {
                        self.top[i].push(f64::from(*c));
                    }
                }
                for (i, c) in e.bottom.iter().enumerate().take(7) {
                    if let Some(c) = c {
                        self.bottom[i].push(f64::from(*c));
                    }
                }
            }
        }
        if let Some(p) = &a.phone {
            self.phone.frames_compared += 1;
            let phone_locked = p.status.as_deref() == Some("locked");
            if phone_locked == (a.status == "locked") {
                self.phone.status_agree += 1;
            }
            if let Some(pv) = p.packets_valid {
                for l in 0..4 {
                    self.phone.phone_packets_valid[l] += u64::from(pv[l]);
                }
            }
            for (l, lane) in a.lanes.iter().enumerate() {
                self.phone.pc_packets_valid[l] += u64::from(lane.valid);
            }
        }
    }

    fn finish(mut self, frames: &[FrameAnalysis], unreadable: u64) -> Summary {
        let s = &mut self.sum;
        s.frames_unreadable = unreadable;
        let locked: Vec<&FrameAnalysis> = frames.iter().filter(|a| a.status == "locked").collect();
        let pick = |f: &dyn Fn(&FrameAnalysis) -> Option<f64>| -> Stats {
            Stats::of(locked.iter().filter_map(|a| f(a)).collect())
        };
        s.macro_cell_px = pick(&|a| a.macro_cell_px);
        s.residual_rms_px = pick(&|a| a.residual_rms_px);
        s.edge_10_90_px = pick(&|a| a.sharpness.as_ref().and_then(|x| x.edge_10_90_px));
        s.edge_10_90_macro = pick(&|a| a.sharpness.as_ref().and_then(|x| x.edge_10_90_macro));
        s.ring_quality_median = pick(&|a| a.sharpness.as_ref().and_then(|x| x.ring_quality_median));
        s.etalon_span = pick(&|a| a.etalons.as_ref().and_then(|e| e.span.map(f64::from)));
        s.luma_mean = Stats::of(frames.iter().filter_map(|a| a.luma_mean).collect());
        s.pc_demod_ms = Stats::of(
            frames
                .iter()
                .filter(|a| a.status != "unreadable")
                .map(|a| a.pc_demod_ms)
                .collect(),
        );
        s.etalon_top_median = self.top.into_iter().map(median).collect();
        s.etalon_bottom_median = self.bottom.into_iter().map(median).collect();
        for (i, ls) in s.lanes.iter_mut().enumerate() {
            ls.valid_per_attempt =
                (ls.tiles_attempted > 0).then(|| ls.valid as f64 / ls.tiles_attempted as f64);
            ls.snr_mean = (self.snr_n[i] > 0).then(|| self.snr_sum[i] / self.snr_n[i] as f64);
            ls.unique_packets = self.unique[i].len() as u64;
        }
        s.exposures = self
            .exposures
            .into_iter()
            .map(|((exposure_ns, iso), frames)| ExposureCount {
                exposure_ns,
                iso,
                frames,
            })
            .collect();
        s.phone = (self.phone.frames_compared > 0).then_some(self.phone);
        self.sum
    }
}

fn read_meta_fps(dir: &std::path::Path) -> Option<f64> {
    let s = std::fs::read_to_string(dir.join(FRAMES_META)).ok()?;
    let m: FramesMeta = serde_json::from_str(&s).ok()?;
    Some(f64::from(m.refresh_hz))
}

/// Analyse le dossier ; `progress` reçoit une ligne par image (mode texte) ou rien.
pub fn run(
    opts: &AnalyzeOptions,
    mut progress: Option<&mut dyn Write>,
) -> Result<AnalyzeReport, CliError> {
    let t = Instant::now();
    let fps = opts
        .fps
        .or_else(|| read_meta_fps(&opts.dir))
        .unwrap_or(30.0);
    let mut frames = FrameDir::open(&opts.dir, fps)?;
    if frames.is_empty() {
        return Err(CliError::Other(match frames.index_problems.first() {
            Some(p) => format!(
                "{} : aucune image lisible dans frames.jsonl ({} lignes refusées ; {p})",
                opts.dir.display(),
                frames.index_problems.len()
            ),
            None => format!(
                "{} : aucune image (ni frames.jsonl, ni *.pgm, ni *.png)",
                opts.dir.display()
            ),
        }));
    }
    let config = DemodConfig {
        parallel: true,
        ..DemodConfig::default()
    };
    let min_snr = config.min_decode_snr;
    let profile = config.profile.clone();
    let mut demod = Demodulator::new(config);
    let mut acc = Acc::new();
    let mut out = Vec::new();
    let mut unreadable = 0u64;
    loop {
        let a = match frames.next_frame()? {
            Next::End => break,
            Next::Unreadable {
                name,
                position,
                reason,
            } => {
                unreadable += 1;
                unreadable_entry(name, position, reason)
            }
            Next::Frame(f) => {
                let (a, report) = analyze_frame(&mut demod, &f, &profile, min_snr);
                acc.add(&a, &report);
                a
            }
        };
        if let Some(w) = progress.as_deref_mut() {
            print_frame(w, &a)?;
        }
        out.push(a);
    }
    let summary = acc.finish(&out, unreadable);
    Ok(AnalyzeReport {
        source: match frames.format() {
            FrameFormat::Pgm => "analyse sur ce PC d'images caméra enregistrées par le récepteur \
                                 (PGM + frames.jsonl), chaque image analysée seule"
                .into(),
            FrameFormat::Png => "analyse sur ce PC de fichiers PNG (export-frames : images \
                                 synthétiques sans canal, pas des captures caméra)"
                .into(),
        },
        dir: opts.dir.display().to_string(),
        input_format: frames.format(),
        frames_total: frames.len(),
        index_problems: frames.index_problems.clone(),
        pgm_not_indexed: frames.pgm_not_indexed,
        min_decode_snr: min_snr,
        frames: out,
        summary,
        wall_seconds: t.elapsed().as_secs_f64(),
    })
}

fn io(e: std::io::Error) -> CliError {
    CliError::Io {
        context: "sortie standard".into(),
        source: e,
    }
}

fn opt(v: Option<f64>, digits: usize) -> String {
    v.map_or("-".to_string(), |x| format!("{x:.digits$}"))
}

/// Une ligne (et ses détails) par image, en texte.
pub fn print_frame(w: &mut dyn Write, a: &FrameAnalysis) -> Result<(), CliError> {
    let head = format!("[image {}] {}", a.position, a.file);
    if a.status == "unreadable" {
        writeln!(
            w,
            "{head} : illisible ({})",
            a.error.as_deref().unwrap_or("?")
        )
        .map_err(io)?;
        return Ok(());
    }
    let ids: Vec<String> = a.markers.iter().map(|m| m.id.to_string()).collect();
    let pose = match (a.exposure_ns, a.iso) {
        (Some(e), Some(i)) => format!(" ; pose {:.3} ms ISO {i}", e as f64 / 1e6),
        (Some(e), None) => format!(" ; pose {:.3} ms", e as f64 / 1e6),
        _ => String::new(),
    };
    let seq = a.frame_seq.map_or(String::new(), |s| format!(" seq {s}"));
    let state = match a.status {
        "locked" => "verrouillé",
        "no_screen" => "aucun écran",
        _ => "entrée refusée",
    };
    writeln!(
        w,
        "{head}{seq} : {state}, {} marqueurs [{}], luminance {}{pose}",
        a.markers_found,
        ids.join(","),
        opt(a.luma_mean, 1)
    )
    .map_err(io)?;
    if let Some(e) = &a.error {
        writeln!(w, "    erreur : {e}").map_err(io)?;
    }
    if a.status == "locked" {
        let sh = a.sharpness.as_ref();
        writeln!(
            w,
            "    macro-cellule {} px, résidu {} px, front 10-90 % {} px ({} macro), anneau médian {} (min {})",
            opt(a.macro_cell_px, 2),
            opt(a.residual_rms_px, 3),
            opt(sh.and_then(|s| s.edge_10_90_px), 2),
            opt(sh.and_then(|s| s.edge_10_90_macro), 2),
            opt(sh.and_then(|s| s.ring_quality_median), 3),
            opt(sh.and_then(|s| s.ring_quality_min), 3),
        )
        .map_err(io)?;
        for (l, lane) in a.lanes.iter().enumerate() {
            let tiles: String = a.tiles.iter().map(|t| state_char(t.state[l])).collect();
            writeln!(
                w,
                "    {} {tiles}  valides {}/{} tentées, échecs RS {}, actives {}, SNR {:.2}",
                lane.lane,
                lane.valid,
                lane.tiles_attempted,
                lane.rs_fail,
                lane.tiles_active,
                lane.snr
            )
            .map_err(io)?;
        }
        if let Some(e) = &a.etalons {
            let fmt = |r: &[Option<f32>]| -> String {
                r.iter()
                    .map(|c| c.map_or("-".to_string(), |c| format!("{c:.0}")))
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            writeln!(
                w,
                "    étalons (0,05..0,95) haut [{}] bas [{}], LUT {}, en butée {}",
                fmt(&e.top),
                fmt(&e.bottom),
                e.lut_source,
                e.clipped
            )
            .map_err(io)?;
        }
    }
    if let Some(p) = &a.phone {
        writeln!(
            w,
            "    téléphone : {}, {} marqueurs, paquets valides B/H/V/D {:?}",
            p.status.as_deref().unwrap_or("?"),
            p.markers_found.map_or("?".into(), |m| m.to_string()),
            p.packets_valid.unwrap_or_default()
        )
        .map_err(io)?;
    }
    Ok(())
}

fn stats_line(s: &Stats, digits: usize) -> String {
    if s.n == 0 {
        return "aucune mesure".into();
    }
    format!(
        "min {} / médiane {} / p90 {} / max {} (n = {})",
        opt(s.min, digits),
        opt(s.median, digits),
        opt(s.p90, digits),
        opt(s.max, digits),
        s.n
    )
}

/// Résumé global, en texte.
pub fn print_summary(w: &mut dyn Write, r: &AnalyzeReport) -> Result<(), CliError> {
    let s = &r.summary;
    writeln!(w, "[résumé] {} ({})", r.dir, r.source).map_err(io)?;
    writeln!(
        w,
        "[résumé] {} images annoncées, {} analysées, {} illisibles ; verrouillées {}, sans écran {}, refusées {}",
        r.frames_total, s.frames_analyzed, s.frames_unreadable, s.locked, s.no_screen, s.invalid
    )
    .map_err(io)?;
    if !r.index_problems.is_empty() || r.pgm_not_indexed > 0 {
        writeln!(
            w,
            "[résumé] index : {} lignes ignorées, {} PGM hors index",
            r.index_problems.len(),
            r.pgm_not_indexed
        )
        .map_err(io)?;
        for p in r.index_problems.iter().take(10) {
            writeln!(w, "    {p}").map_err(io)?;
        }
    }
    let h = s.markers_found_histogram;
    writeln!(
        w,
        "[résumé] images par nombre de marqueurs 0/1/2/3/4 : {}/{}/{}/{}/{}",
        h[0], h[1], h[2], h[3], h[4]
    )
    .map_err(io)?;
    writeln!(
        w,
        "[résumé] macro-cellule (px) : {}",
        stats_line(&s.macro_cell_px, 2)
    )
    .map_err(io)?;
    writeln!(
        w,
        "[résumé] résidu d'homographie (px) : {}",
        stats_line(&s.residual_rms_px, 3)
    )
    .map_err(io)?;
    writeln!(
        w,
        "[résumé] front 10-90 % (px) : {}",
        stats_line(&s.edge_10_90_px, 2)
    )
    .map_err(io)?;
    writeln!(
        w,
        "[résumé] front 10-90 % (macro-cellules) : {}",
        stats_line(&s.edge_10_90_macro, 2)
    )
    .map_err(io)?;
    writeln!(
        w,
        "[résumé] qualité d'anneau (médiane par image) : {}",
        stats_line(&s.ring_quality_median, 3)
    )
    .map_err(io)?;
    writeln!(
        w,
        "[résumé] luminance moyenne : {}",
        stats_line(&s.luma_mean, 1)
    )
    .map_err(io)?;
    let med = |v: &[Option<f64>]| -> String {
        v.iter()
            .map(|c| c.map_or("-".to_string(), |c| format!("{c:.0}")))
            .collect::<Vec<_>>()
            .join(" ")
    };
    writeln!(
        w,
        "[résumé] étalons médians (0,05..0,95) haut [{}] bas [{}] ; écart 0,95−0,05 : {} ; images avec étalon en butée : {}",
        med(&s.etalon_top_median),
        med(&s.etalon_bottom_median),
        stats_line(&s.etalon_span, 0),
        s.frames_with_clipped_etalons
    )
    .map_err(io)?;
    for l in &s.lanes {
        writeln!(
            w,
            "[résumé] voie {} : actives {}, tentées {}, valides {}, échecs RS {}, sous le seuil {}, valides/tentées {}, SNR moyen {}, paquets distincts {}",
            l.lane,
            l.tiles_active,
            l.tiles_attempted,
            l.valid,
            l.rs_fail,
            l.low_snr,
            opt(l.valid_per_attempt.map(|v| v * 100.0), 1) + " %",
            opt(l.snr_mean, 2),
            l.unique_packets
        )
        .map_err(io)?;
    }
    if !s.tiles.is_empty() {
        writeln!(
            w,
            "[résumé] par tuile, images verrouillées : valides/échecs RS/sous le seuil pour B H V D"
        )
        .map_err(io)?;
        for t in &s.tiles {
            let cells: Vec<String> = (0..4)
                .map(|l| format!("{}/{}/{}", t.valid[l], t.rs_fail[l], t.low_snr[l]))
                .collect();
            writeln!(
                w,
                "    tuile {:2} (vue {:4}) : {}",
                t.tile,
                t.frames_visible,
                cells.join("  ")
            )
            .map_err(io)?;
        }
    }
    for e in &s.exposures {
        writeln!(
            w,
            "[résumé] pose {} ISO {} : {} images",
            e.exposure_ns.map_or("inconnue".to_string(), |v| format!(
                "{:.3} ms",
                v as f64 / 1e6
            )),
            e.iso.map_or("inconnu".to_string(), |v| v.to_string()),
            e.frames
        )
        .map_err(io)?;
    }
    if let Some(p) = &s.phone {
        writeln!(
            w,
            "[résumé] téléphone / ce PC : état identique sur {}/{} images ; paquets valides B/H/V/D téléphone {:?}, ce PC {:?}",
            p.status_agree, p.frames_compared, p.phone_packets_valid, p.pc_packets_valid
        )
        .map_err(io)?;
    }
    writeln!(
        w,
        "[résumé] démodulation sur ce PC (ms par image) : {} ; durée totale {:.1} s",
        stats_line(&s.pc_demod_ms, 1),
        r.wall_seconds
    )
    .map_err(io)?;
    Ok(())
}
