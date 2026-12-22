//! Lot L8a (ADR 0012 D6), TEST en format réduit (écran 1280 × 800, M = 8, caméra synthétique
//! dégradée, obturateur déroulant : chaque état est vu par deux images) :
//!
//! - suivi des marqueurs par région : positions identiques à la détection complète à chaque
//!   image, repli sur la détection complète (saut de la scène, marqueur masqué, image noire,
//!   retour), jamais de verrouillage maintenu à tort ; blocs décodés identiques avec et sans
//!   suivi ;
//! - recalage amorti : champ réutilisé selon la règle fixe, aucun bloc perdu ;
//! - pipeline temps réel : mêmes états et mêmes blocs que `Ff1Receiver` hors ligne (mêmes
//!   réglages), quel que soit le nombre de fils et sur plusieurs répétitions ; entrée jamais
//!   bloquante et dégradation comptée ; arrêt et destruction propres ;
//! - LDPC avec mémoire de lots gardée = LDPC hors ligne.

#[path = "common/ff1sim.rs"]
mod ff1sim;

use std::sync::Arc;
use std::time::{Duration, Instant};

use ff1sim::{capture, erase_marker, input, payloads, Camera};
use vq_fast::ff1::front::select_markers;
use vq_fast::ff1::{
    Ff1CodeSet, Ff1Format, Ff1Front, Ff1Geometry, Ff1Realtime, Ff1Receiver, Ff1ReceiverConfig,
    Ff1Renderer, FramePlane, LocateMode, MarkerTracker, RealtimeConfig, RealtimeEvent,
    StateDecoded, Submit, TrackingOptions,
};
use vq_fast::front::{FrameInput, FrontOptions, Locator, Sensor};
use vq_phy::detect::MarkerDetection;

const FORMAT: Ff1Format = Ff1Format {
    width: 1280,
    height: 800,
    module: 8,
    cell_px: 2,
    code: 1,
};

/// Flux d'images : par état, une image propre puis une image à cheval sur l'état suivant
/// (obturateur déroulant, bande de transition au milieu du capteur), 30 i/s.
struct Stream {
    cam: Camera,
    frames: Vec<Vec<u8>>,
    ts: Vec<i64>,
}

fn stream(states: u32, seed: u64) -> Stream {
    let geo = Arc::new(Ff1Geometry::new_in(FORMAT, Ff1CodeSet::Decided).unwrap());
    let mut tx = Ff1Renderer::new(Arc::clone(&geo), 0, *b"L8A-TEMP").unwrap();
    let cam = Camera::degraded(1280, 800, 1.1, seed);
    let start = 4_294_967_280u32;
    let mut imgs = Vec::new();
    for i in 0..=states {
        let c = start.wrapping_add(i);
        let pl = payloads(&geo, c, seed);
        let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
        imgs.push(tx.render_state(c, &refs).unwrap().to_vec());
    }
    let mid = cam.sh as f64 / 2.0;
    let mut frames = Vec::new();
    for i in 0..states as usize {
        frames.push(capture(&cam, &geo.layout, &imgs[i], None));
        frames.push(capture(
            &cam,
            &geo.layout,
            &imgs[i],
            Some((&imgs[i + 1], (mid - 20.0, mid + 20.0))),
        ));
    }
    let ts = (0..frames.len() as i64)
        .map(|k| 1_000_000 + k * 33_333_333)
        .collect();
    Stream { cam, frames, ts }
}

impl Stream {
    fn input(&self, k: usize) -> FrameInput<'_> {
        input(
            &self.frames[k],
            self.cam.sw,
            self.cam.sh,
            k as u64,
            Some(self.ts[k]),
        )
    }
}

/// Ce qui doit être identique entre deux décodages d'un état.
type Key = (u32, u32, usize, usize, u64, Vec<(usize, u32, Vec<u8>)>);

fn key(s: &StateDecoded) -> Key {
    (
        s.report.counter,
        s.report.epoch,
        s.report.decoded,
        s.report.reference_agreeing,
        s.report.iterations,
        s.blocks
            .iter()
            .map(|b| (b.index, b.iterations, b.payload.clone()))
            .collect(),
    )
}

fn offline(cfg: Ff1ReceiverConfig, s: &Stream) -> Vec<Key> {
    let mut rx = Ff1Receiver::new(cfg);
    let mut out = Vec::new();
    for k in 0..s.frames.len() {
        out.extend(rx.push_frame(&s.input(k)).states.iter().map(key));
    }
    out.extend(rx.flush().iter().map(key));
    out
}

fn realtime_cfg(f: usize, l: usize) -> RealtimeConfig {
    RealtimeConfig {
        front_threads: f,
        ldpc_threads: l,
        input_queue: 256,
        degrade: false,
        ..RealtimeConfig::default()
    }
}

fn run_pipeline(cfg: RealtimeConfig, s: &Stream) -> (Vec<Key>, vq_fast::ff1::RealtimeStats) {
    let mut rt = Ff1Realtime::start(cfg).unwrap();
    for k in 0..s.frames.len() {
        let r = rt.submit(FramePlane {
            luma: &s.frames[k],
            width: s.cam.sw,
            height: s.cam.sh,
            row_stride: s.cam.sw,
            index: k as u64,
            ts: Some(s.ts[k]),
            dropped_before: 0,
        });
        assert_eq!(r, Submit::Accepted);
    }
    let st = rt.finish();
    let mut out = Vec::new();
    let mut frames = Vec::new();
    while let Some(e) = rt.try_recv() {
        match e {
            RealtimeEvent::State(e) => out.push(key(&e.state)),
            RealtimeEvent::Frame(f) => frames.push(f.frame.index),
            RealtimeEvent::Abandoned(_) => {}
        }
    }
    // Bilans d'images rendus dans l'ordre des images, chacun une fois.
    assert_eq!(
        frames,
        (0..s.frames.len() as u64).collect::<Vec<_>>(),
        "bilans d'images hors d'ordre"
    );
    (out, st)
}

#[test]
fn tracking_gives_the_same_blocks_as_full_detection() {
    let s = stream(12, 3);
    let full = offline(Ff1ReceiverConfig::default(), &s);
    let mut cfg = Ff1ReceiverConfig::default();
    cfg.front.tracking = TrackingOptions::enabled();
    let tracked = offline(cfg, &s);
    assert!(full.len() >= 11, "{} états", full.len());
    // Le dernier état n'est vu que dans la moitié basse de la dernière image : rendement 1/2,
    // moitié des cellules effacées, il peut ne rien décoder.
    let n = full.len();
    assert!(
        full[..n - 1].iter().all(|k| k.2 > 0),
        "état sans bloc décodé"
    );
    assert_eq!(full, tracked);
    // Et le suivi a vraiment servi.
    let mut fe = Ff1Front::new(cfg.front);
    let tracked_frames = (0..s.frames.len())
        .filter(|&k| fe.process(&s.input(k)).locate_mode == LocateMode::Tracked)
        .count();
    assert!(
        tracked_frames + 2 >= s.frames.len(),
        "{tracked_frames} images suivies"
    );
}

fn same(a: &[Option<MarkerDetection>; 4], b: &[Option<MarkerDetection>; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| match (x, y) {
        (Some(x), Some(y)) => x.id == y.id && x.corners == y.corners,
        (None, None) => true,
        _ => false,
    })
}

#[test]
fn tracking_falls_back_and_never_keeps_a_false_lock() {
    // Écran au 0,8 sur un capteur large : place pour des sauts de plusieurs centaines de pixels.
    let mut cam = Camera::degraded(1280, 800, 0.8, 5);
    cam.sw = 1600;
    cam.sh = 1100;
    let geo = Ff1Geometry::new(FORMAT).unwrap();
    let geo_layout = &geo.layout;
    let mut tx =
        Ff1Renderer::new(Arc::new(Ff1Geometry::new(FORMAT).unwrap()), 0, *b"L8A-TEMP").unwrap();
    let c = 7u32;
    let pl = payloads(&geo, c, 1);
    let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
    let screen = tx.render_state(c, &refs).unwrap().to_vec();
    let moved = |dx: f64, dy: f64| {
        let mut cam = cam;
        cam.hm.m[0][2] += dx;
        cam.hm.m[1][2] += dy;
        capture(&cam, geo_layout, &screen, None)
    };
    let mut masked_screen = screen.clone();
    erase_marker(&mut masked_screen, geo_layout, 2);
    let masked = capture(&cam, geo_layout, &masked_screen, None);
    let black = vec![0u8; cam.sw * cam.sh];
    let normal = capture(&cam, geo_layout, &screen, None);
    let (drift, jump, far) = (moved(6.0, -4.0), moved(75.0, 50.0), moved(300.0, 200.0));
    // (image, modes admis, marqueurs attendus)
    let seq: Vec<(&[u8], &[LocateMode], usize)> = vec![
        (&normal, &[LocateMode::FullNotLocked], 4),
        (&normal, &[LocateMode::Tracked], 4),
        // Petit déplacement (dérive) : suivi.
        (&drift, &[LocateMode::Tracked], 4),
        // Saut de la scène au-delà de la marge : repli.
        (
            &jump,
            &[LocateMode::FullIncoherent, LocateMode::FullLost],
            4,
        ),
        (&jump, &[LocateMode::Tracked], 4),
        (&far, &[LocateMode::FullLost, LocateMode::FullIncoherent], 4),
        (
            &normal,
            &[LocateMode::FullLost, LocateMode::FullIncoherent],
            4,
        ),
        (&normal, &[LocateMode::Tracked], 4),
        // Marqueur masqué : repli, puis suivi des trois marqueurs restants.
        (&masked, &[LocateMode::FullLost], 3),
        (&masked, &[LocateMode::Tracked], 3),
        (&masked, &[LocateMode::Tracked], 3),
        // Image noire : repli, plus aucun verrouillage.
        (&black, &[LocateMode::FullLost], 0),
        (&black, &[LocateMode::FullNotLocked], 0),
        // Retour.
        (&normal, &[LocateMode::FullNotLocked], 4),
        (&normal, &[LocateMode::Tracked], 4),
    ];
    let mut tracker = MarkerTracker::new(TrackingOptions {
        control_every: 4,
        ..TrackingOptions::enabled()
    });
    let mut tl = Locator::default();
    let mut full = Locator::default();
    let mut controls = 0;
    for (k, (img, modes, n)) in seq.iter().enumerate() {
        let sensor = Sensor::new(img, cam.sw, cam.sh).unwrap();
        let (got, mode) = tracker.locate(&mut tl, &sensor);
        full.detect(&sensor);
        let want = select_markers(full.candidates());
        assert!(
            same(&got, &want),
            "image {k} : positions du suivi ≠ détection complète ({mode:?})"
        );
        assert_eq!(got.iter().flatten().count(), *n, "image {k}");
        if mode == LocateMode::FullControl {
            controls += 1;
            continue;
        }
        assert!(
            modes.contains(&mode),
            "image {k} : mode {mode:?}, attendu {modes:?}"
        );
    }
    let st = tracker.stats();
    assert!(st.full_lost + st.full_incoherent >= 4, "{st:?}");
    assert!(st.tracked_three >= 1, "{st:?}");
    assert_eq!(st.full_control, controls);
}

#[test]
fn amortised_registration_reuses_fields_by_the_fixed_rule() {
    let s = stream(10, 7);
    let mut opts = FrontOptions {
        tracking: TrackingOptions::enabled(),
        register_every: 4,
        ..FrontOptions::default()
    };
    let mut fe = Ff1Front::new(opts);
    let mut anchors = Vec::new();
    for k in 0..s.frames.len() {
        let out = fe.process(&s.input(k));
        if out.register_anchor {
            anchors.push(out.seq);
        }
        if let Some(a) = out.offsets_from {
            assert!(anchors.contains(&a), "image {k} : ancre {a} inconnue");
            assert!(a + 2 <= out.seq, "image {k} : ancre {a} trop récente");
            assert!(out.times.register_ms < 50.0);
        }
    }
    assert!(anchors.len() >= 4, "{anchors:?}");
    // Décodage complet sans perte avec N = 4, comme avec N = 1.
    let mut cfg = Ff1ReceiverConfig {
        front: opts,
        ..Ff1ReceiverConfig::default()
    };
    let n4 = offline(cfg, &s);
    opts.register_every = 1;
    cfg.front = opts;
    let n1 = offline(cfg, &s);
    assert_eq!(n4.len(), n1.len());
    let decoded = |v: &[Key]| -> usize { v.iter().map(|k| k.5.len()).sum() };
    assert_eq!(decoded(&n4), decoded(&n1), "blocs décodés N = 4 ≠ N = 1");
}

#[test]
fn pipeline_matches_the_offline_receiver_whatever_the_threads() {
    let s = stream(14, 11);
    let cfg = realtime_cfg(2, 2);
    let reference = offline(cfg.receiver, &s);
    assert!(reference.len() >= 13);
    for (f, l) in [(1, 1), (2, 2), (3, 2), (4, 3), (2, 1)] {
        for rep in 0..2 {
            let (got, st) = run_pipeline(realtime_cfg(f, l), &s);
            assert_eq!(got, reference, "F = {f}, L = {l}, répétition {rep}");
            assert_eq!(st.refused_queue_full, 0);
            assert_eq!(st.abandoned_degradation(), 0);
            assert_eq!(st.observations_skipped_covered, 0);
            assert_eq!(st.ldpc_capped_states, 0);
            assert_eq!(st.frames_processed, s.frames.len() as u64);
            assert_eq!(st.states_output as usize, reference.len());
            assert!(!st.worker_panicked);
            assert_eq!(st.threads.len(), f + 1 + l, "{:?}", st.threads);
        }
    }
}

#[test]
fn pipeline_input_never_blocks_and_degradation_is_counted() {
    let s = stream(10, 13);
    let cfg = RealtimeConfig {
        front_threads: 1,
        ldpc_threads: 1,
        input_queue: 1,
        calib_queue: 1,
        ldpc_queue: 1,
        ..RealtimeConfig::default()
    };
    let mut rt = Ff1Realtime::start(cfg).unwrap();
    let mut slowest = Duration::ZERO;
    let mut refused = 0u64;
    // Trois passages du flux sans aucune attente : le front ne peut pas suivre.
    for k in 0..3 * s.frames.len() {
        let f = k % s.frames.len();
        let t = Instant::now();
        let r = rt.submit(FramePlane {
            luma: &s.frames[f],
            width: s.cam.sw,
            height: s.cam.sh,
            row_stride: s.cam.sw,
            index: k as u64,
            ts: Some(1_000_000 + k as i64 * 33_333_333),
            dropped_before: 0,
        });
        slowest = slowest.max(t.elapsed());
        refused += u64::from(r == Submit::RefusedQueueFull);
    }
    let st = rt.finish();
    assert!(
        refused > 0,
        "aucune image refusée : le test ne charge pas le pipeline"
    );
    assert_eq!(st.refused_queue_full, refused);
    assert_eq!(st.submitted, st.accepted + st.refused_queue_full);
    assert_eq!(
        st.frames_processed + st.evicted_predicted_covered,
        st.accepted
    );
    // Une soumission = une copie de 1,6 Mo au plus, jamais une attente du traitement (un
    // traitement d'image prend plusieurs dizaines de ms ici).
    assert!(
        slowest < Duration::from_millis(500),
        "soumission lente : {slowest:?}"
    );
    let mut states = 0u64;
    let mut abandoned = 0u64;
    while let Some(e) = rt.try_recv() {
        match e {
            RealtimeEvent::State(_) => states += 1,
            RealtimeEvent::Abandoned(_) => abandoned += 1,
            RealtimeEvent::Frame(_) => {}
        }
    }
    assert_eq!(states, st.states_output);
    assert_eq!(abandoned, st.abandoned_degradation());
    assert_eq!(st.states_lost(), abandoned + st.states_never_seen);
    assert_eq!(
        st.states_output + st.abandoned_degradation() + st.states_undecodable,
        st.states_closed
    );
    assert!(!st.worker_panicked);
}

/// Règle (1) informée par la règle (2) : tant que les images arrivent moins de deux fois plus
/// vite que le front ne les traite, la file pleine ne jette jamais deux images consécutives et
/// AUCUN état n'est perdu (ni abandonné, ni jamais vu) : chaque rangée d'un état est vue par deux
/// images consécutives (flux à deux images par état). Les images arrivent PAR RAFALES de quatre
/// (un front qui cale un moment) : refuser la plus récente perdrait alors des images
/// consécutives. Les files d'étalonnage et LDPC sont larges : seul le front est surchargé. Le
/// dernier état, vu seulement dans le bas de la dernière image, n'est pas exigé (une perte en
/// bout de flux n'est pas un trou).
#[test]
fn overload_below_twice_the_front_capacity_loses_no_state() {
    let s = stream(16, 29);
    let cfg = RealtimeConfig {
        front_threads: 1,
        ldpc_threads: 1,
        input_queue: 3,
        calib_queue: 64,
        ldpc_queue: 64,
        ..RealtimeConfig::default()
    };
    let reference: Vec<u32> = offline(cfg.receiver, &s).iter().map(|k| k.0).collect();
    let mut rt = Ff1Realtime::start(cfg).unwrap();
    for k in 0..s.frames.len() {
        let _ = rt.submit(FramePlane {
            luma: &s.frames[k],
            width: s.cam.sw,
            height: s.cam.sh,
            row_stride: s.cam.sw,
            index: k as u64,
            ts: Some(s.ts[k]),
            dropped_before: 0,
        });
        // Rafales de quatre images, puis attente : deux images soumises au plus par image
        // traitée, débit d'entrée moyen ≤ 2 × capacité du front.
        if (k + 1) % 4 != 0 {
            continue;
        }
        let target = (k as u64).div_ceil(2);
        let t = Instant::now();
        while rt.stats().frames_processed < target && t.elapsed() < Duration::from_secs(120) {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    let st = rt.finish();
    let mut got = Vec::new();
    while let Some(e) = rt.try_recv() {
        if let RealtimeEvent::State(e) = e {
            got.push(e.state.report.counter);
        }
    }
    assert!(
        st.frames_dropped_queue_full() > 0,
        "aucune image jetée : le test ne surcharge pas le front ({st:?})"
    );
    assert_eq!(st.lost_consecutive, 0, "{st:?}");
    assert_eq!(st.states_never_seen, 0, "{st:?}");
    assert_eq!(st.abandoned_degradation(), 0, "{st:?}");
    let n = reference.len() - 1;
    assert_eq!(
        got.get(..n),
        Some(&reference[..n]),
        "états rendus ≠ états du récepteur hors ligne"
    );
    assert!(!st.worker_panicked);
}

/// Un état dont toutes les images sont jetées est compté « jamais vu ».
#[test]
fn a_state_whose_frames_are_all_lost_is_counted_never_seen() {
    let s = stream(8, 31);
    let mut rt = Ff1Realtime::start(realtime_cfg(1, 1)).unwrap();
    // Les deux images de l'état 4 (images 8 et 9) et la moitié basse de l'image 7 manquent : on
    // ne soumet ni 7, ni 8, ni 9 (déclarées perdues par la caméra).
    for k in (0..s.frames.len()).filter(|k| !(7..=9).contains(k)) {
        let r = rt.submit(FramePlane {
            luma: &s.frames[k],
            width: s.cam.sw,
            height: s.cam.sh,
            row_stride: s.cam.sw,
            index: k as u64,
            ts: Some(s.ts[k]),
            dropped_before: if k == 10 { 3 } else { 0 },
        });
        assert_eq!(r, Submit::Accepted);
    }
    let st = rt.finish();
    assert_eq!(st.states_never_seen, 1, "{st:?}");
    assert_eq!(st.states_lost(), 1);
}

#[test]
fn pipeline_stops_cleanly() {
    // Destruction sans arrêt explicite, sans aucune image.
    drop(Ff1Realtime::start(RealtimeConfig::default()).unwrap());
    // Arrêt explicite deux fois, puis soumission refusée.
    let s = stream(2, 17);
    let mut rt = Ff1Realtime::start(RealtimeConfig::default()).unwrap();
    for k in 0..s.frames.len() {
        let _ = rt.submit(FramePlane {
            luma: &s.frames[k],
            width: s.cam.sw,
            height: s.cam.sh,
            row_stride: s.cam.sw,
            index: k as u64,
            ts: Some(s.ts[k]),
            dropped_before: 0,
        });
    }
    let a = rt.finish();
    let b = rt.finish();
    assert_eq!(a.frames_processed, b.frames_processed);
    assert_eq!(a.threads.len(), 5);
    let r = rt.submit(FramePlane {
        luma: &s.frames[0],
        width: s.cam.sw,
        height: s.cam.sh,
        row_stride: s.cam.sw,
        index: 99,
        ts: None,
        dropped_before: 0,
    });
    assert_eq!(r, Submit::RefusedStopped);
    // Plan incohérent : refusé, compté.
    let mut rt = Ff1Realtime::start(RealtimeConfig::default()).unwrap();
    let r = rt.submit(FramePlane {
        luma: &s.frames[0][..100],
        width: s.cam.sw,
        height: s.cam.sh,
        row_stride: s.cam.sw,
        index: 0,
        ts: None,
        dropped_before: 0,
    });
    assert_eq!(r, Submit::RefusedInvalid);
    assert_eq!(rt.finish().refused_invalid, 1);
    // Réglages invalides refusés.
    assert!(Ff1Realtime::start(RealtimeConfig {
        front_threads: 0,
        ..RealtimeConfig::default()
    })
    .is_err());
}

#[test]
fn row_stride_is_honoured() {
    let s = stream(3, 19);
    let cfg = realtime_cfg(2, 2);
    let reference = offline(cfg.receiver, &s);
    let stride = s.cam.sw + 64;
    let mut rt = Ff1Realtime::start(cfg).unwrap();
    for k in 0..s.frames.len() {
        let mut padded = vec![0xAAu8; stride * s.cam.sh];
        for y in 0..s.cam.sh {
            padded[y * stride..y * stride + s.cam.sw]
                .copy_from_slice(&s.frames[k][y * s.cam.sw..(y + 1) * s.cam.sw]);
        }
        assert_eq!(
            rt.submit(FramePlane {
                luma: &padded,
                width: s.cam.sw,
                height: s.cam.sh,
                row_stride: stride,
                index: k as u64,
                ts: Some(s.ts[k]),
                dropped_before: 0,
            }),
            Submit::Accepted
        );
    }
    rt.finish();
    let mut got = Vec::new();
    while let Some(e) = rt.try_recv() {
        if let RealtimeEvent::State(e) = e {
            got.push(key(&e.state));
        }
    }
    assert_eq!(got, reference);
}

/// ABI C 3.1 (luminance de YUYV) : `submit_strided` avec un pas de pixel 2 rend les mêmes états
/// que le plan compact, quels que soient les octets intercalés ; ses bornes (pas de ligne et
/// tampon comptés en pixels de deux octets, pas de pixel nul) sont des refus comptés, jamais une
/// panique, pour un appelant direct du pipeline.
#[test]
fn pixel_stride_two_is_honoured_and_bounded() {
    let s = stream(3, 23);
    let cfg = realtime_cfg(2, 2);
    let reference = offline(cfg.receiver, &s);
    let (w, h) = (s.cam.sw, s.cam.sh);
    let stride = 2 * w + 6;
    let interleave = |y8: &[u8]| {
        let mut out = vec![0x55u8; (h - 1) * stride + 2 * w];
        for y in 0..h {
            for x in 0..w {
                out[y * stride + 2 * x] = y8[y * w + x];
                out[y * stride + 2 * x + 1] = (x * 7 + y) as u8;
            }
        }
        out
    };
    let mut rt = Ff1Realtime::start(cfg).unwrap();
    for k in 0..s.frames.len() {
        let image = interleave(&s.frames[k]);
        assert_eq!(
            rt.submit_strided(
                FramePlane {
                    luma: &image,
                    width: w,
                    height: h,
                    row_stride: stride,
                    index: k as u64,
                    ts: Some(s.ts[k]),
                    dropped_before: 0,
                },
                2
            ),
            Submit::Accepted
        );
    }
    let st = rt.finish();
    let mut got = Vec::new();
    while let Some(e) = rt.try_recv() {
        if let RealtimeEvent::State(e) = e {
            got.push(key(&e.state));
        }
    }
    assert!(!reference.is_empty());
    assert_eq!(got, reference);
    assert_eq!(st.refused_invalid, 0);
    // Bornes : tampon court d'un octet, pas de ligne sous 2 × largeur, pas de pixel nul.
    let image: &'static [u8] = interleave(&s.frames[0]).leak();
    let mut rt = Ff1Realtime::start(RealtimeConfig::default()).unwrap();
    let plane = |luma: &'static [u8], row_stride| FramePlane {
        luma,
        width: w,
        height: h,
        row_stride,
        index: 0,
        ts: None,
        dropped_before: 0,
    };
    let short = &image[..image.len() - 1];
    assert_eq!(
        rt.submit_strided(plane(short, stride), 2),
        Submit::RefusedInvalid
    );
    let tight: &'static [u8] = vec![0u8; (h - 1) * (2 * w - 1) + 2 * w].leak();
    assert_eq!(
        rt.submit_strided(plane(tight, 2 * w - 1), 2),
        Submit::RefusedInvalid
    );
    assert_eq!(
        rt.submit_strided(plane(image, stride), 0),
        Submit::RefusedInvalid
    );
    assert_eq!(rt.submit_strided(plane(image, stride), 2), Submit::Accepted);
    let st = rt.finish();
    assert_eq!(st.refused_invalid, 3);
    assert_eq!(st.accepted, 1);
}

#[test]
fn ldpc_worker_matches_offline_and_honours_the_iteration_cap() {
    use vq_fast::ff1::{DecodeJob, Ff1Assembly, Ff1DecodeStage, LdpcWorker};
    let s = stream(4, 23);
    let cfg = Ff1ReceiverConfig::default();
    let mut front = Ff1Front::with_codes(cfg.front, cfg.codes);
    let mut assembly = Ff1Assembly::new(cfg);
    let mut stage = Ff1DecodeStage::new(cfg.pilot, cfg.combine);
    let mut worker = LdpcWorker::new();
    let mut jobs: Vec<DecodeJob> = Vec::new();
    for k in 0..s.frames.len() {
        let mut out = front.process(&s.input(k));
        jobs.extend(assembly.push_frame(&mut out, Some(s.ts[k])).jobs);
    }
    jobs.extend(assembly.flush());
    let mut states = 0;
    for job in &jobs {
        let Some(p) = stage.prepare(job) else {
            continue;
        };
        states += 1;
        let offline = p.clone().finish();
        let kept = p.clone().finish_with(&mut worker, None);
        assert_eq!(key(&offline), key(&kept), "mémoire gardée ≠ hors ligne");
        let capped = p.finish_with(&mut worker, Some(1));
        assert!(capped.report.iterations_max <= 1, "{:?}", capped.report);
        assert!(capped.blocks.len() <= offline.blocks.len());
        for b in &capped.blocks {
            assert!(offline
                .blocks
                .iter()
                .any(|o| o.index == b.index && o.payload == b.payload));
        }
    }
    assert!(states >= 4);
}

/// Sonde de cœur fictive (indépendante de la machine) : rend toujours 42.
fn fake_cpu() -> Option<usize> {
    Some(42)
}

#[test]
fn frame_events_carry_the_front_thread_and_the_core_probe() {
    let s = stream(6, 11);
    for (probe, front) in [(Some(fake_cpu as fn() -> Option<usize>), 2usize), (None, 3)] {
        let mut cfg = realtime_cfg(front, 1);
        cfg.cpu_probe = probe;
        let mut rt = Ff1Realtime::start(cfg).unwrap();
        for k in 0..s.frames.len() {
            rt.submit(FramePlane {
                luma: &s.frames[k],
                width: s.cam.sw,
                height: s.cam.sh,
                row_stride: s.cam.sw,
                index: k as u64,
                ts: Some(s.ts[k]),
                dropped_before: 0,
            });
        }
        rt.finish();
        let mut demodulated = 0;
        while let Some(e) = rt.try_recv() {
            if let RealtimeEvent::Frame(f) = e {
                assert!(f.front_thread < front, "fil {}", f.front_thread);
                assert!(f.analysis_ms >= 0.0 && f.demod_ms >= 0.0);
                assert!(f.analysis_ms + f.demod_ms <= f.front_ms + 1e-6);
                let expect = probe.map(|_| 42);
                assert_eq!((f.cpu_start, f.cpu_end), (expect, expect));
                // (Les observations elles-mêmes sont passées à l'assemblage, pas à l'événement.)
                if f.demod_observations > 0 {
                    demodulated += 1;
                    assert!(f.demod_observations <= f.frame.seen.len());
                }
            }
        }
        assert!(
            demodulated + 2 >= s.frames.len(),
            "{demodulated} images démodulées"
        );
    }
}
