//! Côté réception : le [`Receiver`] et tout ce qui touche au disque, possédé par un thread de
//! réception dédié.
//!
//! Le thread caméra ne fait que déposer des lots de paquets valides dans une file bornée
//! (`try_send`, jamais bloquant) ; ce thread les ingère, avance les décodages (threads de
//! travail de vq-rx), applique les commits et les fsync par lots, échantillonne la fenêtre de
//! débit, écrit la trace et lance la finalisation automatique.
//!
//! Il tient aussi les compteurs de l'entonnoir que le contrat confie à l'appelant
//! ([`CallerCounters`], docs/TRACE_FUNNEL.md) et, pendant une trace, la fenêtre d'identités des
//! paquets reçus ([`PacketWindow`]).

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver as ChanReceiver, RecvTimeoutError, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use vq_phy::Lane;
use vq_rx::{FragmentOutcome, Funnel, IngestOutcome, Progress, Receiver, RxState, SymbolOutcome};
use vq_wire::PacketV1;

use super::error::{panic_message, FfiError};
use super::frame::Batch;
use super::funnel::{self as fun, CallerCounters, FunnelHistory, PacketWindow};
use super::telemetry::Telemetry;
use super::trace::{thermal_name, DropReasons, TraceRecord, TraceWriter};
use super::util::{hex, lane_name_at, lock};
use super::window::{Sample, Window};
use super::Shared;

/// Attente maximale du thread de réception entre deux tours (ms).
const TICK_MS: u64 = 50;
/// Lots ingérés au plus par prise du verrou (les appels de l'interface restent servis).
const BATCHES_PER_LOCK: usize = 16;
/// Période des lignes `progress` de la trace (ms).
const TRACE_PROGRESS_MS: u64 = 1_000;
/// Manifestes refusés retenus (refus local, durée de vie du handle).
const MAX_REJECTED: usize = 64;

/// Classement réel des paquets d'une voie par le récepteur.
#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq, Eq)]
pub struct LaneRx {
    /// Paquets remis au récepteur.
    pub packets: u64,
    pub fragments_new: u64,
    pub fragments_duplicate: u64,
    pub fragments_for_verified: u64,
    pub fragment_conflicts: u64,
    pub symbols_new: u64,
    pub symbols_duplicate: u64,
    pub symbol_conflicts: u64,
    pub manifest_packets: u64,
    /// Autres issues (refus, tampon avant manifeste plein, collision…).
    pub other: u64,
}

/// Rattachement de la session active à ce handle (base du débit moyen).
#[derive(Debug, Clone, Copy)]
pub struct Attach {
    pub manifest_id: [u8; 32],
    /// Octets déjà vérifiés au rattachement (reprise : données venues du disque).
    pub verified_at_attach: u64,
    pub active_ms_at_attach: u64,
}

/// État possédé par le thread de réception (et lu par l'interface sous le même verrou).
pub struct RxCore {
    pub rx: Receiver,
    pub lanes: [LaneRx; 4],
    pub rejected: Vec<[u8; 32]>,
    pub window: Window,
    pub trace: Option<TraceWriter>,
    pub attach: Option<Attach>,
    /// Temps de réception active (ms) : depuis la première image, pauses exclues.
    pub active_ms: u64,
    last_tick_ms: Option<u64>,
    pub paused: bool,
    pub finalize_attempted: Option<[u8; 32]>,
    /// Dernière erreur d'une opération de fond (poll, finalisation, trace).
    pub last_error: Option<String>,
    /// Panique rattrapée dans le récepteur : son état n'est plus fiable, tout appel échoue.
    pub fatal: Option<String>,
    pub batches_ingested: u64,
    pub thermal_status: Option<i32>,
    /// Compteurs de l'entonnoir tenus par l'appelant (cumulés depuis l'ouverture du handle).
    pub caller: CallerCounters,
    /// Relevés de l'entonnoir pour les débits instantanés et moyens de l'instantané.
    pub funnel_history: FunnelHistory,
    /// Identités des paquets de la seconde en cours (trace active et `trace_packets` seulement).
    packet_window: Option<PacketWindow>,
    last_trace_progress_ms: u64,
    trace_seen_locks: u64,
    trace_complete_done: bool,
    trace_fail_done: bool,
}

impl RxCore {
    pub fn new(rx: Receiver) -> RxCore {
        RxCore {
            rx,
            lanes: [LaneRx::default(); 4],
            rejected: Vec::new(),
            window: Window::default(),
            trace: None,
            attach: None,
            active_ms: 0,
            last_tick_ms: None,
            paused: false,
            finalize_attempted: None,
            last_error: None,
            fatal: None,
            batches_ingested: 0,
            thermal_status: None,
            caller: CallerCounters::default(),
            funnel_history: FunnelHistory::default(),
            packet_window: None,
            last_trace_progress_ms: 0,
            trace_seen_locks: 0,
            trace_complete_done: false,
            trace_fail_done: false,
        }
    }

    /// Erreur si le récepteur est hors d'usage.
    pub fn check(&self) -> Result<(), FfiError> {
        match &self.fatal {
            Some(m) => Err(FfiError::Internal(format!(
                "récepteur hors d'usage après une panique ({m}) : détruire et recréer le handle"
            ))),
            None => Ok(()),
        }
    }

    pub fn is_rejected(&self, id: &[u8; 32]) -> bool {
        self.rejected.contains(id)
    }

    pub fn reject(&mut self, id: [u8; 32]) {
        if !self.rejected.contains(&id) {
            if self.rejected.len() == MAX_REJECTED {
                self.rejected.remove(0);
            }
            self.rejected.push(id);
        }
    }

    pub fn ingest_batch(&mut self, batch: &Batch) {
        self.batches_ingested += 1;
        for o in batch.iter() {
            self.ingest(o.lane, &o.packet);
        }
    }

    fn ingest(&mut self, lane: Lane, pkt: &PacketV1) {
        let outcome = self.rx.ingest_v1(pkt);
        self.caller.record(pkt, outcome);
        if let Some(w) = self.packet_window.as_mut() {
            w.record(lane, pkt, outcome);
        }
        let st = &mut self.lanes[lane.index()];
        st.packets += 1;
        match outcome {
            IngestOutcome::Fragment(FragmentOutcome::New) => st.fragments_new += 1,
            IngestOutcome::Fragment(FragmentOutcome::Duplicate) => st.fragments_duplicate += 1,
            IngestOutcome::Fragment(FragmentOutcome::Conflict) => st.fragment_conflicts += 1,
            IngestOutcome::Fragment(FragmentOutcome::ForVerifiedChunk)
            | IngestOutcome::Symbol(SymbolOutcome::ForVerifiedChunk) => {
                st.fragments_for_verified += 1
            }
            IngestOutcome::Symbol(SymbolOutcome::Stored) => {
                st.fragments_new += 1;
                st.symbols_new += 1;
            }
            IngestOutcome::Symbol(SymbolOutcome::Duplicate | SymbolOutcome::BufferDuplicate) => {
                st.fragments_new += 1;
                st.symbols_duplicate += 1;
            }
            IngestOutcome::Symbol(SymbolOutcome::Conflict) => {
                st.fragments_new += 1;
                st.symbol_conflicts += 1;
            }
            IngestOutcome::Symbol(SymbolOutcome::Buffered) => st.fragments_new += 1,
            IngestOutcome::Manifest(_) => st.manifest_packets += 1,
            _ => st.other += 1,
        }
        // Aucune confirmation automatique : un nouveau manifeste reste en attente de l'accord
        // de l'utilisateur (`confirm`). Seule la reprise d'une session déjà acceptée (même
        // manifest_id, ManifestOutcome::Resumed) est faite par le récepteur lui-même.
    }

    /// Rattachement immédiat après une confirmation ou une reprise explicite (appel de
    /// l'interface, sous le verrou du récepteur).
    pub fn refresh_attach(&mut self, now_ms: u64, shared: &Shared) {
        let p = self.rx.snapshot();
        if self.update_attach(&p) {
            let tele = lock(&shared.telemetry).clone();
            let active = self.active_ms_at(now_ms, &tele);
            self.on_new_session(now_ms, active, &p, &tele);
        }
    }

    /// Met à jour le rattachement de la session active (base du débit moyen) ; vrai si une
    /// nouvelle session (autre `manifest_id`) vient d'être rattachée.
    fn update_attach(&mut self, p: &Progress) -> bool {
        let id = p.manifest.as_ref().map(|m| m.manifest_id);
        match (id, self.attach) {
            (Some(id), Some(a)) if a.manifest_id == id => false,
            (Some(id), _) => {
                self.attach = Some(Attach {
                    manifest_id: id,
                    verified_at_attach: p.verified_bytes,
                    active_ms_at_attach: self.active_ms,
                });
                true
            }
            (None, _) => {
                self.attach = None;
                false
            }
        }
    }

    /// Nouvelle session active : base des débits moyens au relevé courant (temps actif
    /// `active_ms`), et lignes de trace `complete`/`fail` de nouveau attendues pour elle.
    fn on_new_session(&mut self, now_ms: u64, active_ms: u64, p: &Progress, tele: &Telemetry) {
        let f = self.funnel(p, tele);
        self.funnel_history
            .rebase(now_ms, active_ms, tele.first_lock_ms.is_some(), f);
        self.trace_complete_done = p.final_file.is_some();
        self.trace_fail_done = false;
    }

    /// Tous les chunks de la session active sont prouvés (ou le fichier est publié) : les
    /// octets utiles de la session ne bougeront plus.
    fn session_complete(p: &Progress) -> bool {
        p.manifest.is_some() && (p.final_file.is_some() || p.chunks.verified >= p.chunk_count)
    }

    /// Tour périodique : décodages, finalisation automatique, fenêtre, trace.
    fn tick(&mut self, now_ms: u64, shared: &Shared) {
        if let Some(last) = self.last_tick_ms {
            let started = lock(&shared.telemetry).first_frame_ms.is_some();
            if started && !self.paused {
                self.active_ms += now_ms.saturating_sub(last);
            }
        }
        self.last_tick_ms = Some(now_ms);
        if let Err(e) = self.rx.poll() {
            self.last_error = Some(e.to_string());
        }
        if shared.config.auto_finalize && self.rx.state() == RxState::FinalVerify {
            let id = self.rx.snapshot().manifest.map(|m| m.manifest_id);
            if id.is_some() && self.finalize_attempted != id {
                self.finalize_attempted = id;
                if let Err(e) = self.rx.finalize() {
                    self.last_error = Some(format!("finalisation automatique : {e}"));
                }
            }
        }
        let progress = self.rx.snapshot();
        let new_session = self.update_attach(&progress);
        let tele = lock(&shared.telemetry).clone();
        let sample = self.sample(now_ms, &tele, &progress);
        self.window.maybe_push(sample);
        let locked_once = tele.first_lock_ms.is_some();
        if new_session {
            // Reprise automatique (manifeste d'une session acceptée revu à l'écran).
            self.on_new_session(now_ms, self.active_ms, &progress, &tele);
        }
        let complete = Self::session_complete(&progress);
        if complete && !self.funnel_history.is_frozen() {
            let f = self.funnel(&progress, &tele);
            self.funnel_history.freeze(now_ms, self.active_ms, f);
        } else if !complete && self.funnel_history.is_frozen() {
            self.funnel_history.unfreeze();
        }
        if self.funnel_history.due(now_ms, locked_once) {
            let f = self.funnel(&progress, &tele);
            self.funnel_history
                .push(now_ms, self.active_ms, locked_once, f);
        }
        if self.trace.is_some() {
            if let Err(e) = self.trace_tick(now_ms, shared, &tele, &progress) {
                self.last_error = Some(format!("trace arrêtée : {e}"));
                self.trace = None;
                self.packet_window = None;
            }
        }
    }

    /// Relevé complet de l'entonnoir (docs/TRACE_FUNNEL.md §6.1) : progression `p` du
    /// récepteur, télémétrie `tele` (lue APRÈS `p` ou sous le verrou du récepteur), compteurs
    /// de l'appelant et partage optique/repris de la session active rattachée.
    pub fn funnel(&self, p: &Progress, tele: &Telemetry) -> Funnel {
        let attached = self
            .attach
            .filter(|a| p.manifest.as_ref().map(|m| m.manifest_id) == Some(a.manifest_id));
        fun::build(
            p,
            tele,
            &self.caller,
            attached.map(|a| a.verified_at_attach),
        )
    }

    /// Temps de réception actif à `now_ms` : celui du dernier tour, plus le temps écoulé depuis
    /// s'il court (images déjà reçues, pas de pause).
    pub fn active_ms_at(&self, now_ms: u64, tele: &Telemetry) -> u64 {
        match self.last_tick_ms {
            Some(t) if tele.first_frame_ms.is_some() && !self.paused => {
                self.active_ms + now_ms.saturating_sub(t)
            }
            _ => self.active_ms,
        }
    }

    /// Compteurs cumulés courants (base des grandeurs instantanées).
    pub fn sample(&self, now_ms: u64, tele: &Telemetry, p: &Progress) -> Sample {
        Sample {
            t_ms: now_ms,
            frames: tele.frames_processed,
            sensor_ts_ns: tele.last_sensor_ts_ns,
            proc_ns_sum: tele.proc_ns_sum,
            lane_ok: std::array::from_fn(|i| tele.lanes[i].crc_ok),
            lane_attempted: std::array::from_fn(|i| tele.lanes[i].attempted),
            manifest_id: p.manifest.as_ref().map(|m| m.manifest_id),
            verified_bytes: p.verified_bytes,
            symbols_unique: p.counters.symbols_unique,
            fragments_new: p.counters.fragments_new,
        }
    }

    /// Octets vérifiés pendant la vie de ce handle pour la session active, et temps actif
    /// correspondant (ms).
    pub fn optical_progress(&self, p: &Progress) -> Option<(u64, u64)> {
        let a = self.attach?;
        if p.manifest.as_ref().map(|m| m.manifest_id) != Some(a.manifest_id) {
            return None;
        }
        Some((
            p.verified_bytes.saturating_sub(a.verified_at_attach),
            self.active_ms.saturating_sub(a.active_ms_at_attach),
        ))
    }

    // ------------------------------------------------------------------ trace

    pub fn trace_record(
        &self,
        event: &str,
        now_ms: u64,
        shared: &Shared,
        tele: &Telemetry,
        p: &Progress,
    ) -> Option<TraceRecord> {
        let w = self.trace.as_ref()?;
        let mut r = w.record(event, shared.now_ns());
        let rates = self.window.rates(&self.sample(now_ms, tele, p));
        r.frame_id = tele.frames_processed.checked_sub(1);
        r.fps_effective = rates.fps_processing;
        r.packets_valid = Some(tele.lanes.iter().map(|l| l.crc_ok).sum());
        r.unique_symbols = Some(p.counters.symbols_unique);
        r.duplicate_symbols = Some(p.counters.symbols_duplicate);
        r.verified_bytes = Some(p.verified_bytes);
        r.partial_chunks = Some(p.chunks.partial);
        r.verified_chunks = Some(p.chunks.verified);
        r.rs_failures = Some(tele.lanes.iter().map(|l| l.rs_crc_failures()).sum());
        r.dropped_frames = Some(tele.frames_busy + tele.frames_backlog_dropped);
        r.rss_bytes = vq_sys::sysprobe::rss_bytes();
        r.cpu_time_ns = vq_sys::sysprobe::process_cpu_time_ns();
        r.disk_temp_bytes = Some(p.temp_disk_bytes);
        r.thermal_status = self
            .thermal_status
            .and_then(thermal_name)
            .map(str::to_owned);
        r.exposure_ns = tele.last_exposure_ns;
        r.iso = tele.last_iso;
        r.frame_duration_ns = tele.last_frame_duration_ns;
        r.readout_skew_ns = tele.last_readout_skew_ns;
        if let Some((w, h, _)) = tele.last_dims {
            r.roi_width = Some(w);
            r.roi_height = Some(h);
        }
        r.estimated_cell_pitch = tele.last_lock.map(|l| l.macro_cell_px);
        let active = tele.active_lanes();
        r.active_lanes = tele.last_lock.map(|_| {
            (0..4)
                .filter(|&i| active[i])
                .map(lane_name_at)
                .collect::<String>()
        });
        r.time_to_lock_ms = tele
            .first_lock_ms
            .zip(tele.first_frame_ms)
            .map(|(l, f)| l.saturating_sub(f));
        r.time_to_relock_ms = tele.last_relock_ms;
        r.recovered_tile_count = tele.last_lock.map(|l| u32::from(l.tiles_with_packets));
        if let Some(a) = self.attach {
            r.cache_verified_bytes = Some(a.verified_at_attach);
        }
        r.optical_verified_bytes = self.optical_progress(p).map(|(b, _)| b);
        r.drop_reasons = Some(DropReasons {
            busy: tele.frames_busy,
            backlog_full: tele.frames_backlog_dropped,
            invalid_input: tele.frames_invalid,
            paused: tele.frames_paused,
            timestamp_gaps: tele.timestamp_gap_frames,
        });
        let m = p.manifest.as_ref().or(p.pending_manifest.as_ref());
        r.manifest_id = m.map(|m| hex(&m.manifest_id));
        r.size = m.map(|m| m.file_size);
        Some(r)
    }

    pub fn trace_event(
        &mut self,
        event: &str,
        now_ms: u64,
        shared: &Shared,
        reason: Option<String>,
    ) -> Result<(), FfiError> {
        let p = self.rx.snapshot();
        let tele = lock(&shared.telemetry).clone();
        if let Some(mut r) = self.trace_record(event, now_ms, shared, &tele, &p) {
            r.reason = reason;
            if event == "progress" {
                r.funnel = Some(self.funnel(&p, &tele));
            }
            if let Some(w) = self.trace.as_mut() {
                w.write(&r)?;
                w.flush()?;
            }
        }
        Ok(())
    }

    fn trace_tick(
        &mut self,
        now_ms: u64,
        shared: &Shared,
        tele: &Telemetry,
        p: &Progress,
    ) -> Result<(), FfiError> {
        let mut lines = Vec::new();
        if tele.lock_acquisitions > self.trace_seen_locks {
            self.trace_seen_locks = tele.lock_acquisitions;
            lines.extend(self.trace_record("lock", now_ms, shared, tele, p));
        }
        if now_ms
            >= self
                .last_trace_progress_ms
                .saturating_add(TRACE_PROGRESS_MS)
        {
            self.last_trace_progress_ms = now_ms;
            if let Some(mut base) = self.trace_record("progress", now_ms, shared, tele, p) {
                let rates = self.window.rates(&self.sample(now_ms, tele, p));
                // Lignes par voie : sans entonnoir (`funnel` est global).
                for (i, lane) in tele.lanes.iter().enumerate() {
                    let mut r = base.clone();
                    r.lane = Some(lane_name_at(i).into());
                    r.packets_valid = Some(lane.crc_ok);
                    r.rs_failures = Some(lane.rs_crc_failures());
                    r.fps_effective = rates.fps_processing;
                    lines.push(r);
                }
                base.funnel = Some(self.funnel(p, tele));
                let tiles = TraceRecord::tiles_line(&base, tele.tile_views());
                let packets = self
                    .packet_window
                    .as_mut()
                    .map(|w| TraceRecord::packets_line(&base, w.close(base.monotonic_ns)));
                lines.push(base);
                lines.push(tiles);
                lines.extend(packets);
            }
        }
        if let Some(f) = p.final_file.as_ref().filter(|_| !self.trace_complete_done) {
            self.trace_complete_done = true;
            if let Some(mut r) = self.trace_record("complete", now_ms, shared, tele, p) {
                r.funnel = Some(self.funnel(p, tele));
                r.size = Some(f.size);
                r.expected_sha256 = p.manifest.as_ref().map(|m| hex(&m.file_sha256));
                r.actual_sha256 = Some(hex(&f.sha256));
                r.status = Some(if r.expected_sha256 == r.actual_sha256 {
                    "PASS".into()
                } else {
                    "FAIL".into()
                });
                lines.push(r);
            }
        }
        if p.state == RxState::Error && !self.trace_fail_done {
            self.trace_fail_done = true;
            if let Some(mut r) = self.trace_record("fail", now_ms, shared, tele, p) {
                r.funnel = Some(self.funnel(p, tele));
                r.status = Some("FAIL".into());
                r.reason = p.error.clone();
                r.expected_sha256 = p.manifest.as_ref().map(|m| hex(&m.file_sha256));
                lines.push(r);
            }
        }
        if let Some(w) = self.trace.as_mut() {
            for r in &lines {
                w.write(r)?;
            }
            if !lines.is_empty() {
                w.flush()?;
            }
        }
        Ok(())
    }

    /// Démarre la trace (remplace une trace en cours).
    pub fn start_trace(
        &mut self,
        w: TraceWriter,
        now_ms: u64,
        shared: &Shared,
    ) -> Result<(), FfiError> {
        self.trace = Some(w);
        self.packet_window = shared
            .config
            .trace_packets
            .then(|| PacketWindow::new(shared.now_ns()));
        self.trace_seen_locks = lock(&shared.telemetry).lock_acquisitions;
        self.trace_complete_done = self.rx.snapshot().final_file.is_some();
        self.trace_fail_done = false;
        self.last_trace_progress_ms = now_ms;
        self.trace_event(
            "start",
            now_ms,
            shared,
            Some("trace locale démarrée".into()),
        )
    }

    /// Ligne `progress` finale, ligne `packets` de la fenêtre entamée, puis fermeture de la
    /// trace.
    pub fn stop_trace(&mut self, now_ms: u64, shared: &Shared) -> Result<(), FfiError> {
        if self.trace.is_none() {
            return Ok(());
        }
        let r = self
            .trace_event("progress", now_ms, shared, Some("arrêt de la trace".into()))
            .and_then(|()| self.trace_last_packets(now_ms, shared));
        let flushed = self.trace.as_mut().map(|w| w.flush());
        self.trace = None;
        self.packet_window = None;
        r?;
        flushed.unwrap_or(Ok(()))
    }

    /// Ligne `packets` de la fenêtre en cours à l'arrêt de la trace (fenêtre plus courte qu'une
    /// seconde, bornes exactes dans la ligne).
    fn trace_last_packets(&mut self, now_ms: u64, shared: &Shared) -> Result<(), FfiError> {
        if self.packet_window.is_none() {
            return Ok(());
        }
        let p = self.rx.snapshot();
        let tele = lock(&shared.telemetry).clone();
        let Some(base) = self.trace_record("packets", now_ms, shared, &tele, &p) else {
            return Ok(());
        };
        let Some(view) = self
            .packet_window
            .as_mut()
            .map(|w| w.close(base.monotonic_ns))
        else {
            return Ok(());
        };
        let line = TraceRecord::packets_line(&base, view);
        match self.trace.as_mut() {
            Some(w) => w.write(&line),
            None => Ok(()),
        }
    }
}

/// Boucle du thread de réception.
pub(crate) fn run(shared: Arc<Shared>, batches: ChanReceiver<Batch>) {
    loop {
        let first = match batches.recv_timeout(Duration::from_millis(TICK_MS)) {
            Ok(b) => Some(b),
            Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => None,
        };
        let closing = shared.closed.load(Ordering::Acquire);
        {
            let mut guard = lock(&shared.rx);
            let Some(core) = guard.as_mut() else { break };
            if core.fatal.is_some() {
                // Récepteur hors d'usage : on vide la file sans rien ingérer.
                while batches.try_recv().is_ok() {}
            } else {
                let now = shared.now_ms();
                let r = catch_unwind(AssertUnwindSafe(|| {
                    core.rx.set_time(now);
                    if let Some(b) = first {
                        core.ingest_batch(&b);
                    }
                    let mut n = 0;
                    // En fermeture, tout ce qui a été démodulé est ingéré avant d'arrêter.
                    while closing || n < BATCHES_PER_LOCK {
                        match batches.try_recv() {
                            Ok(b) => core.ingest_batch(&b),
                            Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
                        }
                        n += 1;
                    }
                    core.tick(now, &shared);
                    if closing {
                        if let Err(e) = core.rx.flush() {
                            core.last_error = Some(e.to_string());
                        }
                    }
                }));
                if let Err(p) = r {
                    core.fatal = Some(panic_message(p.as_ref()));
                }
            }
        }
        if closing {
            break;
        }
    }
}
