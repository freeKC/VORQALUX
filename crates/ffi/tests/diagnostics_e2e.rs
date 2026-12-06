//! Diagnostics natifs : compteurs par tuile et par voie (instantané et trace JSONL) et
//! enregistreur d'images caméra, à travers `NativeSession` comme le ferait la couche JNI.
//!
//! Résultats de SIMULATION : images de l'émetteur P0 réel passées par le canal vq-sim.

mod common;

use common::*;
use vq_ffi::session::framedump::{
    frame_file_name, pgm_len, read_pgm, INDEX_FILE, JSONL_RESERVE, MAX_BYTES,
};
use vq_ffi::session::NativeSession;

const SMALL: u64 = 48 * 1024;

fn lane_u64(v: &serde_json::Value, lane: usize, key: &str) -> u64 {
    v["lanes"][lane][key].as_u64().unwrap()
}

fn tile_sum(v: &serde_json::Value, key: &str, lane: usize) -> u64 {
    v["tiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t[key][lane].as_u64().unwrap())
        .sum()
}

#[test]
fn tile_counters_add_up_to_lane_counters_and_reach_the_trace() {
    let dir = temp_dir("tiles");
    let file = dir.path().join("t.bin");
    random_file(&file, SMALL, 23);
    let s = NativeSession::create(&dir.path().join("store"), "").unwrap();
    let trace = dir.path().join("trace.jsonl");
    s.start_trace(&trace).unwrap();
    // Canal « typique » (flou, bruit, homographie) : des échecs RS existent.
    let mut tx = TxFrames::typical(&file, 1280, 720);
    for _ in 0..120 {
        let f = tx.next_frame();
        let (p, i) = padded(&f, 32);
        assert!(feed(&s, &p, &i) >= 0);
    }
    std::thread::sleep(std::time::Duration::from_millis(1_200));
    let v = snap(&s);
    let tiles = v["tiles"].as_array().expect("tiles");
    assert_eq!(tiles.len(), 18);
    assert_eq!(v["tiles_overflow"], 0);
    let locked = v["frames"]["locked"].as_u64().unwrap();
    assert!(locked > 0);
    for (k, t) in tiles.iter().enumerate() {
        assert_eq!(t["tile"], k);
        assert!(t["frames_visible"].as_u64().unwrap() <= locked);
    }
    let mut failures_seen = 0;
    for lane in 0..4 {
        // Paquets valides : la somme des tuiles égale le compteur de la voie.
        assert_eq!(
            tile_sum(&v, "valid", lane),
            lane_u64(&v, lane, "packets_valid"),
            "voie {lane}"
        );
        let rs = tile_sum(&v, "rs_fail", lane);
        let lane_fail = lane_u64(&v, lane, "rs_crc_failures");
        if lane == 0 {
            // B : le repli par bandes tente aussi des tuiles sous le seuil (classées low_snr).
            assert!(rs <= lane_fail, "B : {rs} > {lane_fail}");
        } else {
            assert_eq!(
                rs, lane_fail,
                "voie {lane} : échecs RS par tuile = par voie"
            );
        }
        failures_seen += lane_fail;
    }
    assert!(tile_sum(&v, "valid", 0) > 0);
    assert!(
        failures_seen > 0,
        "le canal typique doit produire des échecs : {v:#}"
    );

    // Fixture réelle pour les tests JVM de l'application (facultatif).
    if let Some(out) = std::env::var_os("VQ_WRITE_SNAPSHOT_FIXTURE") {
        std::fs::write(out, s.snapshot_json().unwrap()).unwrap();
    }

    s.stop_trace().unwrap();
    let text = std::fs::read_to_string(&trace).unwrap();
    let mut tile_lines = 0;
    for line in text.lines() {
        let r: serde_json::Value = serde_json::from_str(line).unwrap();
        let o = r.as_object().unwrap();
        assert!(
            o.contains_key("exposure_ns") && o.contains_key("iso"),
            "{line}"
        );
        if r["event"] == "progress" || r["event"] == "tiles" {
            // Pose et ISO réels de la dernière image (8,333 ms, ISO 100 dans ce banc).
            assert_eq!(r["exposure_ns"], 8_333_333, "{line}");
            assert_eq!(r["iso"], 100);
            assert_eq!(r["frame_duration_ns"], 33_333_333);
        }
        if r["event"] == "tiles" {
            tile_lines += 1;
            let ts = r["tiles"].as_array().expect("tiles");
            assert_eq!(ts.len(), 18);
            assert_eq!(ts[3]["valid"].as_array().unwrap().len(), 4);
            // Aucun compteur de progression recopié : une agrégation qui ne filtre pas sur
            // l'événement ne doit pas compter deux fois la ligne `progress` de la même seconde.
            for k in [
                "packets_valid",
                "unique_symbols",
                "duplicate_symbols",
                "verified_bytes",
                "partial_chunks",
                "verified_chunks",
                "rs_failures",
                "dropped_frames",
                "disk_temp_bytes",
                "cache_verified_bytes",
                "optical_verified_bytes",
                "drop_reasons",
                "fps_effective",
                "lane",
            ] {
                assert!(r[k].is_null(), "{k} dans une ligne tiles : {line}");
            }
            // Liste minimale toujours présente (null permis) ; identification conservée.
            for k in vq_ffi::session::trace::REQUIRED_FIELDS {
                assert!(o.contains_key(k), "{k} absent : {line}");
            }
            assert!(r["run_id"].as_str().is_some_and(|v| !v.is_empty()));
            assert!(r["frame_id"].as_u64().is_some());
        } else {
            assert!(r["tiles"].is_null());
        }
    }
    assert!(tile_lines >= 1, "aucune ligne tiles : {text}");
    s.close();
}

#[test]
fn frame_dump_writes_strideless_pgm_and_index_then_stops() {
    let dir = temp_dir("dump");
    let file = dir.path().join("d.bin");
    random_file(&file, SMALL, 29);
    let s = NativeSession::create(&dir.path().join("store"), "").unwrap();
    assert!(snap(&s)["frame_dump"].is_null(), "jamais lancé : null");
    let out = dir.path().join("frames").join("20261202-180000");
    // Arguments invalides : erreurs propres.
    assert!(s.start_frame_dump(&out, 0, 5, MAX_BYTES).is_err());
    assert!(s.start_frame_dump(&out, 1, 0, MAX_BYTES).is_err());
    assert!(s.start_frame_dump(&out, 1, 5, 0).is_err());
    s.start_frame_dump(&out, 2, 5, MAX_BYTES).unwrap();

    let mut tx = TxFrames::ideal(&file, 1280, 720);
    let mut originals = Vec::new();
    for _ in 0..20 {
        let f = tx.next_frame();
        // Stride > largeur : le bourrage (0xA5) ne doit pas apparaître dans le PGM.
        let (p, i) = padded(&f, 64);
        let mut plain = Vec::with_capacity((f.width * f.height) as usize);
        for y in 0..f.height {
            plain.extend_from_slice(f.row(y).unwrap());
        }
        originals.push(plain);
        assert!(feed(&s, &p, &i) >= 0);
    }
    let live = snap(&s);
    assert_eq!(live["frame_dump"]["active"], true);
    assert_eq!(live["frame_dump"]["dir_name"], "20261202-180000");
    assert_eq!(live["frame_dump"]["seen"], 20);
    s.stop_frame_dump().unwrap();
    let v = snap(&s);
    if let Some(out) = std::env::var_os("VQ_WRITE_DUMP_FIXTURE") {
        std::fs::write(out, s.snapshot_json().unwrap()).unwrap();
    }
    let st = &v["frame_dump"];
    assert_eq!(st["active"], false);
    let queued = st["queued"].as_u64().unwrap();
    assert_eq!(
        queued + st["dropped_full"].as_u64().unwrap(),
        5,
        "images échantillonnées 0, 2, 4, 6, 8 : {st}"
    );
    assert_eq!(st["written"], queued);
    assert_eq!(st["limit_reached"], queued == 5);
    assert_eq!(st["skipped_cap"].as_u64().unwrap(), 10 - 5);
    // Aucun chemin complet dans l'instantané.
    assert!(!v
        .to_string()
        .contains(&*dir.path().to_string_lossy().replace('\\', "\\\\")));

    let index = std::fs::read_to_string(out.join(INDEX_FILE)).unwrap();
    let lines: Vec<serde_json::Value> = index
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len() as u64, queued);
    for (k, l) in lines.iter().enumerate() {
        assert_eq!(l["index"], k);
        assert_eq!(l["file"], frame_file_name(k as u64));
        assert_eq!(l["width"], 1280);
        assert_eq!(l["height"], 720);
        assert_eq!(l["exposure_ns"], 8_333_333);
        assert_eq!(l["iso"], 100);
        assert!(l["sensor_timestamp_ns"].as_u64().is_some());
        assert_eq!(l["demod"]["status"], "locked");
        assert_eq!(l["demod"]["markers_found"], 4);
        assert!(l["demod"]["packets_valid"][0].as_u64().unwrap() > 0);
        let seq = l["frame_seq"].as_u64().unwrap() as usize;
        assert_eq!(seq % 2, 0);
        let bytes = std::fs::read(out.join(l["file"].as_str().unwrap())).unwrap();
        let (w, h, data) = read_pgm(&bytes).expect("PGM P5");
        assert_eq!((w, h), (1280, 720));
        assert!(
            data == &originals[seq][..],
            "PGM {k} identique à l'image {seq} sans stride"
        );
    }
    // Arrêt idempotent ; plus rien n'est écrit ensuite.
    s.stop_frame_dump().unwrap();
    let f = tx.next_frame();
    let (p, i) = padded(&f, 0);
    feed(&s, &p, &i);
    assert_eq!(
        std::fs::read_to_string(out.join(INDEX_FILE))
            .unwrap()
            .lines()
            .count() as u64,
        queued
    );
    // Fermeture : un enregistrement en cours est arrêté proprement.
    s.start_frame_dump(&dir.path().join("frames").join("second"), 1, 3, MAX_BYTES)
        .unwrap();
    feed(&s, &p, &i);
    s.close();
    assert!(s
        .start_frame_dump(&dir.path().join("frames").join("third"), 1, 3, MAX_BYTES)
        .is_err());
    assert!(dir
        .path()
        .join("frames")
        .join("second")
        .join(frame_file_name(0))
        .is_file());
}

/// Budget d'octets fixé par l'application (cumul des enregistrements et espace libre) : strict à
/// travers la session ; au-delà du plafond natif, ramené à [`MAX_BYTES`].
#[test]
fn frame_dump_respects_the_byte_budget_given_by_the_app() {
    let dir = temp_dir("dumpbudget");
    let file = dir.path().join("b.bin");
    random_file(&file, SMALL, 31);
    let s = NativeSession::create(&dir.path().join("store"), "").unwrap();
    let out = dir.path().join("frames").join("20261202-190000");
    let per = pgm_len(640, 360) + JSONL_RESERVE;
    // Place pour 3 images et demie, 100 demandées.
    s.start_frame_dump(&out, 1, 100, per * 7 / 2).unwrap();
    let mut tx = TxFrames::ideal(&file, 640, 360);
    for _ in 0..12 {
        let f = tx.next_frame();
        let (p, i) = padded(&f, 0);
        assert!(feed(&s, &p, &i) >= 0);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    s.stop_frame_dump().unwrap();
    let st = &snap(&s)["frame_dump"];
    assert_eq!(st["max_bytes"], per * 7 / 2, "{st}");
    assert!(st["limit_reached"].as_bool().unwrap(), "{st}");
    let written = st["written"].as_u64().unwrap();
    assert!((1..=3).contains(&written), "{st}");
    let on_disk: u64 = std::fs::read_dir(&out)
        .unwrap()
        .map(|e| e.unwrap().metadata().unwrap().len())
        .sum();
    assert!(on_disk <= per * 7 / 2, "{on_disk} octets sur disque");
    // Budget supérieur au plafond natif : ramené au plafond.
    s.start_frame_dump(&dir.path().join("frames").join("big"), 1, 1, u64::MAX)
        .unwrap();
    assert_eq!(snap(&s)["frame_dump"]["max_bytes"], MAX_BYTES);
    s.close();
}
