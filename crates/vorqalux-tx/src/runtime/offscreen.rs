//! Diffusion simulée **sans écran** (sous-commande cachée `simulate`) : même diffuseur, même
//! file de pré-calcul, même [`EmissionRecorder`] et même journal [`TxLog`] que la boucle de
//! rendu, mais sans fenêtre, sans GPU et avec une horloge de présentation simulée (période
//! nominale exacte, rafraîchissements manqués et prolongations injectés sur demande).
//!
//! Sert à produire un bilan `emission` et un journal réels hors écran, et à mesurer le coût de
//! l'instrumentation par présentation (`on_present` + dépôt dans la file du journal). Les
//! chiffres qui en sortent sont une **simulation, sans écran** : ni cadence ni présentation
//! physiques. Le bilan porte `source = "simulation"` et aucune heure UTC (`utc_start`,
//! `utc_end` et `utc_ref` à `null`) : un temps simulé n'a pas d'heure murale, même cadencé.

use std::time::{Duration, Instant};

use serde::Serialize;
use vq_sched::{Broadcaster, FramePipeline, LaneSet, PipelineEvent, TxSession};

use super::cadence::{Cadence, CadenceMode, TxPlatform, PIPELINE_DEPTH};
use super::emission::{Emission, EmissionMeta, EmissionRecorder, EmissionSource, PresentKind};
use super::txlog::{StartLine, TxLog, TxLogSummary, TxLogTarget, DEFAULT_CAPACITY};

/// Nature recopiée dans le bilan et le journal.
pub const NATURE: &str = "simulation, sans écran";

/// Paramètres de la simulation.
#[derive(Debug, Clone)]
pub struct SimOptions {
    pub hz: f64,
    pub seconds: f64,
    pub lanes: LaneSet,
    pub mode: CadenceMode,
    /// Une prolongation (file de pré-calcul vide simulée) toutes les N présentations.
    pub underflow_every: Option<u64>,
    /// Un rafraîchissement manqué (intervalle double) toutes les N présentations.
    pub missed_every: Option<u64>,
    pub txlog: Option<TxLogTarget>,
    /// Cadencé en temps réel : attendre l'instant simulé de chaque présentation (le thread
    /// d'écriture et le pré-calcul travaillent alors au rythme d'une vraie diffusion).
    pub paced: bool,
    /// Services de l'hôte : horloge (origine de l'horloge simulée, attente cadencée, mesure du
    /// coût d'instrumentation) et fréquence de la ligne `start` du journal.
    pub platform: TxPlatform,
}

/// Coût mesuré de l'instrumentation par présentation (horloge de l'hôte autour de
/// `on_present` + dépôt).
#[derive(Debug, Clone, Default, Serialize)]
pub struct CostStats {
    pub samples: u64,
    pub mean_ns: f64,
    pub p50_ns: u64,
    pub p99_ns: u64,
    pub p999_ns: u64,
    pub max_ns: u64,
}

impl CostStats {
    fn from(mut v: Vec<u64>) -> CostStats {
        if v.is_empty() {
            return CostStats::default();
        }
        v.sort_unstable();
        let q = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
        CostStats {
            samples: v.len() as u64,
            mean_ns: v.iter().sum::<u64>() as f64 / v.len() as f64,
            p50_ns: q(0.5),
            p99_ns: q(0.99),
            p999_ns: q(0.999),
            max_ns: *v.last().unwrap_or(&0),
        }
    }
}

/// Résultat d'une simulation.
#[derive(Debug, Clone, Serialize)]
pub struct SimOutcome {
    pub nature: &'static str,
    pub build: &'static str,
    pub hz: f64,
    pub hold_b: u32,
    pub hold_detail: u32,
    pub seconds_simulated: f64,
    pub underflow_every: Option<u64>,
    pub missed_every: Option<u64>,
    pub paced: bool,
    /// Temps réel de calcul de la simulation (pré-calcul compris), s.
    pub wall_s: f64,
    pub instrumentation_cost: CostStats,
    pub emission: Emission,
    pub txlog: Option<TxLogSummary>,
}

/// Lance la simulation. Aucune fenêtre n'est ouverte.
pub fn run(session: TxSession, o: &SimOptions) -> Result<SimOutcome, String> {
    if !(o.seconds.is_finite() && o.seconds > 0.0 && o.seconds <= 3600.0) {
        return Err(format!("durée simulée {} s hors de ]0, 3600]", o.seconds));
    }
    let cadence = Cadence::for_refresh(o.hz, o.mode)
        .map_err(|e| e.to_string())?
        .for_schedule(session.policy_choice());
    let meta = EmissionMeta::for_session(&session, o.hz, EmissionSource::Simulation, o.platform);
    let now_ns = o.platform.now_ns;
    // Horloge simulée : origine = horloge de l'hôte au départ, puis période nominale exacte.
    // Aucune ancre UTC : les instants simulés ne correspondent à aucune heure réelle.
    let t_base = now_ns();
    let mut txlog = match &o.txlog {
        Some(target) => {
            let start = StartLine::new(
                &meta,
                &session,
                &cadence,
                o.lanes,
                format!("aucun ({NATURE})"),
                t_base,
                None,
                target.max_bytes,
            );
            Some(
                TxLog::create(&target.path, DEFAULT_CAPACITY, target.max_bytes, start)
                    .map_err(|e| format!("journal {} : {e}", target.path.display()))?,
            )
        }
        None => None,
    };
    let mut recorder = EmissionRecorder::new(o.hz, o.lanes);
    let b =
        Broadcaster::new(session, cadence.broadcast_config(o.lanes)).map_err(|e| e.to_string())?;
    let mut pipe = FramePipeline::spawn(b, PIPELINE_DEPTH).map_err(|e| e.to_string())?;
    let presents = (o.seconds * o.hz).round().max(1.0) as u64;
    let period = 1e9 / o.hz;
    let mut costs = Vec::with_capacity(presents as usize);
    let wall = Instant::now();
    let next = |pipe: &mut FramePipeline| match pipe.next_timeout(Duration::from_secs(30)) {
        PipelineEvent::Frame(f) => Ok(f),
        other => Err(format!("pré-calcul : {other:?}")),
    };
    let mut current = next(&mut pipe)?;
    let mut elapsed_periods = 0u64;
    for p in 0..presents {
        let kind = if p == 0 {
            PresentKind::New
        } else if o.underflow_every.is_some_and(|k| k > 0 && p % k == k / 2) {
            PresentKind::Underflow
        } else {
            current = next(&mut pipe)?;
            PresentKind::New
        };
        if p > 0 {
            elapsed_periods += if o.missed_every.is_some_and(|m| m > 0 && p % m == 0) {
                2
            } else {
                1
            };
        }
        let t_ns = t_base + (elapsed_periods as f64 * period).round() as u64;
        if o.paced {
            let now = now_ns();
            if t_ns > now {
                std::thread::sleep(Duration::from_nanos(t_ns - now));
            }
        }
        let c0 = now_ns();
        let record = recorder.on_present(t_ns, kind, false, &current);
        if let Some(log) = txlog.as_mut() {
            log.push(&record);
        }
        costs.push(now_ns().saturating_sub(c0));
    }
    let wall_s = wall.elapsed().as_secs_f64();
    drop(pipe);
    let dropped = txlog.as_ref().map_or(0, TxLog::dropped);
    let mut emission = recorder.emission(&meta, dropped);
    let txlog = txlog.map(|l| l.finish(&emission));
    if let Some(s) = &txlog {
        emission.journal_truncated = s.journal_truncated;
    }
    Ok(SimOutcome {
        nature: NATURE,
        build: if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        hz: o.hz,
        hold_b: cadence.hold_b,
        hold_detail: cadence.hold_detail,
        seconds_simulated: o.seconds,
        underflow_every: o.underflow_every,
        missed_every: o.missed_every,
        paced: o.paced,
        wall_s,
        instrumentation_cost: CostStats::from(costs),
        emission,
        txlog,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use vq_sched::{PolicyChoice, TxConfig};

    /// 2 s simulées à 120 Hz, journal compris : bilan cohérent avec le journal relu.
    #[test]
    fn simulation_produces_consistent_report_and_journal() {
        let path = crate::runtime::emission::tests::sample_file("sim", 600_000);
        let session = TxSession::open(
            &path,
            &TxConfig {
                policy: PolicyChoice::default(),
                ..TxConfig::default()
            },
            &mut |_, _| {},
            &AtomicBool::new(false),
        )
        .unwrap();
        let log = path.with_file_name("sim.jsonl");
        let out = run(
            session,
            &SimOptions {
                hz: 120.0,
                seconds: 2.0,
                lanes: LaneSet::ALL,
                mode: CadenceMode::Normal,
                underflow_every: Some(40),
                missed_every: Some(60),
                txlog: Some(TxLogTarget::new(
                    log.clone(),
                    crate::runtime::txlog::DEFAULT_MAX_MB,
                )),
                paced: false,
                platform: TxPlatform::PORTABLE,
            },
        )
        .unwrap();
        let e = &out.emission;
        assert_eq!(e.presentations, 240);
        // p % 40 == 20 pour p = 20, 60, …, 220 : 6 prolongations.
        assert_eq!(e.pipeline_underflows, 6);
        // p % 60 == 0 pour p = 60, 120, 180 : 3 intervalles doubles.
        assert_eq!((e.missed_refreshes, e.late_presentations), (3, 3));
        assert_eq!(e.logical_presentations, 234);
        assert_eq!(e.nature, NATURE);
        assert!(e.brut_affiche_octet_s.is_some());
        let s = out.txlog.unwrap();
        assert_eq!(s.journal_dropped, 0);
        assert_eq!(s.lines_written, 242);
        let text = std::fs::read_to_string(&log).unwrap();
        let lines: Vec<serde_json::Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 242);
        assert_eq!(lines[0]["event"], "start");
        assert_eq!(lines[0]["nature"], NATURE);
        assert_eq!(lines[241]["event"], "end");
        // Les états du journal somment aux paquets du bilan.
        let mut packets = 0u64;
        for l in &lines[1..241] {
            for st in l["states"].as_array().unwrap() {
                packets += st["packets"].as_u64().unwrap();
            }
        }
        assert_eq!(packets, e.totals.packets);
        assert_eq!(
            lines[241]["emission"]["totals"]["packets"],
            e.totals.packets
        );
        crate::runtime::emission::tests::cleanup(&path);
    }

    /// Ligne `present` telle que la lit `vorqalux-lab analyze-trace` (copie conforme de
    /// `apps/cli/src/emission.rs::PresentLine` : lecture tolérante aux champs absents, mais
    /// `interval_ns` est un `u64` et refuse `null`).
    #[derive(serde::Deserialize, Default)]
    #[serde(default)]
    #[allow(dead_code)]
    struct AnalyzerPresentLine {
        event: String,
        run_id: String,
        presentation: u64,
        t_ns: u64,
        interval_ns: u64,
        missed_refreshes: u64,
        paused: bool,
        updated: String,
        states: Vec<AnalyzerState>,
    }

    #[derive(serde::Deserialize, Default)]
    #[serde(default)]
    #[allow(dead_code)]
    struct AnalyzerState {
        lane: String,
        slot_first: u64,
        packets: u64,
    }

    fn open_session(path: &std::path::Path) -> TxSession {
        TxSession::open(
            path,
            &TxConfig {
                policy: PolicyChoice::default(),
                ..TxConfig::default()
            },
            &mut |_, _| {},
            &AtomicBool::new(false),
        )
        .unwrap()
    }

    fn options(log: &std::path::Path) -> SimOptions {
        SimOptions {
            hz: 120.0,
            seconds: 1.0,
            lanes: LaneSet::ALL,
            mode: CadenceMode::Normal,
            underflow_every: None,
            missed_every: None,
            txlog: Some(TxLogTarget::new(
                log.to_path_buf(),
                crate::runtime::txlog::DEFAULT_MAX_MB,
            )),
            paced: false,
            platform: TxPlatform::PORTABLE,
        }
    }

    /// Chaque ligne `present` d'un journal de `vorqalux-tx` se relit avec le schéma de
    /// l'analyse, la première comprise (avant correction : `interval_ns: null` sur la première
    /// ligne, comptée invalide par analyze-trace, ses 72 paquets perdus).
    #[test]
    fn every_present_line_parses_with_the_analyzer_schema() {
        let path = crate::runtime::emission::tests::sample_file("sim-schema", 200_000);
        let log = path.with_file_name("schema.jsonl");
        let out = run(open_session(&path), &options(&log)).unwrap();
        let text = std::fs::read_to_string(&log).unwrap();
        let mut presents = 0u64;
        let mut packets = 0u64;
        for (i, l) in text.lines().enumerate() {
            let v: serde_json::Value = serde_json::from_str(l).unwrap();
            if v["event"] != "present" {
                continue;
            }
            let p: AnalyzerPresentLine = serde_json::from_str(l)
                .unwrap_or_else(|e| panic!("ligne {} illisible par l'analyse : {e} : {l}", i + 1));
            assert_eq!(p.presentation, presents);
            packets += p.states.iter().map(|s| s.packets).sum::<u64>();
            presents += 1;
        }
        assert_eq!(presents, out.emission.presentations);
        assert_eq!(packets, out.emission.totals.packets);
        crate::runtime::emission::tests::cleanup(&path);
    }

    /// Une simulation n'a pas d'heure murale : `utc_start` / `utc_end` à `null` (avant
    /// correction : heures fabriquées, `utc_end − utc_start` = durée simulée alors que le calcul
    /// dure quelques millisecondes).
    #[test]
    fn simulation_fabricates_no_wall_clock() {
        let path = crate::runtime::emission::tests::sample_file("sim-utc", 100_000);
        let log = path.with_file_name("utc.jsonl");
        let out = run(open_session(&path), &options(&log)).unwrap();
        assert_eq!(out.emission.utc_start, None);
        assert_eq!(out.emission.utc_end, None);
        // Nature lisible par analyze-trace (`source`), en plus de `nature`.
        assert_eq!(out.emission.source, "simulation");
        assert_eq!(out.emission.nature, NATURE);
        let text = std::fs::read_to_string(&log).unwrap();
        let start: serde_json::Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
        assert_eq!(start["event"], "start");
        assert_eq!(start["utc_ref"], serde_json::Value::Null);
        assert_eq!(start["source"], "simulation");
        let end: serde_json::Value = serde_json::from_str(text.lines().last().unwrap()).unwrap();
        assert_eq!(end["emission"]["utc_start"], serde_json::Value::Null);
        assert_eq!(end["emission"]["source"], "simulation");
        crate::runtime::emission::tests::cleanup(&path);
    }

    /// Horloge factice constante (MIG-8b).
    const FAKE_NS: u64 = 5_000_000_000;

    fn fake_now() -> u64 {
        FAKE_NS
    }

    fn fake_frequency() -> Option<u64> {
        Some(1234)
    }

    /// Simulation P0 avec une plateforme factice : ancre `t_ns_ref`, `clock` et
    /// `qpc_frequency_hz` de la ligne `start`, `clock` du bilan, origine des instants simulés (`t_ns` de la première ligne `present`,
    /// `first_present_ns` du bilan) et mesure du coût d'instrumentation (nulle avec une horloge
    /// constante) viennent de la valeur injectée.
    #[test]
    fn simulation_reads_only_the_injected_platform() {
        let path = crate::runtime::emission::tests::sample_file("sim-plat", 100_000);
        let log = path.with_file_name("plat.jsonl");
        let o = SimOptions {
            platform: TxPlatform {
                now_ns: fake_now,
                frequency_hz: fake_frequency,
                clock_label: "test",
                ..TxPlatform::PORTABLE
            },
            ..options(&log)
        };
        let out = run(open_session(&path), &o).unwrap();
        assert_eq!(out.emission.first_present_ns, Some(FAKE_NS));
        assert_eq!(out.instrumentation_cost.max_ns, 0);
        assert_eq!(out.emission.clock, "test");
        let text = std::fs::read_to_string(&log).unwrap();
        let lines: Vec<serde_json::Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines[0]["event"], "start");
        assert_eq!(lines[0]["t_ns_ref"], FAKE_NS);
        assert_eq!(lines[0]["qpc_frequency_hz"], 1234);
        assert_eq!(lines[0]["clock"], "test");
        let end = lines.last().unwrap();
        assert_eq!(end["event"], "end");
        assert_eq!(end["emission"]["clock"], "test");
        assert_eq!(lines[1]["event"], "present");
        assert_eq!(lines[1]["t_ns"], FAKE_NS);
        crate::runtime::emission::tests::cleanup(&path);
    }
}
