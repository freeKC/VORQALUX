//! Mesure des allocations mémoire faites par `NativeSession::process_frame` sur le thread
//! appelant (thread caméra), en régime établi, avec un allocateur global compteur.
//!
//! Seules les allocations du thread qui appelle `process_frame` sont comptées (indicateur
//! local au thread) ; le thread de réception et les threads de décodage, qui ont le droit
//! d'allouer, sont exclus. Démodulation séquentielle (`demod_threads = 0`) : tout le travail de
//! l'image se fait sur le thread compté.

// Allocateur de mesure : seule dérogation à `unsafe_code` hors du module JNI, limitée à ce
// binaire de test.
#![allow(unsafe_code)]

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};

use common::*;
use vq_ffi::session::NativeSession;
use vq_phy::demod::{DemodConfig, Demodulator};

struct Counting;

static ALLOCS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
}

fn note(size: usize) {
    // `try_with` : jamais de panique pendant la destruction des variables locales au thread.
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

#[test]
fn camera_thread_allocations_per_frame_are_measured() {
    let dir = temp_dir("alloc");
    let file = dir.path().join("a.bin");
    random_file(&file, 48 * 1024, 21);
    let s = NativeSession::create(&dir.path().join("store"), r#"{"demod_threads":0}"#).unwrap();
    let mut tx = TxFrames::ideal(&file, 1280, 720);
    // Images préparées hors mesure.
    let frames: Vec<_> = (0..60).map(|_| padded(&tx.next_frame(), 32)).collect();
    let (warm, measured) = frames.split_at(20);
    let n = measured.len() as u64;

    // 1. Démodulateur vq-phy seul, rapport réutilisé (référence).
    let mut demod = Demodulator::new(DemodConfig::default());
    let meta = |i: &vq_ffi::session::FrameInput, seq| i.to_meta(seq, usize::MAX).unwrap();
    let mut report = demod.decode_capture(&warm[0].0, &meta(&warm[0].1, 0));
    // Même séquence que la session (première image par `decode_capture`, puis les autres) :
    // la cadence de redétection complète du suivi est identique.
    for (k, (p, i)) in warm.iter().enumerate().skip(1) {
        demod.decode_capture_into(p, &meta(i, k as u64), &mut report);
    }
    let metas: Vec<_> = measured
        .iter()
        .enumerate()
        .map(|(k, (_, i))| meta(i, 20 + k as u64))
        .collect();
    let (_, d_allocs, d_bytes) = count(|| {
        for ((p, _), m) in measured.iter().zip(&metas) {
            demod.decode_capture_into(p, m, &mut report);
        }
    });

    // 2. Chemin complet de vq-ffi (validation, démodulation, lot, dépôt, télémétrie).
    for (p, i) in warm {
        assert!(feed(&s, p, i) >= 0);
    }
    std::thread::sleep(std::time::Duration::from_millis(200));
    let (packets, s_allocs, s_bytes) = count(|| {
        let mut packets = 0;
        for (p, i) in measured {
            let rc = s.process_frame(p, i);
            assert!(
                rc >= 0 || rc == vq_ffi::session::codes::E_BACKLOG_FULL,
                "code {rc}"
            );
            packets += rc.max(0);
        }
        packets
    });
    println!(
        "[mesure] {n} images 1280x720 en régime : vq_phy::Demodulator seul {d_allocs} allocations ({:.2}/image, {:.0} o/image) ; NativeSession::process_frame {s_allocs} allocations ({:.2}/image, {:.0} o/image), {packets} paquets",
        d_allocs as f64 / n as f64,
        d_bytes as f64 / n as f64,
        s_allocs as f64 / n as f64,
        s_bytes as f64 / n as f64,
    );
    assert!(packets > 0);
    // vq-ffi n'ajoute aucune allocation au démodulateur sur le thread caméra (tolérance : une
    // allocation paresseuse unique, p. ex. le contexte de la file au premier blocage).
    assert!(
        s_allocs <= d_allocs + 1,
        "vq-ffi alloue sur le thread caméra : {s_allocs} contre {d_allocs} pour le démodulateur seul"
    );
}
