//! Pipeline temps réel du récepteur FF1 (ADR 0012 D6, lot L8a) : la chaîne de [`Ff1Receiver`](super::Ff1Receiver)
//! répartie sur PEU de fils à grain grossier, sans aucun fork-join par image, entrée qui ne
//! bloque jamais l'appelant, dégradation graduée comptée.
//!
//! # Fils et files
//!
//! ```text
//! submit() ──► [file d'entrée, N images] ──► front × F ──► [file d'étalonnage] ──► étalonnage × 1
//!   (copie du plan Y dans un            (images en alternance ;         ──► [file LDPC] ──► LDPC × L
//!    tampon recyclé, jamais d'attente)   analyse et assemblage dans      ──► remise en ordre ──► événements
//!                                        l'ordre des images)
//! ```
//!
//! - **front × F** : chaque fil prend la plus ancienne image en attente et la traite de bout en
//!   bout. Les parties à état ([`Ff1Front::analyze_head`] / [`Ff1Front::analyze_tail`] : suivi
//!   des marqueurs, bandeaux, règles ; [`Ff1Front::finalize`] et l'assemblage
//!   [`Ff1Assembly`]) passent dans l'ORDRE des images (relais par variable de condition pour
//!   l'analyse ; tampon de remise en ordre pour la finalisation : le fil qui dépose l'image
//!   attendue finalise toutes les images consécutives prêtes, aucun fil n'attend la
//!   démodulation d'un autre) ; la démodulation (recalage, échantillonnage, égalisation) tourne
//!   en même temps sur les F fils.
//! - **étalonnage × 1** : combinaison des observations, étalonnage aveugle (fenêtre glissante
//!   d'états), π⁻¹, débrouillage préparé ([`Ff1DecodeStage`]).
//! - **LDPC × L** : un état entier par fil, lots de 16 blocs, mémoire de travail gardée
//!   ([`PreparedState::finish_with`]).
//! - Sortie : [`RealtimeEvent`] sur un canal, bilans d'images dans l'ordre des images (envoyés
//!   sous le verrou du front par le fil qui finalise), états décodés (et abandons) dans l'ORDRE
//!   de clôture, celui de [`Ff1Receiver`](super::Ff1Receiver) ; l'ingestion (`vq-rx`,
//!   `Ff1Ingest`) reste chez le consommateur.
//!
//! Chaque fil calcule en séquentiel ([`crate::par::serial_scope`]) : aucun travail n'est confié
//! au pool `rayon` global. Toutes les attentes sont des variables de condition (aucune
//! scrutation). [`Ff1Realtime::finish`] (ou la destruction) arrête l'entrée, vide les files,
//! clôt les états ouverts et rejoint tous les fils.
//!
//! # Équivalence
//!
//! Sans surcharge (aucune image refusée, aucune dégradation déclenchée), le pipeline rend
//! exactement les états et les blocs de [`Ff1Receiver`](super::Ff1Receiver) (mêmes réglages) sur les mêmes images,
//! quel que soit F, L et l'entrelacement des fils (test `tests/ff1_realtime.rs`).
//!
//! # Dégradation graduée (ADR 0012 D6), dans l'ordre, chaque cause comptée
//!
//! 1. jamais bloquer la caméra : [`Ff1Realtime::submit`] n'attend jamais le traitement. File
//!    d'entrée pleine : une image est jetée, et c'est d'abord une image dont les rangées sont
//!    PRÉDITES couvertes (règle (2) appliquée avant toute analyse, voir [`choose_victim`]) : la
//!    plus ancienne image en file dont l'image précédente et l'image suivante sont gardées
//!    (en tenue 8, chaque rangée d'un état est vue par deux images consécutives, l'une suffit)
//!    est retirée de la file ([`RealtimeStats::evicted_predicted_covered`]) ; sinon l'image qui
//!    arrive est refusée ([`RealtimeStats::refused_queue_full`]). Deux images consécutives ne
//!    sont perdues que si aucun autre choix n'existe ([`RealtimeStats::lost_consecutive`]) ;
//! 2. quand la file d'entrée s'allonge (≥ [`RealtimeConfig::skip_covered_backlog`] images en
//!    attente), une observation dont toutes les rangées propres sont déjà couvertes par une
//!    image précédente du même état n'est pas démodulée (on perd la moyenne, pas les données :
//!    [`RealtimeStats::observations_skipped_covered`]) ;
//! 3. quand la file LDPC s'allonge (≥ [`RealtimeConfig::ldpc_cap_backlog`] états en attente),
//!    itérations plafonnées à [`RealtimeConfig::ldpc_capped_iterations`]
//!    ([`RealtimeStats::ldpc_capped_states`]) ; le décodeur n'a pas de seconde passe ;
//! 4. file d'étalonnage ou file LDPC pleine : l'état en attente le plus ancien est abandonné en
//!    entier ([`RealtimeStats::abandoned_before_calibration`],
//!    [`RealtimeStats::abandoned_before_ldpc`], événement [`RealtimeEvent::Abandoned`]).
//!
//! Avec [`RealtimeConfig::degrade`] = `false`, (2) à (4) sont coupés : une file pleine fait
//! attendre l'étage amont, et seule la règle (1) s'applique (équivalence stricte, tests).
//!
//! # États perdus sans abandon : états jamais vus
//!
//! Un état dont toutes les images ont été jetées par la règle (1) n'est jamais clos : aucun
//! abandon ne le signale. Le pipeline compte donc les TROUS de compteur entre états clos d'une
//! même époque ([`RealtimeStats::states_never_seen`], comme les « jamais décodés dans
//! l'intervalle » de `fast-decode` hors ligne ; un trou comblé plus tard est décompté). Un état
//! perdu avant le premier ou après le dernier état clos n'est pas visible.
//! [`RealtimeStats::states_lost`] = abandons (4) + jamais vus.
//!
//! # Session à types mêlés (ADR 0012, révision FF1-H § 4.7)
//!
//! Le pipeline reprend le front, l'assemblage et l'étage d'étalonnage du récepteur hors ligne :
//! il en hérite la table `T`, une géométrie et un décodeur par type (étalonnage par cellule),
//! sans optimisation nouvelle ; la charge LDPC varie d'un état à l'autre, les files bornées sont
//! inchangées ; chaque fil LDPC garde un codec plafonné par type. La politique de saut
//! ([`super::types::SkipPolicy`]) est activée par défaut ([`RealtimeConfig::default`]) : les
//! fils LDPC lui rendent chaque état décodé. Elle est sans effet en session à un type.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::decode::{LdpcWorker, PreparedState, StateDecoded};
use super::front::{Ff1Demodulated, Ff1FrameOutput, Ff1Front, FieldRegistry, TypeDropCause};
use super::receiver::{DecodeJob, Ff1Assembly, Ff1DecodeStage, Ff1ReceiverConfig, FrameReport};
use super::track::{TrackingOptions, TrackingStats};
use super::types::SkipPolicy;
use crate::front::FrameInput;
use crate::par::serial_scope;

/// Fils au plus par étage.
pub const MAX_THREADS: usize = 8;

/// N du recalage amorti proposé pour le temps réel (champ recalculé une image démodulée sur
/// N) : voir `research/reports/FF1_L8a_temps_reel.md` §3 et §12. Ramené de 4 à 2 après le REJEU de
/// la rafale réelle F-r3 (code 3, tenue 6) : N = 4 y perd 0,805 % des blocs (36 344 / 36 639)
/// quand N = 1 et N = 2 n'en perdent aucun. N = 1 reste possible.
pub const DEFAULT_REGISTER_EVERY: u32 = 2;

/// Réglages du pipeline.
#[derive(Clone, Copy, Debug)]
pub struct RealtimeConfig {
    /// Réglages du récepteur (front, étalonnage, assemblage, codes admis).
    pub receiver: Ff1ReceiverConfig,
    /// Fils de front (F).
    pub front_threads: usize,
    /// Fils LDPC (L).
    pub ldpc_threads: usize,
    /// Images en attente d'un fil de front au plus (D6 : file de 3 images).
    pub input_queue: usize,
    /// États clos en attente d'étalonnage au plus.
    pub calib_queue: usize,
    /// États étalonnés en attente du LDPC au plus.
    pub ldpc_queue: usize,
    /// Dégradation graduée (2) à (4) ; sinon une file pleine fait attendre l'étage amont.
    pub degrade: bool,
    /// Règle (2) : images en attente à partir desquelles les observations déjà couvertes ne
    /// sont plus démodulées.
    pub skip_covered_backlog: usize,
    /// Règle (3) : états en attente du LDPC à partir desquels les itérations sont plafonnées.
    pub ldpc_cap_backlog: usize,
    /// Règle (3) : plafond d'itérations.
    pub ldpc_capped_iterations: u32,
    /// Appelée au démarrage de chaque fil du pipeline, sur ce fil, avec son nom
    /// (`vq-ff1-front-K`, `vq-ff1-etalonnage`, `vq-ff1-ldpc-K`) : épinglage sur un cœur,
    /// priorité (banc sur l'appareil, application). `None` : rien.
    pub on_thread_start: Option<fn(&str)>,
    /// Lecture du cœur sur lequel tourne le fil appelant (instrumentation, lot L8b) : relevée
    /// au début et à la fin de la démodulation de chaque image ([`FrameEvent::cpu_start`],
    /// [`FrameEvent::cpu_end`]). `None` : non relevé.
    pub cpu_probe: Option<fn() -> Option<usize>>,
}

impl Default for RealtimeConfig {
    /// Réglages proposés : suivi des marqueurs activé, recalage amorti
    /// ([`DEFAULT_REGISTER_EVERY`]), politique de saut d'une session mêlée activée (révision
    /// FF1-H § 4.5), 2 fils de front, 1 d'étalonnage, 2 LDPC.
    fn default() -> Self {
        let mut receiver = Ff1ReceiverConfig::default();
        receiver.front.tracking = TrackingOptions::enabled();
        receiver.front.register_every = DEFAULT_REGISTER_EVERY;
        receiver.skip_policy = true;
        RealtimeConfig {
            receiver,
            front_threads: 2,
            ldpc_threads: 2,
            input_queue: 3,
            calib_queue: 4,
            ldpc_queue: 4,
            degrade: true,
            skip_covered_backlog: 2,
            ldpc_cap_backlog: 2,
            ldpc_capped_iterations: 20,
            on_thread_start: None,
            cpu_probe: None,
        }
    }
}

impl RealtimeConfig {
    fn validate(&self) -> Result<(), String> {
        let t = 1..=MAX_THREADS;
        if !t.contains(&self.front_threads) || !t.contains(&self.ldpc_threads) {
            return Err(format!(
                "fils de front ({}) et LDPC ({}) : 1 à {MAX_THREADS}",
                self.front_threads, self.ldpc_threads
            ));
        }
        if self.input_queue == 0 || self.calib_queue == 0 || self.ldpc_queue == 0 {
            return Err("files : au moins une place chacune".into());
        }
        if self.ldpc_capped_iterations == 0 {
            return Err("plafond d'itérations LDPC : au moins 1".into());
        }
        self.receiver.validate()?;
        Ok(())
    }
}

/// Image soumise : plan Y (luminance, un octet par pixel) avec son pas de ligne.
#[derive(Clone, Copy, Debug)]
pub struct FramePlane<'a> {
    /// Plan Y : `height` lignes de `width` octets, espacées de `row_stride` octets.
    pub luma: &'a [u8],
    /// Largeur (pixels).
    pub width: usize,
    /// Hauteur (pixels).
    pub height: usize,
    /// Pas de ligne (octets, ≥ `width` ; `rowStride` de Camera2).
    pub row_stride: usize,
    /// Rang de l'image (caméra).
    pub index: u64,
    /// Horodatage capteur (ns).
    pub ts: Option<i64>,
    /// Images perdues déclarées par la caméra avant celle-ci.
    pub dropped_before: u64,
}

/// Issue de [`Ff1Realtime::submit`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submit {
    /// Image copiée et mise en file.
    Accepted,
    /// File d'entrée pleine (règle (1) : l'image est refusée, l'appelant n'attend pas).
    RefusedQueueFull,
    /// Plan Y incohérent (dimensions, pas de ligne, longueur).
    RefusedInvalid,
    /// Pipeline arrêté.
    RefusedStopped,
}

/// Bilan d'une image traitée (dans l'ordre des images).
#[derive(Clone, Debug)]
pub struct FrameEvent {
    /// Bilan du front (observations transmises à l'assemblage : vide ici).
    pub frame: Ff1FrameOutput,
    /// Horodatage capteur de l'image.
    pub ts: Option<i64>,
    /// Compteurs de l'assemblage.
    pub report: FrameReport,
    /// Observations retenues : (compteur, cellules de données observées).
    pub observed: Vec<(u64, u64)>,
    /// Observations non démodulées par la règle (2).
    pub skipped_observations: usize,
    /// Attente dans la file d'entrée (ms).
    pub queue_wait_ms: f64,
    /// Traitement sur le fil de front jusqu'à la fin de la démodulation, attentes d'ordre
    /// comprises (ms) ; la finalisation (assemblage) suit, sur le fil qui dépose l'image
    /// attendue.
    pub front_ms: f64,
    /// Dont attentes d'ordre (relais entre fils de front, ms).
    pub order_wait_ms: f64,
    /// Fil de front qui a analysé et démodulé l'image (K de `vq-ff1-front-K`).
    pub front_thread: usize,
    /// Analyse (sous le verrou du front, attentes d'ordre exclues, ms).
    pub analysis_ms: f64,
    /// Démodulation (recalage, échantillonnage, égalisation, attente du champ d'une ancre
    /// comprise, ms).
    pub demod_ms: f64,
    /// Observations démodulées (après la règle (2)).
    pub demod_observations: usize,
    /// Cœur au début de la démodulation ([`RealtimeConfig::cpu_probe`]).
    pub cpu_start: Option<usize>,
    /// Cœur à la fin de la démodulation.
    pub cpu_end: Option<usize>,
    /// Attente du verrou du front à l'entrée de l'analyse (ms) : temps pendant lequel un autre
    /// fil tenait le verrou (analyse ou finalisation d'autres images) ; hors `front_ms`.
    pub lock_wait_ms: f64,
    /// Finalisation et assemblage de CETTE image, sur le fil qui l'a finalisée (ms) ; hors
    /// `front_ms`.
    pub finalize_ms: f64,
    /// Temps sans image finalisée ALORS QUE du travail attendait (ms) : de la plus tardive de
    /// la finalisation précédente et de l'arrivée d'une image dans un pipeline vide, jusqu'à la
    /// finalisation de celle-ci. Une pause, une caméra arrêtée ou redémarrée, une veille, une
    /// image évincée ou un retard du consommateur n'y entrent pas : seul un front qui ne
    /// finalise rien avec des images en attente (gel) le fait croître.
    pub work_gap_ms: f64,
}

/// Observation du front partagée avec l'appelant, sans verrou (atomiques) : suite d'images
/// FINALISÉES sans bandeau (décision de veille sur des images traitées, jamais à l'horloge),
/// réveil, et travail en attente (gel en cours). Peut survivre à un pipeline et servir au
/// suivant ([`Ff1Realtime::start_watched`]) : une pause ne remet pas la suite à zéro.
#[derive(Debug)]
pub struct FrontWatch {
    epoch: Instant,
    run: AtomicU64,
    banner_frames: AtomicU64,
    wake_index: AtomicU64,
    wake_run: AtomicU64,
    in_pipeline: AtomicU64,
    busy_since_ns: AtomicU64,
    last_finalize_ns: AtomicU64,
}

impl Default for FrontWatch {
    fn default() -> FrontWatch {
        FrontWatch {
            epoch: Instant::now(),
            run: AtomicU64::new(0),
            banner_frames: AtomicU64::new(0),
            wake_index: AtomicU64::new(u64::MAX),
            wake_run: AtomicU64::new(0),
            in_pipeline: AtomicU64::new(0),
            busy_since_ns: AtomicU64::new(0),
            last_finalize_ns: AtomicU64::new(0),
        }
    }
}

impl FrontWatch {
    /// Images finalisées consécutives sans bandeau (depuis la dernière à bandeau, ou depuis le
    /// début).
    pub fn frames_without_banner(&self) -> u64 {
        self.run.load(Ordering::Acquire)
    }

    /// Images finalisées avec bandeau.
    pub fn banner_frames(&self) -> u64 {
        self.banner_frames.load(Ordering::Acquire)
    }

    /// Dernier retour du bandeau : rang de l'image à bandeau qui a clos une suite d'images
    /// sans bandeau, et longueur de cette suite.
    pub fn last_return(&self) -> Option<(u64, u64)> {
        let i = self.wake_index.load(Ordering::Acquire);
        (i != u64::MAX).then(|| (i, self.wake_run.load(Ordering::Acquire)))
    }

    /// Gel en cours : temps sans image finalisée alors que des images acceptées attendent
    /// (`None` : pipeline vide).
    pub fn open_gap(&self) -> Option<Duration> {
        if self.in_pipeline.load(Ordering::Acquire) == 0 {
            return None;
        }
        let since = self
            .busy_since_ns
            .load(Ordering::Acquire)
            .max(self.last_finalize_ns.load(Ordering::Acquire));
        Some(Duration::from_nanos(self.now_ns().saturating_sub(since)))
    }

    /// Remise à zéro (source redémarrée par l'hôte) ; pipeline arrêté.
    pub fn reset(&self) {
        self.run.store(0, Ordering::Release);
        self.banner_frames.store(0, Ordering::Release);
        self.wake_index.store(u64::MAX, Ordering::Release);
        self.wake_run.store(0, Ordering::Release);
        self.in_pipeline.store(0, Ordering::Release);
    }

    fn now_ns(&self) -> u64 {
        u64::try_from(self.epoch.elapsed().as_nanos()).unwrap_or(u64::MAX)
    }

    fn ns_of(&self, t: Instant) -> u64 {
        u64::try_from(t.saturating_duration_since(self.epoch).as_nanos()).unwrap_or(u64::MAX)
    }

    /// Image finalisée (dans l'ordre) : suite sans bandeau, retour du bandeau.
    fn finalized(&self, index: u64, banner: bool) {
        if banner {
            let run = self.run.load(Ordering::Acquire);
            if run > 0 {
                // Rang et longueur publiés AVANT la remise à zéro de la suite : qui lit une
                // suite courte lit au moins ce retour-ci.
                self.wake_index.store(index, Ordering::Release);
                self.wake_run.store(run, Ordering::Release);
            }
            self.banner_frames.fetch_add(1, Ordering::AcqRel);
            self.run.store(0, Ordering::Release);
        } else {
            self.run.fetch_add(1, Ordering::AcqRel);
        }
    }

    /// Une image entre dans le pipeline (sous le verrou de la file).
    fn entered(&self, t: Instant) {
        if self.in_pipeline.fetch_add(1, Ordering::AcqRel) == 0 {
            self.busy_since_ns.store(self.ns_of(t), Ordering::Release);
        }
    }

    /// Une image sort du pipeline sans être finalisée (évincée).
    fn left(&self) {
        let mut n = self.in_pipeline.load(Ordering::Acquire);
        while n > 0 {
            match self.in_pipeline.compare_exchange_weak(
                n,
                n - 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => break,
                Err(x) => n = x,
            }
        }
    }

    /// Finalisation à l'instant `t` : temps sans finalisation avec du travail en attente
    /// (avant de sortir l'image du compte).
    fn work_gap(&self, t: Instant) -> Duration {
        let since = self
            .busy_since_ns
            .load(Ordering::Acquire)
            .max(self.last_finalize_ns.load(Ordering::Acquire));
        let now = self.ns_of(t);
        self.last_finalize_ns.store(now, Ordering::Release);
        self.left();
        Duration::from_nanos(now.saturating_sub(since))
    }
}

/// État décodé (dans l'ordre de clôture).
#[derive(Clone, Debug)]
pub struct StateEvent {
    /// État décodé (session, compte rendu, blocs).
    pub state: StateDecoded,
    /// Rang de l'image dont l'assemblage a clos l'état.
    pub closed_by_frame: u64,
    /// Horodatage capteur de cette image.
    pub closed_ts: Option<i64>,
    /// Itérations plafonnées (règle (3)).
    pub ldpc_capped: bool,
    /// Attente dans la file d'étalonnage (ms).
    pub calib_wait_ms: f64,
    /// Attente dans la file LDPC (ms).
    pub ldpc_wait_ms: f64,
    /// Retard total : soumission de l'image qui a clos l'état → sortie (ms).
    pub latency_ms: f64,
}

/// Cause d'abandon d'un état (règle (4)).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbandonCause {
    /// File d'étalonnage pleine.
    BeforeCalibration,
    /// File LDPC pleine.
    BeforeLdpc,
}

/// État abandonné en entier (règle (4)), à sa place dans l'ordre de clôture.
#[derive(Clone, Copy, Debug)]
pub struct AbandonEvent {
    /// Compteur de l'état.
    pub counter: u32,
    /// Époque.
    pub epoch: u32,
    /// Cause.
    pub cause: AbandonCause,
    /// Rang de l'image qui l'a clos.
    pub closed_by_frame: u64,
}

/// Événement de sortie.
#[derive(Clone, Debug)]
pub enum RealtimeEvent {
    /// Bilan d'une image.
    Frame(Box<FrameEvent>),
    /// État décodé.
    State(Box<StateEvent>),
    /// État abandonné.
    Abandoned(AbandonEvent),
}

/// Retards (ms) : percentiles sur les 2²⁰ premiers échantillons, maximum sur tous.
#[derive(Clone, Debug, Default)]
pub struct Latency {
    samples: Vec<f32>,
    /// Échantillons.
    pub n: u64,
    /// Somme (ms).
    pub sum: f64,
    /// Maximum (ms).
    pub max: f64,
}

impl Latency {
    fn add(&mut self, ms: f64) {
        if self.samples.len() < 1 << 20 {
            self.samples.push(ms as f32);
        }
        self.n += 1;
        self.sum += ms;
        self.max = self.max.max(ms);
    }

    /// Centile `q` ∈ [0, 1] (ms) ; 0 sans échantillon.
    pub fn quantile(&self, q: f64) -> f64 {
        if self.samples.is_empty() {
            return 0.0;
        }
        let mut v = self.samples.clone();
        v.sort_by(f32::total_cmp);
        f64::from(v[((v.len() - 1) as f64 * q.clamp(0.0, 1.0)).round() as usize])
    }

    /// Moyenne (ms).
    pub fn mean(&self) -> f64 {
        if self.n == 0 {
            0.0
        } else {
            self.sum / self.n as f64
        }
    }
}

/// Occupation d'une file (relevée à chaque entrée).
#[derive(Clone, Copy, Debug, Default)]
pub struct QueueStats {
    /// Occupation maximale.
    pub max: usize,
    /// Somme des occupations relevées.
    pub sum: u64,
    /// Relevés.
    pub n: u64,
}

impl QueueStats {
    fn sample(&mut self, len: usize) {
        self.max = self.max.max(len);
        self.sum += len as u64;
        self.n += 1;
    }

    /// Occupation moyenne.
    pub fn mean(&self) -> f64 {
        if self.n == 0 {
            0.0
        } else {
            self.sum as f64 / self.n as f64
        }
    }
}

/// Occupation d'un fil.
#[derive(Clone, Debug, Default)]
pub struct ThreadBusy {
    /// Nom du fil.
    pub name: String,
    /// Temps de calcul (s), attentes exclues.
    pub busy_s: f64,
}

/// Compteurs du pipeline (instantané).
#[derive(Clone, Debug, Default)]
pub struct RealtimeStats {
    /// Images soumises.
    pub submitted: u64,
    /// Acceptées (entrées en file ; celles retirées ensuite sont dans
    /// [`Self::evicted_predicted_covered`]).
    pub accepted: u64,
    /// Refusées à l'arrivée, file d'entrée pleine sans image prédite couverte en file (règle (1)).
    pub refused_queue_full: u64,
    /// Retirées de la file d'entrée pleine, rangées prédites couvertes par l'image précédente
    /// et l'image suivante, toutes deux gardées (règle (1) informée par la règle (2)).
    pub evicted_predicted_covered: u64,
    /// Images perdues (refusées ou retirées, ou déclarées perdues par la caméra) dont l'image
    /// précédente était déjà perdue : seules ces pertes peuvent faire perdre des rangées d'un
    /// état en tenue 8.
    pub lost_consecutive: u64,
    /// États jamais vus : trous de compteur entre états clos d'une même époque (états dont
    /// toutes les images ont été jetées ; aucun abandon ne les signale).
    pub states_never_seen: u64,
    /// Dont compteurs sautés pendant une absence de bandeau : entre deux images à bandeau
    /// séparées par au moins [`NO_BANNER_RUN`] images finalisées sans bandeau LISIBLE (écran
    /// hors du champ, ou bandeau illisible : flou de bougé…), sans image retenue par la veille
    /// entre elles.
    pub states_never_seen_no_banner: u64,
    /// Dont compteurs sautés pendant une veille : entre deux images à bandeau séparées par au
    /// moins une image retenue en amont ([`Ff1Realtime::note_withheld`]) ; le bandeau était
    /// peut-être visible, ces images n'ont pas été regardées.
    pub states_never_seen_standby: u64,
    /// Dont trous entre deux états vus sans absence ni veille (pertes du temps réel ou de
    /// l'image). Somme des trois = `states_never_seen`.
    pub states_never_seen_between: u64,
    /// Refusées, plan Y incohérent.
    pub refused_invalid: u64,
    /// Refusées, pipeline arrêté.
    pub refused_stopped: u64,
    /// Images traitées par le front.
    pub frames_processed: u64,
    /// Observations non démodulées, rangées déjà couvertes (règle (2)).
    pub observations_skipped_covered: u64,
    /// Images dont toutes les observations ont été sautées (règle (2)).
    pub frames_all_skipped: u64,
    /// États clos par l'assemblage.
    pub states_closed: u64,
    /// États décodés rendus.
    pub states_output: u64,
    /// États clos non décodables (aucun décodeur, observations incompatibles).
    pub states_undecodable: u64,
    /// États ouverts abandonnés par un changement d'époque (comme [`Ff1Receiver`](super::Ff1Receiver)).
    pub abandoned_epoch: u64,
    /// États abandonnés, file d'étalonnage pleine (règle (4)).
    pub abandoned_before_calibration: u64,
    /// États abandonnés, file LDPC pleine (règle (4)).
    pub abandoned_before_ldpc: u64,
    /// États décodés à itérations plafonnées (règle (3)).
    pub ldpc_capped_states: u64,
    /// États clos d'office (plus de `max_open_states` ouverts).
    pub forced_closes: u64,
    /// Session mêlée : états sautés par la politique de saut (une fois par image qui les montre).
    pub type_skipped: u64,
    /// Session mêlée : états écartés par le filtre de types (une fois par image).
    pub type_excluded: u64,
    /// Session mêlée : échantillons de règle d'états sans type ou contestés (table `T`).
    pub untyped_rows: u64,
    /// Observations refusées : état ouvert d'un autre type.
    pub mixed_type_observations: u64,
    /// File d'entrée.
    pub input_queue: QueueStats,
    /// File d'étalonnage.
    pub calib_queue: QueueStats,
    /// File LDPC.
    pub ldpc_queue: QueueStats,
    /// Copie du plan Y dans un tampon recyclé (fil appelant, ms).
    pub copy_ms: Latency,
    /// Attente dans la file d'entrée (ms).
    pub input_wait_ms: Latency,
    /// Traitement d'une image par un fil de front, attentes d'ordre comprises (ms).
    pub front_ms: Latency,
    /// Attentes d'ordre du front (ms).
    pub order_wait_ms: Latency,
    /// Attente dans la file d'étalonnage (ms).
    pub calib_wait_ms: Latency,
    /// Combinaison, étalonnage, π⁻¹ d'un état (ms).
    pub calib_ms: Latency,
    /// Attente dans la file LDPC (ms).
    pub ldpc_wait_ms: Latency,
    /// LDPC d'un état (ms).
    pub ldpc_ms: Latency,
    /// Soumission de l'image qui clôt un état → état rendu (ms).
    pub state_latency_ms: Latency,
    /// Occupation des fils (à l'arrêt).
    pub threads: Vec<ThreadBusy>,
    /// Suivi des marqueurs (à l'arrêt).
    pub tracking: TrackingStats,
    /// Durée depuis le démarrage (s).
    pub wall_s: f64,
    /// Un fil a paniqué (résultats incomplets).
    pub worker_panicked: bool,
}

impl RealtimeStats {
    /// États abandonnés en entier par la dégradation graduée (règle (4)).
    pub fn abandoned_degradation(&self) -> u64 {
        self.abandoned_before_calibration + self.abandoned_before_ldpc
    }

    /// États perdus par le temps réel : abandonnés en entier (règle (4)) ou jamais vus (toutes
    /// leurs images jetées par la règle (1)).
    pub fn states_lost(&self) -> u64 {
        self.abandoned_degradation() + self.states_never_seen
    }

    /// Images perdues faute de place dans la file d'entrée (refusées + retirées).
    pub fn frames_dropped_queue_full(&self) -> u64 {
        self.refused_queue_full + self.evicted_predicted_covered
    }
}

/// Image à jeter quand la file d'entrée est pleine (règle (1)).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Victim {
    /// Retirer l'image en file à cette position (0 : la plus ancienne).
    Queued(usize),
    /// Refuser l'image qui arrive.
    Newest,
}

/// Choix de la règle (1) quand la file d'entrée est pleine. `queued` : (rang caméra,
/// image précédente perdue) des images en file, de la plus ancienne à la plus récente ;
/// `newest` : de même pour l'image qui arrive.
///
/// Rend la plus ancienne image en file dont l'image précédente n'est pas perdue et dont
/// l'image suivante (en file, ou celle qui arrive) est présente et consécutive : ses rangées
/// sont prédites couvertes par ces deux voisines (en tenue 8, deux images par état, chaque
/// rangée d'un état est vue par deux images consécutives). À défaut, l'image qui arrive est
/// refusée. Ce choix ne retire jamais deux images consécutives.
pub fn choose_victim(queued: &[(u64, bool)], newest: (u64, bool)) -> Victim {
    for (k, &(idx, prev_lost)) in queued.iter().enumerate() {
        if prev_lost {
            continue;
        }
        let (next, next_prev_lost) = queued.get(k + 1).copied().unwrap_or(newest);
        if next == idx.wrapping_add(1) && !next_prev_lost {
            return Victim::Queued(k);
        }
    }
    Victim::Newest
}

/// États clos par époque : trous de compteur (états jamais vus).
#[derive(Default)]
struct SeenTracker {
    epoch: Option<u32>,
    max: u32,
    holes: BTreeSet<u32>,
}

impl SeenTracker {
    /// Écart au-delà duquel un compteur est tenu pour un recul (redémarrage), pas une avance.
    const SPAN: u32 = 1 << 20;
    /// Trous gardés pour être décomptés s'ils sont comblés plus tard.
    const HOLES_KEPT: u32 = 256;

    /// Un état (époque, compteur) a été clos : rend la variation du nombre d'états jamais vus.
    fn closed(&mut self, epoch: u32, counter: u32) -> i64 {
        if self.epoch != Some(epoch) {
            self.epoch = Some(epoch);
            self.max = counter;
            self.holes.clear();
            return 0;
        }
        let d = counter.wrapping_sub(self.max);
        if d == 0 {
            0
        } else if d < Self::SPAN {
            for k in 1..d.min(Self::HOLES_KEPT + 1) {
                self.holes.insert(self.max.wrapping_add(k));
            }
            self.max = counter;
            let max = self.max;
            self.holes
                .retain(|&h| max.wrapping_sub(h) <= Self::HOLES_KEPT);
            i64::from(d - 1)
        } else if self.holes.remove(&counter) {
            -1
        } else {
            0
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn wait<'a, T>(cv: &Condvar, g: MutexGuard<'a, T>) -> MutexGuard<'a, T> {
    cv.wait(g).unwrap_or_else(|e| e.into_inner())
}

fn ms_since(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

struct FrameBuf {
    data: Vec<u8>,
    width: usize,
    height: usize,
    index: u64,
    ts: Option<i64>,
    dropped_before: u64,
    /// Images retenues en amont (veille) depuis l'image acceptée précédente.
    withheld_before: u64,
    submitted: Instant,
    /// L'image précédente (rang − 1) est perdue : jetée par la règle (1), déclarée perdue par
    /// la caméra, ou absente (rang non consécutif).
    prev_lost: bool,
}

#[derive(Default)]
struct InputQ {
    q: VecDeque<FrameBuf>,
    free: Vec<Vec<u8>>,
    allocated: usize,
    reserved: usize,
    closed: bool,
    next_seq: u64,
    /// Rang de la dernière image soumise valide.
    last_index: Option<u64>,
    /// Rangs des dernières images jetées par la règle (1).
    lost: VecDeque<u64>,
    /// Images retenues en amont depuis la dernière image acceptée.
    withheld: u64,
}

impl InputQ {
    const LOST_KEPT: usize = 64;

    fn note_lost(&mut self, index: u64) {
        if self.lost.len() >= Self::LOST_KEPT {
            self.lost.pop_front();
        }
        self.lost.push_back(index);
    }
}

/// Lignes de cellules couvertes par état (règle (2)), avec le rang d'analyse de la dernière
/// image qui a couvert l'état : seule une couverture RÉCENTE compte. La position d'une
/// observation est le compteur d'état sans l'époque : quand le compteur repasse par les mêmes
/// valeurs (nouvelle époque, émetteur relancé, rejeu en boucle du banc), une couverture
/// ancienne désignerait un autre état ; sans cette borne, toutes les observations de l'état
/// « déjà couvert » étaient sautées et l'état n'était jamais clos (trouvé par le rejeu en boucle
/// de `vq_fast_bench realtime`).
struct Coverage {
    entries: VecDeque<(u64, u64, Vec<u64>)>,
}

impl Coverage {
    const KEPT: usize = 32;
    /// Écart maximal (rangs d'analyse) entre deux images d'un même état : un état est vu par
    /// deux images consécutives en tenue 8, une ou deux en tenue 6 ; 4 laisse de la marge pour
    /// un état prolongé, bien en deçà d'un tour de compteur.
    const RECENT: u64 = 4;

    fn covered(&self, pos: u64, rows: &[bool], seq: u64) -> bool {
        let Some((_, last, bits)) = self.entries.iter().find(|(p, _, _)| *p == pos) else {
            return false;
        };
        if seq.saturating_sub(*last) > Self::RECENT {
            return false;
        }
        rows.iter()
            .enumerate()
            .all(|(i, &c)| !c || bits.get(i / 64).is_some_and(|w| w >> (i % 64) & 1 == 1))
    }

    fn cover(&mut self, pos: u64, rows: &[bool], seq: u64) {
        let k = match self.entries.iter().position(|(p, _, _)| *p == pos) {
            Some(k) => k,
            None => {
                if self.entries.len() >= Self::KEPT {
                    self.entries.pop_front();
                }
                self.entries
                    .push_back((pos, seq, vec![0; rows.len().div_ceil(64)]));
                self.entries.len() - 1
            }
        };
        let e = &mut self.entries[k];
        // Couverture ancienne : autre état de même compteur, on repart de zéro.
        if seq.saturating_sub(e.1) > Self::RECENT {
            e.2.iter_mut().for_each(|w| *w = 0);
        }
        e.1 = seq;
        let bits = &mut e.2;
        if bits.len() < rows.len().div_ceil(64) {
            bits.resize(rows.len().div_ceil(64), 0);
        }
        for (i, &c) in rows.iter().enumerate() {
            if c {
                bits[i / 64] |= 1 << (i % 64);
            }
        }
    }
}

struct FrontSeq {
    front: Ff1Front,
    assembly: Ff1Assembly,
    next_analyze: u64,
    next_finalize: u64,
    /// Compteurs sautés à travers une absence de bandeau ou une veille.
    gaps: BannerGaps,
    pending: BTreeMap<u64, Pending>,
    next_job: u64,
    coverage: Coverage,
    seen: SeenTracker,
}

/// Compteurs sautés à travers une absence de bandeau ou une veille (images finalisées, dans
/// l'ordre).
#[derive(Default)]
struct BannerGaps {
    /// Images finalisées consécutives sans bandeau (en cours).
    no_banner_run: u32,
    /// Plus grand compteur de bandeau de la dernière image finalisée qui en portait un.
    last_banner_counter: Option<u32>,
    /// Images retenues en amont (veille) depuis la dernière image finalisée à bandeau.
    withheld_since_banner: u64,
    /// Intervalles fermés de compteurs sautés : absence de bandeau (`false`) ou veille (`true`)
    /// (64 derniers).
    absent: VecDeque<(u32, u32, bool)>,
}

impl BannerGaps {
    /// Image finalisée : compteurs de ses bandeaux, images retenues en amont juste avant elle.
    /// Une image peut montrer deux états : bornes prises au plus large (plus petit compteur de
    /// cette image, plus grand de la précédente ; compteurs proches, sans bouclage).
    fn note(&mut self, mut counters: impl Iterator<Item = u32>, withheld_before: u64) {
        self.withheld_since_banner = self.withheld_since_banner.saturating_add(withheld_before);
        let Some(first) = counters.next() else {
            self.no_banner_run = self.no_banner_run.saturating_add(1);
            return;
        };
        let (lo, hi) = counters.fold((first, first), |(a, b), c| (a.min(c), b.max(c)));
        let standby = self.withheld_since_banner > 0;
        if standby || self.no_banner_run >= NO_BANNER_RUN {
            if let Some(prev) = self.last_banner_counter {
                let d = lo.wrapping_sub(prev);
                if (2..SeenTracker::SPAN).contains(&d) {
                    if self.absent.len() == 64 {
                        self.absent.pop_front();
                    }
                    self.absent
                        .push_back((prev.wrapping_add(1), lo.wrapping_sub(1), standby));
                }
            }
        }
        self.no_banner_run = 0;
        self.withheld_since_banner = 0;
        self.last_banner_counter = Some(hi);
    }

    /// Compteurs de `[lo, hi]` sautés à travers une absence et à travers une veille.
    fn parts(&self, lo: u32, hi: u32) -> [i64; 2] {
        let mut parts = [0i64; 2];
        for &(a, b, standby) in &self.absent {
            // Intersection de [lo, hi] et [a, b] (compteurs proches : pas de bouclage ici).
            let (x, y) = (lo.max(a), hi.min(b));
            if x <= y {
                parts[usize::from(standby)] += i64::from(y - x + 1);
            }
        }
        parts
    }
}

impl FrontSeq {
    /// Image finalisée : tient la suite d'images sans bandeau et marque les compteurs sautés à
    /// travers une absence de bandeau ou une veille.
    fn note_banner(&mut self, frame: &Ff1FrameOutput, withheld_before: u64) {
        self.gaps.note(
            frame.headers.iter().flatten().map(|h| h.counter),
            withheld_before,
        );
    }

    /// [`Self::note_closed`] et les parts de la variation dues à une absence de bandeau et à
    /// une veille (trous dont les compteurs ont été sautés à travers l'une ou l'autre).
    fn note_closed_split(&mut self, job: &DecodeJob) -> (i64, i64, i64) {
        let before = (self.seen.epoch, self.seen.max);
        let d = self.note_closed(job);
        if d <= 0 {
            return (d, 0, 0);
        }
        let DecodeJob::Decode { epoch, .. } = job else {
            return (d, 0, 0);
        };
        if before.0 != Some(*epoch) {
            return (d, 0, 0);
        }
        let parts = self
            .gaps
            .parts(before.1.wrapping_add(1), self.seen.max.wrapping_sub(1));
        let standby = parts[1].min(d);
        (d, parts[0].min(d - standby), standby)
    }

    /// Note les états clos par `job` ; rend la variation du nombre d'états jamais vus.
    fn note_closed(&mut self, job: &DecodeJob) -> i64 {
        match job {
            DecodeJob::Decode { group, epoch, .. } => group
                .first()
                .map_or(0, |o| self.seen.closed(*epoch, o.state)),
            _ => 0,
        }
    }
}

fn add_never_seen(s: &mut RealtimeStats, delta: i64) {
    s.states_never_seen = s.states_never_seen.saturating_add_signed(delta);
}

/// Images finalisées consécutives sans bandeau qui font d'un trou de compteur une absence de
/// bandeau ([`RealtimeStats::states_never_seen_no_banner`]).
pub const NO_BANNER_RUN: u32 = 3;

/// Répartit une variation des états jamais vus (`absence`, `standby` : ses parts dues à une
/// absence de bandeau et à une veille) ; négative (un état tardif comble un trou déjà compté),
/// retirée d'abord des trous « entre deux états vus », puis de l'absence, puis de la veille. La
/// somme des trois catégories suit `states_never_seen`.
fn split_never_seen(s: &mut RealtimeStats, delta: i64, absence: i64, standby: i64) {
    if delta >= 0 {
        let v = standby.clamp(0, delta);
        let a = absence.clamp(0, delta - v);
        s.states_never_seen_standby += v as u64;
        s.states_never_seen_no_banner += a as u64;
        s.states_never_seen_between += (delta - v - a) as u64;
    } else {
        let mut d = delta.unsigned_abs();
        for c in [
            &mut s.states_never_seen_between,
            &mut s.states_never_seen_no_banner,
            &mut s.states_never_seen_standby,
        ] {
            let a = d.min(*c);
            *c -= a;
            d -= a;
        }
    }
}

#[derive(Clone, Copy)]
struct Meta {
    closed_by_frame: u64,
    closed_ts: Option<i64>,
    submitted: Instant,
    enqueued: Instant,
    calib_wait_ms: f64,
}

#[derive(Default)]
struct JobQ {
    q: VecDeque<(u64, DecodeJob, Meta)>,
    closed: bool,
}

#[derive(Default)]
struct LdpcQ {
    q: VecDeque<(u64, PreparedState, Meta)>,
    closed: bool,
}

struct Reorder {
    next: u64,
    pending: BTreeMap<u64, Option<RealtimeEvent>>,
    tx: Option<Sender<RealtimeEvent>>,
}

struct Shared {
    cfg: RealtimeConfig,
    input: Mutex<InputQ>,
    input_cv: Condvar,
    input_len: AtomicUsize,
    front: Mutex<FrontSeq>,
    front_cv: Condvar,
    calib: Mutex<JobQ>,
    calib_cv: Condvar,
    ldpc: Mutex<LdpcQ>,
    ldpc_cv: Condvar,
    reorder: Mutex<Reorder>,
    stats: Mutex<RealtimeStats>,
    failed: AtomicBool,
    start: Instant,
    /// Observation du front partagée avec l'appelant.
    watch: Arc<FrontWatch>,
    /// Registre des champs du recalage amorti (celui du front), fermé par [`Self::fail`].
    registry: Arc<FieldRegistry>,
    /// Politique de saut du front (session mêlée), à laquelle les fils LDPC rendent les états.
    skip: Option<Arc<Mutex<SkipPolicy>>>,
}

impl Shared {
    fn failed(&self) -> bool {
        self.failed.load(Ordering::SeqCst)
    }

    /// Un fil a paniqué : tout s'arrête (aucune attente sans fin, y compris celle d'un champ de
    /// recalage qu'une ancre en panique ne publiera jamais).
    fn fail(&self) {
        self.failed.store(true, Ordering::SeqCst);
        lock(&self.stats).worker_panicked = true;
        self.registry.close();
        lock(&self.input).closed = true;
        lock(&self.calib).closed = true;
        lock(&self.ldpc).closed = true;
        self.input_cv.notify_all();
        self.front_cv.notify_all();
        self.calib_cv.notify_all();
        self.ldpc_cv.notify_all();
    }

    /// Événement de rang `seq` dans l'ordre de clôture (`None` : rang sans sortie).
    fn emit(&self, seq: u64, ev: Option<RealtimeEvent>) {
        let mut r = lock(&self.reorder);
        r.pending.insert(seq, ev);
        loop {
            let next = r.next;
            let Some(e) = r.pending.remove(&next) else {
                break;
            };
            r.next += 1;
            if let (Some(ev), Some(tx)) = (e, r.tx.as_ref()) {
                // Consommateur parti : événement perdu, sans conséquence sur le pipeline.
                let _ = tx.send(ev);
            }
        }
    }

    fn abandoned(&self, seq: u64, job: &DecodeJob, meta: &Meta, cause: AbandonCause) {
        if let DecodeJob::Decode { group, epoch, .. } = job {
            let counter = group.first().map_or(0, |o| o.state);
            {
                let mut s = lock(&self.stats);
                match cause {
                    AbandonCause::BeforeCalibration => s.abandoned_before_calibration += 1,
                    AbandonCause::BeforeLdpc => s.abandoned_before_ldpc += 1,
                }
            }
            self.emit(
                seq,
                Some(RealtimeEvent::Abandoned(AbandonEvent {
                    counter,
                    epoch: *epoch,
                    cause,
                    closed_by_frame: meta.closed_by_frame,
                })),
            );
        } else {
            self.emit(seq, None);
        }
    }

    /// File d'étalonnage. `evict` : règle (4) si la file est pleine ; sinon attente de place.
    fn push_calib(&self, seq: u64, job: DecodeJob, meta: Meta, evict: bool) {
        let cap = self.cfg.calib_queue;
        let mut q = lock(&self.calib);
        if q.q.len() >= cap && evict && self.cfg.degrade {
            if let Some(k) =
                q.q.iter()
                    .position(|(_, j, _)| matches!(j, DecodeJob::Decode { .. }))
            {
                if let Some((s, j, m)) = q.q.remove(k) {
                    self.abandoned(s, &j, &m, AbandonCause::BeforeCalibration);
                }
            }
        }
        while q.q.len() >= cap && !q.closed && !self.failed() {
            q = wait(&self.calib_cv, q);
        }
        q.q.push_back((seq, job, meta));
        let len = q.q.len();
        drop(q);
        lock(&self.stats).calib_queue.sample(len);
        self.calib_cv.notify_all();
    }

    fn push_ldpc(&self, seq: u64, p: PreparedState, meta: Meta) {
        let cap = self.cfg.ldpc_queue;
        let mut q = lock(&self.ldpc);
        if q.q.len() >= cap && self.cfg.degrade {
            if let Some((s, old, m)) = q.q.pop_front() {
                let counter = old.session().counter;
                let epoch = old.report().epoch;
                lock(&self.stats).abandoned_before_ldpc += 1;
                self.emit(
                    s,
                    Some(RealtimeEvent::Abandoned(AbandonEvent {
                        counter,
                        epoch,
                        cause: AbandonCause::BeforeLdpc,
                        closed_by_frame: m.closed_by_frame,
                    })),
                );
            }
        }
        while q.q.len() >= cap && !q.closed && !self.failed() {
            q = wait(&self.ldpc_cv, q);
        }
        q.q.push_back((seq, p, meta));
        let len = q.q.len();
        drop(q);
        lock(&self.stats).ldpc_queue.sample(len);
        self.ldpc_cv.notify_all();
    }

    fn release_buffer(&self, data: Vec<u8>) {
        lock(&self.input).free.push(data);
    }
}

/// Pipeline temps réel (voir la documentation du module).
pub struct Ff1Realtime {
    shared: Arc<Shared>,
    fronts: Vec<JoinHandle<ThreadBusy>>,
    calib: Option<JoinHandle<ThreadBusy>>,
    ldpcs: Vec<JoinHandle<ThreadBusy>>,
    events: Option<Receiver<RealtimeEvent>>,
    finished: Option<RealtimeStats>,
}

fn spawn(
    name: String,
    sh: &Arc<Shared>,
    f: impl FnOnce(&Shared) + Send + 'static,
) -> Result<JoinHandle<ThreadBusy>, String> {
    let sh = Arc::clone(sh);
    let n = name.clone();
    std::thread::Builder::new()
        .name(name)
        .spawn(move || {
            let t = Instant::now();
            let r = catch_unwind(AssertUnwindSafe(|| {
                if let Some(hook) = sh.cfg.on_thread_start {
                    hook(&n);
                }
                serial_scope(|| f(&sh))
            }));
            if r.is_err() {
                sh.fail();
            }
            ThreadBusy {
                name: n,
                busy_s: t.elapsed().as_secs_f64(),
            }
        })
        .map_err(|e| format!("création du fil : {e}"))
}

impl Ff1Realtime {
    /// Démarre les fils (F front, 1 étalonnage, L LDPC).
    pub fn start(cfg: RealtimeConfig) -> Result<Ff1Realtime, String> {
        Self::start_watched(cfg, Arc::default())
    }

    /// Comme [`Self::start`], avec une observation du front fournie par l'appelant (gardée d'un
    /// pipeline au suivant : suite d'images sans bandeau, dernier retour du bandeau). Le
    /// pipeline précédent qui la partageait doit être arrêté.
    pub fn start_watched(
        cfg: RealtimeConfig,
        watch: Arc<FrontWatch>,
    ) -> Result<Ff1Realtime, String> {
        cfg.validate()?;
        watch.in_pipeline.store(0, Ordering::Release);
        let (tx, events) = mpsc::channel();
        let front = Ff1Front::from_config(&cfg.receiver);
        let registry = front.field_registry();
        let skip = front.skip_policy();
        let shared = Arc::new(Shared {
            cfg,
            input: Mutex::new(InputQ::default()),
            input_cv: Condvar::new(),
            input_len: AtomicUsize::new(0),
            front: Mutex::new(FrontSeq {
                front,
                assembly: Ff1Assembly::new(cfg.receiver),
                next_analyze: 0,
                next_finalize: 0,
                gaps: BannerGaps::default(),
                pending: BTreeMap::new(),
                next_job: 0,
                coverage: Coverage {
                    entries: VecDeque::new(),
                },
                seen: SeenTracker::default(),
            }),
            front_cv: Condvar::new(),
            calib: Mutex::new(JobQ::default()),
            calib_cv: Condvar::new(),
            ldpc: Mutex::new(LdpcQ::default()),
            ldpc_cv: Condvar::new(),
            reorder: Mutex::new(Reorder {
                next: 0,
                pending: BTreeMap::new(),
                tx: Some(tx.clone()),
            }),
            stats: Mutex::new(RealtimeStats::default()),
            failed: AtomicBool::new(false),
            start: Instant::now(),
            watch,
            registry,
            skip,
        });
        let mut rt = Ff1Realtime {
            shared: Arc::clone(&shared),
            fronts: Vec::new(),
            calib: None,
            ldpcs: Vec::new(),
            events: Some(events),
            finished: None,
        };
        for k in 0..cfg.front_threads {
            let tx = tx.clone();
            rt.fronts
                .push(spawn(format!("vq-ff1-front-{k}"), &shared, move |sh| {
                    front_worker(sh, &tx, k)
                })?);
        }
        drop(tx);
        rt.calib = Some(spawn("vq-ff1-etalonnage".into(), &shared, calib_worker)?);
        for k in 0..cfg.ldpc_threads {
            rt.ldpcs
                .push(spawn(format!("vq-ff1-ldpc-{k}"), &shared, ldpc_worker)?);
        }
        Ok(rt)
    }

    /// Réglages.
    pub fn config(&self) -> &RealtimeConfig {
        &self.shared.cfg
    }

    /// Observation du front (atomiques, sans verrou).
    pub fn watch(&self) -> &Arc<FrontWatch> {
        &self.shared.watch
    }

    /// Une image de la caméra est retenue en amont, jamais soumise (veille de l'appelant) :
    /// seulement compté, pour ranger les états qu'elle aurait pu montrer en
    /// [`RealtimeStats::states_never_seen_standby`]. Le décodage n'en dépend pas (le saut de
    /// rang de l'image suivante est traité comme avant).
    pub fn note_withheld(&self) {
        let mut g = lock(&self.shared.input);
        g.withheld = g.withheld.saturating_add(1);
    }

    /// Soumet une image : le plan Y est copié dans un tampon recyclé (aucune allocation en
    /// régime établi), puis mis en file ; n'attend JAMAIS le traitement (règle (1)).
    pub fn submit(&self, f: FramePlane<'_>) -> Submit {
        self.submit_strided(f, 1)
    }

    /// Comme [`Self::submit`], avec un pas de pixel : la luminance du pixel `x` de la ligne `y`
    /// est l'octet `y·row_stride + x·pixel_stride` de `f.luma` (pas 2 : luminance entrelacée
    /// d'une image YUYV, `Y0 U Y1 V`). Chaque pixel occupe `pixel_stride` octets : il faut
    /// `row_stride ≥ width·pixel_stride` et au moins `(height − 1)·row_stride +
    /// width·pixel_stride` octets. La luminance est extraite directement dans le tampon recyclé
    /// de la file, sans copie intermédiaire. Pas de pixel 1 : exactement [`Self::submit`].
    pub fn submit_strided(&self, f: FramePlane<'_>, pixel_stride: usize) -> Submit {
        let sh = &self.shared;
        lock(&sh.stats).submitted += 1;
        let line = f.width.checked_mul(pixel_stride);
        let need = f
            .height
            .checked_sub(1)
            .and_then(|h| h.checked_mul(f.row_stride))
            .zip(line)
            .and_then(|(n, l)| n.checked_add(l));
        let ok = f.width >= 2
            && f.height >= 2
            && pixel_stride >= 1
            && line.is_some_and(|l| f.row_stride >= l)
            && need.is_some_and(|n| f.luma.len() >= n);
        if !ok {
            lock(&sh.stats).refused_invalid += 1;
            return Submit::RefusedInvalid;
        }
        let (mut data, prev_lost, evicted) = {
            let mut g = lock(&sh.input);
            if g.closed {
                drop(g);
                lock(&sh.stats).refused_stopped += 1;
                return Submit::RefusedStopped;
            }
            let mut prev_lost = f.dropped_before > 0
                || g.last_index.is_some_and(|l| f.index != l.wrapping_add(1))
                || g.lost.contains(&f.index.wrapping_sub(1));
            g.last_index = Some(f.index);
            let pool = sh.cfg.input_queue + sh.cfg.front_threads;
            // Règle (1) : file pleine → retirer une image en file prédite couverte, sinon
            // refuser celle qui arrive (jamais d'attente).
            let mut evicted = None;
            let buf = if g.q.len() + g.reserved >= sh.cfg.input_queue {
                let queued: Vec<(u64, bool)> = g.q.iter().map(|b| (b.index, b.prev_lost)).collect();
                match choose_victim(&queued, (f.index, prev_lost)) {
                    Victim::Queued(k) => g.q.remove(k).map(|old| {
                        match g.q.get_mut(k) {
                            Some(next) => next.prev_lost = true,
                            None => prev_lost = true,
                        }
                        g.note_lost(old.index);
                        sh.watch.left();
                        evicted = Some(old.prev_lost);
                        old.data
                    }),
                    Victim::Newest => None,
                }
            } else if let Some(b) = g.free.pop() {
                Some(b)
            } else if g.allocated < pool {
                g.allocated += 1;
                Some(Vec::new())
            } else {
                None
            };
            let Some(buf) = buf else {
                g.note_lost(f.index);
                drop(g);
                let mut s = lock(&sh.stats);
                s.refused_queue_full += 1;
                s.lost_consecutive += u64::from(prev_lost);
                return Submit::RefusedQueueFull;
            };
            g.reserved += 1;
            (buf, prev_lost, evicted)
        };
        let t = Instant::now();
        let (w, h) = (f.width, f.height);
        data.resize(w * h, 0);
        if pixel_stride != 1 {
            // Luminance entrelacée : un octet sur `pixel_stride`, extrait ligne à ligne dans le
            // tampon de la file (bornes vérifiées plus haut : `need ≤ luma.len()`).
            for (y, dst) in data.chunks_exact_mut(w).enumerate() {
                let s = y * f.row_stride;
                let row = &f.luma[s..s + w * pixel_stride];
                for (d, &v) in dst.iter_mut().zip(row.iter().step_by(pixel_stride)) {
                    *d = v;
                }
            }
        } else if f.row_stride == w {
            data.copy_from_slice(&f.luma[..w * h]);
        } else {
            for (y, dst) in data.chunks_exact_mut(w).enumerate() {
                let s = y * f.row_stride;
                dst.copy_from_slice(&f.luma[s..s + w]);
            }
        }
        let copy_ms = ms_since(t);
        let mut g = lock(&sh.input);
        g.reserved -= 1;
        let submitted = Instant::now();
        let withheld_before = std::mem::take(&mut g.withheld);
        sh.watch.entered(submitted);
        g.q.push_back(FrameBuf {
            data,
            width: w,
            height: h,
            index: f.index,
            ts: f.ts,
            dropped_before: f.dropped_before,
            withheld_before,
            submitted,
            prev_lost,
        });
        let len = g.q.len();
        sh.input_len.store(len, Ordering::SeqCst);
        drop(g);
        sh.input_cv.notify_one();
        let mut s = lock(&sh.stats);
        s.accepted += 1;
        if let Some(old_prev_lost) = evicted {
            s.evicted_predicted_covered += 1;
            s.lost_consecutive += u64::from(old_prev_lost);
        }
        s.copy_ms.add(copy_ms);
        s.input_queue.sample(len);
        Submit::Accepted
    }

    /// Événement suivant s'il y en a un (sans attendre).
    pub fn try_recv(&self) -> Option<RealtimeEvent> {
        self.events.as_ref()?.try_recv().ok()
    }

    /// Événement suivant, en attendant au plus `d` ; `None` à l'échéance ou quand le pipeline
    /// arrêté n'a plus rien à rendre.
    pub fn recv_timeout(&self, d: Duration) -> Option<RealtimeEvent> {
        self.events.as_ref()?.recv_timeout(d).ok()
    }

    /// Reprend le canal des événements pour un fil consommateur (ingestion) ; ensuite
    /// [`Self::try_recv`] et [`Self::recv_timeout`] ne rendent plus rien. Le canal se ferme
    /// après le dernier événement de [`Self::finish`].
    pub fn take_events(&mut self) -> Option<Receiver<RealtimeEvent>> {
        self.events.take()
    }

    /// Instantané des compteurs.
    pub fn stats(&self) -> RealtimeStats {
        if let Some(s) = &self.finished {
            return s.clone();
        }
        let mut s = lock(&self.shared.stats).clone();
        s.wall_s = self.shared.start.elapsed().as_secs_f64();
        s
    }

    /// Arrêt propre : plus aucune image acceptée, files vidées, états ouverts clos et décodés
    /// (comme [`Ff1Receiver::flush`](super::Ff1Receiver::flush)), fils rejoints. Les événements restants se lisent ensuite
    /// par [`Self::try_recv`]. Rend les compteurs finaux.
    pub fn finish(&mut self) -> RealtimeStats {
        if let Some(s) = &self.finished {
            return s.clone();
        }
        let sh = Arc::clone(&self.shared);
        lock(&sh.input).closed = true;
        sh.input_cv.notify_all();
        let mut threads = Vec::new();
        for h in self.fronts.drain(..) {
            if let Ok(b) = h.join() {
                threads.push(b);
            }
        }
        // Fin de flux : clôture des états ouverts (sans abandon : attente de place).
        if !sh.failed() {
            let mut g = lock(&sh.front);
            let jobs = g.assembly.flush();
            let now = Instant::now();
            for job in jobs {
                let seq = g.next_job;
                g.next_job += 1;
                let (never_seen, absent, standby) = g.note_closed_split(&job);
                if matches!(job, DecodeJob::Decode { .. }) {
                    let mut s = lock(&sh.stats);
                    s.states_closed += 1;
                    add_never_seen(&mut s, never_seen);
                    split_never_seen(&mut s, never_seen, absent, standby);
                }
                let meta = Meta {
                    closed_by_frame: u64::MAX,
                    closed_ts: None,
                    submitted: now,
                    enqueued: now,
                    calib_wait_ms: 0.0,
                };
                sh.push_calib(seq, job, meta, false);
            }
            let tracking = g.front.tracking_stats();
            drop(g);
            lock(&sh.stats).tracking = tracking;
        }
        lock(&sh.calib).closed = true;
        sh.calib_cv.notify_all();
        if let Some(h) = self.calib.take() {
            if let Ok(b) = h.join() {
                threads.push(b);
            }
        }
        lock(&sh.ldpc).closed = true;
        sh.ldpc_cv.notify_all();
        for h in self.ldpcs.drain(..) {
            if let Ok(b) = h.join() {
                threads.push(b);
            }
        }
        // Plus aucun émetteur : le canal se ferme quand le consommateur a tout lu.
        lock(&sh.reorder).tx = None;
        let mut s = lock(&sh.stats).clone();
        s.wall_s = sh.start.elapsed().as_secs_f64();
        let busy = std::mem::take(&mut s.threads);
        s.threads = threads
            .into_iter()
            .map(|t| {
                let b = busy
                    .iter()
                    .find(|x| x.name == t.name)
                    .map_or(0.0, |x| x.busy_s);
                ThreadBusy {
                    name: t.name,
                    busy_s: b,
                }
            })
            .collect();
        self.finished = Some(s.clone());
        s
    }
}

impl Drop for Ff1Realtime {
    fn drop(&mut self) {
        if self.finished.is_none() {
            self.finish();
        }
    }
}

/// Ajoute `ms` de calcul au fil `name`.
fn add_busy(sh: &Shared, name: &str, s: f64) {
    let mut st = lock(&sh.stats);
    match st.threads.iter_mut().find(|t| t.name == name) {
        Some(t) => t.busy_s += s,
        None => st.threads.push(ThreadBusy {
            name: name.to_string(),
            busy_s: s,
        }),
    }
}

fn current_name() -> String {
    std::thread::current().name().unwrap_or("?").to_string()
}

fn front_worker(sh: &Shared, tx: &Sender<RealtimeEvent>, thread: usize) {
    let name = current_name();
    loop {
        let (seq, buf) = {
            let mut g = lock(&sh.input);
            loop {
                if sh.failed() {
                    return;
                }
                if let Some(b) = g.q.pop_front() {
                    let s = g.next_seq;
                    g.next_seq += 1;
                    sh.input_len.store(g.q.len(), Ordering::SeqCst);
                    break (s, b);
                }
                if g.closed {
                    return;
                }
                g = wait(&sh.input_cv, g);
            }
        };
        let t0 = Instant::now();
        let queue_wait_ms = buf.submitted.elapsed().as_secs_f64() * 1e3;
        let mut order_wait = 0.0f64;
        let input = FrameInput {
            index: buf.index,
            ts: buf.ts,
            dropped_before: buf.dropped_before,
            luma: &buf.data,
            width: buf.width,
            height: buf.height,
        };
        // Analyse, dans l'ordre des images.
        let tl = Instant::now();
        let mut g = lock(&sh.front);
        let lock_wait_ms = ms_since(tl);
        let tw = Instant::now();
        while g.next_analyze != seq {
            if sh.failed() {
                return;
            }
            g = wait(&sh.front_cv, g);
        }
        order_wait += ms_since(tw);
        let ta = Instant::now();
        let a = g.front.analyze_head(&input);
        let mut analysis_ms = ms_since(ta);
        if a.needs_previous() {
            let tw = Instant::now();
            while g.next_finalize != seq {
                if sh.failed() {
                    return;
                }
                g = wait(&sh.front_cv, g);
            }
            order_wait += ms_since(tw);
        }
        let ta = Instant::now();
        let mut plan = g.front.analyze_tail(a, &input);
        let mut skipped = 0usize;
        if sh.cfg.degrade && sh.input_len.load(Ordering::SeqCst) >= sh.cfg.skip_covered_backlog {
            let cov = &g.coverage;
            skipped = plan.drop_observations(|pos, rows| cov.covered(pos, rows, seq));
        }
        for (pos, rows) in plan.planned() {
            g.coverage.cover(pos, rows, seq);
        }
        let demod_observations = plan.planned().len();
        let all_skipped = skipped > 0 && demod_observations == 0;
        g.next_analyze += 1;
        analysis_ms += ms_since(ta);
        drop(g);
        sh.front_cv.notify_all();
        // Démodulation, en parallèle avec les autres fils de front.
        let probe = || sh.cfg.cpu_probe.and_then(|p| p());
        let cpu_start = probe();
        let td = Instant::now();
        let done = plan.demodulate(&input);
        let demod_ms = ms_since(td);
        let cpu_end = probe();
        let ts = buf.ts;
        let index = buf.index;
        let submitted = buf.submitted;
        let withheld_before = buf.withheld_before;
        sh.release_buffer(buf.data);
        // Finalisation et assemblage, dans l'ordre des images : l'image démodulée est déposée ;
        // le fil qui dépose l'image attendue finalise toutes les images consécutives prêtes
        // (aucun fil n'attend qu'un autre ait fini sa démodulation).
        let front_ms = ms_since(t0);
        let mut g = lock(&sh.front);
        g.pending.insert(
            seq,
            Pending {
                done,
                ts,
                index,
                submitted,
                withheld_before,
                skipped,
                all_skipped,
                queue_wait_ms,
                front_ms,
                order_wait_ms: order_wait,
                analysis_ms,
                demod_ms,
                demod_observations,
                cpu_start,
                cpu_end,
                thread,
                lock_wait_ms,
            },
        );
        let t_fin = Instant::now();
        let mut finished = Vec::new();
        let mut never_seen = 0i64;
        let mut seen_split: Vec<(i64, i64, i64)> = Vec::new();
        loop {
            let next = g.next_finalize;
            let Some(p) = g.pending.remove(&next) else {
                break;
            };
            let tf = Instant::now();
            let work_gap_ms = sh.watch.work_gap(tf).as_secs_f64() * 1e3;
            g.front.finalize(&p.done);
            let mut frame = p.done.out;
            g.note_banner(&frame, p.withheld_before);
            sh.watch
                .finalized(p.index, frame.headers.iter().flatten().next().is_some());
            let step = g.assembly.push_frame(&mut frame, p.ts);
            let now = Instant::now();
            let mut closed = 0u64;
            for job in step.jobs {
                let js = g.next_job;
                g.next_job += 1;
                let is_decode = matches!(job, DecodeJob::Decode { .. });
                closed += u64::from(is_decode);
                let (d, absent, standby) = g.note_closed_split(&job);
                never_seen += d;
                if is_decode {
                    seen_split.push((d, absent, standby));
                }
                let meta = Meta {
                    closed_by_frame: p.index,
                    closed_ts: p.ts,
                    submitted: p.submitted,
                    enqueued: now,
                    calib_wait_ms: 0.0,
                };
                sh.push_calib(js, job, meta, true);
            }
            g.next_finalize += 1;
            finished.push((
                FrameEvent {
                    frame,
                    ts: p.ts,
                    report: step.report,
                    observed: step.observed,
                    skipped_observations: p.skipped,
                    queue_wait_ms: p.queue_wait_ms,
                    front_ms: p.front_ms,
                    order_wait_ms: p.order_wait_ms,
                    front_thread: p.thread,
                    analysis_ms: p.analysis_ms,
                    demod_ms: p.demod_ms,
                    demod_observations: p.demod_observations,
                    cpu_start: p.cpu_start,
                    cpu_end: p.cpu_end,
                    lock_wait_ms: p.lock_wait_ms,
                    finalize_ms: ms_since(tf),
                    work_gap_ms,
                },
                closed,
                p.all_skipped,
            ));
        }
        {
            let mut s = lock(&sh.stats);
            add_never_seen(&mut s, never_seen);
            for (d, absence, standby) in seen_split {
                split_never_seen(&mut s, d, absence, standby);
            }
            for (e, closed, all_skipped) in &finished {
                s.frames_processed += 1;
                s.observations_skipped_covered += e.skipped_observations as u64;
                s.frames_all_skipped += u64::from(*all_skipped);
                s.states_closed += closed;
                s.abandoned_epoch += e.report.abandoned_states as u64;
                s.forced_closes += e.report.forced_closes as u64;
                s.mixed_type_observations += e.report.mixed_type_observations as u64;
                s.untyped_rows +=
                    u64::from(e.frame.untyped_rows) + u64::from(e.frame.contested_rows);
                for d in &e.frame.type_drops {
                    match d.cause {
                        TypeDropCause::Skipped => s.type_skipped += 1,
                        TypeDropCause::Excluded => s.type_excluded += 1,
                    }
                }
                s.input_wait_ms.add(e.queue_wait_ms);
                s.front_ms.add(e.front_ms);
                s.order_wait_ms.add(e.order_wait_ms);
            }
        }
        // Bilans envoyés SOUS le verrou du front : un autre fil ne peut pas finaliser (et
        // envoyer) une image suivante entre-temps, l'ordre des images est garanti (le canal
        // n'est pas borné : l'envoi n'attend jamais).
        for (e, _, _) in finished {
            let _ = tx.send(RealtimeEvent::Frame(Box::new(e)));
        }
        drop(g);
        sh.front_cv.notify_all();
        let fin_ms = ms_since(t_fin);
        add_busy(sh, &name, ((front_ms - order_wait).max(0.0) + fin_ms) / 1e3);
    }
}

/// Image démodulée en attente de finalisation (remise en ordre).
struct Pending {
    done: Ff1Demodulated,
    ts: Option<i64>,
    index: u64,
    submitted: Instant,
    withheld_before: u64,
    skipped: usize,
    all_skipped: bool,
    queue_wait_ms: f64,
    front_ms: f64,
    order_wait_ms: f64,
    analysis_ms: f64,
    demod_ms: f64,
    demod_observations: usize,
    cpu_start: Option<usize>,
    cpu_end: Option<usize>,
    thread: usize,
    lock_wait_ms: f64,
}

fn calib_worker(sh: &Shared) {
    let name = current_name();
    let mut stage = Ff1DecodeStage::from_config(&sh.cfg.receiver);
    loop {
        let (seq, job, meta) = {
            let mut q = lock(&sh.calib);
            loop {
                if sh.failed() {
                    return;
                }
                if let Some(x) = q.q.pop_front() {
                    break x;
                }
                if q.closed {
                    return;
                }
                q = wait(&sh.calib_cv, q);
            }
        };
        sh.calib_cv.notify_all();
        let calib_wait_ms = ms_since(meta.enqueued);
        let t = Instant::now();
        let prepared = stage.prepare(&job);
        let calib_ms = ms_since(t);
        match (&job, prepared) {
            (DecodeJob::NewDecoder(_), _) => sh.emit(seq, None),
            (DecodeJob::Decode { .. }, None) => {
                lock(&sh.stats).states_undecodable += 1;
                sh.emit(seq, None);
            }
            (DecodeJob::Decode { .. }, Some(p)) => {
                {
                    let mut s = lock(&sh.stats);
                    s.calib_wait_ms.add(calib_wait_ms);
                    s.calib_ms.add(calib_ms);
                }
                let meta = Meta {
                    enqueued: Instant::now(),
                    calib_wait_ms,
                    ..meta
                };
                sh.push_ldpc(seq, p, meta);
            }
        }
        add_busy(sh, &name, calib_ms / 1e3);
    }
}

fn ldpc_worker(sh: &Shared) {
    let name = current_name();
    let mut worker = LdpcWorker::new();
    loop {
        let (seq, prep, meta, backlog) = {
            let mut q = lock(&sh.ldpc);
            loop {
                if sh.failed() {
                    return;
                }
                if let Some((s, p, m)) = q.q.pop_front() {
                    let backlog = q.q.len();
                    break (s, p, m, backlog);
                }
                if q.closed {
                    return;
                }
                q = wait(&sh.ldpc_cv, q);
            }
        };
        sh.ldpc_cv.notify_all();
        let ldpc_wait_ms = ms_since(meta.enqueued);
        let capped = sh.cfg.degrade && backlog >= sh.cfg.ldpc_cap_backlog;
        let cap = capped.then_some(sh.cfg.ldpc_capped_iterations);
        let t = Instant::now();
        let state = prep.finish_with(&mut worker, cap);
        let ldpc_ms = ms_since(t);
        if let Some(p) = &sh.skip {
            p.lock()
                .unwrap_or_else(|e| e.into_inner())
                .report(&state.session, state.report.decoded > 0);
        }
        let latency_ms = ms_since(meta.submitted);
        {
            let mut s = lock(&sh.stats);
            s.states_output += 1;
            s.ldpc_capped_states += u64::from(capped);
            s.ldpc_wait_ms.add(ldpc_wait_ms);
            s.ldpc_ms.add(ldpc_ms);
            if meta.closed_by_frame != u64::MAX {
                s.state_latency_ms.add(latency_ms);
            }
        }
        sh.emit(
            seq,
            Some(RealtimeEvent::State(Box::new(StateEvent {
                state,
                closed_by_frame: meta.closed_by_frame,
                closed_ts: meta.closed_ts,
                ldpc_capped: capped,
                calib_wait_ms: meta.calib_wait_ms,
                ldpc_wait_ms,
                latency_ms,
            }))),
        );
        add_busy(sh, &name, ldpc_ms / 1e3);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn victim_is_never_next_to_another_loss() {
        // File [10, 11, 12], 13 arrive : 10 a ses deux voisines (9 gardée, 11 en file).
        let q = [(10, false), (11, false), (12, false)];
        assert_eq!(choose_victim(&q, (13, false)), Victim::Queued(0));
        // 10 retirée : 11 a perdu sa précédente, 12 est la suivante prédite couverte.
        let q = [(11, true), (12, false), (13, false)];
        assert_eq!(choose_victim(&q, (14, false)), Victim::Queued(1));
        // Dernière en file : sa suivante est l'image qui arrive, consécutive et gardée.
        let q = [(11, true), (12, true), (13, false)];
        assert_eq!(choose_victim(&q, (14, false)), Victim::Queued(2));
        // Image qui arrive non consécutive (perte caméra) : aucune voisine sûre en file.
        assert_eq!(choose_victim(&q, (16, true)), Victim::Newest);
        // File vide (places réservées par des copies en cours) : refus.
        assert_eq!(choose_victim(&[], (5, false)), Victim::Newest);
        // Simulation : front deux fois plus lent que la caméra, file de 3. Aucune perte
        // consécutive, une image sur deux gardée au plus.
        let mut queue: VecDeque<(u64, bool)> = VecDeque::new();
        let mut lost: Vec<u64> = Vec::new();
        for i in 0..200u64 {
            if i % 2 == 0 {
                queue.pop_front();
            }
            let mut prev_lost = lost.last() == Some(&i.wrapping_sub(1));
            if queue.len() >= 3 {
                let v: Vec<(u64, bool)> = queue.iter().copied().collect();
                match choose_victim(&v, (i, prev_lost)) {
                    Victim::Queued(k) => {
                        let (old, _) = queue.remove(k).unwrap();
                        match queue.get_mut(k) {
                            Some(n) => n.1 = true,
                            None => prev_lost = true,
                        }
                        lost.push(old);
                    }
                    Victim::Newest => {
                        lost.push(i);
                        continue;
                    }
                }
            }
            queue.push_back((i, prev_lost));
        }
        lost.sort_unstable();
        assert!(!lost.is_empty());
        for w in lost.windows(2) {
            assert!(w[1] > w[0] + 1, "pertes consécutives : {w:?}");
        }
    }

    #[test]
    fn coverage_only_counts_recent_frames() {
        let mut c = Coverage {
            entries: VecDeque::new(),
        };
        let rows = [true, false, true];
        c.cover(7, &rows, 10);
        assert!(c.covered(7, &rows, 11));
        assert!(c.covered(7, &[true, false, false], 14));
        assert!(!c.covered(7, &[true, true, false], 11));
        // Même compteur bien plus tard (autre époque, rejeu en boucle) : pas couvert.
        assert!(!c.covered(7, &rows, 40));
        c.cover(7, &[false, true, false], 40);
        assert!(!c.covered(7, &rows, 41), "couverture ancienne effacée");
        assert!(c.covered(7, &[false, true, false], 41));
    }

    #[test]
    fn never_seen_states_are_the_counter_holes_of_an_epoch() {
        let mut t = SeenTracker::default();
        assert_eq!(t.closed(1, 100), 0);
        assert_eq!(t.closed(1, 101), 0);
        assert_eq!(t.closed(1, 104), 2); // 102 et 103 jamais vus
        assert_eq!(t.closed(1, 103), -1); // 103 clos en retard : trou comblé
        assert_eq!(t.closed(1, 103), 0);
        assert_eq!(t.closed(1, 105), 0);
        // Passage du compteur par 2³² − 1 → 0.
        assert_eq!(t.closed(2, u32::MAX - 1), 0);
        assert_eq!(t.closed(2, 1), 2);
        // 0 clos en retard : trou comblé.
        assert_eq!(t.closed(2, 0), -1);
        // Recul (redémarrage de l'émetteur dans la même époque) : ni avance ni trou comblé.
        assert_eq!(t.closed(2, 1_000_000_000), 0);
    }

    #[test]
    fn never_seen_split_follows_the_total() {
        let mut s = RealtimeStats::default();
        for (d, a, v) in [
            (5i64, 3i64, 0i64),
            (2, 0, 0),
            (-1, 0, 0),
            (-2, 0, 0),
            (4, 9, 0),
            (6, 2, 3),
            (3, 0, 7),
            (-4, 0, 0),
        ] {
            add_never_seen(&mut s, d);
            split_never_seen(&mut s, d, a, v);
            assert_eq!(
                s.states_never_seen_no_banner
                    + s.states_never_seen_between
                    + s.states_never_seen_standby,
                s.states_never_seen
            );
        }
        // Veille d'abord (3, puis 3 : bornée par la variation) ; absence : 3 + 4 + 2 − 2 ; entre
        // deux états vus : 2 + 2 − 1 − 2 + 1 − 2 (la variation − 4 vide « entre » d'abord).
        assert_eq!(
            (
                s.states_never_seen_standby,
                s.states_never_seen_no_banner,
                s.states_never_seen_between
            ),
            (6, 7, 0)
        );
    }

    /// Lot 2, corrections (I1, M1) : un trou traversé par une image retenue (veille) est rangé
    /// « veille », jamais « entre deux états vus » ; trois images sans bandeau : « absence » ;
    /// bornes prises sur le plus grand compteur de l'image précédente et le plus petit de
    /// l'image courante.
    #[test]
    fn banner_gaps_tell_standby_from_absence() {
        let mut g = BannerGaps::default();
        let none = std::iter::empty::<u32>;
        g.note([10, 11].into_iter(), 0);
        // Veille : 9 images retenues, puis une image à bandeau (compteur 20).
        g.note([20].into_iter(), 9);
        // Une image sans bandeau, sans veille : trou de 21 à 24 « entre deux états vus ».
        g.note(none(), 0);
        g.note([25].into_iter(), 0);
        // Trois images sans bandeau : absence (26 à 29).
        for _ in 0..NO_BANNER_RUN {
            g.note(none(), 0);
        }
        g.note([30].into_iter(), 0);
        // Absence ET veille : la veille l'emporte (31 à 39).
        g.note(none(), 4);
        g.note(none(), 0);
        g.note(none(), 0);
        g.note([41, 40].into_iter(), 0);
        // Images retenues entre deux images à bandeau consécutives (réveil) : veille (42 à 44).
        g.note([45].into_iter(), 3);
        assert_eq!(
            g.absent.iter().copied().collect::<Vec<_>>(),
            vec![
                (12, 19, true),
                (26, 29, false),
                (31, 39, true),
                (42, 44, true)
            ]
        );
        assert_eq!(g.parts(12, 19), [0, 8]);
        assert_eq!(g.parts(21, 24), [0, 0]);
        assert_eq!(g.parts(15, 30), [4, 5]);
        assert_eq!(g.parts(0, 100), [4, 20]);
    }

    /// Lot 2, corrections (I3) : le temps sans finalisation ne compte que si du travail
    /// attendait ; une caméra arrêtée (pipeline vide) n'en est pas un, une image évincée non plus.
    #[test]
    fn work_gap_counts_only_time_with_work_waiting() {
        let w = FrontWatch::default();
        let t0 = w.epoch;
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        // Image entrée à 0, finalisée à 40 : 40 ms.
        w.entered(at(0));
        assert_eq!(w.work_gap(at(40)).as_millis(), 40);
        assert!(w.open_gap().is_none());
        // Caméra arrêtée 3 s : image suivante entrée à 3 040, finalisée à 3 070 : 30 ms.
        w.entered(at(3_040));
        assert_eq!(w.work_gap(at(3_070)).as_millis(), 30);
        // Deux images entrées, l'une évincée, l'autre finalisée 1,5 s après : gel de 1,5 s.
        w.entered(at(4_000));
        w.entered(at(4_010));
        w.left();
        assert!(w.open_gap().is_some());
        assert_eq!(w.work_gap(at(5_500)).as_millis(), 1_500);
        assert!(w.open_gap().is_none());
        // Suite sans bandeau, retour du bandeau.
        w.finalized(7, false);
        w.finalized(8, false);
        assert_eq!(w.frames_without_banner(), 2);
        w.finalized(9, true);
        assert_eq!(
            (
                w.frames_without_banner(),
                w.last_return(),
                w.banner_frames()
            ),
            (0, Some((9, 2)), 1)
        );
        w.finalized(10, true);
        assert_eq!(w.last_return(), Some((9, 2)));
    }
}
