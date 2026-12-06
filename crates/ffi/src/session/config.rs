//! Configuration JSON de `nativeCreate`.
//!
//! Champs (tous facultatifs ; un champ inconnu est refusé pour qu'une faute de frappe ne passe
//! pas inaperçue) :
//!
//! | Champ | Type | Défaut | Rôle |
//! |---|---|---|---|
//! | `max_file_size_bytes` | entier | 100 Gio | taille de fichier maximale acceptée (manifeste plus grand refusé avant toute écriture) |
//! | `disk_budget_bytes` | entier ou null | null | plafond disque : `confirm` refuse si taille + temporaires dépasse ce budget |
//! | `temp_cap_bytes` | entier ou null | null (1,5·S + 64 Mio) | plafond des données temporaires d'une session |
//! | `decode_threads` | 0, 1 ou 2 | 2 | threads de décodage RaptorQ/Merkle de vq-rx (0 : synchrone sur le thread de réception) |
//! | `demod_threads` | 0..=16 | 0 | 0 : démodulation séquentielle sur le thread appelant ; N ≥ 1 : tuiles réparties sur un pool dédié de N threads |
//! | `backlog_frames` | 1..=64 | 8 | images démodulées en attente d'ingestion au plus (file bornée ; au-delà, les paquets de l'image sont abandonnés et comptés) |
//! | `auto_finalize` | booléen | true | le thread de réception lance le SHA-256 final et la publication dès que tous les chunks sont vérifiés |
//! | `reverify_on_open` | booléen | false | revérifie chaque chunk VERIFIED (relecture + preuve) à la reprise d'une session |
//! | `fsync_interval_ms` | entier ou null | null (1000) | intervalle des fsync par lots du magasin de symboles |
//! | `trace_packets` | booléen | true | pendant une trace JSONL seulement : ligne `packets` par seconde (paquets de données distincts et recaptures par voie, mémoire bornée) ; false la désactive |

use serde::Deserialize;
use vq_rx::Limits;

use super::error::FfiError;

/// Bornes de `demod_threads` et `backlog_frames`.
pub const MAX_DEMOD_THREADS: usize = 16;
pub const MAX_BACKLOG_FRAMES: usize = 64;

/// Configuration validée d'une session native.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    pub max_file_size_bytes: u64,
    pub disk_budget_bytes: Option<u64>,
    pub temp_cap_bytes: Option<u64>,
    pub decode_threads: usize,
    pub demod_threads: usize,
    pub backlog_frames: usize,
    pub auto_finalize: bool,
    pub reverify_on_open: bool,
    pub fsync_interval_ms: Option<u64>,
    /// Ligne de trace `packets` (identité des paquets reçus par seconde), active seulement
    /// pendant une trace.
    pub trace_packets: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            max_file_size_bytes: Limits::default().max_file_size,
            disk_budget_bytes: None,
            temp_cap_bytes: None,
            decode_threads: 2,
            demod_threads: 0,
            backlog_frames: 8,
            auto_finalize: true,
            reverify_on_open: false,
            fsync_interval_ms: None,
            trace_packets: true,
        }
    }
}

impl Config {
    /// Analyse et valide `json` ; une chaîne vide (ou d'espaces) donne la configuration par
    /// défaut.
    pub fn parse(json: &str) -> Result<Config, FfiError> {
        let cfg: Config = if json.trim().is_empty() {
            Config::default()
        } else {
            serde_json::from_str(json).map_err(|e| {
                FfiError::InvalidArgument(format!("configuration JSON invalide : {e}"))
            })?
        };
        cfg.validate()?;
        Ok(cfg)
    }

    fn validate(&self) -> Result<(), FfiError> {
        if self.decode_threads > 2 {
            return Err(FfiError::InvalidArgument(
                "decode_threads doit valoir 0, 1 ou 2".into(),
            ));
        }
        if self.demod_threads > MAX_DEMOD_THREADS {
            return Err(FfiError::InvalidArgument(format!(
                "demod_threads hors de 0..={MAX_DEMOD_THREADS}"
            )));
        }
        if !(1..=MAX_BACKLOG_FRAMES).contains(&self.backlog_frames) {
            return Err(FfiError::InvalidArgument(format!(
                "backlog_frames hors de 1..={MAX_BACKLOG_FRAMES}"
            )));
        }
        if self.max_file_size_bytes == 0 {
            return Err(FfiError::InvalidArgument(
                "max_file_size_bytes doit être > 0".into(),
            ));
        }
        if self.fsync_interval_ms == Some(0) {
            return Err(FfiError::InvalidArgument(
                "fsync_interval_ms doit être > 0".into(),
            ));
        }
        self.limits()
            .validate()
            .map_err(|e| FfiError::InvalidArgument(e.to_string()))
    }

    /// Limites du récepteur correspondantes.
    pub fn limits(&self) -> Limits {
        let mut l = Limits {
            max_file_size: self.max_file_size_bytes,
            worker_threads: self.decode_threads,
            temp_cap: self.temp_cap_bytes,
            disk_budget: self.disk_budget_bytes,
            reverify_on_open: self.reverify_on_open,
            ..Limits::default()
        };
        if let Some(ms) = self.fsync_interval_ms {
            l.fsync_interval_ms = ms;
        }
        l
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_braces_give_defaults() {
        assert_eq!(Config::parse("").unwrap(), Config::default());
        assert_eq!(Config::parse(" {} ").unwrap(), Config::default());
    }

    #[test]
    fn fields_are_applied_and_checked() {
        let c = Config::parse(
            r#"{"max_file_size_bytes": 1000, "disk_budget_bytes": 5000, "decode_threads": 1, "demod_threads": 4}"#,
        )
        .unwrap();
        let l = c.limits();
        assert_eq!(
            (l.max_file_size, l.disk_budget, l.worker_threads),
            (1000, Some(5000), 1)
        );
        assert_eq!(c.demod_threads, 4);
        assert!(
            c.trace_packets,
            "actif par défaut (pendant une trace seulement)"
        );
        assert!(
            !Config::parse(r#"{"trace_packets": false}"#)
                .unwrap()
                .trace_packets
        );
        for bad in [
            r#"{"decode_threads": 3}"#,
            r#"{"demod_threads": 17}"#,
            r#"{"backlog_frames": 0}"#,
            r#"{"max_file_size_bytes": 0}"#,
            r#"{"unknown": 1}"#,
            r#"{"decode_threads": -1}"#,
            "pas du json",
        ] {
            let e = Config::parse(bad).unwrap_err();
            assert_eq!(e.code(), "INVALID_ARGUMENT", "{bad}");
        }
    }
}
