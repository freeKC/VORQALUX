//! `decode-frames DIR --store DIR` : rejoue un dossier d'images dans le démodulateur puis le
//! récepteur persistant ; finalise si le fichier est complet.
//!
//! Deux formats (voir [`crate::framedir`]) : PNG d'un `export-frames` (horodatages dérivés d'une
//! cadence DÉCLARÉE, `--fps` ou `frames.json`), ou enregistrement de l'enregistreur d'images du
//! récepteur Android (PGM `P5` + `frames.jsonl`, horodatages capteur quand ils sont présents).
//! Le rapport indique l'origine des horodatages ; un rejeu n'est jamais une mesure de débit.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::Serialize;
use vq_phy::demod::{DemodConfig, Demodulator};
use vq_phy::frame::TimestampOrigin;
use vq_rx::Limits;

use crate::common::{hex, CliError, IoCtx};
use crate::export::{FramesMeta, FRAMES_META};
use crate::framedir::{FrameDir, FrameFormat, Next};
use crate::optical::{ingest_report, OpticalStats};
use crate::rxdrive::{FinalCheck, LaneStats, RxCounters, RxDriver};
use crate::trace::Trace;

/// Paramètres du rejeu.
#[derive(Debug, Clone)]
pub struct DecodeOptions {
    pub dir: PathBuf,
    pub store: PathBuf,
    /// Cadence déclarée ; `None` : celle de `frames.json`, sinon 60 i/s.
    pub fps: Option<f64>,
    pub trace: Option<PathBuf>,
    /// Affiche une ligne de progression toutes les N images (0 : jamais).
    pub progress_every: u64,
}

/// Rapport du rejeu.
#[derive(Debug, Clone, Serialize)]
pub struct DecodeReport {
    pub source: String,
    /// `png` (export-frames) ou `pgm` (enregistreur d'images du récepteur).
    pub input_format: FrameFormat,
    /// Images dont l'horodatage vient du capteur (index `frames.jsonl`) ; les autres sont
    /// dérivés de la cadence déclarée.
    pub frames_sensor_timestamp: u64,
    /// Lignes de `frames.jsonl` ignorées (JSON invalide, nom de fichier refusé).
    pub index_problems: Vec<String>,
    pub frames_total: usize,
    pub frames_decoded: u64,
    pub frames_unreadable: u64,
    pub declared_fps: f64,
    pub optical: OpticalStats,
    pub lanes: Vec<LaneStats>,
    pub rx: RxCounters,
    /// C du manifeste de la session active ; `null` si aucun manifeste n'a été confirmé.
    pub chunk_count: Option<u32>,
    pub verified_chunks: u32,
    pub verified_bytes: u64,
    /// Taille annoncée par le manifeste de la session active ; `null` si aucun manifeste n'a
    /// été confirmé (0 est une taille légitime : fichier vide).
    pub file_size: Option<u64>,
    pub resumed: bool,
    pub verified_at_resume: u32,
    pub complete: bool,
    pub final_file: Option<FinalCheck>,
    pub sha_match: Option<bool>,
    pub wall_seconds: f64,
    /// PASS, FAIL, INCOMPLETE (images épuisées), REFUSED (manifeste refusé) ou SUSPENDED.
    pub status: String,
    /// Motif quand la réception ne pouvait plus progresser (REFUSED, SUSPENDED).
    pub blocked_reason: Option<String>,
}

fn read_meta(dir: &Path) -> Option<FramesMeta> {
    let s = std::fs::read_to_string(dir.join(FRAMES_META)).ok()?;
    serde_json::from_str(&s).ok()
}

pub fn run(opts: &DecodeOptions, out: &mut dyn Write) -> Result<DecodeReport, CliError> {
    let t = Instant::now();
    let fps = opts
        .fps
        .or_else(|| read_meta(&opts.dir).map(|m| f64::from(m.refresh_hz)))
        .unwrap_or(60.0);
    let mut frames = FrameDir::open(&opts.dir, fps)?;
    let format = frames.format();
    let frames_total = frames.len();
    let mut trace = Trace::open(opts.trace.as_deref(), "replay", "P0", 0)?;
    let mut start = trace.record("start");
    start.reason = Some(match format {
        FrameFormat::Png => format!(
            "rejeu de {frames_total} PNG, cadence déclarée {fps} i/s (horodatages dérivés, pas mesurés)"
        ),
        FrameFormat::Pgm => format!(
            "rejeu de {frames_total} images PGM enregistrées par le récepteur (horodatages capteur              de frames.jsonl ; à défaut, cadence déclarée {fps} i/s)"
        ),
    });
    trace.write(&start)?;

    let mut driver = RxDriver::open(&opts.store, Limits::default(), None)?;
    let mut demod = Demodulator::new(DemodConfig::default());
    let mut stats = OpticalStats::new();
    let mut unreadable = 0u64;
    let mut decoded = 0u64;
    let mut sensor_ts = 0u64;
    // Horloge du récepteur : millisecondes depuis la première image horodatée.
    let mut t0_ns: Option<u64> = None;
    // Horodatage de la dernière image depuis la première (capteur ou cadence déclarée) :
    // champ `sim_time_ns` des lignes de la trace du rejeu.
    let mut frame_time_ns: Option<u64> = None;
    loop {
        let frame = match frames.next_frame()? {
            Next::Frame(f) => f,
            Next::End => break,
            // Un fichier illisible consomme son créneau ; on le compte et on continue.
            Next::Unreadable { .. } => {
                unreadable += 1;
                continue;
            }
        };
        let meta = &frame.meta;
        if decoded == 0 {
            // Relevé initial de l'entonnoir, avant la première image démodulée.
            let snap = driver.rx.snapshot();
            let mut r = trace.record("progress");
            r.frame_id = Some(meta.seq);
            r.sim_time_ns = meta.timestamp.map(|_| 0);
            r.packets_valid = Some(0);
            r.unique_symbols = Some(snap.counters.symbols_unique);
            r.duplicate_symbols = Some(snap.counters.symbols_duplicate);
            r.verified_bytes = Some(snap.verified_bytes);
            r.partial_chunks = Some(snap.chunks.partial);
            r.verified_chunks = Some(snap.chunks.verified);
            r.rs_failures = Some(0);
            r.funnel = Some(driver.funnel(&snap, Some(&stats.phy_counters(unreadable))));
            trace.write(&r)?;
        }
        let report = demod.decode_capture(&frame.plane, meta);
        decoded += 1;
        if let Some(ts) = meta.timestamp {
            if ts.origin == TimestampOrigin::SourceMonotonic {
                sensor_ts += 1;
            }
            let base = *t0_ns.get_or_insert(ts.ns);
            frame_time_ns = Some(ts.ns.saturating_sub(base));
            driver.rx.set_time(ts.ns.saturating_sub(base) / 1_000_000);
        }
        if ingest_report(&mut driver, &report, &mut stats)? {
            let mut r = trace.record("lock");
            r.frame_id = Some(meta.seq);
            r.sim_time_ns = frame_time_ns;
            trace.write(&r)?;
        }
        driver.rx.poll()?;
        if opts.progress_every > 0 && decoded % opts.progress_every == 0 {
            let (v, c) = driver.verified();
            writeln!(
                out,
                "[rejeu] image {decoded}/{frames_total} : verrouillées {}, paquets CRC valides {}, chunks vérifiés {v}/{c}",
                stats.locked,
                stats.crc_ok_total()
            )
            .ctx("sortie standard")?;
            let snap = driver.rx.snapshot();
            let mut r = trace.record("progress");
            r.frame_id = Some(meta.seq);
            r.packets_valid = Some(stats.crc_ok_total());
            r.unique_symbols = Some(snap.counters.symbols_unique);
            r.duplicate_symbols = Some(snap.counters.symbols_duplicate);
            r.verified_bytes = Some(snap.verified_bytes);
            r.partial_chunks = Some(snap.chunks.partial);
            r.verified_chunks = Some(snap.chunks.verified);
            r.rs_failures = Some(stats.rs_failures_total());
            r.disk_temp_bytes = Some(snap.temp_disk_bytes);
            r.sim_time_ns = frame_time_ns;
            r.funnel = Some(driver.funnel(&snap, Some(&stats.phy_counters(unreadable))));
            trace.write(&r)?;
            let mut t = trace.record("tiles");
            t.frame_id = Some(meta.seq);
            t.sim_time_ns = frame_time_ns;
            t.tiles = Some(stats.tiles_view());
            trace.write(&t)?;
        }
        if driver.is_complete() {
            break;
        }
    }
    let final_file = driver.finish()?;
    let snap = driver.rx.snapshot();
    let complete = final_file.is_some();
    let sha_match = final_file.as_ref().map(|f| f.sha256 == f.manifest_sha256);
    let blocked = if complete { None } else { driver.blocked() };
    let status = match (sha_match, &blocked) {
        (Some(true), _) => "PASS",
        (Some(false), _) => "FAIL",
        (None, Some(b)) => b.status(),
        (None, None) => "INCOMPLETE",
    };
    // Valeurs du manifeste de la session active, inconnues (null) sans manifeste confirmé.
    let manifest = snap.manifest.as_ref();
    if decoded > 0 {
        let mut t = trace.record("tiles");
        t.sim_time_ns = frame_time_ns;
        t.tiles = Some(stats.tiles_view());
        trace.write(&t)?;
    }
    let mut end = trace.record(if status == "PASS" { "complete" } else { "fail" });
    end.sim_time_ns = frame_time_ns;
    end.rs_failures = Some(stats.rs_failures_total());
    end.funnel = Some(driver.funnel(&snap, Some(&stats.phy_counters(unreadable))));
    end.verified_bytes = Some(snap.verified_bytes);
    end.verified_chunks = Some(snap.chunks.verified);
    end.partial_chunks = Some(snap.chunks.partial);
    end.packets_valid = Some(stats.crc_ok_total());
    end.size = manifest.map(|m| m.file_size);
    end.expected_sha256 = manifest.map(|m| hex(&m.file_sha256));
    end.actual_sha256 = final_file.as_ref().map(|f| f.sha256.clone());
    end.status = Some(if status == "PASS" { "PASS" } else { "FAIL" }.into());
    if !complete {
        end.reason = Some(match &blocked {
            Some(b) => b.reason().to_string(),
            None => "images épuisées avant la fin du transfert".into(),
        });
    }
    trace.write(&end)?;
    trace.flush()?;
    Ok(DecodeReport {
        source: match format {
            FrameFormat::Png => {
                "rejeu de fichiers PNG (cadence déclarée, pas une capture matérielle mesurée)"
            }
            FrameFormat::Pgm => {
                "rejeu d'images caméra enregistrées par le récepteur (PGM + frames.jsonl) ;                  décodage refait sur ce PC, pas une mesure du téléphone"
            }
        }
        .into(),
        input_format: format,
        frames_sensor_timestamp: sensor_ts,
        index_problems: frames.index_problems.clone(),
        frames_total,
        frames_decoded: decoded,
        frames_unreadable: unreadable,
        declared_fps: fps,
        lanes: driver.lanes.to_vec(),
        rx: RxCounters::of(&driver.rx),
        chunk_count: manifest.map(|m| m.chunk_count),
        verified_chunks: snap.chunks.verified,
        verified_bytes: snap.verified_bytes,
        file_size: manifest.map(|m| m.file_size),
        resumed: driver.resumed,
        verified_at_resume: driver.verified_at_resume,
        complete,
        final_file,
        sha_match,
        wall_seconds: t.elapsed().as_secs_f64(),
        status: status.into(),
        blocked_reason: blocked.map(|b| b.reason().to_string()),
        optical: stats,
    })
}
