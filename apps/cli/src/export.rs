//! `export-frames` : PNG des présentations successives d'une diffusion P0, une image par
//! présentation réelle (les états sont tenus 6 présentations pour B et 3 pour H/V/D à 60 Hz,
//! donc des images consécutives peuvent être identiques : c'est ce que l'écran affiche).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use vq_sched::{BroadcastConfig, Broadcaster, LaneSet, PolicyChoice};

use crate::common::{hex, lanes_label, open_tx, CliError, IoCtx};
use crate::inspect::holds_for_refresh;
use crate::screen::ScreenRenderer;

/// Nom du fichier de métadonnées écrit à côté des images.
pub const FRAMES_META: &str = "frames.json";

/// Paramètres d'export.
#[derive(Debug, Clone)]
pub struct ExportOptions {
    pub file: PathBuf,
    pub out: PathBuf,
    pub count: u64,
    pub scale: u32,
    pub lanes: LaneSet,
    pub refresh_hz: u32,
    /// Remplace les PNG déjà présents dans le dossier de sortie.
    pub force: bool,
    /// Ordonnancement d'émission (P0 par défaut pour les commandes de laboratoire).
    pub schedule: PolicyChoice,
}

/// Métadonnées d'un export (aussi relues par `decode-frames` pour la cadence).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FramesMeta {
    pub refresh_hz: u32,
    pub count: u64,
    pub lanes: String,
    pub hold_b: u32,
    pub hold_detail: u32,
    pub width: u32,
    pub height: u32,
    pub scale: u32,
    pub manifest_id: String,
    pub file_size: u64,
    pub file_sha256: String,
    /// Paquets placés dans les tuiles, par voie B, H, V, D.
    pub packets_per_lane: [u64; 4],
    /// États distincts (images différentes) parmi les présentations exportées.
    pub distinct_states: u64,
    pub naming: String,
}

/// Rapport d'export.
#[derive(Debug, Clone, Serialize)]
pub struct ExportReport {
    pub out: PathBuf,
    pub frames_written: u64,
    pub bytes_written: u64,
    pub wall_seconds: f64,
    pub meta: FramesMeta,
    /// Ordonnancement utilisé (`PolicyChoice::name`).
    pub schedule: String,
}

fn png_files(dir: &Path) -> Result<Vec<PathBuf>, CliError> {
    let mut out = Vec::new();
    for e in fs::read_dir(dir).ctx(format!("lecture de {}", dir.display()))? {
        let p = e.ctx("lecture du dossier de sortie")?.path();
        if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")) {
            out.push(p);
        }
    }
    Ok(out)
}

pub fn run(opts: &ExportOptions) -> Result<ExportReport, CliError> {
    if opts.count == 0 {
        return Err(CliError::Usage("--count doit être ≥ 1".into()));
    }
    if !(1..=16).contains(&opts.scale) {
        return Err(CliError::Usage("--scale hors de 1..=16".into()));
    }
    let (hold_b, hold_detail) = holds_for_refresh(opts.refresh_hz)?;
    fs::create_dir_all(&opts.out).ctx(format!("création de {}", opts.out.display()))?;
    let existing = png_files(&opts.out)?;
    if !existing.is_empty() {
        // Des PNG résiduels d'un export précédent seraient rejoués par decode-frames.
        if !opts.force {
            return Err(CliError::Usage(format!(
                "{} contient déjà {} PNG : choisir un dossier vide ou --force",
                opts.out.display(),
                existing.len()
            )));
        }
        for p in existing {
            fs::remove_file(&p).ctx(format!("suppression de {}", p.display()))?;
        }
    }
    let t = Instant::now();
    let session = open_tx(&opts.file, opts.schedule)?;
    let manifest_id = hex(session.manifest_id());
    let file_size = session.manifest().file_size;
    let file_sha256 = hex(&session.manifest().file_sha256);
    let config = BroadcastConfig {
        hold_b,
        hold_detail,
        lanes: opts.lanes,
        nominal_hz: f64::from(opts.refresh_hz),
    };
    let mut bc = Broadcaster::new(session, config)?;
    // Marge de 8 macro-cellules (16 sous-cellules) de fond autour du canvas.
    let mut renderer = ScreenRenderer::scaled(opts.scale, 16 * opts.scale)?;
    let layout = *renderer.layout();
    let digits = opts.count.saturating_sub(1).max(1).to_string().len().max(6);
    let mut bytes = 0u64;
    let mut distinct = 0u64;
    let mut last_state = None;
    let mut last_png: Vec<u8> = Vec::new();
    for n in 0..opts.count {
        let tick = bc.present(n)?;
        let same = last_state
            .as_ref()
            .is_some_and(|s| Arc::ptr_eq(s, &tick.state));
        if !same {
            distinct += 1;
            let gray = renderer.srgb_gray(&tick.state)?;
            last_png =
                vq_sim::encode_png_gray(layout.screen_w, layout.screen_h, layout.screen_w, gray)?;
            last_state = Some(Arc::clone(&tick.state));
        }
        let path = opts.out.join(format!("frame_{n:0digits$}.png"));
        fs::write(&path, &last_png).ctx(format!("écriture de {}", path.display()))?;
        bytes += last_png.len() as u64;
    }
    let meta = FramesMeta {
        refresh_hz: opts.refresh_hz,
        count: opts.count,
        lanes: lanes_label(opts.lanes),
        hold_b,
        hold_detail,
        width: layout.screen_w,
        height: layout.screen_h,
        scale: opts.scale,
        manifest_id,
        file_size,
        file_sha256,
        packets_per_lane: bc.counters().packets,
        distinct_states: distinct,
        naming: format!("frame_{{n:0{digits}}}.png, n = compteur de présentation"),
    };
    let meta_json = serde_json::to_string_pretty(&meta)?;
    fs::write(opts.out.join(FRAMES_META), meta_json).ctx("écriture de frames.json")?;
    Ok(ExportReport {
        out: opts.out.clone(),
        frames_written: opts.count,
        bytes_written: bytes,
        wall_seconds: t.elapsed().as_secs_f64(),
        meta,
        schedule: opts.schedule.name(),
    })
}
