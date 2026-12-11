//! Lot L8 (ADR 0012 D6) : session rapide FF1 native (`vq_ffi::session::fast::FastSession`) sur
//! PC, de bout en bout. Images : caméra SYNTHÉTIQUE `fast-synth` (SIMULATION, canal `vq-sim`
//! non calibré : on valide la CHAÎNE LOGICIELLE [pipeline temps réel, ingestion, `vq-rx`,
//! reprise, SHA-256], pas le canal optique ni le coût sur le téléphone).
//!
//! (a) bout en bout à cadence libre : fichier reconstruit, SHA-256 identique (relu sur disque),
//!     trace JSONL lisible ;
//! (b) reprise : arrêt au milieu (destruction), nouvelle session sur le même magasin, fin du
//!     transfert, octets repris comptés à part ;
//! (e) équivalence : sur le même jeu, mêmes états (lignes d'état de `fast-decode`) que la chaîne
//!     de la CLI `fast-decode --realtime` sans dégradation, et mêmes blocs au bit près (empreinte
//!     `empreinte_decodage` de `vq_fast_bench`) que le récepteur hors ligne `Ff1Receiver`.
//!
//! Les cas (c) refus et (d) non-blocage sont dans `tests/fast_refusals.rs`.

mod fast_common;

use std::path::Path;
use std::time::Duration;

use fast_common::*;
use sha2::{Digest, Sha256};
use vorqalux_cli::fastdecode::{self, FastDecodeOptions};
use vorqalux_cli::fastrealtime::{self, RealtimeOptions};
use vq_fast::ff1::realtime::DEFAULT_REGISTER_EVERY;
use vq_fast::ff1::{Ff1Receiver, Ff1ReceiverConfig, StateDecoded, TrackingOptions};
use vq_fast::front::FrameInput;
use vq_ffi::session::fast::{state_line, FastSession, FastSubmit};
use vq_ffi::session::list_sessions;

/// Réglages communs des tests : file d'entrée assez large pour un jeu entier (aucune image
/// refusée à cadence libre), dégradation coupée (équivalence stricte), empreintes.
const STRICT: &str = r#"{"accept": "first", "fingerprint": true, "input_queue": 4096,
    "degrade": false}"#;

#[test]
fn fast_window_matches_the_sender_constant() {
    assert_eq!(
        vq_ffi::session::fast::config::FAST_WINDOW,
        vq_sched::MAX_FAST_WINDOW
    );
}

/// (a) Bout en bout : jeu synthétique d'un fichier de 200 Kio (code 1), soumis sans cadence,
/// puis finalisation : PASS, SHA-256 relu égal au fichier émis ; trace JSONL d'une ligne par
/// seconde au moins, chaque ligne un objet JSON avec son événement.
#[test]
fn end_to_end_free_rate_rebuilds_the_file_with_the_same_sha256() {
    let _g = heavy();
    let dir = temp_dir("a");
    let cap = dir.path().join("cap");
    let syn = synth(&small(&cap, 1, 200 * 1024, 3));
    let sha = syn.source_sha256.clone().unwrap();
    let store = dir.path().join("store");
    let s = FastSession::create(&store, STRICT).expect("création");
    let trace = dir.path().join("trace.jsonl");
    s.start_trace(&trace).expect("trace");
    s.set_device_state(r#"{"thermal_status": 1, "thermal_headroom": 0.42}"#)
        .unwrap();
    let out = submit_all(&s, &cap);
    assert!(!out.is_empty());
    assert!(
        out.iter().all(|r| *r == FastSubmit::Accepted),
        "{:?}",
        out.iter().filter(|r| **r != FastSubmit::Accepted).count()
    );
    let v = wait_processed(&s, Duration::from_secs(600));
    assert_eq!(v.frames.processed, out.len() as u64);
    // Au moins une seconde de trace.
    std::thread::sleep(Duration::from_millis(1100));
    let fin = s.finalize().expect("finalisation");
    assert_eq!(fin.status, "PASS", "{}", fin.reason);
    let f = fin.final_file.clone().expect("fichier final");
    assert_eq!(f.sha256, sha);
    assert_eq!(f.sha256_reread.as_deref(), Some(sha.as_str()));
    assert_eq!(f.manifest_sha256, sha);
    assert_eq!(sha256_file(Path::new(&f.path)), sha);
    let snap = &fin.snapshot;
    assert!(snap.finished);
    assert_eq!(snap.state, "COMPLETE");
    assert_eq!(snap.frames.submitted, out.len() as u64);
    assert_eq!(snap.frames.accepted, out.len() as u64);
    let c = &snap.pipeline.counters;
    assert_eq!(c.frames_processed, out.len() as u64);
    assert_eq!(c.states_lost, 0);
    assert!(snap.pipeline.realtime_held);
    assert_eq!(c.states_output, snap.states.decoded);
    assert_eq!(snap.blocks.decoded, snap.ingest.state_blocks_decoded);
    assert!(snap.blocks.decoded > 0 && snap.blocks.decoded <= snap.blocks.shown);
    assert_eq!(snap.throughput.resumed_verified_bytes, Some(0));
    assert_eq!(snap.throughput.optical_verified_bytes, Some(200 * 1024));
    assert!(snap.throughput.useful_kio_s_sensor.is_some_and(|k| k > 0.0));
    assert!(snap.events.iter().any(|e| e.kind == "final_file"));
    assert_eq!(snap.device.state.thermal_status, Some(1));
    assert_eq!(snap.device.thermal_status_name.as_deref(), Some("light"));
    assert_eq!(
        snap.pipeline.threads.len(),
        5,
        "{:?}",
        snap.pipeline.threads
    );
    assert!(snap.pipeline.latency_ms.front.n > 0 && snap.pipeline.latency_ms.ldpc.n > 0);
    let fp = snap.fingerprint.as_ref().expect("empreintes");
    assert_eq!(fp.states, snap.states.decoded);
    // Après la finalisation, le pipeline est arrêté : soumission refusée, instantané lisible.
    let one = vec![0u8; 16];
    assert_eq!(
        s.submit(&vq_ffi::session::fast::FastFrame {
            luma: &one,
            width: 4,
            height: 4,
            row_stride: 4,
            pixel_stride: 1,
            timestamp_ns: None,
            frame_number: None,
            dropped_before: None,
        }),
        FastSubmit::Closed
    );
    s.stop_trace().unwrap();
    s.close();
    let text = std::fs::read_to_string(&trace).unwrap();
    let lines: Vec<serde_json::Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).expect("ligne JSON"))
        .collect();
    let events: Vec<&str> = lines.iter().filter_map(|l| l["event"].as_str()).collect();
    assert_eq!(events.first(), Some(&"start"));
    assert_eq!(events.last(), Some(&"stop"));
    assert!(
        events.contains(&"progress") && events.contains(&"finish"),
        "{events:?}"
    );
    assert!(lines[0]["config"].is_object() && lines[0]["profile"] == "FF1");
    for l in &lines {
        assert!(l["run_id"].is_string() && l["monotonic_ns"].is_u64());
        assert!(l["pipeline"]["latency_ms"]["front"]["p95"].is_number());
    }
    // La session est persistée, finalisée, et le magasin est libéré.
    let list = list_sessions(&store).unwrap();
    assert_eq!(list.len(), 1);
    assert!(list[0].finalized);
}

/// (b) Reprise : première session arrêtée (détruite) après au moins un chunk prouvé et avant la
/// fin (émission à fenêtre d'un chunk) ; seconde session sur le même magasin qui reçoit le jeu depuis le début : la session
/// persistée est reprise sans nouvelle confirmation, le transfert se termine, SHA-256 identique,
/// octets repris comptés à part.
#[test]
fn resume_after_destruction_finishes_the_transfer() {
    let _g = heavy();
    let dir = temp_dir("b");
    let cap = dir.path().join("cap");
    // Fenêtre du carrousel d'un chunk : les chunks sont émis (et prouvés) l'un après l'autre,
    // ce qui permet d'arrêter la réception entre deux (avec W = 64, les quatre chunks d'un
    // fichier de 1 Mio reçoivent leurs symboles ensemble et sont prouvés presque en même temps).
    let mut o = small(&cap, 1, 1024 * 1024, 5);
    o.window = 1;
    let syn = synth(&o);
    let sha = syn.source_sha256.clone().unwrap();
    let chunks = syn.chunk_count.unwrap();
    assert!(chunks >= 4, "{chunks} chunks");
    let store = dir.path().join("store");
    // Première session : images par paquets de 8, arrêt dès qu'un chunk est prouvé.
    let s1 = FastSession::create(&store, STRICT).unwrap();
    let mut r = Replay::open(&cap);
    let (w, h) = (r.width, r.height);
    let mut sent = 0usize;
    let mut verified = 0u32;
    'outer: loop {
        for _ in 0..8 {
            let Some((rec, luma)) = r.next() else {
                break 'outer;
            };
            assert_eq!(submit(&s1, &rec, luma, w, h), FastSubmit::Accepted);
            sent += 1;
        }
        wait_processed(&s1, Duration::from_secs(300));
        let v = wait_for(&s1, Duration::from_secs(5), |v| {
            v.progress.as_ref().is_some_and(|p| p.verified > 0)
        });
        verified = v.progress.as_ref().map_or(0, |p| p.verified);
        if verified > 0 {
            break;
        }
    }
    assert!(
        verified > 0 && verified < chunks,
        "{verified} / {chunks} après {sent} images"
    );
    drop(s1); // destruction : pipeline arrêté, données rendues durables, magasin libéré
    let list = list_sessions(&store).unwrap();
    assert_eq!(list.len(), 1);
    assert!(!list[0].finalized);
    let kept = list[0].verified_bytes;
    assert!(kept > 0);
    // Seconde session, en mode manuel : la reprise d'une session déjà acceptée n'attend pas
    // d'accord (même règle que le profil P0).
    let s2 = FastSession::create(
        &store,
        r#"{"accept": "manual", "fingerprint": true, "input_queue": 4096, "degrade": false}"#,
    )
    .unwrap();
    let out = submit_all(&s2, &cap);
    assert!(out.iter().all(|x| *x == FastSubmit::Accepted));
    let fin = s2.finalize().unwrap();
    assert_eq!(fin.status, "PASS", "{}", fin.reason);
    assert_eq!(fin.final_file.as_ref().unwrap().sha256, sha);
    let t = &fin.snapshot.throughput;
    assert!(t.resumed_verified_bytes.is_some_and(|b| b >= kept), "{t:?}");
    assert_eq!(
        t.resumed_verified_bytes.unwrap() + t.optical_verified_bytes.unwrap(),
        syn.file_size.unwrap()
    );
    assert_eq!(fin.snapshot.rx_counters.sessions_resumed, 1);
    assert!(fin.snapshot.pending_manifest.is_none());
    assert!(fin
        .snapshot
        .events
        .iter()
        .any(|e| e.kind == "session_attached"));
}

/// Empreinte `empreinte_decodage` de `vq_fast_bench stages` (crates/fast/devbench) calculée sur
/// les états rendus par le récepteur HORS LIGNE.
fn offline_decode_sha(cap: &Path) -> (String, String, u64) {
    let mut cfg = Ff1ReceiverConfig::default();
    cfg.front.tracking = TrackingOptions::enabled();
    cfg.front.register_every = DEFAULT_REGISTER_EVERY;
    let mut rx = Ff1Receiver::new(cfg);
    let mut r = Replay::open(cap);
    let (w, h) = (r.width, r.height);
    let mut states: Vec<StateDecoded> = Vec::new();
    while let Some((rec, luma)) = r.next() {
        let input = FrameInput {
            index: rec.index,
            ts: rec.sensor_timestamp_ns,
            dropped_before: rec.dropped_before.unwrap_or(0),
            luma,
            width: w,
            height: h,
        };
        states.extend(rx.push_frame(&input).states);
    }
    states.extend(rx.flush());
    let mut d = Sha256::new();
    let mut lines = Sha256::new();
    for st in &states {
        let r = &st.report;
        for v in [
            u64::from(r.counter),
            u64::from(r.epoch),
            r.blocks as u64,
            r.decoded as u64,
            r.lost_not_converged as u64,
            r.lost_crc as u64,
            r.lost_erased as u64,
            r.rejected_header as u64,
        ] {
            d.update(v.to_le_bytes());
        }
        for b in &st.blocks {
            d.update((b.index as u64).to_le_bytes());
            d.update(&b.payload);
        }
        lines.update(state_line(st).as_bytes());
    }
    let hex = |x: &[u8]| x.iter().map(|b| format!("{b:02x}")).collect::<String>();
    (
        hex(&d.finalize()),
        hex(&lines.finalize()),
        states.len() as u64,
    )
}

/// Empreinte `empreinte_etats` recalculée depuis le `etats.csv` de `fast-decode` (colonnes
/// compteur, époque, puis blocs … itérations max), comme `vq_fast_bench compare`.
fn csv_states_sha(etats: &Path) -> (String, u64) {
    let text = std::fs::read_to_string(etats).unwrap();
    let mut h = Sha256::new();
    let mut n = 0u64;
    for l in text.lines().skip(1) {
        let c: Vec<&str> = l.split(',').collect();
        let line = format!(
            "{},{},{},{},{},{},{},{},{},{}\n",
            c[0], c[1], c[9], c[10], c[11], c[12], c[13], c[14], c[15], c[16]
        );
        h.update(line.as_bytes());
        n += 1;
    }
    (h.finalize().iter().map(|b| format!("{b:02x}")).collect(), n)
}

/// (e) Équivalence avec la chaîne de la CLI et le récepteur hors ligne, sur un même jeu.
#[test]
fn same_states_as_the_cli_realtime_chain_and_same_blocks_as_offline() {
    let _g = heavy();
    let dir = temp_dir("e");
    let cap = dir.path().join("cap");
    let syn = synth(&small(&cap, 3, 200 * 1024, 7));
    let sha = syn.source_sha256.clone().unwrap();
    // Chaîne de la CLI : `fast-decode --realtime`, mêmes réglages du pipeline (suivi, recalage
    // amorti, 2 + 1 + 2 fils), file large et dégradation coupée (aucune image ni aucun état
    // perdu, équivalence stricte).
    let opts = FastDecodeOptions {
        capture: cap.clone(),
        out: dir.path().join("cli"),
        report: None,
        experimental_codes: false,
        expect_sha256: Some(fastdecode::parse_sha256(&sha).unwrap()),
        tag: None,
        frames: None,
        stop_when_complete: false,
        force: false,
        progress_every: 0,
        ruler_purity: None,
    };
    let rt = RealtimeOptions {
        speed: 4.0,
        input_queue: 4096,
        degrade: false,
        ..RealtimeOptions::default()
    };
    let cli = fastrealtime::run(&opts, &rt, &mut std::io::sink()).expect("fast-decode --realtime");
    assert_eq!(cli.status, "PASS", "{}", cli.reason);
    assert_eq!(cli.refused_queue_full, 0);
    let (cli_states, cli_n) = csv_states_sha(&Path::new(&cli.report_dir).join("etats.csv"));
    // Session rapide native, mêmes réglages.
    let s = FastSession::create(
        &dir.path().join("store"),
        &format!(
            r#"{{"accept": "first", "fingerprint": true, "input_queue": 4096, "degrade": false,
                "expect_sha256": "{sha}"}}"#
        ),
    )
    .unwrap();
    let out = submit_all(&s, &cap);
    assert!(out.iter().all(|x| *x == FastSubmit::Accepted));
    let fin = s.finalize().unwrap();
    assert_eq!(fin.status, "PASS", "{}", fin.reason);
    let fp = fin.snapshot.fingerprint.clone().unwrap();
    // Mêmes états que la CLI (ordre de clôture, compteurs, pertes par cause, itérations).
    assert_eq!(fp.states, cli_n);
    assert_eq!(fp.states_sha256, cli_states);
    assert_eq!(fin.snapshot.blocks.decoded, cli.blocks_decoded);
    assert_eq!(fin.snapshot.blocks.shown, cli.blocks_shown);
    // Mêmes blocs, charges comprises, que le récepteur hors ligne.
    let (off_decode, off_states, off_n) = offline_decode_sha(&cap);
    assert_eq!(fp.states, off_n);
    assert_eq!(fp.states_sha256, off_states);
    assert_eq!(fp.decode_sha256, off_decode);
    println!(
        "équivalence : {} états, {} / {} blocs, empreinte_decodage {}, empreinte_etats {}",
        fp.states, fp.blocks_decoded, fp.blocks_shown, fp.decode_sha256, fp.states_sha256
    );
}
