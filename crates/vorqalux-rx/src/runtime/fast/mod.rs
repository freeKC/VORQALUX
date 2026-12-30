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
//!
//! # Sources multiples (EXPÉRIMENTAL, étapes MS1 et MS3 de la directive du 2026-12-09)
//!
//! Jusqu'à [`MAX_FAST_SOURCES`] sources optiques (caméras d'un même appareil, de résolutions et
//! de cadences différentes) alimentent UNE session : un pipeline `Ff1Realtime` par source
//! (dimensions propres, fils réglables par source, total borné par `max_pipeline_threads`), un
//! seul fil d'ingestion et un seul transport, par le collecteur commun
//! `vq_rx::multi::MultiCollector` (union des blocs décodés, aucune fusion de LLR, aucune
//! synchronisation matérielle requise). La source 0 est créée avec la session
//! ([`FastSession::submit`] lui est réservé) ; les autres sont déclarées par
//! [`FastSession::declare_source`] (bloquant : démarrage d'un pipeline), alimentées par
//! [`FastSession::submit_source`] (même contrat non bloquant, verrous de LA source seulement) et
//! arrêtées par [`FastSession::stop_source`] (ses états déjà démodulés sont ingérés, rien de ce
//! qui est acquis n'est perdu, les autres sources continuent). Pause, reprise, finalisation et
//! destruction valent pour toutes les sources. Avec la seule source 0, le comportement et les
//! compteurs sont ceux d'avant les sources multiples ; l'instantané y ajoute `sources` et
//! `fusion`.

pub mod config;
mod ingest;
pub mod pinning;
pub mod snapshot;
pub mod stats;
pub mod sysinfo;
pub mod verdict;

use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver as ChanReceiver, RecvTimeoutError, TryRecvError};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use vq_fast::ff1::realtime::FrontWatch;
use vq_fast::ff1::{Ff1Realtime, FramePlane, RealtimeEvent, RealtimeStats, Submit};
use vq_rx::ff1::Ff1Ingest;
use vq_rx::multi::{MultiCollector, ObservationMeta, SourceId, SourceInfo};
use vq_rx::Receiver;

pub use config::{FastConfig, PipelineShape, SourceSpec, MAX_FAST_SOURCES};
pub use ingest::{sha256_file, state_line};
pub use snapshot::{DeviceState, FastFinal, FastSnapshot};
pub use stats::FusionTiming;

pub use self::ingest::TraceEnd;
use self::ingest::{FastTrace, IngestCore};
use self::pinning::ThreadPin;
use self::snapshot::{FramesInfo, PipelineReading};
use self::stats::LatencyHist;
use self::sysinfo::{CpuInfo, ProcStatus};
use crate::runtime::error::{panic_message, FfiError};
use crate::runtime::frame::{codes, MAX_DIMENSION};
use crate::runtime::store::StoreLease;
use crate::runtime::util::{lock, parse_hex32};

/// Codes propres à `nativeFastSubmitFrame` (les autres sont ceux de [`codes`]).
pub mod fast_codes {
    /// Image acceptée (copiée et mise en file).
    pub const ACCEPTED: i32 = 0;
    /// File d'entrée pleine : image refusée (règle (1)), l'appelant n'a pas attendu.
    pub const E_QUEUE_FULL: i32 = -9;
    /// Source inconnue (jamais déclarée) ou arrêtée (`nativeFastSubmitFrameSource`).
    pub const E_UNKNOWN_SOURCE: i32 = -10;
    /// Image ignorée sans copie : source en veille (aucun bandeau récent). Pas une erreur.
    pub const SKIPPED_STANDBY: i32 = 1;
}

/// Plus grand pas de pixel admis par [`FastSession::submit_strided`] (2 : luminance de YUYV).
pub const MAX_PIXEL_STRIDE: u32 = 2;
/// Attente maximale du fil d'ingestion entre deux tours (ms).
const TICK_MS: u64 = 50;
/// Attente maximale sur UN canal quand plusieurs sources sont en marche et que le tour précédent
/// a porté des événements (ms) : les autres canaux sont réexaminés au plus tard après ce délai.
const MULTI_TICK_MS: u64 = 5;
/// Tours consécutifs sans aucun événement après lesquels l'attente à plusieurs sources revient à
/// `TICK_MS` (sources muettes : ≈ 20 réveils par seconde au lieu de 200 ; un événement d'une
/// autre source attend alors au plus `TICK_MS` dans son canal non borné, sans perte).
const IDLE_TOURS: u32 = 4;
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
        m.states_never_seen_no_banner += s.states_never_seen_no_banner;
        m.states_never_seen_standby += s.states_never_seen_standby;
        m.states_never_seen_between += s.states_never_seen_between;
        m.type_skipped += s.type_skipped;
        m.type_excluded += s.type_excluded;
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

/// Cumul des relevés de plusieurs sources (en parallèle, pas successives) : compteurs additionnés,
/// files (maximum, sommes), fils préfixés `sK/` pour les sources K ≥ 1 (noms distincts), durée =
/// la plus longue. Une seule source : `merge_stats(source, None)`, identique au relevé d'avant les
/// sources multiples.
fn aggregate_stats(per: &[(u32, RealtimeStats)]) -> RealtimeStats {
    let mut it = per.iter();
    let Some((_, first)) = it.next() else {
        return RealtimeStats::default();
    };
    let mut m = merge_stats(first, None);
    for (k, s) in it {
        let mut r = merge_stats(s, None);
        for t in &mut r.threads {
            t.name = format!("s{k}/{}", t.name);
        }
        let wall = m.wall_s.max(r.wall_s);
        m = merge_stats(&m, Some(&r));
        m.wall_s = wall;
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
            cpu_ns: vq_sys::sysprobe::process_cpu_time_ns(),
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
    /// Pas de pixel en octets : 1 (plan Y de `YUV_420_888`, plan Y8) ; 2 admis par
    /// [`FastSession::submit_strided`] seulement (luminance entrelacée d'une image YUYV).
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
    /// Tampon plus court que `(height − 1)·row_stride + width·pixel_stride`.
    BufferTooSmall,
    /// Réception en pause.
    Paused,
    /// Session arrêtée (finalisée, détruite).
    Closed,
    /// Source inconnue (jamais déclarée) ou arrêtée.
    UnknownSource,
    /// Ignorée sans copie : source en veille.
    SkippedStandby,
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
            FastSubmit::UnknownSource => fast_codes::E_UNKNOWN_SOURCE,
            FastSubmit::SkippedStandby => fast_codes::SKIPPED_STANDBY,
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
    /// Dernière image soumise (ms de session).
    pub last_ms: Option<u64>,
    /// Dernières métadonnées d'observation d'une image acceptée.
    pub meta: ObservationMeta,
    /// Premier horodatage capteur accepté.
    pub first_ts: Option<i64>,
    /// Images acceptées horodatées.
    pub ts_frames: u64,
    /// Génération de la session de capture des dernières images (`None` : inconnue).
    generation: Option<u64>,
    /// Veille : début de la veille en cours, entrées, durée cumulée (ms), rang dans la veille.
    pub standby_since: Option<u64>,
    pub standby_entries: u64,
    pub standby_ms: u64,
    standby_rank: u64,
    /// Veille en cours : images analysées (rang, images ignorées juste après elle), les
    /// [`STANDBY_PASSED_KEPT`] dernières ; images ignorées depuis son début.
    standby_passed: VecDeque<(u64, u64)>,
    standby_skipped_cur: u64,
    /// Réveils (sorties de veille sur retour du bandeau).
    pub wakeups: u64,
    /// Coût des réveils : images ignorées après l'image analysée qui a vu revenir le bandeau,
    /// jusqu'à la sortie de veille (cumul et plus grand).
    pub wake_frames_skipped: u64,
    pub wake_frames_skipped_max: u64,
}

/// Images analysées d'une veille gardées pour le coût du réveil.
const STANDBY_PASSED_KEPT: usize = 32;

impl SubmitSide {
    fn new() -> SubmitSide {
        SubmitSide {
            last_frame_number: None,
            next_index: 0,
            frames: FramesInfo::default(),
            submit_ms: LatencyHist::default(),
            first_ms: None,
            last_ms: None,
            meta: ObservationMeta::default(),
            first_ts: None,
            ts_frames: 0,
            generation: None,
            standby_since: None,
            standby_entries: 0,
            standby_ms: 0,
            standby_rank: 0,
            // Capacité réservée : aucune allocation sur le fil caméra ensuite.
            standby_passed: VecDeque::with_capacity(STANDBY_PASSED_KEPT),
            standby_skipped_cur: 0,
            wakeups: 0,
            wake_frames_skipped: 0,
            wake_frames_skipped_max: 0,
        }
    }

    /// Nouvelle génération de capture : la numérotation de la caméra repart (aucun saut compté
    /// comme perte entre deux générations), y compris à la première génération donnée après des
    /// images qui n'en portaient pas. Une image sans génération garde la dernière connue.
    fn note_generation(&mut self, g: Option<u64>) {
        if g.is_some() && g != self.generation {
            self.restart();
            self.generation = g;
        }
    }

    /// Redémarrage d'une source arrêtée : numérotation et cadence capteur repartent (les
    /// compteurs cumulés sont gardés).
    fn restart_capture(&mut self) {
        self.restart();
        self.first_ts = None;
        self.ts_frames = 0;
        self.generation = None;
    }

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

/// Une source : son pipeline (segments successifs séparés par les pauses), ses compteurs de
/// soumission et son relevé.
pub(crate) struct SourceSlot {
    /// Indice local.
    pub index: u32,
    /// Forme du pipeline (changée seulement à la redéclaration d'une source arrêtée).
    pub shape: Mutex<PipelineShape>,
    /// Segment de pipeline en cours (`None` pendant une pause, après l'arrêt de la source ou de
    /// la session). Le fil caméra le prend à chaque image : seule la copie des compteurs (relevé)
    /// le tient en plus, jamais un arrêt ni un démarrage.
    pub pipeline: Mutex<Option<Ff1Realtime>>,
    /// Compteurs cumulés des segments terminés.
    pub base: Mutex<RealtimeStats>,
    /// Changement de segment en cours : relevé différé pour ne pas compter deux fois.
    pub transition: AtomicBool,
    /// Canaux des segments suivants, dans l'ordre, repris un à un par le fil d'ingestion (une
    /// file : deux segments démarrés dans un même tour ne s'écrasent pas).
    pub next_events: Mutex<VecDeque<ChanReceiver<RealtimeEvent>>>,
    /// Pipeline en marche (lu par l'instantané sans prendre le verrou du pipeline).
    pub running: AtomicBool,
    /// Observation du front (suite d'images traitées sans bandeau, retour du bandeau, gel en
    /// cours), gardée d'un segment au suivant, remise à zéro au redémarrage de la source.
    pub watch: Arc<FrontWatch>,
    /// Exempte de veille (configuration `standby_exempt`, ou déclaration).
    pub exempt: AtomicBool,
    /// Rang de déclaration (création ou redémarrage) : la première source déclarée en marche
    /// est exempte de veille si aucune ne l'est.
    pub declared_seq: AtomicU64,
    /// Dernière image avec bandeau ingérée (ms de session ; début du segment avant la première ;
    /// information seulement, la veille n'en dépend pas).
    pub last_banner_ms: AtomicU64,
    /// Une image avec bandeau a été traitée depuis le début du segment.
    pub banner_seen: AtomicBool,
    /// Segments démarrés.
    pub segments: AtomicU64,
    /// Côté soumission.
    pub submit: Mutex<SubmitSide>,
    /// Relevé de cette source (≤ 1 Hz).
    pub reading: Mutex<Option<PipelineReading>>,
    /// Arrêtée par l'hôte : images refusées, aucun pipeline relancé à la reprise.
    pub stopped: AtomicBool,
    /// Déclarations reçues.
    pub declarations: AtomicU64,
    /// Description statique déclarée.
    pub info: Mutex<Option<SourceInfo>>,
}

impl SourceSlot {
    fn new(index: u32, shape: PipelineShape, exempt: bool, seq: u64) -> SourceSlot {
        SourceSlot {
            index,
            watch: Arc::default(),
            exempt: AtomicBool::new(exempt),
            declared_seq: AtomicU64::new(seq),
            shape: Mutex::new(shape),
            pipeline: Mutex::new(None),
            base: Mutex::new(RealtimeStats::default()),
            transition: AtomicBool::new(false),
            next_events: Mutex::new(VecDeque::new()),
            running: AtomicBool::new(false),
            last_banner_ms: AtomicU64::new(0),
            banner_seen: AtomicBool::new(false),
            segments: AtomicU64::new(0),
            submit: Mutex::new(SubmitSide::new()),
            reading: Mutex::new(None),
            stopped: AtomicBool::new(false),
            declarations: AtomicU64::new(0),
            info: Mutex::new(None),
        }
    }

    fn caps(&self, cfg: &FastConfig) -> [usize; 3] {
        [
            lock(&self.shape).input_queue,
            cfg.calib_queue,
            cfg.ldpc_queue,
        ]
    }
}

/// État partagé entre les fils caméra, le fil d'ingestion et l'interface.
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
    /// Sources (la 0 existe toujours) ; une source créée n'est jamais retirée.
    sources: [OnceLock<SourceSlot>; MAX_FAST_SOURCES],
    /// Soumissions à une source inexistante.
    pub unknown_source_submits: AtomicU64,
    /// Déclarations (rang suivant).
    declare_seq: AtomicU64,
    /// Sérialise pause, reprise, finalisation, destruction, déclaration et arrêt de source.
    lifecycle: Mutex<()>,
    pub core: Mutex<Option<IngestCore>>,
    pub stats: Mutex<StatsCache>,
    lease: Mutex<Option<StoreLease>>,
    store: PathBuf,
    /// Bilan de l'épinglage du segment en cours (source 0 seulement).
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

    /// Source `i`, si elle existe.
    pub fn slot(&self, i: usize) -> Option<&SourceSlot> {
        self.sources.get(i).and_then(OnceLock::get)
    }

    /// Source 0 (créée avec la session).
    pub fn source0(&self) -> &SourceSlot {
        self.slot(0).expect("source 0 créée avec la session")
    }

    /// Sources existantes, par indice croissant.
    pub fn slots(&self) -> impl Iterator<Item = &SourceSlot> {
        self.sources.iter().filter_map(OnceLock::get)
    }

    /// Veille possible : seuil non nul, et plusieurs sources en marche (ou option).
    pub fn standby_enabled(&self) -> bool {
        self.cfg.standby_frames() > 0
            && (self.cfg.standby_single_source
                || self
                    .slots()
                    .filter(|s| !s.stopped.load(Ordering::Acquire))
                    .count()
                    >= 2)
    }

    /// Exemption de veille de `slot` : (exempte, implicitement). Implicite : aucune source en
    /// marche n'est exempte, et `slot` est la première déclarée de celles en marche (jamais
    /// toutes les sources en veille) ; sauf `standby_single_source` (essais).
    pub fn exemption(&self, slot: &SourceSlot) -> (bool, bool) {
        if slot.exempt.load(Ordering::Acquire) {
            return (true, false);
        }
        if self.cfg.standby_single_source {
            return (false, false);
        }
        let mut first: Option<(u64, u32)> = None;
        for s in self.slots().filter(|s| !s.stopped.load(Ordering::Acquire)) {
            if s.exempt.load(Ordering::Acquire) {
                return (false, false);
            }
            let q = s.declared_seq.load(Ordering::Acquire);
            if first.is_none_or(|(f, _)| q < f) {
                first = Some((q, s.index));
            }
        }
        let implicit = first.is_some_and(|(_, i)| i == slot.index);
        (implicit, implicit)
    }

    fn next_declaration(&self) -> u64 {
        self.declare_seq.fetch_add(1, Ordering::AcqRel)
    }

    /// Fils de pipeline des sources non arrêtées, sauf `except`.
    fn threads_in_use(&self, except: Option<u32>) -> usize {
        self.slots()
            .filter(|s| Some(s.index) != except && !s.stopped.load(Ordering::Acquire))
            .map(|s| lock(&s.shape).threads())
            .sum()
    }

    /// Relevé des compteurs des pipelines (fil d'ingestion, hors du verrou de l'ingestion). Les
    /// lectures de `/proc` et `/sys` sont faites avant tout verrou ; le verrou du pipeline d'une
    /// source n'est tenu que pendant la copie de ses compteurs de `vq-fast` (durée mesurée :
    /// `took`, la plus longue des sources), le cumul et la libération des copies se font après.
    ///
    /// Les verrous des bases (cumul des segments terminés) de TOUTES les sources sont tenus, par
    /// indice croissant, de la lecture au rangement : un arrêt de segment ([`Self::end_segment`],
    /// qui ne prend que la base de SA source) ne peut donc pas verser ses compteurs dans sa base
    /// entre la copie et le cumul (compte double), ni ranger son relevé avant celui-ci. Ordre :
    /// bases → pipeline d'une source (copie seule) → relevés ; les fils caméra ne prennent ni
    /// les bases ni les relevés.
    fn refresh_stats(&self) {
        let slots: Vec<&SourceSlot> = self.slots().collect();
        if slots.iter().any(|s| s.transition.load(Ordering::Acquire)) {
            return;
        }
        let io = IoReading::read(&self.topology);
        let bases: Vec<_> = slots.iter().map(|s| lock(&s.base)).collect();
        if slots.iter().any(|s| s.transition.load(Ordering::Acquire)) {
            return;
        }
        let mut took: Option<f64> = None;
        let mut per: Vec<(u32, RealtimeStats)> = Vec::with_capacity(slots.len());
        for (s, base) in slots.iter().zip(&bases) {
            let t = Instant::now();
            let cur = lock(&s.pipeline).as_ref().map(Ff1Realtime::stats);
            if cur.is_some() {
                let ms = t.elapsed().as_secs_f64() * 1e3;
                took = Some(took.map_or(ms, |m: f64| m.max(ms)));
            }
            per.push((s.index, merge_stats(base, cur.as_ref())));
            drop(cur);
        }
        for (s, (_, m)) in slots.iter().zip(&per) {
            *lock(&s.reading) = Some(PipelineReading::of(m, s.caps(&self.cfg)));
        }
        let r = PipelineReading::of(&aggregate_stats(&per), self.caps());
        let now = self.now_ms();
        lock(&self.stats).update(r, now, took, io);
        drop(bases);
    }

    fn caps(&self) -> [usize; 3] {
        [
            self.cfg.input_queue,
            self.cfg.calib_queue,
            self.cfg.ldpc_queue,
        ]
    }

    /// Arrête le segment en cours de la source `slot` (bloquant : files vidées, états ouverts
    /// clos et décodés, fils rejoints) ; ses compteurs finaux rejoignent sa base. Les événements
    /// restants sont dans le canal du segment, que le fil d'ingestion vide avant de le quitter.
    fn end_segment(&self, slot: &SourceSlot) {
        // Relevés suspendus jusqu'au versement (un relevé déjà commencé tient la base : il range
        // au pire un cumul sans ce segment, corrigé par le relevé final ci-dessous).
        slot.transition.store(true, Ordering::Release);
        let rt = lock(&slot.pipeline).take();
        slot.running.store(false, Ordering::Release);
        if let Some(mut rt) = rt {
            let fin = catch_unwind(AssertUnwindSafe(|| rt.finish()));
            {
                let mut b = lock(&slot.base);
                let mut m = match &fin {
                    Ok(st) => merge_stats(&b, Some(st)),
                    Err(_) => merge_stats(&b, None),
                };
                m.worker_panicked |= fin.is_err();
                *b = m;
            }
            let _ = catch_unwind(AssertUnwindSafe(move || drop(rt)));
        }
        slot.transition.store(false, Ordering::Release);
        self.refresh_stats();
    }

    /// Démarre un segment de pipeline pour `slot` (création, reprise, redéclaration).
    fn start_segment(&self, slot: &SourceSlot) -> Result<(), FfiError> {
        let shape = *lock(&slot.shape);
        let (rt, events, pins) =
            start_pipeline(&self.cfg, shape, slot.index == 0, Arc::clone(&slot.watch))?;
        if slot.index == 0 {
            *lock(&self.pins) = pins;
        }
        lock(&slot.next_events).push_back(events);
        // Âge du dernier bandeau (information) compté depuis le début du segment.
        slot.last_banner_ms.store(self.now_ms(), Ordering::Release);
        slot.banner_seen.store(false, Ordering::Release);
        *lock(&slot.pipeline) = Some(rt);
        slot.running.store(true, Ordering::Release);
        slot.segments.fetch_add(1, Ordering::AcqRel);
        Ok(())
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
        let mut rx = Receiver::open(lease.path(), cfg.limits())?;
        rx.set_resume_rule(match cfg.resume {
            config::Resume::Auto => vq_rx::ResumeRule::Auto,
            config::Resume::AutoUnlessOffered => vq_rx::ResumeRule::AutoUnlessOffered,
            config::Resume::Manual => vq_rx::ResumeRule::Ask,
        });
        let fusion = MultiCollector::new(Ff1Ingest::new(rx, cfg.codes()), cfg.collector_limits());
        let core = IngestCore::new(fusion, &cfg)?;
        let shared = Arc::new(Shared {
            store: lease.path().to_path_buf(),
            epoch: Instant::now(),
            stopping: AtomicBool::new(false),
            finalized: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            sources: std::array::from_fn(|_| OnceLock::new()),
            unknown_source_submits: AtomicU64::new(0),
            declare_seq: AtomicU64::new(0),
            lifecycle: Mutex::new(()),
            core: Mutex::new(Some(core)),
            stats: Mutex::new(StatsCache::default()),
            lease: Mutex::new(Some(lease)),
            pins: Mutex::new(Vec::new()),
            topology: sysinfo::topology(),
            cpu_base_ns: vq_sys::sysprobe::process_cpu_time_ns(),
            cfg,
        });
        let slot0 = SourceSlot::new(
            0,
            shared.cfg.shape(),
            shared.cfg.standby_exempt_at_start(0),
            shared.next_declaration(),
        );
        let _ = shared.sources[0].set(slot0);
        shared.start_segment(shared.source0())?;
        let worker = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("vq-ff1-ingest".into())
            .spawn(move || ingest_loop(worker))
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

    /// Soumet une image à la source 0 ; n'attend jamais le traitement (voir [`FastSubmit`]). Ne
    /// conserve aucune référence à `f.luma` après le retour.
    pub fn submit(&self, f: &FastFrame<'_>) -> FastSubmit {
        let meta = ObservationMeta {
            capture_number: f.frame_number,
            timestamp_ns: f.timestamp_ns,
            ..ObservationMeta::default()
        };
        self.submit_source(0, f, &meta)
    }

    /// Comme [`Self::submit`], mais admet aussi un pas de pixel de 2 : luminance entrelacée d'une
    /// image YUYV (`Y0 U Y1 V`, un octet de luminance sur deux), extraite à la copie dans le
    /// tampon de la file, sans copie intermédiaire. Chaque pixel occupe `pixel_stride` octets :
    /// `row_stride ≥ width·pixel_stride`, tampon d'au moins `(height − 1)·row_stride +
    /// width·pixel_stride` octets. Avec un pas de 1, exactement [`Self::submit`]. Employée par
    /// l'interface C (`VQ_PIXEL_YUYV`, ABI 3.1) ; [`Self::submit`] et [`Self::submit_source`]
    /// gardent le refus de tout pas autre que 1 (liaisons JNI inchangées).
    pub fn submit_strided(&self, f: &FastFrame<'_>) -> FastSubmit {
        let meta = ObservationMeta {
            capture_number: f.frame_number,
            timestamp_ns: f.timestamp_ns,
            ..ObservationMeta::default()
        };
        self.submit_source_with(0, f, &meta, MAX_PIXEL_STRIDE)
    }

    /// Soumet une image à la source `index` (EXPÉRIMENTAL, multi-sources) avec ses métadonnées
    /// d'observation (journalisées, sans logique) ; même contrat que [`Self::submit`] : jamais
    /// d'attente du traitement, seuls des verrous courts de CETTE source, aucune allocation.
    /// Source inconnue ou arrêtée : [`FastSubmit::UnknownSource`].
    pub fn submit_source(
        &self,
        index: u32,
        f: &FastFrame<'_>,
        meta: &ObservationMeta,
    ) -> FastSubmit {
        self.submit_source_with(index, f, meta, 1)
    }

    /// [`Self::submit_source`] qui admet aussi un pas de pixel de 2, comme
    /// [`Self::submit_strided`] pour la source 0. Employée par l'interface C
    /// (`vqrx_submit_source_frame`, ABI 3.4).
    pub fn submit_source_strided(
        &self,
        index: u32,
        f: &FastFrame<'_>,
        meta: &ObservationMeta,
    ) -> FastSubmit {
        self.submit_source_with(index, f, meta, MAX_PIXEL_STRIDE)
    }

    /// [`Self::submit_source`] avec le plus grand pas de pixel admis (`max_pixel_stride`).
    fn submit_source_with(
        &self,
        index: u32,
        f: &FastFrame<'_>,
        meta: &ObservationMeta,
        max_pixel_stride: u32,
    ) -> FastSubmit {
        let sh = &*self.shared;
        let Some(slot) = sh.slot(index as usize) else {
            sh.unknown_source_submits.fetch_add(1, Ordering::AcqRel);
            return FastSubmit::UnknownSource;
        };
        let t0 = Instant::now();
        let out = self.submit_inner(slot, f, meta.generation, max_pixel_stride);
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        let now = sh.now_ms();
        // Image entrelacée (YUYV, `submit_strided` seulement) : messages à elle ; ceux d'un plan
        // Y (pas de pixel 1, et tout appel de `submit` ou `submit_source`) ne changent pas.
        let yuyv = max_pixel_stride > 1 && f.pixel_stride == 2;
        let mut s = lock(&slot.submit);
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
                Some(if yuyv {
                    "image YUYV invalide (dimensions, largeur ou pas de ligne)"
                } else {
                    "plan Y invalide (dimensions, pas de ligne ou pas de pixel)"
                })
            }
            FastSubmit::BufferTooSmall => {
                fr.refused_buffer_too_small += 1;
                Some(if yuyv {
                    "tampon plus court que l'image YUYV annoncée"
                } else {
                    "tampon plus court que le plan Y annoncé"
                })
            }
            FastSubmit::Paused => {
                fr.refused_paused += 1;
                None
            }
            FastSubmit::Closed => {
                fr.refused_closed += 1;
                None
            }
            FastSubmit::UnknownSource => {
                fr.refused_unknown_source += 1;
                None
            }
            FastSubmit::SkippedStandby => {
                fr.skipped_standby += 1;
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
            s.last_ms = Some(now);
        }
        if out == FastSubmit::Accepted {
            s.meta = *meta;
            if let Some(ts) = f.timestamp_ns {
                s.first_ts.get_or_insert(ts);
                s.ts_frames += 1;
            }
        }
        out
    }

    fn submit_inner(
        &self,
        slot: &SourceSlot,
        f: &FastFrame<'_>,
        generation: Option<u64>,
        max_pixel_stride: u32,
    ) -> FastSubmit {
        let sh = &*self.shared;
        if sh.stopping.load(Ordering::Acquire) {
            return FastSubmit::Closed;
        }
        if slot.stopped.load(Ordering::Acquire) {
            return FastSubmit::UnknownSource;
        }
        if sh.paused.load(Ordering::Acquire) {
            return FastSubmit::Paused;
        }
        if f.width < 2
            || f.height < 2
            || f.width > MAX_DIMENSION
            || f.height > MAX_DIMENSION
            || f.pixel_stride == 0
            || f.pixel_stride > max_pixel_stride
            || u64::from(f.row_stride) < u64::from(f.width) * u64::from(f.pixel_stride)
        {
            return FastSubmit::InvalidArgument;
        }
        let (w, h, stride) = (f.width as usize, f.height as usize, f.row_stride as usize);
        let ps = f.pixel_stride as usize;
        // Pas de pixel 1 : `(h − 1)·stride + w`, comme avant.
        let need = (h - 1)
            .checked_mul(stride)
            .and_then(|n| n.checked_add(w * ps));
        if need.is_none_or(|n| f.luma.len() < n) {
            return FastSubmit::BufferTooSmall;
        }
        let (index, dropped, skip) = {
            let mut s = lock(&slot.submit);
            s.note_generation(generation);
            // Numérotation tenue pour toute image (aucune perte caméra inventée ni oubliée).
            let (index, dropped) = s.assign(f);
            s.frames.camera_dropped = s.frames.camera_dropped.saturating_add(dropped);
            let skip = self.standby_skip(slot, &mut s, index);
            (index, dropped, skip)
        };
        if skip {
            // Rien n'est copié ; le pipeline compte l'image retenue (états jamais vus « pendant
            // une veille »).
            if let Some(rt) = lock(&slot.pipeline).as_ref() {
                rt.note_withheld();
            }
            return FastSubmit::SkippedStandby;
        }
        let plane = FramePlane {
            luma: f.luma,
            width: w,
            height: h,
            row_stride: stride,
            index,
            ts: f.timestamp_ns,
            dropped_before: dropped,
        };
        let g = lock(&slot.pipeline);
        let Some(rt) = g.as_ref() else {
            // Segment arrêté entre les tests ci-dessus et ce verrou.
            return if slot.stopped.load(Ordering::Acquire) {
                FastSubmit::UnknownSource
            } else if sh.paused.load(Ordering::Acquire) {
                FastSubmit::Paused
            } else {
                FastSubmit::Closed
            };
        };
        match catch_unwind(AssertUnwindSafe(|| rt.submit_strided(plane, ps))) {
            Ok(Submit::Accepted) => FastSubmit::Accepted,
            Ok(Submit::RefusedQueueFull) => FastSubmit::RefusedQueueFull,
            Ok(Submit::RefusedInvalid) => FastSubmit::InvalidArgument,
            Ok(Submit::RefusedStopped) => FastSubmit::Closed,
            Err(_) => FastSubmit::Internal,
        }
    }

    /// Veille de la source (sous le verrou de sa soumission) : rend vrai si l'image de rang
    /// `index` doit être ignorée. Entrée en veille : `standby_after_frames` images TRAITÉES
    /// (finalisées par le front de la source) consécutives sans bandeau, jamais à l'horloge ; une
    /// pause, une caméra arrêtée ou redémarrée, un retard d'ingestion n'y entrent donc pas. En
    /// veille, une image sur `standby_every` passe (la première comprise) ; sortie dès que le
    /// front a finalisé une image à bandeau (la suite sans bandeau repart de zéro). Source
    /// exempte ([`Shared::exemption`]) : jamais en veille.
    fn standby_skip(&self, slot: &SourceSlot, s: &mut SubmitSide, index: u64) -> bool {
        let sh = &*self.shared;
        let n = sh.cfg.standby_frames();
        let applies = n > 0 && sh.standby_enabled() && !sh.exemption(slot).0;
        let now = sh.now_ms();
        if applies && slot.watch.frames_without_banner() >= n {
            if s.standby_since.is_none() {
                s.standby_since = Some(now);
                s.standby_entries += 1;
                s.standby_rank = 0;
                s.standby_passed.clear();
                s.standby_skipped_cur = 0;
            }
            let rank = s.standby_rank;
            s.standby_rank += 1;
            if rank % u64::from(sh.cfg.standby_every) != 0 {
                s.standby_skipped_cur += 1;
                if let Some(last) = s.standby_passed.back_mut() {
                    last.1 += 1;
                }
                return true;
            }
            if s.standby_passed.len() == STANDBY_PASSED_KEPT {
                s.standby_passed.pop_front();
            }
            s.standby_passed.push_back((index, 0));
            return false;
        }
        if let Some(t) = s.standby_since.take() {
            s.standby_ms += now.saturating_sub(t);
            if applies {
                // Sortie sur retour du bandeau : images ignorées après l'image analysée qui l'a
                // vu revenir (toutes celles de la veille si cette image la précède).
                let w = slot.watch.last_return().map(|(i, _)| i);
                let cost = match s.standby_passed.iter().position(|e| Some(e.0) == w) {
                    Some(k) => s.standby_passed.iter().skip(k).map(|e| e.1).sum(),
                    None => s.standby_skipped_cur,
                };
                s.wakeups += 1;
                s.wake_frames_skipped += cost;
                s.wake_frames_skipped_max = s.wake_frames_skipped_max.max(cost);
            }
        }
        false
    }

    /// Déclare la source `index` (EXPÉRIMENTAL ; JSON de [`SourceSpec`]) : description statique
    /// et, pour une source nouvelle ou arrêtée, démarrage de son pipeline (BLOQUANT : création
    /// des fils ; hors du fil principal). Source en marche : seule la description change (un
    /// réglage de pipeline différent est refusé, `[INVALID_STATE]` : arrêter la source d'abord).
    /// Budget : les fils de toutes les sources non arrêtées ne dépassent pas
    /// `max_pipeline_threads`. Pendant une pause, le pipeline démarre à la reprise.
    pub fn declare_source(&self, index: u32, json: &str) -> Result<(), FfiError> {
        let spec = SourceSpec::parse(json)?;
        let i = index as usize;
        if i >= MAX_FAST_SOURCES {
            return Err(FfiError::InvalidArgument(format!(
                "source {index} : indices 0 à {}",
                MAX_FAST_SOURCES - 1
            )));
        }
        let _l = lock(&self.shared.lifecycle);
        self.check_running()?;
        // Cœur hors d'usage : refus AVANT de démarrer quoi que ce soit.
        self.with_core(|_, _| Ok(()))?;
        let sh = &*self.shared;
        let paused = sh.paused.load(Ordering::Acquire);
        let budget = |shape: PipelineShape| -> Result<(), FfiError> {
            let used = sh.threads_in_use(Some(index));
            if used + shape.threads() > sh.cfg.pipeline_budget() {
                return Err(FfiError::InvalidArgument(format!(
                    "source {index} : {} fils de pipeline demandés, {used} déjà pris, plafond \
                     max_pipeline_threads = {}",
                    shape.threads(),
                    sh.cfg.pipeline_budget()
                )));
            }
            Ok(())
        };
        let restarted = match sh.slot(i) {
            Some(slot) if !slot.stopped.load(Ordering::Acquire) => {
                let cur = *lock(&slot.shape);
                if spec.has_pipeline() && spec.shape(cur) != cur {
                    return Err(FfiError::InvalidState(format!(
                        "source {index} en marche : arrêter la source avant de changer son \
                         pipeline"
                    )));
                }
                false
            }
            Some(slot) => {
                let before = *lock(&slot.shape);
                let shape = spec.shape(before);
                budget(shape)?;
                let exempt = slot.exempt.load(Ordering::Acquire);
                *lock(&slot.shape) = shape;
                lock(&slot.submit).restart_capture();
                slot.watch.reset();
                slot.declared_seq
                    .store(sh.next_declaration(), Ordering::Release);
                if let Some(e) = spec.standby_exempt {
                    slot.exempt.store(e, Ordering::Release);
                }
                slot.stopped.store(false, Ordering::Release);
                if !paused {
                    if let Err(e) = sh.start_segment(slot) {
                        // Source laissée arrêtée, avec ses réglages d'avant.
                        slot.stopped.store(true, Ordering::Release);
                        slot.exempt.store(exempt, Ordering::Release);
                        *lock(&slot.shape) = before;
                        return Err(e);
                    }
                }
                true
            }
            None => {
                let shape = spec.shape(sh.cfg.shape());
                budget(shape)?;
                let slot = SourceSlot::new(
                    index,
                    shape,
                    spec.standby_exempt
                        .unwrap_or_else(|| sh.cfg.standby_exempt_at_start(index)),
                    sh.next_declaration(),
                );
                if !paused {
                    sh.start_segment(&slot)?;
                }
                if sh.sources[i].set(slot).is_err() {
                    return Err(FfiError::Internal(format!(
                        "source {index} créée deux fois"
                    )));
                }
                true
            }
        };
        let slot = sh.slot(i).expect("source déclarée");
        if let Some(e) = spec.standby_exempt {
            slot.exempt.store(e, Ordering::Release);
        }
        slot.declarations.fetch_add(1, Ordering::AcqRel);
        if spec.info.is_some() {
            *lock(&slot.info) = spec.info.clone();
        }
        let info = spec.info;
        self.with_core(move |core, s| {
            core.fusion
                .declare(SourceId(index), info)
                .map_err(FfiError::InvalidArgument)?;
            let what = if restarted { "démarrée" } else { "décrite" };
            core.push_event(
                "source_declared",
                s.now_ms(),
                Some(format!("source {index} {what}")),
            );
            Ok(())
        })
    }

    /// Arrête la source `index` (disparition, panne de capteur) : images suivantes refusées
    /// ([`FastSubmit::UnknownSource`]), son pipeline est vidé (états ouverts clos et décodés) et
    /// tout ce qu'il a démodulé est ingéré ; rien de ce qui est acquis n'est perdu, les autres
    /// sources continuent. BLOQUANT (vidage du pipeline). Idempotent. Une nouvelle déclaration la
    /// redémarre.
    pub fn stop_source(&self, index: u32) -> Result<(), FfiError> {
        let _l = lock(&self.shared.lifecycle);
        self.check_running()?;
        let sh = &*self.shared;
        let slot = sh.slot(index as usize).ok_or_else(|| {
            FfiError::InvalidArgument(format!("source {index} inconnue (jamais déclarée)"))
        })?;
        if slot.stopped.swap(true, Ordering::AcqRel) {
            return Ok(());
        }
        // Événement d'arrêt AVANT la fermeture du canal : `source_ended` (fil d'ingestion, une
        // fois le canal vidé) le suit toujours.
        self.with_core(|core, s| {
            core.push_event(
                "source_stopped",
                s.now_ms(),
                Some(format!("source {index} arrêtée par l'hôte")),
            );
            Ok(())
        })?;
        let had_pipeline = lock(&slot.pipeline).is_some();
        sh.end_segment(slot);
        if !had_pipeline {
            // Pause : aucun segment à fermer. Si l'ancien canal se vide encore, sa fermeture
            // rappellera la fin, sans double compte (`MultiCollector::end_source`).
            self.with_core(|core, s| {
                core.source_ended(index, s.now_ms());
                Ok(())
            })?;
        }
        Ok(())
    }

    /// Exemption de veille de la source `index`, sans la déclarer ni rien démarrer ; sans effet sur
    /// une source qui n'existe pas.
    pub fn set_standby_exempt(&self, index: u32, exempt: bool) {
        if let Some(slot) = self.shared.slot(index as usize) {
            slot.exempt.store(exempt, Ordering::Release);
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

    /// Chronométrage du collecteur multi-sources depuis la création (EXPÉRIMENTAL, INSTABLE ;
    /// voir [`FusionTiming`]) : appels de `MultiCollector::ingest_state`, durée cumulée et plus
    /// long appel. Accesseur Rust seulement, absent de l'ABI JNI, de l'instantané JSON, de la
    /// trace et du résultat de la finalisation ; lisible jusqu'à la destruction (après
    /// [`Self::close`] : `Closed`). Prend le verrou court de l'instantané, jamais celui de la
    /// caméra.
    pub fn fusion_timing(&self) -> Result<FusionTiming, FfiError> {
        let guard = lock(&self.shared.core);
        let core = guard.as_ref().ok_or(FfiError::Closed)?;
        Ok(core.fusion_timing())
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
        self.with_core(|core, s| {
            core.confirm(id, s.now_ms())?;
            // Contenu déjà publié : fichier relevé tout de suite. Au tour suivant, l'offre d'un autre contenu
            // pourrait masquer l'état COMPLETE, et la finalisation ne rendrait rien. Règle de l'ABI C 3.5
            // seulement : les autres gardent leur suite d'événements.
            if s.cfg.resume == config::Resume::AutoUnlessOffered {
                core.note_published(s.now_ms(), s);
            }
            Ok(())
        })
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
        for slot in sh.slots() {
            sh.end_segment(slot);
        }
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
        for slot in sh.slots() {
            if slot.stopped.load(Ordering::Acquire) {
                continue;
            }
            if lock(&slot.pipeline).is_none() {
                sh.start_segment(slot)?;
            }
            lock(&slot.submit).restart();
        }
        let r = self.with_core(|core, s| {
            core.pause_requested = false;
            if !core.paused {
                return Ok(());
            }
            core.paused = false;
            core.fusion.receiver_mut().resume();
            core.trace_line("resume", None, s.now_ms(), s, false);
            Ok(())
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
    /// `stop`. Sans borne de taille : voir [`Self::start_trace_limited`].
    pub fn start_trace(&self, path: &Path) -> Result<(), FfiError> {
        self.start_trace_limited(path, u64::MAX)
    }

    /// [`Self::start_trace`] bornée : la trace s'arrête d'elle-même avant la ligne qui porterait le
    /// fichier au-delà de `max_bytes`. Sous le verrou de l'ingestion, l'ancienne trace est fermée
    /// avant que le fichier soit créé : deux démarrages sur le même chemin, successifs ou
    /// simultanés, ne s'y mêlent pas. En cas d'erreur, plus aucune trace n'est en cours.
    pub fn start_trace_limited(&self, path: &Path, max_bytes: u64) -> Result<(), FfiError> {
        self.with_core(|core, s| {
            let now = s.now_ms();
            // Une erreur de l'ancienne n'empêche pas la nouvelle.
            let _ = core.stop_trace(now, s);
            core.start_trace(FastTrace::create(path, max_bytes)?, now, s)
        })
    }

    /// Ligne `stop` et fermeture de la trace (sans effet sans trace). Une trace déjà arrêtée par une
    /// erreur ou par sa borne n'est pas signalée ici : voir [`Self::end_trace`].
    pub fn stop_trace(&self) -> Result<(), FfiError> {
        self.with_core(|core, s| {
            let running = core.trace_running();
            match core.stop_trace(s.now_ms(), s) {
                Err(e) if running => Err(e),
                _ => Ok(()),
            }
        })
    }

    /// [`Self::stop_trace`] qui dit comment la dernière trace a fini, une seule fois : l'erreur
    /// d'écriture qui l'a arrêtée est rendue même si elle date d'avant cet appel.
    pub fn end_trace(&self) -> Result<TraceEnd, FfiError> {
        self.with_core(|core, s| core.stop_trace(s.now_ms(), s))
    }

    /// Arrêt du pipeline (idempotent) : entrée fermée, files vidées, fils rejoints, compteurs
    /// finaux relevés, fil d'ingestion rejoint après le dernier événement.
    fn stop_pipeline(&self) {
        let sh = &*self.shared;
        sh.stopping.store(true, Ordering::Release);
        for slot in sh.slots() {
            sh.end_segment(slot);
        }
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
            core.trace_line("finish", Some(&reason), now, s, false);
            let snapshot = core.snapshot(now, s, true);
            Ok(FastFinal {
                abi: crate::runtime::ABI_VERSION,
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
                let _ = core.fusion.receiver_mut().flush();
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

#[cfg(test)]
thread_local! {
    /// Essais : le système refuse les fils demandés depuis ce fil.
    static REFUSE_THREADS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Démarre un segment de pipeline (création, reprise, déclaration) : réglages de la session et
/// forme de la source, sonde du cœur, épinglage (`pin` : source 0 seulement).
fn start_pipeline(
    cfg: &FastConfig,
    shape: PipelineShape,
    pin: bool,
    watch: Arc<FrontWatch>,
) -> Result<(Ff1Realtime, ChanReceiver<RealtimeEvent>, Vec<ThreadPin>), FfiError> {
    let mut rt_cfg = cfg.realtime();
    rt_cfg.front_threads = shape.front_threads;
    rt_cfg.ldpc_threads = shape.ldpc_threads;
    rt_cfg.input_queue = shape.input_queue;
    if cfg.cpu_probe {
        rt_cfg.cpu_probe = Some(vq_sys::affinity::current_cpu);
    }
    let threads = shape.threads();
    let (rt, pins) = if pin && cfg.pins_requested() {
        rt_cfg.on_thread_start = Some(pinning::hook);
        pinning::with_plan(pinning::PinPlan::of(cfg), threads, || {
            Ff1Realtime::start_watched(rt_cfg, watch)
        })
    } else {
        (Ff1Realtime::start_watched(rt_cfg, watch), Vec::new())
    };
    #[cfg(test)]
    let rt = if REFUSE_THREADS.get() {
        drop(rt);
        Err("fil refusé (essai)".to_owned())
    } else {
        rt
    };
    // Les réglages ont été validés par `FastConfig` et `SourceSpec`, dans les mêmes bornes : ce qui
    // échoue ici est la création d'un fil par le système, comme pour le fil d'ingestion.
    let mut rt = rt.map_err(|e| FfiError::io("pipeline", std::io::Error::other(e)))?;
    let events = rt
        .take_events()
        .ok_or_else(|| FfiError::Internal("canal des événements indisponible".into()))?;
    Ok((rt, events, pins))
}

/// Premier événement d'un tour : (source, événement), ou rien (attente écoulée, canal fermé).
fn wait_first(
    chans: &[Option<ChanReceiver<RealtimeEvent>>],
    live: &[usize],
    rr: usize,
    idle: bool,
    ended: &mut [bool],
) -> Option<(usize, RealtimeEvent)> {
    let wait = |i: usize, ms: u64, ended: &mut [bool]| {
        let ch = chans[i].as_ref()?;
        match ch.recv_timeout(Duration::from_millis(ms)) {
            Ok(ev) => Some((i, ev)),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => {
                ended[i] = true;
                None
            }
        }
    };
    match live.len() {
        0 => None,
        // Une seule source : attente sur son canal, comme avant les sources multiples.
        1 => wait(live[0], TICK_MS, ended),
        n => {
            for k in 0..n {
                let i = live[(rr + k) % n];
                if let Some(ch) = &chans[i] {
                    match ch.try_recv() {
                        Ok(ev) => return Some((i, ev)),
                        Err(TryRecvError::Empty) => {}
                        Err(TryRecvError::Disconnected) => ended[i] = true,
                    }
                }
            }
            if ended.iter().any(|&e| e) {
                return None;
            }
            let ms = if idle { TICK_MS } else { MULTI_TICK_MS };
            wait(live[rr % n], ms, ended)
        }
    }
}

/// Boucle du fil d'ingestion : événements de toutes les sources, tours périodiques, relevé des
/// compteurs. Chaque segment de pipeline d'une source a son canal : quand il est vidé et fermé
/// (pause, arrêt de la source ou de la session), l'ingestion le quitte et reprend le canal du
/// segment suivant de cette source s'il existe ; une source arrêtée par l'hôte est alors close
/// dans le collecteur (`source_ended`). Quand plus aucun canal n'est ouvert après une fermeture,
/// la fin de segment est signalée au cœur (`segment_end` : pause de `vq-rx`). Le fil sort quand
/// la session est arrêtée et que tous les événements ont été traités.
fn ingest_loop(sh: Arc<Shared>) {
    let mut chans: Vec<Option<ChanReceiver<RealtimeEvent>>> =
        (0..MAX_FAST_SOURCES).map(|_| None).collect();
    let mut last_refresh: Option<Instant> = None;
    let mut rr = 0usize;
    let mut idle_tours = 0u32;
    loop {
        for slot in sh.slots() {
            let i = slot.index as usize;
            if chans[i].is_none() {
                chans[i] = lock(&slot.next_events).pop_front();
            }
        }
        let mut live = [0usize; MAX_FAST_SOURCES];
        let mut n_live = 0;
        for (i, c) in chans.iter().enumerate() {
            if c.is_some() {
                live[n_live] = i;
                n_live += 1;
            }
        }
        let live = &live[..n_live];
        let mut ended = [false; MAX_FAST_SOURCES];
        if live.is_empty() {
            let pending = sh.slots().any(|s| !lock(&s.next_events).is_empty());
            if sh.stopping.load(Ordering::Acquire) && !pending {
                break;
            }
            std::thread::sleep(Duration::from_millis(TICK_MS));
        }
        let first = wait_first(&chans, live, rr, idle_tours >= IDLE_TOURS, &mut ended);
        rr = rr.wrapping_add(1);
        let mut handled = first.is_some();
        let period = lock(&sh.stats).period_ms.max(STATS_PERIOD_MS);
        if last_refresh.is_none_or(|t| t.elapsed() >= Duration::from_millis(period)) {
            last_refresh = Some(Instant::now());
            sh.refresh_stats();
        }
        {
            let mut guard = lock(&sh.core);
            let Some(core) = guard.as_mut() else { break };
            if core.fatal.is_some() {
                // Ingestion hors d'usage : on vide les canaux sans rien ingérer.
                for &i in live {
                    if let Some(ch) = &chans[i] {
                        loop {
                            match ch.try_recv() {
                                Ok(_) => {}
                                Err(TryRecvError::Empty) => break,
                                Err(TryRecvError::Disconnected) => {
                                    ended[i] = true;
                                    break;
                                }
                            }
                        }
                    }
                }
            } else {
                let r = catch_unwind(AssertUnwindSafe(|| {
                    if let Some((i, ev)) = first {
                        core.handle(ev, i as u32, sh.now_ms(), &sh);
                    }
                    let mut budget = EVENTS_PER_LOCK;
                    'tour: while budget > 0 {
                        let mut any = false;
                        for &i in live {
                            if ended[i] {
                                continue;
                            }
                            let Some(ch) = &chans[i] else { continue };
                            match ch.try_recv() {
                                Ok(ev) => {
                                    core.handle(ev, i as u32, sh.now_ms(), &sh);
                                    any = true;
                                    handled = true;
                                    budget -= 1;
                                    if budget == 0 {
                                        break 'tour;
                                    }
                                }
                                Err(TryRecvError::Empty) => {}
                                Err(TryRecvError::Disconnected) => ended[i] = true,
                            }
                        }
                        if !any {
                            break;
                        }
                    }
                    for &i in live {
                        if ended[i]
                            && sh
                                .slot(i)
                                .is_some_and(|s| s.stopped.load(Ordering::Acquire))
                        {
                            core.source_ended(i as u32, sh.now_ms());
                        }
                    }
                    let any_ended = live.iter().any(|&i| ended[i]);
                    let still_open = live.iter().any(|&i| !ended[i]);
                    // Fin de segment : à la fermeture du dernier canal ouvert, ou pause demandée
                    // sans aucun canal (toutes les sources arrêtées) : `vq-rx` est mis en pause et
                    // rendu durable dans les deux cas.
                    let none_pending = || sh.slots().all(|s| lock(&s.next_events).is_empty());
                    if (any_ended && !still_open) || (live.is_empty() && none_pending()) {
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
        idle_tours = if handled {
            0
        } else {
            idle_tours.saturating_add(1)
        };
        for (i, e) in ended.iter().enumerate() {
            if *e {
                chans[i] = None;
            }
        }
        if chans.iter().all(Option::is_none) && sh.stopping.load(Ordering::Acquire) {
            let pending = sh.slots().any(|s| !lock(&s.next_events).is_empty());
            if !pending {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side() -> SubmitSide {
        SubmitSide::new()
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
    fn aggregate_of_one_source_is_its_reading_and_of_several_their_sum() {
        let mut a = RealtimeStats {
            submitted: 10,
            states_output: 4,
            wall_s: 3.0,
            ..RealtimeStats::default()
        };
        a.threads.push(vq_fast::ff1::realtime::ThreadBusy {
            name: "vq-ff1-front-0".into(),
            busy_s: 1.5,
        });
        let one = aggregate_stats(&[(0, a.clone())]);
        let r = |s: &RealtimeStats| PipelineReading::of(s, [3, 4, 4]);
        assert_eq!(r(&one), r(&merge_stats(&a, None)));
        let mut b = a.clone();
        b.wall_s = 5.0;
        b.worker_panicked = true;
        let two = aggregate_stats(&[(0, a.clone()), (2, b)]);
        assert_eq!(two.submitted, 20);
        assert_eq!(two.states_output, 8);
        assert!((two.wall_s - 5.0).abs() < 1e-12);
        assert!(two.worker_panicked);
        let names: Vec<&str> = two.threads.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["vq-ff1-front-0", "s2/vq-ff1-front-0"]);
        assert_eq!(aggregate_stats(&[]).submitted, 0);
    }

    #[test]
    fn merged_latencies_keep_exact_counts() {
        let mut a = LatencyHist::default();
        let mut b = LatencyHist::default();
        for i in 1..=10 {
            a.add(f64::from(i));
            b.add(f64::from(i) * 2.0);
        }
        let mut m = a.clone();
        m.merge_from(&b);
        let s = m.summary();
        assert_eq!(s.n, 20);
        assert!((s.mean - 8.25).abs() < 1e-9);
        assert!((s.max - 20.0).abs() < 1e-9);
        assert_eq!(s.recent_n, 20);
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
        assert_eq!(FastSubmit::UnknownSource.code(), -10);
        assert_eq!(FastSubmit::SkippedStandby.code(), 1);
    }

    /// REC-H-01 (TEST) : le seuil de pureté des règles latérales effectif paraît dans les trois
    /// sorties de la vue de configuration : instantané complet, ligne `start` de la trace JSONL
    /// et rapport final ; 0.70 sans le champ (défaut depuis la décision du 2026-12-12), la valeur
    /// donnée sinon.
    #[test]
    fn ruler_purity_is_traced_in_snapshot_trace_and_final_report() {
        let dir = tempfile::Builder::new()
            .prefix("vqrx-ruler-purity-")
            .tempdir()
            .unwrap();
        for (k, (json, v, text)) in [
            ("", 0.70f32, "0.7"),
            (r#"{"ruler_purity": 0.95}"#, 0.95f32, "0.95"),
        ]
        .into_iter()
        .enumerate()
        {
            let sub = dir.path().join(format!("s{k}"));
            let s = FastSession::create(&sub.join("store"), json).unwrap();
            let trace = sub.join("trace.jsonl");
            s.start_trace(&trace).unwrap();
            let field = format!(r#""ruler_purity":{text}}}"#);
            let snap = s.snapshot().unwrap();
            assert_eq!(
                snap.config.as_ref().unwrap().ruler_purity.to_bits(),
                v.to_bits()
            );
            assert!(s.snapshot_json().unwrap().contains(&field), "{json}");
            let fin = s.finalize().unwrap();
            let c = fin
                .snapshot
                .config
                .as_ref()
                .expect("vue de configuration finale");
            assert_eq!(c.ruler_purity.to_bits(), v.to_bits());
            assert!(
                serde_json::to_string(&fin).unwrap().contains(&field),
                "{json}"
            );
            s.stop_trace().unwrap();
            s.close();
            let text_trace = std::fs::read_to_string(&trace).unwrap();
            let start = text_trace.lines().next().expect("ligne start");
            let line: serde_json::Value = serde_json::from_str(start).unwrap();
            assert_eq!(line["event"], "start");
            assert!(start.contains(&field), "{start}");
            assert_eq!(
                line["config"]["ruler_purity"].as_f64().map(|x| x as f32),
                Some(v),
                "{json}"
            );
        }
    }

    /// Lot 2, corrections (B2 c, I3). TEST, SIMULATION (caméra synthétique `fast-synth`) : le
    /// fil d'ingestion est BLOQUÉ 2,5 s (verrou de l'ingestion tenu par le test) pendant qu'une
    /// source non exempte reçoit, au rythme de la caméra, des images à bandeau. Ni veille (la
    /// décision ne lit que le front), ni gel (mesuré au front, qui n'a pas cessé de finaliser).
    #[test]
    fn an_ingestion_delay_neither_puts_to_sleep_nor_counts_as_a_stall() {
        use vorqalux_cli::capture::CaptureReader;
        use vorqalux_cli::fastsynth::{self, FastSynthOptions};
        let dir = tempfile::Builder::new()
            .prefix("vqffi-fast-ingest-delay-")
            .tempdir_in(crate::dossier_essais::dossier_de_suite("ffi-tests"))
            .unwrap();
        let cap = dir.path().join("cap");
        let mut o = FastSynthOptions::new(cap.clone());
        o.format = vq_fast::ff1::Ff1Format {
            width: 1280,
            height: 800,
            module: 8,
            cell_px: 2,
            code: 1,
        };
        o.sensor = Some((1408, 880));
        o.size = Some(48 * 1024);
        o.seed = 5;
        o.gen_seed = 5 ^ 0x5EED;
        fastsynth::run(&o, &mut std::io::sink()).unwrap();
        let mut reader = CaptureReader::open(&cap).unwrap();
        let (w, h) = (reader.meta.width, reader.meta.height);
        let mut planes = Vec::new();
        while let Some(rec) = reader.next_record().unwrap() {
            let Ok(rec) = rec else { continue };
            let mut buf = Vec::new();
            reader.read_luma(&rec, &mut buf).unwrap();
            planes.push(buf);
        }
        assert!(planes.len() >= 10);
        let s = FastSession::create(
            &dir.path().join("u"),
            r#"{"input_queue": 4096, "degrade": false, "standby_after_frames": 5}"#,
        )
        .unwrap();
        s.declare_source(1, "").unwrap();
        let meta = ObservationMeta::default();
        let frame = |k: usize| FastFrame {
            luma: &planes[k % planes.len()],
            width: w as u32,
            height: h as u32,
            row_stride: w as u32,
            pixel_stride: 1,
            timestamp_ns: None,
            frame_number: None,
            dropped_before: None,
        };
        let watch = Arc::clone(&s.shared.slot(1).unwrap().watch);
        let held = lock(&s.shared.core);
        let t = Instant::now();
        let mut k = 0;
        while t.elapsed() < Duration::from_millis(2_500) {
            assert_eq!(s.submit_source(1, &frame(k), &meta), FastSubmit::Accepted);
            k += 1;
            std::thread::sleep(Duration::from_millis(33));
        }
        // Le front a continué pendant le blocage (images à bandeau finalisées).
        assert!(watch.banner_frames() > 0);
        drop(held);
        let t = Instant::now();
        let v = loop {
            let v = s.snapshot().unwrap();
            let x = &v.sources[1];
            if x.frames.processed >= x.frames.accepted || t.elapsed() > Duration::from_secs(60) {
                break v;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let x = &v.sources[1];
        assert_eq!(x.frames.processed, k as u64);
        assert_eq!(x.frames.skipped_standby, 0);
        assert_eq!(x.standby.entries, 0, "{:?}", x.standby);
        assert!(!x.standby.exempt && x.standby.enabled);
        assert_eq!(x.stalls.count, 0, "{:?}", x.stalls);
    }

    /// ABI C 3.1 (`VQ_PIXEL_YUYV`) : pas de pixel 2 admis par `submit_strided` SEULEMENT, avec
    /// ses bornes (pas de ligne et tampon comptés en pixels de deux octets) ; `submit` et
    /// `submit_source` refusent toujours tout pas autre que 1 (liaisons JNI inchangées).
    #[test]
    fn a_pixel_stride_of_two_is_admitted_by_submit_strided_only() {
        let dir = tempfile::Builder::new()
            .prefix("vqrx-pas-de-pixel-")
            .tempdir()
            .unwrap();
        let s = FastSession::create(&dir.path().join("m"), "").unwrap();
        let (w, h) = (64u32, 48u32);
        let buf = vec![128u8; (2 * w * h) as usize];
        fn f(luma: &[u8], w: u32, stride: u32, ps: u32) -> FastFrame<'_> {
            FastFrame {
                luma,
                width: w,
                height: 48,
                row_stride: stride,
                pixel_stride: ps,
                timestamp_ns: None,
                frame_number: None,
                dropped_before: None,
            }
        }
        let buf = buf.as_slice();
        // Pas 2 : refusé par submit et submit_source, admis par submit_strided.
        assert_eq!(s.submit(&f(buf, w, 2 * w, 2)), FastSubmit::InvalidArgument);
        assert_eq!(
            s.submit_source(0, &f(buf, w, 2 * w, 2), &ObservationMeta::default()),
            FastSubmit::InvalidArgument
        );
        assert_eq!(s.submit_strided(&f(buf, w, 2 * w, 2)), FastSubmit::Accepted);
        // Pas 1 par submit_strided : comme submit.
        assert_eq!(s.submit_strided(&f(buf, w, w, 1)), FastSubmit::Accepted);
        // Bornes du pas 2 : pas de ligne sous 2·largeur, tampon d'une ligne trop court, pas 0 ou 3.
        assert_eq!(
            s.submit_strided(&f(buf, w, 2 * w - 1, 2)),
            FastSubmit::InvalidArgument
        );
        let court = &buf[..(2 * w * (h - 1) + 2 * w - 1) as usize];
        assert_eq!(
            s.submit_strided(&f(court, w, 2 * w, 2)),
            FastSubmit::BufferTooSmall
        );
        let juste = &buf[..(2 * w * (h - 1) + 2 * w) as usize];
        assert_eq!(
            s.submit_strided(&f(juste, w, 2 * w, 2)),
            FastSubmit::Accepted
        );
        for ps in [0, 3] {
            assert_eq!(
                s.submit_strided(&f(buf, w / 4, 2 * w, ps)),
                FastSubmit::InvalidArgument,
                "pas {ps}"
            );
        }
        let v = s.snapshot().unwrap();
        assert_eq!(v.frames.accepted, 3);
        assert_eq!(v.frames.refused_invalid, 5);
        assert_eq!(v.frames.refused_buffer_too_small, 1);
        // Messages : ceux d'un plan Y inchangés pour submit et submit_source (même avec un pas 2) ;
        // propres à YUYV pour une image entrelacée passée à submit_strided.
        let last = |s: &FastSession| s.snapshot_json().unwrap();
        assert_eq!(
            s.submit_strided(&f(buf, w, 2 * w - 1, 2)),
            FastSubmit::InvalidArgument
        );
        assert!(last(&s).contains("image YUYV invalide"), "{}", last(&s));
        assert_eq!(s.submit(&f(buf, w, 2 * w, 2)), FastSubmit::InvalidArgument);
        assert!(
            last(&s).contains("plan Y invalide (dimensions, pas de ligne ou pas de pixel)"),
            "{}",
            last(&s)
        );
        assert_eq!(
            s.submit_strided(&f(court, w, 2 * w, 2)),
            FastSubmit::BufferTooSmall
        );
        assert!(last(&s).contains("tampon plus court que l'image YUYV annoncée"));
        assert_eq!(
            s.submit(&f(&buf[..10], w, w, 1)),
            FastSubmit::BufferTooSmall
        );
        assert!(last(&s).contains("tampon plus court que le plan Y annoncé"));
        s.close();
    }

    /// Trace : une erreur d'écriture la ferme, au départ, au tour périodique, à la pause ou à
    /// l'arrêt ; `end_trace` rend l'erreur une fois, `stop_trace` garde son contrat d'avant (muet
    /// sur une erreur passée), et la réception continue.
    #[test]
    fn a_trace_error_closes_the_trace_and_is_reported_once() {
        let dir = tempfile::tempdir().unwrap();
        let s = FastSession::create(&dir.path().join("m"), "").unwrap();
        let path = dir.path().join("t.jsonl");
        let running = || s.snapshot().unwrap().trace.active;
        let broken = || {
            s.with_core(|core, _| {
                core.break_trace(&path);
                Ok(())
            })
            .unwrap()
        };
        assert_eq!(s.end_trace().unwrap(), TraceEnd::None);
        // Fichier non créé : l'ancienne trace est fermée, plus rien en cours.
        s.start_trace(&path).unwrap();
        assert_eq!(s.start_trace(dir.path()).unwrap_err().code(), "IO");
        assert!(!running());
        assert_eq!(s.end_trace().unwrap(), TraceEnd::None);
        // Première ligne impossible à écrire.
        let e = s
            .with_core(|core, sh| {
                let mut t = FastTrace::create(&path, u64::MAX)?;
                t.break_for_test(&path);
                core.start_trace(t, sh.now_ms(), sh)
            })
            .unwrap_err();
        assert_eq!(e.code(), "IO");
        assert!(!running());
        assert_eq!(s.end_trace().unwrap(), TraceEnd::None);
        // Erreur en cours de route : la trace se ferme seule au tour suivant.
        s.start_trace(&path).unwrap();
        broken();
        let t0 = Instant::now();
        while running() && t0.elapsed().as_secs() < 20 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(!running());
        let snap = s.snapshot().unwrap();
        assert!(snap.background_error.unwrap().contains("trace arrêtée"));
        assert_eq!(s.end_trace().unwrap_err().code(), "IO");
        assert_eq!(
            s.end_trace().unwrap(),
            TraceEnd::None,
            "dite une seule fois"
        );
        // Contrat de `stop_trace` (ancien pont) : erreur de la ligne d'arrêt seulement.
        s.start_trace(&path).unwrap();
        broken();
        assert_eq!(s.stop_trace().unwrap_err().code(), "IO");
        s.stop_trace().unwrap();
        s.start_trace(&path).unwrap();
        broken();
        s.pause().unwrap();
        s.resume().unwrap();
        assert_eq!(s.end_trace().unwrap_err().code(), "IO");
        assert!(s.snapshot().unwrap().background_error.is_some());
        // Une trace saine efface l'erreur de la précédente, jamais une autre erreur de fond.
        s.start_trace(&path).unwrap();
        assert_eq!(s.snapshot().unwrap().background_error, None);
        assert_eq!(s.end_trace().unwrap(), TraceEnd::Closed);
        let other = Some("fsync final : essai".to_owned());
        s.with_core(|core, _| {
            core.background_error = other.clone();
            Ok(())
        })
        .unwrap();
        s.start_trace(&path).unwrap();
        assert_eq!(s.snapshot().unwrap().background_error, other);
        s.close();
    }

    /// Fil refusé par le système : `IO`, comme pour le fil d'ingestion ; rien ne change, ni pour une
    /// source nouvelle, ni pour une source arrêtée (fils et exemption compris).
    #[test]
    fn a_refused_thread_is_an_io_error_and_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let s = FastSession::create(&dir.path().join("m"), "").unwrap();
        let small = r#"{"front_threads": 1, "ldpc_threads": 1}"#;
        let refused = |json: &str| {
            REFUSE_THREADS.set(true);
            let e = s.declare_source(1, json).unwrap_err();
            REFUSE_THREADS.set(false);
            assert_eq!(e.code(), "IO", "{e}");
        };
        refused(small);
        assert_eq!(s.snapshot().unwrap().sources.len(), 1);
        s.declare_source(1, small).unwrap();
        s.stop_source(1).unwrap();
        refused(r#"{"front_threads": 2, "standby_exempt": true}"#);
        let v = s.snapshot().unwrap();
        assert!(v.sources[1].stopped && !v.sources[1].standby.exempt);
        assert_eq!(v.sources[1].threads_config, [1, 1, 1]);
        s.declare_source(1, "").unwrap();
        assert_eq!(s.snapshot().unwrap().sources[1].threads_config, [1, 1, 1]);
        REFUSE_THREADS.set(true);
        let e = FastSession::create(&dir.path().join("n"), "")
            .err()
            .unwrap();
        REFUSE_THREADS.set(false);
        assert_eq!(e.code(), "IO");
        s.close();
    }
}
