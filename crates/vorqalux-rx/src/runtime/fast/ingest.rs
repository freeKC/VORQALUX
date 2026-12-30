//! Côté ingestion de la session rapide, possédé par le fil `vq-ff1-ingest` (et lu par
//! l'interface sous le même verrou) : événements des pipelines (une ou plusieurs sources) →
//! collecteur commun `vq_rx::multi::MultiCollector` → `Ff1Ingest` → `vq_rx::Receiver`
//! persistant, consentement, complétion, finalisation SHA-256, débits, empreintes, trace JSONL.
//!
//! Plusieurs sources : les sections globales de l'instantané sont le cumul de toutes les sources
//! (événements ingérés dans l'ordre d'arrivée ; les empreintes `fingerprint` suivent cet ordre,
//! déterministe avec une seule source seulement) ; `sources` en donne le détail et `fusion` les
//! statistiques du collecteur. Les débits « capteur » globaux suivent l'horodatage de la dernière
//! image traitée, quelle que soit sa source (même base de temps supposée pour toutes).
//!
//! Adaptation LOCALE de la chaîne de transport de `apps/cli/src/fastrealtime.rs` (consommateur
//! `consume`/`handle`) et de `apps/cli/src/fastdecode.rs` (`RxSide`, `note_tag`,
//! `sha_verdict`) : ces fonctions sont privées à la CLI (`pub(crate)`), qu'on ne modifie pas
//! dans ce lot (dette consignée au rapport `research/reports/FF1_L8_android.md`). Écarts voulus :
//! horloge du récepteur = horloge monotone de la session (comme le profil P0 natif) au lieu de
//! l'horloge capteur ; décodages RaptorQ par `poll` non bloquant (fils de `vq-rx`) au lieu de
//! `run_until_idle` après chaque état ; reprise automatique d'une session persistée reconnue
//! (aucune confirmation demandée) ; consentement `manual` possible.

use std::collections::VecDeque;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use sha2::{Digest, Sha256};
use vq_fast::ff1::realtime::{AbandonCause, FrameEvent, StateEvent};
use vq_fast::ff1::{Ff1Header, RealtimeEvent, StateDecoded};
use vq_rx::multi::{MultiCollector, SourceId};
use vq_rx::{ManifestInfo, Progress, RxError, RxState};

use super::config::{Accept, FastConfig};
use super::snapshot::{
    BlocksInfo, ConfigView, CoreFrames, CpuSection, DeviceInfo, DeviceState, FastEvent,
    FastSnapshot, FinalFileInfo, FingerprintInfo, ForeignManifest, FramesInfo, ManifestView,
    ObservationInfo, PipelineInfo, ProcessInfo, ProgressInfo, SourceLatencies, SourcePipeline,
    SourceView, StageLatencies, StallInfo, StandbyInfo, StatesInfo, StorageInfo, ThroughputInfo,
    TimeInfo, TraceInfo, TypeCount,
};
use super::stats::{FusionTiming, LatencyHist, RateSample, RateWindow, WINDOW_MS};
use super::verdict::fallback_verdict;
use super::{Shared, SourceSlot, SubmitSide};
use crate::runtime::error::FfiError;
use crate::runtime::trace::{thermal_name, GIT_COMMIT};
use crate::runtime::util::{hex, lock};

/// Période des lignes `progress` de la trace (ms).
const TRACE_PERIOD_MS: u64 = 1_000;
/// Événements gardés pour l'instantané.
const EVENTS_KEPT: usize = 32;
/// Manifestes écartés gardés.
const FOREIGN_KEPT: usize = 64;
/// Étiquettes vues gardées (première image utile).
const TAGS_KEPT: usize = 64;
/// Cœurs comptés par la sonde.
const CORES_KEPT: usize = 1024;
/// Période des relevés de la progression de `vq-rx` (rattachement, fenêtre de débits).
const PROGRESS_PERIOD_MS: u64 = 250;

/// Compteurs d'une source tenus par le fil d'ingestion (événements de son pipeline).
#[derive(Clone, Debug, Default)]
struct SourceCounters {
    frames_processed: u64,
    frames_locked: u64,
    frames_with_banner: u64,
    states: StatesInfo,
    blocks: BlocksInfo,
    /// Secondes visées et dernière seconde comptée.
    aimed_s: u64,
    last_aimed_s: Option<u64>,
    /// Gels (mesurés au front : temps sans image finalisée avec du travail en attente).
    stalls: StallInfo,
    lat: SourceLat,
    /// (cellule, code) → compteurs.
    types: Vec<((u8, u8), TypeCount)>,
}

/// Retards d'une source.
#[derive(Clone, Debug, Default)]
struct SourceLat {
    input_wait: LatencyHist,
    lock_wait: LatencyHist,
    front: LatencyHist,
    analysis: LatencyHist,
    demod: LatencyHist,
    finalize: LatencyHist,
    calib: LatencyHist,
    ldpc: LatencyHist,
    state_total: LatencyHist,
}

/// Types gardés par source.
const TYPES_KEPT: usize = 16;
/// Temps sans image finalisée par le front d'une source ALORS QUE des images attendaient, compté
/// comme un gel (ms) ; mesuré au front (`FrameEvent::work_gap_ms`), pas à l'ingestion.
const STALL_MS: u64 = 1_000;

/// Cumul des côtés soumission des sources (images, retard de soumission, première image).
pub(crate) struct SubmitTotals {
    pub frames: FramesInfo,
    pub submit_ms: LatencyHist,
    pub first_ms: Option<u64>,
}

/// Cumule les côtés soumission ; une seule source : ses valeurs telles quelles.
pub(crate) fn submit_totals(sh: &Shared) -> SubmitTotals {
    let mut out: Option<SubmitTotals> = None;
    let mut last: Option<u64> = None;
    for slot in sh.slots() {
        let s = lock(&slot.submit);
        match out.as_mut() {
            None => {
                last = s.last_ms;
                out = Some(SubmitTotals {
                    frames: s.frames.clone(),
                    submit_ms: s.submit_ms.clone(),
                    first_ms: s.first_ms,
                });
            }
            Some(t) => {
                add_frames(&mut t.frames, &s.frames);
                // Dernières valeurs : celles de la source soumise le plus récemment.
                if s.last_ms.is_some() && s.last_ms >= last {
                    last = s.last_ms;
                    t.frames.last_width = s.frames.last_width;
                    t.frames.last_height = s.frames.last_height;
                    t.frames.last_timestamp_ns = s.frames.last_timestamp_ns;
                }
                if s.frames.last_error.is_some() {
                    t.frames.last_error = s.frames.last_error.clone();
                }
                t.submit_ms.merge_from(&s.submit_ms);
                t.first_ms = match (t.first_ms, s.first_ms) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
            }
        }
    }
    let mut t = out.unwrap_or(SubmitTotals {
        frames: FramesInfo::default(),
        submit_ms: LatencyHist::default(),
        first_ms: None,
    });
    let unknown = sh
        .unknown_source_submits
        .load(std::sync::atomic::Ordering::Acquire);
    t.frames.submitted += unknown;
    t.frames.refused_unknown_source += unknown;
    t
}

fn add_frames(a: &mut FramesInfo, b: &FramesInfo) {
    a.submitted += b.submitted;
    a.accepted += b.accepted;
    a.refused_queue_full += b.refused_queue_full;
    a.refused_invalid += b.refused_invalid;
    a.refused_buffer_too_small += b.refused_buffer_too_small;
    a.refused_paused += b.refused_paused;
    a.refused_closed += b.refused_closed;
    a.refused_unknown_source += b.refused_unknown_source;
    a.skipped_standby += b.skipped_standby;
    a.internal_errors += b.internal_errors;
    a.camera_dropped = a.camera_dropped.saturating_add(b.camera_dropped);
}

/// Rattachement de la session active à ce handle (base du débit moyen).
#[derive(Clone, Copy, Debug)]
struct Attach {
    manifest_id: [u8; 32],
    verified_at_attach: u64,
    active_ms_at_attach: u64,
    t_ms: u64,
    aimed_at_attach: u64,
}

/// Complétion (tous les chunks prouvés) de la session active.
#[derive(Clone, Copy, Debug)]
struct Completion {
    manifest_id: [u8; 32],
    t_ms: u64,
    active_ms: u64,
    /// Horodatage capteur de l'image qui a clos le dernier état ingéré.
    sensor_ts: Option<i64>,
}

/// Retards mesurés à partir des événements.
#[derive(Clone, Debug, Default)]
pub(crate) struct Latencies {
    pub input_wait: LatencyHist,
    pub front: LatencyHist,
    pub order_wait: LatencyHist,
    pub lock_wait: LatencyHist,
    pub finalize: LatencyHist,
    pub analysis: LatencyHist,
    pub demod: LatencyHist,
    pub calib_wait: LatencyHist,
    pub calib: LatencyHist,
    pub ldpc_wait: LatencyHist,
    pub ldpc: LatencyHist,
    pub state_total: LatencyHist,
    pub ingest: LatencyHist,
}

/// Empreintes du décodage (définitions de `vq_fast_bench stages`, `crates/fast/devbench`).
struct Fingerprints {
    decode: Sha256,
    blocks: Sha256,
    states_text: Sha256,
    states: u64,
    blocks_shown: u64,
    blocks_decoded: u64,
}

impl Fingerprints {
    fn new() -> Fingerprints {
        Fingerprints {
            decode: Sha256::new(),
            blocks: Sha256::new(),
            states_text: Sha256::new(),
            states: 0,
            blocks_shown: 0,
            blocks_decoded: 0,
        }
    }

    fn add(&mut self, st: &StateDecoded) {
        let r = &st.report;
        self.states += 1;
        self.blocks_shown += r.blocks as u64;
        self.blocks_decoded += st.blocks.len() as u64;
        for v in [
            u64::from(r.counter),
            u64::from(r.epoch),
            r.blocks as u64,
            r.decoded as u64,
            r.lost_not_converged as u64,
            r.lost_crc as u64,
            r.lost_erased as u64,
            r.rejected_header as u64,
        ] {
            self.decode.update(v.to_le_bytes());
        }
        for b in &st.blocks {
            for v in [
                u64::from(r.counter),
                u64::from(r.epoch),
                b.index as u64,
                u64::from(b.iterations),
            ] {
                self.blocks.update(v.to_le_bytes());
            }
            self.blocks.update(&b.payload);
            self.decode.update((b.index as u64).to_le_bytes());
            self.decode.update(&b.payload);
        }
        self.states_text.update(state_line(st).as_bytes());
    }

    fn info(&self) -> FingerprintInfo {
        FingerprintInfo {
            states: self.states,
            blocks_shown: self.blocks_shown,
            blocks_decoded: self.blocks_decoded,
            decode_sha256: hex(&self.decode.clone().finalize()),
            blocks_sha256: hex(&self.blocks.clone().finalize()),
            states_sha256: hex(&self.states_text.clone().finalize()),
        }
    }
}

/// Ligne d'état de l'empreinte `empreinte_etats` (même texte que `vq_fast_bench` et que les
/// 17 premières colonnes utiles du `etats.csv` de `fast-decode`).
pub fn state_line(st: &StateDecoded) -> String {
    let r = &st.report;
    let tried = r.blocks.saturating_sub(r.lost_erased).max(1);
    format!(
        "{},{},{},{},{},{},{},{},{:.2},{}\n",
        r.counter,
        r.epoch,
        r.blocks,
        r.decoded,
        r.lost_not_converged,
        r.lost_crc,
        r.lost_erased,
        r.rejected_header,
        r.iterations as f64 / tried as f64,
        r.iterations_max
    )
}

/// Trace JSONL locale de la session rapide.
pub(crate) struct FastTrace {
    out: File,
    run_id: String,
    lines: u64,
    /// Ligne en cours de composition (réemployée).
    line: Vec<u8>,
    bytes: u64,
    max_bytes: u64,
}

/// Début de `background_error` quand une erreur d'écriture a fermé la trace.
const TRACE_STOPPED: &str = "trace arrêtée : ";

/// Fin de la dernière trace ([`super::FastSession::end_trace`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TraceEnd {
    /// Aucune trace depuis le dernier relevé.
    None,
    /// Fermée par cet appel, complète.
    Closed,
    /// Arrêtée avant la ligne qui aurait dépassé sa borne ; toutes ses lignes sont entières.
    LimitReached,
}

impl FastTrace {
    /// Crée (ou remplace) le fichier `path`, borné à `max_bytes` octets.
    pub fn create(path: &Path, max_bytes: u64) -> Result<FastTrace, FfiError> {
        let file = File::create(path).map_err(|e| FfiError::io("création de la trace", e))?;
        let launch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        Ok(FastTrace {
            out: file,
            // Identifiant local : processus et instant de démarrage, aucune donnée personnelle.
            run_id: format!("ff1-{}-{launch:x}", std::process::id()),
            lines: 0,
            line: Vec::new(),
            bytes: 0,
            max_bytes,
        })
    }

    #[cfg(test)]
    pub fn break_for_test(&mut self, path: &Path) {
        self.out = File::open(path).expect("lecture");
    }

    /// Écrit une ligne ; faux, sans rien écrire, si elle dépasserait la borne.
    fn write(&mut self, line: &TraceLine<'_>) -> Result<bool, FfiError> {
        self.line.clear();
        serde_json::to_writer(&mut self.line, line)
            .map_err(|e| FfiError::io("écriture de la trace", e.into()))?;
        self.line.push(b'\n');
        let after = self.bytes.saturating_add(self.line.len() as u64);
        if after > self.max_bytes {
            return Ok(false);
        }
        self.out
            .write_all(&self.line)
            .map_err(|e| FfiError::io("écriture de la trace", e))?;
        self.bytes = after;
        self.lines += 1;
        Ok(true)
    }
}

/// Une ligne de trace : identification puis l'instantané à plat.
#[derive(Serialize)]
struct TraceLine<'a> {
    run_id: &'a str,
    monotonic_ns: u64,
    utc: Option<String>,
    git_commit: Option<&'static str>,
    source: &'static str,
    event: &'a str,
    reason: Option<&'a str>,
    #[serde(flatten)]
    snapshot: &'a FastSnapshot,
}

/// État possédé par le fil d'ingestion.
pub(crate) struct IngestCore {
    /// Collecteur commun (une ou plusieurs sources) et son consommateur `Ff1Ingest`.
    pub fusion: MultiCollector,
    /// Chronométrage des appels du collecteur (EXPÉRIMENTAL, hors instantané et hors trace).
    fusion_timing: FusionTiming,
    /// Compteurs par source (indice local).
    per_source: Vec<SourceCounters>,
    /// Secondes visées (toutes sources) et dernière seconde comptée.
    aimed_s: u64,
    last_aimed_s: Option<u64>,
    accept: Accept,
    expect_sha: Option<[u8; 32]>,
    expect_tag: Option<[u8; 8]>,
    auto_finalize: bool,
    /// Manifeste confirmé par ce handle (mode `first` ou `nativeFastConfirm`).
    confirmed: Option<[u8; 32]>,
    foreign: Vec<ForeignManifest>,
    refusal: Option<String>,
    frames: FramesInfo,
    states: StatesInfo,
    blocks: BlocksInfo,
    frames_by_core: Vec<u64>,
    frames_core_changed: u64,
    frames_without_core: u64,
    pub lat: Latencies,
    /// (étiquette, horodatage capteur de la première image qui la porte).
    tags: Vec<([u8; 8], i64)>,
    last_sensor_ts: Option<i64>,
    last_closed_ts: Option<i64>,
    attach: Option<Attach>,
    completion: Option<Completion>,
    finalize_attempted: Option<[u8; 32]>,
    final_file: Option<FinalFileInfo>,
    events: VecDeque<FastEvent>,
    window: RateWindow,
    last_progress_ms: Option<u64>,
    pub active_ms: u64,
    last_tick_ms: Option<u64>,
    /// `vq-rx` en pause (après l'ingestion de tout le segment arrêté par la pause).
    pub paused: bool,
    /// Pause demandée : le segment en cours se vide, `vq-rx` sera mis en pause à la fin de son
    /// canal ([`Self::segment_end`]).
    pub pause_requested: bool,
    pub finished: bool,
    /// Échec de la relecture du fichier publié à la finalisation (verdict FAIL, jamais PASS).
    reread_error: Option<String>,
    pub background_error: Option<String>,
    /// Panique rattrapée dans l'ingestion : état non fiable, tout appel échoue.
    pub fatal: Option<String>,
    trace: Option<FastTrace>,
    /// Trace arrêtée d'elle-même et pas encore relevée : borne atteinte, ou erreur d'écriture.
    trace_end: Option<Result<(), FfiError>>,
    last_trace_lines: u64,
    last_trace_ms: u64,
    fingerprint: Option<Fingerprints>,
    device: Option<(DeviceState, u64)>,
    panic_reported: bool,
}

/// Note l'étiquette d'un bandeau (première image utile d'un fichier).
fn note_tag(tags: &mut Vec<([u8; 8], i64)>, h: &Ff1Header, t: i64) {
    if h.mire() || tags.iter().any(|(tag, _)| *tag == h.tag) || tags.len() >= TAGS_KEPT {
        return;
    }
    tags.push((h.tag, t));
}

fn manifest_view(m: &ManifestInfo) -> ManifestView {
    ManifestView {
        manifest_id: hex(&m.manifest_id),
        tag: hex(&m.tag),
        safe_name: m.safe_name.clone(),
        file_size: m.file_size,
        chunk_count: m.chunk_count,
        file_sha256: hex(&m.file_sha256),
        resumable: m.resumable,
    }
}

fn state_name(s: RxState) -> String {
    serde_json::to_value(s)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_else(|| format!("{s:?}"))
}

fn ratio(a: u64, b: u64) -> Option<f64> {
    (b > 0).then(|| 1.0 - a as f64 / b as f64)
}

impl IngestCore {
    pub fn new(fusion: MultiCollector, cfg: &FastConfig) -> Result<IngestCore, FfiError> {
        Ok(IngestCore {
            fusion,
            fusion_timing: FusionTiming::default(),
            per_source: Vec::new(),
            aimed_s: 0,
            last_aimed_s: None,
            accept: cfg.accept,
            expect_sha: cfg.expected_sha256()?,
            expect_tag: cfg.expected_tag()?,
            auto_finalize: cfg.auto_finalize,
            confirmed: None,
            foreign: Vec::new(),
            refusal: None,
            frames: FramesInfo::default(),
            states: StatesInfo::default(),
            blocks: BlocksInfo::default(),
            frames_by_core: Vec::new(),
            frames_core_changed: 0,
            frames_without_core: 0,
            lat: Latencies::default(),
            tags: Vec::new(),
            last_sensor_ts: None,
            last_closed_ts: None,
            attach: None,
            completion: None,
            finalize_attempted: None,
            final_file: None,
            events: VecDeque::new(),
            window: RateWindow::default(),
            last_progress_ms: None,
            active_ms: 0,
            last_tick_ms: None,
            paused: false,
            pause_requested: false,
            finished: false,
            reread_error: None,
            background_error: None,
            fatal: None,
            trace: None,
            trace_end: None,
            last_trace_lines: 0,
            last_trace_ms: 0,
            fingerprint: cfg.fingerprint.then(Fingerprints::new),
            device: None,
            panic_reported: false,
        })
    }

    /// Erreur si l'ingestion est hors d'usage.
    pub fn check(&self) -> Result<(), FfiError> {
        match &self.fatal {
            Some(m) => Err(FfiError::Internal(format!(
                "ingestion hors d'usage après une panique ({m}) : détruire et recréer le handle"
            ))),
            None => Ok(()),
        }
    }

    pub fn push_event(&mut self, kind: &str, t_ms: u64, detail: Option<String>) {
        if self.events.len() == EVENTS_KEPT {
            self.events.pop_front();
        }
        self.events.push_back(FastEvent {
            kind: kind.into(),
            t_ms,
            detail,
        });
    }

    // ------------------------------------------------------------------ événements

    fn src(&mut self, source: u32) -> &mut SourceCounters {
        let i = source as usize;
        if self.per_source.len() <= i {
            self.per_source.resize(i + 1, SourceCounters::default());
        }
        &mut self.per_source[i]
    }

    /// Traite un événement du pipeline de la source `source`.
    pub fn handle(&mut self, ev: RealtimeEvent, source: u32, now_ms: u64, sh: &Shared) {
        match ev {
            RealtimeEvent::Frame(e) => self.on_frame(&e, source, now_ms, sh),
            RealtimeEvent::State(e) => self.on_state(&e, source, now_ms, sh),
            RealtimeEvent::Abandoned(a) => match a.cause {
                AbandonCause::BeforeCalibration => {
                    self.states.abandoned_before_calibration += 1;
                    self.src(source).states.abandoned_before_calibration += 1;
                }
                AbandonCause::BeforeLdpc => {
                    self.states.abandoned_before_ldpc += 1;
                    self.src(source).states.abandoned_before_ldpc += 1;
                }
            },
        }
    }

    /// Fin d'une source arrêtée par l'hôte (tous ses événements ingérés) : close dans le
    /// collecteur, rien n'est retiré.
    pub fn source_ended(&mut self, source: u32, now_ms: u64) {
        if !self.fusion.end_source(SourceId(source)) {
            // Déjà close (arrêt pendant une pause puis fermeture de l'ancien canal).
            return;
        }
        self.push_event(
            "source_ended",
            now_ms,
            Some(format!("source {source} : tous ses états ingérés")),
        );
    }

    fn on_frame(&mut self, e: &FrameEvent, source: u32, now_ms: u64, sh: &Shared) {
        let f = &e.frame;
        self.frames.processed += 1;
        self.frames.locked += u64::from(f.locked);
        let banners = f.headers.iter().flatten().count();
        self.frames.with_banner += u64::from(banners > 0);
        let sec = now_ms / 1000;
        if banners > 0 && self.last_aimed_s != Some(sec) {
            self.last_aimed_s = Some(sec);
            self.aimed_s += 1;
        }
        let slot = sh.slot(source as usize);
        if banners > 0 {
            if let Some(slot) = slot {
                slot.last_banner_ms
                    .store(now_ms, std::sync::atomic::Ordering::Release);
                slot.banner_seen
                    .store(true, std::sync::atomic::Ordering::Release);
            }
        }
        let c = self.src(source);
        // Gel : mesuré au front (une pause, une caméra arrêtée, une veille, une image évincée ou
        // un retard de l'ingestion n'en sont pas).
        if e.work_gap_ms >= STALL_MS as f64 {
            let gap = e.work_gap_ms.round() as u64;
            c.stalls.count += 1;
            c.stalls.max_ms = c.stalls.max_ms.max(gap);
            c.stalls.total_ms += gap;
        }
        c.frames_processed += 1;
        c.frames_locked += u64::from(f.locked);
        c.frames_with_banner += u64::from(banners > 0);
        if banners > 0 && c.last_aimed_s != Some(sec) {
            c.last_aimed_s = Some(sec);
            c.aimed_s += 1;
        }
        c.lat.input_wait.add(e.queue_wait_ms);
        c.lat.lock_wait.add(e.lock_wait_ms);
        c.lat.front.add(e.front_ms);
        c.lat.analysis.add(e.analysis_ms);
        c.lat.finalize.add(e.finalize_ms);
        if e.demod_observations > 0 {
            c.lat.demod.add(e.demod_ms);
        }
        self.lat.lock_wait.add(e.lock_wait_ms);
        self.lat.finalize.add(e.finalize_ms);
        if let Some(ts) = e.ts {
            self.last_sensor_ts = Some(ts);
            for h in f.headers.iter().flatten() {
                note_tag(&mut self.tags, h, ts);
            }
        }
        self.lat.input_wait.add(e.queue_wait_ms);
        self.lat.front.add(e.front_ms);
        self.lat.order_wait.add(e.order_wait_ms);
        self.lat.analysis.add(e.analysis_ms);
        if e.demod_observations > 0 {
            self.lat.demod.add(e.demod_ms);
            match e.cpu_start {
                Some(c) if c < CORES_KEPT => {
                    if self.frames_by_core.len() <= c {
                        self.frames_by_core.resize(c + 1, 0);
                    }
                    self.frames_by_core[c] += 1;
                    if e.cpu_end.is_some_and(|x| x != c) {
                        self.frames_core_changed += 1;
                    }
                }
                _ => self.frames_without_core += 1,
            }
        }
    }

    fn on_state(&mut self, e: &StateEvent, source: u32, now_ms: u64, sh: &Shared) {
        let st = &e.state;
        let r = &st.report;
        {
            let c = self.src(source);
            c.states.decoded += 1;
            c.states.mire += u64::from(st.session.mire());
            c.states.ldpc_capped += u64::from(e.ldpc_capped);
            let b = &mut c.blocks;
            b.shown += r.blocks as u64;
            b.decoded += st.blocks.len() as u64;
            b.lost_not_converged += r.lost_not_converged as u64;
            b.lost_crc += r.lost_crc as u64;
            b.lost_erased += r.lost_erased as u64;
            b.rejected_header += r.rejected_header as u64;
            b.per_state = b.per_state.max(r.blocks as u64);
            c.lat.calib.add(r.calib_ms + r.deinterleave_ms);
            c.lat.ldpc.add(r.decode_ms);
            if e.closed_by_frame != u64::MAX {
                c.lat.state_total.add(e.latency_ms);
            }
            let fmt = st.session.format;
            let key = (fmt.cell_px, fmt.code);
            let i = match c.types.iter().position(|(k, _)| *k == key) {
                Some(i) => Some(i),
                None if c.types.len() < TYPES_KEPT => {
                    c.types.push((
                        key,
                        TypeCount {
                            kind: format!("c{}:{}", fmt.cell_px, fmt.code),
                            ..TypeCount::default()
                        },
                    ));
                    Some(c.types.len() - 1)
                }
                None => None,
            };
            if let Some(i) = i {
                let t = &mut c.types[i].1;
                t.states += 1;
                t.blocks_shown += r.blocks as u64;
                t.blocks_decoded += st.blocks.len() as u64;
            }
        }
        self.states.decoded += 1;
        self.states.mire += u64::from(st.session.mire());
        self.states.ldpc_capped += u64::from(e.ldpc_capped);
        self.blocks.shown += r.blocks as u64;
        self.blocks.decoded += st.blocks.len() as u64;
        self.blocks.lost_not_converged += r.lost_not_converged as u64;
        self.blocks.lost_crc += r.lost_crc as u64;
        self.blocks.lost_erased += r.lost_erased as u64;
        self.blocks.rejected_header += r.rejected_header as u64;
        self.blocks.per_state = self.blocks.per_state.max(r.blocks as u64);
        self.lat.calib_wait.add(e.calib_wait_ms);
        self.lat.calib.add(r.calib_ms + r.deinterleave_ms);
        self.lat.ldpc_wait.add(e.ldpc_wait_ms);
        self.lat.ldpc.add(r.decode_ms);
        if e.closed_by_frame != u64::MAX {
            self.lat.state_total.add(e.latency_ms);
        }
        if let Some(fp) = self.fingerprint.as_mut() {
            fp.add(st);
        }
        if e.closed_ts.is_some() {
            self.last_closed_ts = e.closed_ts;
        }
        let t = Instant::now();
        let rx = self.fusion.receiver_mut();
        rx.set_time(now_ms);
        // Chronométrage du collecteur (ACC-02) : deux lectures d'horloge, rien d'autre.
        let t_fusion = Instant::now();
        let f = self.fusion.ingest_state(SourceId(source), st);
        self.fusion_timing.record(t_fusion.elapsed());
        if f.contradictions > 0 {
            // Signalée au 1ᵉʳ, 2ᵉ, 4ᵉ, 8ᵉ… cas (nombre d'événements borné, compte exact dans
            // `fusion.contradictions`).
            let total = self.fusion.stats().contradictions;
            let before = total - u64::from(f.contradictions);
            if (before + 1..=total).any(u64::is_power_of_two) {
                self.push_event(
                    "fusion_contradiction",
                    now_ms,
                    Some(format!(
                        "source {source} : {} symbole(s) contraire(s) dans l'état {} ({total} au \
                         total)",
                        f.contradictions, r.counter
                    )),
                );
            }
        }
        self.confirm_pending(now_ms);
        self.refresh_attach(now_ms);
        if let Err(err) = self.fusion.receiver_mut().poll() {
            self.background_error = Some(err.to_string());
        }
        self.check_completion(now_ms, sh);
        self.lat.ingest.add(t.elapsed().as_secs_f64() * 1e3);
    }

    // ------------------------------------------------------------------ consentement

    fn note_foreign(&mut self, pm: &ManifestInfo, reason: &str) {
        let id = hex(&pm.manifest_id);
        if self.foreign.iter().any(|f| f.manifest_id == id) || self.foreign.len() >= FOREIGN_KEPT {
            return;
        }
        self.foreign.push(ForeignManifest {
            manifest_id: id,
            tag: hex(&pm.tag),
            file_sha256: hex(&pm.file_sha256),
            file_size: pm.file_size,
            reason: reason.into(),
        });
    }

    /// Mode `first` : confirme le manifeste en attente s'il passe les filtres (comme
    /// `RxSide::confirm_pending` de la CLI) ; mode `manual` : rien (l'interface confirme).
    pub fn confirm_pending(&mut self, now_ms: u64) {
        if self.accept != Accept::First {
            return;
        }
        let Some(pm) = self.fusion.receiver().pending_manifest() else {
            return;
        };
        let id_hex = hex(&pm.manifest_id);
        if self.foreign.iter().any(|f| f.manifest_id == id_hex) {
            return;
        }
        if let Some(c) = self.confirmed {
            if c != pm.manifest_id {
                self.note_foreign(&pm, "une autre session est déjà retenue");
            }
            return;
        }
        if self.expect_sha.is_some_and(|s| s != pm.file_sha256) {
            self.note_foreign(&pm, "SHA-256 du fichier différent de expect_sha256");
            return;
        }
        if self.expect_tag.is_some_and(|t| t != pm.tag) {
            self.note_foreign(&pm, "étiquette différente de tag");
            return;
        }
        match self.fusion.receiver_mut().confirm(pm.manifest_id) {
            Ok(()) => {
                self.confirmed = Some(pm.manifest_id);
                self.push_event("manifest_confirmed", now_ms, Some(id_hex));
                self.refresh_attach(now_ms);
            }
            Err(e @ (RxError::FileTooLarge { .. } | RxError::InsufficientStorage { .. })) => {
                let m = format!("manifeste refusé : {e}");
                self.push_event("manifest_refused", now_ms, Some(m.clone()));
                if self.refusal.is_none() {
                    self.refusal = Some(m);
                }
                self.note_foreign(&pm, "manifeste refusé (taille ou place disque)");
            }
            Err(e) => self.background_error = Some(format!("confirmation : {e}")),
        }
    }

    /// Accord explicite de l'utilisateur (`nativeFastConfirm`).
    pub fn confirm(&mut self, id: [u8; 32], now_ms: u64) -> Result<(), FfiError> {
        self.fusion.receiver_mut().confirm(id)?;
        self.confirmed = Some(id);
        self.foreign.retain(|f| f.manifest_id != hex(&id));
        self.push_event("manifest_confirmed", now_ms, Some(hex(&id)));
        self.refresh_attach(now_ms);
        Ok(())
    }

    // ------------------------------------------------------------------ complétion

    /// Relève le fichier d'une session déjà publiée ; sans effet pour une session inachevée (pas de
    /// SHA-256 calculé ici).
    pub fn note_published(&mut self, now_ms: u64, sh: &Shared) {
        if self.fusion.receiver().state() == RxState::Complete {
            self.check_completion(now_ms, sh);
        }
    }

    fn check_completion(&mut self, now_ms: u64, _sh: &Shared) {
        let rx = self.fusion.receiver();
        let state = rx.state();
        if !matches!(state, RxState::FinalVerify | RxState::Complete) {
            return;
        }
        let Some(id) = self.active_id() else {
            return;
        };
        if self.completion.is_none_or(|c| c.manifest_id != id) {
            self.completion = Some(Completion {
                manifest_id: id,
                t_ms: now_ms,
                active_ms: self.active_ms,
                sensor_ts: self.last_closed_ts,
            });
            self.push_event("complete", now_ms, Some(hex(&id)));
        }
        // Session déjà publiée (reprise d'une session finalisée) : `finalize` rend le fichier
        // publié sans le relire.
        let publish = state == RxState::Complete || self.auto_finalize;
        if publish && self.finalize_attempted != Some(id) {
            self.finalize_attempted = Some(id);
            self.publish(now_ms);
        }
    }

    /// SHA-256 complet du fichier reconstruit par `vq-rx` et publication.
    fn publish(&mut self, now_ms: u64) {
        let rx = self.fusion.receiver_mut();
        if let Err(e) = rx.run_until_idle() {
            self.background_error = Some(format!("décodages avant finalisation : {e}"));
        }
        match rx.finalize() {
            Ok(f) => {
                let p = rx.snapshot();
                let (id, msha) = p
                    .manifest
                    .as_ref()
                    .map(|m| (hex(&m.manifest_id), hex(&m.file_sha256)))
                    .unwrap_or_default();
                let info = FinalFileInfo {
                    path: f.path.to_string_lossy().into_owned(),
                    size: f.size,
                    sha256: hex(&f.sha256),
                    safe_name: f.safe_name,
                    manifest_id: id,
                    manifest_sha256: msha,
                    sha256_reread: None,
                };
                self.push_event("final_file", now_ms, Some(info.sha256.clone()));
                self.final_file = Some(info);
            }
            Err(e) => {
                let m = format!("finalisation : {e}");
                self.push_event("final_error", now_ms, Some(m.clone()));
                self.background_error = Some(m);
            }
        }
    }

    // ------------------------------------------------------------------ tour périodique

    /// Tour périodique : temps actif, décodages, consentement, complétion, débits, trace.
    pub fn tick(&mut self, now_ms: u64, sh: &Shared) {
        let started = sh.slots().any(|s| lock(&s.submit).first_ms.is_some());
        if let Some(last) = self.last_tick_ms {
            if started && !self.paused && !self.pause_requested && !self.finished {
                self.active_ms += now_ms.saturating_sub(last);
            }
        }
        self.last_tick_ms = Some(now_ms);
        let rx = self.fusion.receiver_mut();
        rx.set_time(now_ms);
        if let Err(e) = rx.poll() {
            self.background_error = Some(e.to_string());
        }
        self.confirm_pending(now_ms);
        self.refresh_attach(now_ms);
        self.check_completion(now_ms, sh);
        if self
            .last_progress_ms
            .is_none_or(|t| now_ms >= t.saturating_add(PROGRESS_PERIOD_MS))
        {
            self.last_progress_ms = Some(now_ms);
            let p = self.fusion.receiver().snapshot();
            let s = self.rate_sample(now_ms, &p, sh);
            self.window.maybe_push(s);
        }
        let pc = lock(&sh.stats)
            .reading
            .as_ref()
            .map(|r| r.counters.worker_panicked);
        if pc == Some(true) && !self.panic_reported {
            self.panic_reported = true;
            self.push_event(
                "pipeline_panic",
                now_ms,
                Some("un fil du pipeline a paniqué : résultats incomplets".into()),
            );
        }
        if self.trace.is_some() && now_ms >= self.last_trace_ms.saturating_add(TRACE_PERIOD_MS) {
            self.last_trace_ms = now_ms;
            self.trace_line("progress", None, now_ms, sh, false);
        }
    }

    /// Identifiant de la session active de `vq-rx` (nom de son répertoire).
    fn active_id(&self) -> Option<[u8; 32]> {
        self.fusion.receiver().session_dir().and_then(|d| {
            d.file_name()
                .and_then(|n| n.to_str())
                .and_then(crate::runtime::util::parse_hex32)
        })
    }

    /// Rattachement de la session active (base des débits moyens et des octets repris), vérifié
    /// après chaque état ingéré et à chaque tour : les octets déjà prouvés au rattachement
    /// (reprise depuis le disque) sont comptés à part.
    fn refresh_attach(&mut self, now_ms: u64) {
        let id = self.active_id();
        match (id, self.attach) {
            (Some(id), Some(a)) if a.manifest_id == id => {}
            (Some(id), _) => {
                let verified = self.fusion.receiver().verified_bytes();
                if self.confirmed.is_none() {
                    // Reprise automatique d'une session persistée (vq-rx, sans confirmation) :
                    // elle est retenue par ce handle ; en mode `first`, un autre manifeste en
                    // attente ne doit pas la remplacer (`Receiver::confirm` fermerait la session
                    // reprise en cours de transfert). Les filtres `expect_sha256` et `tag`
                    // s'appliquent au verdict final.
                    self.confirmed = Some(id);
                    let m = self.fusion.receiver().snapshot().manifest;
                    if let Some(m) = m.filter(|m| m.manifest_id == id) {
                        let mut out = Vec::new();
                        if self.expect_sha.is_some_and(|s| s != m.file_sha256) {
                            out.push("SHA-256 différent de expect_sha256");
                        }
                        if self.expect_tag.is_some_and(|t| t != m.tag) {
                            out.push("étiquette différente de tag");
                        }
                        if !out.is_empty() {
                            self.push_event(
                                "resumed_outside_filters",
                                now_ms,
                                Some(format!("{} : {}", hex(&id), out.join(", "))),
                            );
                        }
                    }
                }
                self.attach = Some(Attach {
                    manifest_id: id,
                    verified_at_attach: verified,
                    active_ms_at_attach: self.active_ms,
                    t_ms: now_ms,
                    aimed_at_attach: self.aimed_s,
                });
                self.push_event(
                    "session_attached",
                    now_ms,
                    Some(format!("{} ({verified} octets déjà prouvés)", hex(&id))),
                );
            }
            (None, _) => self.attach = None,
        }
    }

    fn rate_sample(&self, now_ms: u64, p: &Progress, sh: &Shared) -> RateSample {
        let submitted = sh
            .slots()
            .map(|s| lock(&s.submit).frames.submitted)
            .sum::<u64>()
            + sh.unknown_source_submits
                .load(std::sync::atomic::Ordering::Acquire);
        let st = self.fusion.ingest().stats();
        RateSample {
            t_ms: now_ms,
            submitted,
            processed: self.frames.processed,
            sensor_ts_ns: self.last_sensor_ts,
            states: self.states.decoded,
            blocks: self.blocks.decoded,
            manifest_id: p.manifest.as_ref().map(|m| m.manifest_id),
            verified_bytes: p.verified_bytes,
            new_symbols: st.symbols_stored + st.symbols_buffered,
        }
    }

    // ------------------------------------------------------------------ fin

    /// Fin du canal d'un segment de pipeline (tous ses événements ingérés) : si une pause est
    /// demandée, `vq-rx` est mis en pause et rendu durable maintenant seulement (les états
    /// démodulés avant la pause ne sont pas jetés).
    pub fn segment_end(&mut self, now_ms: u64, sh: &Shared) {
        if !self.pause_requested || self.paused || self.finished {
            return;
        }
        self.paused = true;
        let rx = self.fusion.receiver_mut();
        rx.set_time(now_ms);
        rx.pause();
        if let Err(e) = rx.flush() {
            self.background_error = Some(format!("pause : {e}"));
        }
        self.trace_line("pause", None, now_ms, sh, false);
    }

    /// Destruction du handle sans finalisation : décodages en cours terminés et données rendues
    /// durables ; ni consentement, ni publication (pas de SHA-256 complet).
    pub fn close_flush(&mut self, now_ms: u64) {
        self.finished = true;
        let rx = self.fusion.receiver_mut();
        rx.set_time(now_ms);
        if let Err(e) = rx.run_until_idle() {
            self.background_error = Some(format!("décodages à la fermeture : {e}"));
        }
        if let Err(e) = self.fusion.receiver_mut().flush() {
            self.background_error = Some(format!("fsync à la fermeture : {e}"));
        }
    }

    /// Fin du flux (pipeline arrêté, événements ingérés) : décodages terminés, publication si
    /// complet, SHA-256 relu (si `reread`), rendu durable. Rend (statut, motif).
    pub fn finish(&mut self, now_ms: u64, sh: &Shared, reread: bool) -> (String, String) {
        self.finished = true;
        self.pause_requested = false;
        let rx = self.fusion.receiver_mut();
        // Fin du flux pendant une pause : le récepteur reprend pour terminer et publier (un
        // récepteur en pause rend l'état PAUSED et la complétion ne serait pas vue).
        if self.paused {
            self.paused = false;
            rx.resume();
        }
        rx.set_time(now_ms);
        if let Err(e) = rx.run_until_idle() {
            self.background_error = Some(format!("décodages finaux : {e}"));
        }
        self.confirm_pending(now_ms);
        if let Err(e) = self.fusion.receiver_mut().run_until_idle() {
            self.background_error = Some(format!("décodages finaux : {e}"));
        }
        // Publication même si `auto_finalize` est faux : la finalisation est demandée.
        let saved = self.auto_finalize;
        self.auto_finalize = true;
        self.check_completion(now_ms, sh);
        self.auto_finalize = saved;
        if reread {
            if let Some(f) = self.final_file.as_mut() {
                match sha256_file(Path::new(&f.path)) {
                    Ok(s) => f.sha256_reread = Some(s),
                    Err(e) => {
                        let m = format!("relecture du fichier publié impossible : {e}");
                        self.background_error = Some(m.clone());
                        self.reread_error = Some(m);
                    }
                }
            }
        }
        if let Err(e) = self.fusion.receiver_mut().flush() {
            self.background_error = Some(format!("fsync final : {e}"));
        }
        let (status, mut reason) = self.verdict(reread);
        if let Some(r) = lock(&sh.stats).reading.as_ref() {
            let c = &r.counters;
            if c.states_lost > 0 || c.worker_panicked {
                reason = format!(
                    "{reason} ; temps réel NON TENU : {} état(s) perdu(s) ({} abandonné(s), {} \
                     jamais vu(s)){}",
                    c.states_lost,
                    c.states_lost - c.states_never_seen,
                    c.states_never_seen,
                    if c.worker_panicked {
                        ", un fil a paniqué"
                    } else {
                        ""
                    }
                );
            }
        }
        self.push_event("finished", now_ms, Some(format!("{status} : {reason}")));
        (status, reason)
    }

    /// Statut et motif de fin. `reread` : la finalisation a demandé la relecture du fichier
    /// publié (contrat de `nativeFastFinalize` : PASS seulement si le SHA-256 RELU sur disque est
    /// égal au manifeste, et à `expect_sha256` s'il est donné).
    fn verdict(&self, reread: bool) -> (String, String) {
        if let Some(f) = &self.final_file {
            let expect = self.expect_sha.map(|s| hex(&s));
            return file_verdict(f, reread, self.reread_error.as_deref(), expect.as_deref());
        }
        // Sans fichier publié : règle commune avec la CLI (`super::verdict`).
        let rx = self.fusion.receiver();
        let st = self.fusion.ingest().stats();
        fallback_verdict(
            self.refusal.as_deref(),
            rx.state() == RxState::Error,
            st.symbols,
            st.manifests,
            rx.chunk_counts().verified,
        )
    }

    pub fn final_file(&self) -> Option<FinalFileInfo> {
        self.final_file.clone()
    }

    /// Chronométrage du collecteur depuis la création.
    pub fn fusion_timing(&self) -> FusionTiming {
        self.fusion_timing
    }

    // ------------------------------------------------------------------ appareil, trace

    pub fn set_device(&mut self, d: DeviceState, now_ms: u64) {
        self.device = Some((d, now_ms));
    }

    pub fn start_trace(&mut self, t: FastTrace, now_ms: u64, sh: &Shared) -> Result<(), FfiError> {
        self.trace = Some(t);
        self.trace_end = None;
        self.last_trace_ms = now_ms;
        self.trace_line("start", Some("trace locale démarrée"), now_ms, sh, true);
        match self.trace_end.take() {
            Some(Err(e)) => Err(e),
            end => {
                // Trace saine : l'erreur de la précédente n'a plus lieu d'être montrée.
                if self
                    .background_error
                    .as_deref()
                    .is_some_and(|e| e.starts_with(TRACE_STOPPED))
                {
                    self.background_error = None;
                }
                self.trace_end = end;
                Ok(())
            }
        }
    }

    /// Une trace est en cours.
    pub fn trace_running(&self) -> bool {
        self.trace.is_some()
    }

    /// Ferme la trace en cours et dit comment la dernière a fini (une seule fois).
    pub fn stop_trace(&mut self, now_ms: u64, sh: &Shared) -> Result<TraceEnd, FfiError> {
        self.trace_line("stop", Some("arrêt de la trace"), now_ms, sh, false);
        let closed = self.trace.take();
        if let Some(t) = &closed {
            self.last_trace_lines = t.lines;
        }
        match self.trace_end.take() {
            Some(Ok(())) => Ok(TraceEnd::LimitReached),
            Some(Err(e)) => Err(e),
            None if closed.is_some() => Ok(TraceEnd::Closed),
            None => Ok(TraceEnd::None),
        }
    }

    /// Remplace le fichier de la trace par une poignée en lecture seule : la prochaine écriture
    /// échoue, comme sur un disque plein.
    #[cfg(test)]
    pub fn break_trace(&mut self, path: &Path) {
        self.trace.as_mut().expect("trace").break_for_test(path);
    }

    /// Écrit une ligne `event` (instantané complet si `full`). Une erreur d'écriture ou la borne
    /// atteinte ferme la trace, jamais la réception ; [`Self::stop_trace`] le dit ensuite.
    pub fn trace_line(
        &mut self,
        event: &str,
        reason: Option<&str>,
        now_ms: u64,
        sh: &Shared,
        full: bool,
    ) {
        if self.trace.is_none() {
            return;
        }
        let snap = self.snapshot(now_ms, sh, full);
        let Some(t) = self.trace.as_mut() else {
            return;
        };
        let run_id = t.run_id.clone();
        let line = TraceLine {
            run_id: &run_id,
            monotonic_ns: sh.now_ns(),
            utc: None,
            git_commit: GIT_COMMIT,
            source: "materiel",
            event,
            reason,
            snapshot: &snap,
        };
        let end = match t.write(&line) {
            Ok(true) => return,
            Ok(false) => Ok(()),
            Err(e) => {
                self.background_error = Some(format!("{TRACE_STOPPED}{e}"));
                Err(e)
            }
        };
        self.last_trace_lines = t.lines;
        self.trace = None;
        self.trace_end = Some(end);
    }

    // ------------------------------------------------------------------ instantané

    /// Instantané (sections statiques (réglages, topologie, épinglage) si `full`).
    pub fn snapshot(&self, now_ms: u64, sh: &Shared, full: bool) -> FastSnapshot {
        let rx = self.fusion.receiver();
        let p = rx.snapshot();
        let cfg = &sh.cfg;
        let totals = submit_totals(sh);
        let (sub, submit_lat) = (totals.frames, totals.submit_ms.summary());
        let cache = lock(&sh.stats).clone();
        let frames = FramesInfo {
            processed: self.frames.processed,
            locked: self.frames.locked,
            with_banner: self.frames.with_banner,
            ..sub
        };
        // Pipeline.
        let reading = cache.reading.clone().unwrap_or_default();
        let wall = reading.counters.wall_s;
        let threads: Vec<super::snapshot::ThreadBusyInfo> = reading
            .threads
            .iter()
            .map(|(name, busy)| super::snapshot::ThreadBusyInfo {
                name: name.clone(),
                busy_s: *busy,
                busy_fraction: if wall > 0.0 { busy / wall } else { 0.0 },
                busy_fraction_1s: cache
                    .busy_1s
                    .iter()
                    .find(|(n, _)| n == name)
                    .map(|(_, f)| *f),
            })
            .collect();
        // Somme partant de +0,0 (la somme vide de `Iterator::sum` vaut −0,0).
        let busy_threads = threads.iter().fold(0.0, |a, t| a + t.busy_fraction);
        let busy_threads_1s =
            (!cache.busy_1s.is_empty()).then(|| cache.busy_1s.iter().fold(0.0, |a, (_, f)| a + f));
        let l = &self.lat;
        let pipeline = PipelineInfo {
            running: !sh.stopping.load(std::sync::atomic::Ordering::Acquire)
                && !sh.paused.load(std::sync::atomic::Ordering::Acquire),
            segments: sh
                .source0()
                .segments
                .load(std::sync::atomic::Ordering::Acquire),
            threads_config: [cfg.front_threads, 1, cfg.ldpc_threads],
            realtime_held: cache.reading.is_some()
                && reading.counters.states_lost == 0
                && !reading.counters.worker_panicked,
            counters: reading.counters.clone(),
            queues: reading.queues,
            threads,
            busy_threads,
            busy_threads_1s,
            tracking: reading.tracking,
            stats_age_ms: cache.refreshed_ms.map(|t| now_ms.saturating_sub(t)),
            stats_refresh_ms: cache.refresh_ms,
            stats_refresh_ms_max: cache.refresh_ms_max,
            stats_period_ms: cache.period_ms.max(super::STATS_PERIOD_MS),
            latency_ms: StageLatencies {
                submit: submit_lat,
                input_wait: l.input_wait.summary(),
                front: l.front.summary(),
                front_order_wait: l.order_wait.summary(),
                front_lock_wait: l.lock_wait.summary(),
                finalize: l.finalize.summary(),
                analysis: l.analysis.summary(),
                demod: l.demod.summary(),
                calib_wait: l.calib_wait.summary(),
                calib: l.calib.summary(),
                ldpc_wait: l.ldpc_wait.summary(),
                ldpc: l.ldpc.summary(),
                state_total: l.state_total.summary(),
                ingest: l.ingest.summary(),
            },
        };
        // Blocs.
        let mut blocks = self.blocks.clone();
        blocks.loss_decoded_states = ratio(blocks.decoded, blocks.shown);
        let lost_states = reading.counters.states_lost + reading.counters.states_undecodable;
        blocks.loss_with_lost_states = ratio(
            blocks.decoded,
            blocks.shown + lost_states * blocks.per_state,
        );
        // Progression et débits.
        let progress = p.manifest.as_ref().map(|m| ProgressInfo {
            verified_bytes: p.verified_bytes,
            file_size: m.file_size,
            fraction: if m.file_size > 0 {
                p.verified_bytes as f64 / m.file_size as f64
            } else {
                1.0
            },
            chunk_count: m.chunk_count,
            missing: p.chunks.missing,
            partial: p.chunks.partial,
            decoding: p.chunks.decoding,
            verified: p.chunks.verified,
            quarantined: p.chunks.quarantined,
            symbols_needed: p.symbols_needed,
            symbols_useful: p.symbols_useful,
        });
        let attach = self
            .attach
            .filter(|a| p.manifest.as_ref().map(|m| m.manifest_id) == Some(a.manifest_id));
        let completion = self
            .completion
            .filter(|c| p.manifest.as_ref().map(|m| m.manifest_id) == Some(c.manifest_id));
        let optical = attach.map(|a| p.verified_bytes.saturating_sub(a.verified_at_attach));
        let avg = attach.and_then(|a| {
            let end = completion.map_or(self.active_ms, |c| c.active_ms);
            let dt = end.saturating_sub(a.active_ms_at_attach);
            (dt > 0).then(|| {
                p.verified_bytes.saturating_sub(a.verified_at_attach) as f64 * 1e3 / dt as f64
            })
        });
        let (secs, useful) = match (completion, p.manifest.as_ref()) {
            (Some(c), Some(m)) => {
                let first = self
                    .tags
                    .iter()
                    .find(|(t, _)| *t == m.tag)
                    .map(|(_, ts)| *ts);
                match (first, c.sensor_ts) {
                    (Some(a), Some(b)) => {
                        let s = b.saturating_sub(a) as f64 * 1e-9;
                        (Some(s), (s > 0.0).then(|| m.file_size as f64 / 1024.0 / s))
                    }
                    _ => (None, None),
                }
            }
            _ => (None, None),
        };
        let throughput = ThroughputInfo {
            window_ms: WINDOW_MS,
            window: self.window.rates(&self.rate_sample(now_ms, &p, sh)),
            optical_verified_bytes: optical,
            resumed_verified_bytes: attach.map(|a| a.verified_at_attach),
            verified_bytes_per_s_avg: avg,
            seconds_useful_to_complete: secs,
            useful_kio_s_sensor: useful,
            aimed_s_union: attach.map(|a| self.aimed_s.saturating_sub(a.aimed_at_attach)),
        };
        // Processeur, processus, appareil.
        let cpu = CpuSection {
            probe: cfg.cpu_probe && vq_sys::affinity::supported(),
            frames_by_core: self
                .frames_by_core
                .iter()
                .enumerate()
                .filter(|(_, &n)| n > 0)
                .map(|(core, &frames)| CoreFrames { core, frames })
                .collect(),
            frames_core_changed: self.frames_core_changed,
            frames_without_core: self.frames_without_core,
            pin_plan: (full && cfg.pins_requested()).then(|| super::pinning::PinPlan::of(cfg)),
            pinning: if full {
                lock(&sh.pins).clone()
            } else {
                Vec::new()
            },
            topology: if full {
                sh.topology.clone()
            } else {
                Vec::new()
            },
            cur_khz: cache.cur_khz.clone(),
        };
        let process = ProcessInfo {
            status: cache.proc,
            cpu_time_ns: cache.cpu_time_ns,
            cpu_cores_1s: cache.cpu_cores_1s,
            cpu_cores_avg: match (cache.cpu_time_ns, sh.cpu_base_ns, cache.refreshed_ms) {
                (Some(ns), Some(base), Some(t)) if t > 0 => {
                    Some(ns.saturating_sub(base) as f64 / 1e6 / t as f64)
                }
                _ => None,
            },
        };
        let device = match &self.device {
            Some((d, t)) => DeviceInfo {
                thermal_status_name: d.thermal_status.and_then(thermal_name).map(str::to_owned),
                state: d.clone(),
                age_ms: Some(now_ms.saturating_sub(*t)),
            },
            None => DeviceInfo::default(),
        };
        let trace = match &self.trace {
            Some(t) => TraceInfo {
                active: true,
                lines: t.lines,
                run_id: Some(t.run_id.clone()),
            },
            None => TraceInfo {
                active: false,
                lines: self.last_trace_lines,
                run_id: None,
            },
        };
        FastSnapshot {
            abi: crate::runtime::ABI_VERSION,
            profile: "FF1".into(),
            state: display_state(&p, &self.foreign),
            paused: self.paused || self.pause_requested,
            finished: self.finished,
            accept: Some(self.accept),
            error: p.error.clone(),
            background_error: self.background_error.clone(),
            last_rejection: p.last_rejection.clone(),
            refusal: self.refusal.clone(),
            time: TimeInfo {
                since_create_ms: now_ms,
                active_ms: self.active_ms,
                first_frame_ms: totals.first_ms,
                attach_ms: attach.map(|a| a.t_ms),
                complete_ms: completion.map(|c| c.t_ms),
            },
            frames,
            states: self.states.clone(),
            blocks,
            ingest: *self.fusion.ingest().stats(),
            manifest: p.manifest.as_ref().map(manifest_view),
            pending_manifest: p
                .pending_manifest
                .as_ref()
                .filter(|_| !pending_is_foreign(&p, &self.foreign))
                .map(manifest_view),
            foreign_manifests: self.foreign.clone(),
            progress,
            throughput,
            final_file: self.final_file.clone(),
            events: self.events.iter().cloned().collect(),
            pipeline,
            cpu,
            process,
            device,
            storage: StorageInfo {
                temp_disk_bytes: p.temp_disk_bytes,
                temp_disk_cap: p.temp_disk_cap,
                prebuffer_symbols: p.prebuffer_symbols,
            },
            rx_counters: p.counters.clone(),
            fingerprint: self.fingerprint.as_ref().map(Fingerprints::info),
            trace,
            config: full.then(|| config_view(cfg)),
            sources: sh
                .slots()
                .map(|slot| self.source_view(slot, sh, now_ms))
                .collect(),
            fusion: self.fusion.stats(),
        }
    }

    /// Vue d'une source (instantané).
    fn source_view(&self, slot: &SourceSlot, sh: &Shared, now: u64) -> SourceView {
        use std::sync::atomic::Ordering;
        let empty = SourceCounters::default();
        let c = self.per_source.get(slot.index as usize).unwrap_or(&empty);
        let (frames, observation, submit_ms, standby) = {
            let s: std::sync::MutexGuard<'_, SubmitSide> = lock(&slot.submit);
            let fps = match (s.first_ts, s.frames.last_timestamp_ns) {
                (Some(a), Some(b)) if b > a && s.ts_frames > 1 => {
                    Some((s.ts_frames - 1) as f64 / (b.saturating_sub(a) as f64 / 1e9))
                }
                _ => None,
            };
            (
                FramesInfo {
                    processed: c.frames_processed,
                    locked: c.frames_locked,
                    with_banner: c.frames_with_banner,
                    ..s.frames.clone()
                },
                ObservationInfo {
                    last: s.meta,
                    first_timestamp_ns: s.first_ts,
                    frames_with_timestamp: s.ts_frames,
                    fps_sensor_avg: fps,
                },
                s.submit_ms.summary(),
                {
                    let (exempt, exempt_implicit) = sh.exemption(slot);
                    StandbyInfo {
                        enabled: sh.standby_enabled(),
                        exempt,
                        exempt_implicit,
                        active: s.standby_since.is_some(),
                        entries: s.standby_entries,
                        frames_skipped: s.frames.skipped_standby,
                        standby_ms: s.standby_ms
                            + s.standby_since.map_or(0, |t| now.saturating_sub(t)),
                        frames_without_banner: slot.watch.frames_without_banner(),
                        wakeups: s.wakeups,
                        wake_frames_skipped: s.wake_frames_skipped,
                        wake_frames_skipped_max: s.wake_frames_skipped_max,
                        last_banner_age_ms: slot.banner_seen.load(Ordering::Acquire).then(|| {
                            now.saturating_sub(slot.last_banner_ms.load(Ordering::Acquire))
                        }),
                    }
                },
            )
        };
        let reading = lock(&slot.reading).clone();
        let shape = *lock(&slot.shape);
        let mut blocks = c.blocks.clone();
        blocks.loss_decoded_states = ratio(blocks.decoded, blocks.shown);
        let pipeline = match &reading {
            Some(r) => {
                let lost = r.counters.states_lost + r.counters.states_undecodable;
                blocks.loss_with_lost_states =
                    ratio(blocks.decoded, blocks.shown + lost * blocks.per_state);
                SourcePipeline {
                    counters: r.counters.clone(),
                    realtime_held: r.counters.states_lost == 0 && !r.counters.worker_panicked,
                    queues: r.queues,
                }
            }
            None => SourcePipeline::default(),
        };
        SourceView {
            index: slot.index,
            running: slot.running.load(Ordering::Acquire),
            stopped: slot.stopped.load(Ordering::Acquire),
            declarations: slot.declarations.load(Ordering::Acquire),
            info: lock(&slot.info).clone(),
            threads_config: [shape.front_threads, 1, shape.ldpc_threads],
            input_queue: shape.input_queue,
            segments: slot.segments.load(Ordering::Acquire),
            frames,
            observation,
            states: c.states.clone(),
            blocks,
            standby,
            aimed_s: c.aimed_s,
            stalls: StallInfo {
                open_ms: slot
                    .watch
                    .open_gap()
                    .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
                    .filter(|&ms| ms >= STALL_MS),
                ..c.stalls.clone()
            },
            latency_ms: SourceLatencies {
                input_wait: c.lat.input_wait.summary(),
                front_lock_wait: c.lat.lock_wait.summary(),
                front: c.lat.front.summary(),
                analysis: c.lat.analysis.summary(),
                demod: c.lat.demod.summary(),
                finalize: c.lat.finalize.summary(),
                calib: c.lat.calib.summary(),
                ldpc: c.lat.ldpc.summary(),
                state_total: c.lat.state_total.summary(),
            },
            types: c.types.iter().map(|(_, t)| t.clone()).collect(),
            pipeline,
            submit_ms,
        }
    }
}

/// Verdict d'un fichier publié. Avec `reread` (finalisation demandée par l'application), PASS
/// exige le SHA-256 RELU sur disque égal au manifeste et à `expect` ; un échec de relecture donne
/// FAIL. Sans `reread` (chemin interne de fermeture, jamais rendu à l'application), le SHA-256
/// calculé par `vq-rx` à la publication fait foi.
pub(crate) fn file_verdict(
    f: &FinalFileInfo,
    reread: bool,
    reread_error: Option<&str>,
    expect: Option<&str>,
) -> (String, String) {
    let fail = |m: String| ("FAIL".to_owned(), m);
    let checked = match (&f.sha256_reread, reread) {
        (Some(s), _) => s.as_str(),
        (None, true) => {
            return fail(match reread_error {
                Some(e) => format!("fichier publié mais NON relu : {e}"),
                None => "fichier publié mais NON relu".into(),
            })
        }
        (None, false) => f.sha256.as_str(),
    };
    if checked != f.manifest_sha256 {
        return fail(if f.sha256_reread.is_some() {
            "SHA-256 du fichier relu différent du manifeste".into()
        } else {
            "SHA-256 différent du manifeste".into()
        });
    }
    if expect.is_some_and(|e| !e.eq_ignore_ascii_case(checked)) {
        return fail("SHA-256 du fichier différent de expect_sha256".into());
    }
    (
        "PASS".into(),
        if f.sha256_reread.is_some() {
            "fichier reconstruit, SHA-256 relu identique".into()
        } else {
            "fichier reconstruit, SHA-256 identique (calculé par vq-rx)".into()
        },
    )
}

/// État affiché : celui de `vq-rx`, sauf un manifeste en attente déjà écarté par ce handle
/// (filtres du mode `first`, refus de taille ou de place), qui ne demande aucune confirmation :
/// on revient à l'état de la session active, sinon à la recherche (même règle que l'état
/// affiché du profil P0).
pub(crate) fn display_state(p: &Progress, foreign: &[ForeignManifest]) -> String {
    let mut st = p.state;
    if st == RxState::AwaitConfirmation && pending_is_foreign(p, foreign) {
        st = match &p.manifest {
            Some(_) if p.final_file.is_some() => RxState::Complete,
            Some(m) if p.chunks.verified == m.chunk_count => RxState::FinalVerify,
            Some(_) => RxState::Receiving,
            None => RxState::Searching,
        };
    }
    state_name(st)
}

fn pending_is_foreign(p: &Progress, foreign: &[ForeignManifest]) -> bool {
    p.pending_manifest.as_ref().is_some_and(|m| {
        let id = hex(&m.manifest_id);
        foreign.iter().any(|f| f.manifest_id == id)
    })
}

fn config_view(c: &FastConfig) -> ConfigView {
    ConfigView {
        front_threads: c.front_threads,
        calib_threads: 1,
        ldpc_threads: c.ldpc_threads,
        input_queue: c.input_queue,
        calib_queue: c.calib_queue,
        ldpc_queue: c.ldpc_queue,
        degrade: c.degrade,
        skip_covered_backlog: c.skip_covered_backlog,
        ldpc_cap_backlog: c.ldpc_cap_backlog,
        ldpc_capped_iterations: c.ldpc_capped_iterations,
        register_every: c.register_every,
        tracking: c.tracking,
        back_tolerance: c.back_tolerance,
        experimental_codes: c.experimental_codes,
        pin_mode: c.pins_requested().then_some(c.pin_mode),
        cpu_probe: c.cpu_probe,
        accept: Some(c.accept),
        expect_sha256: c.expect_sha256.clone(),
        tag: c.tag.clone(),
        decode_threads: c.decode_threads,
        auto_finalize: c.auto_finalize,
        fingerprint: c.fingerprint,
        neighbor_eq: c.neighbor_eq,
        max_file_size_bytes: c.max_file_size_bytes,
        disk_budget_bytes: c.disk_budget_bytes,
        max_pipeline_threads: c.pipeline_budget(),
        fusion_symbol_window: c.fusion_symbol_window,
        fusion_state_window: c.fusion_state_window,
        standby_after_frames: c.standby_frames(),
        standby_every: c.standby_every,
        standby_exempt: c.standby_exempt.clone(),
        standby_single_source: c.standby_single_source,
        ruler_purity: c.ruler_purity,
    }
}

/// SHA-256 d'un fichier, relu par blocs de 1 Mio.
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lot L8c : l'égaliseur à voisinage figure dans les réglages effectifs (instantané complet
    /// et ligne `start` de la trace).
    #[test]
    fn config_view_reports_the_neighbor_equalizer() {
        let off = FastConfig::parse("").unwrap();
        assert!(!config_view(&off).neighbor_eq);
        let on = FastConfig::parse(r#"{"neighbor_eq": true}"#).unwrap();
        let v = config_view(&on);
        assert!(v.neighbor_eq);
        let j = serde_json::to_value(&v).unwrap();
        assert_eq!(j["neighbor_eq"], serde_json::Value::Bool(true));
    }

    /// REC-H-01 : le seuil de pureté effectif paraît dans la vue de configuration (défaut 0.70
    /// depuis la décision du 2026-12-12, sinon la valeur donnée), écrit en JSON sous sa forme
    /// décimale courte.
    #[test]
    fn config_view_reports_the_ruler_purity() {
        let d = config_view(&FastConfig::parse("").unwrap());
        assert_eq!(d.ruler_purity.to_bits(), 0.70f32.to_bits());
        let j = serde_json::to_string(&d).unwrap();
        assert!(j.ends_with(r#","ruler_purity":0.7}"#), "{j}");
        let v = config_view(&FastConfig::parse(r#"{"ruler_purity": 0.95}"#).unwrap());
        assert_eq!(v.ruler_purity.to_bits(), 0.95f32.to_bits());
        let j = serde_json::to_string(&v).unwrap();
        assert!(j.ends_with(r#","ruler_purity":0.95}"#), "{j}");
    }

    fn published(sha: &str, manifest: &str, reread: Option<&str>) -> FinalFileInfo {
        FinalFileInfo {
            path: "f".into(),
            size: 1,
            sha256: sha.into(),
            safe_name: "f".into(),
            manifest_id: "00".into(),
            manifest_sha256: manifest.into(),
            sha256_reread: reread.map(str::to_owned),
        }
    }

    #[test]
    fn pass_requires_the_reread_sha256_when_finalization_asks_for_it() {
        let ok = published("aa", "aa", Some("aa"));
        assert_eq!(file_verdict(&ok, true, None, None).0, "PASS");
        // Relecture demandée mais impossible : jamais PASS.
        let unread = published("aa", "aa", None);
        let (st, why) = file_verdict(&unread, true, Some("relecture : introuvable"), None);
        assert_eq!(st, "FAIL");
        assert!(why.contains("NON relu"), "{why}");
        assert_eq!(file_verdict(&unread, true, None, None).0, "FAIL");
        // Chemin de fermeture (aucune relecture demandée) : SHA-256 de vq-rx.
        assert_eq!(file_verdict(&unread, false, None, None).0, "PASS");
        // Relu différent du manifeste.
        let bad = published("aa", "aa", Some("bb"));
        assert_eq!(file_verdict(&bad, true, None, None).0, "FAIL");
    }

    #[test]
    fn expect_sha256_applies_to_the_final_verdict() {
        let ok = published("aa", "aa", Some("aa"));
        assert_eq!(file_verdict(&ok, true, None, Some("AA")).0, "PASS");
        let (st, why) = file_verdict(&ok, true, None, Some("bb"));
        assert_eq!(st, "FAIL");
        assert!(why.contains("expect_sha256"), "{why}");
    }
}
