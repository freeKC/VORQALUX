//! Instantané JSON de la session rapide (contrat de `nativeFastSnapshotJson`, ABI 2) et bilan de
//! `nativeFastFinalize`. Uniquement des grandeurs relevées ; inconnu = `null`, jamais 0 ni une
//! estimation. Les compteurs du pipeline (`pipeline.counters`, files, fils) sont relus au plus
//! une fois par seconde (`pipeline.stats_age_ms`) ; tout le reste est à jour à l'appel.

use serde::{Deserialize, Serialize};
use vq_fast::ff1::realtime::{QueueStats, RealtimeStats};
use vq_rx::ff1::Ff1IngestStats;
use vq_rx::multi::{FusionStats, ObservationMeta, SourceInfo};
use vq_rx::Counters;

use super::config::{Accept, PinMode};
use super::pinning::ThreadPin;
use super::stats::{LatencySummary, Rates};
use super::sysinfo::{CpuInfo, ProcStatus};

/// Compteurs du pipeline `Ff1Realtime` (copie réduite de `RealtimeStats`, sans ses vecteurs
/// d'échantillons).
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct PipelineCounters {
    /// Images soumises au pipeline.
    pub submitted: u64,
    /// Entrées en file (dont retirées ensuite : `evicted_predicted_covered`).
    pub accepted: u64,
    /// Refusées à l'arrivée, file d'entrée pleine (règle (1)).
    pub refused_queue_full: u64,
    /// Retirées de la file pleine, rangées prédites couvertes par leurs deux voisines (règle (1)).
    pub evicted_predicted_covered: u64,
    /// Images perdues dont l'image précédente était déjà perdue.
    pub lost_consecutive: u64,
    /// Refusées par le pipeline (plan incohérent).
    pub refused_invalid: u64,
    /// Refusées, pipeline arrêté.
    pub refused_stopped: u64,
    /// Traitées par le front.
    pub frames_processed: u64,
    /// Observations non démodulées, rangées déjà couvertes (règle (2)).
    pub observations_skipped_covered: u64,
    /// Images dont toutes les observations ont été sautées (règle (2)).
    pub frames_all_skipped: u64,
    /// États clos.
    pub states_closed: u64,
    /// États décodés rendus.
    pub states_output: u64,
    /// États clos non décodables.
    pub states_undecodable: u64,
    /// États abandonnés par un changement d'époque.
    pub abandoned_epoch: u64,
    /// États abandonnés, file d'étalonnage pleine (règle (4)).
    pub abandoned_before_calibration: u64,
    /// États abandonnés, file LDPC pleine (règle (4)).
    pub abandoned_before_ldpc: u64,
    /// États décodés à itérations plafonnées (règle (3)).
    pub ldpc_capped_states: u64,
    /// États clos d'office.
    pub forced_closes: u64,
    /// États jamais vus (trous de compteur).
    pub states_never_seen: u64,
    /// États perdus par le temps réel : abandons (4) + jamais vus.
    pub states_lost: u64,
    /// Dont compteurs sautés pendant une absence de bandeau LISIBLE (au moins 3 images
    /// finalisées consécutives sans bandeau lisible entre deux images à bandeau, aucune image
    /// retenue par la veille entre elles) : écran hors du champ, ou bandeau illisible (flou de
    /// bougé…).
    pub states_never_seen_no_banner: u64,
    /// Dont compteurs sautés pendant une veille : au moins une image retenue par la veille
    /// entre deux images à bandeau (le bandeau était peut-être visible, ces images n'ont pas été
    /// regardées).
    pub states_never_seen_standby: u64,
    /// Dont jamais vus entre deux états vus, sans absence ni veille (pertes du temps réel ou de
    /// l'image). Somme des trois = `states_never_seen`.
    pub states_never_seen_between: u64,
    /// Session mêlée : états sautés par la politique de saut par type (une fois par image).
    pub type_skipped: u64,
    /// Session mêlée : états écartés par le filtre de types (une fois par image).
    pub type_excluded: u64,
    /// Un fil du pipeline a paniqué.
    pub worker_panicked: bool,
    /// Durée depuis le démarrage du pipeline (s).
    pub wall_s: f64,
}

/// Occupation d'une file.
#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq)]
pub struct QueueInfo {
    /// Capacité.
    pub capacity: usize,
    /// Occupation maximale relevée.
    pub max: usize,
    /// Occupation moyenne relevée (à chaque entrée).
    pub mean: f64,
}

impl QueueInfo {
    fn of(capacity: usize, q: &QueueStats) -> QueueInfo {
        QueueInfo {
            capacity,
            max: q.max,
            mean: q.mean(),
        }
    }
}

/// Files des trois étages.
#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq)]
pub struct Queues {
    /// Entrée (images).
    pub input: QueueInfo,
    /// Étalonnage (états).
    pub calib: QueueInfo,
    /// LDPC (états).
    pub ldpc: QueueInfo,
}

/// Occupation d'un fil du pipeline.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct ThreadBusyInfo {
    /// Nom.
    pub name: String,
    /// Calcul cumulé (s), attentes exclues.
    pub busy_s: f64,
    /// Calcul ÷ durée du pipeline.
    pub busy_fraction: f64,
    /// Calcul ÷ durée sur la dernière seconde relevée (`null` avant deux relevés).
    pub busy_fraction_1s: Option<f64>,
}

/// Suivi des marqueurs.
#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq)]
pub struct TrackingInfo {
    /// Images suivies.
    pub tracked: u64,
    /// Détections complètes faute de verrouillage.
    pub full_not_locked: u64,
    /// Détections complètes de contrôle.
    pub full_control: u64,
    /// Replis : marqueur perdu.
    pub full_lost: u64,
    /// Replis : incohérence.
    pub full_incoherent: u64,
    /// Suivies à trois marqueurs.
    pub tracked_three: u64,
}

/// Copie réduite d'un relevé du pipeline.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PipelineReading {
    /// Compteurs.
    pub counters: PipelineCounters,
    /// Files.
    pub queues: Queues,
    /// Fils : (nom, calcul cumulé en s).
    pub threads: Vec<(String, f64)>,
    /// Suivi des marqueurs (rempli à l'arrêt seulement par `vq-fast`).
    pub tracking: TrackingInfo,
}

impl PipelineReading {
    /// Extrait d'un relevé `RealtimeStats` (capacités des files : `caps`).
    pub fn of(s: &RealtimeStats, caps: [usize; 3]) -> PipelineReading {
        PipelineReading {
            counters: PipelineCounters {
                submitted: s.submitted,
                accepted: s.accepted,
                refused_queue_full: s.refused_queue_full,
                evicted_predicted_covered: s.evicted_predicted_covered,
                lost_consecutive: s.lost_consecutive,
                refused_invalid: s.refused_invalid,
                refused_stopped: s.refused_stopped,
                frames_processed: s.frames_processed,
                observations_skipped_covered: s.observations_skipped_covered,
                frames_all_skipped: s.frames_all_skipped,
                states_closed: s.states_closed,
                states_output: s.states_output,
                states_undecodable: s.states_undecodable,
                abandoned_epoch: s.abandoned_epoch,
                abandoned_before_calibration: s.abandoned_before_calibration,
                abandoned_before_ldpc: s.abandoned_before_ldpc,
                ldpc_capped_states: s.ldpc_capped_states,
                forced_closes: s.forced_closes,
                states_never_seen: s.states_never_seen,
                states_lost: s.states_lost(),
                states_never_seen_no_banner: s.states_never_seen_no_banner,
                states_never_seen_standby: s.states_never_seen_standby,
                states_never_seen_between: s.states_never_seen_between,
                type_skipped: s.type_skipped,
                type_excluded: s.type_excluded,
                worker_panicked: s.worker_panicked,
                wall_s: s.wall_s,
            },
            queues: Queues {
                input: QueueInfo::of(caps[0], &s.input_queue),
                calib: QueueInfo::of(caps[1], &s.calib_queue),
                ldpc: QueueInfo::of(caps[2], &s.ldpc_queue),
            },
            threads: s
                .threads
                .iter()
                .map(|t| (t.name.clone(), t.busy_s))
                .collect(),
            tracking: TrackingInfo {
                tracked: s.tracking.tracked,
                full_not_locked: s.tracking.full_not_locked,
                full_control: s.tracking.full_control,
                full_lost: s.tracking.full_lost,
                full_incoherent: s.tracking.full_incoherent,
                tracked_three: s.tracking.tracked_three,
            },
        }
    }
}

/// Retards par étage (ms).
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct StageLatencies {
    /// Soumission complète sur le fil appelant (validation, verrou court, copie du plan Y).
    pub submit: LatencySummary,
    /// Attente dans la file d'entrée.
    pub input_wait: LatencySummary,
    /// Front d'une image (attentes d'ordre comprises).
    pub front: LatencySummary,
    /// Attentes d'ordre entre fils de front.
    pub front_order_wait: LatencySummary,
    /// Attente du verrou du front à l'entrée de l'analyse (hors `front`).
    pub front_lock_wait: LatencySummary,
    /// Finalisation et assemblage d'une image (hors `front`).
    pub finalize: LatencySummary,
    /// Analyse (marqueurs, bandeaux, règles) sous le verrou du front.
    pub analysis: LatencySummary,
    /// Démodulation (recalage, échantillonnage, égalisation).
    pub demod: LatencySummary,
    /// Attente dans la file d'étalonnage.
    pub calib_wait: LatencySummary,
    /// Étalonnage, π⁻¹ et débrouillage d'un état.
    pub calib: LatencySummary,
    /// Attente dans la file LDPC.
    pub ldpc_wait: LatencySummary,
    /// LDPC d'un état.
    pub ldpc: LatencySummary,
    /// Soumission de l'image qui clôt un état → état rendu.
    pub state_total: LatencySummary,
    /// Ingestion `vq-rx` d'un état (fil `vq-ff1-ingest`).
    pub ingest: LatencySummary,
}

/// Pipeline : réglages, compteurs, files, fils, retards.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct PipelineInfo {
    /// Pipeline en marche (ni en pause, ni finalisé, ni détruit).
    pub running: bool,
    /// Segments de pipeline démarrés : 1 + reprises après une pause (chaque reprise démarre un
    /// pipeline neuf ; les compteurs ci-dessous cumulent tous les segments, et le trou de
    /// compteur d'états dû à une pause n'est pas compté comme une perte).
    pub segments: u64,
    /// Fils : front, étalonnage, LDPC.
    pub threads_config: [usize; 3],
    /// Compteurs (relevé ≤ 1 s).
    pub counters: PipelineCounters,
    /// Temps réel tenu : aucun état perdu, aucun fil en panique.
    pub realtime_held: bool,
    /// Files.
    pub queues: Queues,
    /// Fils.
    pub threads: Vec<ThreadBusyInfo>,
    /// Somme des fractions d'occupation (« fils réellement occupés »).
    pub busy_threads: f64,
    /// Même somme sur la dernière seconde relevée.
    pub busy_threads_1s: Option<f64>,
    /// Suivi des marqueurs.
    pub tracking: TrackingInfo,
    /// Âge du relevé des compteurs (ms) ; `null` avant le premier.
    pub stats_age_ms: Option<u64>,
    /// Durée du dernier relevé (copie des compteurs de `vq-fast`, ms) : temps pendant lequel le
    /// fil caméra a pu attendre le verrou du pipeline.
    pub stats_refresh_ms: Option<f64>,
    /// Plus longue durée de relevé depuis la création (ms).
    pub stats_refresh_ms_max: Option<f64>,
    /// Période courante du relevé (ms) : au moins 1 s, et au moins 500 fois la durée du dernier
    /// relevé (le relevé n'occupe jamais plus de 0,2 % du temps), au plus 30 s.
    pub stats_period_ms: u64,
    /// Retards par étage.
    pub latency_ms: StageLatencies,
}

/// Images côté appelant (fil caméra) et côté front.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct FramesInfo {
    /// Appels de soumission.
    pub submitted: u64,
    /// Acceptées par le pipeline.
    pub accepted: u64,
    /// Refusées : file d'entrée pleine (règle (1)).
    pub refused_queue_full: u64,
    /// Refusées : dimensions, pas de ligne ou pas de pixel invalides.
    pub refused_invalid: u64,
    /// Refusées : tampon trop court.
    pub refused_buffer_too_small: u64,
    /// Refusées : réception en pause.
    pub refused_paused: u64,
    /// Refusées : session arrêtée (finalisée ou détruite).
    pub refused_closed: u64,
    /// Refusées : source inconnue (jamais déclarée) ou arrêtée (multi-sources).
    pub refused_unknown_source: u64,
    /// Ignorées sans copie : source en veille (`standby_after_frames` images traitées sans
    /// bandeau).
    pub skipped_standby: u64,
    /// Erreurs internes rattrapées.
    pub internal_errors: u64,
    /// Images perdues déclarées par l'appelant ou déduites des numéros d'image.
    pub camera_dropped: u64,
    /// Traitées par le front (événements reçus).
    pub processed: u64,
    /// Verrouillées.
    pub locked: u64,
    /// Avec au moins un bandeau lu.
    pub with_banner: u64,
    /// Dernière largeur, hauteur soumises.
    pub last_width: Option<u32>,
    /// Hauteur.
    pub last_height: Option<u32>,
    /// Dernier horodatage capteur soumis (ns).
    pub last_timestamp_ns: Option<i64>,
    /// Dernière erreur de soumission (texte court).
    pub last_error: Option<String>,
}

/// États (événements reçus par le fil d'ingestion).
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct StatesInfo {
    /// États décodés ingérés.
    pub decoded: u64,
    /// États en mode mire.
    pub mire: u64,
    /// Abandonnés, file d'étalonnage pleine (événements).
    pub abandoned_before_calibration: u64,
    /// Abandonnés, file LDPC pleine (événements).
    pub abandoned_before_ldpc: u64,
    /// Décodés à itérations plafonnées.
    pub ldpc_capped: u64,
}

/// Blocs des états décodés.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct BlocksInfo {
    /// Affichés (blocs des états décodés).
    pub shown: u64,
    /// Décodés.
    pub decoded: u64,
    /// Perdus : décodeur non convergé.
    pub lost_not_converged: u64,
    /// Perdus : CRC faux.
    pub lost_crc: u64,
    /// Perdus : effacés (trop peu de cellules observées).
    pub lost_erased: u64,
    /// En-têtes de bloc rejetés.
    pub rejected_header: u64,
    /// Blocs par état (le plus grand vu).
    pub per_state: u64,
    /// Pertes dans les seuls états décodés : 1 − décodés ÷ affichés.
    pub loss_decoded_states: Option<f64>,
    /// Pertes avec les états perdus et non décodables : 1 − décodés ÷ (affichés + (perdus +
    /// non décodables) × blocs par état).
    pub loss_with_lost_states: Option<f64>,
}

/// Manifeste (session active ou en attente).
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct ManifestView {
    /// Identifiant (64 hex).
    pub manifest_id: String,
    /// Étiquette (16 hex).
    pub tag: String,
    /// Nom assaini.
    pub safe_name: String,
    /// Taille.
    pub file_size: u64,
    /// Chunks.
    pub chunk_count: u32,
    /// SHA-256 annoncé.
    pub file_sha256: String,
    /// Session persistée existante.
    pub resumable: bool,
}

/// Progression du fichier de la session active.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct ProgressInfo {
    /// Octets prouvés (Merkle).
    pub verified_bytes: u64,
    /// Taille.
    pub file_size: u64,
    /// Fraction prouvée.
    pub fraction: f64,
    /// Chunks.
    pub chunk_count: u32,
    /// Manquants.
    pub missing: u32,
    /// Partiels.
    pub partial: u32,
    /// En décodage.
    pub decoding: u32,
    /// Vérifiés.
    pub verified: u32,
    /// En quarantaine.
    pub quarantined: u32,
    /// Symboles à réunir pour tout le fichier : K par chunk, moins le bourrage connu du dernier (ABI
    /// 2.5, `vq_rx::Progress` ; ADR 0022).
    pub symbols_needed: u64,
    /// Symboles utiles détenus : Σ min(symboles complets du chunk, besoin du chunk), reprise depuis le
    /// magasin comprise (ABI 2.5) ; égal à `symbols_needed` quand tout est vérifié, mais l'égalité ne
    /// veut pas dire fichier reçu.
    pub symbols_useful: u64,
}

/// Débits utiles.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct ThroughputInfo {
    /// Fenêtre glissante (ms visés : 5 000).
    pub window_ms: u64,
    /// Débits sur la fenêtre.
    pub window: Rates,
    /// Octets prouvés pendant ce handle pour la session active (hors reprise).
    pub optical_verified_bytes: Option<u64>,
    /// Octets déjà prouvés au rattachement (reprise depuis le disque).
    pub resumed_verified_bytes: Option<u64>,
    /// Débit moyen : octets prouvés pendant ce handle ÷ temps actif depuis le rattachement
    /// (jusqu'à la complétion si elle a eu lieu).
    pub verified_bytes_per_s_avg: Option<f64>,
    /// Secondes d'horloge capteur de la première image portant le bandeau du fichier à l'image
    /// qui a clos le dernier état ingéré avant la complétion (définition de `fast-decode`).
    pub seconds_useful_to_complete: Option<f64>,
    /// Débit UTILE de fichier (Kio/s, horloge capteur) : taille ÷ secondes ci-dessus.
    pub useful_kio_s_sensor: Option<f64>,
    /// UNION des sources : secondes calendaires de session (horloge de l'ingestion), depuis le
    /// rattachement de la session active, où AU MOINS UNE source a ingéré une image avec
    /// bandeau. Une seconde vue par une seule source compte entière : ce n'est PAS un temps de
    /// visée comparable d'une configuration à l'autre (plus de sources, plus de secondes) ;
    /// aucun débit n'en est tiré. Temps visé par source : `sources[].aimed_s`.
    pub aimed_s_union: Option<u64>,
}

/// Fichier final.
#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
pub struct FinalFileInfo {
    /// Chemin.
    pub path: String,
    /// Taille.
    pub size: u64,
    /// SHA-256 calculé par `vq-rx` sur la totalité du fichier (égal au manifeste).
    pub sha256: String,
    /// Nom assaini.
    pub safe_name: String,
    /// Identifiant du manifeste.
    pub manifest_id: String,
    /// SHA-256 annoncé par le manifeste.
    pub manifest_sha256: String,
    /// SHA-256 relu sur disque par `nativeFastFinalize` (`null` avant).
    pub sha256_reread: Option<String>,
}

/// Événement de fin ou de session (au plus 32 gardés).
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct FastEvent {
    /// `manifest_confirmed`, `manifest_refused`, `session_attached`, `complete`, `final_file`,
    /// `final_error`, `pipeline_panic`, `ingest_error`, `finished`.
    pub kind: String,
    /// Instant (ms de session).
    pub t_ms: u64,
    /// Détail (identifiant, SHA-256, message).
    pub detail: Option<String>,
}

/// Manifeste écarté (mode `first` : filtres, autre session déjà retenue, refus).
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ForeignManifest {
    /// Identifiant.
    pub manifest_id: String,
    /// Étiquette.
    pub tag: String,
    /// SHA-256 annoncé.
    pub file_sha256: String,
    /// Taille.
    pub file_size: u64,
    /// Pourquoi.
    pub reason: String,
}

/// Images démodulées par cœur (sonde `sched_getcpu`).
#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq)]
pub struct CoreFrames {
    /// Cœur.
    pub core: usize,
    /// Images dont la démodulation a commencé sur ce cœur.
    pub frames: u64,
}

/// Processeur : sonde, épinglage, topologie, fréquences.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct CpuSection {
    /// Sonde du cœur branchée (et prise en charge par la plateforme).
    pub probe: bool,
    /// Images par cœur de début de démodulation.
    pub frames_by_core: Vec<CoreFrames>,
    /// Images dont le cœur de fin diffère du cœur de début (migration).
    pub frames_core_changed: u64,
    /// Images démodulées sans cœur relevé.
    pub frames_without_core: u64,
    /// Épinglage demandé (cœurs par étage, mode) ; `null` : aucun.
    pub pin_plan: Option<super::pinning::PinPlan>,
    /// Bilan de l'épinglage, fil par fil (vide sans épinglage).
    pub pinning: Vec<ThreadPin>,
    /// Cœurs (lus une fois ; vide si illisible).
    pub topology: Vec<CpuInfo>,
    /// Fréquence courante de chaque cœur de `topology` (kHz, relevé ≤ 1 s).
    pub cur_khz: Vec<Option<u64>>,
}

/// Processus.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct ProcessInfo {
    /// Mémoire et fils (`/proc/self/status`, relevé ≤ 1 s).
    #[serde(flatten)]
    pub status: ProcStatus,
    /// Temps CPU cumulé du processus (ns).
    pub cpu_time_ns: Option<u64>,
    /// Cœurs équivalents consommés par le processus sur la dernière seconde relevée.
    pub cpu_cores_1s: Option<f64>,
    /// Cœurs équivalents consommés depuis la création de la session.
    pub cpu_cores_avg: Option<f64>,
}

/// État de l'appareil transmis par l'application (`nativeFastSetDeviceState`).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct DeviceState {
    /// `PowerManager.currentThermalStatus` (0..6).
    pub thermal_status: Option<i32>,
    /// `PowerManager.getThermalHeadroom(…)` (1,0 = seuil de bridage sévère).
    pub thermal_headroom: Option<f64>,
    /// `BatteryManager.BATTERY_PROPERTY_CURRENT_NOW` (µA, signe propre à l'appareil).
    pub battery_current_ua: Option<i64>,
    /// Tension de la batterie (mV, `EXTRA_VOLTAGE`).
    pub battery_voltage_mv: Option<i64>,
    /// Température de la batterie (dixièmes de °C, `EXTRA_TEMPERATURE`).
    pub battery_temperature_dc: Option<i64>,
    /// Niveau de charge (%).
    pub battery_level_pct: Option<i64>,
    /// `BatteryManager.isCharging()` : vrai seulement si la batterie se charge réellement (faux
    /// sur un téléphone branché dont la charge est suspendue) ; NE dit PAS si un câble est
    /// branché : voir [`Self::plugged`].
    pub charging: Option<bool>,
    /// Source branchée (`EXTRA_PLUGGED`) : 0 aucune, 1 secteur, 2 USB, 4 sans fil, 8 station.
    /// Branché (≠ 0), le courant de batterie ne mesure pas la consommation du téléphone.
    pub plugged: Option<i32>,
}

/// Appareil.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct DeviceInfo {
    /// Dernier état transmis.
    #[serde(flatten)]
    pub state: DeviceState,
    /// Nom du statut thermique (`none` … `shutdown`).
    pub thermal_status_name: Option<String>,
    /// Âge du dernier état transmis (ms) ; `null` : jamais transmis.
    pub age_ms: Option<u64>,
}

/// Stockage.
#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq)]
pub struct StorageInfo {
    /// Octets temporaires sur disque.
    pub temp_disk_bytes: u64,
    /// Plafond.
    pub temp_disk_cap: u64,
    /// Symboles dans le tampon avant manifeste.
    pub prebuffer_symbols: u64,
}

/// Empreintes du décodage (`fingerprint`), mêmes définitions que `vq_fast_bench stages`.
#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
pub struct FingerprintInfo {
    /// États décodés pris en compte.
    pub states: u64,
    /// Blocs affichés.
    pub blocks_shown: u64,
    /// Blocs décodés.
    pub blocks_decoded: u64,
    /// `empreinte_decodage` : (compteur, époque, blocs, décodés, pertes par cause) puis (rang,
    /// charge) de chaque bloc, sans les itérations.
    pub decode_sha256: String,
    /// `empreinte_blocs` : (compteur, époque, rang, itérations, charge) de chaque bloc.
    pub blocks_sha256: String,
    /// `empreinte_etats` : lignes « compteur,époque,blocs,décodés,non convergents,CRC faux,
    /// effacés,en-tête rejeté,itérations moyennes,itérations max ».
    pub states_sha256: String,
}

/// Trace JSONL.
#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
pub struct TraceInfo {
    /// Trace en cours.
    pub active: bool,
    /// Lignes écrites par la trace en cours (ou la dernière).
    pub lines: u64,
    /// Identifiant de la trace en cours.
    pub run_id: Option<String>,
}

/// Temps (ms de session).
#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
pub struct TimeInfo {
    /// Depuis la création du handle.
    pub since_create_ms: u64,
    /// Temps actif : depuis la première image soumise, pauses exclues.
    pub active_ms: u64,
    /// Première image soumise.
    pub first_frame_ms: Option<u64>,
    /// Rattachement de la session active.
    pub attach_ms: Option<u64>,
    /// Tous les chunks prouvés.
    pub complete_ms: Option<u64>,
}

/// Réglages effectifs (instantané complet et ligne `start` de la trace).
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct ConfigView {
    pub front_threads: usize,
    pub calib_threads: usize,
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
    pub pin_mode: Option<PinMode>,
    pub cpu_probe: bool,
    pub accept: Option<Accept>,
    pub expect_sha256: Option<String>,
    pub tag: Option<String>,
    pub decode_threads: usize,
    pub auto_finalize: bool,
    pub fingerprint: bool,
    /// Égaliseur à voisinage (EXPÉRIMENTAL, lot L8c).
    pub neighbor_eq: bool,
    pub max_file_size_bytes: u64,
    pub disk_budget_bytes: Option<u64>,
    /// Multi-sources (EXPÉRIMENTAL) : fils de pipeline au plus, toutes sources confondues
    /// (budget effectif : valeur donnée, sinon max(16, fils de la source 0)).
    pub max_pipeline_threads: usize,
    /// Multi-sources : fenêtre de la table des symboles récents du collecteur.
    pub fusion_symbol_window: usize,
    /// Multi-sources : fenêtre de la table des états récents du collecteur.
    pub fusion_state_window: usize,
    /// Veille des sources sans bandeau : images traitées consécutives sans bandeau avant la
    /// veille (0 = jamais).
    pub standby_after_frames: u64,
    /// Veille : une image analysée sur N.
    pub standby_every: u32,
    /// Sources exemptes de veille d'après la configuration (une déclaration peut changer la
    /// sienne : voir `sources[].standby.exempt`).
    pub standby_exempt: Vec<u32>,
    /// Veille aussi avec une seule source.
    pub standby_single_source: bool,
    /// Pureté minimale des règles latérales du front FF1, valeur effective (REC-H-01, ABI 2.3 ;
    /// 0.70 par défaut depuis l'ABI 2.4, 0.95 avant), commune à toutes les sources de la session.
    pub ruler_purity: f32,
}

/// Veille d'une source sans bandeau.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct StandbyInfo {
    /// Veille possible pour cette session (plusieurs sources en marche, ou option).
    pub enabled: bool,
    /// Source exempte de veille (déclarée, ou implicitement : aucune source en marche
    /// exempte, et c'est la première déclarée de celles en marche).
    pub exempt: bool,
    /// Exemption implicite.
    pub exempt_implicit: bool,
    /// En veille maintenant.
    pub active: bool,
    /// Entrées en veille.
    pub entries: u64,
    /// Images ignorées sans copie pendant la veille.
    pub frames_skipped: u64,
    /// Temps passé en veille (ms, veille en cours comprise).
    pub standby_ms: u64,
    /// Images TRAITÉES consécutives sans bandeau en ce moment (la veille commence à
    /// `standby_after_frames`).
    pub frames_without_banner: u64,
    /// Réveils : sorties de veille parce qu'une image analysée portait de nouveau un bandeau.
    pub wakeups: u64,
    /// Coût des réveils : images ignorées après l'image analysée qui a vu revenir le bandeau,
    /// jusqu'à la sortie de veille (cumul) ; le bandeau a pu revenir plus tôt, sur une image
    /// ignorée, ce coût-là n'est pas mesurable.
    pub wake_frames_skipped: u64,
    /// Plus grand coût d'un réveil.
    pub wake_frames_skipped_max: u64,
    /// Âge du dernier bandeau ingéré (ms, horloge de l'ingestion ; information seulement) ;
    /// `null` : aucun depuis le début du segment.
    pub last_banner_age_ms: Option<u64>,
}

/// Gels d'une source, mesurés à son front : intervalles d'au moins une seconde sans image
/// finalisée alors que du travail attendait (depuis la plus tardive de la finalisation
/// précédente et de l'arrivée d'une image dans un pipeline vide). Une pause, une caméra arrêtée
/// ou redémarrée, une veille, des images évincées, un retard de l'ingestion n'en sont pas.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct StallInfo {
    /// Nombre.
    pub count: u64,
    /// Plus long (ms).
    pub max_ms: u64,
    /// Cumul (ms).
    pub total_ms: u64,
    /// Gel en cours (ms) s'il dure déjà depuis au moins une seconde (non compté ci-dessus).
    pub open_ms: Option<u64>,
}

/// Retards d'une source (ms).
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct SourceLatencies {
    /// Attente dans la file d'entrée.
    pub input_wait: LatencySummary,
    /// Attente du verrou du front.
    pub front_lock_wait: LatencySummary,
    /// Front (attentes d'ordre comprises).
    pub front: LatencySummary,
    /// Analyse.
    pub analysis: LatencySummary,
    /// Démodulation.
    pub demod: LatencySummary,
    /// Finalisation et assemblage.
    pub finalize: LatencySummary,
    /// Étalonnage d'un état.
    pub calib: LatencySummary,
    /// LDPC d'un état.
    pub ldpc: LatencySummary,
    /// Image qui clôt l'état → état rendu.
    pub state_total: LatencySummary,
}

/// États et blocs d'un type (cellule, code) vus par une source.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct TypeCount {
    /// Type (`c<cellule>:<code>`).
    #[serde(rename = "type")]
    pub kind: String,
    /// États décodés.
    pub states: u64,
    /// Blocs montrés.
    pub blocks_shown: u64,
    /// Blocs décodés.
    pub blocks_decoded: u64,
}

/// Observations d'une source (métadonnées par image transmises par l'hôte : journalisées, sans
/// logique).
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct ObservationInfo {
    /// Dernières métadonnées reçues avec une image acceptée.
    pub last: ObservationMeta,
    /// Premier horodatage capteur accepté (ns).
    pub first_timestamp_ns: Option<i64>,
    /// Images acceptées portant un horodatage.
    pub frames_with_timestamp: u64,
    /// Cadence capteur moyenne (images acceptées horodatées − 1) ÷ (dernier − premier
    /// horodatage) ; `null` avant deux images horodatées.
    pub fps_sensor_avg: Option<f64>,
}

/// Pipeline d'une source (relevé ≤ 1 s).
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct SourcePipeline {
    /// Compteurs (cumul des segments de cette source).
    pub counters: PipelineCounters,
    /// Temps réel tenu par cette source : aucun état perdu, aucun fil en panique.
    pub realtime_held: bool,
    /// Files.
    pub queues: Queues,
}

/// Une source de la session rapide (EXPÉRIMENTAL, multi-sources). La source 0 est celle de
/// `nativeFastSubmitFrame` et de `nativeFastCreate` ; les autres sont déclarées par
/// `nativeFastDeclareSource`.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct SourceView {
    /// Indice local (0 à 7).
    pub index: u32,
    /// Pipeline en marche.
    pub running: bool,
    /// Arrêtée par l'hôte (`nativeFastStopSource`) : images refusées jusqu'à une nouvelle
    /// déclaration.
    pub stopped: bool,
    /// Déclarations reçues (0 : source 0 implicite).
    pub declarations: u64,
    /// Description statique déclarée.
    pub info: Option<SourceInfo>,
    /// Fils du pipeline : front, étalonnage, LDPC.
    pub threads_config: [usize; 3],
    /// Capacité de la file d'entrée.
    pub input_queue: usize,
    /// Segments de pipeline démarrés pour cette source.
    pub segments: u64,
    /// Images (fil appelant et front) de cette source.
    pub frames: FramesInfo,
    /// Métadonnées d'observation.
    pub observation: ObservationInfo,
    /// États de cette source.
    pub states: StatesInfo,
    /// Blocs de cette source.
    pub blocks: BlocksInfo,
    /// Pipeline.
    pub pipeline: SourcePipeline,
    /// Retard de soumission sur le fil appelant (ms).
    pub submit_ms: LatencySummary,
    /// Veille.
    pub standby: StandbyInfo,
    /// Secondes visées de CETTE source : secondes calendaires de session (horloge de
    /// l'ingestion) où elle a ingéré au moins une image à bandeau. Sous-compté en veille (une
    /// image sur `standby_every` regardée), surcompté pour une visée intermittente (une image
    /// suffit pour la seconde entière).
    pub aimed_s: u64,
    /// Gels du pipeline de cette source.
    pub stalls: StallInfo,
    /// Retards de cette source.
    pub latency_ms: SourceLatencies,
    /// États et blocs par type (16 types au plus).
    pub types: Vec<TypeCount>,
}

/// Instantané (`nativeFastSnapshotJson`).
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct FastSnapshot {
    /// Version de l'interface native.
    pub abi: u32,
    /// Toujours `"FF1"`.
    pub profile: String,
    /// État du récepteur `vq-rx` (`SEARCHING`, `MANIFEST_PENDING`, `AWAIT_CONFIRMATION`,
    /// `RECEIVING`, `FINAL_VERIFY`, `COMPLETE`, `PAUSED`, `LOW_STORAGE`, `ERROR`).
    pub state: String,
    /// Réception en pause.
    pub paused: bool,
    /// Pipeline arrêté (`nativeFastFinalize` faite).
    pub finished: bool,
    /// Consentement : `manual` ou `first`.
    pub accept: Option<Accept>,
    /// Cause d'un état ERROR.
    pub error: Option<String>,
    /// Dernier échec d'une opération de fond (poll, finalisation automatique, trace).
    pub background_error: Option<String>,
    /// Dernier manifeste refusé par `vq-rx` et pourquoi.
    pub last_rejection: Option<String>,
    /// Refus de confirmation (taille, place disque).
    pub refusal: Option<String>,
    /// Temps.
    pub time: TimeInfo,
    /// Images.
    pub frames: FramesInfo,
    /// États.
    pub states: StatesInfo,
    /// Blocs.
    pub blocks: BlocksInfo,
    /// Ingestion FF1 → `vq-rx` (blocs, symboles, refus par cause).
    pub ingest: Ff1IngestStats,
    /// Session active.
    pub manifest: Option<ManifestView>,
    /// Manifeste en attente d'accord (`nativeFastConfirm` en mode `manual`).
    pub pending_manifest: Option<ManifestView>,
    /// Manifestes écartés (au plus 64).
    pub foreign_manifests: Vec<ForeignManifest>,
    /// Progression du fichier (`null` sans session active).
    pub progress: Option<ProgressInfo>,
    /// Débits.
    pub throughput: ThroughputInfo,
    /// Fichier final publié.
    pub final_file: Option<FinalFileInfo>,
    /// Événements de session et de fin.
    pub events: Vec<FastEvent>,
    /// Pipeline.
    pub pipeline: PipelineInfo,
    /// Processeur.
    pub cpu: CpuSection,
    /// Processus.
    pub process: ProcessInfo,
    /// Appareil.
    pub device: DeviceInfo,
    /// Stockage.
    pub storage: StorageInfo,
    /// Compteurs bruts du récepteur `vq-rx`.
    pub rx_counters: Counters,
    /// Empreintes du décodage (`null` si `fingerprint` est faux).
    pub fingerprint: Option<FingerprintInfo>,
    /// Trace.
    pub trace: TraceInfo,
    /// Réglages (instantané complet et ligne `start` de la trace ; `null` ailleurs).
    pub config: Option<ConfigView>,
    /// Sources (EXPÉRIMENTAL, multi-sources) : une entrée par source existante, source 0
    /// comprise. Les sections ci-dessus (`frames`, `states`, `blocks`, `pipeline`…) sont le
    /// CUMUL de toutes les sources (identiques à la source 0 quand elle est seule).
    pub sources: Vec<SourceView>,
    /// Collecteur commun (EXPÉRIMENTAL) : statistiques par source et croisées
    /// (`vq_rx::multi::FusionStats`).
    pub fusion: FusionStats,
}

/// Bilan de `nativeFastFinalize`.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct FastFinal {
    /// Version de l'interface native.
    pub abi: u32,
    /// `PASS` (fichier publié, SHA-256 relu égal au manifeste), `FAIL` (SHA-256 différent),
    /// `INCOMPLETE`, `REFUSED`, `SUSPENDED`, `NOTHING_RECEIVED`.
    pub status: String,
    /// Motif lisible (dit aussi si le temps réel a tenu).
    pub reason: String,
    /// Fichier final.
    pub final_file: Option<FinalFileInfo>,
    /// Instantané après l'arrêt du pipeline.
    pub snapshot: FastSnapshot,
}
