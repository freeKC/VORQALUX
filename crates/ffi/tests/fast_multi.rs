//! Sources multiples de la session rapide (EXPÉRIMENTAL, étapes MS1 et MS3 de la directive du
//! 2026-12-09) : `FastSession::declare_source`, `submit_source`, `stop_source`, collecteur commun.
//! TEST, SIMULATION : caméras SYNTHÉTIQUES `fast-synth` (canal `vq-sim` non calibré) qui filment
//! LA MÊME émission avec des capteurs de résolutions différentes ; on valide la chaîne logicielle
//! (un pipeline par source, un collecteur, un récepteur), pas le canal optique ni un gain
//! multicapteur réel.
//!
//! (M1) cohérence interne : une source alimentée par `submit` et par `submit_source(0, …)` donne
//!      le même décodage (les deux passent par le MÊME code depuis ce lot : la non-régression
//!      à une source repose sur `fast_e2e` [équivalence au bit près avec la CLI et le récepteur
//!      hors ligne] et sur l'outil des empreintes de référence, pas sur ce test) ;
//! (M2) deux sources de résolutions différentes, chacune seule insuffisante, l'union reconstruit
//!      (SHA-256 identique), doublons et états communs dans le recouvrement ;
//! (M3) trois sources, une déclarée en cours de route, une arrêtée en cours de route (rien de
//!      perdu), arrivées désordonnées entre sources ;
//! (M4) deux émissions différentes mêlées : refus propre de l'autre émission, qui ne compte ni
//!      comme contribution ni dans les états de l'émission retenue ;
//! (M5) pause et reprise à plusieurs sources, dont une arrêtée pendant la pause, puis
//!      redéclaration d'une source arrêtée ; pause avec toutes les sources arrêtées.
//! La contradiction injectée et la table bornée sont testées sans optique dans
//! `crates/rx/tests/multi_sources.rs`.

mod fast_common;

use std::path::Path;
use std::time::Duration;

use fast_common::*;
use vorqalux_cli::capture::FrameRecord;
use vq_ffi::session::fast::{FastFrame, FastSession, FastSnapshot, FastSubmit};
use vq_rx::multi::ObservationMeta;

const CONFIG: &str = r#"{"accept": "first", "fingerprint": true, "input_queue": 4096,
    "degrade": false}"#;

/// Jeu synthétique de la même émission (fichier, format, compteur initial communs) vu par un
/// capteur `sensor` à l'échelle `scale` (pixels capteur par pixel écran), canal de graine `chan`.
fn capture(
    dir: &Path,
    name: &str,
    size: u64,
    file_seed: u64,
    sensor: (u32, u32),
    scale: f64,
    chan: u64,
) -> (std::path::PathBuf, String, String) {
    let cap = dir.join(name);
    let mut o = small(&cap, 1, size, file_seed);
    o.sensor = Some(sensor);
    o.scale = scale;
    o.seed = chan;
    o.phase_ms = (chan % 7) as f64 * 3.0;
    let r = synth(&o);
    (cap, r.source_sha256.unwrap(), r.tag.unwrap())
}

/// Soumet une image à la source `src` (métadonnées d'observation de l'enregistrement).
fn put(
    s: &FastSession,
    src: u32,
    rec: &FrameRecord,
    luma: &[u8],
    w: usize,
    h: usize,
) -> FastSubmit {
    let f = FastFrame {
        luma,
        width: w as u32,
        height: h as u32,
        row_stride: w as u32,
        pixel_stride: 1,
        timestamp_ns: rec.sensor_timestamp_ns,
        frame_number: None,
        dropped_before: None,
    };
    let meta = ObservationMeta {
        timestamp_ns: rec.sensor_timestamp_ns,
        exposure_ns: Some(8_000_000),
        iso: Some(100 + src),
        rolling_shutter_skew_ns: Some(16_000_000),
        ..ObservationMeta::default()
    };
    s.submit_source(src, &f, &meta)
}

/// Images d'un jeu.
fn frames(cap: &Path) -> usize {
    let mut r = Replay::open(cap);
    let mut n = 0;
    while r.next().is_some() {
        n += 1;
    }
    n
}

/// Une source seule sur la tranche `[a, b)` des images : statut final.
fn alone(store: &Path, cap: &Path, a: usize, b: usize) -> String {
    let s = FastSession::create(store, CONFIG).unwrap();
    let mut r = Replay::open(cap);
    let (w, h) = (r.width, r.height);
    let mut k = 0;
    while let Some((rec, luma)) = r.next() {
        if (a..b).contains(&k) {
            assert_eq!(put(&s, 0, &rec, luma, w, h), FastSubmit::Accepted);
        }
        k += 1;
    }
    let fin = s.finalize().unwrap();
    fin.status
}

fn source(v: &FastSnapshot, id: u32) -> &vq_rx::multi::SourceStats {
    v.fusion
        .sources
        .iter()
        .find(|s| s.source.0 == id)
        .unwrap_or_else(|| panic!("source {id} absente du collecteur"))
}

/// Cohérence des sections par source avec les sections globales.
fn check_totals(v: &FastSnapshot) {
    let sum = |f: &dyn Fn(&vq_ffi::session::fast::snapshot::SourceView) -> u64| -> u64 {
        v.sources.iter().map(f).sum()
    };
    assert_eq!(sum(&|s| s.frames.processed), v.frames.processed);
    assert_eq!(sum(&|s| s.frames.accepted), v.frames.accepted);
    assert_eq!(sum(&|s| s.states.decoded), v.states.decoded);
    assert_eq!(sum(&|s| s.blocks.decoded), v.blocks.decoded);
    let f = &v.fusion;
    assert_eq!(
        f.sources.iter().map(|s| s.symbols).sum::<u64>(),
        v.ingest.symbols
    );
    assert_eq!(
        f.sources.iter().map(|s| s.symbols_stored).sum::<u64>(),
        v.ingest.symbols_stored
    );
    assert_eq!(
        f.sources.iter().map(|s| s.states).sum::<u64>(),
        v.ingest.states
    );
    for s in &f.sources {
        assert_eq!(s.symbols_new, s.symbols_stored);
        assert_eq!(
            s.symbols,
            s.symbols_stored
                + s.symbols_buffered
                + s.symbols_other_emission
                + s.symbols_dup_self
                + s.symbols_dup_other
                + s.symbols_dup_unattributed
                + s.symbols_for_verified
                + s.symbols_receiver_conflict
                + s.symbols_other,
            "{s:?}"
        );
    }
    let n = f.sources.len();
    for i in 0..n {
        for j in 0..n {
            assert_eq!(f.overlap_states[i][j], f.overlap_states[j][i]);
            assert_eq!(f.overlap_symbols[i][j], f.overlap_symbols[j][i]);
        }
    }
    assert_eq!(f.states_single + f.states_common, f.states_distinct);
    assert_eq!(f.contradictions, 0);
}

/// (M1) Cohérence interne (pas une preuve de non-régression, voir l'en-tête) : `submit` et
/// `submit_source(0, …)` avec déclaration donnent les mêmes empreintes, compteurs déterministes
/// et fichier ; un seul pipeline (5 fils, noms inchangés).
#[test]
fn one_source_by_submit_and_by_submit_source_decode_the_same() {
    let _g = heavy();
    let dir = temp_dir("m1");
    let (cap, sha, _) = capture(dir.path(), "a", 200 * 1024, 3, (1408, 880), 1.047, 3);
    let legacy = {
        let s = FastSession::create(&dir.path().join("l"), CONFIG).unwrap();
        let out = submit_all(&s, &cap);
        assert!(out.iter().all(|r| *r == FastSubmit::Accepted));
        s.finalize().unwrap()
    };
    let multi = {
        let s = FastSession::create(&dir.path().join("m"), CONFIG).unwrap();
        s.declare_source(
            0,
            r#"{"info": {"label": "principale", "width": 1408, "height": 880}}"#,
        )
        .unwrap();
        let mut r = Replay::open(&cap);
        let (w, h) = (r.width, r.height);
        while let Some((rec, luma)) = r.next() {
            assert_eq!(put(&s, 0, &rec, luma, w, h), FastSubmit::Accepted);
        }
        s.finalize().unwrap()
    };
    for f in [&legacy, &multi] {
        assert_eq!(f.status, "PASS", "{}", f.reason);
        assert_eq!(f.final_file.as_ref().unwrap().sha256, sha);
    }
    let (a, b) = (&legacy.snapshot, &multi.snapshot);
    assert_eq!(a.fingerprint, b.fingerprint);
    assert_eq!(a.states, b.states);
    assert_eq!(a.blocks, b.blocks);
    assert_eq!(a.frames.submitted, b.frames.submitted);
    assert_eq!(a.frames.processed, b.frames.processed);
    let (ia, ib) = (&a.ingest, &b.ingest);
    assert_eq!(
        (
            ia.states,
            ia.state_blocks,
            ia.state_blocks_decoded,
            ia.blocks,
            ia.manifests
        ),
        (
            ib.states,
            ib.state_blocks,
            ib.state_blocks_decoded,
            ib.blocks,
            ib.manifests
        )
    );
    assert_eq!(ia.symbols, ib.symbols);
    assert_eq!(
        a.pipeline.counters.states_output,
        b.pipeline.counters.states_output
    );
    assert_eq!(b.pipeline.threads.len(), 5, "{:?}", b.pipeline.threads);
    assert!(b
        .pipeline
        .threads
        .iter()
        .all(|t| t.name.starts_with("vq-ff1-")));
    for v in [a, b] {
        assert_eq!(v.sources.len(), 1);
        assert_eq!(v.fusion.sources.len(), 1);
        check_totals(v);
        assert_eq!(v.fusion.states_common, 0);
    }
    let s0 = &b.sources[0];
    assert_eq!(s0.declarations, 1);
    assert_eq!(
        s0.info.as_ref().unwrap().label.as_deref(),
        Some("principale")
    );
    assert_eq!(s0.observation.last.iso, Some(100));
    assert!(s0.observation.fps_sensor_avg.is_some_and(|f| f > 1.0));
    assert!(source(b, 0).declared && !source(a, 0).declared);
}

/// (M2) Deux capteurs de résolutions différentes (1408 × 880 et 1696 × 1060) filment la même
/// émission sur deux tranches de temps qui se recouvrent de 10 % : chacun seul ne reconstruit
/// pas, l'union reconstruit (SHA-256 identique) ; états communs et doublons d'une autre source
/// dans le recouvrement, contribution marginale de chacun.
#[test]
fn two_sources_of_different_resolutions_rebuild_together_only() {
    let _g = heavy();
    let dir = temp_dir("m2");
    let (ca, sha, tag_a) = capture(dir.path(), "a", 200 * 1024, 11, (1408, 880), 1.047, 21);
    let (cb, _, tag_b) = capture(dir.path(), "b", 200 * 1024, 11, (1696, 1060), 1.2, 22);
    assert_eq!(tag_a, tag_b, "même émission");
    let n = frames(&ca).min(frames(&cb));
    let (a_end, b_start) = (n * 55 / 100, n * 45 / 100);
    assert_eq!(alone(&dir.path().join("sa"), &ca, 0, a_end), "INCOMPLETE");
    assert_eq!(alone(&dir.path().join("sb"), &cb, b_start, n), "INCOMPLETE");
    let s = FastSession::create(&dir.path().join("u"), CONFIG).unwrap();
    s.declare_source(
        1,
        r#"{"input_queue": 4096, "info": {"label": "seconde", "width": 1696, "height": 1060,
            "focal_length_mm": 7.0, "timestamp_base": "commune (synthétique)"}}"#,
    )
    .unwrap();
    let (mut ra, mut rb) = (Replay::open(&ca), Replay::open(&cb));
    let (wa, ha, wb, hb) = (ra.width, ra.height, rb.width, rb.height);
    assert_ne!((wa, ha), (wb, hb));
    for k in 0..n {
        let (rec, luma) = ra.next().unwrap();
        if k < a_end {
            assert_eq!(put(&s, 0, &rec, luma, wa, ha), FastSubmit::Accepted);
        }
        let (rec, luma) = rb.next().unwrap();
        if k >= b_start {
            assert_eq!(put(&s, 1, &rec, luma, wb, hb), FastSubmit::Accepted);
        }
    }
    let v = wait_processed(&s, Duration::from_secs(600));
    check_totals(&v);
    let fin = s.finalize().unwrap();
    assert_eq!(fin.status, "PASS", "{}", fin.reason);
    assert_eq!(fin.final_file.as_ref().unwrap().sha256, sha);
    assert_eq!(
        fin.final_file.as_ref().unwrap().sha256_reread.as_deref(),
        Some(sha.as_str())
    );
    let v = &fin.snapshot;
    check_totals(v);
    assert_eq!(v.sources.len(), 2);
    assert_eq!(v.sources[1].frames.last_width, Some(wb as u32));
    assert_eq!(v.sources[0].frames.last_width, Some(wa as u32));
    assert_eq!(
        v.sources[1].info.as_ref().unwrap().focal_length_mm,
        Some(7.0)
    );
    let (s0, s1) = (source(v, 0), source(v, 1));
    assert!(s0.symbols_new > 0 && s1.symbols_new > 0, "{s0:?}\n{s1:?}");
    assert!(v.fusion.states_common > 0, "{:?}", v.fusion);
    assert!(
        s0.symbols_dup_other + s1.symbols_dup_other > 0,
        "{s0:?}
{s1:?}
{:?}",
        v.fusion.overlap_symbols
    );
    assert!(v.fusion.overlap_symbols[0][1] > 0);
    println!(
        "M2 : {} états distincts, {} communs ; source 0 : {} nouveaux / {} ; source 1 : {} \
         nouveaux / {}",
        v.fusion.states_distinct,
        v.fusion.states_common,
        s0.symbols_new,
        s0.symbols,
        s1.symbols_new,
        s1.symbols
    );
}

/// (M3) Trois capteurs de résolutions différentes : source 0 sur [0, 40 %), source 1 sur
/// [30 %, 70 %) mais ARRÊTÉE à 50 %, source 2 déclarée en cours de route et alimentée sur
/// [50 %, 100 %) ; les états arrivent dans le désordre entre sources (pipelines distincts).
/// L'union reconstruit, rien de la source arrêtée n'est perdu, ses images suivantes sont
/// refusées.
#[test]
fn three_sources_with_one_vanishing_rebuild_the_file() {
    let _g = heavy();
    let dir = temp_dir("m3");
    let (ca, sha, _) = capture(dir.path(), "a", 200 * 1024, 13, (1408, 880), 1.047, 31);
    let (cb, _, _) = capture(dir.path(), "b", 200 * 1024, 13, (1696, 1060), 1.2, 32);
    let (cc, _, _) = capture(dir.path(), "c", 200 * 1024, 13, (1536, 960), 1.1, 33);
    let n = frames(&ca).min(frames(&cb)).min(frames(&cc));
    let s = FastSession::create(
        &dir.path().join("u"),
        r#"{"accept": "first", "fingerprint": true, "input_queue": 4096, "degrade": false,
            "front_threads": 2, "ldpc_threads": 1, "max_pipeline_threads": 12}"#,
    )
    .unwrap();
    s.declare_source(
        1,
        r#"{"front_threads": 1, "ldpc_threads": 1, "input_queue": 4096}"#,
    )
    .unwrap();
    // Budget : 4 + 3 = 7 fils pris ; une source de 2 + 1 + 3 = 6 fils dépasserait 12.
    let e = s
        .declare_source(2, r#"{"front_threads": 2, "ldpc_threads": 3}"#)
        .unwrap_err();
    assert_eq!(e.code(), "INVALID_ARGUMENT", "{e}");
    let mut rs = [Replay::open(&ca), Replay::open(&cb), Replay::open(&cc)];
    let dims: Vec<(usize, usize)> = rs.iter().map(|r| (r.width, r.height)).collect();
    let ranges = [
        (0, n * 40 / 100),
        (n * 30 / 100, n * 50 / 100),
        (n * 50 / 100, n),
    ];
    for k in 0..n {
        if k == n * 45 / 100 {
            s.declare_source(
                2,
                r#"{"front_threads": 1, "ldpc_threads": 1, "input_queue": 4096,
                    "info": {"label": "tardive", "generation": 1}}"#,
            )
            .unwrap();
        }
        if k == n * 50 / 100 {
            s.stop_source(1).unwrap();
            s.stop_source(1).unwrap();
        }
        for (src, r) in rs.iter_mut().enumerate() {
            let (rec, luma) = r.next().unwrap();
            let (w, h) = dims[src];
            let (a, b) = ranges[src];
            if (a..b).contains(&k) {
                assert_eq!(put(&s, src as u32, &rec, luma, w, h), FastSubmit::Accepted);
            } else if src == 1 && k >= b {
                // Source arrêtée : refusée sans attente.
                assert_eq!(put(&s, 1, &rec, luma, w, h), FastSubmit::UnknownSource);
            }
        }
    }
    let fin = s.finalize().unwrap();
    assert_eq!(fin.status, "PASS", "{}", fin.reason);
    assert_eq!(fin.final_file.as_ref().unwrap().sha256, sha);
    let v = &fin.snapshot;
    check_totals(v);
    assert_eq!(v.sources.len(), 3);
    assert!(v.sources[1].stopped && !v.sources[1].running);
    assert!(v.sources[1].frames.refused_unknown_source > 0);
    assert_eq!(v.sources[2].threads_config, [1, 1, 1]);
    let s1 = source(v, 1);
    assert!(!s1.active && s1.ended == 1, "{s1:?}");
    assert!(s1.symbols_new > 0, "{s1:?}");
    for id in [0, 2] {
        assert!(source(v, id).symbols_new > 0);
    }
    for k in ["source_declared", "source_stopped", "source_ended"] {
        assert!(v.events.iter().any(|e| e.kind == k), "{k} : {:?}", v.events);
    }
    // Plus de soumission après la finalisation, ni à une source inconnue.
    let one = vec![0u8; 16];
    let f = FastFrame {
        luma: &one,
        width: 4,
        height: 4,
        row_stride: 4,
        pixel_stride: 1,
        timestamp_ns: None,
        frame_number: None,
        dropped_before: None,
    };
    assert_eq!(
        s.submit_source(5, &f, &ObservationMeta::default()),
        FastSubmit::UnknownSource
    );
}

/// (M4) Deux émissions différentes mêlées (une par source) : seule celle de `expect_sha256` est
/// retenue et reconstruite ; l'autre manifeste est écarté, aucun de ses symboles n'entre dans la
/// session retenue (comptés `symbols_other_emission`).
#[test]
fn two_mixed_emissions_are_refused_cleanly() {
    let _g = heavy();
    let dir = temp_dir("m4");
    let (cx, sha_x, tag_x) = capture(dir.path(), "x", 150 * 1024, 41, (1408, 880), 1.047, 41);
    let (cy, sha_y, tag_y) = capture(dir.path(), "y", 120 * 1024, 42, (1536, 960), 1.1, 42);
    assert_ne!(tag_x, tag_y);
    let s = FastSession::create(
        &dir.path().join("u"),
        &format!(
            r#"{{"accept": "first", "fingerprint": true, "input_queue": 4096, "degrade": false,
                "expect_sha256": "{sha_x}"}}"#
        ),
    )
    .unwrap();
    s.declare_source(1, r#"{"input_queue": 4096}"#).unwrap();
    let (mut rx_, mut ry) = (Replay::open(&cx), Replay::open(&cy));
    let (wx, hx, wy, hy) = (rx_.width, rx_.height, ry.width, ry.height);
    loop {
        let a = rx_.next().map(|(rec, l)| put(&s, 0, &rec, l, wx, hx));
        let b = ry.next().map(|(rec, l)| put(&s, 1, &rec, l, wy, hy));
        if a.is_none() && b.is_none() {
            break;
        }
    }
    let fin = s.finalize().unwrap();
    assert_eq!(fin.status, "PASS", "{}", fin.reason);
    assert_eq!(fin.final_file.as_ref().unwrap().sha256, sha_x);
    let v = &fin.snapshot;
    check_totals(v);
    assert!(
        v.foreign_manifests.iter().any(|m| m.file_sha256 == sha_y),
        "{:?}",
        v.foreign_manifests
    );
    let (s0, s1) = (source(v, 0), source(v, 1));
    assert_eq!(s0.symbols_other_emission, 0);
    assert!(s1.symbols_other_emission > 0, "{s1:?}");
    // I1 : l'autre émission n'est jamais une contribution ni un état de l'émission retenue.
    assert_eq!(s1.symbols_new, 0, "{s1:?}");
    assert_eq!(s1.symbols_stored, 0, "{s1:?}");
    assert_eq!((s1.states_exclusive, s1.states_shared), (0, 0), "{s1:?}");
    assert_eq!(s1.states_other_emission, v.sources[1].states.decoded);
    assert_eq!(v.fusion.emission_tag.as_deref(), Some(tag_x.as_str()));
    assert_eq!(v.fusion.states_distinct, s0.states_exclusive);
    assert!(v.fusion.states_other_emission > 0);
    assert_eq!(v.fusion.states_common, 0);
}

/// (M5) Pause et reprise à deux sources ; source 1 arrêtée PENDANT la pause (une seule fin
/// comptée, événements dans l'ordre), redéclarée après la reprise (pipeline neuf, cadence
/// repartie) ; puis pause avec TOUTES les sources arrêtées : `vq-rx` est quand même mis en pause
/// (instantané `PAUSED`). Le fichier est reconstruit, SHA-256 identique.
#[test]
fn pause_resume_stop_and_redeclare_with_several_sources() {
    let _g = heavy();
    let dir = temp_dir("m5");
    let (ca, sha, _) = capture(dir.path(), "a", 200 * 1024, 15, (1408, 880), 1.047, 51);
    let (cb, _, _) = capture(dir.path(), "b", 200 * 1024, 15, (1696, 1060), 1.2, 52);
    let n = frames(&ca).min(frames(&cb));
    let s = FastSession::create(&dir.path().join("u"), CONFIG).unwrap();
    s.declare_source(1, r#"{"input_queue": 4096}"#).unwrap();
    let (mut ra, mut rb) = (Replay::open(&ca), Replay::open(&cb));
    let (wa, ha, wb, hb) = (ra.width, ra.height, rb.width, rb.height);
    let mut feed = |s: &FastSession, k: usize, both: bool| {
        let (rec, luma) = ra.next().unwrap();
        assert_eq!(
            put(s, 0, &rec, luma, wa, ha),
            FastSubmit::Accepted,
            "image {k}"
        );
        let (rec, luma) = rb.next().unwrap();
        if both {
            assert_eq!(
                put(s, 1, &rec, luma, wb, hb),
                FastSubmit::Accepted,
                "image {k}"
            );
        }
    };
    for k in 0..n / 3 {
        feed(&s, k, true);
    }
    s.pause().unwrap();
    let v = s.snapshot().unwrap();
    assert!(v.paused && v.sources.iter().all(|x| !x.running));
    s.stop_source(1).unwrap();
    s.resume().unwrap();
    let v = wait_for(&s, Duration::from_secs(60), |v| {
        v.fusion
            .sources
            .iter()
            .any(|x| x.source.0 == 1 && x.ended >= 1)
    });
    assert!(v.sources[0].running && !v.sources[1].running && v.sources[1].stopped);
    assert_eq!(v.sources[0].segments, 2);
    for k in n / 3..2 * n / 3 {
        feed(&s, k, false);
    }
    s.declare_source(1, r#"{"input_queue": 4096, "info": {"generation": 2}}"#)
        .unwrap();
    for k in 2 * n / 3..n {
        feed(&s, k, true);
    }
    let v = wait_processed(&s, Duration::from_secs(600));
    check_totals(&v);
    let s1 = source(&v, 1);
    assert_eq!(s1.ended, 1, "{s1:?}");
    assert!(s1.active);
    assert_eq!(v.sources[1].segments, 2);
    assert_eq!(v.sources[1].declarations, 2);
    let kinds: Vec<&str> = v.events.iter().map(|e| e.kind.as_str()).collect();
    let stop = kinds.iter().position(|k| *k == "source_stopped").unwrap();
    let end = kinds.iter().position(|k| *k == "source_ended").unwrap();
    assert!(stop < end, "{kinds:?}");
    assert_eq!(kinds.iter().filter(|k| **k == "source_ended").count(), 1);
    // Toutes les sources arrêtées, puis pause : vq-rx est mis en pause malgré l'absence de canal.
    s.stop_source(0).unwrap();
    s.stop_source(1).unwrap();
    s.pause().unwrap();
    let v = wait_for(&s, Duration::from_secs(10), |v| v.state == "PAUSED");
    assert_eq!(v.state, "PAUSED", "{}", v.state);
    s.resume().unwrap();
    let fin = s.finalize().unwrap();
    assert_eq!(fin.status, "PASS", "{}", fin.reason);
    assert_eq!(fin.final_file.as_ref().unwrap().sha256, sha);
}
