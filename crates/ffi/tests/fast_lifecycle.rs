//! Lot L8, corrections après relecture : cycle de vie de la session rapide FF1 sur PC, avec la
//! caméra SYNTHÉTIQUE `fast-synth` (SIMULATION : chaîne logicielle seulement).
//!
//! (f) pause puis reprise au milieu d'un flux : aucun état démodulé avant la pause n'est jeté,
//!     le trou de compteur d'états dû à la pause n'est pas compté comme une perte du temps réel
//!     (`realtime_held` reste vrai, aucun « temps réel NON TENU » dans le motif), aucune perte de
//!     la caméra n'est déduite du saut de numéro d'image ;
//! (g) fichier publié puis devenu illisible avant `finalize` : statut FAIL (jamais PASS sans
//!     SHA-256 relu sur disque).

mod fast_common;

use std::time::Duration;

use fast_common::*;
use vq_ffi::session::fast::{FastSession, FastSubmit};

const STRICT: &str = r#"{"accept": "first", "fingerprint": true, "input_queue": 4096,
    "degrade": false}"#;

/// (f) Pause au milieu du jeu (sans attendre le traitement des images déjà soumises), images de
/// la « pause » non soumises (la caméra est relâchée), reprise, fin du jeu.
#[test]
fn pause_then_resume_drops_nothing_and_counts_no_lost_state() {
    let _g = heavy();
    let dir = temp_dir("f");
    let cap = dir.path().join("cap");
    let syn = synth(&small(&cap, 1, 512 * 1024, 11));
    let sha = syn.source_sha256.clone().unwrap();
    let store = dir.path().join("store");
    let s = FastSession::create(&store, STRICT).expect("création");
    let mut r = Replay::open(&cap);
    let (w, h) = (r.width, r.height);
    // Images soumises avant la pause, puis images de la pause (2 états en tenue 8) jamais
    // soumises : la caméra est relâchée.
    const BEFORE: usize = 48;
    const SKIPPED: usize = 16;
    let mut first = 0usize;
    while first < BEFORE {
        let (rec, luma) = r.next().expect("jeu trop court");
        assert_eq!(submit(&s, &rec, luma, w, h), FastSubmit::Accepted);
        first += 1;
    }
    // Pause immédiate : le segment se vide (images en file et états ouverts décodés), tout est
    // ingéré avant la mise en pause de vq-rx.
    s.pause().expect("pause");
    let v = wait_for(&s, Duration::from_secs(120), |v| v.state == "PAUSED");
    assert_eq!(v.state, "PAUSED", "{:?}", v.events);
    assert!(v.paused);
    assert!(!v.pipeline.running);
    assert_eq!(v.frames.processed, first as u64, "images jetées");
    assert_eq!(v.pipeline.counters.frames_processed, first as u64);
    assert_eq!(v.pipeline.counters.states_output, v.states.decoded);
    assert_eq!(v.blocks.decoded, v.ingest.state_blocks_decoded);
    let decoded_at_pause = v.states.decoded;
    assert!(decoded_at_pause > 0);
    // Pendant la pause : refus propre, pause idempotente.
    let mut skipped = 0usize;
    while skipped < SKIPPED {
        let (rec, luma) = r.next().expect("jeu trop court");
        if skipped == 0 {
            assert_eq!(submit(&s, &rec, luma, w, h), FastSubmit::Paused);
        }
        skipped += 1;
    }
    s.pause().expect("pause idempotente");
    s.resume().expect("reprise");
    let mut last = 0usize;
    while let Some((rec, luma)) = r.next() {
        assert_eq!(submit(&s, &rec, luma, w, h), FastSubmit::Accepted);
        last += 1;
    }
    assert!(last > 16, "{last} images après la reprise");
    let n = first + skipped + last;
    let fin = s.finalize().expect("finalisation");
    let snap = &fin.snapshot;
    let c = &snap.pipeline.counters;
    assert_eq!(snap.pipeline.segments, 2);
    assert_eq!(c.states_never_seen, 0, "{c:?}");
    assert_eq!(c.states_lost, 0, "{c:?}");
    assert!(snap.pipeline.realtime_held);
    assert!(!fin.reason.contains("NON TENU"), "{}", fin.reason);
    assert_eq!(snap.frames.camera_dropped, 0);
    assert_eq!(c.frames_processed, (first + last) as u64);
    assert_eq!(c.states_output, snap.states.decoded);
    assert!(snap.states.decoded > decoded_at_pause);
    assert!(snap.events.iter().all(|e| e.kind != "ingest_error"));
    // Les deux segments : 5 fils chacun, cumulés par nom.
    assert_eq!(
        snap.pipeline.threads.len(),
        5,
        "{:?}",
        snap.pipeline.threads
    );
    match fin.status.as_str() {
        "PASS" => assert_eq!(
            fin.final_file.as_ref().unwrap().sha256_reread.as_deref(),
            Some(sha.as_str())
        ),
        "INCOMPLETE" => {}
        other => panic!("statut {other} : {}", fin.reason),
    }
    println!(
        "[test f] {} images, {} sautées pendant la pause, {} états, statut {} ({})",
        n, skipped, snap.states.decoded, fin.status, fin.reason
    );
}

/// (g) Fichier publié automatiquement (auto_finalize), puis supprimé avant la finalisation : le
/// SHA-256 ne peut pas être relu, le statut est FAIL et le motif le dit.
#[test]
fn finalize_never_passes_without_rereading_the_published_file() {
    let _g = heavy();
    let dir = temp_dir("g");
    let cap = dir.path().join("cap");
    let syn = synth(&small(&cap, 1, 64 * 1024, 13));
    let sha = syn.source_sha256.clone().unwrap();
    let store = dir.path().join("store");
    let s = FastSession::create(&store, STRICT).expect("création");
    let out = submit_all(&s, &cap);
    assert!(out.iter().all(|r| *r == FastSubmit::Accepted));
    let v = wait_for(&s, Duration::from_secs(300), |v| v.final_file.is_some());
    let f = v.final_file.clone().expect("fichier publié");
    assert_eq!(f.sha256, sha);
    std::fs::remove_file(&f.path).expect("suppression du fichier publié");
    let fin = s.finalize().expect("finalisation");
    assert_eq!(fin.status, "FAIL", "{}", fin.reason);
    assert!(fin.reason.contains("NON relu"), "{}", fin.reason);
    assert!(fin.final_file.as_ref().unwrap().sha256_reread.is_none());
}
