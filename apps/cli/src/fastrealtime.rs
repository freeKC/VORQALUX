//! `vorqalux fast-decode --realtime` (lot L8a, ADR 0012 D6) : REJEU CADENCÉ d'un jeu
//! `vqlab-capture-1` dans le pipeline temps réel de `vq-fast` ([`Ff1Realtime`]).
//!
//! Les images sont soumises au rythme de leurs horodatages capteur, accéléré d'un facteur X
//! (`--speed X` : X = 2 présente les images deux fois plus vite, ce qui revient à un processeur
//! deux fois plus lent), SANS JAMAIS attendre le pipeline : une image que la file d'entrée ne peut
//! pas prendre est refusée et comptée (règle (1) de D6). Un fil consommateur fait l'ingestion
//! `vq-rx` (`Ff1Ingest`) des états rendus, comme le ferait l'application. Le rapport publie les
//! images refusées, les états abandonnés par cause, le retard par étage (p50, p95, max),
//! l'occupation des files et des fils, le débit utile de fichier (horloge capteur) et le
//! SHA-256 relu.
//!
//! Le mode hors ligne de `fast-decode` ([`crate::fastdecode::run`]) est inchangé.

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use vorqalux_rx::ff1::realtime::{
    Ff1Realtime, FramePlane, Latency, QueueStats, RealtimeConfig, RealtimeEvent, Submit,
    DEFAULT_REGISTER_EVERY, MAX_THREADS,
};
use vorqalux_rx::ff1::{
    ff1_limits, Ff1CodeSet, Ff1Ingest, Ff1IngestStats, NeighborEqConfig, TrackingOptions,
    MAX_RX_WINDOW,
};
use vorqalux_rx::runtime::fast::config::{check_ruler_purity, default_ruler_purity};
use vorqalux_rx::runtime::fast::verdict::fallback_verdict;
use vq_rx::RxState;

use crate::affinity::{
    plan_policy, plan_shares_cpus, LogicalCpu, Policy, Priority, StagePins, ThreadPlan,
    ThreadResult,
};
use crate::capture::{CaptureReader, FrameIssue, FrameRecord};
use crate::common::{hex, peak_rss, sha256_file, CliError, IoCtx};
use crate::fastdecode::{
    note_tag, secs_between, sha_verdict, FastDecodeOptions, RxSide, Selector, TagSeen,
};

/// Réglages du rejeu cadencé.
#[derive(Debug, Clone, Copy)]
pub struct RealtimeOptions {
    /// Fils de front.
    pub front_threads: usize,
    /// Fils LDPC.
    pub ldpc_threads: usize,
    /// Facteur d'accélération du rejeu (X > 0).
    pub speed: f64,
    /// Recalage amorti : champ recalculé une image sur N.
    pub register_every: u32,
    /// Suivi des marqueurs par région.
    pub tracking: bool,
    /// Taille de la file d'entrée (images).
    pub input_queue: usize,
    /// Taille de la file d'étalonnage (états).
    pub calib_queue: usize,
    /// Taille de la file LDPC (états).
    pub ldpc_queue: usize,
    /// Dégradation graduée (2) à (4).
    pub degrade: bool,
    /// Plafond d'itérations de la règle (3).
    pub capped_iterations: u32,
    /// Lecture anticipée du banc (lot L8b) : nombre d'images lues d'avance par un fil lecteur
    /// dédié (0 : lecture dans le fil de soumission, comportement du lot L8a). Ne change ni
    /// les images soumises, ni leur ordre, ni leurs échéances : seulement le retard de
    /// soumission dû aux arrêts de la lecture du brut.
    pub read_ahead: usize,
    /// Égaliseur à voisinage aveugle avant l'étalonnage (option EXPÉRIMENTALE `--neighbor-eq`,
    /// lot L8c ; réglages du prototype). Coupé par défaut.
    pub neighbor_eq: bool,
}

/// Lecture anticipée maximale (images) : 256 plans 4K ≈ 2,1 Go.
pub const MAX_READ_AHEAD: usize = 256;

impl Default for RealtimeOptions {
    fn default() -> Self {
        let d = RealtimeConfig::default();
        RealtimeOptions {
            front_threads: d.front_threads,
            ldpc_threads: d.ldpc_threads,
            speed: 1.0,
            register_every: DEFAULT_REGISTER_EVERY,
            tracking: true,
            input_queue: d.input_queue,
            calib_queue: d.calib_queue,
            ldpc_queue: d.ldpc_queue,
            degrade: d.degrade,
            capped_iterations: d.ldpc_capped_iterations,
            read_ahead: 0,
            neighbor_eq: false,
        }
    }
}

/// Réglages des fils du rejeu cadencé (lot L8b) : épinglage par étage, priorité, qualité de
/// service ([`crate::affinity`]).
#[derive(Debug, Clone)]
pub struct ThreadOptions {
    /// Politique d'épinglage (remplacée étage par étage par les listes explicites).
    pub policy: Policy,
    /// Cœurs des fils de front (`None` : ceux de la politique).
    pub front: Option<Vec<usize>>,
    /// Cœurs du fil d'étalonnage.
    pub calib: Option<Vec<usize>>,
    /// Cœurs des fils LDPC.
    pub ldpc: Option<Vec<usize>>,
    /// Priorité des fils du pipeline.
    pub priority: Priority,
    /// Qualité de service haute (processus et fils du pipeline).
    pub high_qos: bool,
}

impl Default for ThreadOptions {
    fn default() -> Self {
        ThreadOptions {
            policy: Policy::None,
            front: None,
            calib: None,
            ldpc: None,
            priority: Priority::Normal,
            high_qos: false,
        }
    }
}

impl ThreadOptions {
    /// Aucun réglage des fils demandé (ni épinglage, ni priorité, ni qualité de service).
    pub fn is_neutral(&self) -> bool {
        self.policy == Policy::None
            && self.front.is_none()
            && self.calib.is_none()
            && self.ldpc.is_none()
            && self.priority == Priority::Normal
            && !self.high_qos
    }

    /// Plan d'épinglage pour `front` fils de front et `ldpc` fils LDPC sur la topologie `topo`
    /// (politique, puis listes explicites étage par étage).
    pub fn pins(&self, topo: &[LogicalCpu], front: usize, ldpc: usize) -> StagePins {
        let mut p = plan_policy(self.policy, topo, front, ldpc);
        let explicit = self.front.is_some() || self.calib.is_some() || self.ldpc.is_some();
        if p.whole_set && explicit {
            // Listes explicites : un cœur par fil (le fil K prend le K-ième) ; les étages sans
            // liste gardent tout l'ensemble de la politique, réparti un cœur par fil.
            p = plan_policy(Policy::PCores, topo, front, ldpc);
        }
        if let Some(v) = &self.front {
            p.front.clone_from(v);
        }
        if let Some(v) = &self.calib {
            p.calib.clone_from(v);
        }
        if let Some(v) = &self.ldpc {
            p.ldpc.clone_from(v);
        }
        p
    }
}

/// Épinglage effectivement appliqué (rapport).
#[derive(Debug, Clone, Default, Serialize)]
pub struct PinningInfo {
    /// Politique demandée.
    pub policy: String,
    /// Cœurs par étage.
    pub pins: StagePins,
    /// Priorité demandée.
    pub priority: String,
    /// Qualité de service haute demandée.
    pub high_qos: bool,
    /// Refus de la qualité de service du processus (`None` : accordée ou non demandée).
    pub process_qos_error: Option<String>,
    /// Deux fils du pipeline partagent un cœur.
    pub shares_cpus: bool,
    /// Fils logiques par classe de performance (classe, nombre), lus sur cette machine.
    pub topology_classes: Vec<(u32, usize)>,
    /// Résultat par fil (cœurs, erreurs, cœur observé).
    pub threads: Vec<ThreadResult>,
}

/// Retards d'un étage (ms).
#[derive(Debug, Clone, Default, Serialize)]
pub struct LatencyInfo {
    /// Échantillons.
    pub n: u64,
    /// Moyenne.
    pub mean: f64,
    /// Médiane.
    pub p50: f64,
    /// 95ᵉ centile.
    pub p95: f64,
    /// Maximum.
    pub max: f64,
}

fn lat(l: &Latency) -> LatencyInfo {
    LatencyInfo {
        n: l.n,
        mean: l.mean(),
        p50: l.quantile(0.5),
        p95: l.quantile(0.95),
        max: l.max,
    }
}

/// Occupation d'une file.
#[derive(Debug, Clone, Default, Serialize)]
pub struct QueueInfo {
    /// Capacité.
    pub capacity: usize,
    /// Occupation maximale relevée.
    pub max: usize,
    /// Occupation moyenne relevée (à chaque entrée).
    pub mean: f64,
}

fn queue(capacity: usize, q: &QueueStats) -> QueueInfo {
    QueueInfo {
        capacity,
        max: q.max,
        mean: q.mean(),
    }
}

/// Occupation d'un fil.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ThreadInfo {
    /// Nom.
    pub name: String,
    /// Calcul (s).
    pub busy_s: f64,
    /// Calcul ÷ durée du rejeu.
    pub busy_fraction: f64,
}

/// Retards par étage.
#[derive(Debug, Clone, Default, Serialize)]
pub struct StageLatencies {
    /// Copie du plan Y (fil appelant).
    pub copy: LatencyInfo,
    /// Attente dans la file d'entrée.
    pub input_wait: LatencyInfo,
    /// Front (attentes d'ordre comprises).
    pub front: LatencyInfo,
    /// Attentes d'ordre entre fils de front.
    pub front_order_wait: LatencyInfo,
    /// Attente dans la file d'étalonnage.
    pub calib_wait: LatencyInfo,
    /// Combinaison, étalonnage, π⁻¹.
    pub calib: LatencyInfo,
    /// Attente dans la file LDPC.
    pub ldpc_wait: LatencyInfo,
    /// LDPC d'un état.
    pub ldpc: LatencyInfo,
    /// Soumission de l'image qui clôt un état → état rendu.
    pub state_total: LatencyInfo,
    /// Ingestion `vq-rx` d'un état (fil consommateur).
    pub ingest: LatencyInfo,
    /// Retard de soumission sur l'horaire du rejeu (lecture du disque, réveil).
    pub submit_lateness: LatencyInfo,
}

/// Rapport du rejeu cadencé.
#[derive(Debug, Clone, Default, Serialize)]
pub struct RealtimeReport {
    /// Nature.
    pub nature: String,
    /// PASS, FAIL, INCOMPLETE, REFUSED, SUSPENDED, NOTHING_RECEIVED.
    pub status: String,
    /// Motif.
    pub reason: String,
    /// Jeu.
    pub capture: String,
    /// Facteur d'accélération.
    pub speed: f64,
    /// Fils de front, d'étalonnage, LDPC.
    pub threads: [usize; 3],
    /// Suivi des marqueurs.
    pub tracking: bool,
    /// N du recalage amorti.
    pub register_every: u32,
    /// Dégradation graduée active.
    pub degrade: bool,
    /// Plafond d'itérations de la règle (3).
    pub capped_iterations: u32,
    /// Lecture anticipée du banc (images ; 0 : aucune).
    pub read_ahead: usize,
    /// Égaliseur à voisinage (option EXPÉRIMENTALE `--neighbor-eq`, lot L8c) activé.
    pub neighbor_eq: bool,
    /// `--ruler-purity` (REC-H-01), seulement si la valeur diffère du défaut du front (0.95) :
    /// absent du JSON sinon (rapport d'un rejeu par défaut inchangé).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ruler_purity: Option<f32>,
    /// Images lues dans le jeu.
    pub frames_read: u64,
    /// Soumises.
    pub submitted: u64,
    /// Acceptées (entrées en file ; dont retirées ensuite : `evicted_predicted_covered`).
    pub accepted: u64,
    /// Refusées à l'arrivée (file d'entrée pleine, aucune image en file prédite couverte,
    /// règle (1)).
    pub refused_queue_full: u64,
    /// Retirées de la file d'entrée pleine, rangées prédites couvertes par leurs deux voisines
    /// gardées (règle (1)).
    pub evicted_predicted_covered: u64,
    /// Images perdues dont l'image précédente était déjà perdue.
    pub lost_consecutive: u64,
    /// Refusées (plan incohérent).
    pub refused_invalid: u64,
    /// Traitées par le front.
    pub frames_processed: u64,
    /// Verrouillées.
    pub frames_locked: u64,
    /// Avec au moins un bandeau.
    pub frames_banner: u64,
    /// Observations non démodulées, rangées couvertes (règle (2)).
    pub observations_skipped_covered: u64,
    /// Images entièrement sautées (règle (2)).
    pub frames_all_skipped: u64,
    /// États clos.
    pub states_closed: u64,
    /// États décodés rendus.
    pub states_decoded: u64,
    /// États non décodables.
    pub states_undecodable: u64,
    /// États abandonnés : changement d'époque.
    pub abandoned_epoch: u64,
    /// États abandonnés : file d'étalonnage pleine (règle (4)).
    pub abandoned_before_calibration: u64,
    /// États abandonnés : file LDPC pleine (règle (4)).
    pub abandoned_before_ldpc: u64,
    /// États décodés à itérations plafonnées (règle (3)).
    pub ldpc_capped_states: u64,
    /// États clos d'office.
    pub forced_closes: u64,
    /// États jamais vus : trous de compteur entre états clos d'une même époque (toutes leurs
    /// images jetées ; aucun abandon ne les signale).
    pub states_never_seen: u64,
    /// États perdus par le temps réel : abandonnés (règle (4)) + jamais vus.
    pub states_lost: u64,
    /// Temps réel tenu : aucun état perdu (ni abandonné, ni jamais vu) et aucun fil en panique.
    pub realtime_held: bool,
    /// Blocs par état (le plus grand nombre de blocs affichés d'un état décodé).
    pub blocks_per_state: u64,
    /// Blocs affichés des états décodés.
    pub blocks_shown: u64,
    /// Blocs décodés.
    pub blocks_decoded: u64,
    /// Pertes de blocs, états perdus compris : 1 − décodés ÷ (affichés des états décodés +
    /// (perdus + non décodables) × blocs par état).
    pub block_loss: f64,
    /// Pertes de blocs dans les seuls états décodés.
    pub block_loss_decoded_states: f64,
    /// Retards par étage.
    pub latency_ms: StageLatencies,
    /// Files : entrée, étalonnage, LDPC.
    pub queues: [QueueInfo; 3],
    /// Fils.
    pub thread_busy: Vec<ThreadInfo>,
    /// Somme des fractions d'occupation (« fils réellement occupés »).
    pub busy_threads_equivalent: f64,
    /// Suivi des marqueurs : suivies, complètes (non verrouillé, contrôle, perdu, incohérent),
    /// suivies à trois marqueurs.
    pub tracking_counts: [u64; 6],
    /// Ingestion.
    pub ingest: Ff1IngestStats,
    /// Taille du fichier.
    pub file_size: Option<u64>,
    /// Chunks vérifiés.
    pub chunks_verified: u32,
    /// Instant capteur de la première image.
    pub t_first_frame_ns: Option<i64>,
    /// Première image utile (bandeau de l'étiquette du fichier).
    pub t_first_useful_ns: Option<i64>,
    /// Instant capteur de l'image qui a clos l'état complétant le fichier.
    pub t_complete_ns: Option<i64>,
    /// Complet seulement à la clôture finale.
    pub complete_at_flush: bool,
    /// Débit UTILE de fichier (Kio/s, horloge capteur).
    pub useful_kio_s: Option<f64>,
    /// Secondes capteur de la première image utile au décodage complet.
    pub seconds_useful_to_complete: Option<f64>,
    /// SHA-256 relu.
    pub sha256_out: Option<String>,
    /// SHA-256 du manifeste.
    pub sha256_manifest: Option<String>,
    /// Relu = manifeste.
    pub sha_match: Option<bool>,
    /// Relu = attendu.
    pub expected_match: Option<bool>,
    /// Durée capteur du jeu (s).
    pub capture_s: f64,
    /// Durée prévue du rejeu (capture ÷ X, s).
    pub replay_planned_s: f64,
    /// Durée réelle de la soumission (s).
    pub replay_wall_s: f64,
    /// Vidage après la dernière soumission (s).
    pub drain_s: f64,
    /// Pic de mémoire résidente du processus.
    pub peak_rss_bytes: Option<u64>,
    /// Avertissements.
    pub warnings: Vec<String>,
    /// Répertoire des CSV.
    pub report_dir: String,
    /// Épinglage et priorité des fils (lot L8b ; `None` : rien demandé).
    pub pinning: Option<PinningInfo>,
    /// Images dont la démodulation a commencé sur un fil logique de la classe la plus rapide
    /// (relevé `GetCurrentProcessorNumber` / `sched_getcpu` ; zéro si la topologie est
    /// illisible).
    pub frames_on_fastest_class: u64,
    /// Images dont la démodulation a commencé sur un fil logique de la classe la plus lente
    /// (machine hétérogène seulement).
    pub frames_on_slowest_class: u64,
    /// Images démodulées dont le cœur relevé à la fin diffère de celui du début (migration).
    pub frames_core_changed: u64,
}

/// Côté consommateur : ingestion, CSV, comptes.
struct Consumer {
    side: RxSide,
    tags: Vec<TagSeen>,
    t_first: Option<i64>,
    last_t: i64,
    frames_locked: u64,
    frames_banner: u64,
    states: u64,
    blocks_shown: u64,
    blocks_decoded: u64,
    blocks_per_state: u64,
    ingest_ms: Vec<f64>,
    t_complete: Option<i64>,
    complete_at_flush: bool,
    etats: BufWriter<File>,
    images: BufWriter<File>,
    error: Option<CliError>,
    /// Classe de performance par fil logique (topologie de cette machine).
    classes: Vec<Option<u32>>,
    /// Classes extrêmes (plus lente, plus rapide).
    class_range: Option<(u32, u32)>,
    on_fastest: u64,
    on_slowest: u64,
    core_changed: u64,
}

impl Consumer {
    fn frame(&mut self, e: &vorqalux_rx::ff1::realtime::FrameEvent) -> Result<(), CliError> {
        let f = &e.frame;
        self.frames_locked += u64::from(f.locked);
        let nb = f.headers.iter().flatten().count();
        self.frames_banner += u64::from(nb > 0);
        let class = |c: Option<usize>| c.and_then(|c| self.classes.get(c).copied().flatten());
        let (cls, cls_end) = (class(e.cpu_start), class(e.cpu_end));
        if e.demod_observations > 0 {
            if let (Some(k), Some((lo, hi))) = (cls, self.class_range) {
                self.on_fastest += u64::from(k == hi);
                self.on_slowest += u64::from(k == lo && lo != hi);
            }
            if e.cpu_start.is_some() && e.cpu_start != e.cpu_end {
                self.core_changed += 1;
            }
        }
        let opt = |v: Option<usize>| v.map_or(String::new(), |x| x.to_string());
        let optc = |v: Option<u32>| v.map_or(String::new(), |x| x.to_string());
        writeln!(
            self.images,
            "{},{},{},{},{:?},{},{:.3},{:.3},{:.3},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{},{},{},{:.3},{:.3},{},{},{},{},{}",
            f.index,
            f.locked as u8,
            f.markers,
            nb,
            f.locate_mode,
            e.skipped_observations,
            e.queue_wait_ms,
            e.front_ms,
            e.order_wait_ms,
            f.times.locate_ms,
            f.times.header_ms,
            f.times.ruler_ms,
            f.times.register_ms,
            f.times.sample_ms,
            f.times.equalize_ms,
            u8::from(f.register_anchor),
            f.offsets_from.map_or(String::new(), |a| a.to_string()),
            e.front_thread,
            e.analysis_ms,
            e.demod_ms,
            e.demod_observations,
            opt(e.cpu_start),
            opt(e.cpu_end),
            optc(cls),
            optc(cls_end)
        )
        .ctx("écriture de images.csv")?;
        Ok(())
    }
}

/// Exécute le rejeu cadencé (fils non réglés : [`run_with`] et [`ThreadOptions::default`]).
pub fn run(
    o: &FastDecodeOptions,
    rt_opts: &RealtimeOptions,
    progress: &mut dyn Write,
) -> Result<RealtimeReport, CliError> {
    run_with(o, rt_opts, &ThreadOptions::default(), progress)
}

/// Exécute le rejeu cadencé avec les réglages des fils `th` (épinglage, priorité ; lot L8b).
pub fn run_with(
    o: &FastDecodeOptions,
    rt_opts: &RealtimeOptions,
    th: &ThreadOptions,
    progress: &mut dyn Write,
) -> Result<RealtimeReport, CliError> {
    if !(rt_opts.speed.is_finite() && rt_opts.speed > 0.0) {
        return Err(CliError::Usage(format!(
            "--speed {} : facteur positif exigé",
            rt_opts.speed
        )));
    }
    if !(1..=MAX_THREADS).contains(&rt_opts.front_threads)
        || !(1..=MAX_THREADS).contains(&rt_opts.ldpc_threads)
    {
        return Err(CliError::Usage(format!(
            "--front-threads et --ldpc-threads : 1 à {MAX_THREADS}"
        )));
    }
    if o.frames.is_some() {
        return Err(CliError::Usage(
            "--frames n'est pas pris en charge avec --realtime".into(),
        ));
    }
    if let Some(p) = o.ruler_purity {
        check_ruler_purity(p).map_err(|e| CliError::Usage(format!("--ruler-purity : {e}")))?;
    }
    if rt_opts.read_ahead > MAX_READ_AHEAD {
        return Err(CliError::Usage(format!(
            "--read-ahead {} : 0 à {MAX_READ_AHEAD} images",
            rt_opts.read_ahead
        )));
    }
    let mut warnings: Vec<String> = Vec::new();
    let codes = if o.experimental_codes {
        Ff1CodeSet::WithExperimental
    } else {
        Ff1CodeSet::Decided
    };
    let reader = CaptureReader::open(&o.capture)?;
    let mut rep = RealtimeReport {
        nature: "REJEU CADENCÉ d'un jeu de capture dans le pipeline temps réel, sur PC (si le jeu \
                 vient de fast-synth : SIMULATION, caméra synthétique ; aucune mesure sur le \
                 téléphone)"
            .into(),
        capture: o.capture.display().to_string(),
        speed: rt_opts.speed,
        threads: [rt_opts.front_threads, 1, rt_opts.ldpc_threads],
        tracking: rt_opts.tracking,
        register_every: rt_opts.register_every,
        degrade: rt_opts.degrade,
        capped_iterations: rt_opts.capped_iterations,
        read_ahead: rt_opts.read_ahead,
        neighbor_eq: rt_opts.neighbor_eq,
        ruler_purity: o
            .ruler_purity
            .filter(|p| p.to_bits() != default_ruler_purity().to_bits()),
        ..RealtimeReport::default()
    };
    fs::create_dir_all(&o.out).ctx(format!("création de {}", o.out.display()))?;
    let store = o.out.join("store");
    if store.exists() {
        if o.force {
            fs::remove_dir_all(&store).ctx(format!("suppression de {}", store.display()))?;
        } else {
            return Err(CliError::Usage(format!(
                "{} existe déjà (décodage précédent) : --force pour le remplacer, ou un autre --out",
                store.display()
            )));
        }
    }
    let report_dir = o.report.clone().unwrap_or_else(|| o.out.join("rapport"));
    rep.report_dir = report_dir.display().to_string();
    fs::create_dir_all(&report_dir).ctx(format!("création de {}", report_dir.display()))?;
    let csv = |n: &str, head: &str| -> Result<BufWriter<File>, CliError> {
        let p = report_dir.join(n);
        let mut w = BufWriter::new(File::create(&p).ctx(format!("création de {}", p.display()))?);
        writeln!(w, "{head}").ctx(format!("écriture de {}", p.display()))?;
        Ok(w)
    };
    let etats = csv(
        "etats.csv",
        "compteur,epoque,code,mire,etiquette,images,cellules_observees,cellules,\
         references_accord,blocs,decodes,non_convergents,crc_faux,effaces,entete_rejete,\
         iterations_moyennes,iterations_max,etalonnage_ms,desentrelacement_ms,ldpc_ms,plafonne,\
         attente_etalonnage_ms,attente_ldpc_ms,retard_ms,ingestion_ms,image_cloture",
    )?;
    let images = csv(
        "images.csv",
        "index,verrouillee,marqueurs,bandeaux,mode_marqueurs,observations_sautees,attente_ms,\
         front_ms,attente_ordre_ms,marqueurs_ms,bandeaux_ms,regles_ms,recalage_ms,\
         echantillonnage_ms,egalisation_ms,ancre_recalage,champ_de,fil_front,analyse_ms,\
         demodulation_ms,observations_demodulees,coeur_debut,coeur_fin,classe_coeur_debut,\
         classe_coeur_fin",
    )?;
    let topo = crate::affinity::topology().unwrap_or_default();
    let mut classes: Vec<Option<u32>> = Vec::new();
    for c in &topo {
        if classes.len() <= c.id {
            classes.resize(c.id + 1, None);
        }
        classes[c.id] = Some(c.class);
    }
    let class_range = topo
        .iter()
        .map(|c| c.class)
        .min()
        .zip(topo.iter().map(|c| c.class).max());
    let rx = vq_rx::Receiver::open(&store, ff1_limits(MAX_RX_WINDOW))?;
    let selector = match (o.expect_sha256, o.tag) {
        (_, Some(t)) => Selector::Tag(t),
        (Some(s), None) => Selector::Sha(s),
        (None, None) => Selector::First,
    };
    let consumer = Consumer {
        side: RxSide {
            ingest: Ff1Ingest::new(rx, codes),
            selector,
            confirmed: None,
            foreign: Vec::new(),
            refusal: None,
            complete: false,
            finalized: None,
        },
        tags: Vec::new(),
        t_first: None,
        last_t: 0,
        frames_locked: 0,
        frames_banner: 0,
        states: 0,
        blocks_shown: 0,
        blocks_decoded: 0,
        blocks_per_state: 0,
        ingest_ms: Vec::new(),
        t_complete: None,
        complete_at_flush: false,
        etats,
        images,
        error: None,
        classes,
        class_range,
        on_fastest: 0,
        on_slowest: 0,
        core_changed: 0,
    };
    let mut cfg = RealtimeConfig {
        front_threads: rt_opts.front_threads,
        ldpc_threads: rt_opts.ldpc_threads,
        input_queue: rt_opts.input_queue.max(1),
        calib_queue: rt_opts.calib_queue.max(1),
        ldpc_queue: rt_opts.ldpc_queue.max(1),
        degrade: rt_opts.degrade,
        ldpc_capped_iterations: rt_opts.capped_iterations.max(1),
        ..RealtimeConfig::default()
    };
    cfg.receiver.codes = codes;
    cfg.receiver.front.tracking = if rt_opts.tracking {
        TrackingOptions::enabled()
    } else {
        TrackingOptions::default()
    };
    cfg.receiver.front.register_every = rt_opts.register_every.max(1);
    cfg.receiver.neighbor_eq = rt_opts.neighbor_eq.then(NeighborEqConfig::default);
    if let Some(p) = o.ruler_purity {
        cfg.receiver.front.purity = p;
    }
    // Cœur courant relevé autour de la démodulation de chaque image (instrumentation L8b).
    cfg.cpu_probe = Some(crate::affinity::current_cpu);
    // Plan des fils posé pour tout le processus : retiré par la garde à sa destruction, aussi sur
    // les chemins d'erreur.
    let mut plan_guard: Option<crate::affinity::PlanGuard> = None;
    if !th.is_neutral() {
        let pins = th.pins(&topo, rt_opts.front_threads, rt_opts.ldpc_threads);
        let mut tc: Vec<(u32, usize)> = Vec::new();
        for c in &topo {
            match tc.iter_mut().find(|x| x.0 == c.class) {
                Some(x) => x.1 += 1,
                None => tc.push((c.class, 1)),
            }
        }
        tc.sort_unstable();
        if th.policy != Policy::None && topo.is_empty() {
            warnings.push(
                "topologie des cœurs illisible : politique d'épinglage sans effet".to_string(),
            );
        }
        let process_qos_error = if th.high_qos {
            crate::affinity::set_high_qos_process().err()
        } else {
            None
        };
        rep.pinning = Some(PinningInfo {
            policy: format!("{:?}", th.policy),
            shares_cpus: plan_shares_cpus(&pins),
            pins: pins.clone(),
            priority: format!("{:?}", th.priority),
            high_qos: th.high_qos,
            process_qos_error,
            topology_classes: tc,
            threads: Vec::new(),
        });
        plan_guard = Some(crate::affinity::install_scoped(ThreadPlan {
            pins,
            priority: th.priority,
            high_qos: th.high_qos,
        }));
        cfg.on_thread_start = Some(crate::affinity::hook);
    }
    let mut pipeline = Ff1Realtime::start(cfg).map_err(CliError::Usage)?;
    let events = pipeline
        .take_events()
        .ok_or_else(|| CliError::Other("canal des événements indisponible".into()))?;
    let (w, h) = (reader.meta.width, reader.meta.height);
    let period_ns: i64 = reader
        .meta
        .fps_target
        .filter(|f| *f > 0.1 && *f < 1000.0)
        .map_or(33_333_333, |f| (1e9 / f) as i64);
    let mut lateness: Vec<f64> = Vec::new();
    let (mut first_ts, mut last_ts): (Option<i64>, i64) = (None, 0);
    let mut buf = Vec::new();
    let mut drain_start = Instant::now();
    let t_wall = Instant::now();
    let consumer = std::thread::scope(|scope| -> Result<Consumer, CliError> {
        let handle = scope.spawn(move || consume(consumer, events));
        // Lecture anticipée (option du banc) : un fil lecteur remplit une file bornée de plans
        // lus d'avance ; les tampons rendus par la soumission sont réutilisés. Le cadencement
        // (échéances) reste celui du fil de soumission.
        let mut ahead: Option<AheadReader> = None;
        let mut reader_handle = None;
        let mut sync_reader: Option<CaptureReader> = None;
        if rt_opts.read_ahead > 0 {
            let (tx, rx_frames) =
                std::sync::mpsc::sync_channel::<(FrameRecord, Vec<u8>)>(rt_opts.read_ahead);
            let (tx_back, rx_back) = std::sync::mpsc::channel::<Vec<u8>>();
            let sent = Arc::new(AtomicUsize::new(0));
            let done = Arc::new(AtomicBool::new(false));
            let (sent_r, done_r) = (sent.clone(), done.clone());
            let mut rd = reader;
            reader_handle = Some(scope.spawn(move || {
                let mut w: Vec<String> = Vec::new();
                let r = loop {
                    let mut b = rx_back.try_recv().unwrap_or_default();
                    match read_next(&mut rd, &mut b, &mut w) {
                        Ok(Some(rec)) => {
                            if tx.send((rec, b)).is_err() {
                                break Ok(());
                            }
                            sent_r.fetch_add(1, Ordering::Release);
                        }
                        Ok(None) => break Ok(()),
                        Err(e) => break Err(e),
                    }
                };
                done_r.store(true, Ordering::Release);
                (w, r)
            }));
            // File remplie (ou jeu entièrement lu) avant de démarrer l'horloge du rejeu.
            while sent.load(Ordering::Acquire) < rt_opts.read_ahead && !done.load(Ordering::Acquire)
            {
                std::thread::sleep(Duration::from_millis(2));
            }
            ahead = Some(AheadReader {
                frames: rx_frames,
                back: tx_back,
            });
        } else {
            sync_reader = Some(reader);
        }
        let t0 = Instant::now();
        let mut frames_read = 0u64;
        // Lecture et soumission ; en cas d'erreur, le pipeline est quand même arrêté avant
        // d'attendre le fil consommateur (sinon celui-ci attendrait sans fin).
        let mut read_error: Option<CliError> = None;
        loop {
            let rec = if let Some(a) = &ahead {
                let Ok((rec, b)) = a.frames.recv() else {
                    break;
                };
                let old = std::mem::replace(&mut buf, b);
                if !old.is_empty() {
                    let _ = a.back.send(old);
                }
                rec
            } else if let Some(rd) = sync_reader.as_mut() {
                match read_next(rd, &mut buf, &mut warnings) {
                    Ok(Some(rec)) => rec,
                    Ok(None) => break,
                    Err(e) => {
                        read_error = Some(e);
                        break;
                    }
                }
            } else {
                break;
            };
            frames_read += 1;
            let ts = rec
                .sensor_timestamp_ns
                .unwrap_or((rec.rank as i64).saturating_mul(period_ns));
            let t_rel = ts.saturating_sub(*first_ts.get_or_insert(ts)).max(0);
            last_ts = ts;
            let due = t0 + Duration::from_secs_f64(t_rel as f64 * 1e-9 / rt_opts.speed);
            let now = Instant::now();
            if due > now {
                std::thread::sleep(due - now);
            }
            lateness.push(Instant::now().saturating_duration_since(due).as_secs_f64() * 1e3);
            let r = pipeline.submit(FramePlane {
                luma: &buf,
                width: w,
                height: h,
                row_stride: w,
                index: rec.index,
                ts: rec.sensor_timestamp_ns,
                dropped_before: rec.dropped_before.unwrap_or(0),
            });
            if r == Submit::RefusedInvalid && warnings.len() < 32 {
                warnings.push(format!("image {} refusée : plan incohérent", rec.rank));
            }
            if o.progress_every > 0 && frames_read % o.progress_every == 0 {
                let s = pipeline.stats();
                let _ = writeln!(
                    progress,
                    "[fast-decode --realtime] image {} : {} jetées (file pleine), {} états rendus, {} perdus",
                    rec.rank,
                    s.frames_dropped_queue_full(),
                    s.states_output,
                    s.states_lost()
                );
            }
        }
        rep.frames_read = frames_read;
        rep.replay_wall_s = t0.elapsed().as_secs_f64();
        drop(ahead.take());
        if let Some(h) = reader_handle.take() {
            match h.join() {
                Ok((w, r)) => {
                    for m in w {
                        if warnings.len() < 32 || m.starts_with("jeu tronqué") {
                            warnings.push(m);
                        }
                    }
                    if let Err(e) = r {
                        read_error = Some(e);
                    }
                }
                Err(_) => {
                    read_error = Some(CliError::Other("fil lecteur du rejeu : panique".into()));
                }
            }
        }
        drain_start = Instant::now();
        let stats = pipeline.finish();
        rep.drain_s = drain_start.elapsed().as_secs_f64();
        let wall = t_wall.elapsed().as_secs_f64();
        rep.submitted = stats.submitted;
        rep.accepted = stats.accepted;
        rep.refused_queue_full = stats.refused_queue_full;
        rep.evicted_predicted_covered = stats.evicted_predicted_covered;
        rep.lost_consecutive = stats.lost_consecutive;
        rep.states_never_seen = stats.states_never_seen;
        rep.states_lost = stats.states_lost();
        rep.realtime_held = stats.states_lost() == 0 && !stats.worker_panicked;
        rep.refused_invalid = stats.refused_invalid;
        rep.frames_processed = stats.frames_processed;
        rep.observations_skipped_covered = stats.observations_skipped_covered;
        rep.frames_all_skipped = stats.frames_all_skipped;
        rep.states_closed = stats.states_closed;
        rep.states_decoded = stats.states_output;
        rep.states_undecodable = stats.states_undecodable;
        rep.abandoned_epoch = stats.abandoned_epoch;
        rep.abandoned_before_calibration = stats.abandoned_before_calibration;
        rep.abandoned_before_ldpc = stats.abandoned_before_ldpc;
        rep.ldpc_capped_states = stats.ldpc_capped_states;
        rep.forced_closes = stats.forced_closes;
        rep.latency_ms = StageLatencies {
            copy: lat(&stats.copy_ms),
            input_wait: lat(&stats.input_wait_ms),
            front: lat(&stats.front_ms),
            front_order_wait: lat(&stats.order_wait_ms),
            calib_wait: lat(&stats.calib_wait_ms),
            calib: lat(&stats.calib_ms),
            ldpc_wait: lat(&stats.ldpc_wait_ms),
            ldpc: lat(&stats.ldpc_ms),
            state_total: lat(&stats.state_latency_ms),
            ..StageLatencies::default()
        };
        rep.queues = [
            queue(cfg.input_queue, &stats.input_queue),
            queue(cfg.calib_queue, &stats.calib_queue),
            queue(cfg.ldpc_queue, &stats.ldpc_queue),
        ];
        rep.thread_busy = stats
            .threads
            .iter()
            .map(|t| ThreadInfo {
                name: t.name.clone(),
                busy_s: t.busy_s,
                busy_fraction: if wall > 0.0 { t.busy_s / wall } else { 0.0 },
            })
            .collect();
        rep.busy_threads_equivalent = rep.thread_busy.iter().map(|t| t.busy_fraction).sum();
        let tr = stats.tracking;
        rep.tracking_counts = [
            tr.tracked,
            tr.full_not_locked,
            tr.full_control,
            tr.full_lost,
            tr.full_incoherent,
            tr.tracked_three,
        ];
        if stats.worker_panicked {
            warnings.push("un fil du pipeline a paniqué : résultats incomplets".into());
        }
        if let Some(p) = rep.pinning.as_mut() {
            p.threads = crate::affinity::results();
            drop(plan_guard.take());
            for t in &p.threads {
                for e in &t.errors {
                    warnings.push(format!("fil {} : {e}", t.name));
                }
            }
        }
        let c = handle
            .join()
            .map_err(|_| CliError::Other("fil consommateur : panique".into()));
        match read_error {
            Some(e) => Err(e),
            None => c,
        }
    })?;
    let mut c = consumer;
    if let Some(e) = c.error.take() {
        return Err(e);
    }
    c.etats.flush().ctx("écriture de etats.csv")?;
    c.images.flush().ctx("écriture de images.csv")?;
    rep.warnings = warnings;
    rep.latency_ms.submit_lateness = lat_quantiles(&lateness);
    rep.latency_ms.ingest = lat_quantiles(&c.ingest_ms);
    rep.frames_locked = c.frames_locked;
    rep.frames_on_fastest_class = c.on_fastest;
    rep.frames_on_slowest_class = c.on_slowest;
    rep.frames_core_changed = c.core_changed;
    rep.frames_banner = c.frames_banner;
    rep.blocks_shown = c.blocks_shown;
    rep.blocks_decoded = c.blocks_decoded;
    rep.blocks_per_state = c.blocks_per_state;
    rep.block_loss_decoded_states = if c.blocks_shown > 0 {
        1.0 - c.blocks_decoded as f64 / c.blocks_shown as f64
    } else {
        0.0
    };
    let shown_all =
        c.blocks_shown + (rep.states_lost + rep.states_undecodable) * c.blocks_per_state;
    rep.block_loss = if shown_all > 0 {
        1.0 - c.blocks_decoded as f64 / shown_all as f64
    } else {
        0.0
    };
    rep.ingest = *c.side.ingest.stats();
    rep.chunks_verified = c.side.verified();
    rep.t_first_frame_ns = first_ts;
    rep.capture_s = first_ts.map_or(0.0, |f| secs_between(f, last_ts));
    rep.replay_planned_s = rep.capture_s / rt_opts.speed;
    rep.t_complete_ns = c.t_complete;
    rep.complete_at_flush = c.complete_at_flush;
    if let Some(m) = &c.side.confirmed {
        rep.file_size = Some(m.file_size);
        rep.sha256_manifest = Some(hex(&m.file_sha256));
        if let Some(ts) = c.tags.iter().find(|x| x.tag == m.tag) {
            rep.t_first_useful_ns = Some(ts.first_t);
        }
    }
    if let (Some(tc), Some(tu), Some(size)) =
        (rep.t_complete_ns, rep.t_first_useful_ns, rep.file_size)
    {
        let s = secs_between(tu, tc);
        rep.seconds_useful_to_complete = Some(s);
        if s > 0.0 {
            rep.useful_kio_s = Some(size as f64 / 1024.0 / s);
        }
    }
    let mut verdict = None;
    if let Some(f) = &c.side.finalized {
        let sha = sha256_file(&f.path)?;
        rep.sha256_out = Some(hex(&sha));
        let manifest_sha = c.side.confirmed.as_ref().map(|m| m.file_sha256);
        let (m, e, status, reason) = sha_verdict(sha, manifest_sha, o.expect_sha256);
        rep.sha_match = Some(m);
        rep.expected_match = e;
        verdict = Some((status, reason));
    }
    let blocked = c.side.ingest.receiver().state() == RxState::Error;
    // Sans fichier publié : règle commune avec le runtime de réception (MIG-7c).
    (rep.status, rep.reason) = if let Some((s, r)) = verdict {
        (s.into(), r.into())
    } else {
        fallback_verdict(
            c.side.refusal.as_deref(),
            blocked,
            rep.ingest.symbols,
            rep.ingest.manifests,
            rep.chunks_verified,
        )
    };
    // Le statut dit si le FICHIER est reconstruit ; le motif dit aussi si le temps réel a tenu
    // (un fichier peut être complet malgré des états perdus, grâce à la fontaine).
    if !rep.realtime_held {
        rep.reason = format!(
            "{} ; temps réel NON TENU : {} état(s) perdu(s) ({} abandonné(s), {} jamais vu(s))",
            rep.reason,
            rep.states_lost,
            rep.states_lost - rep.states_never_seen,
            rep.states_never_seen
        );
    }
    rep.peak_rss_bytes = peak_rss().0;
    fs::write(
        report_dir.join("summary.json"),
        serde_json::to_string_pretty(&rep)?,
    )
    .ctx("écriture de summary.json")?;
    Ok(rep)
}

/// File de la lecture anticipée, côté soumission.
struct AheadReader {
    /// Images lues d'avance (enregistrement, plan Y).
    frames: Receiver<(FrameRecord, Vec<u8>)>,
    /// Tampons rendus au lecteur pour réutilisation.
    back: std::sync::mpsc::Sender<Vec<u8>>,
}

/// Image suivante du jeu, plan Y dans `buf` : `Ok(None)` en fin de jeu (ou jeu tronqué, signalé
/// dans `warnings`) ; lignes illisibles et images à décalage invalide sautées et signalées (32
/// avertissements au plus pour elles).
fn read_next(
    reader: &mut CaptureReader,
    buf: &mut Vec<u8>,
    warnings: &mut Vec<String>,
) -> Result<Option<FrameRecord>, CliError> {
    loop {
        let Some(rec) = reader.next_record()? else {
            return Ok(None);
        };
        let rec = match rec {
            Ok(r) => r,
            Err(FrameIssue::BadLine(m)) => {
                if warnings.len() < 32 {
                    warnings.push(m);
                }
                continue;
            }
            Err(e) => {
                warnings.push(format!("jeu tronqué : {e}"));
                return Ok(None);
            }
        };
        match reader.read_luma(&rec, buf) {
            Ok(()) => return Ok(Some(rec)),
            Err(e @ FrameIssue::BadOffset { .. }) => {
                if warnings.len() < 32 {
                    warnings.push(format!("image {} sautée : {e}", rec.rank));
                }
            }
            Err(e) => {
                warnings.push(format!("jeu tronqué : {e}"));
                return Ok(None);
            }
        }
    }
}

fn lat_quantiles(v: &[f64]) -> LatencyInfo {
    if v.is_empty() {
        return LatencyInfo::default();
    }
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let q = |p: f64| s[((s.len() - 1) as f64 * p).round() as usize];
    LatencyInfo {
        n: s.len() as u64,
        mean: s.iter().sum::<f64>() / s.len() as f64,
        p50: q(0.5),
        p95: q(0.95),
        max: s[s.len() - 1],
    }
}

/// Fil consommateur : lit les événements jusqu'à la fermeture du canal (arrêt du pipeline).
fn consume(mut c: Consumer, events: Receiver<RealtimeEvent>) -> Consumer {
    for ev in events {
        if c.error.is_some() {
            continue;
        }
        if let Err(e) = handle(&mut c, ev) {
            c.error = Some(e);
        }
    }
    // Fin : finalisation si complet à la clôture finale.
    c
}

fn handle(c: &mut Consumer, ev: RealtimeEvent) -> Result<(), CliError> {
    match ev {
        RealtimeEvent::Frame(e) => {
            if let Some(ts) = frame_ts(&e) {
                c.t_first.get_or_insert(ts);
                c.last_t = ts;
                for hd in e.frame.headers.iter().flatten() {
                    note_tag(&mut c.tags, hd, ts);
                }
            }
            c.frame(&e)?;
        }
        RealtimeEvent::Abandoned(_) => {}
        RealtimeEvent::State(e) => {
            let st = &e.state;
            let r = &st.report;
            c.states += 1;
            c.blocks_shown += r.blocks as u64;
            c.blocks_decoded += st.blocks.len() as u64;
            c.blocks_per_state = c.blocks_per_state.max(r.blocks as u64);
            let flush = e.closed_by_frame == u64::MAX;
            let t = e.closed_ts.unwrap_or(c.last_t);
            let ti = Instant::now();
            if !c.side.complete {
                let t0 = c.t_first.unwrap_or(t);
                c.side
                    .ingest
                    .receiver_mut()
                    .set_time(u64::try_from(t.saturating_sub(t0) / 1_000_000).unwrap_or(0));
                c.side.ingest.ingest_state(st);
                c.side.confirm_pending()?;
                c.side.ingest.receiver_mut().run_until_idle()?;
                if let Some(m) = &c.side.confirmed {
                    if c.side.verified() >= m.chunk_count {
                        c.side.complete = true;
                        c.t_complete = Some(t);
                        c.complete_at_flush = flush;
                        let rx = c.side.ingest.receiver_mut();
                        rx.run_until_idle()?;
                        c.side.finalized = Some(rx.finalize()?);
                    }
                }
            }
            let ing_ms = ti.elapsed().as_secs_f64() * 1e3;
            c.ingest_ms.push(ing_ms);
            let tried = r.blocks.saturating_sub(r.lost_erased).max(1);
            writeln!(
                c.etats,
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.2},{},{:.2},{:.2},{:.2},{},{:.2},{:.2},{:.2},{:.2},{}",
                r.counter,
                r.epoch,
                st.session.format.code,
                u8::from(st.session.mire()),
                hex(&st.session.tag),
                r.frames,
                r.observed_cells,
                r.data_cells,
                r.reference_agreeing,
                r.blocks,
                r.decoded,
                r.lost_not_converged,
                r.lost_crc,
                r.lost_erased,
                r.rejected_header,
                r.iterations as f64 / tried as f64,
                r.iterations_max,
                r.calib_ms,
                r.deinterleave_ms,
                r.decode_ms,
                u8::from(e.ldpc_capped),
                e.calib_wait_ms,
                e.ldpc_wait_ms,
                e.latency_ms,
                ing_ms,
                if flush {
                    "cloture_finale".to_string()
                } else {
                    e.closed_by_frame.to_string()
                }
            )
            .ctx("écriture de etats.csv")?;
        }
    }
    Ok(())
}

/// Horodatage capteur d'une image.
fn frame_ts(e: &vorqalux_rx::ff1::realtime::FrameEvent) -> Option<i64> {
    e.ts
}

/// Écrit le rapport lisible.
pub fn print(out: &mut dyn Write, r: &RealtimeReport) -> std::io::Result<()> {
    writeln!(out, "fast-decode --realtime : {} ({})", r.status, r.reason)?;
    writeln!(out, "nature : {}", r.nature)?;
    if r.neighbor_eq {
        writeln!(
            out,
            "égaliseur à voisinage : ACTIVÉ (--neighbor-eq, EXPÉRIMENTAL, zones 8 × 5, fenêtre 8 ; \
             son coût est compris dans l'étage d'étalonnage)"
        )?;
    }
    // REC-H-01 : ligne absente au défaut (rapport inchangé).
    if let Some(p) = r.ruler_purity {
        writeln!(
            out,
            "pureté des règles latérales : {p} (--ruler-purity, RECHERCHE ; défaut {})",
            default_ruler_purity()
        )?;
    }
    writeln!(
        out,
        "rejeu ×{} : {} images lues, {} acceptées dont {} retirées (prédites couvertes), {} \
         refusées (file pleine), {} pertes consécutives ; fils front {}, étalonnage {}, LDPC {} ; \
         suivi {} ; recalage une image sur {}",
        r.speed,
        r.frames_read,
        r.accepted,
        r.evicted_predicted_covered,
        r.refused_queue_full,
        r.lost_consecutive,
        r.threads[0],
        r.threads[1],
        r.threads[2],
        r.tracking,
        r.register_every
    )?;
    writeln!(
        out,
        "états : {} clos, {} décodés ; abandonnés : époque {}, avant étalonnage {}, avant LDPC {} ; \
         jamais vus {} ; LDPC plafonné {} ; observations sautées (couvertes) {}",
        r.states_closed,
        r.states_decoded,
        r.abandoned_epoch,
        r.abandoned_before_calibration,
        r.abandoned_before_ldpc,
        r.states_never_seen,
        r.ldpc_capped_states,
        r.observations_skipped_covered
    )?;
    writeln!(
        out,
        "temps réel : {} ({} état(s) perdu(s) : abandonnés + jamais vus)",
        if r.realtime_held { "TENU" } else { "NON TENU" },
        r.states_lost
    )?;
    writeln!(
        out,
        "blocs : {} / {} dans les états décodés ({:.3} % perdus) ; avec les états perdus : \
         {:.3} % perdus ; débit utile {} Kio/s ; SHA-256 {}",
        r.blocks_decoded,
        r.blocks_shown,
        100.0 * r.block_loss_decoded_states,
        100.0 * r.block_loss,
        r.useful_kio_s.map_or("-".into(), |v| format!("{v:.1}")),
        r.sha256_out.clone().unwrap_or_else(|| "-".into())
    )?;
    let l = &r.latency_ms;
    for (n, x) in [
        ("attente d'entrée", &l.input_wait),
        ("front", &l.front),
        ("attente d'étalonnage", &l.calib_wait),
        ("étalonnage", &l.calib),
        ("attente LDPC", &l.ldpc_wait),
        ("LDPC", &l.ldpc),
        ("total par état", &l.state_total),
        ("ingestion", &l.ingest),
    ] {
        writeln!(
            out,
            "  {n} : p50 {:.1} ms, p95 {:.1} ms, max {:.1} ms",
            x.p50, x.p95, x.max
        )?;
    }
    writeln!(
        out,
        "fils occupés (équivalent) : {:.2} ; files max : entrée {}, étalonnage {}, LDPC {}",
        r.busy_threads_equivalent, r.queues[0].max, r.queues[1].max, r.queues[2].max
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Machine fictive : 2 cœurs P à deux fils SMT (classe 1 : fils 0 à 3), 4 cœurs E (classe 0 :
    /// fils 4 à 7).
    fn hybrid() -> Vec<LogicalCpu> {
        let mut v = Vec::new();
        for k in 0..2 {
            for r in 0..2 {
                v.push(LogicalCpu {
                    id: 2 * k + r,
                    class: 1,
                    core: k,
                    smt_rank: r,
                });
            }
        }
        for k in 0..4 {
            v.push(LogicalCpu {
                id: 4 + k,
                class: 0,
                core: 2 + k,
                smt_rank: 0,
            });
        }
        v
    }

    #[test]
    fn explicit_lists_override_the_policy_stage_by_stage() {
        let t = hybrid();
        assert!(ThreadOptions::default().is_neutral());
        let o = ThreadOptions {
            policy: Policy::PCores,
            ldpc: Some(vec![6, 7]),
            ..ThreadOptions::default()
        };
        assert!(!o.is_neutral());
        let p = o.pins(&t, 2, 2);
        assert_eq!(p.front, vec![0, 2]);
        assert_eq!(p.calib, vec![1]);
        assert_eq!(p.ldpc, vec![6, 7]);
        assert!(!p.whole_set);
        // Ensemble de cœurs P avec une liste explicite : un cœur par fil partout.
        let o = ThreadOptions {
            policy: Policy::PCoresSet,
            front: Some(vec![5]),
            ..ThreadOptions::default()
        };
        let p = o.pins(&t, 2, 1);
        assert!(!p.whole_set);
        assert_eq!(p.cpus_for("vq-ff1-front-1"), vec![5]);
        assert_eq!(p.cpus_for("vq-ff1-etalonnage"), vec![1]);
        // Ensemble sans liste : chaque fil sur tous les fils logiques P.
        let p = ThreadOptions {
            policy: Policy::PCoresSet,
            ..ThreadOptions::default()
        }
        .pins(&t, 2, 1);
        assert_eq!(p.cpus_for("vq-ff1-ldpc-0"), vec![0, 1, 2, 3]);
        // Topologie illisible : seules les listes explicites comptent.
        let p = ThreadOptions {
            policy: Policy::PCores,
            calib: Some(vec![0]),
            ..ThreadOptions::default()
        }
        .pins(&[], 2, 2);
        assert!(p.front.is_empty() && p.ldpc.is_empty());
        assert_eq!(p.calib, vec![0]);
        // Priorité seule : pas neutre, aucun cœur.
        let o = ThreadOptions {
            priority: Priority::Above,
            ..ThreadOptions::default()
        };
        assert!(!o.is_neutral());
        assert!(o.pins(&t, 2, 2).is_empty());
    }
}
