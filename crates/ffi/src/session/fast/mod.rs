//! Session rapide FF1 (lot L8, ADR 0012 D6) : récepteur temps réel `vq_fast::ff1::Ff1Realtime`
//! et transport du profil P0 inchangé (`vq_rx::ff1::Ff1Ingest` → `vq_rx::Receiver` persistant,
//! reprise après arrêt, SHA-256 final), en Rust pur (aucun JNI, aucun `unsafe`), piloté par
//! `jni_api` sur Android et directement par les tests et l'exemple `vq_ffi_fast_replay` sur PC.
//!
//! # Fils
//!
//! ```text
//! fil caméra ──submit()──► Ff1Realtime : front × F ─► étalonnage × 1 ─► LDPC × L
//!   (validation, verrou court,               (fils vq-ff1-*, épinglés en option)
//!    copie du plan Y, jamais d'E/S)                      │ événements (canal non borné)
//!                                                        ▼
//!                                  vq-ff1-ingest : Ff1Ingest → vq_rx::Receiver (disque,
//!                                  commits, fsync), consentement, complétion, SHA-256,
//!                                  débits, relevé des compteurs du pipeline (1 Hz), trace
//!                                                        │
//!                                  fils de décodage de vq-rx (RaptorQ + Merkle)
//! ```
//!
//! * **Fil caméra** ([`FastSession::submit`]) : refuse (code) une image invalide, en pause ou
//!   après l'arrêt ; sinon numérote l'image et la confie à `Ff1Realtime::submit`, qui copie le
//!   plan Y dans un tampon recyclé et n'attend JAMAIS le traitement (règle (1) de D6 : file
//!   pleine → image refusée ou image en file retirée). Seuls des verrous courts sont pris (le
//!   pipeline, partagé avec le relevé des compteurs une fois par seconde ; les compteurs de
//!   soumission) ; aucune E/S, aucune allocation de ce module.
//! * **`vq-ff1-ingest`** : seul propriétaire du récepteur `vq-rx` (même verrou que
//!   l'instantané) ; voir `ingest`.
//! * **Appels de l'interface** : instantané (verrou court), confirmation, pause, trace ;
//!   [`FastSession::finalize`] et [`FastSession::close`] sont bloquants (arrêt du pipeline,
//!   SHA-256 complet) et se font hors du fil principal.
//!
//! # Arrêt
//!
//! [`FastSession::finalize`] arrête l'entrée, vide les files (les états encore ouverts sont
//! clos et décodés), ingère tout, termine les décodages, publie le fichier s'il est complet et
//! relit son SHA-256. [`FastSession::close`] (destruction du handle) fait de même sans relire
//! le fichier, rend tout durable et libère le magasin : une session interrompue est reprise
//! par une nouvelle session rapide sur le même magasin dès que son manifeste réapparaît.

pub mod config;
mod ingest;
pub mod pinning;
pub mod snapshot;
pub mod stats;
pub mod sysinfo;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver as ChanReceiver, RecvTimeoutError, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use vq_fast::ff1::{Ff1Realtime, FramePlane, RealtimeEvent, RealtimeStats, Submit};
use vq_rx::ff1::Ff1Ingest;
use vq_rx::Receiver;

pub use config::FastConfig;
pub use ingest::{sha256_file, state_line};
pub use snapshot::{DeviceState, FastFinal, FastSnapshot};

use self::ingest::{FastTrace, IngestCore};
use self::pinning::ThreadPin;
use self::snapshot::{FramesInfo, PipelineReading};
use self::stats::LatencyHist;
use self::sysinfo::{CpuInfo, ProcStatus};
use crate::session::error::{panic_message, FfiError};
use crate::session::frame::{codes, MAX_DIMENSION};
use crate::session::store::StoreLease;
use crate::session::util::{lock, parse_hex32};

/// Codes propres à `nativeFastSubmitFrame` (les autres sont ceux de [`codes`]).
pub mod fast_codes {
    /// Image acceptée (copiée et mise en file).
    pub const ACCEPTED: i32 = 0;
    /// File d'entrée pleine : image refusée (règle (1)), l'appelant n'a pas attendu.
    pub const E_QUEUE_FULL: i32 = -9;
}

/// Attente maximale du fil d'ingestion entre deux tours (ms).
const TICK_MS: u64 = 50;
/// Événements traités au plus par prise du verrou (l'interface reste servie).
const EVENTS_PER_LOCK: usize = 32;
/// Période minimale du relevé des compteurs du pipeline (ms).
const STATS_PERIOD_MS: u64 = 1_000;
/// Période maximale du relevé (ms).
const STATS_PERIOD_MAX_MS: u64 = 30_000;
/// Rapport période / durée du relevé. `Ff1Realtime::stats` copie TOUS les compteurs de `vq-fast`,
/// y compris ses vecteurs d'échantillons de retards (jusqu'à 2²⁰ par étage, dette de `vq-fast`),
/// sous son verrou interne que le fil caméra prend aussi à chaque image : la copie grandit avec la
/// durée de la session. La période s'allonge donc avec le coût mesuré, pour que ce verrou ne soit
/// jamais tenu plus de 1/500 du temps par le relevé.
const STATS_COST_RATIO: f64 = 500.0;

/// Période du relevé suivant d'après la durée `took_ms` du dernier relevé.
fn stats_period_ms(took_ms: f64) -> u64 {
    if !took_ms.is_finite() || took_ms <= 0.0 {
        return STATS_PERIOD_MS;
    }
    let p = (took_ms * STATS_COST_RATIO).ceil();
    if p >= STATS_PERIOD_MAX_MS as f64 {
        STATS_PERIOD_MAX_MS
    } else {
        (p as u64).max(STATS_PERIOD_MS)
    }
}

/// Cumul de deux relevés de `vq-fast` (segments de pipeline successifs séparés par une pause) :
/// compteurs additionnés, files (maximum, sommes), fils par nom, suivi, durée. Les vecteurs
/// d'échantillons de retards ne sont pas recopiés (inutiles au relevé, voir [`PipelineReading`]).
fn merge_stats(base: &RealtimeStats, cur: Option<&RealtimeStats>) -> RealtimeStats {
    let mut m = RealtimeStats::default();
    let parts: [Option<&RealtimeStats>; 2] = [Some(base), cur];
    for s in parts.into_iter().flatten() {
        m.submitted += s.submitted;
        m.accepted += s.accepted;
        m.refused_queue_full += s.refused_queue_full;
        m.evicted_predicted_covered += s.evicted_predicted_covered;
        m.lost_consecutive += s.lost_consecutive;
        m.states_never_seen += s.states_never_seen;
        m.refused_invalid += s.refused_invalid;
        m.refused_stopped += s.refused_stopped;
        m.frames_processed += s.frames_processed;
        m.observations_skipped_covered += s.observations_skipped_covered;
        m.frames_all_skipped += s.frames_all_skipped;
        m.states_closed += s.states_closed;
        m.states_output += s.states_output;
        m.states_undecodable += s.states_undecodable;
        m.abandoned_epoch += s.abandoned_epoch;
        m.abandoned_before_calibration += s.abandoned_before_calibration;
        m.abandoned_before_ldpc += s.abandoned_before_ldpc;
        m.ldpc_capped_states += s.ldpc_capped_states;
        m.forced_closes += s.forced_closes;
        for (q, x) in [
            (&mut m.input_queue, &s.input_queue),
            (&mut m.calib_queue, &s.calib_queue),
            (&mut m.ldpc_queue, &s.ldpc_queue),
        ] {
            q.max = q.max.max(x.max);
            q.sum += x.sum;
            q.n += x.n;
        }
        for t in &s.threads {
            match m.threads.iter_mut().find(|x| x.name == t.name) {
                Some(x) => x.busy_s += t.busy_s,
                None => m.threads.push(t.clone()),
            }
        }
        let (a, b) = (&mut m.tracking, &s.tracking);
        a.tracked += b.tracked;
        a.full_not_locked += b.full_not_locked;
        a.full_control += b.full_control;
        a.full_lost += b.full_lost;
        a.full_incoherent += b.full_incoherent;
        a.control_moved += b.control_moved;
        a.tracked_three += b.tracked_three;
        m.wall_s += s.wall_s;
        m.worker_panicked |= s.worker_panicked;
    }
    m
}

/// Lectures de `/proc` et `/sys` d'un relevé, faites AVANT de prendre le moindre verrou.
struct IoReading {
    cpu_ns: Option<u64>,
    proc: ProcStatus,
    cur_khz: Vec<Option<u64>>,
}

impl IoReading {
    fn read(topo: &[CpuInfo]) -> IoReading {
        IoReading {
            cpu_ns: crate::sysprobe::process_cpu_time_ns(),
            proc: sysinfo::proc_status(),
            cur_khz: sysinfo::cur_freqs_khz(topo),
        }
    }
}

/// Image soumise (plan Y d'une image caméra ou d'un jeu rejoué).
#[derive(Clone, Copy, Debug)]
pub struct FastFrame<'a> {
    /// Plan Y : `height` lignes de `width` octets espacées de `row_stride` octets.
    pub luma: &'a [u8],
    /// Largeur (pixels).
    pub width: u32,
    /// Hauteur (pixels).
    pub height: u32,
    /// Pas de ligne (octets).
    pub row_stride: u32,
    /// Pas de pixel (1 seulement : plan Y de `YUV_420_888`).
    pub pixel_stride: u32,
    /// Horodatage capteur (ns).
    pub timestamp_ns: Option<i64>,
    /// Numéro d'image de la caméra (`None` : numérotation par la session).
    pub frame_number: Option<u64>,
    /// Images perdues avant celle-ci (`None` : déduit d'un saut du numéro d'image).
    pub dropped_before: Option<u64>,
}

/// Compte rendu de [`FastSession::submit`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FastSubmit {
    /// Copiée et mise en file (une image plus ancienne a pu être retirée de la file :
    /// `pipeline.counters.evicted_predicted_covered`).
    Accepted,
    /// File d'entrée pleine, aucune image en file prédite couverte : refusée (règle (1)).
    RefusedQueueFull,
    /// Dimensions, pas de ligne ou pas de pixel invalides.
    InvalidArgument,
    /// Tampon plus court que `(height − 1)·row_stride + width`.
    BufferTooSmall,
    /// Réception en pause.
    Paused,
    /// Session arrêtée (finalisée, détruite).
    Closed,
    /// Panique rattrapée.
    Internal,
}

impl FastSubmit {
    /// Code de retour de `nativeFastSubmitFrame`.
    pub fn code(self) -> i32 {
        match self {
            FastSubmit::Accepted => fast_codes::ACCEPTED,
            FastSubmit::RefusedQueueFull => fast_codes::E_QUEUE_FULL,
            FastSubmit::InvalidArgument => codes::E_INVALID_ARGUMENT,
            FastSubmit::BufferTooSmall => codes::E_BUFFER_TOO_SMALL,
            FastSubmit::Paused => codes::E_PAUSED,
            FastSubmit::Closed => codes::E_CLOSED,
            FastSubmit::Internal => codes::E_INTERNAL,
        }
    }
}

/// Côté soumission (fil caméra) : numérotation, compteurs, retard de soumission.
pub(crate) struct SubmitSide {
    last_frame_number: Option<u64>,
    next_index: u64,
    pub frames: FramesInfo,
    pub submit_ms: LatencyHist,
    /// Première image soumise (ms de session).
    pub first_ms: Option<u64>,
}

impl SubmitSide {
    /// Rang et images perdues déclarées de l'image `f`.
    fn assign(&mut self, f: &FastFrame<'_>) -> (u64, u64) {
        let (index, dropped) = match f.frame_number {
            Some(n) => {
                let gap = self
                    .last_frame_number
                    .map_or(0, |l| n.saturating_sub(l.saturating_add(1)));
                self.last_frame_number = Some(n);
                (n, f.dropped_before.unwrap_or(gap))
            }
            None => {
                let d = f.dropped_before.unwrap_or(0);
                (self.next_index.saturating_add(d), d)
            }
        };
        self.next_index = index.saturating_add(1);
        (index, dropped)
    }

    /// Reprise après une pause : le premier numéro d'image suivant n'est comparé à aucun autre
    /// (les images non soumises pendant la pause ne sont pas des pertes de la caméra).
    fn restart(&mut self) {
        self.last_frame_number = None;
    }
}

/// Relevé des compteurs du pipeline et du processus (≤ 1 Hz, fil d'ingestion).
#[derive(Clone, Debug, Default)]
pub(crate) struct StatsCache {
    pub reading: Option<PipelineReading>,
    pub refreshed_ms: Option<u64>,
    pub refresh_ms: Option<f64>,
    pub refresh_ms_max: Option<f64>,
    pub period_ms: u64,
    pub busy_1s: Vec<(String, f64)>,
    pub cur_khz: Vec<Option<u64>>,
    pub proc: ProcStatus,
    pub cpu_time_ns: Option<u64>,
    pub cpu_cores_1s: Option<f64>,
    /// Relevé précédent.
    prev: Option<PrevReading>,
}

/// Relevé précédent (occupation des fils et cœurs consommés sur la dernière seconde).
#[derive(Clone, Debug, Default)]
struct PrevReading {
    /// Instant (ms de session).
    t_ms: u64,
    /// Temps CPU du processus (ns).
    cpu_ns: Option<u64>,
    /// (fil, calcul cumulé en s).
    busy: Vec<(String, f64)>,
    /// Durée du pipeline (s).
    wall_s: f64,
}

impl StatsCache {
    /// Range un relevé (lectures `io` faites hors verrou par l'appelant).
    fn update(&mut self, r: PipelineReading, now_ms: u64, took_ms: Option<f64>, io: IoReading) {
        let cpu = io.cpu_ns;
        let wall = r.counters.wall_s;
        if let Some(p) = &self.prev {
            let dt = now_ms.saturating_sub(p.t_ms) as f64 / 1e3;
            if dt > 0.0 {
                self.cpu_cores_1s = cpu
                    .zip(p.cpu_ns)
                    .map(|(a, b)| a.saturating_sub(b) as f64 / 1e9 / dt);
            }
            let (busy0, dw) = (&p.busy, wall - p.wall_s);
            if dw > 0.0 {
                self.busy_1s = r
                    .threads
                    .iter()
                    .map(|(n, b)| {
                        let b0 = busy0.iter().find(|(x, _)| x == n).map_or(0.0, |(_, v)| *v);
                        (n.clone(), ((b - b0) / dw).max(0.0))
                    })
                    .collect();
            }
        }
        self.prev = Some(PrevReading {
            t_ms: now_ms,
            cpu_ns: cpu,
            busy: r.threads.clone(),
            wall_s: wall,
        });
        self.cpu_time_ns = cpu;
        self.proc = io.proc;
        self.cur_khz = io.cur_khz;
        self.reading = Some(r);
        self.refreshed_ms = Some(now_ms);
        if let Some(t) = took_ms {
            self.refresh_ms = Some(t);
            self.refresh_ms_max = Some(self.refresh_ms_max.map_or(t, |m| m.max(t)));
            self.period_ms = stats_period_ms(t);
        }
        if self.period_ms == 0 {
            self.period_ms = STATS_PERIOD_MS;
        }
    }
}

/// État partagé entre le fil caméra, le fil d'ingestion et l'interface.
pub(crate) struct Shared {
    pub cfg: FastConfig,
    epoch: Instant,
    /// Plus aucune image acceptée (finalisation ou destruction commencée).
    pub stopping: AtomicBool,
    /// Finalisation faite (ou en cours).
    finalized: AtomicBool,
    /// Destruction faite (ou en cours).
    closed: AtomicBool,
    pub paused: AtomicBool,
    /// Segment de pipeline en cours (`None` pendant une pause et après l'arrêt). Le fil caméra le
    /// prend à chaque image : seule la copie des compteurs (relevé) le tient en plus, jamais un
    /// arrêt ni un démarrage.
    pipeline: Mutex<Option<Ff1Realtime>>,
    /// Compteurs cumulés des segments terminés (pauses).
    base: Mutex<RealtimeStats>,
    /// Changement de segment en cours (pause) : relevé différé pour ne pas compter deux fois.
    transition: AtomicBool,
    /// Canal des événements du segment suivant, repris par le fil d'ingestion quand le canal en
    /// cours est vidé et fermé.
    next_events: Mutex<Option<ChanReceiver<RealtimeEvent>>>,
    /// Segments démarrés.
    pub segments: AtomicU64,
    /// Sérialise pause, reprise, finalisation et destruction.
    lifecycle: Mutex<()>,
    pub submit: Mutex<SubmitSide>,
    pub core: Mutex<Option<IngestCore>>,
    pub stats: Mutex<StatsCache>,
    lease: Mutex<Option<StoreLease>>,
    store: PathBuf,
    /// Bilan de l'épinglage du segment en cours.
    pub pins: Mutex<Vec<ThreadPin>>,
    pub topology: Vec<CpuInfo>,
    /// Temps CPU du processus à la création (base de `process.cpu_cores_avg`).
    pub cpu_base_ns: Option<u64>,
}

impl Shared {
    /// Horloge monotone de la session (ms depuis la création du handle).
    pub fn now_ms(&self) -> u64 {
        u64::try_from(self.epoch.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    pub fn now_ns(&self) -> u64 {
        u64::try_from(self.epoch.elapsed().as_nanos()).unwrap_or(u64::MAX)
    }

    /// Relevé des compteurs du pipeline (fil d'ingestion, hors du verrou de l'ingestion). Les
    /// lectures de `/proc` et `/sys` sont faites avant tout verrou ; le verrou du pipeline n'est
    /// tenu que pendant la copie des compteurs de `vq-fast` (durée mesurée : `took`), le cumul
    /// et la libération de la copie se font après.
    ///
    /// Le verrou de la base (cumul des segments terminés) est tenu de la lecture au rangement :
    /// un arrêt de segment ([`Self::end_segment`]) ne peut donc pas verser ses compteurs dans la
    /// base entre la copie et le cumul (compte double), ni ranger son relevé avant celui-ci.
    /// Ordre : base → pipeline (copie seule) → compteurs de l'instantané ; le fil caméra ne
    /// prend ni la base ni les compteurs de l'instantané.
    fn refresh_stats(&self) {
        if self.transition.load(Ordering::Acquire) {
            return;
        }
        let io = IoReading::read(&self.topology);
        let base = lock(&self.base);
        if self.transition.load(Ordering::Acquire) {
            return;
        }
        let t = Instant::now();
        let cur = lock(&self.pipeline).as_ref().map(Ff1Realtime::stats);
        let took = cur.is_some().then(|| t.elapsed().as_secs_f64() * 1e3);
        let merged = merge_stats(&base, cur.as_ref());
        drop(cur);
        let r = PipelineReading::of(&merged, self.caps());
        let now = self.now_ms();
        lock(&self.stats).update(r, now, took, io);
        drop(base);
    }

    fn caps(&self) -> [usize; 3] {
        [
            self.cfg.input_queue,
            self.cfg.calib_queue,
            self.cfg.ldpc_queue,
        ]
    }

    /// Arrête le segment en cours (bloquant : files vidées, états ouverts clos et décodés, fils
    /// rejoints) ; ses compteurs finaux rejoignent la base. Les événements restants sont dans le
    /// canal du segment, que le fil d'ingestion vide avant de le quitter.
    fn end_segment(&self) {
        // Relevés suspendus jusqu'au versement (un relevé déjà commencé tient la base : il range
        // au pire un cumul sans ce segment, corrigé par le relevé final ci-dessous).
        self.transition.store(true, Ordering::Release);
        let rt = lock(&self.pipeline).take();
        if let Some(mut rt) = rt {
            let fin = catch_unwind(AssertUnwindSafe(|| rt.finish()));
            {
                let mut b = lock(&self.base);
                let mut m = match &fin {
                    Ok(st) => merge_stats(&b, Some(st)),
                    Err(_) => merge_stats(&b, None),
                };
                m.worker_panicked |= fin.is_err();
                *b = m;
            }
            let _ = catch_unwind(AssertUnwindSafe(move || drop(rt)));
        }
        self.transition.store(false, Ordering::Release);
        self.refresh_stats();
    }
}

/// Session rapide FF1 : un magasin, un pipeline temps réel, un récepteur.
pub struct FastSession {
    shared: Arc<Shared>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl FastSession {
    /// Ouvre le magasin `store` (créé si absent, un seul handle à la fois, sessions P0 et
    /// rapides confondues) et démarre le pipeline avec la configuration JSON `config_json`
    /// (voir [`config`]).
    pub fn create(store: &Path, config_json: &str) -> Result<FastSession, FfiError> {
        let cfg = FastConfig::parse(config_json)?;
        let lease = StoreLease::acquire(store)?;
        let rx = Receiver::open(lease.path(), cfg.limits())?;
        let core = IngestCore::new(Ff1Ingest::new(rx, cfg.codes()), &cfg)?;
        let (rt, events, pins) = start_pipeline(&cfg)?;
        let shared = Arc::new(Shared {
            store: lease.path().to_path_buf(),
            epoch: Instant::now(),
            stopping: AtomicBool::new(false),
            finalized: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            pipeline: Mutex::new(Some(rt)),
            base: Mutex::new(RealtimeStats::default()),
            transition: AtomicBool::new(false),
            next_events: Mutex::new(None),
            segments: AtomicU64::new(1),
            lifecycle: Mutex::new(()),
            submit: Mutex::new(SubmitSide {
                last_frame_number: None,
                next_index: 0,
                frames: FramesInfo::default(),
                submit_ms: LatencyHist::default(),
                first_ms: None,
            }),
            core: Mutex::new(Some(core)),
            stats: Mutex::new(StatsCache::default()),
            lease: Mutex::new(Some(lease)),
            pins: Mutex::new(pins),
            topology: sysinfo::topology(),
            cpu_base_ns: crate::sysprobe::process_cpu_time_ns(),
            cfg,
        });
        let worker = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("vq-ff1-ingest".into())
            .spawn(move || ingest_loop(worker, events))
            .map_err(|e| FfiError::io("création du fil d'ingestion", e))?;
        Ok(FastSession {
            shared,
            thread: Mutex::new(Some(thread)),
        })
    }

    /// Magasin ouvert (chemin canonique).
    pub fn store_dir(&self) -> &Path {
        &self.shared.store
    }

    /// Configuration validée.
    pub fn config(&self) -> &FastConfig {
        &self.shared.cfg
    }

    /// Soumet une image ; n'attend jamais le traitement (voir [`FastSubmit`]). Ne conserve
    /// aucune référence à `f.luma` après le retour.
    pub fn submit(&self, f: &FastFrame<'_>) -> FastSubmit {
        let sh = &*self.shared;
        let t0 = Instant::now();
        let out = self.submit_inner(f);
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        let now = sh.now_ms();
        let mut s = lock(&sh.submit);
        let fr = &mut s.frames;
        fr.submitted += 1;
        let err: Option<&'static str> = match out {
            FastSubmit::Accepted => {
                fr.accepted += 1;
                None
            }
            FastSubmit::RefusedQueueFull => {
                fr.refused_queue_full += 1;
                None
            }
            FastSubmit::InvalidArgument => {
                fr.refused_invalid += 1;
                Some("plan Y invalide (dimensions, pas de ligne ou pas de pixel)")
            }
            FastSubmit::BufferTooSmall => {
                fr.refused_buffer_too_small += 1;
                Some("tampon plus court que le plan Y annoncé")
            }
            FastSubmit::Paused => {
                fr.refused_paused += 1;
                None
            }
            FastSubmit::Closed => {
                fr.refused_closed += 1;
                None
            }
            FastSubmit::Internal => {
                fr.internal_errors += 1;
                Some("panique rattrapée pendant la soumission")
            }
        };
        if let Some(e) = err {
            if fr.last_error.as_deref() != Some(e) {
                fr.last_error = Some(e.to_owned());
            }
        }
        if matches!(out, FastSubmit::Accepted | FastSubmit::RefusedQueueFull) {
            fr.last_width = Some(f.width);
            fr.last_height = Some(f.height);
            fr.last_timestamp_ns = f.timestamp_ns;
            s.submit_ms.add(ms);
            s.first_ms.get_or_insert(now);
        }
        out
    }

    fn submit_inner(&self, f: &FastFrame<'_>) -> FastSubmit {
        let sh = &*self.shared;
        if sh.stopping.load(Ordering::Acquire) {
            return FastSubmit::Closed;
        }
        if sh.paused.load(Ordering::Acquire) {
            return FastSubmit::Paused;
        }
        if f.width < 2
            || f.height < 2
            || f.width > MAX_DIMENSION
            || f.height > MAX_DIMENSION
            || f.pixel_stride != 1
            || f.row_stride < f.width
        {
            return FastSubmit::InvalidArgument;
        }
        let (w, h, stride) = (f.width as usize, f.height as usize, f.row_stride as usize);
        let need = (h - 1).checked_mul(stride).and_then(|n| n.checked_add(w));
        if need.is_none_or(|n| f.luma.len() < n) {
            return FastSubmit::BufferTooSmall;
        }
        let (index, dropped) = {
            let mut s = lock(&sh.submit);
            let r = s.assign(f);
            s.frames.camera_dropped += r.1;
            r
        };
        let plane = FramePlane {
            luma: f.luma,
            width: w,
            height: h,
            row_stride: stride,
            index,
            ts: f.timestamp_ns,
            dropped_before: dropped,
        };
        let g = lock(&sh.pipeline);
        let Some(rt) = g.as_ref() else {
            // Segment arrêté entre le test de pause ci-dessus et ce verrou.
            return if sh.paused.load(Ordering::Acquire) {
                FastSubmit::Paused
            } else {
                FastSubmit::Closed
            };
        };
        match catch_unwind(AssertUnwindSafe(|| rt.submit(plane))) {
            Ok(Submit::Accepted) => FastSubmit::Accepted,
            Ok(Submit::RefusedQueueFull) => FastSubmit::RefusedQueueFull,
            Ok(Submit::RefusedInvalid) => FastSubmit::InvalidArgument,
            Ok(Submit::RefusedStopped) => FastSubmit::Closed,
            Err(_) => FastSubmit::Internal,
        }
    }

    /// Exécute `f` sur l'état d'ingestion (verrou court), paniques rattrapées.
    fn with_core<T>(
        &self,
        f: impl FnOnce(&mut IngestCore, &Shared) -> Result<T, FfiError>,
    ) -> Result<T, FfiError> {
        let s = &*self.shared;
        let mut guard = lock(&s.core);
        let core = guard.as_mut().ok_or(FfiError::Closed)?;
        core.check()?;
        match catch_unwind(AssertUnwindSafe(|| f(core, s))) {
            Ok(r) => r,
            Err(p) => {
                let m = panic_message(p.as_ref());
                core.fatal = Some(m.clone());
                Err(FfiError::Internal(format!("panique rattrapée : {m}")))
            }
        }
    }

    /// Instantané complet (structures Rust).
    pub fn snapshot(&self) -> Result<FastSnapshot, FfiError> {
        let s = &*self.shared;
        let guard = lock(&s.core);
        let core = guard.as_ref().ok_or(FfiError::Closed)?;
        catch_unwind(AssertUnwindSafe(|| core.snapshot(s.now_ms(), s, true)))
            .map_err(|p| FfiError::Internal(format!("instantané : {}", panic_message(p.as_ref()))))
    }

    /// Instantané JSON (contrat de `nativeFastSnapshotJson`).
    pub fn snapshot_json(&self) -> Result<String, FfiError> {
        let snap = self.snapshot()?;
        serde_json::to_string(&snap).map_err(|e| FfiError::Internal(e.to_string()))
    }

    /// Accord de l'utilisateur pour le manifeste `manifest_id_hex` (mode `manual`, ou pour
    /// retenir une autre session en mode `first`).
    pub fn confirm(&self, manifest_id_hex: &str) -> Result<(), FfiError> {
        let id = parse_hex32(manifest_id_hex.trim()).ok_or_else(|| {
            FfiError::InvalidArgument("manifest_id : 64 chiffres hexadécimaux attendus".into())
        })?;
        self.with_core(|core, s| core.confirm(id, s.now_ms()))
    }

    fn check_running(&self) -> Result<(), FfiError> {
        let s = &*self.shared;
        if s.closed.load(Ordering::Acquire) {
            return Err(FfiError::Closed);
        }
        if s.finalized.load(Ordering::Acquire) {
            return Err(FfiError::InvalidState(
                "session rapide finalisée : pipeline arrêté".into(),
            ));
        }
        Ok(())
    }

    /// Pause (bloquante, hors du fil principal) : les images suivantes sont refusées sans
    /// traitement ; le segment de pipeline en cours est arrêté (images en file et états ouverts
    /// décodés, comme à la finalisation) et tous ses états sont ingérés AVANT que `vq-rx` soit
    /// mis en pause et rendu durable (fin du canal, fil d'ingestion). Aucun travail démodulé
    /// n'est jeté, et la reprise démarre un pipeline neuf : le trou de compteur d'états dû à la
    /// pause n'est pas compté comme une perte du temps réel.
    pub fn pause(&self) -> Result<(), FfiError> {
        let _l = lock(&self.shared.lifecycle);
        self.check_running()?;
        let sh = &*self.shared;
        if sh.paused.load(Ordering::Acquire) {
            return Ok(());
        }
        self.with_core(|core, _| {
            core.pause_requested = true;
            Ok(())
        })?;
        sh.paused.store(true, Ordering::Release);
        sh.end_segment();
        Ok(())
    }

    /// Reprise après [`Self::pause`] : nouveau segment de pipeline (fils, files, suivi des
    /// marqueurs et des compteurs d'états neufs ; épinglage refait), `vq-rx` repris.
    pub fn resume(&self) -> Result<(), FfiError> {
        let _l = lock(&self.shared.lifecycle);
        self.check_running()?;
        let sh = &*self.shared;
        if !sh.paused.load(Ordering::Acquire) {
            return Ok(());
        }
        if lock(&sh.pipeline).is_none() {
            let (rt, events, pins) = start_pipeline(&sh.cfg)?;
            *lock(&sh.pins) = pins;
            *lock(&sh.next_events) = Some(events);
            *lock(&sh.pipeline) = Some(rt);
            sh.segments.fetch_add(1, Ordering::AcqRel);
        }
        lock(&sh.submit).restart();
        let r = self.with_core(|core, s| {
            core.pause_requested = false;
            if !core.paused {
                return Ok(());
            }
            core.paused = false;
            core.ingest.receiver_mut().resume();
            core.trace_line("resume", None, s.now_ms(), s, false)
        });
        sh.paused.store(false, Ordering::Release);
        r
    }

    /// État de l'appareil transmis par l'application (JSON, voir [`DeviceState`]).
    pub fn set_device_state(&self, json: &str) -> Result<(), FfiError> {
        let d: DeviceState = if json.trim().is_empty() {
            DeviceState::default()
        } else {
            serde_json::from_str(json).map_err(|e| {
                FfiError::InvalidArgument(format!("état de l'appareil JSON invalide : {e}"))
            })?
        };
        let mut d = d;
        if d.thermal_status.is_some_and(|t| t < 0) {
            d.thermal_status = None;
        }
        if d.thermal_status.is_some_and(|t| t > 6) {
            return Err(FfiError::InvalidArgument(
                "thermal_status : 0 à 6 (PowerManager.THERMAL_STATUS_*)".into(),
            ));
        }
        if d.thermal_headroom.is_some_and(|h| !h.is_finite()) {
            d.thermal_headroom = None;
        }
        self.with_core(|core, s| {
            core.set_device(d, s.now_ms());
            Ok(())
        })
    }

    /// Démarre une trace JSONL locale dans `path` (remplace la trace en cours) : ligne `start`
    /// (instantané complet), une ligne `progress` par seconde, `pause`, `resume`, `finish`,
    /// `stop`.
    pub fn start_trace(&self, path: &Path) -> Result<(), FfiError> {
        let t = FastTrace::create(path)?;
        self.with_core(|core, s| {
            let now = s.now_ms();
            core.stop_trace(now, s)?;
            core.start_trace(t, now, s)
        })
    }

    /// Ligne `stop` et fermeture de la trace (sans effet sans trace).
    pub fn stop_trace(&self) -> Result<(), FfiError> {
        self.with_core(|core, s| core.stop_trace(s.now_ms(), s))
    }

    /// Arrêt du pipeline (idempotent) : entrée fermée, files vidées, fils rejoints, compteurs
    /// finaux relevés, fil d'ingestion rejoint après le dernier événement.
    fn stop_pipeline(&self) {
        let sh = &*self.shared;
        sh.stopping.store(true, Ordering::Release);
        sh.end_segment();
        if let Some(h) = lock(&self.thread).take() {
            // Le fil d'ingestion sort quand le canal est fermé et vidé.
            let _ = h.join();
        }
    }

    /// Finalisation : arrêt du pipeline (aucune image acceptée ensuite), ingestion de tout ce
    /// qui reste, décodages terminés, puis, si tous les chunks sont prouvés, SHA-256 complet,
    /// publication et SHA-256 RELU sur disque. Bloquant. Une seconde finalisation est refusée
    /// (`[INVALID_STATE]`) ; l'instantané reste lisible jusqu'à la destruction.
    pub fn finalize(&self) -> Result<FastFinal, FfiError> {
        let sh = &*self.shared;
        let _l = lock(&sh.lifecycle);
        if sh.closed.load(Ordering::Acquire) {
            return Err(FfiError::Closed);
        }
        if sh.finalized.swap(true, Ordering::AcqRel) {
            return Err(FfiError::InvalidState(
                "finalisation déjà faite (ou en cours) : la session rapide est arrêtée".into(),
            ));
        }
        self.stop_pipeline();
        self.with_core(|core, s| {
            let now = s.now_ms();
            let (status, reason) = core.finish(now, s, true);
            let _ = core.trace_line("finish", Some(&reason), now, s, false);
            let snapshot = core.snapshot(now, s, true);
            Ok(FastFinal {
                abi: crate::ABI_VERSION,
                status,
                reason,
                final_file: core.final_file(),
                snapshot,
            })
        })
    }

    /// Finalisation, résultat en JSON (contrat de `nativeFastFinalize`).
    pub fn finalize_json(&self) -> Result<String, FfiError> {
        let f = self.finalize()?;
        serde_json::to_string(&f).map_err(|e| FfiError::Internal(e.to_string()))
    }

    /// Ferme la session (BLOQUANT : à appeler hors du fil principal) : arrêt du pipeline et
    /// ingestion de ce qui a été démodulé, décodages RaptorQ en cours terminés, données rendues
    /// durables, trace fermée, magasin libéré. Ni publication du fichier (ni SHA-256 complet), ni
    /// confirmation d'un manifeste en attente : une session complète non publiée l'est par la
    /// session suivante ou par [`Self::finalize`]. Idempotent.
    pub fn close(&self) {
        let sh = &*self.shared;
        let _l = lock(&sh.lifecycle);
        if sh.closed.swap(true, Ordering::AcqRel) {
            return;
        }
        self.stop_pipeline();
        let core = lock(&sh.core).take();
        if let Some(mut core) = core {
            let now = sh.now_ms();
            let _ = catch_unwind(AssertUnwindSafe(|| {
                if !core.finished && core.fatal.is_none() {
                    core.close_flush(now);
                }
                let _ = core.stop_trace(now, sh);
                let _ = core.ingest.receiver_mut().flush();
                drop(core);
            }));
        }
        drop(lock(&sh.lease).take());
    }
}

impl Drop for FastSession {
    fn drop(&mut self) {
        self.close();
    }
}

/// Démarre un segment de pipeline (création ou reprise) : réglages, sonde du cœur, épinglage.
fn start_pipeline(
    cfg: &FastConfig,
) -> Result<(Ff1Realtime, ChanReceiver<RealtimeEvent>, Vec<ThreadPin>), FfiError> {
    let mut rt_cfg = cfg.realtime();
    if cfg.cpu_probe {
        rt_cfg.cpu_probe = Some(crate::affinity::current_cpu);
    }
    let threads = cfg.front_threads + 1 + cfg.ldpc_threads;
    let (rt, pins) = if cfg.pins_requested() {
        rt_cfg.on_thread_start = Some(pinning::hook);
        pinning::with_plan(pinning::PinPlan::of(cfg), threads, || {
            Ff1Realtime::start(rt_cfg)
        })
    } else {
        (Ff1Realtime::start(rt_cfg), Vec::new())
    };
    let mut rt = rt.map_err(|e| FfiError::InvalidArgument(format!("pipeline : {e}")))?;
    let events = rt
        .take_events()
        .ok_or_else(|| FfiError::Internal("canal des événements indisponible".into()))?;
    Ok((rt, events, pins))
}

/// Boucle du fil d'ingestion : événements, tours périodiques, relevé des compteurs. Chaque
/// segment de pipeline a son canal : quand le canal en cours est vidé et fermé (pause ou arrêt),
/// l'ingestion le signale au cœur (`segment_end`) puis reprend le canal du segment suivant. Le
/// fil sort quand le pipeline est arrêté définitivement et que tous les événements ont été
/// traités.
fn ingest_loop(sh: Arc<Shared>, first_events: ChanReceiver<RealtimeEvent>) {
    let mut events = Some(first_events);
    let mut last_refresh: Option<Instant> = None;
    loop {
        if events.is_none() {
            events = lock(&sh.next_events).take();
        }
        let first = match &events {
            Some(ch) => ch.recv_timeout(Duration::from_millis(TICK_MS)),
            None => {
                if sh.stopping.load(Ordering::Acquire) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(TICK_MS));
                Err(RecvTimeoutError::Timeout)
            }
        };
        let mut disconnected = matches!(first, Err(RecvTimeoutError::Disconnected));
        let period = lock(&sh.stats).period_ms.max(STATS_PERIOD_MS);
        if last_refresh.is_none_or(|t| t.elapsed() >= Duration::from_millis(period)) {
            last_refresh = Some(Instant::now());
            sh.refresh_stats();
        }
        {
            let mut guard = lock(&sh.core);
            let Some(core) = guard.as_mut() else { break };
            if core.fatal.is_some() {
                // Ingestion hors d'usage : on vide le canal sans rien ingérer.
                if let Some(ch) = &events {
                    loop {
                        match ch.try_recv() {
                            Ok(_) => {}
                            Err(TryRecvError::Empty) => break,
                            Err(TryRecvError::Disconnected) => {
                                disconnected = true;
                                break;
                            }
                        }
                    }
                }
            } else {
                let r = catch_unwind(AssertUnwindSafe(|| {
                    if let Ok(ev) = first {
                        core.handle(ev, sh.now_ms(), &sh);
                    }
                    if let Some(ch) = &events {
                        for _ in 0..EVENTS_PER_LOCK {
                            match ch.try_recv() {
                                Ok(ev) => core.handle(ev, sh.now_ms(), &sh),
                                Err(TryRecvError::Empty) => break,
                                Err(TryRecvError::Disconnected) => {
                                    disconnected = true;
                                    break;
                                }
                            }
                        }
                    }
                    if disconnected {
                        core.segment_end(sh.now_ms(), &sh);
                    }
                    core.tick(sh.now_ms(), &sh);
                }));
                if let Err(p) = r {
                    let m = panic_message(p.as_ref());
                    let now = sh.now_ms();
                    core.push_event("ingest_error", now, Some(m.clone()));
                    core.fatal = Some(m);
                }
            }
        }
        if disconnected {
            events = None;
            if sh.stopping.load(Ordering::Acquire) && lock(&sh.next_events).is_none() {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side() -> SubmitSide {
        SubmitSide {
            last_frame_number: None,
            next_index: 0,
            frames: FramesInfo::default(),
            submit_ms: LatencyHist::default(),
            first_ms: None,
        }
    }

    fn frame(n: Option<u64>, d: Option<u64>) -> FastFrame<'static> {
        FastFrame {
            luma: &[],
            width: 2,
            height: 2,
            row_stride: 2,
            pixel_stride: 1,
            timestamp_ns: None,
            frame_number: n,
            dropped_before: d,
        }
    }

    #[test]
    fn frame_numbers_and_declared_drops_give_the_index_and_the_gap() {
        let mut s = side();
        assert_eq!(s.assign(&frame(None, None)), (0, 0));
        assert_eq!(s.assign(&frame(None, Some(2))), (3, 2));
        assert_eq!(s.assign(&frame(None, None)), (4, 0));
        let mut s = side();
        assert_eq!(s.assign(&frame(Some(100), None)), (100, 0));
        assert_eq!(s.assign(&frame(Some(101), None)), (101, 0));
        // Saut de numéro : deux images perdues déduites.
        assert_eq!(s.assign(&frame(Some(104), None)), (104, 2));
        // Déclaration explicite prioritaire.
        assert_eq!(s.assign(&frame(Some(105), Some(1))), (105, 1));
        // Recul (redémarrage de la caméra) : aucune perte inventée.
        assert_eq!(s.assign(&frame(Some(3), None)), (3, 0));
    }

    #[test]
    fn restart_after_a_pause_counts_no_camera_drop() {
        let mut s = side();
        assert_eq!(s.assign(&frame(Some(10), None)), (10, 0));
        s.restart();
        // 300 images non soumises pendant la pause : aucune perte déduite.
        assert_eq!(s.assign(&frame(Some(311), None)), (311, 0));
        assert_eq!(s.assign(&frame(Some(313), None)), (313, 1));
    }

    #[test]
    fn stats_period_grows_with_the_copy_cost() {
        assert_eq!(stats_period_ms(0.018), STATS_PERIOD_MS);
        assert_eq!(stats_period_ms(f64::NAN), STATS_PERIOD_MS);
        assert_eq!(stats_period_ms(2.0), 1_000);
        assert_eq!(stats_period_ms(10.0), 5_000);
        assert_eq!(stats_period_ms(1_000.0), STATS_PERIOD_MAX_MS);
    }

    #[test]
    fn merged_stats_add_counters_and_keep_queue_maxima() {
        let mut a = RealtimeStats {
            submitted: 10,
            states_never_seen: 1,
            abandoned_before_ldpc: 2,
            wall_s: 3.0,
            ..RealtimeStats::default()
        };
        a.input_queue.max = 3;
        a.input_queue.sum = 6;
        a.input_queue.n = 4;
        a.threads.push(vq_fast::ff1::realtime::ThreadBusy {
            name: "vq-ff1-front-0".into(),
            busy_s: 1.5,
        });
        let mut b = RealtimeStats {
            submitted: 5,
            wall_s: 2.0,
            worker_panicked: true,
            ..RealtimeStats::default()
        };
        b.input_queue.max = 2;
        b.input_queue.sum = 2;
        b.input_queue.n = 2;
        b.threads.push(vq_fast::ff1::realtime::ThreadBusy {
            name: "vq-ff1-front-0".into(),
            busy_s: 0.5,
        });
        let m = merge_stats(&a, Some(&b));
        assert_eq!(m.submitted, 15);
        assert_eq!(m.states_lost(), 3);
        assert_eq!(m.input_queue.max, 3);
        assert_eq!((m.input_queue.sum, m.input_queue.n), (8, 6));
        assert_eq!(m.threads.len(), 1);
        assert!((m.threads[0].busy_s - 2.0).abs() < 1e-12);
        assert!((m.wall_s - 5.0).abs() < 1e-12);
        assert!(m.worker_panicked);
        assert_eq!(merge_stats(&a, None).submitted, 10);
    }

    #[test]
    fn submit_codes_are_stable() {
        assert_eq!(FastSubmit::Accepted.code(), 0);
        assert_eq!(FastSubmit::RefusedQueueFull.code(), -9);
        assert_eq!(
            FastSubmit::InvalidArgument.code(),
            codes::E_INVALID_ARGUMENT
        );
        assert_eq!(FastSubmit::BufferTooSmall.code(), codes::E_BUFFER_TOO_SMALL);
        assert_eq!(FastSubmit::Paused.code(), codes::E_PAUSED);
        assert_eq!(FastSubmit::Closed.code(), codes::E_CLOSED);
        assert_eq!(FastSubmit::Internal.code(), codes::E_INTERNAL);
    }
}
