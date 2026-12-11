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
//!      redéclaration d'une source arrêtée ; pause avec toutes les sources arrêtées ;
//! (M6 à M8) veille : entrée après N images TRAITÉES sans bandeau, réveil à la première image
//!      analysée à bandeau, exemption (déclarée, implicite), ni caméra muette, ni redémarrage,
//!      ni pause ne mettent en veille, gels mesurés au front ; (M9) session détruite puis
//!      recréée aussitôt.
//! La contradiction injectée et la table bornée sont testées sans optique dans
//! `crates/rx/tests/multi_sources.rs`.

mod fast_common;

use std::path::Path;
use std::time::Duration;

use fast_common::*;
use vorqalux_cli::capture::FrameRecord;
use vq_ffi::session::fast::{FastFrame, FastSession, FastSnapshot, FastSubmit, FusionTiming};
use vq_rx::multi::ObservationMeta;

/// Réglages des tests : file large, dégradation coupée ; veille coupée (rejeu sans cadence : la
/// veille a ses tests, M6 à M8).
const CONFIG: &str = r#"{"accept": "first", "fingerprint": true, "input_queue": 4096,
    "degrade": false, "standby_after_frames": 0}"#;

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
/// dans le recouvrement, contribution marginale de chacun. Chronométrage du collecteur
/// (`FastSession::fusion_timing`, ACC-02) : autant d'appels que d'états ingérés.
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
    assert_eq!(s.fusion_timing().unwrap(), FusionTiming::default());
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
    // Chronométrage du collecteur (ACC-02) : un appel par état remis au collecteur (deux
    // sources), cumul au moins égal au plus long appel ; accesseur lisible après la finalisation.
    let ft = s.fusion_timing().unwrap();
    assert_eq!(ft.calls, v.states.decoded, "{ft:?}");
    assert_eq!(ft.calls, v.ingest.states, "{ft:?}");
    assert_eq!(
        ft.calls,
        v.fusion.sources.iter().map(|x| x.states).sum::<u64>(),
        "{ft:?}"
    );
    assert!(
        ft.calls > 0 && ft.total_ns > 0 && ft.total_ns >= ft.max_ns,
        "{ft:?}"
    );
    s.close();
    assert!(s.fusion_timing().is_err(), "illisible après la destruction");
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
            "front_threads": 2, "ldpc_threads": 1, "max_pipeline_threads": 12,
            "standby_after_frames": 0}"#,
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
                "expect_sha256": "{sha_x}", "standby_after_frames": 0}}"#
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

/// Image noire (aucun bandeau) de `w` × `h`.
fn black_frame(luma: &[u8], w: usize, h: usize) -> FastFrame<'_> {
    FastFrame {
        luma,
        width: w as u32,
        height: h as u32,
        row_stride: w as u32,
        pixel_stride: 1,
        timestamp_ns: None,
        frame_number: None,
        dropped_before: None,
    }
}

/// Au pas de la caméra : une image acceptée est traitée par le front de sa source (et ingérée)
/// avant la suivante, pour des décisions de veille reproductibles.
fn paced(s: &FastSession, src: u32, r: FastSubmit) -> FastSubmit {
    if r == FastSubmit::Accepted {
        let v = wait_for(s, Duration::from_secs(120), |v| {
            v.sources
                .iter()
                .find(|x| x.index == src)
                .is_some_and(|x| x.frames.processed >= x.frames.accepted)
        });
        let x = v.sources.iter().find(|x| x.index == src).unwrap();
        assert!(
            x.frames.processed >= x.frames.accepted,
            "source {src} : délai dépassé"
        );
    }
    r
}

fn view(v: &FastSnapshot, src: u32) -> &vq_ffi::session::fast::snapshot::SourceView {
    v.sources.iter().find(|x| x.index == src).unwrap()
}

/// Suite attendue d'une source qui entre en veille : `before` images analysées, puis une sur
/// `every` (la première de la veille comprise).
fn standby_pattern(k: usize, before: usize, every: usize) -> FastSubmit {
    if k < before || (k - before) % every == 0 {
        FastSubmit::Accepted
    } else {
        FastSubmit::SkippedStandby
    }
}

/// (M6) Veille d'une source sans bandeau, décidée sur des images TRAITÉES, et réveil. Deux
/// sources ; la source 0, première déclarée, est exempte implicitement. La source 1, au pas de
/// la caméra, voit le début de l'émission, puis un écran noir : après `standby_after_frames`
/// (20) images traitées sans bandeau, veille (une image sur 10 analysée) ; au retour de
/// l'émission, la PREMIÈRE image analysée qui porte un bandeau lève la veille (image suivante
/// acceptée, coût du réveil nul au pas) ; les états sautés pendant la veille sont rangés
/// « pendant une veille », la somme des trois catégories vaut le total. Une session à une source
/// garde la veille coupée.
#[test]
fn a_source_without_banner_goes_to_standby_and_wakes_up() {
    let _g = heavy();
    let dir = temp_dir("m6");
    let (ca, sha, _) = capture(dir.path(), "a", 200 * 1024, 17, (1408, 880), 1.047, 61);
    let (cb, _, _) = capture(dir.path(), "b", 200 * 1024, 17, (1536, 960), 1.1, 62);
    let n = frames(&ca).min(frames(&cb));
    let s = FastSession::create(
        &dir.path().join("u"),
        r#"{"accept": "first", "fingerprint": true, "input_queue": 4096, "degrade": false,
            "standby_after_frames": 20, "standby_every": 10}"#,
    )
    .unwrap();
    s.declare_source(1, r#"{"input_queue": 4096}"#).unwrap();
    let (mut ra, mut rb) = (Replay::open(&ca), Replay::open(&cb));
    let (wa, ha, wb, hb) = (ra.width, ra.height, rb.width, rb.height);
    let black = vec![0u8; wb * hb];
    let mut skipped = 0u64;
    for _ in 0..n / 3 {
        let (rec, luma) = rb.next().unwrap();
        let r = paced(&s, 1, put(&s, 1, &rec, luma, wb, hb));
        assert_eq!(r, FastSubmit::Accepted, "émission vue, aucune veille");
    }
    let v = s.snapshot().unwrap();
    let st = &view(&v, 1).standby;
    assert!(st.enabled && !st.exempt && !st.active, "{st:?}");
    let run0 = st.frames_without_banner as usize;
    assert!(run0 < 20, "{st:?}");
    let s0 = &view(&v, 0).standby;
    assert!(s0.exempt && s0.exempt_implicit, "{s0:?}");
    // Écran noir : 65 images au pas.
    for k in 0..65 {
        let r = paced(
            &s,
            1,
            s.submit_source(1, &black_frame(&black, wb, hb), &ObservationMeta::default()),
        );
        assert_eq!(r, standby_pattern(k, 20 - run0, 10), "image noire {k}");
        skipped += u64::from(r == FastSubmit::SkippedStandby);
    }
    let v = s.snapshot().unwrap();
    let st = &view(&v, 1).standby;
    assert!(st.active && st.entries == 1 && st.wakeups == 0, "{st:?}");
    // Retour de l'émission, au pas : la première image ANALYSÉE avec bandeau lève la veille.
    let mut awake_next = false;
    let mut woke_at = None;
    // Les images de l'émission pendant le noir ne sont pas montrées à la source 1.
    for _ in n / 3..2 * n / 3 {
        let _ = rb.next();
    }
    let mut k = 2 * n / 3;
    while let Some((rec, luma)) = rb.next() {
        let r = paced(&s, 1, put(&s, 1, &rec, luma, wb, hb));
        skipped += u64::from(r == FastSubmit::SkippedStandby);
        if awake_next {
            assert_eq!(r, FastSubmit::Accepted, "réveil immédiat");
            let v = s.snapshot().unwrap();
            let st = &view(&v, 1).standby;
            assert!(!st.active && st.wakeups == 1, "{st:?}");
            assert_eq!(st.wake_frames_skipped, 0, "au pas, aucun coût : {st:?}");
            woke_at = Some(k);
            awake_next = false;
        } else if woke_at.is_none() && r == FastSubmit::Accepted {
            let v = s.snapshot().unwrap();
            awake_next = view(&v, 1).standby.frames_without_banner == 0;
        }
        if woke_at.is_some() {
            assert_eq!(r, FastSubmit::Accepted);
        }
        k += 1;
    }
    assert!(woke_at.is_some(), "veille jamais levée");
    // Source 0 : toute l'émission, sans cadence.
    while let Some((rec, luma)) = ra.next() {
        assert_eq!(put(&s, 0, &rec, luma, wa, ha), FastSubmit::Accepted);
    }
    let v = wait_processed(&s, Duration::from_secs(600));
    let st = &view(&v, 1).standby;
    assert_eq!(
        (st.entries, st.wakeups, st.frames_skipped),
        (1, 1, skipped),
        "{st:?}"
    );
    assert!(!st.active, "{st:?}");
    assert_eq!(view(&v, 1).frames.skipped_standby, skipped);
    assert_eq!(view(&v, 0).frames.skipped_standby, 0);
    assert_eq!(v.frames.skipped_standby, skipped);
    assert!(view(&v, 1).aimed_s >= 1 && view(&v, 0).aimed_s >= 1);
    assert!(!view(&v, 1).types.is_empty());
    let t: u64 = view(&v, 1).types.iter().map(|t| t.blocks_decoded).sum();
    assert_eq!(t, view(&v, 1).blocks.decoded);
    assert!(view(&v, 0).latency_ms.front.n > 0 && view(&v, 0).latency_ms.finalize.n > 0);
    let fin = s.finalize().unwrap();
    assert_eq!(fin.status, "PASS", "{}", fin.reason);
    assert_eq!(fin.final_file.as_ref().unwrap().sha256, sha);
    assert!(fin
        .snapshot
        .throughput
        .aimed_s_union
        .is_some_and(|a| a >= 1));
    // Compteurs du pipeline relevés à l'arrêt (relevé final) : le trou du noir est « veille ».
    for c in [
        &view(&fin.snapshot, 1).pipeline.counters,
        &fin.snapshot.pipeline.counters,
    ] {
        assert_eq!(
            c.states_never_seen_no_banner
                + c.states_never_seen_standby
                + c.states_never_seen_between,
            c.states_never_seen
        );
    }
    let c = &view(&fin.snapshot, 1).pipeline.counters;
    assert!(c.states_never_seen_standby > 0, "{c:?}");
    eprintln!("M6 : source 1 {c:?}");
    // Une source seule : veille coupée par défaut (comportement inchangé).
    let one = FastSession::create(&dir.path().join("one"), CONFIG).unwrap();
    let one_default = FastSession::create(&dir.path().join("one_d"), "").unwrap();
    for _ in 0..80 {
        assert_eq!(
            one.submit(&black_frame(&black, wb, hb)),
            FastSubmit::Accepted
        );
        assert_ne!(
            paced(
                &one_default,
                0,
                one_default.submit(&black_frame(&black, wb, hb))
            ),
            FastSubmit::SkippedStandby
        );
    }
    let v = one_default.snapshot().unwrap();
    assert!(!v.sources[0].standby.enabled);
    assert_eq!(v.frames.skipped_standby, 0);
}

/// (M7) Exemption. Sans exemption déclarée, trois sources qui ne voient jamais de bandeau : la
/// première déclarée reste à plein régime, les deux autres entrent en veille après 10 images
/// TRAITÉES exactement ; arrêter la première rend la suivante exempte (sortie de veille, pas un
/// réveil) ; une exemption déclarée retire l'exemption implicite. Par la configuration
/// (`standby_exempt`), la source désignée est exempte et la source 0 ne l'est plus.
#[test]
fn exempt_sources_never_sleep_and_one_source_always_stays_awake() {
    let dir = temp_dir("m7");
    let (w, h) = (320usize, 240usize);
    let black = vec![0u8; w * h];
    let f = black_frame(&black, w, h);
    let m = ObservationMeta::default();
    let s = FastSession::create(
        &dir.path().join("u"),
        r#"{"input_queue": 64, "standby_after_frames": 10, "standby_every": 10}"#,
    )
    .unwrap();
    s.declare_source(1, "").unwrap();
    s.declare_source(2, "").unwrap();
    for k in 0..40 {
        assert_eq!(
            paced(&s, 0, s.submit_source(0, &f, &m)),
            FastSubmit::Accepted
        );
        for src in [1, 2] {
            let r = paced(&s, src, s.submit_source(src, &f, &m));
            assert_eq!(r, standby_pattern(k, 10, 10), "source {src}, image {k}");
        }
    }
    let v = s.snapshot().unwrap();
    let st0 = &view(&v, 0).standby;
    assert!(st0.exempt && st0.exempt_implicit && !st0.active, "{st0:?}");
    assert_eq!(st0.frames_without_banner, 40);
    for src in [1, 2] {
        let st = &view(&v, src).standby;
        assert!(!st.exempt && st.active && st.entries == 1, "{st:?}");
        assert_eq!(st.frames_skipped, 27);
    }
    // Source 0 arrêtée : la source 1 (déclarée ensuite) devient exempte, sort de veille.
    s.stop_source(0).unwrap();
    assert_eq!(
        paced(&s, 1, s.submit_source(1, &f, &m)),
        FastSubmit::Accepted
    );
    let v = s.snapshot().unwrap();
    let st = &view(&v, 1).standby;
    assert!(st.exempt && st.exempt_implicit && !st.active, "{st:?}");
    assert_eq!(
        st.wakeups, 0,
        "sortie par exemption, pas un réveil : {st:?}"
    );
    // Exemption déclarée de la source 2 : la source 1 perd l'exemption implicite.
    s.declare_source(2, r#"{"standby_exempt": true}"#).unwrap();
    for _ in 0..12 {
        assert_eq!(
            paced(&s, 2, s.submit_source(2, &f, &m)),
            FastSubmit::Accepted
        );
    }
    let r = paced(&s, 1, s.submit_source(1, &f, &m));
    assert_eq!(
        r,
        FastSubmit::Accepted,
        "première image d'une nouvelle veille"
    );
    assert_eq!(s.submit_source(1, &f, &m), FastSubmit::SkippedStandby);
    let v = s.snapshot().unwrap();
    let (a, b) = (&view(&v, 1).standby, &view(&v, 2).standby);
    assert!(!a.exempt && a.active && a.entries == 2, "{a:?}");
    assert!(b.exempt && !b.exempt_implicit && !b.active, "{b:?}");
    assert_eq!(v.config.as_ref().unwrap().standby_after_frames, 10);
    drop(s);
    // Configuration : source 1 exempte, la source 0 entre en veille.
    let s = FastSession::create(
        &dir.path().join("c"),
        r#"{"input_queue": 64, "standby_after_frames": 5, "standby_exempt": [1]}"#,
    )
    .unwrap();
    s.declare_source(1, "").unwrap();
    for k in 0..20 {
        assert_eq!(
            paced(&s, 0, s.submit_source(0, &f, &m)),
            standby_pattern(k, 5, 10),
            "source 0, image {k}"
        );
        assert_eq!(
            paced(&s, 1, s.submit_source(1, &f, &m)),
            FastSubmit::Accepted
        );
    }
    let v = s.snapshot().unwrap();
    assert!(!view(&v, 0).standby.exempt && view(&v, 0).standby.active);
    assert!(view(&v, 1).standby.exempt && !view(&v, 1).standby.exempt_implicit);
    assert_eq!(v.config.as_ref().unwrap().standby_exempt, vec![1]);
}

/// (M8) Ni une caméra muette, ni une caméra redémarrée, ni une pause de la session ne mettent en
/// veille une source qui voyait le bandeau (décision sur des images TRAITÉES, jamais à
/// l'horloge) ; et aucun de ces trous, ni des images évincées d'une file pleine, n'est compté
/// comme un gel (mesuré au front, travail en attente seulement).
#[test]
fn camera_gaps_and_pauses_neither_put_to_sleep_nor_count_as_stalls() {
    let _g = heavy();
    let dir = temp_dir("m8");
    let (cb, _, _) = capture(dir.path(), "b", 120 * 1024, 23, (1536, 960), 1.1, 81);
    let s = FastSession::create(
        &dir.path().join("u"),
        r#"{"accept": "first", "input_queue": 64, "degrade": false,
            "standby_after_frames": 5, "standby_every": 10}"#,
    )
    .unwrap();
    s.declare_source(1, r#"{"input_queue": 64}"#).unwrap();
    let mut rb = Replay::open(&cb);
    let (wb, hb) = (rb.width, rb.height);
    let mut go = |s: &FastSession, k: usize, generation: Option<u64>| {
        for _ in 0..k {
            let Some((rec, luma)) = rb.next() else { return };
            let f = FastFrame {
                luma,
                width: wb as u32,
                height: hb as u32,
                row_stride: wb as u32,
                pixel_stride: 1,
                timestamp_ns: rec.sensor_timestamp_ns,
                frame_number: None,
                dropped_before: None,
            };
            let m = ObservationMeta {
                generation,
                ..ObservationMeta::default()
            };
            assert_eq!(
                paced(s, 1, s.submit_source(1, &f, &m)),
                FastSubmit::Accepted
            );
        }
    };
    go(&s, 10, Some(1));
    // Caméra muette 2,5 s (bien plus que l'ancien délai de veille de 2 s).
    std::thread::sleep(Duration::from_millis(2_500));
    go(&s, 5, Some(1));
    // Caméra redémarrée (génération nouvelle) après 1,5 s.
    std::thread::sleep(Duration::from_millis(1_500));
    go(&s, 5, Some(2));
    // Pause de la session 1,5 s.
    s.pause().unwrap();
    std::thread::sleep(Duration::from_millis(1_500));
    s.resume().unwrap();
    go(&s, 5, Some(2));
    let v = s.snapshot().unwrap();
    let x = view(&v, 1);
    assert_eq!(x.frames.skipped_standby, 0);
    assert_eq!(x.standby.entries, 0, "{:?}", x.standby);
    assert_eq!(x.stalls.count, 0, "{:?}", x.stalls);
    drop(s);
    // File pleine (images évincées ou refusées), puis caméra muette : aucun gel.
    let (w, h) = (640usize, 480usize);
    let black = vec![0u8; w * h];
    let s = FastSession::create(
        &dir.path().join("q"),
        r#"{"input_queue": 2, "front_threads": 1, "standby_after_frames": 0}"#,
    )
    .unwrap();
    for _ in 0..3 {
        for _ in 0..60 {
            let _ = s.submit(&black_frame(&black, w, h));
        }
        std::thread::sleep(Duration::from_millis(1_500));
    }
    let v = wait_processed(&s, Duration::from_secs(60));
    let c = &v.pipeline.counters;
    assert!(
        c.evicted_predicted_covered + v.frames.refused_queue_full > 0,
        "file jamais pleine : {c:?}"
    );
    assert_eq!(v.sources[0].stalls.count, 0, "{:?}", v.sources[0].stalls);
    assert!(v.sources[0].stalls.open_ms.is_none());
    eprintln!(
        "M8 : évincées {}, refusées {}",
        c.evicted_predicted_covered, v.frames.refused_queue_full
    );
}

/// (M9) Session détruite puis recréée aussitôt dans le même processus, sur un autre magasin
/// (origine de mesure de l'application) : sûr (compteurs neufs, l'ancien magasin libéré, rien de
/// l'ancienne session dans la nouvelle) et rapide (durée de destruction affichée).
#[test]
fn a_session_can_be_destroyed_and_recreated_at_once() {
    let _g = heavy();
    let dir = temp_dir("m9");
    let (ca, sha, _) = capture(dir.path(), "a", 120 * 1024, 29, (1408, 880), 1.047, 91);
    let cfg = r#"{"accept": "first", "input_queue": 4096, "degrade": false,
        "standby_after_frames": 0}"#;
    // Session de visée : réglages par défaut (file de 3 images), au rythme de la caméra.
    let cfg_aim = r#"{"standby_after_frames": 0}"#;
    let mut times = Vec::new();
    let n = frames(&ca);
    for round in 0..4 {
        let full = round == 3;
        let a = FastSession::create(
            &dir.path().join(format!("a{round}")),
            if full { cfg } else { cfg_aim },
        )
        .unwrap();
        a.declare_source(1, "").unwrap();
        let mut r = Replay::open(&ca);
        let (w, h) = (r.width, r.height);
        // Moitié de l'émission ; dernier tour : sans cadence, file de 4096 images pleine (la
        // destruction vide les files : pire cas).
        for _ in 0..n / 2 {
            let (rec, luma) = r.next().unwrap();
            let x = put(&a, 1, &rec, luma, w, h);
            assert!(
                matches!(x, FastSubmit::Accepted | FastSubmit::RefusedQueueFull),
                "{x:?}"
            );
            if !full {
                std::thread::sleep(Duration::from_millis(33));
            }
        }
        let t = std::time::Instant::now();
        a.close();
        times.push(t.elapsed().as_secs_f64() * 1e3);
        drop(a);
        let b = FastSession::create(&dir.path().join(format!("b{round}")), cfg).unwrap();
        let v = b.snapshot().unwrap();
        assert_eq!(v.frames.accepted + v.frames.processed + v.states.decoded, 0);
        assert!(v.fusion.sources.iter().all(|s| s.symbols == 0));
        let mut r = Replay::open(&ca);
        while let Some((rec, luma)) = r.next() {
            assert_eq!(put(&b, 0, &rec, luma, w, h), FastSubmit::Accepted);
        }
        let fin = b.finalize().unwrap();
        assert_eq!(fin.status, "PASS", "{}", fin.reason);
        assert_eq!(fin.final_file.as_ref().unwrap().sha256, sha);
        drop(b);
        // L'ancien magasin est libéré : il se rouvre.
        let again = FastSession::create(&dir.path().join(format!("a{round}")), cfg_aim).unwrap();
        drop(again);
    }
    eprintln!("M9 : destruction (ms), trois sessions de visée puis file pleine : {times:?}");
}
