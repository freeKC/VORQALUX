//! Lot L8 : allocations mémoire faites par `FastSession::submit` sur le fil appelant (fil
//! caméra), avec un allocateur global compteur (TEST sur PC, images FF1 rendues et filmées par
//! une caméra identité).
//!
//! Seules les allocations du fil qui soumet sont comptées (indicateur local au fil) ; les fils
//! du pipeline et d'ingestion, qui ont le droit d'allouer, sont exclus.
//!
//! - Régime établi, file jamais pleine (cadence plus lente que le pipeline) : la MÊME séquence
//!   d'images est soumise une fois par `FastSession::submit` (vq-ffi + vq-fast) et une fois
//!   directement par `Ff1Realtime::submit` (vq-fast seul), avec le même nombre d'images
//!   acceptées avant la fenêtre de mesure : l'égalité EXACTE des deux comptes montre que
//!   `vq-ffi` n'ajoute aucune allocation. Celles de `vq-fast` (croissance par doublement du
//!   vecteur d'échantillons `RealtimeStats::copy_ms`, ≈ log₂ n réallocations sur n images) sont
//!   une dette consignée au rapport `research/reports/FF1_L8_android.md`.
//! - File pleine (soumission sans cadence) : le choix de la règle (1) de `vq-fast`
//!   (`choose_victim`) construit un petit vecteur par image refusée ; mesuré et publié, non
//!   exigé nul (même dette).

// Allocateur de mesure : dérogation à `unsafe_code` limitée à ce binaire de test (comme
// `tests/alloc_per_frame.rs`).
#![allow(unsafe_code)]

mod fast_common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use fast_common::temp_dir;
use vq_fast::ff1::{Ff1Format, Ff1Geometry, Ff1Realtime, Ff1Renderer, FramePlane, Submit};
use vq_ffi::session::fast::{FastConfig, FastFrame, FastSession, FastSubmit};

struct Counting;

static ALLOCS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
}

fn note(size: usize) {
    if COUNTING.try_with(|c| c.get()).unwrap_or(false) {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(size as u64, Ordering::Relaxed);
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note(layout.size());
        // SAFETY : délégation directe à l'allocateur système, même contrat.
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        note(layout.size());
        // SAFETY : idem.
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        note(new_size);
        // SAFETY : idem.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY : idem.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn count<R>(f: impl FnOnce() -> R) -> (R, u64, u64) {
    ALLOCS.store(0, Ordering::Relaxed);
    BYTES.store(0, Ordering::Relaxed);
    COUNTING.with(|c| c.set(true));
    let r = f();
    COUNTING.with(|c| c.set(false));
    (
        r,
        ALLOCS.load(Ordering::Relaxed),
        BYTES.load(Ordering::Relaxed),
    )
}

fn rendered(states: u32) -> Vec<Vec<u8>> {
    let f = Ff1Format {
        width: 1280,
        height: 800,
        module: 8,
        cell_px: 2,
        code: 1,
    };
    let geo = Arc::new(Ff1Geometry::new(f).unwrap());
    let mut tx = Ff1Renderer::new(Arc::clone(&geo), 0, *b"L8-ALLOC").unwrap();
    let len = geo.payload_len();
    (0..states)
        .map(|c| {
            let pl: Vec<Vec<u8>> = (0..geo.capacity.blocks)
                .map(|j| {
                    (0..len)
                        .map(|i| (i * 7 + j * 13 + c as usize) as u8)
                        .collect()
                })
                .collect();
            let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
            tx.render_state(2000 + c, &refs).unwrap().to_vec()
        })
        .collect()
}

/// Réglages communs (file d'entrée d'une image : file pleine facile à provoquer).
const CONFIG: &str = r#"{"input_queue": 1, "accept": "first"}"#;
/// Images acceptées avant la fenêtre de mesure (mêmes positions de réallocation des vecteurs
/// d'échantillons de vq-fast dans les deux mesures).
const ACCEPTED_BEFORE: usize = 40;
/// Images de la fenêtre de mesure (une toutes les 80 ms ; le front en traite une en ≈ 20 ms).
const WINDOW: usize = 30;
const PACE: Duration = Duration::from_millis(80);

/// Séquence commune : rafale (réserve de tampons du pipeline remplie), pause, images à cadence
/// lente jusqu'à [`ACCEPTED_BEFORE`] acceptées, puis fenêtre mesurée de [`WINDOW`] images.
/// `submit(image, rang)` rend vrai si l'image est acceptée. Rend (acceptées dans la fenêtre,
/// allocations, octets).
fn steady_window(
    frames: &[Vec<u8>],
    mut submit: impl FnMut(&[u8], u64) -> bool,
) -> (usize, u64, u64) {
    let mut k = 0u64;
    let mut accepted = 0usize;
    let mut next = |submit: &mut dyn FnMut(&[u8], u64) -> bool| {
        let f = &frames[(k % frames.len() as u64) as usize];
        let ok = submit(f, k);
        k += 1;
        ok
    };
    for _ in 0..10 {
        accepted += usize::from(next(&mut submit));
    }
    std::thread::sleep(Duration::from_millis(500));
    while accepted < ACCEPTED_BEFORE {
        accepted += usize::from(next(&mut submit));
        std::thread::sleep(PACE);
    }
    let mut out = Vec::with_capacity(WINDOW);
    let ((), allocs, bytes) = count(|| {
        for _ in 0..WINDOW {
            out.push(next(&mut submit));
            std::thread::sleep(PACE);
        }
    });
    (out.iter().filter(|x| **x).count(), allocs, bytes)
}

#[test]
fn camera_thread_allocations_of_the_fast_submit_are_measured() {
    let frames = rendered(6);
    let dir = temp_dir("alloc");
    // Référence : vq-fast seul, mêmes réglages de pipeline que la session.
    let cfg = FastConfig::parse(CONFIG).unwrap();
    let rt = Ff1Realtime::start(cfg.realtime()).unwrap();
    let (ref_ok, ref_allocs, ref_bytes) = steady_window(&frames, |f, k| {
        rt.submit(FramePlane {
            luma: f,
            width: 1280,
            height: 800,
            row_stride: 1280,
            index: k,
            ts: Some(k as i64 * 33_333_333),
            dropped_before: 0,
        }) == Submit::Accepted
    });
    drop(rt);
    // Session vq-ffi.
    let s = FastSession::create(&dir.path().join("store"), CONFIG).unwrap();
    let submit_ffi = |f: &[u8], k: u64| {
        s.submit(&FastFrame {
            luma: f,
            width: 1280,
            height: 800,
            row_stride: 1280,
            pixel_stride: 1,
            timestamp_ns: Some(k as i64 * 33_333_333),
            frame_number: Some(k),
            dropped_before: None,
        }) == FastSubmit::Accepted
    };
    let (ffi_ok, ffi_allocs, ffi_bytes) = steady_window(&frames, submit_ffi);
    // File pleine : 60 images sans cadence (choix de la règle (1) de vq-fast, mesuré).
    let mut k = 1_000u64;
    let mut out2 = Vec::with_capacity(60);
    let ((), full, full_bytes) = count(|| {
        for _ in 0..60 {
            let f = &frames[(k % frames.len() as u64) as usize];
            out2.push(s.submit(&FastFrame {
                luma: f,
                width: 1280,
                height: 800,
                row_stride: 1280,
                pixel_stride: 1,
                timestamp_ns: Some(k as i64 * 33_333_333),
                frame_number: Some(k),
                dropped_before: None,
            }));
            k += 1;
        }
    });
    let refused = out2
        .iter()
        .filter(|r| **r == FastSubmit::RefusedQueueFull)
        .count();
    println!(
        "[mesure] régime établi, {WINDOW} images après {ACCEPTED_BEFORE} acceptées : vq-fast \
         seul {ref_ok} acceptées, {ref_allocs} allocations ({ref_bytes} o) ; FastSession \
         {ffi_ok} acceptées, {ffi_allocs} allocations ({ffi_bytes} o) sur le fil appelant ; \
         file pleine : {refused}/60 refusées, {full} allocations ({full_bytes} o)"
    );
    assert_eq!(
        ref_ok, WINDOW,
        "la file de la référence n'aurait pas dû déborder"
    );
    assert_eq!(ffi_ok, WINDOW, "la file n'aurait pas dû déborder");
    // vq-ffi n'ajoute AUCUNE allocation à celles de vq-fast.
    assert_eq!(
        (ffi_allocs, ffi_bytes),
        (ref_allocs, ref_bytes),
        "allocations de vq-ffi sur le fil caméra"
    );
    // Et celles de vq-fast restent celles de la croissance de `copy_ms` (au plus 2 dans la
    // fenêtre ; 1 attendue : passage de 64 à 128 à la 65ᵉ image acceptée).
    assert!(ref_allocs <= 2, "{ref_allocs} allocations de vq-fast");
    drop(s);
}
