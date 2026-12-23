//! ABI 2.5 : progression exacte de la collecte dans l'objet `progress` des instantanés P0 et FF1
//! (`symbols_needed` = K par chunk, moins le bourrage connu du dernier ; `symbols_useful` = Σ
//! min(symboles complets du chunk, besoin du chunk), reprise comprise ; ADR 0022, règle 10). Images de SIMULATION (émetteur P0 réel et canal vq-sim ; caméra
//! synthétique `fast-synth` pour FF1) : on valide la chaîne logicielle, pas le canal optique.

mod common;
mod fast_common;

use std::time::Duration;

use vq_ffi::session::fast::{FastSession, FastSnapshot, FastSubmit};
use vq_ffi::session::NativeSession;

/// Version annoncée : mineure 5 au moins (6 depuis `nativeClassifyDelivered`, ADR 0019).
#[test]
fn version_announces_minor_5() {
    const { assert!(vq_ffi::ABI_MINOR >= 5) };
    let v: serde_json::Value =
        serde_json::from_str(&vq_ffi::session::version_json()).expect("JSON");
    assert_eq!(v["abi"], 2);
    assert_eq!(v["abi_minor"], vq_ffi::ABI_MINOR);
}

/// P0, fichier d'un chunk de 48 Kio (192 symboles à réunir, le reste est du bourrage connu) : pendant la collecte, les octets vérifiés restent à
/// 0 tandis que `symbols_useful` monte ; à la fin, `symbols_useful == symbols_needed`.
#[test]
fn p0_snapshot_reports_exact_symbol_counts() {
    use common::*;
    const SMALL: u64 = 48 * 1024;
    const NEEDED: u64 = 192;
    let dir = temp_dir("progress-p0");
    let file = dir.path().join("source.bin");
    random_file(&file, SMALL, 21);
    let s = NativeSession::create(
        &dir.path().join("store"),
        r#"{"decode_threads": 2, "backlog_frames": 16}"#,
    )
    .expect("création");
    let mut tx = TxFrames::typical(&file, 1280, 720);
    let mut seen_partial = false;
    let mut last_useful = 0u64;
    for i in 0..4000 {
        let f = tx.next_frame();
        let (plane, input) = padded(&f, 64);
        assert!(feed(&s, &plane, &input) >= 0, "image {i}");
        if i % 5 != 4 {
            continue;
        }
        let v = snap(&s);
        if state(&v) == "AWAIT_CONFIRMATION" {
            // Avant l'accord : aucune session, aucun objet de progression.
            assert!(v["progress"].is_null());
            s.confirm(&tx.manifest_id).expect("confirmation");
            continue;
        }
        let p = &v["progress"];
        if p.is_null() {
            continue;
        }
        assert_eq!(p["symbols_needed"], NEEDED, "{p}");
        let useful = p["symbols_useful"].as_u64().expect("symbols_useful");
        assert!(useful <= NEEDED, "{p}");
        assert!(
            useful >= last_useful,
            "sans quarantaine, jamais en recul : {p}"
        );
        last_useful = useful;
        if useful > 0 && useful < NEEDED && p["verified_bytes"] == 0 {
            seen_partial = true;
        }
        if v["chunks"]["verified"] == 1 {
            break;
        }
    }
    assert!(seen_partial, "collecte partielle jamais observée");
    let v = wait_for(&s, 60, |v| state(v) == "COMPLETE");
    assert_eq!(v["progress"]["verified_bytes"], SMALL);
    assert_eq!(v["progress"]["symbols_needed"], NEEDED);
    assert_eq!(v["progress"]["symbols_useful"], NEEDED);
    s.finalize().expect("finalisation");
}

fn counts(v: &FastSnapshot) -> Option<(u64, u64)> {
    v.progress
        .as_ref()
        .map(|p| (p.symbols_needed, p.symbols_useful))
}

/// FF1, fichier de trois chunks émis en entrelacé (C = 3, K = 1025, 353 symboles pour le dernier) : arrêt à mi-collecte,
/// reprise par une nouvelle session sur le même magasin. Dès le rattachement, `symbols_useful`
/// compte les symboles déjà sur disque (les compteurs d'ingestion de la nouvelle session, base de
/// l'ancienne estimation, en sont loin) ; à la fin, `symbols_useful == symbols_needed`, aussi
/// dans le JSON du bilan.
#[test]
fn ff1_snapshot_counts_resumed_symbols_exactly() {
    use fast_common::*;
    let _g = heavy();
    let dir = temp_dir("progress-ff1");
    let cap = dir.path().join("cap");
    let syn = synth(&small(&cap, 1, 600 * 1024, 7));
    assert_eq!(syn.chunk_count, Some(3));
    // 600 Kio : dernier chunk de 90 112 octets, soit 352 symboles et celui de la preuve.
    let needed = 2 * 1025 + 353;
    let store = dir.path().join("store");
    let strict = r#"{"accept": "first", "fingerprint": true, "input_queue": 4096,
        "degrade": false}"#;

    // Première session : arrêt dès que la moitié des symboles utiles est réunie.
    let s1 = FastSession::create(&store, strict).expect("création");
    let mut r = Replay::open(&cap);
    let (w, h) = (r.width, r.height);
    let mut kept = None;
    'outer: loop {
        for _ in 0..4 {
            let Some((rec, luma)) = r.next() else {
                break 'outer;
            };
            assert_eq!(submit(&s1, &rec, luma, w, h), FastSubmit::Accepted);
        }
        let v = wait_processed(&s1, Duration::from_secs(300));
        if let Some((n, u)) = counts(&v) {
            assert_eq!(n, needed);
            assert!(u <= n);
            if 2 * u >= n {
                kept = Some((u, v.progress.as_ref().map_or(0, |p| p.verified)));
                break;
            }
        }
    }
    let (kept, verified) = kept.expect("moitié des symboles jamais réunie");
    assert!(verified < 3, "{verified} chunks vérifiés à l'arrêt");
    drop(s1);

    // Seconde session : la reprise est comptée dès le rattachement.
    let s2 = FastSession::create(&store, strict).expect("création");
    let mut r = Replay::open(&cap);
    let attached = loop {
        let (rec, luma) = r.next().expect("jeu épuisé avant le rattachement");
        assert_eq!(submit(&s2, &rec, luma, w, h), FastSubmit::Accepted);
        let v = wait_processed(&s2, Duration::from_secs(300));
        if v.progress.is_some() {
            break v;
        }
    };
    let (n, u) = counts(&attached).expect("progression");
    assert_eq!(n, needed);
    assert!(u >= kept, "reprise : {u} < {kept}");
    let estimate = attached.ingest.symbols_stored + attached.ingest.symbols_buffered;
    assert!(
        estimate < u,
        "l'estimation par les compteurs du handle ({estimate}) ignore la reprise ({u})"
    );
    while let Some((rec, luma)) = r.next() {
        assert_eq!(submit(&s2, &rec, luma, w, h), FastSubmit::Accepted);
    }
    let fin = s2.finalize().expect("finalisation");
    assert_eq!(fin.status, "PASS", "{}", fin.reason);
    assert_eq!(counts(&fin.snapshot), Some((needed, needed)));
    let j = serde_json::to_value(&fin).expect("JSON");
    assert_eq!(j["snapshot"]["progress"]["symbols_needed"], needed);
    assert_eq!(j["snapshot"]["progress"]["symbols_useful"], needed);
    let snap: serde_json::Value =
        serde_json::from_str(&s2.snapshot_json().expect("instantané")).expect("JSON");
    assert_eq!(snap["progress"]["symbols_useful"], needed);
}
