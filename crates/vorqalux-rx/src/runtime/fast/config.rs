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
//! | `resume` | `"auto"`, `"auto_unless_offered"` ou `"manual"` | `"auto"` | reprise d'une session persistée revue : `auto` la reprend sans accord ; `auto_unless_offered` aussi, mais seulement pour le premier contenu vu, avant toute question (ABI C 3.5) ; `manual` la propose comme manifeste en attente (`resumable`) jusqu'à la confirmation, ou en mode `first` si elle passe les filtres (ABI C 3.0) |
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
//! | `ruler_purity` | 0.50..=1.00 | 0.70 | RECHERCHE (REC-H-01, ABI 2.3 ; défaut 0.70 depuis l'ABI 2.4, 0.95 avant) : pureté minimale des règles latérales d'une rangée propre (`FrontOptions::purity` du front FF1) ; seuil GLOBAL de la session, le même pour toutes les sources ; une rangée moins pure n'est pas démodulée. Absent : `FF1_RULER_PURITY` (0.70) ; 0.95 redonne le décodage d'avant ce défaut |
//! | `max_pipeline_threads` | 3..=64 ou null | null : max(16, fils de la source 0) | EXPÉRIMENTAL (multi-sources) : fils de pipeline au plus, toutes sources confondues (une source compte front + 1 + LDPC) ; absent, il couvre toujours la source 0 (toute configuration valide avant les sources multiples le reste) ; donné, il doit couvrir la source 0 |
//! | `fusion_symbol_window` | 1024..=262144 | 65536 | EXPÉRIMENTAL : symboles récents suivis par le collecteur commun (attribution par source, recouvrement, contradictions) ; ≈ 7 Mio à 65 536, ≈ 28 Mio au plafond |
//! | `standby_after_frames` | 0..=100000 | 60 | EXPÉRIMENTAL : une source passe en veille après N images TRAITÉES (finalisées par son front) consécutives sans bandeau (0 : jamais) ; jamais à l'horloge : une pause, une caméra arrêtée ou redémarrée, un retard d'ingestion ne comptent pas. En veille, une image sur `standby_every` est analysée, les autres sont ignorées sans copie ; plein régime dès qu'une image analysée porte un bandeau (noté par le front) |
//! | `standby_after_ms` | 0 seulement | absent | REMPLACÉ par `standby_after_frames` : seule la valeur 0 (veille coupée) est encore admise |
//! | `standby_every` | 2..=1000 | 10 | veille : une image analysée sur N |
//! | `standby_exempt` | liste d'indices de source (0 à 7) | `[]` | sources jamais mises en veille (la source de visée) ; une déclaration de source peut changer la sienne. Si aucune source en marche n'est exempte, la première source déclarée encore en marche l'est (jamais toutes les sources en veille) |
//! | `standby_single_source` | booléen | false | ESSAIS : veille aussi quand une seule source est en marche, et sans exemption implicite (sinon : à partir de deux sources ; une session à une source est inchangée) |
//! | `fusion_state_window` | 64..=65536 | 4096 | EXPÉRIMENTAL : états récents suivis par le collecteur (états communs et exclusifs) |
//!
//! Déclaration d'une source supplémentaire (`nativeFastDeclareSource`, [`SourceSpec`]) : JSON
//! `{"front_threads": F, "ldpc_threads": L, "input_queue": Q, "standby_exempt": B, "info": {…}}`,
//! tous facultatifs ; réglages du pipeline par défaut : ceux de la configuration de la session ;
//! `standby_exempt` : source exempte de veille ou non (absent : inchangé ; à la création, la liste
//! `standby_exempt` de la configuration) ; `info` : description statique
//! (`vq_rx::multi::SourceInfo`). Champ inconnu refusé.

use serde::Deserialize;
use vq_fast::ff1::realtime::{RealtimeConfig, DEFAULT_REGISTER_EVERY, MAX_THREADS};
use vq_fast::ff1::{Ff1CodeSet, NeighborEqConfig, TrackingOptions, FF1_RULER_PURITY};
use vq_rx::ff1::ff1_limits;
use vq_rx::multi::{CollectorLimits, SourceInfo};
use vq_rx::Limits;

use crate::runtime::error::FfiError;
use crate::runtime::util::{parse_hex32, parse_tag_hex};

/// Fenêtre W maximale du carrousel rapide (`vq_sched::MAX_FAST_WINDOW`, égalité vérifiée par
/// un test) : limites de `vq-rx` du profil rapide, comme `vorqalux-lab fast-decode`. Exposée dans la
/// liste blanche sous [`crate::ff1::MAX_RX_WINDOW`] (même valeur, définie à partir de celle-ci).
pub const FAST_WINDOW: u32 = 128;

/// Plafond de la file d'entrée (images 4K : 8 Mio chacune).
pub const MAX_INPUT_QUEUE: usize = 4096;
/// Plafond des files d'étalonnage et LDPC (états).
pub const MAX_STATE_QUEUE: usize = 64;
/// Plafond de `register_every`.
pub const MAX_REGISTER_EVERY: u32 = 64;
/// Sources au plus par session rapide (indices 0 à 7).
pub const MAX_FAST_SOURCES: usize = 8;
/// Plafond de `max_pipeline_threads`.
pub const MAX_PIPELINE_THREADS: usize = 64;
/// Budget de fils par défaut (au moins les fils de la source 0).
pub const DEFAULT_PIPELINE_THREADS: usize = 16;
/// Plafond de `fusion_symbol_window` (≈ 28 Mio de table).
pub const MAX_SYMBOL_WINDOW: usize = 1 << 18;
/// Plafond de `standby_after_frames`.
pub const MAX_STANDBY_AFTER_FRAMES: u64 = 100_000;
/// Borne basse de `ruler_purity` (REC-H-01).
pub const MIN_RULER_PURITY: f32 = 0.50;
/// Borne haute de `ruler_purity` (REC-H-01).
pub const MAX_RULER_PURITY: f32 = 1.00;

/// Contrôle d'un seuil de pureté des règles latérales (`ruler_purity`, option `--ruler-purity`
/// de la CLI de recherche) : valeur finie de [`MIN_RULER_PURITY`] à [`MAX_RULER_PURITY`].
pub fn check_ruler_purity(v: f32) -> Result<(), String> {
    if v.is_finite() && (MIN_RULER_PURITY..=MAX_RULER_PURITY).contains(&v) {
        Ok(())
    } else {
        Err(format!(
            "ruler_purity {v} : valeur finie de {MIN_RULER_PURITY:.2} à {MAX_RULER_PURITY:.2} attendue"
        ))
    }
}

/// Seuil de pureté par défaut du front FF1 : celui du récepteur FF1 ([`FF1_RULER_PURITY`], 0.70
/// depuis la décision du 2026-12-12, REC-H-01 ; 0.95 avant, toujours réglable).
pub fn default_ruler_purity() -> f32 {
    FF1_RULER_PURITY
}

/// Consentement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Accept {
    /// L'utilisateur confirme (`nativeFastConfirm`).
    Manual,
    /// Premier manifeste valide qui passe les filtres (`expect_sha256`, `tag`).
    First,
}

/// Reprise d'une session persistée du magasin dont le manifeste est revu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Resume {
    /// Reprise automatique, sans accord (comportement historique, défaut).
    Auto,
    /// Reprise automatique du seul premier contenu vu, avant toute question : ABI C 3.5, `vq_rx::ResumeRule::AutoUnlessOffered`.
    AutoUnlessOffered,
    /// La session est proposée comme manifeste en attente, marquée reprenable, et ne reprend
    /// qu'à la confirmation (ou, en mode `first`, si elle passe les filtres) : ABI C 3.0,
    /// ADR 0018.
    Manual,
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
#[derive(Debug, Clone, PartialEq, Deserialize)]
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
    pub resume: Resume,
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
    /// Pureté minimale des règles latérales (REC-H-01) ; défaut 0.70 ([`FF1_RULER_PURITY`]).
    pub ruler_purity: f32,
    pub max_pipeline_threads: Option<usize>,
    pub fusion_symbol_window: usize,
    pub fusion_state_window: usize,
    pub standby_after_frames: u64,
    /// Remplacé par `standby_after_frames` : seul 0 (veille coupée) est admis.
    pub standby_after_ms: Option<u64>,
    pub standby_every: u32,
    pub standby_exempt: Vec<u32>,
    pub standby_single_source: bool,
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
            resume: Resume::Auto,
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
            ruler_purity: default_ruler_purity(),
            max_pipeline_threads: None,
            fusion_symbol_window: vq_rx::multi::DEFAULT_SYMBOL_WINDOW,
            fusion_state_window: vq_rx::multi::DEFAULT_STATE_WINDOW,
            standby_after_frames: 60,
            standby_after_ms: None,
            standby_every: 10,
            standby_exempt: Vec::new(),
            standby_single_source: false,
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
                if let Some(c) = l.iter().find(|&&c| c >= vq_sys::affinity::MAX_CPUS) {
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
        let own = self.shape().threads();
        if self
            .max_pipeline_threads
            .is_some_and(|m| !(own..=MAX_PIPELINE_THREADS).contains(&m))
        {
            return Err(bad(format!(
                "max_pipeline_threads hors de {own}..={MAX_PIPELINE_THREADS} (la source 0 compte \
                 front_threads + 1 + ldpc_threads fils)"
            )));
        }
        if !(1024..=MAX_SYMBOL_WINDOW).contains(&self.fusion_symbol_window) {
            return Err(bad(format!(
                "fusion_symbol_window hors de 1024..={MAX_SYMBOL_WINDOW}"
            )));
        }
        if !(2..=1000).contains(&self.standby_every) {
            return Err(bad("standby_every hors de 2..=1000"));
        }
        if self.standby_after_frames > MAX_STANDBY_AFTER_FRAMES {
            return Err(bad(format!(
                "standby_after_frames hors de 0..={MAX_STANDBY_AFTER_FRAMES}"
            )));
        }
        if self.standby_after_ms.is_some_and(|v| v != 0) {
            return Err(bad(
                "standby_after_ms remplacé par standby_after_frames (images traitées sans \
                 bandeau) ; seule la valeur 0 (veille coupée) est encore admise",
            ));
        }
        if self.standby_exempt.len() > MAX_FAST_SOURCES
            || self
                .standby_exempt
                .iter()
                .any(|&i| i as usize >= MAX_FAST_SOURCES)
        {
            return Err(bad(format!(
                "standby_exempt : indices de source 0 à {}",
                MAX_FAST_SOURCES - 1
            )));
        }
        if !(64..=1 << 16).contains(&self.fusion_state_window) {
            return Err(bad("fusion_state_window hors de 64..=65536"));
        }
        check_ruler_purity(self.ruler_purity).map_err(bad)?;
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
        parse_tag_hex(s.trim())
            .map(Some)
            .map_err(|_| bad("tag : 16 chiffres hexadécimaux attendus"))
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
        rt.receiver.front.purity = self.ruler_purity;
        rt
    }

    /// Budget de fils de pipeline : la valeur donnée, sinon max(16, fils de la source 0).
    pub fn pipeline_budget(&self) -> usize {
        self.max_pipeline_threads
            .unwrap_or_else(|| DEFAULT_PIPELINE_THREADS.max(self.shape().threads()))
    }

    /// Images traitées sans bandeau avant la veille (0 : veille coupée).
    pub fn standby_frames(&self) -> u64 {
        if self.standby_after_ms == Some(0) {
            0
        } else {
            self.standby_after_frames
        }
    }

    /// Source `index` exempte de veille d'après la configuration.
    pub fn standby_exempt_at_start(&self, index: u32) -> bool {
        self.standby_exempt.contains(&index)
    }

    /// Plafonds du collecteur commun.
    pub fn collector_limits(&self) -> CollectorLimits {
        CollectorLimits {
            symbol_window: self.fusion_symbol_window,
            state_window: self.fusion_state_window,
        }
    }

    /// Forme du pipeline de la source 0.
    pub fn shape(&self) -> PipelineShape {
        PipelineShape {
            front_threads: self.front_threads,
            ldpc_threads: self.ldpc_threads,
            input_queue: self.input_queue,
        }
    }

    /// Un épinglage est demandé.
    pub fn pins_requested(&self) -> bool {
        self.pin_front.is_some() || self.pin_calib.is_some() || self.pin_ldpc.is_some()
    }
}

/// Forme du pipeline d'une source : fils de front et LDPC (l'étalonnage a toujours 1 fil),
/// file d'entrée. Les autres réglages sont ceux de la session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipelineShape {
    pub front_threads: usize,
    pub ldpc_threads: usize,
    pub input_queue: usize,
}

impl PipelineShape {
    /// Fils du pipeline (front + étalonnage + LDPC).
    pub fn threads(&self) -> usize {
        self.front_threads + 1 + self.ldpc_threads
    }
}

/// Déclaration d'une source (JSON de `nativeFastDeclareSource`, EXPÉRIMENTAL).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct SourceSpec {
    /// Fils de front (1..=8 ; défaut : ceux de la session).
    pub front_threads: Option<usize>,
    /// Fils LDPC (1..=8 ; défaut : ceux de la session).
    pub ldpc_threads: Option<usize>,
    /// File d'entrée (1..=4096 ; défaut : celle de la session).
    pub input_queue: Option<usize>,
    /// Exempte de veille (absent : inchangé).
    pub standby_exempt: Option<bool>,
    /// Description statique de la source.
    pub info: Option<SourceInfo>,
}

impl SourceSpec {
    /// Analyse et valide `json` ; chaîne vide : déclaration sans réglage ni description.
    pub fn parse(json: &str) -> Result<SourceSpec, FfiError> {
        let s: SourceSpec = if json.trim().is_empty() {
            SourceSpec::default()
        } else {
            serde_json::from_str(json)
                .map_err(|e| bad(format!("déclaration de source JSON invalide : {e}")))?
        };
        let t = 1..=MAX_THREADS;
        if s.front_threads.is_some_and(|v| !t.contains(&v))
            || s.ldpc_threads.is_some_and(|v| !t.contains(&v))
        {
            return Err(bad(format!(
                "front_threads et ldpc_threads : 1 à {MAX_THREADS}"
            )));
        }
        if s.input_queue
            .is_some_and(|q| !(1..=MAX_INPUT_QUEUE).contains(&q))
        {
            return Err(bad(format!("input_queue hors de 1..={MAX_INPUT_QUEUE}")));
        }
        if let Some(i) = &s.info {
            i.validate().map_err(|e| bad(format!("info : {e}")))?;
        }
        Ok(s)
    }

    /// Au moins un réglage du pipeline est donné.
    pub fn has_pipeline(&self) -> bool {
        self.front_threads.is_some() || self.ldpc_threads.is_some() || self.input_queue.is_some()
    }

    /// Forme demandée, complétée par `base`.
    pub fn shape(&self, base: PipelineShape) -> PipelineShape {
        PipelineShape {
            front_threads: self.front_threads.unwrap_or(base.front_threads),
            ldpc_threads: self.ldpc_threads.unwrap_or(base.ldpc_threads),
            input_queue: self.input_queue.unwrap_or(base.input_queue),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_specs_are_checked_and_complete_the_session_shape() {
        let base = FastConfig::default().shape();
        let s = SourceSpec::parse("").unwrap();
        assert!(!s.has_pipeline());
        assert_eq!(s.shape(base), base);
        let s = SourceSpec::parse(
            r#"{"front_threads": 1, "input_queue": 6,
                "info": {"label": "téléobjectif", "width": 960, "height": 720}}"#,
        )
        .unwrap();
        assert!(s.has_pipeline());
        let sh = s.shape(base);
        assert_eq!(
            (sh.front_threads, sh.ldpc_threads, sh.input_queue),
            (1, 2, 6)
        );
        assert_eq!(sh.threads(), 4);
        assert_eq!(s.info.unwrap().width, Some(960));
        for bad in [
            r#"{"front_threads": 0}"#,
            r#"{"ldpc_threads": 9}"#,
            r#"{"input_queue": 0}"#,
            r#"{"info": {"orientation_deg": 45}}"#,
            r#"{"info": {"numero_de_serie": "x"}}"#,
            r#"{"inconnu": 1}"#,
        ] {
            let e = SourceSpec::parse(bad).unwrap_err();
            assert_eq!(e.code(), "INVALID_ARGUMENT", "{bad}");
        }
        for bad in [
            r#"{"max_pipeline_threads": 4}"#,
            r#"{"max_pipeline_threads": 65}"#,
            r#"{"fusion_symbol_window": 10}"#,
            r#"{"fusion_state_window": 1}"#,
            r#"{"standby_after_ms": 2000}"#,
            r#"{"standby_after_frames": 100001}"#,
            r#"{"standby_exempt": [8]}"#,
            r#"{"standby_exempt": 0}"#,
        ] {
            let e = FastConfig::parse(bad).unwrap_err();
            assert_eq!(e.code(), "INVALID_ARGUMENT", "{bad}");
        }
        let c = FastConfig::parse(r#"{"max_pipeline_threads": 5}"#).unwrap();
        assert_eq!(c.pipeline_budget(), 5);
        assert_eq!(FastConfig::parse("").unwrap().pipeline_budget(), 16);
        // I2 : une configuration valide avant les sources multiples le reste (8 + 1 + 8 fils).
        let c = FastConfig::parse(r#"{"front_threads": 8, "ldpc_threads": 8}"#).unwrap();
        assert_eq!(c.pipeline_budget(), 17);
        assert!(FastConfig::parse(r#"{"fusion_symbol_window": 262145}"#).is_err());
        // Veille : images traitées (60 par défaut), ancien délai admis à 0 seulement (coupée).
        let c = FastConfig::parse("").unwrap();
        assert_eq!(c.standby_frames(), 60);
        assert!(!c.standby_exempt_at_start(0));
        let c = FastConfig::parse(r#"{"standby_after_ms": 0, "standby_exempt": [0, 2]}"#).unwrap();
        assert_eq!(c.standby_frames(), 0);
        assert!(c.standby_exempt_at_start(2) && !c.standby_exempt_at_start(1));
        let c = FastConfig::parse(r#"{"standby_after_frames": 90}"#).unwrap();
        assert_eq!(c.standby_frames(), 90);
        let s = SourceSpec::parse(r#"{"standby_exempt": true}"#).unwrap();
        assert_eq!(s.standby_exempt, Some(true));
        assert!(!s.has_pipeline());
    }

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
        // Filtre d'étiquette : règle commune `parse_tag_hex` (blancs retirés avant), un seul
        // message pour les refus de longueur et de caractère.
        let tag = |t: &str| FastConfig::parse(&format!(r#"{{"tag": "{t}"}}"#));
        assert_eq!(
            tag(" 0011223344556677 ").unwrap().expected_tag().unwrap(),
            Some([0, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77])
        );
        for t in ["0123", "é123456789abcde", "zz23456789abcdef"] {
            assert_eq!(
                tag(t).unwrap_err().to_string(),
                "[INVALID_ARGUMENT] tag : 16 chiffres hexadécimaux attendus",
                "{t}"
            );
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

    /// Corps de `realtime()` d'avant REC-H-01 (sans la ligne de `ruler_purity`) : référence de
    /// la non-régression au défaut.
    fn realtime_before_ruler_purity(c: &FastConfig) -> RealtimeConfig {
        let mut rt = RealtimeConfig {
            front_threads: c.front_threads,
            ldpc_threads: c.ldpc_threads,
            input_queue: c.input_queue,
            calib_queue: c.calib_queue,
            ldpc_queue: c.ldpc_queue,
            degrade: c.degrade,
            skip_covered_backlog: c.skip_covered_backlog,
            ldpc_cap_backlog: c.ldpc_cap_backlog,
            ldpc_capped_iterations: c.ldpc_capped_iterations,
            ..RealtimeConfig::default()
        };
        rt.receiver.codes = c.codes();
        rt.receiver.front.tracking = if c.tracking {
            TrackingOptions::enabled()
        } else {
            TrackingOptions::default()
        };
        rt.receiver.front.register_every = c.register_every;
        rt.receiver.back_tolerance = c.back_tolerance;
        rt.receiver.neighbor_eq = c.neighbor_eq.then(NeighborEqConfig::default);
        rt
    }

    /// REC-H-01 : `ruler_purity` absent ou égal à 0.70 = défaut du récepteur FF1
    /// (`FF1_RULER_PURITY`, décision du 2026-12-12) au bit près et mêmes réglages du pipeline
    /// qu'avant le champ ; 0.95 donné = réglages du pipeline d'avant ce changement de défaut, au
    /// bit près (non-régression) ; une valeur admise atteint le front ; hors bornes, non finie ou
    /// non numérique : INVALID_ARGUMENT.
    #[test]
    fn ruler_purity_keeps_the_default_bit_for_bit_and_reaches_the_front() {
        let d = FastConfig::parse("").unwrap();
        assert_eq!(d.ruler_purity.to_bits(), 0.70f32.to_bits());
        assert_eq!(d.ruler_purity.to_bits(), FF1_RULER_PURITY.to_bits());
        let rt = d.realtime();
        assert_eq!(
            rt.receiver.front.purity.to_bits(),
            RealtimeConfig::default().receiver.front.purity.to_bits()
        );
        assert_eq!(
            format!("{rt:?}"),
            format!("{:?}", realtime_before_ruler_purity(&d))
        );
        // 0.70 écrit dans le JSON : la même valeur f32, bit à bit.
        let e = FastConfig::parse(r#"{"ruler_purity": 0.70}"#).unwrap();
        assert_eq!(e.ruler_purity.to_bits(), 0.70f32.to_bits());
        assert_eq!(e, d);
        assert_eq!(format!("{:?}", e.realtime()), format!("{rt:?}"));
        // Non-régression : 0.95 donné = pipeline d'avant le changement de défaut, c'est-à-dire le
        // corps de référence avec le seuil de `FrontOptions::default()` (0.95, inchangé), seul
        // champ du front que le défaut FF1 change.
        let p95 = FastConfig::parse(r#"{"ruler_purity": 0.95}"#).unwrap();
        assert_eq!(p95.ruler_purity.to_bits(), 0.95f32.to_bits());
        assert_eq!(
            p95,
            FastConfig {
                ruler_purity: 0.95,
                ..d.clone()
            }
        );
        let mut before_default = realtime_before_ruler_purity(&p95);
        before_default.receiver.front.purity = vq_fast::FrontOptions::default().purity;
        assert_eq!(
            before_default.receiver.front.purity.to_bits(),
            0.95f32.to_bits()
        );
        assert_eq!(
            format!("{:?}", p95.realtime()),
            format!("{before_default:?}")
        );
        // Une configuration d'avant le champ garde ses réglages.
        let old = r#"{"front_threads": 3, "neighbor_eq": true, "register_every": 1}"#;
        let c = FastConfig::parse(old).unwrap();
        assert_eq!(
            format!("{:?}", c.realtime()),
            format!("{:?}", realtime_before_ruler_purity(&c))
        );
        // Valeur admise : transmise au front (seul champ du pipeline qui change).
        for (json, v) in [("0.70", 0.70f32), ("0.5", 0.5), ("1", 1.0), ("1.00", 1.0)] {
            let c = FastConfig::parse(&format!(r#"{{"ruler_purity": {json}}}"#)).unwrap();
            assert_eq!(c.ruler_purity.to_bits(), v.to_bits(), "{json}");
            let rt = c.realtime();
            assert_eq!(rt.receiver.front.purity.to_bits(), v.to_bits(), "{json}");
            let mut before = realtime_before_ruler_purity(&c);
            before.receiver.front.purity = v;
            assert_eq!(format!("{rt:?}"), format!("{before:?}"), "{json}");
        }
        for bad in [
            r#"{"ruler_purity": 0.49}"#,
            r#"{"ruler_purity": 1.01}"#,
            r#"{"ruler_purity": -1}"#,
            r#"{"ruler_purity": 0}"#,
            r#"{"ruler_purity": 1e40}"#,
            r#"{"ruler_purity": "0.9"}"#,
            r#"{"ruler_purity": null}"#,
            r#"{"ruler_purity": true}"#,
            r#"{"ruler_purety": 0.9}"#,
        ] {
            let e = FastConfig::parse(bad).unwrap_err();
            assert_eq!(e.code(), "INVALID_ARGUMENT", "{bad}");
        }
        assert!(check_ruler_purity(f32::NAN).is_err());
        assert!(check_ruler_purity(f32::INFINITY).is_err());
        assert!(check_ruler_purity(MIN_RULER_PURITY).is_ok());
        assert!(check_ruler_purity(MAX_RULER_PURITY).is_ok());
        assert_eq!(default_ruler_purity().to_bits(), FF1_RULER_PURITY.to_bits());
    }
}
