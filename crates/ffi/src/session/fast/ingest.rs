//! Côté ingestion de la session rapide, possédé par le fil `vq-ff1-ingest` (et lu par
//! l'interface sous le même verrou) : événements du pipeline → `Ff1Ingest` → `vq_rx::Receiver`
//! persistant, consentement, complétion, finalisation SHA-256, débits, empreintes, trace JSONL.
//!
//! Adaptation LOCALE de la chaîne de transport de `apps/cli/src/fastrealtime.rs` (consommateur
//! `consume`/`handle`) et de `apps/cli/src/fastdecode.rs` (`RxSide`, `note_tag`,
//! `sha_verdict`) : ces fonctions sont privées à la CLI (`pub(crate)`), qu'on ne modifie pas
//! dans ce lot (dette consignée au rapport `docs/reports/FF1_L8_android.md`). Écarts voulus :
//! horloge du récepteur = horloge monotone de la session (comme le profil P0 natif) au lieu de
//! l'horloge capteur ; décodages RaptorQ par `poll` non bloquant (fils de `vq-rx`) au lieu de
//! `run_until_idle` après chaque état ; reprise automatique d'une session persistée reconnue
//! (aucune confirmation demandée) ; consentement `manual` possible.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use sha2::{Digest, Sha256};
use vq_fast::ff1::realtime::{AbandonCause, FrameEvent, StateEvent};
use vq_fast::ff1::{Ff1Header, RealtimeEvent, StateDecoded};
use vq_rx::ff1::Ff1Ingest;
use vq_rx::{ManifestInfo, Progress, RxError, RxState};

use super::config::{Accept, FastConfig};
use super::snapshot::{
    BlocksInfo, ConfigView, CoreFrames, CpuSection, DeviceInfo, DeviceState, FastEvent,
    FastSnapshot, FinalFileInfo, FingerprintInfo, ForeignManifest, FramesInfo, ManifestView,
    PipelineInfo, ProcessInfo, ProgressInfo, StageLatencies, StatesInfo, StorageInfo,
    ThroughputInfo, TimeInfo, TraceInfo,
};
use super::stats::{LatencyHist, RateSample, RateWindow, WINDOW_MS};
use super::Shared;
use crate::session::error::FfiError;
use crate::session::trace::{thermal_name, GIT_COMMIT};
use crate::session::util::{hex, lock};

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

/// Rattachement de la session active à ce handle (base du débit moyen).
#[derive(Clone, Copy, Debug)]
struct Attach {
    manifest_id: [u8; 32],
    verified_at_attach: u64,
    active_ms_at_attach: u64,
    t_ms: u64,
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
    out: BufWriter<File>,
    run_id: String,
    lines: u64,
}

impl FastTrace {
    /// Crée (ou remplace) le fichier `path`.
    pub fn create(path: &Path) -> Result<FastTrace, FfiError> {
        let file = File::create(path).map_err(|e| FfiError::io("création de la trace", e))?;
        let launch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        Ok(FastTrace {
            out: BufWriter::new(file),
            // Identifiant local : processus et instant de démarrage, aucune donnée personnelle.
            run_id: format!("ff1-{}-{launch:x}", std::process::id()),
            lines: 0,
        })
    }

    fn write(&mut self, line: &TraceLine<'_>) -> Result<(), FfiError> {
        serde_json::to_writer(&mut self.out, line)
            .map_err(|e| FfiError::io("écriture de la trace", e.into()))?;
        self.out
            .write_all(b"\n")
            .map_err(|e| FfiError::io("écriture de la trace", e))?;
        self.lines += 1;
        self.out
            .flush()
            .map_err(|e| FfiError::io("écriture de la trace", e))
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
    pub ingest: Ff1Ingest,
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
    pub fn new(ingest: Ff1Ingest, cfg: &FastConfig) -> Result<IngestCore, FfiError> {
        Ok(IngestCore {
            ingest,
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

    /// Traite un événement du pipeline.
    pub fn handle(&mut self, ev: RealtimeEvent, now_ms: u64, sh: &Shared) {
        match ev {
            RealtimeEvent::Frame(e) => self.on_frame(&e),
            RealtimeEvent::State(e) => self.on_state(&e, now_ms, sh),
            RealtimeEvent::Abandoned(a) => match a.cause {
                AbandonCause::BeforeCalibration => self.states.abandoned_before_calibration += 1,
                AbandonCause::BeforeLdpc => self.states.abandoned_before_ldpc += 1,
            },
        }
    }

    fn on_frame(&mut self, e: &FrameEvent) {
        let f = &e.frame;
        self.frames.processed += 1;
        self.frames.locked += u64::from(f.locked);
        let banners = f.headers.iter().flatten().count();
        self.frames.with_banner += u64::from(banners > 0);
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

    fn on_state(&mut self, e: &StateEvent, now_ms: u64, sh: &Shared) {
        let st = &e.state;
        let r = &st.report;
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
        let rx = self.ingest.receiver_mut();
        rx.set_time(now_ms);
        self.ingest.ingest_state(st);
        self.confirm_pending(now_ms);
        self.refresh_attach(now_ms);
        if let Err(err) = self.ingest.receiver_mut().poll() {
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
        let Some(pm) = self.ingest.receiver().pending_manifest() else {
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
        match self.ingest.receiver_mut().confirm(pm.manifest_id) {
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
        self.ingest.receiver_mut().confirm(id)?;
        self.confirmed = Some(id);
        self.foreign.retain(|f| f.manifest_id != hex(&id));
        self.push_event("manifest_confirmed", now_ms, Some(hex(&id)));
        self.refresh_attach(now_ms);
        Ok(())
    }

    // ------------------------------------------------------------------ complétion

    fn check_completion(&mut self, now_ms: u64, _sh: &Shared) {
        let rx = self.ingest.receiver();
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
        let rx = self.ingest.receiver_mut();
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
        let started = lock(&sh.submit).first_ms.is_some();
        if let Some(last) = self.last_tick_ms {
            if started && !self.paused && !self.pause_requested && !self.finished {
                self.active_ms += now_ms.saturating_sub(last);
            }
        }
        self.last_tick_ms = Some(now_ms);
        let rx = self.ingest.receiver_mut();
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
            let p = self.ingest.receiver().snapshot();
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
            if let Err(e) = self.trace_line("progress", None, now_ms, sh, false) {
                self.background_error = Some(format!("trace arrêtée : {e}"));
                self.trace = None;
            }
        }
    }

    /// Identifiant de la session active de `vq-rx` (nom de son répertoire).
    fn active_id(&self) -> Option<[u8; 32]> {
        self.ingest.receiver().session_dir().and_then(|d| {
            d.file_name()
                .and_then(|n| n.to_str())
                .and_then(crate::session::util::parse_hex32)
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
                let verified = self.ingest.receiver().verified_bytes();
                if self.confirmed.is_none() {
                    // Reprise automatique d'une session persistée (vq-rx, sans confirmation) :
                    // elle est retenue par ce handle ; en mode `first`, un autre manifeste en
                    // attente ne doit pas la remplacer (`Receiver::confirm` fermerait la session
                    // reprise en cours de transfert). Les filtres `expect_sha256` et `tag`
                    // s'appliquent au verdict final.
                    self.confirmed = Some(id);
                    let m = self.ingest.receiver().snapshot().manifest;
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
        let submitted = lock(&sh.submit).frames.submitted;
        let st = self.ingest.stats();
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
        let rx = self.ingest.receiver_mut();
        rx.set_time(now_ms);
        rx.pause();
        if let Err(e) = rx.flush() {
            self.background_error = Some(format!("pause : {e}"));
        }
        if let Err(e) = self.trace_line("pause", None, now_ms, sh, false) {
            self.background_error = Some(format!("trace arrêtée : {e}"));
            self.trace = None;
        }
    }

    /// Destruction du handle sans finalisation : décodages en cours terminés et données rendues
    /// durables ; ni consentement, ni publication (pas de SHA-256 complet).
    pub fn close_flush(&mut self, now_ms: u64) {
        self.finished = true;
        let rx = self.ingest.receiver_mut();
        rx.set_time(now_ms);
        if let Err(e) = rx.run_until_idle() {
            self.background_error = Some(format!("décodages à la fermeture : {e}"));
        }
        if let Err(e) = self.ingest.receiver_mut().flush() {
            self.background_error = Some(format!("fsync à la fermeture : {e}"));
        }
    }

    /// Fin du flux (pipeline arrêté, événements ingérés) : décodages terminés, publication si
    /// complet, SHA-256 relu (si `reread`), rendu durable. Rend (statut, motif).
    pub fn finish(&mut self, now_ms: u64, sh: &Shared, reread: bool) -> (String, String) {
        self.finished = true;
        self.pause_requested = false;
        let rx = self.ingest.receiver_mut();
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
        if let Err(e) = self.ingest.receiver_mut().run_until_idle() {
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
        if let Err(e) = self.ingest.receiver_mut().flush() {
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
        if let Some(r) = &self.refusal {
            return ("REFUSED".into(), r.clone());
        }
        let rx = self.ingest.receiver();
        if rx.state() == RxState::Error {
            return ("SUSPENDED".into(), "session suspendue".into());
        }
        let st = self.ingest.stats();
        if st.symbols == 0 && st.manifests == 0 {
            return ("NOTHING_RECEIVED".into(), "rien reçu".into());
        }
        (
            "INCOMPLETE".into(),
            format!("{} chunks vérifiés", rx.chunk_counts().verified),
        )
    }

    pub fn final_file(&self) -> Option<FinalFileInfo> {
        self.final_file.clone()
    }

    // ------------------------------------------------------------------ appareil, trace

    pub fn set_device(&mut self, d: DeviceState, now_ms: u64) {
        self.device = Some((d, now_ms));
    }

    pub fn start_trace(&mut self, t: FastTrace, now_ms: u64, sh: &Shared) -> Result<(), FfiError> {
        self.trace = Some(t);
        self.last_trace_ms = now_ms;
        self.trace_line("start", Some("trace locale démarrée"), now_ms, sh, true)
    }

    pub fn stop_trace(&mut self, now_ms: u64, sh: &Shared) -> Result<(), FfiError> {
        if self.trace.is_none() {
            return Ok(());
        }
        let r = self.trace_line("stop", Some("arrêt de la trace"), now_ms, sh, false);
        if let Some(t) = self.trace.take() {
            self.last_trace_lines = t.lines;
        }
        r
    }

    /// Écrit une ligne `event` (instantané complet si `full`).
    pub fn trace_line(
        &mut self,
        event: &str,
        reason: Option<&str>,
        now_ms: u64,
        sh: &Shared,
        full: bool,
    ) -> Result<(), FfiError> {
        if self.trace.is_none() {
            return Ok(());
        }
        let snap = self.snapshot(now_ms, sh, full);
        let Some(t) = self.trace.as_mut() else {
            return Ok(());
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
        t.write(&line)
    }

    // ------------------------------------------------------------------ instantané

    /// Instantané (sections statiques — réglages, topologie, épinglage — si `full`).
    pub fn snapshot(&self, now_ms: u64, sh: &Shared, full: bool) -> FastSnapshot {
        let rx = self.ingest.receiver();
        let p = rx.snapshot();
        let cfg = &sh.cfg;
        let (sub, submit_lat) = {
            let s = lock(&sh.submit);
            (s.frames.clone(), s.submit_ms.summary())
        };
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
            segments: sh.segments.load(std::sync::atomic::Ordering::Acquire),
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
        };
        // Processeur, processus, appareil.
        let cpu = CpuSection {
            probe: cfg.cpu_probe && crate::affinity::supported(),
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
            abi: crate::ABI_VERSION,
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
                first_frame_ms: lock(&sh.submit).first_ms,
                attach_ms: attach.map(|a| a.t_ms),
                complete_ms: completion.map(|c| c.t_ms),
            },
            frames,
            states: self.states.clone(),
            blocks,
            ingest: *self.ingest.stats(),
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
