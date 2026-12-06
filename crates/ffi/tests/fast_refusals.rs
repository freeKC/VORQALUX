//! Lot L8 : session rapide FF1 native, refus propres et non-blocage (TEST sur PC, images FF1
//! rendues par `Ff1Renderer` et filmées par une caméra identité : aucune caméra réelle).
//!
//! (c) refus : configuration invalide, magasin déjà ouvert (sessions P0 et rapides confondues),
//!     plan Y de mauvaise taille ou de mauvais pas, handle périmé ou d'une autre sorte, double
//!     finalisation, appels après finalisation et après destruction ;
//! (d) non-blocage : file d'entrée d'une image et un seul fil de front, images soumises sans
//!     attendre : chaque soumission rend la main en temps borné, la file pleine est absorbée par
//!     la règle (1) (images refusées ou retirées, comptées) et le temps passé à soumettre reste
//!     très inférieur au temps de traitement.

mod fast_common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use fast_common::{temp_dir, wait_processed};
use vq_fast::ff1::{Ff1Format, Ff1Geometry, Ff1Renderer};
use vq_ffi::registry;
use vq_ffi::session::fast::{FastFrame, FastSession, FastSubmit};
use vq_ffi::session::NativeSession;

fn frame(luma: &[u8], w: u32, h: u32, stride: u32, ps: u32) -> FastFrame<'_> {
    FastFrame {
        luma,
        width: w,
        height: h,
        row_stride: stride,
        pixel_stride: ps,
        timestamp_ns: None,
        frame_number: None,
        dropped_before: None,
    }
}

/// États FF1 rendus (écran 1280 × 800, M = 8, c = 2, code 1), charges pseudo-aléatoires (non
/// conformes au transport : les blocs décodés sont refusés par l'ingestion, ce qui est sans
/// effet sur le pipeline).
fn rendered(states: u32) -> (Vec<Vec<u8>>, usize, usize) {
    let f = Ff1Format {
        width: 1280,
        height: 800,
        module: 8,
        cell_px: 2,
        code: 1,
    };
    let geo = Arc::new(Ff1Geometry::new(f).unwrap());
    let mut tx = Ff1Renderer::new(Arc::clone(&geo), 0, *b"L8-REFUS").unwrap();
    let len = geo.payload_len();
    let mut seed = 0x1234_5678_9ABC_DEF0u64;
    let mut frames = Vec::new();
    for c in 0..states {
        let pl: Vec<Vec<u8>> = (0..geo.capacity.blocks)
            .map(|_| {
                (0..len)
                    .map(|_| {
                        seed = seed
                            .wrapping_mul(6_364_136_223_846_793_005)
                            .wrapping_add(1_442_695_040_888_963_407);
                        (seed >> 33) as u8
                    })
                    .collect()
            })
            .collect();
        let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
        frames.push(tx.render_state(1000 + c, &refs).unwrap().to_vec());
    }
    (frames, 1280, 800)
}

#[test]
fn bad_configs_busy_stores_bad_planes_and_stale_handles_are_refused_cleanly() {
    let dir = temp_dir("c");
    let store = dir.path().join("store");
    for bad in [
        r#"{"front_threads": 0}"#,
        r#"{"input_queue": 0}"#,
        r#"{"accept": "toujours"}"#,
        r#"{"pin_front": []}"#,
        r#"{"champ_inconnu": true}"#,
        "{",
    ] {
        let e = FastSession::create(&store, bad).err().expect(bad);
        assert_eq!(e.code(), "INVALID_ARGUMENT", "{bad}");
    }
    let s = FastSession::create(&store, "").unwrap();
    // Magasin déjà ouvert : par une autre session rapide comme par une session P0.
    assert_eq!(
        FastSession::create(&store, "").err().unwrap().code(),
        "STORE_IN_USE"
    );
    assert_eq!(
        NativeSession::create(&store, "").err().unwrap().code(),
        "STORE_IN_USE"
    );
    // Plans Y incohérents : refusés sans rien soumettre au pipeline.
    let buf = vec![0u8; 64 * 64];
    assert_eq!(
        s.submit(&frame(&buf, 1, 64, 64, 1)),
        FastSubmit::InvalidArgument
    );
    assert_eq!(
        s.submit(&frame(&buf, 64, 1, 64, 1)),
        FastSubmit::InvalidArgument
    );
    assert_eq!(
        s.submit(&frame(&buf, 64, 64, 63, 1)),
        FastSubmit::InvalidArgument
    );
    assert_eq!(
        s.submit(&frame(&buf, 32, 32, 32, 2)),
        FastSubmit::InvalidArgument
    );
    assert_eq!(
        s.submit(&frame(&buf, 20_000, 2, 20_000, 1)),
        FastSubmit::InvalidArgument
    );
    assert_eq!(
        s.submit(&frame(&buf, 64, 65, 64, 1)),
        FastSubmit::BufferTooSmall
    );
    assert_eq!(
        s.submit(&frame(&buf[..64 * 63 + 63], 64, 64, 64, 1)),
        FastSubmit::BufferTooSmall
    );
    // Le dernier rang n'a pas besoin du pas complet : (h − 1)·pas + largeur suffit.
    let padded = vec![0u8; 100 * 63 + 64];
    assert_eq!(
        s.submit(&frame(&padded, 64, 64, 100, 1)),
        FastSubmit::Accepted
    );
    let v = s.snapshot().unwrap();
    assert_eq!(v.frames.submitted, 8);
    assert_eq!(v.frames.refused_invalid, 5);
    assert_eq!(v.frames.refused_buffer_too_small, 2);
    assert_eq!(v.frames.accepted, 1);
    assert!(v.frames.last_error.is_some());
    assert_eq!(v.abi, vq_ffi::ABI_VERSION);
    assert_eq!(v.state, "SEARCHING");
    assert!(v.manifest.is_none() && v.progress.is_none());
    // Confirmation : identifiant mal formé, puis manifeste inconnu.
    assert_eq!(s.confirm("abc").unwrap_err().code(), "INVALID_ARGUMENT");
    assert_eq!(
        s.confirm(&"ab".repeat(32)).unwrap_err().code(),
        "UNKNOWN_MANIFEST"
    );
    // État de l'appareil : JSON invalide, statut hors bornes, puis correct.
    assert_eq!(
        s.set_device_state("{").unwrap_err().code(),
        "INVALID_ARGUMENT"
    );
    assert_eq!(
        s.set_device_state(r#"{"thermal_status": 9}"#)
            .unwrap_err()
            .code(),
        "INVALID_ARGUMENT"
    );
    assert_eq!(
        s.set_device_state(r#"{"inconnu": 1}"#).unwrap_err().code(),
        "INVALID_ARGUMENT"
    );
    s.set_device_state(r#"{"thermal_status": -1, "battery_current_ua": -420000}"#)
        .unwrap();
    let v = s.snapshot().unwrap();
    assert_eq!(v.device.state.thermal_status, None);
    assert_eq!(v.device.state.battery_current_ua, Some(-420_000));
    // Pause : image refusée et comptée, puis reprise.
    s.pause().unwrap();
    s.pause().unwrap();
    assert_eq!(
        s.submit(&frame(&padded, 64, 64, 100, 1)),
        FastSubmit::Paused
    );
    assert!(s.snapshot().unwrap().paused);
    s.resume().unwrap();
    assert!(!s.snapshot().unwrap().paused);
    // Finalisation d'une session sans fichier : arrêt propre, rien reçu.
    let fin = s.finalize().unwrap();
    assert_eq!(fin.status, "NOTHING_RECEIVED", "{}", fin.reason);
    assert!(fin.final_file.is_none());
    // Double finalisation, pause et reprise après finalisation : refusées, état intact.
    assert_eq!(s.finalize().unwrap_err().code(), "INVALID_STATE");
    assert_eq!(s.pause().unwrap_err().code(), "INVALID_STATE");
    assert_eq!(s.resume().unwrap_err().code(), "INVALID_STATE");
    assert_eq!(
        s.submit(&frame(&padded, 64, 64, 100, 1)),
        FastSubmit::Closed
    );
    assert!(s.snapshot().unwrap().finished);
    // Destruction : tout appel ultérieur échoue proprement, le magasin est libéré.
    s.close();
    s.close();
    assert_eq!(
        s.submit(&frame(&padded, 64, 64, 100, 1)),
        FastSubmit::Closed
    );
    assert_eq!(s.snapshot().unwrap_err().code(), "CLOSED");
    assert_eq!(s.finalize().unwrap_err().code(), "CLOSED");
    assert_eq!(s.confirm(&"ab".repeat(32)).unwrap_err().code(), "CLOSED");
    assert_eq!(
        s.start_trace(&dir.path().join("t.jsonl"))
            .unwrap_err()
            .code(),
        "CLOSED"
    );
    drop(s);
    let again = FastSession::create(&store, "").expect("magasin libéré");
    drop(again);
}

#[test]
fn registry_handles_are_typed_and_never_reused() {
    let dir = temp_dir("reg");
    let fast = registry::insert_fast(FastSession::create(&dir.path().join("f"), "").unwrap());
    let p0 = registry::insert(NativeSession::create(&dir.path().join("p"), "").unwrap());
    assert!(fast > 0 && p0 > 0 && fast != p0);
    assert!(registry::get_fast(fast).is_ok());
    assert!(registry::get(p0).is_ok());
    // Un handle de l'autre sorte est inconnu.
    assert_eq!(registry::get(fast).err().unwrap().code(), "INVALID_HANDLE");
    assert_eq!(
        registry::get_fast(p0).err().unwrap().code(),
        "INVALID_HANDLE"
    );
    assert!(
        !registry::destroy_fast(p0),
        "un handle P0 n'est pas détruit par nativeFastDestroy"
    );
    assert!(registry::get(p0).is_ok());
    // Handles inventés ou négatifs.
    for h in [0, -1, i64::MIN, i64::MAX] {
        assert_eq!(
            registry::get_fast(h).err().unwrap().code(),
            "INVALID_HANDLE"
        );
    }
    // Soumission en cours pendant une destruction : l'Arc garde la session, qui refuse.
    let held = registry::get_fast(fast).unwrap();
    assert!(registry::destroy_fast(fast));
    assert!(!registry::destroy_fast(fast));
    assert_eq!(
        registry::get_fast(fast).err().unwrap().code(),
        "INVALID_HANDLE"
    );
    let buf = vec![0u8; 16];
    assert_eq!(held.submit(&frame(&buf, 4, 4, 4, 1)), FastSubmit::Closed);
    drop(held);
    assert!(registry::destroy(p0));
    // Jamais réutilisés.
    let next = registry::insert_fast(FastSession::create(&dir.path().join("f"), "").unwrap());
    assert!(next > fast && next > p0);
    assert!(registry::destroy_fast(next));
}

/// (d) Non-blocage. Le temps de soumission inclut la copie du plan Y (1 Mo ici) et les verrous
/// courts ; la borne de 250 ms par appel est très large (ordre attendu : la milliseconde) pour
/// rester vraie sur une machine chargée ; le test discriminant est le rapport entre le temps
/// total passé à soumettre et le temps de front consommé par le pipeline.
#[test]
fn submit_returns_quickly_when_the_queues_are_full() {
    let (frames, w, h) = rendered(8);
    let dir = temp_dir("d");
    let s = FastSession::create(
        &dir.path().join("store"),
        r#"{"front_threads": 1, "ldpc_threads": 1, "input_queue": 1, "accept": "first"}"#,
    )
    .unwrap();
    let n = 120usize;
    let mut outcomes = Vec::with_capacity(n);
    let mut worst = Duration::ZERO;
    let mut total = Duration::ZERO;
    for k in 0..n {
        let f = FastFrame {
            luma: &frames[k % frames.len()],
            width: w as u32,
            height: h as u32,
            row_stride: w as u32,
            pixel_stride: 1,
            timestamp_ns: Some(k as i64 * 33_333_333),
            frame_number: Some(k as u64),
            dropped_before: None,
        };
        let t = Instant::now();
        let r = s.submit(&f);
        let d = t.elapsed();
        worst = worst.max(d);
        total += d;
        outcomes.push(r);
        // Caméra plus rapide que le pipeline (500 i/s contre un fil de front) : la file se
        // remplit, se vide d'une image de temps en temps, et la règle (1) choisit qui perdre.
        std::thread::sleep(Duration::from_millis(2));
    }
    let right_after = s.snapshot().unwrap();
    assert!(
        outcomes
            .iter()
            .all(|r| matches!(r, FastSubmit::Accepted | FastSubmit::RefusedQueueFull)),
        "{outcomes:?}"
    );
    assert!(
        worst < Duration::from_millis(250),
        "soumission la plus longue : {worst:?}"
    );
    assert!(
        right_after.frames.processed < n as u64,
        "le pipeline n'aurait pas dû suivre"
    );
    let v = wait_processed(&s, Duration::from_secs(300));
    let fin = s.finalize().unwrap();
    let c = &fin.snapshot.pipeline.counters;
    let f = &fin.snapshot.frames;
    assert_eq!(f.submitted, n as u64);
    assert_eq!(f.accepted + f.refused_queue_full, n as u64);
    assert_eq!(c.accepted, f.accepted);
    assert_eq!(c.refused_queue_full, f.refused_queue_full);
    assert!(
        c.refused_queue_full + c.evicted_predicted_covered > 0,
        "file pleine jamais atteinte : {c:?}"
    );
    assert_eq!(c.frames_processed + c.evicted_predicted_covered, c.accepted);
    assert!(c.lost_consecutive <= c.refused_queue_full + c.evicted_predicted_covered);
    let front = &fin.snapshot.pipeline.latency_ms.front;
    let front_ms = front.mean * front.n as f64;
    let submit_ms = total.as_secs_f64() * 1e3;
    assert!(
        submit_ms < 0.5 * front_ms,
        "soumission {submit_ms:.1} ms contre front {front_ms:.1} ms"
    );
    println!(
        "non-blocage : {n} soumissions en {submit_ms:.1} ms (pire {:.2} ms), front {front_ms:.1} ms \
         sur {} images ; refusées {}, retirées {}, pertes consécutives {} ; traitées juste après \
         la boucle : {} ; p95 de la soumission {:.2} ms",
        worst.as_secs_f64() * 1e3,
        c.frames_processed,
        c.refused_queue_full,
        c.evicted_predicted_covered,
        c.lost_consecutive,
        right_after.frames.processed,
        fin.snapshot.pipeline.latency_ms.submit.p95
    );
    drop(v);
}
