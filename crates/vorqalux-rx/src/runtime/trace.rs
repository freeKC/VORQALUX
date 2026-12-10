//! Journal de diagnostic local JSONL (BENCHMARK.md « Traces minimales JSONL » et
//! QUALIFICATION_V3.md, champs V2).
//!
//! Une ligne par événement (`start`, `lock`, `progress`, `tiles`, `packets`, `pause`, `resume`,
//! `complete`, `fail`). `tiles` est une extension de ce projet, absente de la liste de
//! BENCHMARK.md : une ligne par seconde, émise juste après la ligne `progress` de la même
//! seconde, qui porte les compteurs cumulés par tuile et par voie (champ `tiles`) et seulement
//! l'identification (run, instant, `frame_id`, pose, manifeste) : ses compteurs de progression
//! valent `null` ([`TraceRecord::tiles_line`]), pour qu'une agrégation qui ne filtre pas sur
//! `event` ne compte rien deux fois. Chaque ligne porte la pose (`exposure_ns`), l'ISO et la
//! durée d'image de la dernière image démodulée (`null` avant la première). Chaque champ de la
//! liste minimale est toujours présent ; une grandeur non mesurée vaut `null`.
//!
//! Entonnoir (docs/TRACE_FUNNEL.md §6.1) : le champ `funnel` porte le relevé cumulé complet
//! ([`vq_rx::Funnel`]) dans les lignes `progress` sans voie (`lane = null`, ligne finale d'arrêt
//! comprise) et dans les lignes `complete` et `fail` ; il vaut `null` partout ailleurs (lignes
//! `progress` par voie, `tiles`, `packets`, `start`, `lock`, `pause`, `resume`).
//!
//! `packets` (extension, configuration `trace_packets`, active par défaut pendant une trace) :
//! une ligne par seconde, juste après la ligne `tiles`, qui porte dans le champ `packets` les
//! paquets remis au récepteur pendant la fenêtre `[window_start_ns, window_end_ns)` (instants
//! d'ingestion) : par voie, paquets de données, identités (bloc, ESI, fragment) distinctes et,
//! parmi elles, absentes de la fenêtre précédente, recaptures, non classés (plafond d'identités
//! atteint), manifeste, bourrage, refusés. Comme
//! `tiles`, ses compteurs de progression valent `null` ([`TraceRecord::packets_line`]).
//!
//! `source` vaut `"materiel"` : les images viennent de l'appelant (caméra réelle
//! dans l'application). Ni le contenu des fichiers ni les chemins ne sont journalisés. Le
//! fichier n'est écrit que localement, à l'endroit choisi par l'application.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use vq_rx::Funnel;

use super::error::FfiError;
use super::funnel::PacketsView;
use super::telemetry::TileView;

/// Révision du code si l'environnement de compilation la fournit, sinon `null`.
pub const GIT_COMMIT: Option<&str> = option_env!("VORQALUX_GIT_COMMIT");

/// Raisons d'abandon d'images, cumulées depuis l'ouverture du handle.
#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq, Eq)]
pub struct DropReasons {
    /// Une autre démodulation était en cours.
    pub busy: u64,
    /// File d'ingestion pleine (paquets de l'image abandonnés).
    pub backlog_full: u64,
    /// Entrée refusée (géométrie ou tampon).
    pub invalid_input: u64,
    /// Réception en pause.
    pub paused: u64,
    /// Intervalles manquants déduits des horodatages capteur et de la durée de frame.
    pub timestamp_gaps: u64,
}

/// Une ligne de trace.
#[derive(Debug, Clone, Default, Serialize)]
pub struct TraceRecord {
    // --- Liste minimale (BENCHMARK.md) ---
    pub run_id: String,
    pub monotonic_ns: u64,
    pub utc: Option<String>,
    pub git_commit: Option<String>,
    pub profile: String,
    pub source: String,
    pub event: String,
    pub lane: Option<String>,
    pub frame_id: Option<u64>,
    pub fps_effective: Option<f64>,
    pub packets_valid: Option<u64>,
    pub unique_symbols: Option<u64>,
    pub duplicate_symbols: Option<u64>,
    pub verified_bytes: Option<u64>,
    pub partial_chunks: Option<u32>,
    pub verified_chunks: Option<u32>,
    pub rs_failures: Option<u64>,
    pub dropped_frames: Option<u64>,
    pub rss_bytes: Option<u64>,
    pub disk_temp_bytes: Option<u64>,
    pub thermal_status: Option<String>,
    pub cpu_time_ns: Option<u64>,
    // --- Champs V2 (QUALIFICATION_V3.md) ---
    pub source_kind: String,
    pub source_id: Option<String>,
    pub clock_id: Option<u64>,
    pub codec_hint: Option<String>,
    pub actual_pixel_format: Option<String>,
    pub exposure_ns: Option<u64>,
    /// ISO (`SENSOR_SENSITIVITY`) et durée d'image de la dernière image démodulée.
    pub iso: Option<u32>,
    pub frame_duration_ns: Option<u64>,
    pub readout_skew_ns: Option<u64>,
    pub roi_width: Option<u32>,
    pub roi_height: Option<u32>,
    pub estimated_cell_pitch: Option<f64>,
    pub active_lanes: Option<String>,
    pub time_to_lock_ms: Option<u64>,
    pub time_to_relock_ms: Option<u64>,
    pub recovered_tile_count: Option<u32>,
    pub cache_verified_bytes: Option<u64>,
    pub optical_verified_bytes: Option<u64>,
    pub catalog_bytes: Option<u64>,
    pub repair_degree: Option<u32>,
    pub repair_io_bytes: Option<u64>,
    pub rank_proxy: Option<f64>,
    pub energy_joules: Option<f64>,
    pub fec_profile: Option<String>,
    pub mode: String,
    pub drop_reasons: Option<DropReasons>,
    /// Événement `tiles` : cumul par tuile et par voie (B, H, V, D) ; `null` ailleurs.
    pub tiles: Option<Vec<TileView>>,
    /// Entonnoir cumulé (docs/TRACE_FUNNEL.md) : lignes `progress` sans voie, `complete`,
    /// `fail` ; `null` ailleurs.
    pub funnel: Option<Funnel>,
    /// Événement `packets` : paquets distincts et recaptures par voie sur la fenêtre ; `null`
    /// ailleurs.
    pub packets: Option<PacketsView>,
    // --- Résultat (événements complete / fail) ---
    pub manifest_id: Option<String>,
    pub size: Option<u64>,
    pub expected_sha256: Option<String>,
    pub actual_sha256: Option<String>,
    pub status: Option<String>,
    pub reason: Option<String>,
}

impl TraceRecord {
    /// Ligne `tiles` tirée de la ligne `progress` `base` de la même seconde : identification,
    /// instant, image, pose et manifeste repris ; compteurs de progression à `null`.
    pub fn tiles_line(base: &TraceRecord, tiles: Vec<TileView>) -> TraceRecord {
        TraceRecord {
            tiles: Some(tiles),
            ..TraceRecord::identification(base, "tiles")
        }
    }

    /// Ligne `packets` tirée de la ligne `progress` `base` de la même seconde, comme
    /// [`TraceRecord::tiles_line`].
    pub fn packets_line(base: &TraceRecord, packets: PacketsView) -> TraceRecord {
        TraceRecord {
            packets: Some(packets),
            ..TraceRecord::identification(base, "packets")
        }
    }

    /// Identification, instant, image, pose et manifeste de `base` ; tout le reste à `null`.
    fn identification(base: &TraceRecord, event: &str) -> TraceRecord {
        TraceRecord {
            run_id: base.run_id.clone(),
            monotonic_ns: base.monotonic_ns,
            utc: base.utc.clone(),
            git_commit: base.git_commit.clone(),
            profile: base.profile.clone(),
            source: base.source.clone(),
            event: event.into(),
            frame_id: base.frame_id,
            source_kind: base.source_kind.clone(),
            source_id: base.source_id.clone(),
            clock_id: base.clock_id,
            codec_hint: base.codec_hint.clone(),
            exposure_ns: base.exposure_ns,
            iso: base.iso,
            frame_duration_ns: base.frame_duration_ns,
            readout_skew_ns: base.readout_skew_ns,
            roi_width: base.roi_width,
            roi_height: base.roi_height,
            fec_profile: base.fec_profile.clone(),
            mode: base.mode.clone(),
            manifest_id: base.manifest_id.clone(),
            ..TraceRecord::default()
        }
    }
}

/// Écrivain de trace ouvert par `nativeStartTrace`.
pub struct TraceWriter {
    out: BufWriter<File>,
    run_id: String,
    /// Lignes écrites.
    pub lines: u64,
}

impl TraceWriter {
    /// Crée (ou remplace) le fichier `path`.
    pub fn create(path: &Path) -> Result<TraceWriter, FfiError> {
        let file = File::create(path).map_err(|e| FfiError::io("création de la trace", e))?;
        let launch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        Ok(TraceWriter {
            out: BufWriter::new(file),
            // Identifiant local : processus et instant de démarrage, aucune donnée personnelle.
            run_id: format!("rx-{}-{launch:x}", std::process::id()),
            lines: 0,
        })
    }

    pub fn run_id(&self) -> &str {
        &self.run_id
    }

    /// Enregistrement pré-rempli pour `event`.
    pub fn record(&self, event: &str, monotonic_ns: u64) -> TraceRecord {
        TraceRecord {
            run_id: self.run_id.clone(),
            monotonic_ns,
            git_commit: GIT_COMMIT.map(str::to_owned),
            profile: "P0".into(),
            source: "materiel".into(),
            event: event.into(),
            source_kind: "phone_camera".into(),
            codec_hint: Some("raw".into()),
            fec_profile: Some("V1 RS(96,60)+CRC32C, RaptorQ RFC 6330 T=256".into()),
            mode: "strict".into(),
            ..TraceRecord::default()
        }
    }

    /// Écrit une ligne. Une erreur d'écriture est remontée (une trace tronquée en silence ferait
    /// croire à un run plus court).
    pub fn write(&mut self, rec: &TraceRecord) -> Result<(), FfiError> {
        serde_json::to_writer(&mut self.out, rec)
            .map_err(|e| FfiError::io("écriture de la trace", e.into()))?;
        self.out
            .write_all(b"\n")
            .map_err(|e| FfiError::io("écriture de la trace", e))?;
        self.lines += 1;
        Ok(())
    }

    pub fn flush(&mut self) -> Result<(), FfiError> {
        self.out
            .flush()
            .map_err(|e| FfiError::io("écriture de la trace", e))
    }
}

/// Champs obligatoires de la liste minimale (tests de conformité).
pub const REQUIRED_FIELDS: [&str; 22] = [
    "run_id",
    "monotonic_ns",
    "utc",
    "git_commit",
    "profile",
    "source",
    "event",
    "lane",
    "frame_id",
    "fps_effective",
    "packets_valid",
    "unique_symbols",
    "duplicate_symbols",
    "verified_bytes",
    "partial_chunks",
    "verified_chunks",
    "rs_failures",
    "dropped_frames",
    "rss_bytes",
    "disk_temp_bytes",
    "thermal_status",
    "cpu_time_ns",
];

/// Statut thermique Android (`PowerManager.THERMAL_STATUS_*`) en texte.
pub fn thermal_name(status: i32) -> Option<&'static str> {
    Some(match status {
        0 => "none",
        1 => "light",
        2 => "moderate",
        3 => "severe",
        4 => "critical",
        5 => "emergency",
        6 => "shutdown",
        _ => return None,
    })
}
