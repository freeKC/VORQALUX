//! Perte par paquet émis (`analyze-trace`, sortie `perte_par_paquet_emis`) sur une chaîne
//! ENTIÈREMENT SIMULÉE dont la vérité est connue : journal de l'émetteur (lignes `present` de la
//! forme de `vorqalux-tx`) et trace du récepteur (lignes `progress` à entonnoir PHY, `packets`,
//! `pause`, `resume`) écrits par ce test, avec une perte injectée par paquet émis.
//!
//! Modèle : écran à 120 Hz, voie B tenue 12 présentations (100 ms), H, V, D tenues 6 (50 ms),
//! 18 paquets par état dont 16 ou 17 de données ; caméra à 30 i/s (gigue ± 1 ms) : B est vue
//! 3 fois par état, les détails 1 ou 2 fois ; latence d'ingestion 20 ms ; présentation 0 de
//! l'émetteur à 3 s sur l'horloge du récepteur (recalage déclaré, incertitude 50 ms). Chaque
//! paquet de données émis est PERDU (jamais reçu, à aucune capture) avec la probabilité
//! injectée, sinon reçu à chaque capture de son état (recaptures). Fenêtres `packets` d'une
//! seconde calculées comme `PacketWindow` du récepteur Android (identités distinctes, vues pour
//! la première fois = absentes de la fenêtre précédente). Pause du récepteur, pause de
//! l'émetteur et période non verrouillée : fenêtres à écarter.
//!
//! Vérité d'une fenêtre : états dont la première capture effective (verrouillée, hors pause)
//! est ingérée dans la fenêtre ; paquets de données de ces états et paquets perdus parmi eux.

mod common;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use common::{run, run_json, s, temp_dir};
use serde_json::{json, Value};
use vorqalux_cli::common::SplitMix64;

const HZ: f64 = 120.0;
const HOLDS: [u64; 4] = [12, 6, 6, 6];
const NAMES: [&str; 4] = ["B", "H", "V", "D"];
/// Présentation 0 de l'émetteur sur l'horloge du récepteur (s) ; non entier, pour que les
/// débuts d'états ne tombent pas sur les bornes des fenêtres d'une seconde.
const OFF: f64 = 3.0371;
const UNC: f64 = 0.05;
const LAT: f64 = 0.02;
const FPS: f64 = 30.0;
/// Pause de l'émetteur (horloge de l'émetteur), pause et décrochage du récepteur (horloge du
/// récepteur).
const TX_PAUSE: (f64, f64) = (60.0, 62.0);
const RX_PAUSE: (f64, f64) = (40.3, 42.6);
const UNLOCK: (f64, f64) = (80.0, 83.0);

#[derive(Clone, Copy)]
enum Loss {
    /// Perte indépendante de probabilité p par paquet émis.
    Independent(f64),
    /// Pertes groupées : chaîne de Markov par tranche de 0,25 s (horloge de l'émetteur),
    /// probabilité de perte `bad` dans l'état mauvais, `good` sinon.
    Bursty {
        good: f64,
        bad: f64,
        enter: f64,
        leave: f64,
    },
    /// Perte déterministe : un paquet de données émis sur N, par voie (sous-dispersion).
    Periodic(u64),
}

/// Paramètres de la chaîne. `BASE` reproduit exactement la chaîne des premiers tests (même
/// suite aléatoire) ; les variantes tirent leurs aléas d'un second générateur.
#[derive(Clone, Copy)]
struct Cfg {
    /// Présentation 0 de l'émetteur sur l'horloge du récepteur (s).
    off: f64,
    /// Images par seconde de la caméra.
    fps: f64,
    /// Latence d'ingestion, uniforme dans [min, max] (s).
    lat: (f64, f64),
    /// Durée de chaque fenêtre `packets` : 1 s + uniforme dans [min, max] (s).
    window_jitter: (f64, f64),
    /// Lignes `present` perdues au hasard (file pleine), jamais la première.
    drop_lines: f64,
    /// Ligne `end` avec l'objet `emission` (packets_data par voie, journal_dropped).
    end_line: bool,
}

const BASE: Cfg = Cfg {
    off: OFF,
    fps: FPS,
    lat: (LAT, LAT),
    window_jitter: (0.0, 0.0),
    drop_lines: 0.0,
    end_line: false,
};

struct TxStateT {
    t: f64,
    data: u64,
    ids: Vec<u64>,
    lost: Vec<bool>,
    /// Fenêtre (indice) de la première capture effective, si l'état a été vu.
    first_window: Option<usize>,
}

struct Chain {
    rx: PathBuf,
    txlog: PathBuf,
    /// Vérité par fenêtre et par voie : (paquets de données des états vus pour la première fois
    /// dans la fenêtre, paquets perdus parmi eux).
    truth: Vec<[(u64, u64); 4]>,
    /// `data_first_seen` écrit, par fenêtre et par voie.
    first_seen: Vec<[u64; 4]>,
    /// Bornes des fenêtres sur l'horloge du récepteur (s) : fenêtre k = [ticks[k], ticks[k+1]).
    ticks: Vec<f64>,
    /// Présentation 0 de l'émetteur sur l'horloge du récepteur (s).
    off: f64,
    /// Paquets de données affichés par voie (toute l'émission) et durée de l'émission (s).
    packets_data: [u64; 4],
    duration_s: f64,
    /// Lignes `present` retirées du journal.
    dropped: u64,
}

fn build_chain(dir: &Path, loss: Loss, seconds: f64, seed: u64) -> Chain {
    build_chain_cfg(dir, loss, seconds, seed, BASE)
}

fn build_chain_cfg(dir: &Path, loss: Loss, seconds: f64, seed: u64, cfg: Cfg) -> Chain {
    let mut rng = SplitMix64(seed);
    // Aléas des variantes (latence, fenêtres, lignes perdues) : générateur séparé, pour que la
    // chaîne `BASE` reste identique à celle des premiers tests.
    let mut rng2 = SplitMix64(seed ^ 0x5bd1_e995_9e37_79b9);
    let uniform = |r: &mut SplitMix64, (a, b): (f64, f64)| {
        if b > a {
            a + (b - a) * r.unit()
        } else {
            a
        }
    };
    let mut periodic_count = [0u64; 4];
    // --- Émetteur : présentations, états neufs, pertes décidées à l'émission.
    let n_pres = (seconds * HZ) as u64;
    let slot = 0.25;
    let mut bad_slots = Vec::new();
    if let Loss::Bursty { enter, leave, .. } = loss {
        let mut bad = false;
        for _ in 0..=((seconds / slot) as usize + 1) {
            bad = if bad {
                rng.unit() >= leave
            } else {
                rng.unit() < enter
            };
            bad_slots.push(bad);
        }
    }
    let mut states: [Vec<TxStateT>; 4] = Default::default();
    let mut log = String::new();
    let t_base: u64 = 5_000_000_000;
    let mut logical = 0u64;
    let mut prev_ns: Option<u64> = None;
    let mut dropped = 0u64;
    for n in 0..n_pres {
        let tau = n as f64 / HZ;
        let t_ns = t_base + (tau * 1e9).round() as u64;
        let paused = tau >= TX_PAUSE.0 && tau < TX_PAUSE.1;
        let mut updated = String::new();
        let mut st_json = Vec::new();
        if !paused {
            for li in 0..4 {
                if logical % HOLDS[li] != 0 {
                    continue;
                }
                let idx = states[li].len() as u64;
                let manifest = if idx % 8 == 0 { 2 } else { 1 };
                let data = 18 - manifest;
                let p = match loss {
                    Loss::Independent(p) => p,
                    Loss::Bursty { good, bad, .. } => {
                        if bad_slots[(tau / slot) as usize] {
                            bad
                        } else {
                            good
                        }
                    }
                    Loss::Periodic(_) => 0.0,
                };
                let ids: Vec<u64> = (0..data)
                    .map(|f| ((li as u64) << 32) | (idx << 8) | f)
                    .collect();
                let lost: Vec<bool> = match loss {
                    Loss::Periodic(n) => ids
                        .iter()
                        .map(|_| {
                            periodic_count[li] += 1;
                            periodic_count[li] % n == 0
                        })
                        .collect(),
                    _ => ids.iter().map(|_| rng.unit() < p).collect(),
                };
                updated.push_str(NAMES[li]);
                st_json.push(json!({
                    "lane": NAMES[li], "slot_first": idx * 18, "packets": 18,
                    "manifest": manifest, "data": data, "idle": 0, "source": data, "repair": 0,
                    "symbols_source": 2, "symbols_repair": 0,
                    "first_data": [li, idx, 0], "last_data": [li, idx, data - 1],
                }));
                states[li].push(TxStateT {
                    t: tau,
                    data,
                    ids,
                    lost,
                    first_window: None,
                });
            }
            logical += 1;
        }
        let mut line = json!({
            "event": "present", "run_id": "tx-synth", "presentation": n,
            "logical": logical.saturating_sub(1), "t_ns": t_ns,
            "missed_refreshes": 0, "paused": paused, "underflow": false, "updated": updated,
            "state_index": [0, 0, 0, 0], "states": st_json, "work_ns": null,
        });
        if let Some(p) = prev_ns {
            line["interval_ns"] = json!(t_ns - p);
        }
        prev_ns = Some(t_ns);
        if cfg.drop_lines > 0.0 && n > 0 && rng2.unit() < cfg.drop_lines {
            dropped += 1;
            continue;
        }
        writeln!(log, "{line}").unwrap();
    }
    let packets_data: [u64; 4] = std::array::from_fn(|li| states[li].iter().map(|s| s.data).sum());
    let duration_s = n_pres as f64 / HZ;
    if cfg.end_line {
        let lanes: Vec<Value> = (0..4)
            .map(|li| {
                json!({"lane": NAMES[li], "active": true,
                    "states_displayed": states[li].len(),
                    "packets": 18 * states[li].len() as u64,
                    "packets_manifest": 18 * states[li].len() as u64 - packets_data[li],
                    "packets_data": packets_data[li], "packets_idle": 0})
            })
            .collect();
        writeln!(
            log,
            "{}",
            json!({"event": "end", "run_id": "tx-synth", "emission": {
                "emission_version": 1, "run_id": "tx-synth", "first_present_ns": t_base,
                "duration_s": duration_s, "paused_s": TX_PAUSE.1 - TX_PAUSE.0,
                "presentations": n_pres, "journal_dropped": dropped,
                "journal_truncated": 0, "lanes": lanes}})
        )
        .unwrap();
    }
    let txlog = dir.join("txlog.jsonl");
    std::fs::write(&txlog, log).unwrap();

    // --- Récepteur : captures, fenêtres `packets` d'environ une seconde.
    let rx_end = cfg.off + seconds + 2.0;
    let mut ticks = vec![0.0f64];
    while *ticks.last().unwrap() < rx_end {
        let last = *ticks.last().unwrap();
        ticks.push(last + 1.0 + uniform(&mut rng2, cfg.window_jitter));
    }
    let n_win = ticks.len() - 1;
    let mut ids_w: Vec<[Vec<u64>; 4]> = (0..n_win).map(|_| Default::default()).collect();
    let mut frames: Vec<(f64, bool, bool)> = Vec::new();
    let mut j = 0u64;
    loop {
        let t = 0.0113 + j as f64 / cfg.fps + (rng.unit() - 0.5) * 0.002;
        j += 1;
        if t >= rx_end - 0.1 {
            break;
        }
        let paused = t >= RX_PAUSE.0 && t < RX_PAUSE.1;
        let locked = !(t >= UNLOCK.0 && t < UNLOCK.1);
        frames.push((t, paused, locked));
        if paused || !locked {
            continue;
        }
        let tau = t - cfg.off;
        let lat = uniform(&mut rng2, cfg.lat);
        let Some(k) = ticks.partition_point(|&x| x <= t + lat).checked_sub(1) else {
            continue;
        };
        if tau < 0.0 || k >= n_win {
            continue;
        }
        for li in 0..4 {
            let lane = &mut states[li];
            let i = lane.partition_point(|s| s.t <= tau);
            let Some(st) = i.checked_sub(1).map(|i| &mut lane[i]) else {
                continue;
            };
            // Latence variable : une capture plus tardive peut être ingérée plus tôt.
            st.first_window = Some(st.first_window.map_or(k, |f| f.min(k)));
            for (id, lost) in st.ids.iter().zip(&st.lost) {
                if !lost {
                    ids_w[k][li].push(*id);
                }
            }
        }
    }
    let mut truth = vec![[(0u64, 0u64); 4]; n_win];
    for (li, lane) in states.iter().enumerate() {
        for st in lane {
            if let Some(k) = st.first_window {
                truth[k][li].0 += st.data;
                truth[k][li].1 += st.lost.iter().filter(|l| **l).count() as u64;
            }
        }
    }
    let mut rx = String::new();
    let line = |v: Value| format!("{v}\n");
    rx += &line(
        json!({"run_id": "rx-synth", "monotonic_ns": 0, "source": "simulation",
        "event": "start", "lane": null}),
    );
    let mut prev: [BTreeSet<u64>; 4] = Default::default();
    let mut first_seen = vec![[0u64; 4]; n_win];
    let (mut seen, mut demod, mut locked) = (0u64, 0u64, 0u64);
    let mut fi = 0usize;
    let mut valid = 0u64;
    let ns_of = |x: f64| (x * 1e9).round() as u64;
    for k in 0..=n_win {
        // Relevé à ticks[k] : images capturées avant.
        while fi < frames.len() && frames[fi].0 < ticks[k] {
            let (_, p, l) = frames[fi];
            seen += 1;
            if !p {
                demod += 1;
                if l {
                    locked += 1;
                }
            }
            fi += 1;
        }
        if k > 0 {
            valid += ids_w[k - 1].iter().map(|v| v.len() as u64).sum::<u64>();
        }
        let ns = ns_of(ticks[k]);
        rx += &line(
            json!({"run_id": "rx-synth", "monotonic_ns": ns, "source": "simulation",
            "event": "progress", "lane": null, "funnel": {"funnel_version": 1,
            "phy_frames_seen": seen, "phy_frames_demodulated": demod,
            "phy_frames_locked": locked, "phy_rs_attempts": valid,
            "phy_packets_valid": valid, "phy_rs_failures": 0}}),
        );
        if k == 0 {
            continue;
        }
        let w = k - 1;
        let mut lanes = Vec::new();
        for li in 0..4 {
            let all = &ids_w[w][li];
            let set: BTreeSet<u64> = all.iter().copied().collect();
            let first = set.iter().filter(|id| !prev[li].contains(id)).count() as u64;
            first_seen[w][li] = first;
            lanes.push(json!({"lane": NAMES[li], "data": all.len(),
                "data_distinct": set.len(), "data_first_seen": first,
                "data_recaptures": all.len() - set.len(), "data_untracked": 0,
                "manifest": 0, "idle": 0, "refused_or_paused": 0}));
            prev[li] = set;
        }
        rx += &line(
            json!({"run_id": "rx-synth", "monotonic_ns": ns, "source": "simulation",
            "event": "packets", "lane": null, "funnel": null,
            "packets": {"window_start_ns": ns_of(ticks[w]),
                "window_end_ns": ns, "ids_per_lane": 4096, "lanes": lanes}}),
        );
        if ticks[w] < RX_PAUSE.0 && RX_PAUSE.0 < ticks[k] {
            rx += &line(json!({"run_id": "rx-synth",
                "monotonic_ns": (RX_PAUSE.0 * 1e9) as u64, "source": "simulation",
                "event": "pause", "lane": null}));
        }
        if ticks[w] < RX_PAUSE.1 && RX_PAUSE.1 < ticks[k] {
            rx += &line(json!({"run_id": "rx-synth",
                "monotonic_ns": (RX_PAUSE.1 * 1e9) as u64, "source": "simulation",
                "event": "resume", "lane": null}));
        }
    }
    let rx_path = dir.join("rx.jsonl");
    std::fs::write(&rx_path, rx).unwrap();
    Chain {
        rx: rx_path,
        txlog,
        truth,
        first_seen,
        ticks,
        off: cfg.off,
        packets_data,
        duration_s,
        dropped,
    }
}

/// Fenêtre de la chaîne qui commence à `t` (s, horloge du récepteur).
fn window_index(c: &Chain, t: f64) -> usize {
    c.ticks.partition_point(|&x| x < t - 1e-6)
}

fn analyze(c: &Chain) -> Value {
    analyze_unc(c, UNC)
}

fn analyze_unc(c: &Chain, unc: f64) -> Value {
    run_json(
        &[
            "analyze-trace",
            &s(&c.rx),
            "--txlog",
            &s(&c.txlog),
            "--offset-s",
            &c.off.to_string(),
            "--offset-uncertainty-s",
            &unc.to_string(),
            "--json",
        ],
        0,
    )
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("nombre attendu : {v}"))
}

/// Vérité sur les fenêtres retenues par l'analyse : (affichés, perdus) par voie ; vérifie au
/// passage que `premiere_vue` lu est celui écrit.
fn truth_on_retained(c: &Chain, p: &Value) -> [(u64, u64); 4] {
    let mut out = [(0u64, 0u64); 4];
    for it in p["intervalles"].as_array().unwrap() {
        let k = window_index(c, f(&it["t_debut_s"]));
        for v in it["voies"].as_array().unwrap() {
            let li = NAMES.iter().position(|n| v["voie"] == *n).unwrap();
            assert_eq!(v["premiere_vue"].as_u64(), Some(c.first_seen[k][li]));
        }
        if it["retenue"] == true {
            for (li, o) in out.iter_mut().enumerate() {
                o.0 += c.truth[k][li].0;
                o.1 += c.truth[k][li].1;
            }
        }
    }
    out
}

/// Perte indépendante injectée (3 % par paquet émis) : le taux retrouvé encadre la perte vraie
/// de chaque voie, l'indicateur ne rejette pas l'indépendance ; fenêtres écartées pour les
/// pauses des deux côtés, le décrochage et les bords du journal.
#[test]
fn injected_independent_loss_is_bracketed_per_lane() {
    let dir = temp_dir("pkt-indep");
    let c = build_chain(&dir, Loss::Independent(0.03), 100.0, 7);
    let a = analyze(&c);
    let p = &a["perte_par_paquet_emis"];
    assert_eq!(p["methode"], "journal", "{p}");
    assert_eq!(p["alignement_methode"], "declare");
    assert_eq!(
        a["entrees"][0]["lignes_paquets"].as_u64(),
        Some(c.first_seen.len() as u64)
    );
    assert_eq!(a["entrees"][0]["evenements_inconnus"], 0);
    let ex = &p["exclues"];
    assert!(ex["pause_recepteur"].as_u64().unwrap() >= 3, "{ex}");
    assert!(ex["pause_emetteur"].as_u64().unwrap() >= 2, "{ex}");
    assert!(ex["non_verrouille"].as_u64().unwrap() >= 3, "{ex}");
    assert!(ex["hors_journal"].as_u64().unwrap() >= 4, "{ex}");
    assert!(p["fenetres_retenues"].as_u64().unwrap() >= 80, "{p}");
    let truth = truth_on_retained(&c, p);
    let voies = p["voies"].as_array().unwrap();
    assert_eq!(voies.len(), 4);
    for (li, v) in voies.iter().enumerate() {
        assert_eq!(v["voie"], NAMES[li]);
        let (em, lost) = truth[li];
        let real = lost as f64 / em as f64;
        let (lo, mid, hi) = (
            f(&v["taux_perte_min"]),
            f(&v["taux_perte"]),
            f(&v["taux_perte_max"]),
        );
        eprintln!(
            "voie {} : vérité {real:.5} ({lost}/{em}) ; analyse {mid:.5} [{lo:.5}, {hi:.5}] ; {}",
            NAMES[li], v["correlation"]["verdict"]
        );
        assert!(
            lo <= real && real <= hi,
            "voie {} : {real} hors de [{lo}, {hi}]",
            NAMES[li]
        );
        assert!(
            (mid - real).abs() < 0.005,
            "voie {} : {mid} vs {real}",
            NAMES[li]
        );
        assert!(hi - lo < 0.03, "bornes trop larges : [{lo}, {hi}]");
        // La perte injectée (3 %) est dans les bornes à l'erreur d'échantillonnage près.
        let sd = (0.03f64 * 0.97 / em as f64).sqrt();
        assert!(lo - 4.0 * sd <= 0.03 && 0.03 <= hi + 4.0 * sd);
        assert_eq!(v["hors_domaine"], false);
        // Recaptures : B est vue environ trois fois par état, les détails 1,5 fois.
        let cap = f(&v["captures_par_paquet_distinct"]);
        if li == 0 {
            assert!((2.7..3.3).contains(&cap), "B : {cap}");
        } else {
            assert!((1.3..1.7).contains(&cap), "{} : {cap}", NAMES[li]);
        }
        let verdict = v["correlation"]["verdict"].as_str().unwrap();
        assert!(!verdict.starts_with("pertes groupées"), "{verdict}");
    }
    // Au moins trois voies concluent explicitement à la compatibilité.
    let compatible = voies
        .iter()
        .filter(|v| {
            v["correlation"]["verdict"]
                .as_str()
                .unwrap()
                .starts_with("compatible")
        })
        .count();
    assert!(compatible >= 3, "{compatible}");
    // Texte : la ligne de perte par paquet émis est écrite et étiquetée.
    let out = run(&[
        "analyze-trace",
        &s(&c.rx),
        "--txlog",
        &s(&c.txlog),
        "--offset-s",
        &OFF.to_string(),
        "--offset-uncertainty-s",
        &UNC.to_string(),
    ]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("[SIMULATION] perte par paquet émis (méthode journal"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Pertes groupées (rafales d'environ une seconde, ≈ 3 % en moyenne) : le taux moyen reste
/// encadré, l'indicateur rejette l'indépendance.
#[test]
fn injected_bursty_loss_is_flagged_as_grouped() {
    let dir = temp_dir("pkt-burst");
    let c = build_chain(
        &dir,
        Loss::Bursty {
            good: 0.005,
            bad: 0.2,
            enter: 0.04,
            leave: 0.25,
        },
        200.0,
        11,
    );
    let a = analyze(&c);
    let p = &a["perte_par_paquet_emis"];
    let truth = truth_on_retained(&c, p);
    let mut grouped = 0;
    for (li, v) in p["voies"].as_array().unwrap().iter().enumerate() {
        let (em, lost) = truth[li];
        let real = lost as f64 / em as f64;
        let (lo, hi) = (f(&v["taux_perte_min"]), f(&v["taux_perte_max"]));
        let verdict = v["correlation"]["verdict"].as_str().unwrap();
        eprintln!(
            "voie {} : vérité {real:.5} ; analyse {:.5} [{lo:.5}, {hi:.5}] ; {verdict}",
            NAMES[li],
            f(&v["taux_perte"])
        );
        assert!(
            lo <= real && real <= hi,
            "voie {} : {real} hors de [{lo}, {hi}]",
            NAMES[li]
        );
        assert!(!verdict.starts_with("compatible"), "{verdict}");
        if verdict.starts_with("pertes groupées") {
            grouped += 1;
        }
    }
    assert_eq!(grouped, 4);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Relecture adverse, défauts 1 et 3 : caméra non commensurable avec l'écran (29,97 i/s), latence
/// d'ingestion constante ou variable, fenêtres de durée régulière ou irrégulière. L'attribution
/// centrale des états aux fenêtres se trompe alors d'un état entier (± 16 paquets) aux bornes,
/// avec une erreur qui dérive lentement : des pertes INDÉPENDANTES ne doivent jamais être
/// déclarées groupées ni sous-dispersées, et la perte vraie reste dans les bornes. Les
/// indicateurs secondaires dégénérés (blocs sans perte, plus longue suite) ne sont plus écrits.
#[test]
fn independent_loss_with_incommensurate_camera_is_never_flagged_grouped() {
    // (présentation 0 sur l'horloge du récepteur, images par seconde, latence d'ingestion, gigue
    // de durée des fenêtres, incertitude déclarée). Avec 7,6543 s (valeur de la relecture), les
    // états de B commencent à x,x543 s : leur première vue (latence 20 ms + 0 à 33 ms) chevauche
    // la borne des fenêtres et la phase de la caméra décide du côté.
    let cases = [
        (7.6543, 29.97, (0.02, 0.02), (0.0, 0.0), 0.02),
        (7.6543, 29.97, (0.01, 0.09), (-0.02, 0.08), 0.1),
        (OFF, 29.97, (0.02, 0.02), (0.0, 0.0), 0.02),
    ];
    let mut verdicts = Vec::new();
    let mut secondary = Vec::new();
    for (ci, &(off, fps, lat, window_jitter, unc)) in cases.iter().enumerate() {
        for seed in 21..24u64 {
            let dir = temp_dir(&format!("pkt-incomm-{ci}-{seed}"));
            let cfg = Cfg {
                off,
                fps,
                lat,
                window_jitter,
                ..BASE
            };
            let c = build_chain_cfg(&dir, Loss::Independent(0.03), 300.0, seed, cfg);
            let a = analyze_unc(&c, unc);
            let p = &a["perte_par_paquet_emis"];
            assert_eq!(p["methode"], "journal", "{p}");
            let truth = truth_on_retained(&c, p);
            for (li, v) in p["voies"].as_array().unwrap().iter().enumerate() {
                let (em, lost) = truth[li];
                let real = lost as f64 / em as f64;
                let (lo, hi) = (f(&v["taux_perte_min"]), f(&v["taux_perte_max"]));
                let corr = &v["correlation"];
                let verdict = corr["verdict"].as_str().unwrap().to_string();
                eprintln!(
                    "cas {ci} graine {seed} voie {} : vérité {real:.5} ; analyse {:.5} [{lo:.5}, {hi:.5}] ; {verdict}",
                    NAMES[li],
                    f(&v["taux_perte"])
                );
                assert!(
                    lo <= real && real <= hi,
                    "cas {ci} graine {seed} voie {} : {real} hors de [{lo}, {hi}]",
                    NAMES[li]
                );
                for k in [
                    "blocs_sans_perte",
                    "blocs_sans_perte_attendus",
                    "plus_longue_suite_avec_pertes",
                    "plus_longue_suite_attendue",
                ] {
                    if corr.get(k).is_some() {
                        secondary.push(format!("{k} : {}", corr[k]));
                    }
                }
                verdicts.push(verdict);
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
    let grouped = verdicts
        .iter()
        .filter(|v| v.starts_with("pertes groupées"))
        .count();
    let under = verdicts
        .iter()
        .filter(|v| v.starts_with("sous-dispersion"))
        .count();
    assert_eq!((grouped, under), (0, 0), "{verdicts:#?}");
    assert!(secondary.is_empty(), "{secondary:?}");
}

/// Relecture adverse, défaut 4 : perte déterministe et périodique (un paquet émis sur 33 par
/// voie) : moins dispersée que des pertes indépendantes, elle doit être signalée comme telle et
/// non déclarée « compatible ». La perte vraie reste dans les bornes.
#[test]
fn periodic_loss_is_flagged_as_underdispersed() {
    let dir = temp_dir("pkt-periodic");
    let c = build_chain(&dir, Loss::Periodic(33), 300.0, 5);
    let a = analyze(&c);
    let p = &a["perte_par_paquet_emis"];
    let truth = truth_on_retained(&c, p);
    for (li, v) in p["voies"].as_array().unwrap().iter().enumerate() {
        let (em, lost) = truth[li];
        let real = lost as f64 / em as f64;
        let (lo, hi) = (f(&v["taux_perte_min"]), f(&v["taux_perte_max"]));
        let verdict = v["correlation"]["verdict"].as_str().unwrap();
        eprintln!(
            "voie {} : vérité {real:.5} ; analyse {:.5} [{lo:.5}, {hi:.5}] ; {verdict}",
            NAMES[li],
            f(&v["taux_perte"])
        );
        assert!(lo <= real && real <= hi, "{real} hors de [{lo}, {hi}]");
        assert!(verdict.starts_with("sous-dispersion"), "{verdict}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Relecture adverse, défaut 2 : lignes `present` perdues au hasard (file pleine,
/// `journal_dropped` > 0). Les paquets affichés sont sous-comptés : la borne haute de la perte
/// doit être élargie du déficit de la voie (ligne `end`) pour encadrer encore la vérité ; sans
/// ligne `end`, les numéros de présentation manquants révèlent la perte de lignes et la borne
/// haute devient `null`.
#[test]
fn dropped_journal_lines_widen_the_upper_bound() {
    let dir = temp_dir("pkt-dropped");
    let cfg = Cfg {
        drop_lines: 0.01,
        end_line: true,
        ..BASE
    };
    let c = build_chain_cfg(&dir, Loss::Independent(0.03), 200.0, 42, cfg);
    assert!(c.dropped > 100, "{}", c.dropped);
    let a = analyze(&c);
    let p = &a["perte_par_paquet_emis"];
    let truth = truth_on_retained(&c, p);
    for (li, v) in p["voies"].as_array().unwrap().iter().enumerate() {
        let (em, lost) = truth[li];
        let real = lost as f64 / em as f64;
        let (lo, hi) = (f(&v["taux_perte_min"]), f(&v["taux_perte_max"]));
        eprintln!(
            "voie {} : vérité {real:.5} ; analyse {:.5} [{lo:.5}, {hi:.5}] ; {}",
            NAMES[li],
            f(&v["taux_perte"]),
            v["note"]
        );
        assert!(
            lo <= real && real <= hi,
            "voie {} : {real} hors de [{lo}, {hi}]",
            NAMES[li]
        );
        assert!(
            v["note"]
                .as_str()
                .unwrap_or("")
                .contains("journal incomplet"),
            "{v}"
        );
        // Lignes perdues au hasard : la valeur centrale corrigée au prorata du déficit reste
        // proche de la vérité.
        let mid = f(&v["taux_perte"]);
        assert!(
            (mid - real).abs() < 0.006,
            "voie {} : {mid} vs {real}",
            NAMES[li]
        );
        // Corrélation : non concluante (affichés par fenêtre sous-comptés).
        let verdict = v["correlation"]["verdict"].as_str().unwrap();
        assert!(
            verdict.starts_with("non concluant : journal incomplet"),
            "{verdict}"
        );
    }
    // Lignes perdues comptées par les numéros de présentation absents (la dernière peut manquer
    // sans laisser de trou).
    let missing = a["emission"]["journal"]["presentations_manquantes"]
        .as_u64()
        .unwrap();
    assert!(
        missing <= c.dropped && missing + 5 >= c.dropped,
        "{missing} / {}",
        c.dropped
    );
    // Même journal sans ligne `end` : déficit inconnu, borne haute null (jamais fabriquée).
    let text = std::fs::read_to_string(&c.txlog).unwrap();
    let no_end: String = text
        .lines()
        .filter(|l| !l.contains("\"event\":\"end\""))
        .map(|l| format!("{l}\n"))
        .collect();
    assert!(no_end.len() < text.len());
    let txlog2 = dir.join("txlog_sans_end.jsonl");
    std::fs::write(&txlog2, no_end).unwrap();
    let a = run_json(
        &[
            "analyze-trace",
            &s(&c.rx),
            "--txlog",
            &s(&txlog2),
            "--offset-s",
            &OFF.to_string(),
            "--offset-uncertainty-s",
            &UNC.to_string(),
            "--json",
        ],
        0,
    );
    for v in a["perte_par_paquet_emis"]["voies"].as_array().unwrap() {
        assert!(v["taux_perte_max"].is_null(), "{v}");
        assert!(v["taux_perte_min"].as_f64().is_some(), "{v}");
        assert!(
            v["note"].as_str().unwrap().contains("journal incomplet"),
            "{v}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Relecture adverse, défaut 5 : repli sans journal (bilan `emission` seul) avec une pause de
/// l'émetteur de 2 s. La position des pauses est inconnue : la valeur centrale les répartit
/// uniformément sur l'émission (au lieu de les ignorer, ce qui surestimait la perte) et la note
/// de voie donne l'étendue due à leur position.
#[test]
fn stationary_fallback_spreads_emitter_pauses() {
    let dir = temp_dir("pkt-stationary");
    let c = build_chain(&dir, Loss::Independent(0.03), 100.0, 7);
    let lanes: Vec<Value> = (0..4)
        .map(|li| {
            json!({"lane": NAMES[li], "active": true, "packets": 0,
                "packets_manifest": 0, "packets_data": c.packets_data[li], "packets_idle": 0})
        })
        .collect();
    let bilan = dir.join("bilan.json");
    std::fs::write(
        &bilan,
        json!({"emission": {"emission_version": 1, "duration_s": c.duration_s,
            "paused_s": TX_PAUSE.1 - TX_PAUSE.0, "lanes": lanes}})
        .to_string(),
    )
    .unwrap();
    let a = run_json(
        &[
            "analyze-trace",
            &s(&c.rx),
            "--tx",
            &s(&bilan),
            "--offset-s",
            &OFF.to_string(),
            "--json",
        ],
        0,
    );
    let p = &a["perte_par_paquet_emis"];
    assert_eq!(p["methode"], "bilan_stationnaire", "{p}");
    let truth = truth_on_retained(&c, p);
    for (li, v) in p["voies"].as_array().unwrap().iter().enumerate() {
        let (em, lost) = truth[li];
        let real = lost as f64 / em as f64;
        let mid = f(&v["taux_perte"]);
        eprintln!(
            "voie {} : vérité {real:.5} ; repli {mid:.5} ; {}",
            NAMES[li], v["note"]
        );
        assert!(
            (mid - real).abs() < 0.01,
            "voie {} : {mid} vs {real}",
            NAMES[li]
        );
        assert!(v["taux_perte_min"].is_null() && v["taux_perte_max"].is_null());
        assert!(v["note"].as_str().unwrap().contains("pause"), "{v}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Aucune perte injectée : bornes contenant 0, aucun taux hors domaine non signalé ; sans
/// recalage : perte non calculée mais comptes du récepteur donnés ; journal d'un format
/// antérieur (sans `data`) : perte `null`.
#[test]
fn no_loss_and_missing_alignment_or_data_give_null_not_zero() {
    let dir = temp_dir("pkt-none");
    let c = build_chain(&dir, Loss::Independent(0.0), 60.0, 3);
    let a = analyze(&c);
    let p = &a["perte_par_paquet_emis"];
    for v in p["voies"].as_array().unwrap() {
        let (lo, hi) = (f(&v["taux_perte_min"]), f(&v["taux_perte_max"]));
        assert!(lo <= 0.0 && 0.0 <= hi, "[{lo}, {hi}]");
        let mid = f(&v["taux_perte"]);
        assert!(mid.abs() < 0.005, "{mid}");
        // Un taux brut négatif est signalé, jamais tronqué en silence.
        let out_of_range = [lo, mid, hi].iter().any(|x| !(0.0..=1.0).contains(x));
        assert_eq!(v["hors_domaine"], out_of_range);
        if out_of_range {
            assert!(v["note"].as_str().unwrap().contains("hors de [0, 1]"));
        }
    }
    // Sans recalage (ni --offset-s, ni UTC) : méthode aucune, taux null, comptes présents.
    let a = run_json(
        &[
            "analyze-trace",
            &s(&c.rx),
            "--txlog",
            &s(&c.txlog),
            "--json",
        ],
        0,
    );
    let p = &a["perte_par_paquet_emis"];
    assert_eq!(p["methode"], "aucune");
    let b = &p["voies"][0];
    assert!(b["taux_perte"].is_null() && b["emis"].is_null());
    assert!(b["premiere_vue"].as_u64().unwrap() > 0);
    // Journal sans champ data par état : perte null (aucun 0 fabriqué).
    let old = dir.join("old.jsonl");
    let text = std::fs::read_to_string(&c.txlog).unwrap();
    let stripped: String = text
        .lines()
        .map(|l| {
            let mut v: Value = serde_json::from_str(l).unwrap();
            for st in v["states"].as_array_mut().unwrap() {
                st.as_object_mut().unwrap().remove("data");
            }
            format!("{v}\n")
        })
        .collect();
    std::fs::write(&old, stripped).unwrap();
    let a = run_json(
        &[
            "analyze-trace",
            &s(&c.rx),
            "--txlog",
            &s(&old),
            "--offset-s",
            "3",
            "--json",
        ],
        0,
    );
    let p = &a["perte_par_paquet_emis"];
    assert_eq!(p["methode"], "aucune");
    assert!(p["voies"][0]["taux_perte"].is_null());
    assert!(
        a["emission"]["journal"]["etats_sans_donnees"]
            .as_u64()
            .unwrap()
            > 0
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Entrées hostiles : lignes `packets` à champs absents, nuls, de mauvais type, incohérents,
/// désordonnés ou énormes ; journal à états sans voie. Jamais de panique, comptes exacts.
#[test]
fn hostile_packets_lines_are_counted_not_fatal() {
    let dir = temp_dir("pkt-hostile");
    let trace = dir.join("rx.jsonl");
    let mut t = String::new();
    let prog = |k: u64| {
        format!(
            "{}\n",
            json!({"run_id": "r", "monotonic_ns": k * 1_000_000_000, "source": "materiel",
                "event": "progress", "lane": null, "funnel": {"funnel_version": 1,
                "phy_frames_seen": k * 30, "phy_frames_demodulated": k * 30,
                "phy_frames_locked": k * 30, "phy_packets_valid": k * 100}})
        )
    };
    let pk = |a: u64, b: u64, lanes: Value| {
        format!(
            "{}\n",
            json!({"run_id": "r", "monotonic_ns": b * 1_000_000_000, "source": "materiel",
                "event": "packets", "lane": null, "packets": {"window_start_ns": a * 1_000_000_000,
                "window_end_ns": b * 1_000_000_000, "lanes": lanes}})
        )
    };
    let good = json!([{"lane": "B", "data": 30, "data_distinct": 10, "data_first_seen": 10,
        "data_recaptures": 20, "data_untracked": 0}]);
    for k in 0..=10 {
        t += &prog(k);
    }
    t += &pk(0, 1, good.clone());
    // Bornes absentes, nulles, inversées : lignes invalides.
    t += "{\"run_id\":\"r\",\"monotonic_ns\":1,\"event\":\"packets\",\"packets\":{}}\n";
    t += "{\"run_id\":\"r\",\"monotonic_ns\":1,\"event\":\"packets\",\"packets\":{\"window_start_ns\":null,\"window_end_ns\":null}}\n";
    t += &pk(5, 4, good.clone());
    // Type faux : ligne JSON invalide pour le schéma.
    t += "{\"run_id\":\"r\",\"monotonic_ns\":1,\"event\":\"packets\",\"packets\":{\"window_start_ns\":\"x\"}}\n";
    // Voies incohérentes : first_seen > distinct, lettre inconnue, voie répétée, data absent,
    // compteurs à u64::MAX.
    t += &pk(
        1,
        2,
        json!([
            {"lane": "B", "data": 5, "data_distinct": 3, "data_first_seen": 4},
            {"lane": "Z", "data": 1, "data_first_seen": 1},
            {"lane": "H", "data": 2, "data_distinct": 2, "data_first_seen": 2, "data_recaptures": 0},
            {"lane": "H", "data": 2, "data_distinct": 2, "data_first_seen": 2, "data_recaptures": 0},
            {"lane": "V", "data_first_seen": 1},
            {"lane": "D", "data": u64::MAX, "data_distinct": u64::MAX, "data_first_seen": u64::MAX,
             "data_recaptures": 1, "data_untracked": 1},
        ]),
    );
    // Fenêtre qui recouvre la précédente, puis désordre (écrite avant une fenêtre antérieure).
    t += &pk(1, 3, good.clone());
    t += &pk(4, 5, good.clone());
    t += &pk(3, 4, good.clone());
    // Énorme tableau de voies (seules les 16 premières entrées sont lues).
    let many: Vec<Value> = (0..5000).map(|_| json!({"lane": "Q"})).collect();
    t += &pk(5, 6, Value::Array(many));
    std::fs::write(&trace, t).unwrap();
    // Journal hostile : états sans voie, voie inconnue, data null, ligne tronquée.
    let log = dir.join("tx.jsonl");
    let mut l = String::new();
    for n in 0..1200u64 {
        let states = if n % 6 == 0 {
            json!([{"lane": "B", "packets": 18, "data": 17, "first_data": [0, n, 0]},
                {"packets": 18, "data": 17}, {"lane": "X", "data": 17},
                {"lane": "H", "data": null}])
        } else {
            json!([])
        };
        writeln!(
            l,
            "{}",
            json!({"event": "present", "presentation": n, "t_ns": 1_000 + n * 8_333_333,
                "paused": false, "states": states})
        )
        .unwrap();
    }
    l += "{\"event\":\"present\",\"t_ns\":";
    std::fs::write(&log, l).unwrap();
    let a = run_json(
        &[
            "analyze-trace",
            &s(&trace),
            "--txlog",
            &s(&log),
            "--offset-s",
            "-2",
            "--json",
        ],
        0,
    );
    let e = &a["entrees"][0];
    // 9 lignes `packets` lisibles (la ligne au type faux est une ligne invalide).
    assert_eq!(e["lignes_paquets"], 9, "{e}");
    assert_eq!(e["lignes_paquets_invalides"], 3, "{e}");
    assert_eq!(e["lignes_invalides"], 1, "{e}");
    // 5 voies écartées dans la ligne incohérente, 16 (entrées lues au plus) dans l'énorme.
    assert_eq!(e["voies_paquets_incoherentes"], 5 + 16, "{e}");
    assert_eq!(e["fenetres_paquets_desordonnees"], 1, "{e}");
    let j = &a["emission"]["journal"];
    assert_eq!(j["lignes_invalides"], 1, "{j}");
    assert_eq!(j["etats_voie_inconnue"], 400, "{j}");
    // `"data": null` vaut absent : état sans donnée par type.
    assert_eq!(j["etats_sans_donnees"], 200, "{j}");
    let p = &a["perte_par_paquet_emis"];
    // H porte un état sans `data` : le journal ne permet pas le calcul (null, pas 0).
    assert_eq!(p["methode"], "aucune");
    for v in p["voies"].as_array().unwrap() {
        assert!(v["taux_perte"].is_null(), "{v}");
        for k in ["taux_perte_min", "taux_perte_max", "taux_reception"] {
            if let Some(x) = v[k].as_f64() {
                assert!(x.is_finite());
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Trace et journal longs (30 000 fenêtres `packets`, 30 000 s de journal à 10 états par
/// seconde et par voie B) : analyse en temps quasi linéaire (recherche dichotomique dans des
/// sommes préfixes), jamais quadratique.
#[test]
fn long_packet_trace_analysis_is_not_quadratic() {
    let dir = temp_dir("pkt-long");
    let n: u64 = 30_000;
    let trace = dir.join("rx.jsonl");
    let log = dir.join("tx.jsonl");
    {
        use std::io::Write as _;
        let mut w =
            std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(&trace).unwrap());
        for k in 0..=n {
            let ns = k * 1_000_000_000;
            writeln!(
                w,
                "{{\"run_id\":\"r\",\"monotonic_ns\":{ns},\"event\":\"progress\",\"lane\":null,\"funnel\":{{\"phy_frames_seen\":{f},\"phy_frames_demodulated\":{f},\"phy_frames_locked\":{f}}}}}",
                f = k * 30
            )
            .unwrap();
            if k > 0 {
                writeln!(
                    w,
                    "{{\"run_id\":\"r\",\"monotonic_ns\":{ns},\"event\":\"packets\",\"packets\":{{\"window_start_ns\":{},\"window_end_ns\":{ns},\"lanes\":[{{\"lane\":\"B\",\"data\":510,\"data_distinct\":170,\"data_first_seen\":165,\"data_recaptures\":340}}]}}}}",
                    ns - 1_000_000_000
                )
                .unwrap();
            }
        }
        w.flush().unwrap();
        let mut w =
            std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(&log).unwrap());
        for p in 0..n * 10 {
            writeln!(
                w,
                "{{\"event\":\"present\",\"presentation\":{p},\"t_ns\":{},\"paused\":false,\"states\":[{{\"lane\":\"B\",\"packets\":18,\"data\":17,\"first_data\":[0,{p},0]}}]}}",
                p * 100_000_000
            )
            .unwrap();
        }
        w.flush().unwrap();
    }
    let t0 = std::time::Instant::now();
    let a = run_json(
        &[
            "analyze-trace",
            &s(&trace),
            "--txlog",
            &s(&log),
            "--offset-s",
            "0",
            "--window",
            "0",
            "--json",
        ],
        0,
    );
    let secs = t0.elapsed().as_secs_f64();
    eprintln!(
        "analyse de {n} fenêtres packets et {} états : {secs:.2} s",
        n * 10
    );
    let p = &a["perte_par_paquet_emis"];
    assert_eq!(p["fenetres_lues"].as_u64(), Some(n));
    assert!(
        p["fenetres_retenues"].as_u64().unwrap() > n - 5,
        "{}",
        p["exclues"]
    );
    // 165 vus pour 170 affichés par seconde : perte 5/170.
    let b = &p["voies"][0];
    assert!((f(&b["taux_perte"]) - 5.0 / 170.0).abs() < 1e-3, "{b}");
    assert!(p["intervalles"].as_array().unwrap().len() <= 7_200);
    assert!(
        secs < 60.0,
        "analyse en {secs:.1} s : temps de calcul non linéaire"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
