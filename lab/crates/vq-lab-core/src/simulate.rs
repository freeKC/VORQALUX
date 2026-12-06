//! Jeux de captures SYNTHÉTIQUES (simulation) au format du contrat, par le canal optique de
//! `vq-sim` : perspective (homographie d'une caméra sténopé), flou en lumière linéaire,
//! intégration surfacique et rééchantillonnage, bruit de grenaille et de lecture, réponse non
//! linéaire de l'écran et de la caméra, pose et obturateur déroulant mélangeant les états,
//! cadence caméra indépendante de la cadence écran, pertes et doublons d'images.
//!
//! `vq-sim` ne modélise que la luminance : les jeux simulés n'ont pas de chroma (les conditions
//! RVB y sont signalées « non analysables »). Tout résultat obtenu sur ces jeux est une
//! SIMULATION, jamais une mesure physique.

use std::path::Path;
use std::sync::{Arc, Mutex};

use serde::Serialize;
pub use vq_sim::ChannelParams;
use vq_sim::{FnScreen, LinearImage, Simulator};

use crate::campaign::Campaign;
use crate::capture::{CaptureMeta, CaptureWriter, FrameRecord, CAPTURE_FORMAT};
use crate::error::{LabError, LabResult};
use crate::levels::code_to_linear;
use crate::modulation::ModulationRegistry;
use crate::render::FrameRenderer;

/// Dernière présentation rendue : ((condition, état), image linéaire).
type CachedPresentation = Option<((u16, u32), Arc<LinearImage>)>;

/// Paramètres de simulation.
#[derive(Clone, Debug)]
pub struct SimOptions {
    /// Résolution de l'écran simulé.
    pub screen: (u32, u32),
    /// Cadence de l'écran simulé (Hz) ; remplace `channel.display.refresh_hz`.
    pub refresh_hz: f64,
    /// Canal (préréglage ou JSON) ; la taille du capteur et la cadence caméra y sont lues.
    pub channel: ChannelParams,
    /// Nombre d'images à produire.
    pub frames: usize,
    /// Rafraîchissement de l'émetteur correspondant au temps 0 (décalage dans la campagne).
    pub start_refresh: u64,
}

/// Préréglage de canal par nom : `ideal`, `typical`, `harsh`, `handheld`.
pub fn channel_preset(name: &str) -> Option<ChannelParams> {
    match name {
        "ideal" => Some(ChannelParams::ideal()),
        "typical" => Some(ChannelParams::typical_phone()),
        "harsh" => Some(ChannelParams::harsh()),
        "handheld" => Some(ChannelParams::handheld_structured()),
        _ => None,
    }
}

/// Vérité de simulation d'une image (fichier `truth_sim.jsonl`, hors contrat).
#[derive(Clone, Debug, Serialize)]
pub struct SimTruthLine {
    /// Rang dans le jeu.
    pub index: u64,
    /// Début d'exposition de la ligne 0 (temps de simulation, s).
    pub t_start_s: f64,
    /// Doublon de l'image `seq`.
    pub duplicate_of: Option<u64>,
    /// Présentations écran contribuant à l'image.
    pub presentations: Vec<i64>,
    /// (condition, état) de ces présentations.
    pub states: Vec<(u16, u32)>,
}

/// Bilan de simulation.
#[derive(Clone, Debug, Serialize)]
pub struct SimSummary {
    /// Images écrites.
    pub frames: u64,
    /// Taille capteur.
    pub sensor: (u32, u32),
    /// Durée de calcul (s).
    pub wall_s: f64,
}

/// Simule la capture de `campaign` et écrit le jeu dans `out`.
pub fn simulate(
    campaign: &Campaign,
    registry: &ModulationRegistry,
    opts: &SimOptions,
    out: &Path,
    mut progress: impl FnMut(usize, usize),
) -> LabResult<SimSummary> {
    let t0 = std::time::Instant::now();
    let (sw, sh) = opts.screen;
    let renderer = Arc::new(FrameRenderer::new(
        campaign,
        registry,
        sw,
        sh,
        opts.refresh_hz,
    )?);
    let mut params = opts.channel.clone();
    params.display.refresh_hz = opts.refresh_hz;
    params
        .validate()
        .map_err(|e| LabError::Sim(e.to_string()))?;
    let start = opts.start_refresh;
    let cache: Arc<Mutex<CachedPresentation>> = Arc::new(Mutex::new(None));
    let r2 = renderer.clone();
    let c2 = cache.clone();
    let screen = FnScreen::new(sw, sh, move |k: i64, _t: f64| {
        let key = r2.at_refresh(start + k.max(0) as u64);
        let mut guard = c2.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((kk, img)) = guard.as_ref() {
            if *kk == key {
                return (**img).clone();
            }
        }
        let gray = r2
            .render_gray(key.0, key.1)
            .unwrap_or_else(|_| vec![0; (sw * sh) as usize]);
        let data: Vec<f32> = gray.iter().map(|&c| code_to_linear(c)).collect();
        let img = LinearImage::new(sw, sh, data).expect("dimensions de l'écran");
        *guard = Some((key, Arc::new(img.clone())));
        img
    });
    let mut sim =
        Simulator::new(params.clone(), screen).map_err(|e| LabError::Sim(e.to_string()))?;
    let (w, h) = (params.sensor.width, params.sensor.height);
    let notes = serde_json::json!({
        "nature": "simulation (vq-sim), aucune mesure physique",
        "screen": [sw, sh], "refresh_hz": opts.refresh_hz, "start_refresh": start,
        "campaign": campaign.name, "channel": params,
    });
    let meta = CaptureMeta {
        format: CAPTURE_FORMAT.into(),
        device: Some("vq-sim".into()),
        camera_id: Some("simulation".into()),
        width: w,
        height: h,
        chroma: false,
        fps_target: Some(params.clock.fps),
        exposure_ns_requested: Some((params.sensor.exposure_s * 1e9).round() as i64),
        iso_requested: None,
        focus_mode: None,
        notes: Some(notes.to_string()),
        frame_count: 0,
    };
    let mut writer = CaptureWriter::create(out, meta)?;
    let mut truth = std::io::BufWriter::new(std::fs::File::create(out.join("truth_sim.jsonl"))?);
    let mut plane = vec![0u8; (w * h) as usize];
    for i in 0..opts.frames {
        let f = sim.next_frame().map_err(|e| LabError::Sim(e.to_string()))?;
        for y in 0..h {
            let row = f
                .frame
                .row(y)
                .ok_or_else(|| LabError::Sim("ligne absente".into()))?;
            plane[(y * w) as usize..((y + 1) * w) as usize].copy_from_slice(row);
        }
        let rec = FrameRecord {
            sensor_timestamp_ns: Some(f.frame.timestamp_ns as i64),
            exposure_ns: Some(f.frame.exposure_ns as i64),
            frame_duration_ns: Some((1e9 / params.clock.fps).round() as i64),
            rolling_shutter_skew_ns: Some(f.frame.readout_ns as i64),
            dropped_before: Some(f.truth.dropped_before),
            ..Default::default()
        };
        writer.push(rec, &plane, None)?;
        let line = SimTruthLine {
            index: i as u64,
            t_start_s: f.truth.t_start_s,
            duplicate_of: f.truth.duplicate_of,
            states: f
                .truth
                .presentations
                .iter()
                .map(|&k| renderer.at_refresh(start + k.max(0) as u64))
                .collect(),
            presentations: f.truth.presentations,
        };
        serde_json::to_writer(&mut truth, &line)?;
        std::io::Write::write_all(&mut truth, b"\n")?;
        progress(i + 1, opts.frames);
    }
    std::io::Write::flush(&mut truth)?;
    let meta = writer.finish()?;
    Ok(SimSummary {
        frames: meta.frame_count,
        sensor: (w, h),
        wall_s: t0.elapsed().as_secs_f64(),
    })
}
