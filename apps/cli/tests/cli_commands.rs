//! Tests des commandes du binaire `vorqalux-lab` (usage réel, DOSSIER §9) : inspect,
//! export-frames → decode-frames (aller-retour optique par fichiers PNG), sim avec trace JSONL
//! conforme à BENCHMARK.md, logical, bench, erreurs d'arguments.

mod common;

use common::{random_file, run, run_json, s, temp_dir};
use vorqalux_cli::trace::REQUIRED_FIELDS;

#[test]
fn inspect_reports_p0_parameters() {
    let dir = temp_dir("inspect");
    let file = dir.join("doc.bin");
    let sha = random_file(&file, 3 * 262_144 + 5, 1);
    let r = run_json(&["inspect", &s(&file), "--json"], 0);
    assert_eq!(r["file_size"], 3 * 262_144 + 5);
    assert_eq!(r["file_sha256"], sha.as_str());
    assert_eq!(r["chunk_count"], 4);
    assert_eq!(r["merkle_depth"], 2);
    assert_eq!(r["record_len"], 262_144 + 64);
    assert_eq!(r["k"], 1025);
    assert_eq!(r["r"], 257);
    assert_eq!(r["manifest_id"].as_str().unwrap().len(), 64);
    assert_eq!(
        r["tag"].as_str().unwrap(),
        &r["manifest_id"].as_str().unwrap()[..16]
    );
    let lanes = r["lanes"].as_array().unwrap();
    assert_eq!(lanes.len(), 4);
    assert_eq!(lanes[0]["packets_per_s"], 180.0);
    assert_eq!(lanes[1]["packets_per_s"], 360.0);
    let slots = (4u64 * 1282 * 8 * 16).div_ceil(15);
    assert_eq!(lanes[0]["cycle_slots"], slots);
    // Texte : même contenu, mention explicite que les durées ne sont pas des mesures.
    let out = run(&["inspect", &s(&file)]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains(&sha) && text.contains("pas une mesure"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bad_arguments_are_refused() {
    let out = run(&["sim", "x.bin", "--store", "y", "--preset", "lunaire"]);
    assert_eq!(out.status.code(), Some(64));
    let out = run(&["logical", "x.bin", "--store", "y", "--loss", "1.0"]);
    assert_eq!(out.status.code(), Some(64));
    // 90 % de pertes en rafales de 1 paquet : plafond L/(L+1) = 50 %, paramètres refusés.
    let out = run(&[
        "logical", "x.bin", "--store", "y", "--loss", "0.9", "--burst", "1",
    ]);
    assert_eq!(out.status.code(), Some(64));
    assert!(String::from_utf8_lossy(&out.stderr).contains("inatteignable"));
    let out = run(&["inspect", "fichier-absent.bin"]);
    assert_eq!(out.status.code(), Some(1));
    let out = run(&["inspect", "x", "--refresh", "50"]);
    assert_eq!(out.status.code(), Some(64));
    let out = run(&["--help"]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("SIMULATION"));
}

/// Aller-retour par fichiers : export de présentations réelles à 20 Hz (tenues 2/1, la voie
/// H porte 18 paquets par présentation), puis rejeu ReplaySource → Demodulator → Receiver.
#[test]
fn export_then_decode_frames_reconstructs_file() {
    let dir = temp_dir("frames");
    let file = dir.join("petit.bin");
    let sha = random_file(&file, 50_000, 2);
    let frames = dir.join("frames");
    let e = run_json(
        &[
            "export-frames",
            &s(&file),
            "--out",
            &s(&frames),
            "--count",
            "500",
            "--scale",
            "2",
            "--refresh",
            "20",
            "--json",
        ],
        0,
    );
    assert_eq!(e["frames_written"], 500);
    assert_eq!(e["meta"]["hold_b"], 2);
    assert_eq!(e["meta"]["hold_detail"], 1);
    let pngs = std::fs::read_dir(&frames)
        .unwrap()
        .filter(|f| {
            f.as_ref()
                .unwrap()
                .path()
                .extension()
                .is_some_and(|x| x == "png")
        })
        .count();
    assert_eq!(pngs, 500);
    // Un second export dans le même dossier est refusé sans --force.
    let out = run(&[
        "export-frames",
        &s(&file),
        "--out",
        &s(&frames),
        "--count",
        "1",
    ]);
    assert_eq!(out.status.code(), Some(64));

    let store = dir.join("store");
    let trace = dir.join("replay.jsonl");
    let r = run_json(
        &[
            "decode-frames",
            &s(&frames),
            "--store",
            &s(&store),
            "--trace",
            &s(&trace),
            "--json",
        ],
        0,
    );
    assert_eq!(r["status"], "PASS", "{r}");
    assert_eq!(r["final_file"]["sha256"], sha.as_str());
    assert_eq!(r["declared_fps"], 20.0);
    assert_eq!(r["optical"]["locked"], r["frames_decoded"]);
    // Les quatre voies sont lues sur une image sans canal.
    for l in r["optical"]["lanes"].as_array().unwrap() {
        assert_eq!(l["rs_failures"], 0, "{l}");
        assert!(l["crc_ok"].as_u64().unwrap() > 0);
    }
    let text = std::fs::read_to_string(&trace).unwrap();
    assert!(text.lines().last().unwrap().contains("\"complete\""));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Rejeu de deux images seulement : aucun manifeste confirmé. La taille et C sont inconnus :
/// `null` dans le rapport et la trace (0 serait la taille légitime d'un fichier vide).
#[test]
fn decode_frames_without_manifest_reports_unknown_size() {
    let dir = temp_dir("frames-2");
    let file = dir.join("s.bin");
    random_file(&file, 300_000, 6);
    let frames = dir.join("fr");
    run_json(
        &[
            "export-frames",
            &s(&file),
            "--out",
            &s(&frames),
            "--count",
            "2",
            "--scale",
            "1",
            "--json",
        ],
        0,
    );
    let trace = dir.join("t.jsonl");
    let r = run_json(
        &[
            "decode-frames",
            &s(&frames),
            "--store",
            &s(&dir.join("d")),
            "--trace",
            &s(&trace),
            "--json",
        ],
        2,
    );
    assert_eq!(r["status"], "INCOMPLETE");
    assert!(r["file_size"].is_null(), "{r}");
    assert!(r["chunk_count"].is_null(), "{r}");
    let text = std::fs::read_to_string(&trace).unwrap();
    let end: serde_json::Value = serde_json::from_str(text.lines().last().unwrap()).unwrap();
    assert_eq!(end["event"], "fail");
    assert!(end["size"].is_null(), "{end}");
    assert!(end["expected_sha256"].is_null(), "{end}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `sim` complet par le binaire, trace JSONL : chaque ligne porte tous les champs minimaux de
/// BENCHMARK.md, `source` = simulation, champs non mesurés à null.
#[test]
fn sim_binary_with_conforming_jsonl_trace() {
    let dir = temp_dir("sim-trace");
    let file = dir.join("t.bin");
    let sha = random_file(&file, 40_000, 3);
    let trace = dir.join("sim.jsonl");
    let r = run_json(
        &[
            "sim",
            &s(&file),
            "--store",
            &s(&dir.join("store")),
            "--preset",
            "ideal",
            "--screen",
            "960x540",
            "--resolution",
            "960x540",
            "--lanes",
            "bhvd",
            "--trace",
            &s(&trace),
            "--progress",
            "5",
            "--json",
        ],
        0,
    );
    assert_eq!(r["status"], "PASS");
    assert_eq!(r["final_file"]["sha256"], sha.as_str());
    assert!(r["source"].as_str().unwrap().contains("simulation"));
    let lines: Vec<serde_json::Value> = std::fs::read_to_string(&trace)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).expect("ligne JSON"))
        .collect();
    assert!(lines.len() >= 4);
    for l in &lines {
        let o = l.as_object().unwrap();
        for f in REQUIRED_FIELDS {
            assert!(o.contains_key(f), "champ {f} absent : {l}");
        }
        assert_eq!(o["source"], "simulation");
        assert!(o["thermal_status"].is_null() && o["cpu_time_ns"].is_null());
    }
    let events: Vec<&str> = lines.iter().map(|l| l["event"].as_str().unwrap()).collect();
    assert_eq!(events[0], "start");
    assert!(events.contains(&"lock") && events.contains(&"progress"));
    let last = lines.last().unwrap();
    assert_eq!(last["event"], "complete");
    assert_eq!(last["status"], "PASS");
    assert_eq!(last["actual_sha256"], sha.as_str());
    assert_eq!(last["expected_sha256"], sha.as_str());
    // Texte : la mention « simulation » est sur chaque ligne de rapport. Relance sur le magasin
    // complet : aucune capture traitée, donc ni temps simulé ni cadence à rapporter (null).
    let trace2 = dir.join("sim2.jsonl");
    let out = run(&[
        "sim",
        &s(&file),
        "--store",
        &s(&dir.join("store")),
        "--preset",
        "ideal",
        "--screen",
        "960x540",
        "--resolution",
        "960x540",
        "--trace",
        &s(&trace2),
    ]);
    assert!(out.status.success());
    let text2 = std::fs::read_to_string(&trace2).unwrap();
    let end: serde_json::Value = serde_json::from_str(text2.lines().last().unwrap()).unwrap();
    assert_eq!(end["event"], "complete", "{end}");
    assert!(end["fps_effective"].is_null(), "{end}");
    assert!(end["sim_time_ns"].is_null(), "{end}");
    assert_eq!(end["actual_sha256"], sha.as_str());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.lines()
            .filter(|l| !l.starts_with("  ")
                && !l.starts_with("fichier final")
                && !l.starts_with("SHA-256")
                && !l.starts_with("concordance"))
            .all(|l| l.contains("[simulation]")),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn logical_lossless_two_lanes_and_rerun_is_idempotent() {
    let dir = temp_dir("logical");
    let file = dir.join("l.bin");
    let sha = random_file(&file, 4 * 262_144 + 10, 4);
    let store = dir.join("store");
    let args = [
        "logical",
        &s(&file),
        "--store",
        &s(&store),
        "--lanes",
        "bd",
        "--progress",
        "0",
        "--json",
    ];
    let r = run_json(&args, 0);
    assert_eq!(r["status"], "PASS");
    assert_eq!(r["final_file"]["sha256"], sha.as_str());
    assert_eq!(r["resumed"], false);
    // Premier run : tout le fichier a été transporté, le débit porte sur sa taille entière.
    let size = r["file_size"].as_f64().unwrap();
    let rate = r["logical_bytes_per_s"].as_f64().expect("débit mesuré");
    let secs = r["transfer_seconds"].as_f64().unwrap();
    assert!(
        (rate * secs - size).abs() <= size * 1e-9,
        "{rate} × {secs} ≠ {size}"
    );
    // Deux voies d'offsets distincts (0 et floor(3·C/4) = 3) finissent avant un cycle complet.
    assert!(r["slots_per_lane"].as_u64().unwrap() < r["cycle_slots"].as_u64().unwrap());
    // Relance sur le même magasin : la session terminée est retrouvée, rien n'est retransmis.
    let again = run_json(&args, 0);
    assert_eq!(again["resumed"], true);
    assert_eq!(again["verified_at_resume"], 5);
    assert_eq!(again["verified_bytes_at_resume"], 4 * 262_144 + 10);
    assert_eq!(again["slots_per_lane"], 0);
    assert_eq!(again["packets_sent"], 0);
    // Aucun paquet émis : aucun débit mesuré, null plutôt qu'une valeur fabriquée.
    assert!(again["logical_bytes_per_s"].is_null(), "{again}");
    assert_eq!(again["final_file"]["sha256"], sha.as_str());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn logical_budget_exhausted_is_incomplete() {
    let dir = temp_dir("logical-budget");
    let file = dir.join("l.bin");
    random_file(&file, 2 * 262_144, 5);
    let r = run_json(
        &[
            "logical",
            &s(&file),
            "--store",
            &s(&dir.join("store")),
            "--max-slots",
            "2000",
            "--progress",
            "0",
            "--json",
        ],
        2,
    );
    assert_eq!(r["status"], "INCOMPLETE");
    assert!(r["final_file"].is_null());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bench_emits_json() {
    let dir = temp_dir("bench");
    let out_file = dir.join("bench.json");
    let r = run_json(
        &[
            "bench",
            "--prepare-mib",
            "2",
            "--reps",
            "1",
            "--work-dir",
            &s(&dir),
            "--out",
            &s(&out_file),
        ],
        0,
    );
    let names: Vec<&str> = r["measures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect();
    for n in [
        "prepare_sha256_merkle",
        "raptorq_block_encoder_with_cached_plan",
        "raptorq_decode_10pct_repair",
        "rs_96_60_decode_18_errors_x2000",
        "modulator_render_full_416x224",
        "demod_typical_1920x1080_parallel",
    ] {
        assert!(names.contains(&n), "{n} absent de {names:?}");
    }
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out_file).unwrap()).unwrap();
    assert_eq!(saved["measures"].as_array().unwrap().len(), names.len());
    let _ = std::fs::remove_dir_all(&dir);
}
