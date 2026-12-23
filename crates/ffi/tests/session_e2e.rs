//! Tests d'intégration du cœur natif (`vq_ffi::session`) sur PC : images produites par
//! l'émetteur P0 réel (vq-sched + Modulator de vq-phy) et le canal synthétique vq-sim, plans Y
//! remis par `NativeSession::process_frame` comme le ferait la couche JNI.
//!
//! Résultats de SIMULATION : aucune image ne vient d'une caméra réelle.

mod common;

use common::*;
use vq_ffi::session::{codes, list_sessions, FrameInput, NativeSession};

/// 48 Kio : un chunk (C = 1, K = 1024).
const SMALL: u64 = 48 * 1024;

fn config() -> &'static str {
    r#"{"decode_threads": 2, "backlog_frames": 16}"#
}

/// Remet des images jusqu'à ce que `stop` soit vrai (vérifié toutes les `every` images).
fn run_until(
    s: &NativeSession,
    tx: &mut TxFrames,
    max_frames: usize,
    every: usize,
    mut prepare: impl FnMut(&vq_sim::LumaFrame) -> (Vec<u8>, FrameInput),
    mut stop: impl FnMut(&serde_json::Value) -> bool,
) -> (usize, serde_json::Value) {
    for i in 0..max_frames {
        let f = tx.next_frame();
        let (plane, input) = prepare(&f);
        let rc = feed(s, &plane, &input);
        assert!(rc >= 0, "image {i} refusée : code {rc}");
        if i % every == every - 1 {
            let v = snap(s);
            if stop(&v) {
                return (i + 1, v);
            }
        }
    }
    let v = snap(s);
    panic!("condition non atteinte après {max_frames} images : {v:#}");
}

fn await_confirmation(v: &serde_json::Value) -> bool {
    state(v) == "AWAIT_CONFIRMATION"
}

#[test]
fn full_transfer_padded_stride_typical_channel_exact_sha() {
    let dir = temp_dir("full");
    let file = dir.path().join("source.bin");
    let sha = random_file(&file, SMALL, 11);
    let store = dir.path().join("store");
    let s = NativeSession::create(&store, config()).expect("création");
    let mut tx = TxFrames::typical(&file, 1280, 720);
    assert_eq!(tx.file_sha256, sha);

    // Rien n'est écrit avant l'accord : le manifeste attend la confirmation.
    let (_, v) = run_until(&s, &mut tx, 400, 5, |f| padded(f, 64), await_confirmation);
    let pending = &v["pending_manifest"];
    assert_eq!(pending["manifest_id"], tx.manifest_id.as_str());
    assert_eq!(pending["file_size"], SMALL);
    assert_eq!(pending["safe_name"], "source.bin");
    assert!(pending["required_disk_bytes"].as_u64().unwrap() > SMALL);
    assert!(v["manifest"].is_null());
    assert!(list_sessions(&store).unwrap().is_empty());
    s.confirm(&tx.manifest_id).expect("confirmation");

    let (frames, _) = run_until(
        &s,
        &mut tx,
        3000,
        10,
        |f| padded(f, 64),
        |v| v["chunks"]["verified"] == 1,
    );
    // L'état COMPLETE peut être atteint alors que des lots déposés par les dernières images
    // attendent encore dans la file d'ingestion : ils sont ingérés ensuite (sans effet, le
    // fichier est complet). Les compteurs ne se comparent qu'au repos, file vidée (I6 de
    // docs/TRACE_FUNNEL.md) ; plus aucune image n'est remise, la file ne se remplit plus.
    let v = wait_for(&s, 60, |v| {
        state(v) == "COMPLETE" && v["frames"]["backlog_batches"] == 0
    });
    let fin = s.finalize().expect("finalisation");
    assert_eq!(fin.sha256, sha);
    assert_eq!(fin.size, SMALL);
    assert_eq!(fin.safe_name, "source.bin");
    assert_eq!(sha256_file(std::path::Path::new(&fin.path)), sha);
    assert_eq!(v["final_file"]["sha256"], sha.as_str());
    assert_eq!(v["progress"]["fraction"], 1.0);
    assert_eq!(v["progress"]["verified_bytes"], SMALL);

    // Instantané : compteurs réels cohérents.
    let lanes = v["lanes"].as_array().unwrap();
    assert_eq!(lanes.len(), 4);
    let b = &lanes[0];
    assert_eq!(b["lane"], "B");
    assert!(b["packets_valid"].as_u64().unwrap() > 0);
    assert!(b["rx"]["fragments_new"].as_u64().unwrap() > 0);
    let total_valid: u64 = lanes
        .iter()
        .map(|l| l["packets_valid"].as_u64().unwrap())
        .sum();
    assert_eq!(v["counters"]["packets_valid"], total_valid);
    let rx_packets: u64 = lanes
        .iter()
        .map(|l| l["rx"]["packets"].as_u64().unwrap())
        .sum();
    // Une image refusée file pleine (E_BACKLOG_FULL, remise à nouveau par `feed`) a déjà ses
    // paquets comptés dans packets_valid ; ils le sont aussi dans packets_backlog_dropped et
    // n'atteignent jamais le récepteur. Au repos : valides = ingérés + abandonnés (I6).
    let dropped = v["frames"]["packets_backlog_dropped"].as_u64().unwrap();
    assert_eq!(
        rx_packets + dropped,
        total_valid,
        "tous les paquets valides déposés ont été ingérés : {}",
        v["frames"]
    );
    assert!(v["frames"]["processed"].as_u64().unwrap() >= frames as u64);
    assert!(v["frames"]["proc_ms_avg"].as_f64().unwrap() > 0.0);
    assert!(v["screen"]["lock_acquisitions"].as_u64().unwrap() >= 1);
    let quad = v["screen"]["quad"].as_array().expect("quadrilatère");
    assert_eq!(quad.len(), 4);
    for c in quad {
        let (x, y) = (c[0].as_f64().unwrap(), c[1].as_f64().unwrap());
        assert!(
            (0.0..=1280.0).contains(&x) && (0.0..=720.0).contains(&y),
            "{c}"
        );
    }
    let mc = v["screen"]["macro_cell_px"].as_f64().unwrap();
    assert!((3.0..8.0).contains(&mc), "macro-cellule {mc} px");
    assert_eq!(v["frames"]["last_iso"], 100);
    assert!(v["chunk_map"]["worst"] == "V");
    assert_eq!(v["frames"]["invalid"], 0);
    s.close();
}

#[test]
fn rotation_90_matches_unrotated_capture() {
    let dir = temp_dir("rot");
    let file = dir.path().join("rot.bin");
    random_file(&file, SMALL, 12);
    let mut tx = TxFrames::ideal(&file, 1280, 720);
    let f = tx.next_frame();
    let straight = NativeSession::create(&dir.path().join("a"), "").unwrap();
    let rotated = NativeSession::create(&dir.path().join("b"), "").unwrap();
    let (p0, i0) = padded(&f, 0);
    let (p90, i90) = rotated90(&f);
    let n0 = straight.process_frame(&p0, &i0);
    let n90 = rotated.process_frame(&p90, &i90);
    assert_eq!(n0, 72, "canal idéal : 18 tuiles × 4 voies");
    assert_eq!(n90, n0, "la rotation du plan ne change pas le décodage");
    let a = snap(&straight);
    let b = snap(&rotated);
    assert_eq!(b["screen"]["image_width"], 720);
    assert_eq!(b["screen"]["image_height"], 1280);
    assert_eq!(b["screen"]["rotation_deg"], 90);
    // Après rotation d'affichage, le quadrilatère retombe sur celui de l'image d'origine.
    for k in 0..4 {
        for c in 0..2 {
            let qa = a["screen"]["quad"][k][c].as_f64().unwrap();
            let qb = b["screen"]["quad_display"][k][c].as_f64().unwrap();
            assert!((qa - qb).abs() < 0.5, "coin {k}/{c} : {qa} contre {qb}");
        }
    }
    // Le quadrilatère dans le plan fourni, lui, est dans le repère portrait.
    for k in 0..4 {
        let x = b["screen"]["quad"][k][0].as_f64().unwrap();
        assert!((0.0..=720.0).contains(&x));
    }
}

#[test]
fn bad_buffers_and_geometry_are_rejected_cleanly() {
    let dir = temp_dir("bad");
    let s = NativeSession::create(&dir.path().join("store"), "").unwrap();
    let ok = FrameInput {
        width: 640,
        height: 480,
        row_stride: 704,
        pixel_stride: 1,
        rotation_deg: 0,
        timestamp_ns: None,
        exposure_ns: None,
        iso: None,
        frame_duration_ns: None,
        readout_skew_ns: None,
    };
    let need = 479 * 704 + 640;
    let buf = vec![128u8; need];
    // Tampon trop court d'un octet, vide, ou géométrie incohérente : erreur propre.
    assert_eq!(
        s.process_frame(&buf[..need - 1], &ok),
        codes::E_BUFFER_TOO_SMALL
    );
    assert_eq!(s.process_frame(&[], &ok), codes::E_BUFFER_TOO_SMALL);
    let mut r = ok;
    r.row_stride = 600;
    assert_eq!(s.process_frame(&buf, &r), codes::E_INVALID_ARGUMENT);
    let mut r = ok;
    r.rotation_deg = 45;
    assert_eq!(s.process_frame(&buf, &r), codes::E_INVALID_ARGUMENT);
    let mut r = ok;
    r.width = 0;
    assert_eq!(s.process_frame(&buf, &r), codes::E_INVALID_ARGUMENT);
    let mut r = ok;
    r.pixel_stride = 0;
    assert_eq!(s.process_frame(&buf, &r), codes::E_INVALID_ARGUMENT);
    let mut r = ok;
    r.width = 100_000;
    r.row_stride = 100_000;
    assert_eq!(s.process_frame(&buf, &r), codes::E_INVALID_ARGUMENT);
    // pixelStride 2 (plan entrelacé) avec tampon suffisant : accepté, simplement sans écran.
    let mut r = ok;
    r.width = 320;
    r.pixel_stride = 2;
    assert_eq!(s.process_frame(&buf, &r), 0);
    // Un plan exact sans écran : 0 paquet, aucune erreur.
    assert_eq!(s.process_frame(&buf, &ok), 0);
    let v = snap(&s);
    assert_eq!(v["frames"]["invalid"], 7);
    assert_eq!(v["frames"]["processed"], 2);
    assert_eq!(v["frames"]["no_screen"], 2);
    assert!(v["last_frame_error"].is_string());
    assert_eq!(state(&v), "SEARCHING");
    assert!(v["screen"]["quad"].is_null());
    assert!(v["progress"].is_null());
    s.close();
    // Après fermeture : code dédié, jamais de panique.
    assert_eq!(s.process_frame(&buf, &ok), codes::E_CLOSED);
    assert_eq!(s.snapshot_json().unwrap_err().code(), "CLOSED");
}

#[test]
fn pause_ignores_frames_and_resume_completes() {
    let dir = temp_dir("pause");
    let file = dir.path().join("p.bin");
    // Chunk plein, donc sans bourrage connu : un plus petit fichier pourrait être fini avant la
    // pause (voie courte de l'ADR 0022). Même nombre de symboles qu'avant : K = 1024.
    let sha = random_file(&file, 262_144, 13);
    let s = NativeSession::create(&dir.path().join("store"), config()).unwrap();
    let mut tx = TxFrames::ideal(&file, 1280, 720);
    run_until(&s, &mut tx, 200, 2, |f| padded(f, 0), await_confirmation);
    s.confirm(&tx.manifest_id).unwrap();
    let (_, before) = run_until(
        &s,
        &mut tx,
        400,
        5,
        |f| padded(f, 0),
        |v| v["rx_counters"]["symbols_unique"].as_u64().unwrap() > 200,
    );
    s.pause().unwrap();
    let v = snap(&s);
    assert_eq!(state(&v), "PAUSED");
    assert_eq!(v["paused"], true);
    let processed = v["frames"]["processed"].as_u64().unwrap();
    for _ in 0..20 {
        let f = tx.next_frame();
        let (p, i) = padded(&f, 0);
        assert_eq!(s.process_frame(&p, &i), codes::E_PAUSED);
    }
    let v = snap(&s);
    assert_eq!(v["frames"]["paused_ignored"], 20);
    assert_eq!(
        v["frames"]["processed"], processed,
        "aucune démodulation en pause"
    );
    assert!(
        v["rx_counters"]["symbols_unique"].as_u64()
            >= before["rx_counters"]["symbols_unique"].as_u64()
    );
    let active = v["time"]["active_ms"].as_u64().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    let v = snap(&s);
    assert!(
        v["time"]["active_ms"].as_u64().unwrap() <= active + 60,
        "le temps actif ne court pas en pause"
    );
    s.resume().unwrap();
    assert_ne!(state(&snap(&s)), "PAUSED");
    run_until(
        &s,
        &mut tx,
        2000,
        10,
        |f| padded(f, 0),
        |v| v["chunks"]["verified"] == 1,
    );
    wait_for(&s, 60, |v| state(v) == "COMPLETE");
    assert_eq!(s.finalize().unwrap().sha256, sha);
}

#[test]
fn reject_hides_pending_manifest_until_confirmed() {
    let dir = temp_dir("reject");
    let file = dir.path().join("r.bin");
    random_file(&file, SMALL, 14);
    let s = NativeSession::create(&dir.path().join("store"), "").unwrap();
    let mut tx = TxFrames::ideal(&file, 1280, 720);
    run_until(&s, &mut tx, 200, 2, |f| padded(f, 0), await_confirmation);
    assert_eq!(s.reject("00").unwrap_err().code(), "INVALID_ARGUMENT");
    assert_eq!(
        s.reject(&"ab".repeat(32)).unwrap_err().code(),
        "UNKNOWN_MANIFEST"
    );
    s.reject(&tx.manifest_id).unwrap();
    let v = snap(&s);
    assert_eq!(state(&v), "SEARCHING");
    assert_eq!(v["pending_manifest"]["rejected"], true);
    // Rien n'a été créé sur disque.
    assert!(list_sessions(s.store_dir()).unwrap().is_empty());
    // L'utilisateur se ravise : la confirmation annule le refus.
    s.confirm(&tx.manifest_id).unwrap();
    let v = snap(&s);
    assert_eq!(v["manifest"]["manifest_id"], tx.manifest_id.as_str());
    assert_eq!(list_sessions(s.store_dir()).unwrap().len(), 1);
}

#[test]
fn resume_after_destroy_and_recreate_keeps_verified_chunks() {
    let dir = temp_dir("resume");
    let file = dir.path().join("multi.bin");
    // 4 chunks : les voies démarrent aux blocs 0, 1, 2, 3 (floor(voie·C/4)) ; H, V et D
    // vérifient leur bloc bien avant que B (cadence moitié) ne termine le bloc 0 : l'arrêt
    // survient dès le premier chunk vérifié, avant la fin.
    let len = 3 * 262_144 + 30_000;
    let sha = random_file(&file, len, 15);
    let store = dir.path().join("store");
    let mut tx = TxFrames::ideal(&file, 1280, 720);
    assert_eq!(tx.chunk_count, 4);
    let (verified_before, bytes_before) = {
        let s = NativeSession::create(&store, config()).unwrap();
        run_until(&s, &mut tx, 300, 2, |f| padded(f, 0), await_confirmation);
        s.confirm(&tx.manifest_id).unwrap();
        let (_, v) = run_until(
            &s,
            &mut tx,
            3000,
            1,
            |f| padded(f, 0),
            |v| v["chunks"]["verified"].as_u64().unwrap() >= 1,
        );
        let n = v["chunks"]["verified"].as_u64().unwrap();
        assert!(n < 4, "arrêt avant la fin");
        // Destruction du handle (équivalent de nativeDestroy) : tout est rendu durable.
        s.close();
        let after = list_sessions(&store).unwrap();
        assert_eq!(after.len(), 1);
        assert!(u64::from(after[0].verified_chunks) >= n);
        (after[0].verified_chunks, after[0].verified_bytes)
    };
    // Nouveau handle sur le même magasin : la session est listée puis reprise explicitement.
    let s = NativeSession::create(&store, config()).unwrap();
    let listed = list_sessions(&store).unwrap();
    assert_eq!(listed[0].manifest_id, tx.manifest_id);
    assert_eq!(listed[0].verified_chunks, verified_before);
    assert_eq!(listed[0].verified_bytes, bytes_before);
    assert!(!listed[0].finalized);
    s.resume_session(&tx.manifest_id).unwrap();
    let v = snap(&s);
    assert_eq!(v["manifest"]["manifest_id"], tx.manifest_id.as_str());
    assert_eq!(v["chunks"]["verified"], verified_before);
    assert_eq!(v["progress"]["verified_bytes"], bytes_before);
    assert_eq!(v["throughput"]["resumed_verified_bytes"], bytes_before);
    // L'émetteur a continué pendant l'interruption.
    tx.skip_presentations(600);
    run_until(
        &s,
        &mut tx,
        6000,
        10,
        |f| padded(f, 0),
        |v| v["chunks"]["verified"] == 4,
    );
    let v = wait_for(&s, 60, |v| state(v) == "COMPLETE");
    assert!(v["throughput"]["optical_verified_bytes"].as_u64().unwrap() <= len - bytes_before);
    let fin = s.finalize().unwrap();
    assert_eq!(fin.sha256, sha);
    assert_eq!(sha256_file(std::path::Path::new(&fin.path)), sha);
    s.close();
    let listed = list_sessions(&store).unwrap();
    assert!(listed[0].finalized);
    assert_eq!(listed[0].verified_chunks, 4);
    assert_eq!(listed[0].verified_bytes, len);
}

#[test]
fn session_list_matches_receiver_and_delete_needs_closed_store() {
    let dir = temp_dir("list");
    let file = dir.path().join("l.bin");
    random_file(&file, SMALL, 16);
    let store = dir.path().join("store");
    let s = NativeSession::create(&store, "").unwrap();
    // Un seul handle par magasin.
    let e = NativeSession::create(&store, "").err().expect("refus");
    assert_eq!(e.code(), "STORE_IN_USE");
    let mut tx = TxFrames::ideal(&file, 1280, 720);
    run_until(&s, &mut tx, 200, 2, |f| padded(f, 0), await_confirmation);
    s.confirm(&tx.manifest_id).unwrap();
    let json: serde_json::Value =
        serde_json::from_str(&vq_ffi::session::list_sessions_json(&store).unwrap()).unwrap();
    assert_eq!(json["store_open"], true);
    assert_eq!(json["sessions"][0]["manifest_id"], tx.manifest_id.as_str());
    assert_eq!(json["sessions"][0]["file_size"], SMALL);
    assert_eq!(
        vq_ffi::session::delete_session(&store, &tx.manifest_id)
            .unwrap_err()
            .code(),
        "STORE_IN_USE"
    );
    s.close();
    assert_eq!(
        vq_ffi::session::delete_session(&store, "../x")
            .unwrap_err()
            .code(),
        "INVALID_ARGUMENT"
    );
    assert!(vq_ffi::session::delete_session(&store, &tx.manifest_id).unwrap());
    assert!(!vq_ffi::session::delete_session(&store, &tx.manifest_id).unwrap());
    assert!(list_sessions(&store).unwrap().is_empty());
    // Magasin inexistant : liste vide, rien n'est créé.
    let none = dir.path().join("absent");
    assert!(list_sessions(&none).unwrap().is_empty());
    assert!(!none.exists());
}

#[test]
fn trace_jsonl_has_minimal_fields_and_material_source() {
    let dir = temp_dir("trace");
    let file = dir.path().join("t.bin");
    random_file(&file, SMALL, 17);
    let s = NativeSession::create(&dir.path().join("store"), "").unwrap();
    let path = dir.path().join("trace.jsonl");
    s.start_trace(&path).unwrap();
    s.set_thermal_status(1).unwrap();
    let mut tx = TxFrames::ideal(&file, 1280, 720);
    run_until(&s, &mut tx, 200, 2, |f| padded(f, 0), await_confirmation);
    s.confirm(&tx.manifest_id).unwrap();
    for _ in 0..40 {
        let f = tx.next_frame();
        let (p, i) = padded(&f, 0);
        feed(&s, &p, &i);
    }
    std::thread::sleep(std::time::Duration::from_millis(1200));
    s.pause().unwrap();
    s.resume().unwrap();
    s.stop_trace().unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let mut events = Vec::new();
    for line in text.lines() {
        let v: serde_json::Value = serde_json::from_str(line).expect("ligne JSON");
        let o = v.as_object().unwrap();
        for f in vq_ffi::session::trace::REQUIRED_FIELDS {
            assert!(o.contains_key(f), "champ {f} absent : {line}");
        }
        assert_eq!(o["source"], "materiel");
        assert_eq!(o["profile"], "P0");
        assert!(o["utc"].is_null());
        events.push(o["event"].as_str().unwrap().to_owned());
    }
    for e in ["start", "lock", "progress", "pause", "resume"] {
        assert!(
            events.iter().any(|x| x == e),
            "événement {e} absent : {events:?}"
        );
    }
    assert!(text.contains("\"thermal_status\":\"light\""));
    // Aucun chemin ni contenu journalisé.
    assert!(!text.contains("t.bin"));
    assert!(!text.contains(&dir.path().to_string_lossy().replace('\\', "\\\\")));
}

#[test]
fn concurrent_frames_are_dropped_not_blocked() {
    let dir = temp_dir("busy");
    let file = dir.path().join("c.bin");
    random_file(&file, SMALL, 18);
    let s = std::sync::Arc::new(NativeSession::create(&dir.path().join("store"), "").unwrap());
    let mut tx = TxFrames::ideal(&file, 1280, 720);
    let f = tx.next_frame();
    let (p, i) = padded(&f, 0);
    let p = std::sync::Arc::new(p);
    let mut handles = Vec::new();
    for _ in 0..4 {
        let (s, p) = (s.clone(), p.clone());
        handles.push(std::thread::spawn(move || {
            (0..10)
                .map(|_| s.process_frame(&p, &i))
                .collect::<Vec<i32>>()
        }));
    }
    let codes_seen: Vec<i32> = handles
        .into_iter()
        .flat_map(|h| h.join().expect("pas de panique"))
        .collect();
    let busy = codes_seen.iter().filter(|&&c| c == codes::E_BUSY).count() as u64;
    let full = codes_seen
        .iter()
        .filter(|&&c| c == codes::E_BACKLOG_FULL)
        .count() as u64;
    assert!(codes_seen
        .iter()
        .all(|&c| c == 72 || c == codes::E_BUSY || c == codes::E_BACKLOG_FULL));
    let v = snap(&s);
    assert_eq!(v["frames"]["busy_dropped"], busy);
    assert_eq!(v["frames"]["backlog_dropped"], full);
    assert_eq!(v["frames"]["processed"].as_u64().unwrap(), 40 - busy);
}

#[test]
fn lost_state_when_screen_disappears_during_reception() {
    let dir = temp_dir("lost");
    let file = dir.path().join("lost.bin");
    random_file(&file, SMALL, 19);
    let s = NativeSession::create(&dir.path().join("store"), "").unwrap();
    let mut tx = TxFrames::ideal(&file, 1280, 720);
    run_until(&s, &mut tx, 200, 2, |f| padded(f, 0), await_confirmation);
    s.confirm(&tx.manifest_id).unwrap();
    let f = tx.next_frame();
    let (p, i) = padded(&f, 0);
    assert_eq!(feed(&s, &p, &i), 72);
    assert_eq!(state(&snap(&s)), "RECEIVING");
    // Écran hors champ : des images arrivent mais aucun écran n'est verrouillé.
    let blank = vec![40u8; p.len()];
    let t = std::time::Instant::now();
    while t.elapsed() < std::time::Duration::from_millis(2300) {
        assert_eq!(s.process_frame(&blank, &i), 0);
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    let v = snap(&s);
    assert_eq!(state(&v), "LOST");
    assert_eq!(v["rx_state"], "RECEIVING");
    assert_eq!(v["screen"]["locked"], false);
    // L'écran revient : relock mesuré.
    let f = tx.next_frame();
    let (p, i) = padded(&f, 0);
    assert_eq!(feed(&s, &p, &i), 72);
    let v = snap(&s);
    assert_eq!(state(&v), "RECEIVING");
    assert!(v["screen"]["last_relock_ms"].as_u64().unwrap() >= 2000);
    assert_eq!(v["screen"]["lock_acquisitions"], 2);
}
