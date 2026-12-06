//! Entonnoir de débits (docs/TRACE_FUNNEL.md) de bout en bout à travers `NativeSession`, comme
//! le ferait la couche JNI : images rendues par l'émetteur P0 réel, passées (ou non) par le canal
//! vq-sim, démodulées, ingérées ; trace JSONL relue ligne à ligne.
//!
//! Vérifie : invariants I1 à I10 sur chaque relevé `funnel` de la trace et de l'instantané,
//! `funnel` présent seulement sur les lignes `progress` sans voie, `complete` et `fail`, ligne
//! `packets` bornée et cohérente avec les compteurs, partage optique/repris après une reprise,
//! débits instantanés et moyens de l'instantané.
//!
//! Résultats de SIMULATION (simulation optique vq-sim ou image idéale) : aucune image ne vient
//! d'une caméra réelle.

mod common;

use std::time::{Duration, Instant};

use common::*;
use serde_json::Value;
use vq_ffi::session::funnel::{self as fun, CallerCounters, PacketWindow};
use vq_ffi::session::telemetry::Telemetry;
use vq_ffi::session::{FrameInput, NativeSession};
use vq_rx::{FragmentOutcome, FunnelGeometry, IngestOutcome, Limits, Receiver};
use vq_wire::PacketV1;

const SMALL: u64 = 48 * 1024;

/// Niveaux de la session active (non cumulés) : exclus du contrôle de monotonie.
const LEVELS: [&str; 4] = [
    "chunks_verified",
    "bytes_verified",
    "bytes_verified_optical",
    "bytes_verified_resumed",
];

fn u(f: &Value, k: &str) -> u64 {
    f[k].as_u64()
        .unwrap_or_else(|| panic!("{k} absent ou null : {f}"))
}

/// Invariants d'un relevé (docs/TRACE_FUNNEL.md §3), chemin V1 seul. Rend vrai si l'égalité
/// I6 (file d'ingestion vide) tient.
fn check_invariants(f: &Value) -> bool {
    assert_eq!(u(f, "funnel_version"), 1);
    for k in [
        "phy_frames_seen",
        "phy_frames_demodulated",
        "phy_frames_locked",
        "phy_lane_tiles_active",
        "phy_rs_attempts",
        "phy_packets_valid",
        "phy_rs_failures",
        "phy_low_snr",
        "phy_rs_corrected_bytes",
        "phy_packets_dropped",
        "packets_manifest",
        "packets_data",
        "symbols_completed",
    ] {
        u(f, k);
    }
    assert!(f["symbols_restored"].is_null(), "jamais mesuré : null");
    assert_eq!(
        u(f, "bulk_symbols_received") + u(f, "bulk_manifests_received"),
        0
    );
    assert_eq!(
        u(f, "symbols_dropped_collision") + u(f, "symbols_invalid_block"),
        0
    );
    // Capture : chaque étage est un sous-ensemble du précédent.
    assert!(u(f, "phy_frames_demodulated") <= u(f, "phy_frames_seen"));
    assert!(u(f, "phy_frames_locked") <= u(f, "phy_frames_demodulated"));
    // I1.
    assert_eq!(
        u(f, "packets_accepted"),
        u(f, "packets_ignored_paused")
            + u(f, "packets_idle")
            + u(f, "packets_manifest")
            + u(f, "packets_data"),
        "I1 : {f}"
    );
    // I2.
    assert_eq!(
        u(f, "packets_manifest") + u(f, "packets_data"),
        u(f, "fragments_new")
            + u(f, "fragments_duplicate")
            + u(f, "fragment_conflicts")
            + u(f, "fragments_for_verified_chunks"),
        "I2 : {f}"
    );
    // I3, I4.
    let symbols = u(f, "symbols_new")
        + u(f, "symbols_duplicate")
        + u(f, "symbol_conflicts")
        + u(f, "symbols_for_verified_chunks")
        + u(f, "symbols_after_complete")
        + u(f, "symbols_refused_block_full")
        + u(f, "symbols_refused_low_storage");
    let delivered = u(f, "symbols_completed") + u(f, "prebuffer_drained");
    assert!(symbols <= delivered, "I3 : {f}");
    assert!(u(f, "symbols_new") <= delivered, "I4 : {f}");
    // I5.
    assert!(
        u(f, "decode_attempts")
            >= u(f, "decode_successes") + u(f, "decode_fec_failures") + u(f, "merkle_failures"),
        "I5 : {f}"
    );
    assert_eq!(
        u(f, "decode_successes"),
        u(f, "chunks_committed"),
        "I5 : {f}"
    );
    // I6 : un paquet ingéré est toujours déjà compté côté PHY.
    let phy_out = u(f, "phy_packets_valid") - u(f, "phy_packets_dropped");
    let handed = u(f, "packets_accepted") + u(f, "packets_invalid");
    assert!(phy_out >= handed, "I6 : {f}");
    // I7.
    assert_eq!(
        u(f, "phy_packets_valid"),
        u(f, "phy_rs_attempts") - u(f, "phy_rs_failures"),
        "I7 : {f}"
    );
    // I8.
    if u(f, "commit_entries_replayed") == 0 {
        assert_eq!(f["bytes_verified_optical"], f["bytes_verified"], "I8 : {f}");
        assert_eq!(f["bytes_verified_resumed"], 0, "I8 : {f}");
    }
    if let (Some(o), Some(r)) = (
        f["bytes_verified_optical"].as_u64(),
        f["bytes_verified_resumed"].as_u64(),
    ) {
        assert_eq!(o + r, u(f, "bytes_verified"), "{f}");
    }
    phy_out == handed
}

/// I10 : tous les champs hors niveaux sont monotones d'un relevé au suivant.
fn check_monotone(prev: &Value, cur: &Value) {
    for (k, a) in prev.as_object().unwrap() {
        if LEVELS.contains(&k.as_str()) {
            continue;
        }
        let b = &cur[k];
        match (a.as_u64(), b.as_u64()) {
            (Some(a), Some(b)) => assert!(b >= a, "I10 : {k} recule de {a} à {b}"),
            (None, None) => {}
            _ => panic!("I10 : {k} passe de {a} à {b}"),
        }
    }
}

fn lines(path: &std::path::Path) -> Vec<Value> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn carries_funnel(r: &Value) -> bool {
    match r["event"].as_str().unwrap() {
        "progress" => r["lane"].is_null(),
        "complete" | "fail" => true,
        _ => false,
    }
}

/// Contrôles communs d'une trace : présence de `funnel`, invariants et monotonie ligne à
/// ligne, lignes `packets` bornées, contiguës et égales aux compteurs. Rend (relevés, lignes
/// `packets`).
fn check_trace(trace: &[Value], snapshot: &Value) -> (Vec<Value>, Vec<Value>) {
    let mut funnels: Vec<Value> = Vec::new();
    let mut windows: Vec<Value> = Vec::new();
    for r in trace {
        let line = r.to_string();
        if carries_funnel(r) {
            let f = r["funnel"].clone();
            assert!(f.is_object(), "funnel attendu : {line}");
            check_invariants(&f);
            if let Some(prev) = funnels.last() {
                check_monotone(prev, &f);
            }
            funnels.push(f);
        } else {
            assert!(r["funnel"].is_null(), "funnel inattendu : {line}");
        }
        if r["event"] == "packets" {
            assert!(
                line.len() < 4_096,
                "ligne packets bornée : {} octets",
                line.len()
            );
            for k in [
                "packets_valid",
                "unique_symbols",
                "verified_bytes",
                "rs_failures",
                "lane",
                "tiles",
            ] {
                assert!(r[k].is_null(), "{k} dans une ligne packets : {line}");
            }
            for k in vq_ffi::session::trace::REQUIRED_FIELDS {
                assert!(
                    r.as_object().unwrap().contains_key(k),
                    "{k} absent : {line}"
                );
            }
            windows.push(r["packets"].clone());
        } else {
            assert!(r["packets"].is_null(), "{line}");
        }
    }
    // Fenêtres contiguës, mémoire bornée, partition des paquets de données.
    let mut sums = [[0u64; 4]; 4];
    for (k, w) in windows.iter().enumerate() {
        let (s, e) = (u(w, "window_start_ns"), u(w, "window_end_ns"));
        assert!(e >= s, "{w}");
        if k > 0 {
            assert_eq!(s, u(&windows[k - 1], "window_end_ns"), "fenêtres contiguës");
        }
        let cap = u(w, "ids_per_lane");
        assert_eq!(cap, fun::PACKET_IDS_PER_LANE as u64);
        let lanes = w["lanes"].as_array().unwrap();
        assert_eq!(lanes.len(), 4);
        for (i, l) in lanes.iter().enumerate() {
            assert_eq!(l["lane"], ["B", "H", "V", "D"][i]);
            assert_eq!(
                u(l, "data"),
                u(l, "data_distinct") + u(l, "data_recaptures") + u(l, "data_untracked"),
                "{l}"
            );
            assert!(u(l, "data_distinct") <= cap);
            assert!(u(l, "data_first_seen") <= u(l, "data_distinct"));
            sums[i][0] += u(l, "data");
            sums[i][1] += u(l, "manifest");
            sums[i][2] += u(l, "idle");
            sums[i][3] += u(l, "refused_or_paused");
        }
    }
    // La trace démarre avant la première image et la dernière fenêtre est close à l'arrêt :
    // les fenêtres couvrent tous les paquets ingérés.
    let last = funnels.last().expect("au moins un relevé");
    let col = |c: usize| sums.iter().map(|s| s[c]).sum::<u64>();
    assert_eq!(col(0), u(last, "packets_data"));
    assert_eq!(col(1), u(last, "packets_manifest"));
    assert_eq!(col(2), u(last, "packets_idle"));
    assert_eq!(
        col(3),
        u(last, "packets_invalid") + u(last, "packets_ignored_paused")
    );
    for (i, s) in sums.iter().enumerate() {
        assert_eq!(
            s.iter().sum::<u64>(),
            snapshot["lanes"][i]["rx"]["packets"].as_u64().unwrap(),
            "voie {i} : paquets classés par seconde = paquets ingérés"
        );
    }
    (funnels, windows)
}

fn wait_drained(s: &NativeSession) -> Value {
    wait_for(s, 30, |v| v["frames"]["backlog_batches"] == 0)
}

/// Remet des images idéales (sans canal) jusqu'à ce que `cond` soit vraie.
fn feed_until(s: &NativeSession, tx: &mut TxFrames, cond: &dyn Fn(&Value) -> bool) {
    for i in 0..8000 {
        let f = tx.next_frame();
        let (p, inp) = padded(&f, 0);
        assert!(feed(s, &p, &inp) >= 0);
        if i % 2 == 1 && cond(&snap(s)) {
            return;
        }
    }
    panic!("condition non atteinte");
}

/// (utile moyen, durée du moyen) de l'instantané.
fn average_useful(v: &Value) -> (Option<f64>, f64) {
    let a = &v["funnel_rates"]["average"];
    (
        a["utile_final_octet_s"].as_f64(),
        a["seconds"].as_f64().unwrap_or(f64::NAN),
    )
}

/// Utile moyen × durée = `bytes` (octets optiques de la session active), à 1e-6 près.
fn assert_average_useful_is(v: &Value, bytes: u64) {
    let (u, secs) = average_useful(v);
    let u = u.unwrap_or_else(|| panic!("utile moyen null : {}", v["funnel_rates"]));
    assert!(
        (u * secs - bytes as f64).abs() < 1e-6 * bytes as f64,
        "utile moyen {u} o/s × {secs} s ≠ {bytes} octets : {}",
        v["funnel_rates"]
    );
}

/// Canal « téléphone typique » vq-sim (échecs RS réels) : transfert complet tracé.
#[test]
fn trace_funnel_holds_invariants_line_by_line_on_a_real_reception() {
    let dir = temp_dir("funnel");
    let file = dir.path().join("f.bin");
    let sha = random_file(&file, SMALL, 41);
    let s = NativeSession::create(&dir.path().join("store"), r#"{"backlog_frames": 16}"#).unwrap();
    let trace = dir.path().join("trace.jsonl");
    s.start_trace(&trace).unwrap();
    let mut tx = TxFrames::typical(&file, 1280, 720);
    let feed_one = |tx: &mut TxFrames| {
        let f = tx.next_frame();
        let (p, i) = padded(&f, 32);
        assert!(feed(&s, &p, &i) >= 0);
    };
    let mut n = 0;
    while state(&snap(&s)) != "AWAIT_CONFIRMATION" {
        feed_one(&mut tx);
        n += 1;
        assert!(n < 400, "manifeste non reçu");
    }
    // Instantané avant la session : déjà des débits PHY, symboles nuls.
    std::thread::sleep(Duration::from_millis(600));
    let early = snap(&s);
    check_invariants(&early["funnel"]);
    assert_eq!(early["funnel"]["sessions_created"], 0);
    s.confirm(&tx.manifest_id).unwrap();
    while snap(&s)["chunks"]["verified"] != 1 {
        feed_one(&mut tx);
        n += 1;
        assert!(n < 3000, "transfert non terminé");
    }
    let v = wait_for(&s, 60, |v| state(v) == "COMPLETE");
    assert_eq!(v["final_file"]["sha256"], sha.as_str());
    // Au moins deux secondes de trace après la fin (lignes complete et progress).
    std::thread::sleep(Duration::from_millis(1_200));
    let v = wait_drained(&s);

    // Instantané : entonnoir, débits instantanés et moyens.
    let f = &v["funnel"];
    assert!(check_invariants(f), "file vide : égalité I6 : {f}");
    check_monotone(&early["funnel"], f);
    assert_eq!(u(f, "bytes_verified"), SMALL, "I9");
    assert_eq!(u(f, "chunks_verified"), 1, "I9");
    assert!(u(f, "phy_rs_failures") > 0, "canal typique : échecs RS");
    assert!(u(f, "fragments_duplicate") > 0, "recaptures et répétitions");
    assert_eq!(
        u(f, "phy_packets_valid"),
        v["counters"]["packets_valid"].as_u64().unwrap()
    );
    assert_eq!(u(f, "phy_frames_demodulated"), v["frames"]["processed"]);
    assert_eq!(u(f, "phy_frames_locked"), v["frames"]["locked"]);
    let low_snr: u64 = v["tiles"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|t| t["low_snr"].as_array().unwrap().iter())
        .map(|x| x.as_u64().unwrap())
        .sum();
    assert_eq!(u(f, "phy_low_snr"), low_snr);
    let r = &v["funnel_rates"];
    assert_eq!(r["window_ms"], 5_000);
    assert_eq!(r["geometry"]["codeword_bytes"], 96);
    assert_eq!(r["geometry"]["packet_bytes"], 60);
    // Session confirmée après le premier accrochage : base au rattachement, fin figée à la
    // complétion (avant l'instantané).
    assert_eq!(
        r["average_basis"],
        "temps_actif_depuis_rattachement_session"
    );
    let since = r["average_since_ms"].as_u64().unwrap();
    let until = r["average_until_ms"].as_u64().unwrap();
    assert!(until > since);
    assert!(until <= v["time"]["since_create_ms"].as_u64().unwrap());
    let inst = &r["instant"];
    let secs = inst["seconds"].as_f64().unwrap();
    assert!((0.5..=5.0).contains(&secs), "fenêtre mesurée {secs} s");
    let avg = &r["average"];
    let avg_s = avg["seconds"].as_f64().unwrap();
    assert!(avg_s > 0.0);
    // Session créée après le premier accrochage : tous ses octets sont optiques.
    let utile = avg["utile_final_octet_s"].as_f64().unwrap();
    assert!(
        (utile * avg_s - SMALL as f64).abs() < 1e-6 * SMALL as f64,
        "utile moyen × durée = octets vérifiés : {avg}"
    );
    for k in [
        "brut_recu_correct_octet_s",
        "corrige_octet_s",
        "nouveaux_octet_s",
        "doublons_octet_s",
        "symboles_nouveaux_par_s",
        "rendement_verrouillage",
        "rendement_rs",
        "rendement_remise",
        "rendement_nouveaute",
        "rendement_symboles",
        "rendement_decodage",
    ] {
        assert!(avg[k].as_f64().is_some(), "{k} moyen : {avg}");
    }
    let brut = avg["brut_recu_correct_octet_s"].as_f64().unwrap();
    let corr = avg["corrige_octet_s"].as_f64().unwrap();
    assert!((corr / brut - 60.0 / 96.0).abs() < 1e-9);
    assert!(avg["rendement_rs"].as_f64().unwrap() < 1.0, "échecs RS");
    // Fixture réelle pour les tests JVM de l'application (facultatif).
    if let Some(out) = std::env::var_os("VQ_WRITE_FUNNEL_FIXTURE") {
        std::fs::write(out, s.snapshot_json().unwrap()).unwrap();
    }
    s.stop_trace().unwrap();
    let snapshot = snap(&s);
    s.close();
    // Trace conservée pour examen (facultatif).
    if let Some(out) = std::env::var_os("VQ_WRITE_FUNNEL_TRACE") {
        std::fs::copy(&trace, out).unwrap();
    }

    // Trace relue ligne à ligne.
    let trace = lines(&trace);
    let (funnels, windows) = check_trace(&trace, &snapshot);
    assert!(funnels.len() >= 3, "{} relevés", funnels.len());
    let progress_lines = trace
        .iter()
        .filter(|r| r["event"] == "progress" && r["lane"].is_null())
        .count();
    assert_eq!(
        windows.len(),
        progress_lines,
        "une ligne packets par seconde, plus l'arrêt"
    );
    // Lignes par voie et tiles présentes, sans entonnoir.
    assert!(trace
        .iter()
        .any(|r| r["event"] == "progress" && r["lane"] == "H"));
    assert!(trace.iter().any(|r| r["event"] == "tiles"));
    let complete = trace
        .iter()
        .find(|r| r["event"] == "complete")
        .expect("ligne complete");
    assert_eq!(
        u(&complete["funnel"], "bytes_verified"),
        u(complete, "size"),
        "I9"
    );
    assert_eq!(complete["funnel"]["chunks_verified"], 1);
    // Ligne finale : file vide, égalité I6.
    assert!(check_invariants(funnels.last().unwrap()));
    // Des recaptures existent (plusieurs captures d'un même état ou répétitions).
    let distinct: u64 = windows
        .iter()
        .flat_map(|w| w["lanes"].as_array().unwrap().iter())
        .map(|l| u(l, "data_distinct"))
        .sum();
    assert!(distinct > 0);
}

/// Reprise sur un nouveau handle : partage optique / repris tenu par le rattachement
/// (`set_verified_at_attach`), image idéale (sans canal).
#[test]
fn resumed_session_splits_optical_and_resumed_bytes() {
    let dir = temp_dir("funnelresume");
    let file = dir.path().join("m.bin");
    let len = 3 * 262_144 + 30_000;
    random_file(&file, len, 43);
    let store = dir.path().join("store");
    let mut tx = TxFrames::ideal(&file, 1280, 720);
    assert_eq!(tx.chunk_count, 4);
    let feed_until = |s: &NativeSession, tx: &mut TxFrames, cond: &dyn Fn(&Value) -> bool| {
        for i in 0..6000 {
            let f = tx.next_frame();
            let (p, inp) = padded(&f, 0);
            assert!(feed(s, &p, &inp) >= 0);
            if i % 2 == 1 && cond(&snap(s)) {
                return;
            }
        }
        panic!("condition non atteinte");
    };
    let before = {
        let s = NativeSession::create(&store, "").unwrap();
        feed_until(&s, &mut tx, &|v| state(v) == "AWAIT_CONFIRMATION");
        s.confirm(&tx.manifest_id).unwrap();
        feed_until(&s, &mut tx, &|v| {
            v["chunks"]["verified"].as_u64().unwrap() >= 1
        });
        s.close();
        vq_ffi::session::list_sessions(&store).unwrap()[0].verified_bytes
    };
    assert!(before > 0 && before < len);
    let s = NativeSession::create(&store, r#"{"trace_packets": false}"#).unwrap();
    let trace = dir.path().join("t.jsonl");
    s.start_trace(&trace).unwrap();
    s.resume_session(&tx.manifest_id).unwrap();
    let v = snap(&s);
    let f = &v["funnel"];
    assert!(u(f, "commit_entries_replayed") >= 1);
    assert_eq!(u(f, "sessions_resumed"), 1);
    assert_eq!(u(f, "bytes_verified_resumed"), before);
    assert_eq!(u(f, "bytes_verified_optical"), 0);
    check_invariants(f);
    tx.skip_presentations(600);
    feed_until(&s, &mut tx, &|v| v["chunks"]["verified"] == 4);
    wait_for(&s, 60, |v| state(v) == "COMPLETE");
    let v = wait_drained(&s);
    let f = &v["funnel"];
    assert!(check_invariants(f));
    assert_eq!(u(f, "bytes_verified"), len);
    assert_eq!(u(f, "bytes_verified_resumed"), before);
    assert_eq!(u(f, "bytes_verified_optical"), len - before);
    assert_eq!(
        v["throughput"]["optical_verified_bytes"].as_u64(),
        Some(len - before)
    );
    // Base du moyen prise après la reprise : utile moyen = octets optiques / durée.
    let avg = &v["funnel_rates"]["average"];
    let utile = avg["utile_final_octet_s"].as_f64().unwrap();
    let secs = avg["seconds"].as_f64().unwrap();
    assert!(
        (utile * secs - (len - before) as f64).abs() < 1e-6 * len as f64,
        "{avg}"
    );
    // Fixture réelle (session reprise) pour les tests JVM de l'application (facultatif).
    if let Some(out) = std::env::var_os("VQ_WRITE_FUNNEL_RESUMED_FIXTURE") {
        std::fs::write(out, s.snapshot_json().unwrap()).unwrap();
    }
    std::thread::sleep(Duration::from_millis(1_100));
    s.stop_trace().unwrap();
    let snapshot = snap(&s);
    s.close();
    let trace = lines(&trace);
    // `trace_packets: false` : aucune ligne packets, entonnoir présent.
    assert!(trace.iter().all(|r| r["event"] != "packets"));
    let mut prev: Option<Value> = None;
    let mut n = 0;
    for r in &trace {
        if carries_funnel(r) {
            let f = &r["funnel"];
            check_invariants(f);
            assert_eq!(u(f, "bytes_verified_resumed"), before, "{f}");
            if let Some(p) = &prev {
                check_monotone(p, f);
            }
            prev = Some(f.clone());
            n += 1;
        } else {
            assert!(r["funnel"].is_null());
        }
    }
    assert!(n >= 2);
    assert_eq!(snapshot["process"]["trace_active"], false);
}

/// Deux fichiers reçus l'un après l'autre sur le même handle (l'application réutilise le handle)
/// : la base du débit moyen suit la session active (rattachement), et la fin du moyen est figée
/// quand tous les chunks de la session sont prouvés (la queue après la complétion n'entre pas
/// dans le moyen). Trace relue : invariants et monotonie d'une session à l'autre. Image idéale.
#[test]
fn average_follows_the_active_session_and_stops_at_completion() {
    let dir = temp_dir("funneltwo");
    let fa = dir.path().join("a.bin");
    let fb = dir.path().join("b.bin");
    let len_b = SMALL + 4_000;
    random_file(&fa, SMALL, 51);
    let sha_b = random_file(&fb, len_b, 52);
    let s = NativeSession::create(&dir.path().join("store"), "").unwrap();
    let trace = dir.path().join("two.jsonl");
    s.start_trace(&trace).unwrap();

    // Fichier A.
    let mut ta = TxFrames::ideal(&fa, 1280, 720);
    feed_until(&s, &mut ta, &|v| state(v) == "AWAIT_CONFIRMATION");
    s.confirm(&ta.manifest_id).unwrap();
    feed_until(&s, &mut ta, &|v| v["chunks"]["verified"] == 1);
    let va = wait_for(&s, 60, |v| {
        state(v) == "COMPLETE" && v["frames"]["backlog_batches"] == 0
    });
    assert_eq!(va["funnel"]["sessions_created"], 1);
    assert_average_useful_is(&va, SMALL);
    // Plus aucune image : le moyen ne bouge plus (ni la durée, ni l'utile, ni le brut).
    std::thread::sleep(Duration::from_millis(1_500));
    let va2 = snap(&s);
    assert_eq!(va2["frames"]["processed"], va["frames"]["processed"]);
    assert_eq!(
        va2["funnel_rates"]["average"], va["funnel_rates"]["average"],
        "moyen figé à la complétion"
    );
    let r = &va["funnel_rates"];
    assert_eq!(
        r["average_basis"],
        "temps_actif_depuis_rattachement_session"
    );
    let until_a = r["average_until_ms"]
        .as_u64()
        .unwrap_or_else(|| panic!("fin du moyen figée attendue : {r}"));
    assert!(until_a >= r["average_since_ms"].as_u64().unwrap());
    assert_eq!(va2["funnel_rates"]["average_until_ms"], until_a);

    // Fichier B sur le même handle.
    let mut tb = TxFrames::ideal(&fb, 1280, 720);
    let id_b = tb.manifest_id.clone();
    feed_until(&s, &mut tb, &|v| {
        v["pending_manifest"]["manifest_id"] == id_b.as_str()
    });
    let before_confirm_ms = snap(&s)["time"]["since_create_ms"].as_u64().unwrap();
    s.confirm(&tb.manifest_id).unwrap();
    let vc = snap(&s);
    feed_until(&s, &mut tb, &|v| v["chunks"]["verified"] == 1);
    let vb = wait_for(&s, 60, |v| {
        state(v) == "COMPLETE"
            && v["frames"]["backlog_batches"] == 0
            && v["final_file"]["sha256"] == sha_b.as_str()
    });
    let f = &vb["funnel"];
    assert_eq!(u(f, "sessions_created"), 2);
    assert_eq!(u(f, "bytes_verified"), len_b);
    assert_eq!(u(f, "bytes_verified_optical"), len_b);
    // Moyen de la session B seule : octets de B / temps actif de B.
    assert_average_useful_is(&vb, len_b);
    assert!(
        vc["funnel_rates"]["average_until_ms"].is_null(),
        "nouvelle session : moyen non figé : {}",
        vc["funnel_rates"]
    );
    assert!(vc["funnel_rates"]["average_since_ms"].as_u64().unwrap() >= before_confirm_ms);
    let r = &vb["funnel_rates"];
    assert_eq!(
        r["average_basis"],
        "temps_actif_depuis_rattachement_session"
    );
    assert!(r["average_since_ms"].as_u64().unwrap() >= before_confirm_ms);
    assert!(r["average_until_ms"].as_u64().unwrap() >= r["average_since_ms"].as_u64().unwrap());
    // Même base que throughput.verified_bytes_per_s_avg (rattachement) : la durée du moyen
    // de l'entonnoir ne dépasse pas celle de throughput, qui court encore après la fin.
    let secs = r["average"]["seconds"].as_f64().unwrap();
    let session_s = vb["time"]["session_active_ms"].as_u64().unwrap() as f64 / 1000.0;
    assert!(secs <= session_s + 0.1, "{secs} s > {session_s} s");

    std::thread::sleep(Duration::from_millis(1_100));
    s.stop_trace().unwrap();
    let snapshot = snap(&s);
    s.close();
    let trace = lines(&trace);
    let (funnels, _) = check_trace(&trace, &snapshot);
    assert!(funnels.len() >= 3);
    // Une ligne complete par session, chacune avec l'entonnoir de sa session.
    let completes: Vec<&Value> = trace.iter().filter(|r| r["event"] == "complete").collect();
    assert_eq!(completes.len(), 2, "une ligne complete par fichier");
    for (r, (len, sessions)) in completes.iter().zip([(SMALL, 1), (len_b, 2)]) {
        assert_eq!(r["status"], "PASS");
        assert_eq!(u(r, "size"), len);
        assert_eq!(u(&r["funnel"], "bytes_verified"), len, "I9");
        assert_eq!(u(&r["funnel"], "sessions_created"), sessions);
    }
}

/// Reprise automatique (le manifeste d'une session déjà acceptée revient à l'écran, sans
/// `resume_session`) sur un handle déjà accroché : le débit utile moyen reste défini, base au
/// rattachement de la session reprise, octets optiques seuls. Image idéale.
#[test]
fn automatic_resume_rebases_the_average_on_the_resumed_session() {
    let dir = temp_dir("funnelauto");
    let file = dir.path().join("m.bin");
    let len = 3 * 262_144 + 30_000;
    random_file(&file, len, 53);
    let store = dir.path().join("store");
    let mut tx = TxFrames::ideal(&file, 1280, 720);
    let before = {
        let s = NativeSession::create(&store, "").unwrap();
        feed_until(&s, &mut tx, &|v| state(v) == "AWAIT_CONFIRMATION");
        s.confirm(&tx.manifest_id).unwrap();
        feed_until(&s, &mut tx, &|v| {
            v["chunks"]["verified"].as_u64().unwrap() >= 1
        });
        s.close();
        vq_ffi::session::list_sessions(&store).unwrap()[0].verified_bytes
    };
    assert!(before > 0 && before < len);
    let s = NativeSession::create(&store, "").unwrap();
    tx.skip_presentations(600);
    feed_until(&s, &mut tx, &|v| v["chunks"]["verified"] == 4);
    let v = wait_for(&s, 60, |v| {
        state(v) == "COMPLETE" && v["frames"]["backlog_batches"] == 0
    });
    let f = &v["funnel"];
    assert_eq!(u(f, "sessions_resumed"), 1);
    assert_eq!(u(f, "sessions_created"), 0);
    assert_eq!(u(f, "bytes_verified_resumed"), before);
    assert_eq!(u(f, "bytes_verified_optical"), len - before);
    assert!(check_invariants(f));
    assert_average_useful_is(&v, len - before);
    let r = &v["funnel_rates"];
    assert_eq!(
        r["average_basis"],
        "temps_actif_depuis_rattachement_session"
    );
    assert!(r["average_until_ms"].as_u64().is_some());
    s.close();
}

/// Pause et reprise pendant le flux : des lots déjà déposés sont ingérés pendant la pause
/// (issue `Paused`) ; I1 et la colonne `refused_or_paused` des lignes `packets` sont vérifiées
/// avec des valeurs non nulles ; le temps de pause n'entre pas dans le moyen. Image idéale.
#[test]
fn pause_with_batches_in_flight_keeps_the_invariants() {
    let dir = temp_dir("funnelpause");
    let file = dir.path().join("p.bin");
    let len = 2 * 262_144;
    random_file(&file, len, 55);
    let s = NativeSession::create(&dir.path().join("store"), r#"{"backlog_frames": 32}"#).unwrap();
    let trace = dir.path().join("p.jsonl");
    s.start_trace(&trace).unwrap();
    let mut tx = TxFrames::ideal(&file, 1280, 720);
    feed_until(&s, &mut tx, &|v| state(v) == "AWAIT_CONFIRMATION");
    s.confirm(&tx.manifest_id).unwrap();
    // Une image déposée puis pause immédiate : le thread de réception, réveillé par le dépôt,
    // n'a en général pas encore pris le verrou ; le lot est alors ingéré après `rx.pause()`.
    let mut cycles = 0;
    let mut paused_ms = 0u64;
    while u(&snap(&s)["funnel"], "packets_ignored_paused") == 0 {
        cycles += 1;
        assert!(cycles <= 200, "aucun lot ingéré pendant la pause");
        let f = tx.next_frame();
        let (p, inp) = padded(&f, 0);
        assert!(feed(&s, &p, &inp) >= 0);
        s.pause().unwrap();
        // Images remises pendant la pause : ignorées sans démodulation.
        assert_eq!(s.process_frame(&p, &inp), vq_ffi::session::codes::E_PAUSED);
        let t = Instant::now();
        std::thread::sleep(Duration::from_millis(120));
        wait_drained(&s);
        paused_ms += t.elapsed().as_millis() as u64;
        s.resume().unwrap();
    }
    feed_until(&s, &mut tx, &|v| v["chunks"]["verified"] == 2);
    let v = wait_for(&s, 60, |v| {
        state(v) == "COMPLETE" && v["frames"]["backlog_batches"] == 0
    });
    let f = &v["funnel"];
    assert!(check_invariants(f), "file vide : égalité I6 : {f}");
    assert!(u(f, "packets_ignored_paused") > 0);
    assert!(u(f, "phy_frames_seen") > u(f, "phy_frames_demodulated"));
    assert_average_useful_is(&v, len);
    // Le moyen ne compte pas les pauses : sa durée est au plus le temps mural depuis la
    // confirmation moins les pauses.
    let secs = v["funnel_rates"]["average"]["seconds"].as_f64().unwrap();
    let wall = v["time"]["wall_ms"].as_u64().unwrap();
    assert!(
        secs * 1000.0 <= (wall - paused_ms) as f64 + 100.0,
        "{secs} s, mur {wall} ms, pauses {paused_ms} ms"
    );
    std::thread::sleep(Duration::from_millis(1_100));
    s.stop_trace().unwrap();
    let snapshot = snap(&s);
    s.close();
    let trace = lines(&trace);
    let (_, windows) = check_trace(&trace, &snapshot);
    let refused: u64 = windows
        .iter()
        .flat_map(|w| w["lanes"].as_array().unwrap().iter())
        .map(|l| u(l, "refused_or_paused"))
        .sum();
    assert!(refused > 0, "lignes packets : refused_or_paused > 0");
    assert_eq!(
        refused,
        u(&snapshot["funnel"], "packets_ignored_paused")
            + u(&snapshot["funnel"], "packets_invalid")
    );
    assert!(trace.iter().any(|r| r["event"] == "pause"));
    assert!(trace.iter().any(|r| r["event"] == "resume"));
}

// ---------------------------------------------------------------------- coût mesuré

fn mean_us(d: &[Duration]) -> f64 {
    d.iter().map(|x| x.as_secs_f64()).sum::<f64>() / d.len() as f64 * 1e6
}

/// Coût de l'instrumentation sur PC (banc, `--ignored`) : temps d'appel de `process_frame`
/// (thread caméra) sans trace et avec trace + `packets` ; coûts unitaires des ajouts du thread de
/// réception (classement par paquet, clôture de fenêtre, construction et sérialisation d'un
/// relevé, débits) ; taille et durée de l'instantané JSON.
#[test]
#[ignore = "banc de mesure : cargo test -p vq-ffi --test funnel_e2e -- --ignored --nocapture"]
fn instrumentation_cost_is_measured() {
    let dir = temp_dir("funnelcost");
    let file = dir.path().join("c.bin");
    random_file(&file, SMALL, 47);
    let mut tx = TxFrames::ideal(&file, 1280, 720);
    let frames: Vec<(Vec<u8>, FrameInput)> =
        (0..120).map(|_| padded(&tx.next_frame(), 32)).collect();
    let cfg = r#"{"demod_threads": 0, "backlog_frames": 64}"#;
    let plain = NativeSession::create(&dir.path().join("a"), cfg).unwrap();
    let traced = NativeSession::create(&dir.path().join("b"), cfg).unwrap();
    traced.start_trace(&dir.path().join("b.jsonl")).unwrap();
    // Chauffe.
    for (p, i) in frames.iter().take(20) {
        feed(&plain, p, i);
        feed(&traced, p, i);
    }
    // Alternance image par image : même charge de la machine pour les deux sessions.
    let mut t_plain = Vec::new();
    let mut t_traced = Vec::new();
    for _round in 0..3 {
        for (p, i) in &frames {
            let t = Instant::now();
            plain.process_frame(p, i);
            t_plain.push(t.elapsed());
            let t = Instant::now();
            traced.process_frame(p, i);
            t_traced.push(t.elapsed());
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    println!(
        "[mesure] process_frame 1280x720 (thread caméra, {} appels chacun) : sans trace {:.1} µs/image, trace + packets {:.1} µs/image",
        t_plain.len(),
        mean_us(&t_plain),
        mean_us(&t_traced)
    );
    std::thread::sleep(Duration::from_millis(1_200));
    let t = Instant::now();
    let reps = 200;
    let mut len = 0;
    for _ in 0..reps {
        len = traced.snapshot_json().unwrap().len();
    }
    let snap_us = t.elapsed().as_secs_f64() / reps as f64 * 1e6;
    let v = snap(&traced);
    let funnel_len = v["funnel"].to_string().len() + v["funnel_rates"].to_string().len();
    println!(
        "[mesure] snapshot_json : {snap_us:.1} µs/appel, {len} octets dont {funnel_len} pour funnel + funnel_rates"
    );
    traced.stop_trace().unwrap();
    plain.close();
    traced.close();

    // Thread de réception : classement par paquet (compteurs de l'appelant + fenêtre).
    let new = IngestOutcome::Fragment(FragmentOutcome::New);
    // 1 080 paquets (60 images × 18 tuiles) dans un ordre mélangé (k ↦ 7 919·k mod 1 080) :
    // le tri de clôture ne profite pas d'une entrée déjà triée.
    let pkts: Vec<PacketV1> = (0..1080u32)
        .map(|k| (k * 7_919) % 1_080)
        .map(|k| PacketV1::data([1; 8], k / 64, (k / 8) % 8, (k % 8) as u8, [0; 32]).unwrap())
        .collect();
    let mut caller = CallerCounters::default();
    let mut w = PacketWindow::new(0);
    let lanes = [
        vq_phy::Lane::B,
        vq_phy::Lane::H,
        vq_phy::Lane::V,
        vq_phy::Lane::D,
    ];
    let n_windows = 2_000u64;
    let mut record = Duration::ZERO;
    let mut close = Duration::ZERO;
    let mut sink = 0u64;
    for k in 0..n_windows {
        let t = Instant::now();
        for (j, p) in pkts.iter().enumerate() {
            caller.record(p, new);
            w.record(lanes[j % 4], p, new);
        }
        record += t.elapsed();
        let t = Instant::now();
        let view = w.close(k);
        close += t.elapsed();
        sink += view.lanes[0].data_distinct;
    }
    let per_pkt_ns = record.as_secs_f64() / (n_windows * pkts.len() as u64) as f64 * 1e9;
    println!(
        "[mesure] thread de réception : classement {per_pkt_ns:.2} ns/paquet (compteurs + identité), clôture d'une fenêtre de 1 080 paquets {:.1} µs ({} relevés, contrôle {sink})",
        close.as_secs_f64() / n_windows as f64 * 1e6,
        caller.packets_data
    );

    // Relevé : construction, débits, sérialisation.
    let rx_dir = dir.path().join("rx");
    let rx = Receiver::open(&rx_dir, Limits::default()).unwrap();
    let progress = rx.snapshot();
    let tele = Telemetry::default();
    let g = FunnelGeometry::v1_p0();
    let reps = 20_000u32;
    let t = Instant::now();
    let mut acc = 0u64;
    for k in 0..reps {
        let f = fun::build(&progress, &tele, &caller, Some(u64::from(k)));
        acc = acc.wrapping_add(f.packets_data.unwrap_or(0));
    }
    let build_ns = t.elapsed().as_secs_f64() / f64::from(reps) * 1e9;
    let a = fun::build(&progress, &tele, &caller, None);
    let t = Instant::now();
    for _ in 0..reps {
        let r = a.rates_since(&a, 1.0, &g);
        acc = acc.wrapping_add(r.seconds as u64);
    }
    let rates_ns = t.elapsed().as_secs_f64() / f64::from(reps) * 1e9;
    let t = Instant::now();
    let mut bytes = 0;
    for _ in 0..reps {
        bytes = serde_json::to_string(&a).unwrap().len();
    }
    let ser_us = t.elapsed().as_secs_f64() / f64::from(reps) * 1e6;
    println!(
        "[mesure] relevé : construction {build_ns:.0} ns, débits {rates_ns:.0} ns, sérialisation JSON {ser_us:.2} µs ({bytes} octets) (contrôle {acc})"
    );
}
