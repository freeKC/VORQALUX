//! Comparaison des ordonnancements par SIMULATION LOGIQUE au niveau paquet (ADR 0010,
//! `research/reports/M4_ordonnancement.md`). Aucun résultat de ce programme n'est une mesure
//! optique ni matérielle.
//!
//! ```text
//! cargo run --release -p vq-sched --example sched_compare -- \
//!     --chunks 16,128,400,4096 --seeds 40,20,10,4 \
//!     --trace research/reports/data/m3_essai2_trace_apres_reprise.jsonl --out m4.jsonl
//! ```
//!
//! Politiques : `p0` carrousel P0 ; `r1s` permutation affine R1-S ; `winW` entrelacement par
//! fenêtres de W blocs (départs P0) ; `full` entrelacement total (W = C) ; `stagW` fenêtres W
//! avec départs pondérés par les cadences, sans rotation des rangs (ablation) ; `rotW` même
//! chose avec rotation des rangs (politique `StaggeredPolicy`) ; `fullrot` : `rotC` ;
//! `jointW` : fenêtre conjointe des quatre voies (politique `JointPolicy`) ; `jointWqN` :
//! variante de laboratoire à redondance accrue, K + ceil(N·R/4) rangs par bloc et par tour
//! (`JointPolicy::with_pass_repairs`, N = 4 : `jointW`).
//!
//! Options : `--policies p0,r1s,win8,…` (défaut : toutes), `--scenarios i1,i5,…` (défaut :
//! tous), `--threads N`. Une ligne JSON par cas agrégé est écrite dans `--out`, un tableau
//! Markdown sur la sortie standard.
//!
//! Scénarios (pertes PAR PAQUET, un paquet = un fragment de 32 octets) :
//! - `i1`, `i5`, `i10` : pertes indépendantes 1 %, 5 %, 10 %, récepteur présent dès le top 0 ;
//! - `trace` : taux d'échec par seconde et par voie relus dans la trace réelle de l'essai 2
//!   (après reprise), rejoués en boucle avec une phase tirée par graine ; secondes sans
//!   paquet = aveugle ;
//! - `blind` : 1 % indépendant + aveugle 30 s toutes les 180 s (phase tirée) ;
//! - `late` : 1 % indépendant, arrivée du récepteur à un top uniforme dans le premier cycle
//!   de la voie B ;
//! - `bonly` : voie B seule, 1 % (C ≤ 128 seulement).

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use vq_sched::packet_sim::{
    b_cycle_ticks, run, BaseLoss, Blind, LossSpec, RxModel, SimConfig, SimResult, SplitMix64,
    SYMBOLS_PER_SECOND,
};
use vq_sched::{
    Geometry, InterleavedPolicy, JointPolicy, LaneSet, P0Carousel, R1sAffinePolicy, SchedulePolicy,
    StaggeredPolicy,
};

const ALL_POLICIES: &[&str] = &[
    "p0",
    "r1s",
    "win8",
    "win32",
    "win128",
    "full",
    "stag1",
    "stag8",
    "stag32",
    "rot1",
    "rot8",
    "rot16",
    "rot32",
    "rot128",
    "fullrot",
    "joint32",
    "joint64",
    "joint128",
    "joint256",
    "joint64q5",
    "joint64q6",
    "joint64q8",
    "joint64q12",
];
const ALL_SCENARIOS: &[&str] = &["i1", "i5", "i10", "trace", "blind", "late", "bonly"];

/// K du manifeste V1 pour C chunks : F = 262144 + 32·d, K = ceil(F/256), d = ceil(log2 C).
fn k_for(c: u32) -> u32 {
    let d = if c <= 1 {
        0
    } else {
        32 - (c - 1).leading_zeros()
    };
    (262_144 + 32 * d).div_ceil(256)
}

fn make_policy(name: &str, geom: Geometry) -> Box<dyn SchedulePolicy> {
    let c = geom.chunk_count();
    match name {
        "p0" => Box::new(P0Carousel::new(geom)),
        "r1s" => Box::new(R1sAffinePolicy::new(geom, [0x5a; 32])),
        "full" => Box::new(InterleavedPolicy::new(geom, c).expect("fenêtre")),
        n if n.starts_with("win") => {
            Box::new(InterleavedPolicy::new(geom, n[3..].parse().expect("fenêtre")).expect("W"))
        }
        "fullrot" => Box::new(StaggeredPolicy::new(geom, c).expect("fenêtre")),
        n if n.starts_with("stag") => Box::new(
            StaggeredPolicy::with_rank_rotation(geom, n[4..].parse().expect("fenêtre"), false)
                .expect("W"),
        ),
        n if n.starts_with("joint") => match n[5..].split_once('q') {
            Some((w, q)) => Box::new(
                JointPolicy::with_pass_repairs(
                    geom,
                    w.parse().expect("fenêtre"),
                    q.parse().expect("quarts de R"),
                )
                .expect("W, q"),
            ),
            None => Box::new(JointPolicy::new(geom, n[5..].parse().expect("fenêtre")).expect("W")),
        },
        n if n.starts_with("rot") => {
            Box::new(StaggeredPolicy::new(geom, n[3..].parse().expect("fenêtre")).expect("W"))
        }
        other => panic!("politique inconnue : {other}"),
    }
}

/// Extrait de la trace JSONL : taux d'échec RS par seconde et par voie (B, H, V, D).
fn trace_table(path: &str) -> Vec<[f64; 4]> {
    let text = std::fs::read_to_string(path).expect("lecture de la trace");
    let field = |line: &str, key: &str| -> Option<String> {
        let pat = format!("\"{key}\":");
        let i = line.find(&pat)? + pat.len();
        let rest = &line[i..];
        let end = rest.find([',', '}']).unwrap_or(rest.len());
        Some(rest[..end].trim_matches('"').to_string())
    };
    let mut prev: [Option<(u64, u64)>; 4] = [None; 4];
    let mut rows: Vec<[f64; 4]> = Vec::new();
    let mut cur = [f64::NAN; 4];
    for line in text.lines() {
        if field(line, "event").as_deref() == Some("complete") {
            break;
        }
        if field(line, "event").as_deref() != Some("progress") {
            continue;
        }
        let li = match field(line, "lane").as_deref() {
            Some("B") => 0,
            Some("H") => 1,
            Some("V") => 2,
            Some("D") => 3,
            _ => continue,
        };
        let valid: u64 = field(line, "packets_valid")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let fail: u64 = field(line, "rs_failures")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        if let Some((pv, pf)) = prev[li] {
            let (dv, df) = (valid.saturating_sub(pv), fail.saturating_sub(pf));
            cur[li] = if dv + df == 0 {
                1.0
            } else {
                df as f64 / (dv + df) as f64
            };
            if li == 3 {
                rows.push(cur);
                cur = [f64::NAN; 4];
            }
        }
        prev[li] = Some((valid, fail));
    }
    rows.retain(|r| r.iter().all(|x| x.is_finite()));
    rows
}

#[derive(Clone)]
struct Job {
    c: u32,
    policy: &'static str,
    scenario: &'static str,
    seed: u64,
}

fn scenario_config(
    sc: &str,
    c: u32,
    k: u32,
    seed: u64,
    trace: &Option<Arc<Vec<[f64; 4]>>>,
) -> Option<SimConfig> {
    let cycle = b_cycle_ticks(c, k);
    let mut rng = SplitMix64(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ u64::from(c));
    let mut cfg = SimConfig {
        lanes: LaneSet::ALL,
        loss: LossSpec {
            base: BaseLoss::Independent(0.01),
            blind: None,
        },
        start_tick: 0,
        max_ticks: 2 * cycle,
        seed,
        rx: RxModel::default(),
        tx_encoder_cache: 8,
    };
    match sc {
        "i1" => {}
        "i5" => cfg.loss.base = BaseLoss::Independent(0.05),
        "i10" => cfg.loss.base = BaseLoss::Independent(0.10),
        "trace" => {
            let t = trace.as_ref()?;
            let phase = (rng.next_u64() % t.len() as u64) as usize;
            let mut rot: Vec<[f64; 4]> = t[phase..].to_vec();
            rot.extend_from_slice(&t[..phase]);
            cfg.loss.base = BaseLoss::PerSecond(Arc::new(rot));
        }
        "blind" => {
            cfg.loss.blind = Some(Blind {
                period_s: 180.0,
                blind_s: 30.0,
            })
        }
        "late" => cfg.start_tick = rng.next_u64() % cycle,
        "bonly" => {
            if c > 128 {
                return None;
            }
            cfg.lanes = LaneSet::B_ONLY;
            cfg.max_ticks = 4 * cycle;
        }
        other => panic!("scénario inconnu : {other}"),
    }
    Some(cfg)
}

fn pct(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    // Rang le plus proche (méthode « nearest rank ») : p95 de 4 valeurs = la plus grande.
    let rank = ((p * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len());
    sorted[rank - 1]
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |name: &str| -> Option<String> {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1).cloned())
    };
    let chunks: Vec<u32> = opt("--chunks")
        .unwrap_or_else(|| "16,128,400,4096".into())
        .split(',')
        .map(|s| s.parse().expect("C"))
        .collect();
    let seeds: Vec<u64> = opt("--seeds")
        .unwrap_or_else(|| "40,20,10,4".into())
        .split(',')
        .map(|s| s.parse().expect("graines"))
        .collect();
    let policies: Vec<&'static str> = match opt("--policies") {
        Some(p) => p
            .split(',')
            .map(|n| *ALL_POLICIES.iter().find(|x| **x == n).expect("politique"))
            .collect(),
        None => ALL_POLICIES.to_vec(),
    };
    let scenarios: Vec<&'static str> = match opt("--scenarios") {
        Some(p) => p
            .split(',')
            .map(|n| *ALL_SCENARIOS.iter().find(|x| **x == n).expect("scénario"))
            .collect(),
        None => ALL_SCENARIOS.to_vec(),
    };
    let threads: usize = opt("--threads")
        .and_then(|t| t.parse().ok())
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(4, |n| n.get()));
    let trace = opt("--trace").map(|p| Arc::new(trace_table(&p)));
    if let Some(t) = &trace {
        eprintln!("trace : {} secondes exploitables", t.len());
    }
    let out_path = opt("--out");

    let mut jobs = Vec::new();
    for (i, &c) in chunks.iter().enumerate() {
        let n = *seeds.get(i).or(seeds.last()).expect("graines");
        for &sc in &scenarios {
            for &p in &policies {
                for s in 0..n {
                    jobs.push(Job {
                        c,
                        policy: p,
                        scenario: sc,
                        seed: 1000 + s,
                    });
                }
            }
        }
    }
    // Les gros C d'abord : meilleur équilibrage entre threads.
    jobs.sort_by_key(|j| std::cmp::Reverse(j.c));
    let jobs = Arc::new(jobs);
    let next = AtomicUsize::new(0);
    let results: Mutex<BTreeMap<(u32, usize, usize), Vec<SimResult>>> = Mutex::new(BTreeMap::new());
    let t0 = std::time::Instant::now();
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(job) = jobs.get(i) else { break };
                let k = k_for(job.c);
                let Some(cfg) = scenario_config(job.scenario, job.c, k, job.seed, &trace) else {
                    continue;
                };
                let geom = Geometry::new(job.c, k).expect("géométrie");
                let mut p = make_policy(job.policy, geom);
                let r = run(p.as_mut(), &cfg);
                let pi = policies.iter().position(|x| *x == job.policy).unwrap_or(0);
                let si = scenarios
                    .iter()
                    .position(|x| *x == job.scenario)
                    .unwrap_or(0);
                results
                    .lock()
                    .expect("verrou")
                    .entry((job.c, si, pi))
                    .or_default()
                    .push(r);
            });
        }
    });
    eprintln!(
        "{} runs en {:.1} s ({} threads)",
        jobs.len(),
        t0.elapsed().as_secs_f64(),
        threads
    );

    let results = results.into_inner().expect("verrou");
    let mut json = out_path
        .as_ref()
        .map(|p| std::fs::File::create(p).expect("création du fichier de sortie"));
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let mut last_head = None;
    for ((c, si, pi), runs) in &results {
        let k = k_for(*c);
        let min_s = f64::from(*c) * f64::from(k) / SYMBOLS_PER_SECOND;
        let head = (*c, *si);
        if last_head != Some(head) {
            last_head = Some(head);
            writeln!(
                out,
                "\n### C = {c} (K = {k}), scénario {} - minimum C·K = {:.0} s\n\n\
                 | politique | runs | finis | médiane s | p95 s | pire s | méd./CK | p95/CK | pire/CK | queue 15/16→fin méd. s | p95 s | blocs ouverts max | temp max Mio | relectures segments méd. | index frag. méd. | encodeurs TX/s méd. |\n\
                 |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|",
                scenarios[*si], min_s
            )
            .expect("sortie");
        }
        let mut secs: Vec<f64> = runs.iter().map(|r| r.seconds()).collect();
        secs.sort_by(f64::total_cmp);
        let done = runs.iter().filter(|r| r.complete).count();
        let mut tail: Vec<f64> = runs
            .iter()
            .filter(|r| r.complete)
            .filter_map(|r| r.ticks_to_15_16.map(|t| (r.ticks - t) as f64 / 180.0))
            .collect();
        tail.sort_by(f64::total_cmp);
        let max_open = runs.iter().map(|r| r.max_open_blocks).max().unwrap_or(0);
        let max_temp = runs.iter().map(|r| r.max_temp_bytes).max().unwrap_or(0);
        let mut loads: Vec<f64> = runs.iter().map(|r| r.block_loads as f64).collect();
        loads.sort_by(f64::total_cmp);
        let mut fidx: Vec<f64> = runs.iter().map(|r| r.fragment_index_loads as f64).collect();
        fidx.sort_by(f64::total_cmp);
        let mut enc: Vec<f64> = runs
            .iter()
            .map(|r| r.tx_encoder_builds as f64 / r.seconds().max(1e-9))
            .collect();
        enc.sort_by(f64::total_cmp);
        let (med, p95, worst) = (pct(&secs, 0.5), pct(&secs, 0.95), pct(&secs, 1.0));
        let censored = if done < runs.len() { " (censuré)" } else { "" };
        writeln!(
            out,
            "| {} | {} | {} | {:.0} | {:.0} | {:.0}{} | {:.2} | {:.2} | {:.2} | {:.0} | {:.0} | {} | {:.1} | {:.0} | {:.0} | {:.2} |",
            policies[*pi],
            runs.len(),
            done,
            med,
            p95,
            worst,
            censored,
            med / min_s,
            p95 / min_s,
            worst / min_s,
            pct(&tail, 0.5),
            pct(&tail, 0.95),
            max_open,
            max_temp as f64 / 1048576.0,
            pct(&loads, 0.5),
            pct(&fidx, 0.5),
            pct(&enc, 0.5),
        )
        .expect("sortie");
        if let Some(f) = json.as_mut() {
            writeln!(
                f,
                "{{\"chunks\":{c},\"k\":{k},\"scenario\":\"{}\",\"policy\":\"{}\",\"runs\":{},\"complete\":{done},\
                 \"seconds_median\":{med:.1},\"seconds_p95\":{p95:.1},\"seconds_worst\":{worst:.1},\
                 \"ratio_median\":{:.3},\"ratio_p95\":{:.3},\"ratio_worst\":{:.3},\
                 \"tail_15_16_median_s\":{:.1},\"tail_15_16_p95_s\":{:.1},\"max_open_blocks\":{max_open},\
                 \"max_temp_bytes\":{max_temp},\"block_loads_median\":{:.0},\"fragment_index_loads_median\":{:.0},\
                 \"tx_encoder_builds_per_s_median\":{:.3}}}",
                scenarios[*si],
                policies[*pi],
                runs.len(),
                med / min_s,
                p95 / min_s,
                worst / min_s,
                pct(&tail, 0.5),
                pct(&tail, 0.95),
                pct(&loads, 0.5),
                pct(&fidx, 0.5),
                pct(&enc, 0.5),
            )
            .expect("écriture JSON");
        }
    }
}
