//! Traces JSONL (BENCHMARK.md, « Traces minimales JSONL »).
//!
//! Une ligne par événement ou intervalle. Chaque champ de la liste minimale est toujours
//! présent ; un champ que la CLI ne sait pas mesurer vaut `null`, jamais une valeur inventée.
//! `source` vaut toujours `"simulation"` : ni le transport logique ni le canal synthétique ne
//! sont des mesures matérielles. Le contenu des fichiers et les chemins ne sont pas journalisés.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use vorqalux_rx::runtime::funnel::PacketsView;
use vq_rx::Funnel;

use crate::common::{CliError, IoCtx};
use crate::optical::TileCounts;

/// Révision du code, si l'environnement de compilation la fournit (le dépôt n'est pas
/// forcément un dépôt git : `null` sinon).
pub const GIT_COMMIT: Option<&str> = option_env!("VORQALUX_GIT_COMMIT");

/// Une ligne de trace.
#[derive(Debug, Clone, Default, Serialize)]
pub struct TraceRecord {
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
    // --- Champs additionnels (hors liste minimale) ---
    /// `logical` ou `optical-sim`.
    pub mode: String,
    /// Temps simulé depuis la première capture ou le premier slot (ns), distinct de l'horloge
    /// murale `monotonic_ns`.
    pub sim_time_ns: Option<u64>,
    pub expected_sha256: Option<String>,
    pub actual_sha256: Option<String>,
    pub size: Option<u64>,
    /// PASS / FAIL / NOT_RUN (événements `complete` et `fail`).
    pub status: Option<String>,
    pub reason: Option<String>,
    /// Entonnoir de débits (docs/TRACE_FUNNEL.md §6.1) : présent dans les lignes `progress`
    /// sans voie et dans les lignes `complete` / `fail`, `null` ailleurs. Les champs PHY sont
    /// remplis quand la commande démodule (`sim`, `decode-frames`), `null` en `logical`.
    pub funnel: Option<Funnel>,
    /// Événement `tiles` : cumul par tuile et par voie (B, H, V, D), même forme que la trace du
    /// récepteur Android ; `null` ailleurs.
    pub tiles: Option<Vec<TileCounts>>,
    /// Événement `packets` (`sim`) : paquets de données distincts, vus pour la première fois
    /// et recaptures, par voie et par fenêtre, même forme que la trace du récepteur Android
    /// (même fenêtre, `vorqalux_rx::runtime::funnel::PacketWindow`) ; bornes de la fenêtre sur
    /// l'horloge de la trace qui l'écrit (`sim_time_ns` pour `sim`) ; `null` ailleurs.
    pub packets: Option<PacketsView>,
}

/// Écrivain de trace ; inactif si aucun fichier n'est demandé.
pub struct Trace {
    out: Option<BufWriter<File>>,
    run_id: String,
    mode: String,
    profile: String,
    start: Instant,
}

impl Trace {
    /// Ouvre (ou non) le fichier de trace. `run_id` combine le mode, la graine, le processus et
    /// l'instant de lancement : unique sans révéler de donnée personnelle.
    pub fn open(
        path: Option<&Path>,
        mode: &str,
        profile: &str,
        seed: u64,
    ) -> Result<Trace, CliError> {
        let out = match path {
            Some(p) => Some(BufWriter::new(
                File::create(p).ctx(format!("création de la trace {}", p.display()))?,
            )),
            None => None,
        };
        let launch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        Ok(Trace {
            out,
            run_id: format!("{mode}-{seed:x}-{}-{launch:x}", std::process::id()),
            mode: mode.into(),
            profile: profile.into(),
            start: Instant::now(),
        })
    }

    pub fn run_id(&self) -> &str {
        &self.run_id
    }

    /// Enregistrement pré-rempli (identité du run, horloge murale) pour l'événement `event`.
    pub fn record(&self, event: &str) -> TraceRecord {
        TraceRecord {
            run_id: self.run_id.clone(),
            monotonic_ns: u64::try_from(self.start.elapsed().as_nanos()).unwrap_or(u64::MAX),
            git_commit: GIT_COMMIT.map(str::to_owned),
            profile: self.profile.clone(),
            source: "simulation".into(),
            event: event.into(),
            mode: self.mode.clone(),
            ..TraceRecord::default()
        }
    }

    /// Écrit une ligne. Une erreur d'écriture est remontée : une trace tronquée en silence
    /// ferait croire à un run plus court.
    pub fn write(&mut self, rec: &TraceRecord) -> Result<(), CliError> {
        if let Some(out) = self.out.as_mut() {
            serde_json::to_writer(&mut *out, rec)?;
            out.write_all(b"\n").ctx("écriture de la trace")?;
        }
        Ok(())
    }

    pub fn flush(&mut self) -> Result<(), CliError> {
        if let Some(out) = self.out.as_mut() {
            out.flush().ctx("écriture de la trace")?;
        }
        Ok(())
    }
}

/// Champs obligatoires de la liste minimale (utilisé par les tests de conformité de trace).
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_has_all_required_fields_and_nulls() {
        let t = Trace::open(None, "logical", "P0", 1).unwrap();
        let v = serde_json::to_value(t.record("start")).unwrap();
        let obj = v.as_object().unwrap();
        for f in REQUIRED_FIELDS {
            assert!(obj.contains_key(f), "champ {f} absent");
        }
        assert_eq!(obj["source"], "simulation");
        assert!(obj["thermal_status"].is_null());
        assert!(obj["cpu_time_ns"].is_null());
    }
}
