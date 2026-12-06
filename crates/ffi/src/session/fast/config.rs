//! Configuration JSON de `nativeFastCreate` (session rapide FF1).
//!
//! Tous les champs sont facultatifs ; un champ inconnu est refusé (une faute de frappe ne passe
//! pas inaperçue). Chaîne vide ou `{}` : valeurs par défaut.
//!
//! | Champ | Type | Défaut | Rôle |
//! |---|---|---|---|
//! | `front_threads` | 1..=8 | 2 | fils de front (`vq-ff1-front-K`) |
//! | `ldpc_threads` | 1..=8 | 2 | fils LDPC (`vq-ff1-ldpc-K`) ; l'étalonnage a toujours 1 fil |
//! | `input_queue` | 1..=4096 | 3 | images en attente d'un fil de front (règle (1) au-delà) |
//! | `calib_queue` | 1..=64 | 4 | états clos en attente d'étalonnage |
//! | `ldpc_queue` | 1..=64 | 4 | états étalonnés en attente du LDPC |
//! | `degrade` | booléen | true | dégradation graduée (2) à (4) de l'ADR 0012 D6 |
//! | `skip_covered_backlog` | entier | 2 | règle (2) : images en attente à partir desquelles les observations couvertes sont sautées |
//! | `ldpc_cap_backlog` | entier | 2 | règle (3) : états en attente du LDPC à partir desquels les itérations sont plafonnées |
//! | `ldpc_capped_iterations` | ≥ 1 | 20 | règle (3) : plafond d'itérations |
//! | `register_every` | 1..=64 | 2 | recalage amorti : champ recalculé une image démodulée sur N |
//! | `tracking` | booléen | true | suivi des marqueurs par région |
//! | `back_tolerance` | 1..=65535 | 16 | recul du compteur d'état toléré (images hors d'ordre) avant une nouvelle époque ; un banc qui rejoue un extrait EN BOUCLE doit le ramener sous la longueur de l'extrait (4, comme `vq_fast_bench realtime`), sinon les états de chaque nouveau tour sont pris pour des observations en retard |
//! | `experimental_codes` | booléen | false | admet les codes EXPÉRIMENTAUX 4 à 6 (labo) |
//! | `pin_front`, `pin_calib`, `pin_ldpc` | liste de cœurs ou null | null | épinglage par étage (Android 64 bits) |
//! | `pin_mode` | `"per_thread"` ou `"set"` | `"per_thread"` | `per_thread` : le fil K de l'étage prend le cœur `liste[K mod n]` ; `set` : chaque fil de l'étage sur toute la liste |
//! | `cpu_probe` | booléen | true | relève le cœur de chaque image (`sched_getcpu`, début et fin de la démodulation) |
//! | `accept` | `"manual"` ou `"first"` | `"manual"` | consentement : `manual` attend `nativeFastConfirm` ; `first` confirme le premier manifeste valide qui passe les filtres |
//! | `expect_sha256` | 64 hex ou null | null | filtre : seul le manifeste de ce SHA-256 est confirmé (mode `first`) |
//! | `tag` | 16 hex ou null | null | filtre : seul le manifeste de cette étiquette est confirmé (mode `first`) |
//! | `max_file_size_bytes` | entier | 100 Gio | comme `nativeCreate` |
//! | `disk_budget_bytes` | entier ou null | null | comme `nativeCreate` |
//! | `temp_cap_bytes` | entier ou null | null | comme `nativeCreate` |
//! | `decode_threads` | 0, 1 ou 2 | 2 | fils RaptorQ/Merkle de `vq-rx` |
//! | `reverify_on_open` | booléen | false | comme `nativeCreate` |
//! | `fsync_interval_ms` | entier ou null | null (1000) | comme `nativeCreate` |
//! | `auto_finalize` | booléen | true | SHA-256 final et publication dès que tous les chunks sont prouvés |
//! | `fingerprint` | booléen | false | empreintes SHA-256 du décodage (mêmes définitions que `vq_fast_bench stages`) : identité PC / téléphone |
//! | `neighbor_eq` | booléen | false | EXPÉRIMENTAL (lot L8c) : égaliseur à voisinage aveugle avant l'étalonnage (`vq_fast::ff1::neighbor`, zones 8 × 5, fenêtre de 8 états) ; son coût s'ajoute à l'étage d'étalonnage |

use serde::Deserialize;
use vq_fast::ff1::realtime::{RealtimeConfig, DEFAULT_REGISTER_EVERY, MAX_THREADS};
use vq_fast::ff1::{Ff1CodeSet, NeighborEqConfig, TrackingOptions};
use vq_rx::ff1::ff1_limits;
use vq_rx::Limits;

use crate::session::error::FfiError;
use crate::session::util::parse_hex32;

/// Fenêtre W maximale du carrousel rapide (`vq_sched::MAX_FAST_WINDOW`, égalité vérifiée par
/// un test) : limites de `vq-rx` du profil rapide, comme `vorqalux fast-decode`.
pub const FAST_WINDOW: u32 = 128;

/// Plafond de la file d'entrée (images 4K : 8 Mio chacune).
pub const MAX_INPUT_QUEUE: usize = 4096;
/// Plafond des files d'étalonnage et LDPC (états).
pub const MAX_STATE_QUEUE: usize = 64;
/// Plafond de `register_every`.
pub const MAX_REGISTER_EVERY: u32 = 64;

/// Consentement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Accept {
    /// L'utilisateur confirme (`nativeFastConfirm`).
    Manual,
    /// Premier manifeste valide qui passe les filtres (`expect_sha256`, `tag`).
    First,
}

/// Épinglage d'un étage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PinMode {
    /// Un cœur par fil : le fil K prend `liste[K mod n]`.
    PerThread,
    /// Chaque fil de l'étage sur toute la liste.
    Set,
}

/// Configuration validée d'une session rapide.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct FastConfig {
    pub front_threads: usize,
    pub ldpc_threads: usize,
    pub input_queue: usize,
    pub calib_queue: usize,
    pub ldpc_queue: usize,
    pub degrade: bool,
    pub skip_covered_backlog: usize,
    pub ldpc_cap_backlog: usize,
    pub ldpc_capped_iterations: u32,
    pub register_every: u32,
    pub tracking: bool,
    pub back_tolerance: u32,
    pub experimental_codes: bool,
    pub pin_front: Option<Vec<usize>>,
    pub pin_calib: Option<Vec<usize>>,
    pub pin_ldpc: Option<Vec<usize>>,
    pub pin_mode: PinMode,
    pub cpu_probe: bool,
    pub accept: Accept,
    pub expect_sha256: Option<String>,
    pub tag: Option<String>,
    pub max_file_size_bytes: u64,
    pub disk_budget_bytes: Option<u64>,
    pub temp_cap_bytes: Option<u64>,
    pub decode_threads: usize,
    pub reverify_on_open: bool,
    pub fsync_interval_ms: Option<u64>,
    pub auto_finalize: bool,
    pub fingerprint: bool,
    pub neighbor_eq: bool,
}

impl Default for FastConfig {
    fn default() -> FastConfig {
        let rt = RealtimeConfig::default();
        FastConfig {
            front_threads: rt.front_threads,
            ldpc_threads: rt.ldpc_threads,
            input_queue: rt.input_queue,
            calib_queue: rt.calib_queue,
            ldpc_queue: rt.ldpc_queue,
            degrade: rt.degrade,
            skip_covered_backlog: rt.skip_covered_backlog,
            ldpc_cap_backlog: rt.ldpc_cap_backlog,
            ldpc_capped_iterations: rt.ldpc_capped_iterations,
            register_every: DEFAULT_REGISTER_EVERY,
            tracking: true,
            back_tolerance: rt.receiver.back_tolerance,
            experimental_codes: false,
            pin_front: None,
            pin_calib: None,
            pin_ldpc: None,
            pin_mode: PinMode::PerThread,
            cpu_probe: true,
            accept: Accept::Manual,
            expect_sha256: None,
            tag: None,
            max_file_size_bytes: Limits::default().max_file_size,
            disk_budget_bytes: None,
            temp_cap_bytes: None,
            decode_threads: 2,
            reverify_on_open: false,
            fsync_interval_ms: None,
            auto_finalize: true,
            fingerprint: false,
            neighbor_eq: false,
        }
    }
}

fn bad(msg: impl Into<String>) -> FfiError {
    FfiError::InvalidArgument(msg.into())
}

impl FastConfig {
    /// Analyse et valide `json` ; chaîne vide (ou d'espaces) : défauts.
    pub fn parse(json: &str) -> Result<FastConfig, FfiError> {
        let cfg: FastConfig = if json.trim().is_empty() {
            FastConfig::default()
        } else {
            serde_json::from_str(json)
                .map_err(|e| bad(format!("configuration JSON invalide : {e}")))?
        };
        cfg.validate()?;
        Ok(cfg)
    }

    fn validate(&self) -> Result<(), FfiError> {
        let t = 1..=MAX_THREADS;
        if !t.contains(&self.front_threads) || !t.contains(&self.ldpc_threads) {
            return Err(bad(format!(
                "front_threads et ldpc_threads : 1 à {MAX_THREADS}"
            )));
        }
        if !(1..=MAX_INPUT_QUEUE).contains(&self.input_queue) {
            return Err(bad(format!("input_queue hors de 1..={MAX_INPUT_QUEUE}")));
        }
        for (n, v) in [
            ("calib_queue", self.calib_queue),
            ("ldpc_queue", self.ldpc_queue),
        ] {
            if !(1..=MAX_STATE_QUEUE).contains(&v) {
                return Err(bad(format!("{n} hors de 1..={MAX_STATE_QUEUE}")));
            }
        }
        if self.ldpc_capped_iterations == 0 {
            return Err(bad("ldpc_capped_iterations doit être ≥ 1"));
        }
        if !(1..=u32::from(u16::MAX)).contains(&self.back_tolerance) {
            return Err(bad("back_tolerance hors de 1..=65535"));
        }
        if !(1..=MAX_REGISTER_EVERY).contains(&self.register_every) {
            return Err(bad(format!(
                "register_every hors de 1..={MAX_REGISTER_EVERY}"
            )));
        }
        for (n, l) in [
            ("pin_front", &self.pin_front),
            ("pin_calib", &self.pin_calib),
            ("pin_ldpc", &self.pin_ldpc),
        ] {
            if let Some(l) = l {
                if l.is_empty() || l.len() > 64 {
                    return Err(bad(format!("{n} : 1 à 64 cœurs")));
                }
                if let Some(c) = l.iter().find(|&&c| c >= crate::affinity::MAX_CPUS) {
                    return Err(bad(format!("{n} : cœur {c} hors du masque")));
                }
            }
        }
        if self.decode_threads > 2 {
            return Err(bad("decode_threads doit valoir 0, 1 ou 2"));
        }
        if self.max_file_size_bytes == 0 {
            return Err(bad("max_file_size_bytes doit être > 0"));
        }
        if self.fsync_interval_ms == Some(0) {
            return Err(bad("fsync_interval_ms doit être > 0"));
        }
        self.expected_sha256()?;
        self.expected_tag()?;
        self.limits().validate().map_err(|e| bad(e.to_string()))
    }

    /// Filtre SHA-256 (`expect_sha256`).
    pub fn expected_sha256(&self) -> Result<Option<[u8; 32]>, FfiError> {
        self.expect_sha256
            .as_deref()
            .map(|s| {
                parse_hex32(s.trim())
                    .ok_or_else(|| bad("expect_sha256 : 64 chiffres hexadécimaux attendus"))
            })
            .transpose()
    }

    /// Filtre d'étiquette (`tag`).
    pub fn expected_tag(&self) -> Result<Option<[u8; 8]>, FfiError> {
        let Some(s) = self.tag.as_deref() else {
            return Ok(None);
        };
        let s = s.trim();
        let err = || bad("tag : 16 chiffres hexadécimaux attendus");
        if s.len() != 16 || !s.is_ascii() {
            return Err(err());
        }
        let mut out = [0u8; 8];
        for (i, o) in out.iter_mut().enumerate() {
            *o = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).map_err(|_| err())?;
        }
        Ok(Some(out))
    }

    /// Identifiants de code admis.
    pub fn codes(&self) -> Ff1CodeSet {
        if self.experimental_codes {
            Ff1CodeSet::WithExperimental
        } else {
            Ff1CodeSet::Decided
        }
    }

    /// Limites de `vq-rx` : celles du profil rapide (`ff1_limits`, comme `fast-decode`),
    /// complétées par les champs de transport.
    pub fn limits(&self) -> Limits {
        let mut l = ff1_limits(FAST_WINDOW);
        l.max_file_size = self.max_file_size_bytes;
        l.worker_threads = self.decode_threads;
        l.temp_cap = self.temp_cap_bytes;
        l.disk_budget = self.disk_budget_bytes;
        l.reverify_on_open = self.reverify_on_open;
        if let Some(ms) = self.fsync_interval_ms {
            l.fsync_interval_ms = ms;
        }
        l
    }

    /// Réglages du pipeline (`on_thread_start` et `cpu_probe` posés par la session).
    pub fn realtime(&self) -> RealtimeConfig {
        let mut rt = RealtimeConfig {
            front_threads: self.front_threads,
            ldpc_threads: self.ldpc_threads,
            input_queue: self.input_queue,
            calib_queue: self.calib_queue,
            ldpc_queue: self.ldpc_queue,
            degrade: self.degrade,
            skip_covered_backlog: self.skip_covered_backlog,
            ldpc_cap_backlog: self.ldpc_cap_backlog,
            ldpc_capped_iterations: self.ldpc_capped_iterations,
            ..RealtimeConfig::default()
        };
        rt.receiver.codes = self.codes();
        rt.receiver.front.tracking = if self.tracking {
            TrackingOptions::enabled()
        } else {
            TrackingOptions::default()
        };
        rt.receiver.front.register_every = self.register_every;
        rt.receiver.back_tolerance = self.back_tolerance;
        rt.receiver.neighbor_eq = self.neighbor_eq.then(NeighborEqConfig::default);
        rt
    }

    /// Un épinglage est demandé.
    pub fn pins_requested(&self) -> bool {
        self.pin_front.is_some() || self.pin_calib.is_some() || self.pin_ldpc.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_follow_the_realtime_pipeline_and_p0_transport() {
        let c = FastConfig::parse("").unwrap();
        assert_eq!(c, FastConfig::default());
        assert_eq!(FastConfig::parse(" {} ").unwrap(), c);
        let rt = c.realtime();
        assert_eq!((rt.front_threads, rt.ldpc_threads), (2, 2));
        assert_eq!(rt.receiver.front.register_every, DEFAULT_REGISTER_EVERY);
        assert_eq!(rt.receiver.codes, Ff1CodeSet::Decided);
        assert_eq!(c.accept, Accept::Manual);
        let l = c.limits();
        assert_eq!(l.prebuffer_bytes, vq_rx::ff1::FF1_PREBUFFER_BYTES);
        assert_eq!(l.worker_threads, 2);
    }

    #[test]
    fn fields_are_applied_and_checked() {
        let c = FastConfig::parse(
            r#"{"front_threads": 3, "ldpc_threads": 1, "input_queue": 64, "degrade": false,
                "register_every": 1, "tracking": false, "pin_front": [4, 5, 6], "back_tolerance": 4,
                "pin_mode": "set", "accept": "first",
                "expect_sha256": "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff",
                "tag": "0011223344556677", "experimental_codes": true, "fingerprint": true}"#,
        )
        .unwrap();
        let rt = c.realtime();
        assert_eq!(
            (rt.front_threads, rt.ldpc_threads, rt.input_queue),
            (3, 1, 64)
        );
        assert!(!rt.degrade);
        assert_eq!(rt.receiver.front.register_every, 1);
        assert_eq!(rt.receiver.back_tolerance, 4);
        assert_eq!(rt.receiver.codes, Ff1CodeSet::WithExperimental);
        assert_eq!(c.pin_mode, PinMode::Set);
        assert!(c.pins_requested());
        assert_eq!(
            c.expected_tag().unwrap(),
            Some([0, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77])
        );
        assert!(c.expected_sha256().unwrap().is_some());
        for bad in [
            r#"{"front_threads": 0}"#,
            r#"{"front_threads": 9}"#,
            r#"{"ldpc_threads": 9}"#,
            r#"{"input_queue": 0}"#,
            r#"{"input_queue": 5000}"#,
            r#"{"calib_queue": 0}"#,
            r#"{"ldpc_queue": 65}"#,
            r#"{"ldpc_capped_iterations": 0}"#,
            r#"{"register_every": 0}"#,
            r#"{"back_tolerance": 0}"#,
            r#"{"pin_front": []}"#,
            r#"{"pin_ldpc": [1024]}"#,
            r#"{"pin_mode": "random"}"#,
            r#"{"accept": "always"}"#,
            r#"{"expect_sha256": "abc"}"#,
            r#"{"tag": "zz11223344556677"}"#,
            r#"{"decode_threads": 3}"#,
            r#"{"max_file_size_bytes": 0}"#,
            r#"{"fsync_interval_ms": 0}"#,
            r#"{"inconnu": 1}"#,
            "pas du json",
        ] {
            let e = FastConfig::parse(bad).unwrap_err();
            assert_eq!(e.code(), "INVALID_ARGUMENT", "{bad}");
        }
    }

    /// Lot L8c : `neighbor_eq` (EXPÉRIMENTAL) coupé par défaut, appliqué au pipeline s'il est
    /// demandé, valeur non booléenne refusée.
    #[test]
    fn neighbor_eq_is_off_by_default_and_reaches_the_pipeline() {
        let c = FastConfig::parse("").unwrap();
        assert!(!c.neighbor_eq);
        assert!(c.realtime().receiver.neighbor_eq.is_none());
        let c = FastConfig::parse(r#"{"neighbor_eq": false}"#).unwrap();
        assert!(c.realtime().receiver.neighbor_eq.is_none());
        let c = FastConfig::parse(r#"{"neighbor_eq": true, "front_threads": 4}"#).unwrap();
        assert!(c.neighbor_eq);
        let rt = c.realtime();
        assert_eq!(rt.receiver.neighbor_eq, Some(NeighborEqConfig::default()));
        assert_eq!(rt.front_threads, 4);
        for bad in [
            r#"{"neighbor_eq": 1}"#,
            r#"{"neighbor_eq": "oui"}"#,
            r#"{"neighbour_eq": true}"#,
        ] {
            let e = FastConfig::parse(bad).unwrap_err();
            assert_eq!(e.code(), "INVALID_ARGUMENT", "{bad}");
        }
    }
}
