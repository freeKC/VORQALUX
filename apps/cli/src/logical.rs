//! `logical FILE --store DIR` : transport LOGIQUE sans optique. Les paquets V1 de la session
//! d'émission (carrousel P0) traversent un modèle de pertes puis le récepteur persistant.
//! Sert aux tests T07 (reprise), T08 (offsets et pertes) et T09 (volume).
//!
//! Aucun résultat de cette commande n'est une mesure optique ni matérielle : tout ce qu'elle
//! imprime est un résultat de simulation logique.

use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

use serde::Serialize;
use vq_phy::Lane;
use vq_rx::Limits;
use vq_sched::packet_sim::SYMBOLS_PER_SECOND;
use vq_sched::{LaneSet, PolicyChoice};
use vq_wire::PacketV1;

use crate::common::{hex, lanes_label, open_tx, peak_rss, CliError, IoCtx, LossModel};
use crate::inspect::cycle_slots;
use crate::rxdrive::{FinalCheck, LaneStats, RxCounters, RxDriver};
use crate::trace::Trace;

/// Paramètres du transport logique.
#[derive(Debug, Clone)]
pub struct LogicalOptions {
    pub file: PathBuf,
    pub store: PathBuf,
    /// Taux moyen de pertes de paquets.
    pub loss: f64,
    /// Longueur moyenne des rafales de pertes (paquets) ; `None` : pertes indépendantes.
    pub burst: Option<f64>,
    pub lanes: LaneSet,
    /// Slots émis par voie avant que le récepteur ne commence à observer (entrée en cours de
    /// cycle).
    pub start_offset: u64,
    pub seed: u64,
    /// Arrêt brutal du processus (`std::process::abort`) dès que ce pourcentage de chunks est
    /// vérifié : aucune fermeture propre, aucun fsync supplémentaire.
    pub kill_at: Option<f64>,
    /// Budget en slots par voie (observés) ; au-delà le run est déclaré incomplet. Sans budget,
    /// le run s'arrête aussi dès que la réception est bloquée (manifeste refusé, session
    /// suspendue) : le carrousel ne pourrait plus rien apporter.
    pub max_slots: Option<u64>,
    /// Threads de décodage du récepteur (0, 1 ou 2). Avec 0, le décodage est synchrone et la
    /// fin est constatée au slot exact (à 16 slots près) ; avec des threads, la boucle de
    /// paquets, qui n'est pas cadencée, continue pendant les décodages.
    pub workers: usize,
    pub trace: Option<PathBuf>,
    /// Mesure le pic de RSS en fin de run (voir `common::peak_rss`).
    pub measure_rss: bool,
    /// Un paquet sur N traverse le mot de code complet (RS(96,60) + CRC) ; 0 : jamais.
    pub wire_every: u64,
    /// Ligne de progression toutes les N secondes murales (0 : jamais).
    pub progress_seconds: f64,
    /// Cadences relatives P0 : à chaque tour, B émet 1 paquet et chaque voie de détail
    /// `hold_b / hold_detail` = 2 paquets (tenues 6/3 à 60 Hz). Sans cette option, toutes les
    /// voies émettent 1 paquet par tour.
    pub p0_rates: bool,
    /// Taille de fichier maximale acceptée par le récepteur (`Limits::max_file_size`) ;
    /// `None` : limite produit par défaut de vq-rx (100 Gio, DOSSIER §6).
    pub max_file_size: Option<u64>,
    /// Ordonnancement d'émission. Défaut : carrousel P0, pour que les commandes exactes des
    /// rapports T08/T09 restent reproductibles (l'émetteur utilise `joint:64`, ADR 0010).
    pub schedule: PolicyChoice,
}

impl LogicalOptions {
    pub fn new(file: PathBuf, store: PathBuf) -> LogicalOptions {
        LogicalOptions {
            file,
            store,
            loss: 0.0,
            burst: None,
            lanes: LaneSet::B_ONLY,
            start_offset: 0,
            seed: 1,
            kill_at: None,
            max_slots: None,
            workers: 0,
            trace: None,
            measure_rss: false,
            wire_every: 32,
            progress_seconds: 0.0,
            p0_rates: false,
            max_file_size: None,
            schedule: PolicyChoice::P0Carousel,
        }
    }
}

/// Ressources du récepteur observées pendant le run (compteurs réels de vq-rx ; pics
/// échantillonnés à chaque `poll`, soit tous les 16 tours).
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct RxResources {
    /// Pic des octets temporaires (segments de symboles et fragments).
    pub peak_temp_disk_bytes: u64,
    /// Pic du nombre de blocs dont l'ensemble (ESI, empreinte) est en RAM (LRU
    /// `tracked_blocks`).
    pub peak_tracked_blocks: u64,
    /// Pic de l'estimation mémoire des structures bornées de vq-rx (`MemoryReport`).
    pub peak_estimated_memory_bytes: u64,
    /// Blocs relus depuis les segments (relectures de segments après éviction du suivi).
    pub block_loads: u64,
    /// Relectures de l'index des fragments persistés d'un bloc.
    pub fragment_index_loads: u64,
    pub tracker_evictions: u64,
    pub fragments_persisted: u64,
}

/// Rapport du transport logique.
#[derive(Debug, Clone, Serialize)]
pub struct LogicalReport {
    pub mode: String,
    pub source: String,
    /// Ordonnancement d'émission (`PolicyChoice::name`).
    pub schedule: String,
    /// Vrai pour le carrousel P0 de référence.
    pub reference_p0: bool,
    /// Durée du run au rythme P0 (`slots_per_lane / 180`), si `p0_rates`.
    pub p0_rate_seconds: Option<f64>,
    /// Minimum théorique C·K / 157,5 symboles/s (toutes voies au rythme P0).
    pub min_seconds_ck: f64,
    pub rx_resources: RxResources,
    pub file_size: u64,
    pub chunk_count: u32,
    pub k: u32,
    pub r: u32,
    pub manifest_id: String,
    pub lanes: String,
    pub loss: f64,
    pub burst: Option<f64>,
    pub seed: u64,
    pub start_offset: u64,
    /// Slots d'un cycle complet par voie (sans perte).
    pub cycle_slots: u64,
    /// Tours observés jusqu'à la fin (ou jusqu'au budget). Un tour = un slot de chaque voie,
    /// ou, avec `p0_rates`, un slot de B et deux slots de chaque voie de détail : c'est alors un
    /// slot de B, soit 1/180 s au rythme nominal P0 à 60 Hz.
    pub slots_per_lane: u64,
    pub p0_rates: bool,
    pub packets_sent: u64,
    pub packets_lost: u64,
    /// Paquets passés par le mot de code complet RS + CRC.
    pub packets_via_wire: u64,
    pub lanes_stats: Vec<LaneStats>,
    pub rx: RxCounters,
    pub resumed: bool,
    pub verified_at_resume: u32,
    /// Octets des chunks déjà vérifiés au lancement (reprise), non transportés par ce run.
    pub verified_bytes_at_resume: u64,
    pub verified_chunks: u32,
    pub verified_bytes: u64,
    pub complete: bool,
    pub final_file: Option<FinalCheck>,
    /// SHA-256 du fichier source calculé par la préparation de l'émetteur.
    pub source_sha256: String,
    pub sha_match: Option<bool>,
    pub prepare_seconds: f64,
    /// Durée murale de la boucle de transport (hors préparation).
    pub transfer_seconds: f64,
    /// Octets vérifiés PENDANT ce run (hors chunks conservés d'une reprise) / durée murale de
    /// transport : débit de la simulation logique sur cette machine, pas un débit optique.
    /// `null` si aucun paquet n'a été émis (session déjà complète) : rien n'a été mesuré.
    pub logical_bytes_per_s: Option<f64>,
    pub peak_rss_bytes: Option<u64>,
    pub rss_method: Option<String>,
    pub store_bytes: u64,
    /// PASS, FAIL, INCOMPLETE (budget épuisé), REFUSED (manifeste refusé par le récepteur) ou
    /// SUSPENDED (session suspendue).
    pub status: String,
    /// Motif de l'arrêt quand la réception ne pouvait plus progresser (REFUSED, SUSPENDED).
    pub blocked_reason: Option<String>,
}

/// Exécute le transport logique. `out` reçoit les lignes de progression.
pub fn run(opts: &LogicalOptions, out: &mut dyn Write) -> Result<LogicalReport, CliError> {
    if opts.lanes.is_empty() {
        return Err(CliError::Usage("aucune voie".into()));
    }
    let mut loss = LossModel::new(opts.loss, opts.burst, opts.seed).map_err(CliError::Usage)?;
    let mut trace = Trace::open(opts.trace.as_deref(), "logical", "P0", opts.seed)?;

    let t_prep = Instant::now();
    let mut tx = open_tx(&opts.file, opts.schedule)?;
    let prepare_seconds = t_prep.elapsed().as_secs_f64();
    let manifest_id = *tx.manifest_id();
    let file_size = tx.manifest().file_size;
    let source_sha = tx.manifest().file_sha256;
    let g = *tx.geometry();
    let cycle = cycle_slots(g.chunk_count(), g.k(), g.repair_count());

    let mut limits = Limits {
        worker_threads: opts.workers,
        ..Limits::default()
    };
    if let Some(max) = opts.max_file_size {
        limits.max_file_size = max;
    }
    let mut driver = RxDriver::open(&opts.store, limits, Some(manifest_id))?;
    let verified_bytes_at_resume = if driver.resumed {
        driver.rx.snapshot().verified_bytes
    } else {
        0
    };
    let mut start = trace.record("start");
    start.size = Some(file_size);
    start.expected_sha256 = Some(hex(&source_sha));
    start.verified_chunks = Some(driver.verified_at_resume);
    start.reason = Some(format!(
        "transport logique : voies {}, pertes {} {}, offset {}, reprise {}",
        lanes_label(opts.lanes),
        opts.loss,
        opts.burst.map_or("indépendantes".to_string(), |l| format!(
            "en rafales de {l} paquets"
        )),
        opts.start_offset,
        driver.resumed
    ));
    trace.write(&start)?;
    if driver.resumed {
        let mut r = trace.record("resume");
        r.verified_chunks = Some(driver.verified_at_resume);
        trace.write(&r)?;
        writeln!(
            out,
            "[simulation logique] reprise : {}/{} chunks vérifiés conservés",
            driver.verified_at_resume,
            g.chunk_count()
        )
        .ctx("sortie standard")?;
    }

    // Relevé initial de l'entonnoir (avant le premier paquet) : les débits globaux couvrent
    // toute la fenêtre de transport. Transport logique : champs PHY à `null`.
    if !driver.is_complete() {
        let snap = driver.rx.snapshot();
        let mut r = trace.record("progress");
        r.packets_valid = Some(0);
        r.unique_symbols = Some(snap.counters.symbols_unique);
        r.duplicate_symbols = Some(snap.counters.symbols_duplicate);
        r.verified_bytes = Some(snap.verified_bytes);
        r.partial_chunks = Some(snap.chunks.partial);
        r.verified_chunks = Some(snap.chunks.verified);
        r.disk_temp_bytes = Some(snap.temp_disk_bytes);
        r.funnel = Some(driver.funnel(&snap, None));
        trace.write(&r)?;
    }

    // Entrée en cours de cycle : l'émetteur diffusait déjà, le récepteur n'a rien vu.
    for lane in opts.lanes.iter() {
        let per_round = if opts.p0_rates && lane != Lane::B {
            2
        } else {
            1
        };
        for _ in 0..opts.start_offset * per_round {
            tx.next_packet(lane)?;
        }
    }

    let t0 = Instant::now();
    let mut last_progress = Instant::now();
    let mut slots = 0u64;
    let mut sent = 0u64;
    let mut lost = 0u64;
    let mut via_wire = 0u64;
    let chunk_count = g.chunk_count();
    let kill_threshold = opts
        .kill_at
        .map(|pct| ((pct / 100.0) * f64::from(chunk_count)).ceil().max(1.0) as u32);
    let mut complete = driver.is_complete();
    let mut blocked = if complete { None } else { driver.blocked() };
    let mut res = RxResources::default();
    while !complete && blocked.is_none() {
        if opts.max_slots.is_some_and(|m| slots >= m) {
            break;
        }
        slots += 1;
        for lane in opts.lanes.iter() {
            let per_round = if opts.p0_rates && lane != Lane::B {
                2
            } else {
                1
            };
            for _ in 0..per_round {
                let p = tx.next_packet(lane)?;
                sent += 1;
                if loss.lost() {
                    lost += 1;
                    continue;
                }
                let p = if opts.wire_every > 0 && sent % opts.wire_every == 0 {
                    via_wire += 1;
                    let (q, _) = PacketV1::from_wire(&p.try_to_wire()?, &[]).map_err(|e| {
                        CliError::Other(format!("mot de code sans erreur rejeté : {e}"))
                    })?;
                    q
                } else {
                    p
                };
                driver.ingest(lane, &p)?;
            }
        }
        // Le récepteur avance ses décodages par lots : un poll tous les 16 slots suffit à ne
        // jamais laisser de file de blocs prêts s'allonger (budget de 2 décodages par appel).
        if slots % 16 == 0 {
            driver
                .rx
                .set_time(u64::try_from(t0.elapsed().as_millis()).unwrap_or(u64::MAX));
            driver.rx.poll()?;
            // Pas d'instantané complet ici (carte, manifeste, compteurs clonés) : ce relevé
            // a lieu tous les 16 slots, seul l'octet de disque temporaire est utile.
            res.peak_temp_disk_bytes = res.peak_temp_disk_bytes.max(driver.rx.temp_disk_bytes());
            let mem = driver.rx.memory_report();
            res.peak_tracked_blocks = res.peak_tracked_blocks.max(mem.tracked_blocks);
            res.peak_estimated_memory_bytes =
                res.peak_estimated_memory_bytes.max(mem.estimated_bytes);
            let (verified, _) = driver.verified();
            if let Some(th) = kill_threshold {
                if verified >= th {
                    writeln!(
                        out,
                        "[simulation logique] --kill-at atteint : {verified}/{chunk_count} chunks vérifiés, arrêt brutal du processus"
                    )
                    .ctx("sortie standard")?;
                    out.flush().ctx("sortie standard")?;
                    trace.flush()?;
                    // Arrêt sans destructeurs ni fermeture du récepteur : simule un crash.
                    std::process::abort();
                }
            }
            complete = driver.is_complete();
            if !complete {
                blocked = driver.blocked();
            }
            if opts.progress_seconds > 0.0
                && last_progress.elapsed().as_secs_f64() >= opts.progress_seconds
            {
                last_progress = Instant::now();
                let snap = driver.rx.snapshot();
                writeln!(
                    out,
                    "[simulation logique] slot {slots}/voie : {}/{} chunks vérifiés, {} octets vérifiés",
                    snap.chunks.verified, chunk_count, snap.verified_bytes
                )
                .ctx("sortie standard")?;
                out.flush().ctx("sortie standard")?;
                let mut r = trace.record("progress");
                r.sim_time_ns = None;
                r.packets_valid = Some(sent - lost);
                r.unique_symbols = Some(snap.counters.symbols_unique);
                r.duplicate_symbols = Some(snap.counters.symbols_duplicate);
                r.verified_bytes = Some(snap.verified_bytes);
                r.partial_chunks = Some(snap.chunks.partial);
                r.verified_chunks = Some(snap.chunks.verified);
                r.disk_temp_bytes = Some(snap.temp_disk_bytes);
                r.funnel = Some(driver.funnel(&snap, None));
                trace.write(&r)?;
            }
        }
    }
    let final_file = driver.finish()?;
    let transfer_seconds = t0.elapsed().as_secs_f64();
    let snap = driver.rx.snapshot();
    {
        let c = driver.rx.counters();
        res.block_loads = c.block_loads;
        res.fragment_index_loads = c.fragment_index_loads;
        res.tracker_evictions = c.tracker_evictions;
        res.fragments_persisted = c.fragments_persisted;
    }
    let sha_match = final_file
        .as_ref()
        .map(|f| f.sha256 == hex(&source_sha) && f.manifest_sha256 == hex(&source_sha));
    let complete = final_file.is_some();
    let status = match (sha_match, &blocked) {
        (Some(true), _) => "PASS",
        (Some(false), _) => "FAIL",
        (None, Some(b)) => b.status(),
        (None, None) => "INCOMPLETE",
    };
    let (rss, method) = if opts.measure_rss {
        let (v, m) = peak_rss();
        (v, Some(m.to_string()))
    } else {
        (None, None)
    };
    let mut end = trace.record(if status == "PASS" { "complete" } else { "fail" });
    end.packets_valid = Some(sent - lost);
    end.unique_symbols = Some(snap.counters.symbols_unique);
    end.duplicate_symbols = Some(snap.counters.symbols_duplicate);
    end.verified_bytes = Some(snap.verified_bytes);
    end.verified_chunks = Some(snap.chunks.verified);
    end.partial_chunks = Some(snap.chunks.partial);
    end.rss_bytes = rss;
    end.disk_temp_bytes = Some(snap.temp_disk_bytes);
    end.size = Some(file_size);
    end.expected_sha256 = Some(hex(&source_sha));
    end.actual_sha256 = final_file.as_ref().map(|f| f.sha256.clone());
    end.status = Some(if status == "PASS" { "PASS" } else { "FAIL" }.into());
    end.funnel = Some(driver.funnel(&snap, None));
    if !complete {
        end.reason = Some(match &blocked {
            Some(b) => b.reason().to_string(),
            None => format!("budget de {slots} slots par voie épuisé"),
        });
    }
    trace.write(&end)?;
    trace.flush()?;
    Ok(LogicalReport {
        mode: "logical".into(),
        source: "simulation logique (pas de canal optique, pas de matériel)".into(),
        schedule: opts.schedule.name(),
        reference_p0: opts.schedule.is_reference_p0(),
        p0_rate_seconds: opts.p0_rates.then(|| slots as f64 / 180.0),
        min_seconds_ck: f64::from(chunk_count) * f64::from(g.k()) / SYMBOLS_PER_SECOND,
        rx_resources: res,
        file_size,
        chunk_count,
        k: g.k(),
        r: g.repair_count(),
        manifest_id: hex(&manifest_id),
        lanes: lanes_label(opts.lanes),
        loss: opts.loss,
        burst: opts.burst,
        seed: opts.seed,
        start_offset: opts.start_offset,
        cycle_slots: cycle,
        slots_per_lane: slots,
        p0_rates: opts.p0_rates,
        packets_sent: sent,
        packets_lost: lost,
        packets_via_wire: via_wire,
        lanes_stats: opts
            .lanes
            .iter()
            .map(|l| driver.lanes[l.index()].clone())
            .collect(),
        rx: RxCounters::of(&driver.rx),
        resumed: driver.resumed,
        verified_at_resume: driver.verified_at_resume,
        verified_bytes_at_resume,
        verified_chunks: snap.chunks.verified,
        verified_bytes: snap.verified_bytes,
        complete,
        final_file,
        source_sha256: hex(&source_sha),
        sha_match,
        prepare_seconds,
        transfer_seconds,
        logical_bytes_per_s: (sent > 0 && transfer_seconds > 0.0).then(|| {
            snap.verified_bytes.saturating_sub(verified_bytes_at_resume) as f64 / transfer_seconds
        }),
        peak_rss_bytes: rss,
        rss_method: method,
        store_bytes: crate::common::dir_size(&opts.store),
        status: status.into(),
        blocked_reason: blocked.map(|b| b.reason().to_string()),
    })
}
