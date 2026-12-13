//! Commande `realtime` : le PIPELINE TEMPS RÉEL du récepteur FF1 (`vq_fast::ff1::Ff1Realtime`,
//! ADR 0012 D6, lot L8a) sur les images d'un jeu `vqlab-capture-1` REJOUÉES EN BOUCLE au rythme du
//! capteur (horodatages du jeu, × `--speed`), pendant `--seconds` secondes de rejeu.
//!
//! - Fils : F fils de front, 1 d'étalonnage, L LDPC (`--front-threads`, `--ldpc-threads`), files
//!   bornées (`--input-queue`, `--calib-queue`, `--ldpc-queue`), dégradation graduée (1) à (4)
//!   de D6 (`--no-degrade` pour la couper), suivi des marqueurs et recalage amorti
//!   (`--no-tracking`, `--register-every N`) : réglages par défaut = `RealtimeConfig::default()`.
//! - `--neighbor-eq` (EXPÉRIMENTAL, lot L8c) : égaliseur à voisinage aveugle avant l'étalonnage
//!   (`vq_fast::ff1::neighbor`, réglages du prototype) ; son coût tombe dans l'étage
//!   d'étalonnage (retard `calib`, occupation du fil `vq-ff1-etalonnage`).
//! - Affinités par étage (Android, Linux) : `--affinity-front`, `--affinity-calib`,
//!   `--affinity-ldpc` (SPEC comme `--affinity` : `c2`, `cpu:4,5`…), posées au démarrage de chaque
//!   fil du pipeline (`RealtimeConfig::on_thread_start`) ; `--affinity-submit` pour le fil qui
//!   soumet les images (la « caméra »). Un épinglage refusé est compté : `epinglage_resume.ok =
//!   false`, code de retour 5.
//! - Soumission : `Ff1Realtime::submit` (copie du plan Y dans un tampon recyclé, jamais
//!   d'attente) ; rangs consécutifs d'un tour à l'autre (la règle (1) voit un flux continu) ;
//!   horodatages continus. La PREMIÈRE image est soumise et traitée avant le départ de l'horloge
//!   (l'amorçage, une fois par session, n'est pas un coût par image).
//! - Jointure des tours : le compteur d'état recule de toute la longueur de l'extrait ; le recul
//!   toléré est ramené à [`BACK_TOLERANCE_LOOP`] états pour que le récepteur ouvre une nouvelle
//!   époque (sinon les états du tour suivant seraient jetés comme observations en retard) ; les
//!   états ouverts à la jointure sont abandonnés par changement d'époque (`abandoned_epoch`,
//!   compté à part, hors « états perdus ») et l'étalonnage aveugle repart à chaque tour.
//! - Compteurs : ceux de `vorqalux-lab fast-decode --realtime` (mêmes noms de champs) : images
//!   soumises, acceptées, retirées (prédites couvertes), refusées, pertes consécutives ; états
//!   clos, décodés, abandonnés par cause, jamais vus, perdus ; temps réel tenu ; blocs ; retards
//!   par étage (copie, attente d'entrée, front, étalonnage, LDPC, total par état) ; files ; fils.
//!   L'ingestion `vq-rx` n'est pas faite ici (commande `ingest`).
//!
//! - `--single-pass` (ACC-02) : l'extrait est soumis UNE fois, à la cadence de ses horodatages,
//!   sans boucle ni jointure (recul toléré par défaut du récepteur, aucune époque ouverte par
//!   le banc) : la politique de saut d'une session mêlée garde son état d'un bout à l'autre,
//!   comme en réception. Sans `--seconds`, tout l'extrait ; avec, au plus S secondes. Le JSON
//!   publie en plus `politique_de_saut` : compteurs du pipeline (`type_skipped`,
//!   `type_excluded`, rangées sans type, observations d'un autre type) et, par type, états
//!   décodés, sautés (états distincts et images × états), blocs, itérations LDPC, états à
//!   itérations plafonnées, LDPC. `--no-skip-policy` coupe la politique (active par défaut,
//!   `RealtimeConfig::default`) ; le bloc `politique_de_saut` est alors publié aussi.
//!
//! REJEU : sur un PC ou un téléphone, des images enregistrées (synthétiques ou filmées) ; ni
//! caméra en marche, ni application au premier plan (`adb shell`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use vq_fast::ff1::front::TypeDropCause;
use vq_fast::ff1::realtime::{Latency, QueueStats};
use vq_fast::ff1::{
    Ff1CodeSet, Ff1Realtime, FramePlane, RealtimeConfig, RealtimeEvent, TrackingOptions,
};

use crate::capture::{read_meta, read_records, Luma};
use crate::sys::{self, Affinity, Topology};
use crate::util::{Range, Summary};

/// Réglages de la commande.
#[derive(Clone, Debug)]
pub struct RtOpts {
    /// Jeu de capture.
    pub capture: PathBuf,
    /// Plage d'images.
    pub frames: Option<Range>,
    /// Facteur d'accélération (2 : images deux fois plus rapprochées).
    pub speed: f64,
    /// Durée du rejeu (s, horloge murale).
    pub seconds: f64,
    /// Fils de front.
    pub front_threads: usize,
    /// Fils LDPC.
    pub ldpc_threads: usize,
    /// File d'entrée (images).
    pub input_queue: usize,
    /// File d'étalonnage (états).
    pub calib_queue: usize,
    /// File LDPC (états).
    pub ldpc_queue: usize,
    /// Suivi des marqueurs.
    pub tracking: bool,
    /// Recalage une image sur N.
    pub register_every: u32,
    /// Dégradation graduée (2) à (4).
    pub degrade: bool,
    /// Plafond d'itérations de la règle (3).
    pub capped_iterations: u32,
    /// Affinités : front, étalonnage, LDPC, soumission.
    pub affinity: [Affinity; 4],
    /// Codes expérimentaux.
    pub experimental: bool,
    /// Égaliseur à voisinage (EXPÉRIMENTAL, lot L8c).
    pub neighbor_eq: bool,
    /// Une seule passe de l'extrait, sans boucle (ACC-02).
    pub single_pass: bool,
    /// Politique de saut d'une session mêlée (active par défaut, comme en réception).
    pub skip_policy: bool,
}

/// Recul du compteur toléré pendant le rejeu en boucle (au-delà : nouvelle époque).
pub const BACK_TOLERANCE_LOOP: u32 = 4;

/// Plan d'épinglage des fils du pipeline et résultats (posé avant le démarrage).
struct PinPlan {
    front: Vec<usize>,
    calib: Vec<usize>,
    ldpc: Vec<usize>,
    results: Vec<(String, Option<usize>, Result<(), String>)>,
}

static PLAN: Mutex<Option<PinPlan>> = Mutex::new(None);

/// Appelée au démarrage de chaque fil du pipeline (`RealtimeConfig::on_thread_start`).
fn pin_hook(name: &str) {
    let mut g = PLAN.lock().unwrap_or_else(|e| e.into_inner());
    let Some(plan) = g.as_mut() else {
        return;
    };
    let k = name
        .rsplit('-')
        .next()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(0);
    let list = if name.contains("front") {
        &plan.front
    } else if name.contains("ldpc") {
        &plan.ldpc
    } else {
        &plan.calib
    };
    if list.is_empty() {
        return;
    }
    let cpu = list[k % list.len()];
    let r = sys::pin_current_thread(cpu);
    plan.results.push((name.to_string(), Some(cpu), r));
}

fn lat(l: &Latency) -> Value {
    let r = |x: f64| (x * 1000.0).round() / 1000.0;
    json!({"n": l.n, "mean": r(l.mean()), "p50": r(l.quantile(0.5)), "p95": r(l.quantile(0.95)), "max": r(l.max)})
}

fn queue(capacity: usize, q: &QueueStats) -> Value {
    json!({"capacity": capacity, "max": q.max, "mean": (q.mean() * 1000.0).round() / 1000.0})
}

/// Comptes par type (ACC-02).
#[derive(Default)]
struct TypeCount {
    states: u64,
    blocks_shown: u64,
    blocks_decoded: u64,
    iterations: u64,
    capped: u64,
    ldpc_ms: f64,
    skipped_frames: u64,
    skipped: BTreeSet<u64>,
    excluded_frames: u64,
    excluded: BTreeSet<u64>,
}

/// Comptes du fil consommateur.
#[derive(Default)]
struct Consumed {
    frames: u64,
    frames_locked: u64,
    frames_out_of_order: u64,
    states: u64,
    blocks_shown: u64,
    blocks_decoded: u64,
    blocks_per_state: u64,
    abandoned_events: u64,
    /// (époque, compteur, décodé) dans l'ordre de clôture (2¹⁶ au plus).
    closed: Vec<(u32, u32, bool)>,
    /// Par type (`c2:3`…) : états décodés et écartés (ACC-02).
    types: BTreeMap<String, TypeCount>,
}

fn consume(events: Receiver<RealtimeEvent>) -> Consumed {
    let mut c = Consumed::default();
    let mut last: Option<u64> = None;
    for ev in events {
        match ev {
            RealtimeEvent::Frame(f) => {
                c.frames += 1;
                c.frames_locked += u64::from(f.frame.locked);
                if last.is_some_and(|l| f.frame.index <= l) {
                    c.frames_out_of_order += 1;
                }
                last = Some(f.frame.index);
                for d in &f.frame.type_drops {
                    let t = c.types.entry(d.kind.to_string()).or_default();
                    if d.cause == TypeDropCause::Skipped {
                        t.skipped_frames += 1;
                        t.skipped.insert(d.pos);
                    } else {
                        t.excluded_frames += 1;
                        t.excluded.insert(d.pos);
                    }
                }
            }
            RealtimeEvent::State(s) => {
                let r = &s.state.report;
                c.states += 1;
                c.blocks_shown += r.blocks as u64;
                c.blocks_decoded += s.state.blocks.len() as u64;
                c.blocks_per_state = c.blocks_per_state.max(r.blocks as u64);
                let t = c
                    .types
                    .entry(s.state.session.kind().to_string())
                    .or_default();
                t.states += 1;
                t.blocks_shown += r.blocks as u64;
                t.blocks_decoded += s.state.blocks.len() as u64;
                t.iterations += r.iterations;
                t.capped += u64::from(s.ldpc_capped);
                t.ldpc_ms += r.decode_ms;
                if c.closed.len() < 1 << 16 {
                    c.closed.push((r.epoch, r.counter, true));
                }
            }
            RealtimeEvent::Abandoned(a) => {
                c.abandoned_events += 1;
                if c.closed.len() < 1 << 16 {
                    c.closed.push((a.epoch, a.counter, false));
                }
            }
        }
    }
    c
}

/// Exécute la commande ; rend (JSON, texte).
pub fn run(o: &RtOpts, topo: &Topology) -> Result<(Value, String), String> {
    if !(o.speed.is_finite() && o.speed > 0.0) {
        return Err(format!("--speed {} : facteur positif exigé", o.speed));
    }
    let meta = read_meta(&o.capture)?;
    let recs = read_records(&o.capture, &meta, o.frames)?;
    if recs.len() < 2 {
        return Err("au moins deux images exigées".into());
    }
    let mut l = Luma::open(&o.capture, &meta)?;
    let mut planes = Vec::with_capacity(recs.len());
    for r in &recs {
        let mut b = Vec::new();
        l.read(r, &mut b)?;
        planes.push(b);
    }
    // Instants capteur relatifs dans le jeu ; période = médiane des écarts.
    let ts0 = recs[0].ts.unwrap_or(0);
    let period_ns: i64 = {
        let mut d: Vec<i64> = recs
            .windows(2)
            .filter_map(|w| Some(w[1].ts? - w[0].ts?))
            .filter(|&d| d > 0)
            .collect();
        d.sort_unstable();
        d.get(d.len() / 2).copied().unwrap_or(33_333_333)
    };
    let rel: Vec<i64> = recs
        .iter()
        .enumerate()
        .map(|(k, r)| r.ts.map_or(k as i64 * period_ns, |t| t - ts0))
        .collect();
    let loop_ns = rel[rel.len() - 1] + period_ns;

    let codes = if o.experimental {
        Ff1CodeSet::WithExperimental
    } else {
        Ff1CodeSet::Decided
    };
    let mut cfg = RealtimeConfig {
        front_threads: o.front_threads,
        ldpc_threads: o.ldpc_threads,
        input_queue: o.input_queue.max(1),
        calib_queue: o.calib_queue.max(1),
        ldpc_queue: o.ldpc_queue.max(1),
        degrade: o.degrade,
        ldpc_capped_iterations: o.capped_iterations.max(1),
        on_thread_start: Some(pin_hook),
        ..RealtimeConfig::default()
    };
    cfg.receiver.codes = codes;
    cfg.receiver.skip_policy = o.skip_policy;
    // Rejeu en boucle : à chaque jointure le compteur recule de toute la longueur de l'extrait
    // (17 états pour 26 images en tenue 6, 13 en tenue 8) ; avec le recul toléré par défaut
    // (16), les états du tour suivant seraient pris pour des observations en retard et jetés.
    // Un recul de plus de BACK_TOLERANCE_LOOP états ouvre donc une nouvelle époque (un flux
    // réel ne recule pas de plus d'un ou deux états). Une seule passe (ACC-02) : aucune
    // jointure, recul toléré par défaut du récepteur.
    if !o.single_pass {
        cfg.receiver.back_tolerance = BACK_TOLERANCE_LOOP;
    }
    cfg.receiver.front.tracking = if o.tracking {
        TrackingOptions::enabled()
    } else {
        TrackingOptions::default()
    };
    cfg.receiver.front.register_every = o.register_every.max(1);
    cfg.receiver.neighbor_eq = o.neighbor_eq.then(vq_fast::ff1::NeighborEqConfig::default);
    *PLAN.lock().unwrap_or_else(|e| e.into_inner()) = Some(PinPlan {
        front: o.affinity[0].cpus.clone(),
        calib: o.affinity[1].cpus.clone(),
        ldpc: o.affinity[2].cpus.clone(),
        results: Vec::new(),
    });
    let submit_cpu = o.affinity[3].cpu_for(0);
    let submit_pin = submit_cpu.map(sys::pin_current_thread);
    let therm_before = sys::thermal_snapshot();
    let freq_before = sys::freq_snapshot(topo);

    let mut rt = Ff1Realtime::start(cfg)?;
    let events = rt
        .take_events()
        .ok_or("canal des événements indisponible")?;
    let (w, h) = (meta.width, meta.height);
    let consumer = std::thread::Builder::new()
        .name("vqbench-consommateur".into())
        .spawn(move || consume(events))
        .map_err(|e| format!("fil consommateur : {e}"))?;
    let n = recs.len() as u64;
    let submit = |rt: &Ff1Realtime, i: u64| {
        let k = (i % n) as usize;
        let lap = (i / n) as i64;
        rt.submit(FramePlane {
            luma: &planes[k],
            width: w,
            height: h,
            row_stride: w,
            index: i,
            ts: Some(ts0 + lap * loop_ns + rel[k]),
            dropped_before: if lap == 0 { recs[k].dropped_before } else { 0 },
        })
    };
    // Amorçage hors horloge : la première image est soumise et traitée avant le départ.
    let t_boot = Instant::now();
    submit(&rt, 0);
    while rt.stats().frames_processed < 1 && t_boot.elapsed() < Duration::from_secs(120) {
        std::thread::sleep(Duration::from_millis(2));
    }
    let boot_ms = t_boot.elapsed().as_secs_f64() * 1e3;
    let mut lateness = Vec::new();
    let t0 = Instant::now();
    let mut i = 1u64;
    loop {
        let lap = (i / recs.len() as u64) as i64;
        let k = (i % recs.len() as u64) as usize;
        // Instant de rejeu de l'image i (la première image, déjà soumise, est l'origine).
        let sensor = lap * loop_ns + rel[k] - rel[0];
        if o.single_pass && i >= n {
            break;
        }
        let due = Duration::from_secs_f64(sensor as f64 * 1e-9 / o.speed);
        if due.as_secs_f64() > o.seconds {
            break;
        }
        let now = t0.elapsed();
        if due > now {
            std::thread::sleep(due - now);
        }
        lateness.push((t0.elapsed().as_secs_f64() - due.as_secs_f64()).max(0.0) * 1e3);
        submit(&rt, i);
        i += 1;
    }
    let replay_s = t0.elapsed().as_secs_f64();
    let t_drain = Instant::now();
    let st = rt.finish();
    let drain_s = t_drain.elapsed().as_secs_f64();
    let c = consumer
        .join()
        .map_err(|_| "fil consommateur : panique".to_string())?;
    let pins = PLAN
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .map(|p| p.results)
        .unwrap_or_default();

    let wall = st.wall_s.max(1e-9);
    let busy: Vec<Value> = st
        .threads
        .iter()
        .map(|t| json!({"name": t.name, "busy_s": t.busy_s, "busy_fraction": t.busy_s / wall}))
        .collect();
    let busy_eq: f64 = st.threads.iter().map(|t| t.busy_s / wall).sum();
    let states_lost = st.states_lost();
    let held = states_lost == 0 && !st.worker_panicked;
    let shown_all = c.blocks_shown + (states_lost + st.states_undecodable) * c.blocks_per_state;
    let block_loss = if shown_all > 0 {
        1.0 - c.blocks_decoded as f64 / shown_all as f64
    } else {
        0.0
    };
    let pin_failures = pins.iter().filter(|p| p.2.is_err()).count()
        + usize::from(matches!(submit_pin, Some(Err(_))));
    let pin_rows: Vec<Value> = pins
        .iter()
        .map(|(n, cpu, r)| {
            json!({"fil": n, "coeur": cpu, "epinglage": match r {
                Ok(()) => "effectif".to_string(),
                Err(e) => format!("échec : {e}"),
            }})
        })
        .collect();
    let lateness_s = Summary::of(&lateness);
    let laps = i as f64 / recs.len() as f64;
    let mut j = json!({
        "nature": "REJEU CADENCÉ en boucle d'images enregistrées dans le pipeline temps réel Ff1Realtime (images synthétiques : SIMULATION ; rafale filmée : REJEU d'images réelles) ; ni caméra en marche, ni application au premier plan",
        "parametres": {
            "capture_images": recs.len(),
            "plage": o.frames.map(|r| r.text()),
            "speed": o.speed,
            "seconds": o.seconds,
            "threads": [o.front_threads, 1, o.ldpc_threads],
            "input_queue": cfg.input_queue,
            "calib_queue": cfg.calib_queue,
            "ldpc_queue": cfg.ldpc_queue,
            "tracking": o.tracking,
            "register_every": o.register_every.max(1),
            "egaliseur_voisinage": o.neighbor_eq,
            "degrade": o.degrade,
            "capped_iterations": cfg.ldpc_capped_iterations,
            "periode_ms": period_ns as f64 / 1e6,
            "recul_tolere_etats": cfg.receiver.back_tolerance,
            "tour_ms": loop_ns as f64 / 1e6,
        },
        "affinites": {
            "front": o.affinity[0].json(topo),
            "etalonnage": o.affinity[1].json(topo),
            "ldpc": o.affinity[2].json(topo),
            "soumission": o.affinity[3].json(topo),
        },
        "epinglage": pin_rows,
        "epinglage_soumission": match &submit_pin {
            None => json!("aucun"),
            Some(Ok(())) => json!("effectif"),
            Some(Err(e)) => json!(format!("échec : {e}")),
        },
        "epinglage_resume": {
            "demande": o.affinity.iter().any(|a| !a.cpus.is_empty()),
            "echecs": pin_failures,
            "ok": pin_failures == 0,
            "note": "un fil épinglé avec succès sur un seul cœur ne peut pas migrer (masque imposé par le noyau) ; le banc ne relève pas le cœur de chaque image dans le pipeline",
        },
        "amorcage_ms": (boot_ms * 1000.0).round() / 1000.0,
        "tours_du_jeu": (laps * 100.0).round() / 100.0,
        "replay_wall_s": replay_s,
        "drain_s": drain_s,
        "submitted": st.submitted,
        "accepted": st.accepted,
        "refused_queue_full": st.refused_queue_full,
        "evicted_predicted_covered": st.evicted_predicted_covered,
        "lost_consecutive": st.lost_consecutive,
        "refused_invalid": st.refused_invalid,
        "frames_processed": st.frames_processed,
        "frames_locked": c.frames_locked,
        "frame_events_out_of_order": c.frames_out_of_order,
        "observations_skipped_covered": st.observations_skipped_covered,
        "frames_all_skipped": st.frames_all_skipped,
        "states_closed": st.states_closed,
        "states_decoded": st.states_output,
        "states_undecodable": st.states_undecodable,
        "abandoned_epoch": st.abandoned_epoch,
        "abandoned_before_calibration": st.abandoned_before_calibration,
        "abandoned_before_ldpc": st.abandoned_before_ldpc,
        "states_never_seen": st.states_never_seen,
        "states_lost": states_lost,
        "realtime_held": held,
        "ldpc_capped_states": st.ldpc_capped_states,
        "forced_closes": st.forced_closes,
        "blocks_per_state": c.blocks_per_state,
        "blocks_shown": c.blocks_shown,
        "blocks_decoded": c.blocks_decoded,
        "block_loss": block_loss,
        "latency_ms": {
            "copy": lat(&st.copy_ms),
            "input_wait": lat(&st.input_wait_ms),
            "front": lat(&st.front_ms),
            "front_order_wait": lat(&st.order_wait_ms),
            "calib_wait": lat(&st.calib_wait_ms),
            "calib": lat(&st.calib_ms),
            "ldpc_wait": lat(&st.ldpc_wait_ms),
            "ldpc": lat(&st.ldpc_ms),
            "state_total": lat(&st.state_latency_ms),
            "submit_lateness": lateness_s.json(),
        },
        "queues": [
            queue(cfg.input_queue, &st.input_queue),
            queue(cfg.calib_queue, &st.calib_queue),
            queue(cfg.ldpc_queue, &st.ldpc_queue),
        ],
        "thread_busy": busy,
        "busy_threads_equivalent": busy_eq,
        "tracking_counts": [st.tracking.tracked, st.tracking.full_not_locked, st.tracking.full_control,
            st.tracking.full_lost, st.tracking.full_incoherent, st.tracking.tracked_three],
        "worker_panicked": st.worker_panicked,
        "etats_clos_ordre": c.closed.iter().map(|&(e, k, d)| json!([e, k, d])).collect::<Vec<_>>(),
        "frequences_avant": freq_before,
        "frequences_apres": sys::freq_snapshot(topo),
        "temperatures_avant": therm_before,
        "temperatures_apres": sys::thermal_snapshot(),
        "memoire": sys::memory_snapshot(),
    });
    let mut text = format!(
        "realtime ×{} pendant {:.1} s ({:.2} tours de {} images) ; fils front {}, étalonnage 1, LDPC {} ; suivi {} ; recalage une image sur {} ; égaliseur à voisinage {} ; amorçage {:.0} ms\n",
        o.speed, replay_s, laps, recs.len(), o.front_threads, o.ldpc_threads, o.tracking,
        o.register_every.max(1),
        if o.neighbor_eq { "ACTIVÉ (EXPÉRIMENTAL)" } else { "coupé" },
        boot_ms
    );
    text.push_str(&format!(
        "images : {} soumises, {} acceptées dont {} retirées (prédites couvertes), {} refusées, {} pertes consécutives ; {} traitées\n",
        st.submitted, st.accepted, st.evicted_predicted_covered, st.refused_queue_full,
        st.lost_consecutive, st.frames_processed
    ));
    text.push_str(&format!(
        "états : {} clos, {} décodés ; abandonnés : époque {} (jointures des tours), avant étalonnage {}, avant LDPC {} ; jamais vus {} ; LDPC plafonné {}\n",
        st.states_closed, st.states_output, st.abandoned_epoch, st.abandoned_before_calibration,
        st.abandoned_before_ldpc, st.states_never_seen, st.ldpc_capped_states
    ));
    text.push_str(&format!(
        "temps réel : {} ({} état(s) perdu(s)) ; blocs {} / {} ({:.3} % perdus, états perdus compris)\n",
        if held { "TENU" } else { "NON TENU" },
        states_lost,
        c.blocks_decoded,
        c.blocks_shown,
        100.0 * block_loss
    ));
    for (n, x) in [
        ("copie de l'image", &st.copy_ms),
        ("attente d'entrée", &st.input_wait_ms),
        ("front", &st.front_ms),
        ("étalonnage", &st.calib_ms),
        ("LDPC", &st.ldpc_ms),
        ("total par état", &st.state_latency_ms),
    ] {
        text.push_str(&format!(
            "  {n:<18} p50 {:8.2} ms  p95 {:8.2} ms  max {:8.2} ms\n",
            x.quantile(0.5),
            x.quantile(0.95),
            x.max
        ));
    }
    text.push_str(&format!(
        "fils occupés (équivalent) : {:.2} ; {}\n",
        busy_eq,
        st.threads
            .iter()
            .map(|t| format!("{} {:.2}", t.name, t.busy_s / wall))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    text.push_str(&format!(
        "épinglage : {} échec(s) ; retard de soumission p95 {:.2} ms\n",
        pin_failures, lateness_s.p95
    ));
    // Champs nouveaux (ACC-02) : une passe, ou politique coupée ; sorties par défaut inchangées.
    if o.single_pass || !o.skip_policy {
        let (b, t) = skip_block(o, &cfg, &st, &c, replay_s);
        j["politique_de_saut"] = b;
        j["parametres"]["une_passe"] = json!(o.single_pass);
        j["parametres"]["politique_de_saut"] = json!(o.skip_policy);
        text.push_str(&t);
    }
    Ok((j, text))
}

/// Bloc `politique_de_saut` (ACC-02) : compteurs du pipeline et comptes par type ; texte.
fn skip_block(
    o: &RtOpts,
    cfg: &RealtimeConfig,
    st: &vq_fast::ff1::RealtimeStats,
    c: &Consumed,
    replay_s: f64,
) -> (Value, String) {
    let r3 = |x: f64| (x * 1000.0).round() / 1000.0;
    let mut types = serde_json::Map::new();
    let mut text = format!(
        "politique de saut {} ; {} ; états sautés (images × états) {}, écartés par le filtre {} ; rangées sans type ou contestées {} ; observations d'un autre type {} ; jamais vus : {} sans bandeau, {} en veille, {} entre états vus ; abandonnés (dégradation) {}\n",
        if o.skip_policy { "ACTIVE" } else { "COUPÉE" },
        if o.single_pass {
            format!(
                "une passe de {replay_s:.1} s, sans boucle, recul toléré {}",
                cfg.receiver.back_tolerance
            )
        } else {
            "rejeu en boucle".to_string()
        },
        st.type_skipped,
        st.type_excluded,
        st.untyped_rows,
        st.mixed_type_observations,
        st.states_never_seen_no_banner,
        st.states_never_seen_standby,
        st.states_never_seen_between,
        st.abandoned_degradation()
    );
    for (k, t) in &c.types {
        types.insert(
            k.clone(),
            json!({
                "etats_decodes": t.states,
                "etats_sautes": t.skipped.len(),
                "images_x_etats_sautes": t.skipped_frames,
                "etats_ecartes_filtre": t.excluded.len(),
                "blocs_affiches": t.blocks_shown,
                "blocs_decodes": t.blocks_decoded,
                "iterations_ldpc": t.iterations,
                "etats_ldpc_plafonne": t.capped,
                "ldpc_ms": r3(t.ldpc_ms),
            }),
        );
        text.push_str(&format!(
            "  {:<6} {} états décodés, {} sautés ; blocs {} / {} ; itérations LDPC {} ; {} plafonné(s) ; LDPC {:.1} ms\n",
            k,
            t.states,
            t.skipped.len(),
            t.blocks_decoded,
            t.blocks_shown,
            t.iterations,
            t.capped,
            t.ldpc_ms
        ));
    }
    let b = json!({
        "active": o.skip_policy,
        "une_passe": o.single_pass,
        "recul_tolere_etats": cfg.receiver.back_tolerance,
        "type_skipped": st.type_skipped,
        "type_excluded": st.type_excluded,
        "untyped_rows": st.untyped_rows,
        "mixed_type_observations": st.mixed_type_observations,
        "states_never_seen_no_banner": st.states_never_seen_no_banner,
        "states_never_seen_standby": st.states_never_seen_standby,
        "states_never_seen_between": st.states_never_seen_between,
        "abandoned_degradation": st.abandoned_degradation(),
        "iterations_ldpc": c.types.values().map(|t| t.iterations).sum::<u64>(),
        "etats_sautes": c.types.values().map(|t| t.skipped.len()).sum::<usize>(),
        "par_type": types,
        "note": "type_skipped et type_excluded : une fois par image qui montre l'état (compteurs du pipeline) ; etats_sautes : états distincts (position) relevés dans les bilans d'image ; par type : états décodés rendus par le pipeline",
    });
    (b, text)
}
