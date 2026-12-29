//! Ajouts de l'ABI 3.4 (seconde précision du 2026-12-28 de l'ADR 0018), essayés par les points
//! d'entrée `extern "C"` : plusieurs sources, état de l'appareil, trace locale ; entrées hostiles
//! comprises. Caméra identité, une image par état montré : SIMULATION, valide la chaîne logicielle,
//! ni le canal optique ni de vraies caméras.

#![allow(unsafe_code)]

use std::ffi::{c_char, CStr};
use std::path::Path;
use std::ptr::null;
use std::time::{Duration, Instant};

use serde_json::Value;
use sha2::{Digest, Sha256};
use vq_abi::status::*;

use crate::exports::*;
use crate::tests_abi31::{emitted_frames, frame, last_error, open, to_yuyv, H, W};
use crate::types::*;

/// File large : ces essais soumettent sans attendre le traitement, même sur un poste chargé.
const WIDE: &str = r#"{"input_queue": 64}"#;

fn tempdir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("vqrx-capi-34-")
        .tempdir()
        .expect("dossier temporaire")
}

/// Réglages d'une source : fils de front, fils LDPC, veille.
fn source(front: u32, ldpc: u32, standby: u32) -> VqrxSourceConfig {
    VqrxSourceConfig {
        front_threads: front,
        ldpc_threads: ldpc,
        standby,
        ..VqrxSourceConfig::zeroed()
    }
}

fn declare(h: u64, i: u32, c: &VqrxSourceConfig) -> i32 {
    unsafe { vqrx_declare_source(h, i, c) }
}

fn device(h: u64, json: &str) -> i32 {
    unsafe { vqrx_set_device_state(h, json.as_ptr().cast(), json.len()) }
}

fn trace_max(h: u64, path: &Path, max: u64) -> i32 {
    let p = path.to_str().unwrap();
    unsafe { vqrx_start_trace(h, p.as_ptr().cast(), p.len(), max) }
}

fn trace(h: u64, path: &Path) -> i32 {
    trace_max(h, path, 0)
}

/// Code et issue de `vqrx_stop_trace` (`u32::MAX` : issue non écrite).
fn stop_trace(h: u64) -> (i32, u32) {
    let mut end = u32::MAX;
    (unsafe { vqrx_stop_trace(h, &mut end) }, end)
}

/// Attend que toutes les images acceptées soient traitées.
fn settle(h: u64) {
    let t0 = Instant::now();
    loop {
        let mut p = VqrxProgressInfo::zeroed();
        assert_eq!(unsafe { vqrx_progress(h, &mut p) }, VQ_OK);
        if p.frames_processed >= p.frames_accepted || t0.elapsed() > Duration::from_secs(60) {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn json_of(h: u64, f: unsafe extern "C" fn(u64, *mut c_char, usize, *mut usize) -> i32) -> Value {
    let (mut buf, mut n) = (Vec::<c_char>::new(), 0usize);
    loop {
        match unsafe { f(h, buf.as_mut_ptr(), buf.len(), &mut n) } {
            VQ_E_BUFFER_TOO_SMALL => buf.resize(n + 1024, 0),
            code => {
                assert_eq!(code, VQ_OK, "{}", last_error());
                let text = unsafe { CStr::from_ptr(buf.as_ptr()) };
                return serde_json::from_str(text.to_str().unwrap()).unwrap();
            }
        }
    }
}

fn pseudo_random(len: usize, mut s: u64) -> Vec<u8> {
    (0..len)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 24) as u8
        })
        .collect()
}

/// Une réception de [`receive`].
struct Plan<'a> {
    sources: u32,
    /// Source de l'image k ; celles de la source 1 sont données en YUYV.
    route: fn(usize) -> u32,
    /// Horodatages de la source 1 à reculons ; source 1 arrêtée puis redéclarée à mi-chemin.
    rough: bool,
    trace: Option<&'a Path>,
}

/// Reçoit `frames` et rend le résultat et le bilan.
fn receive(root: &Path, frames: &[Vec<u8>], plan: &Plan<'_>) -> (VqrxResult, Value) {
    let h = open(
        root.to_str().unwrap(),
        r#"{"input_queue": 4096, "degrade": false}"#,
    );
    if let Some(path) = plan.trace {
        assert_eq!(trace(h, path), VQ_OK, "{}", last_error());
    }
    let small = source(1, 1, VQRX_STANDBY_DEFAULT);
    for s in 1..plan.sources {
        assert_eq!(declare(h, s, &small), VQ_OK, "{}", last_error());
    }
    let (mut seed, mut agreed) = (0x0123_4567_89AB_CDEFu64, false);
    for (k, y8) in frames.iter().enumerate() {
        if plan.rough && k == frames.len() / 2 {
            assert_eq!(vqrx_stop_source(h, 1), VQ_OK);
            assert_eq!(declare(h, 1, &small), VQ_OK, "{}", last_error());
        }
        let from = (plan.route)(k);
        let stride = 2 * W + 8;
        let yuyv;
        let mut f = if from == 1 {
            yuyv = to_yuyv(y8, W as usize, H as usize, stride as usize, &mut seed);
            frame(&yuyv, VQ_PIXEL_YUYV, W, H, stride)
        } else {
            frame(y8, VQ_PIXEL_Y8, W, H, W)
        };
        f.present = VQRX_FRAME_HAS_TIMESTAMP;
        let rank = if plan.rough && from == 1 { 1000 - k } else { k };
        f.timestamp_ns = rank as i64 * 8_333_333;
        let o = VqrxObservation {
            present: VQRX_OBSERVATION_HAS_GENERATION
                | VQRX_OBSERVATION_HAS_EXPOSURE
                | VQRX_OBSERVATION_HAS_ISO,
            generation: 7,
            exposure_ns: 2_000_000 + i64::from(from),
            iso: 400 + from,
            ..VqrxObservation::zeroed()
        };
        assert_eq!(
            unsafe { vqrx_submit_source_frame(h, from, &f, &o) },
            VQ_OK,
            "image {k}, source {from} : {}",
            last_error()
        );
        settle(h);
        if !agreed {
            let mut offer = VqrxOffer::zeroed();
            if unsafe { vqrx_pending_offer(h, &mut offer) } == VQ_OK {
                assert_eq!(unsafe { vqrx_confirm(h, offer.session_id.as_ptr()) }, VQ_OK);
                agreed = true;
            }
        }
    }
    assert!(agreed, "aucune offre vue");
    let mut r = VqrxResult::zeroed();
    assert_eq!(
        unsafe { vqrx_finalize(h, &mut r) },
        VQ_OK,
        "{}",
        last_error()
    );
    let j = json_of(h, vqrx_result_json);
    // Plus aucune source après la finalisation.
    assert_eq!(declare(h, 1, &small), VQ_E_INVALID_STATE);
    assert_eq!(vqrx_stop_source(h, 0), VQ_E_INVALID_STATE);
    assert_eq!(vqrx_destroy(h), VQ_OK);
    (r, j)
}

/// Deux sources qui se partagent les images (une sur deux, l'une en Y8, l'autre en YUYV) rendent le
/// même fichier, de même SHA-256, qu'une source qui les a toutes ; chacune a apporté des symboles.
#[test]
fn two_sources_rebuild_the_same_file_as_one() {
    let data = pseudo_random(30_000, 0x5EED_0034);
    let want: [u8; 32] = Sha256::digest(&data).into();
    let frames = emitted_frames(&data, 40);
    let d = tempdir();
    let (one, _) = receive(
        &d.path().join("une"),
        &frames,
        &Plan {
            sources: 1,
            route: |_| 0,
            rough: false,
            trace: None,
        },
    );
    let (two, j) = receive(
        &d.path().join("deux"),
        &frames,
        &Plan {
            sources: 2,
            route: |k| (k % 2) as u32,
            rough: false,
            trace: None,
        },
    );
    for r in [&one, &two] {
        assert_eq!(r.status, VQRX_RESULT_PASS, "{j}");
        assert_eq!((r.sha256, r.file_size), (want, data.len() as u64));
    }
    assert_eq!(one.session_id, two.session_id);
    let path = j["final_file"]["path"].as_str().unwrap();
    assert_eq!(std::fs::read(path).unwrap(), data);
    let snap = &j["snapshot"];
    assert_eq!(snap["sources"].as_array().unwrap().len(), 2);
    for s in 0..2u32 {
        let (src, fusion) = (
            &snap["sources"][s as usize],
            &snap["fusion"]["sources"][s as usize],
        );
        assert_eq!(src["index"], s);
        assert_eq!(src["frames"]["accepted"], 20, "{src}");
        let last = &src["observation"]["last"];
        assert_eq!(last["generation"], 7);
        assert_eq!(last["exposure_ns"], 2_000_000 + u64::from(s));
        assert_eq!(last["iso"], 400 + s);
        assert!(fusion["symbols_new"].as_u64().unwrap() > 0, "{fusion}");
    }
    assert_eq!(snap["fusion"]["contradictions"], 0);
}

/// Horodatages d'une source qui reculent, source arrêtée puis redéclarée à mi-réception : même fichier.
/// La trace porte son nom, sa taille, son SHA-256 et son chemin, jamais ses octets.
#[test]
fn a_rough_reception_still_works_and_its_trace_holds_no_file_byte() {
    let data: Vec<u8> = (0..2_000)
        .flat_map(|k| format!("MOTIF-{k:05}-SECRET;").into_bytes())
        .collect();
    let want: [u8; 32] = Sha256::digest(&data).into();
    let frames = emitted_frames(&data, 40);
    let d = tempdir();
    let path = d.path().join("trace.jsonl");
    let (r, j) = receive(
        &d.path().join("m"),
        &frames,
        &Plan {
            sources: 2,
            route: |k| (k % 2) as u32,
            rough: true,
            trace: Some(&path),
        },
    );
    assert_eq!(r.status, VQRX_RESULT_PASS, "{j}");
    assert_eq!(r.sha256, want);
    let text = std::fs::read_to_string(&path).unwrap();
    let last = lines(&path).pop().unwrap();
    let file = &last["final_file"];
    let sha: String = want.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(file["sha256"], sha);
    assert_eq!(file["safe_name"], "source.bin");
    assert_eq!(file["size"], data.len());
    assert_eq!(file["path"], j["final_file"]["path"]);
    assert_eq!(leak(&text, &data), None);
}

/// Base64 (RFC 4648), avec remplissage.
fn base64(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for g in data.chunks(3) {
        let n = g.iter().fold(0u32, |n, b| (n << 8) | u32::from(*b)) << (8 * (3 - g.len()));
        for k in 0..4 {
            let digit = A[(n >> (18 - 6 * k)) as usize & 63] as char;
            out.push(if k <= g.len() { digit } else { '=' });
        }
    }
    out
}

/// Cherche dans `text` un tronçon de 12 octets de `data`, ou sa fin : brut, en hexadécimal, en liste
/// de nombres, en base64 (trois décalages, deux alphabets, avec et sans remplissage).
fn leak(text: &str, data: &[u8]) -> Option<String> {
    let lower = text.to_lowercase();
    for part in data.chunks_exact(12) {
        let raw = std::str::from_utf8(part).unwrap();
        let hex: String = part.iter().map(|b| format!("{b:02x}")).collect();
        let list = part.iter().map(u8::to_string).collect::<Vec<_>>().join(",");
        if text.contains(raw) || lower.contains(&hex) || text.contains(&list) {
            return Some(raw.to_owned());
        }
    }
    // Alphabet « url » ramené à l'autre : une seule recherche.
    let text = text.replace('-', "+").replace('_', "/");
    for shift in 0..3 {
        let code = base64(&data[shift..]);
        let bare = code.trim_end_matches('=');
        let tail = &bare[bare.len() - 16..];
        for k in (0..bare.len() - 16).step_by(16) {
            if text.contains(&bare[k..k + 16]) {
                return Some(format!("base64, décalage {shift} : {}", &bare[k..k + 16]));
            }
        }
        if text.contains(tail) {
            return Some(format!("base64, décalage {shift}, fin : {tail}"));
        }
    }
    None
}

/// La recherche de fuite trouve bien ce qu'elle cherche, sous chaque forme : sans cela, l'essai
/// précédent ne garderait rien.
#[test]
fn the_leak_search_finds_every_form() {
    assert_eq!(base64(b"Man"), "TWFu");
    assert_eq!(
        (base64(b"Ma"), base64(b"M")),
        ("TWE=".into(), "TQ==".into())
    );
    let data: Vec<u8> = (0..60)
        .flat_map(|k| format!("MOTIF-{k:05}-SECRET;?>~").into_bytes())
        .collect();
    let hex: String = data.iter().map(|b| format!("{b:02X}")).collect();
    let list: Vec<String> = data.iter().map(u8::to_string).collect();
    let mut forms = vec![
        String::from_utf8(data.clone()).unwrap(),
        hex,
        list.join(","),
    ];
    for shift in 0..3 {
        // Fichier entier ou morceau de 60 octets pris au milieu, avec et sans remplissage.
        for part in [&data[shift..], &data[300 + shift..361 + shift]] {
            let code = base64(part);
            forms.push(code.trim_end_matches('=').to_owned());
            forms.push(code.replace('+', "-").replace('/', "_"));
            forms.push(code);
        }
    }
    for f in &forms {
        assert!(
            leak(&format!(r#"{{"x":"{f}"}}"#), &data).is_some(),
            "{f:.80}"
        );
    }
    assert_eq!(leak(r#"{"nom":"source.bin","sha256":"00ff"}"#, &data), None);
}

/// Cycle de vie : source inconnue, hors bornes, déclarée deux fois, arrêtée puis redémarrée,
/// plafond de fils, réglages refusés ; aucune erreur ne ferme la poignée.
#[test]
fn sources_are_declared_stopped_and_restarted() {
    let d = tempdir();
    let h = open(d.path().to_str().unwrap(), WIDE);
    let px = vec![16u8; 64 * 48];
    let f = frame(&px, VQ_PIXEL_Y8, 64, 48, 64);
    let submit = |s: u32| unsafe { vqrx_submit_source_frame(h, s, &f, null()) };
    let default = VqrxSourceConfig::zeroed();
    // Source 0 créée à l'ouverture ; jamais déclarée ou hors bornes : refus, VQ_E_INVALID_STATE.
    assert_eq!(submit(0), VQ_OK);
    for s in [1, 7, VQRX_MAX_SOURCES, u32::MAX] {
        assert_eq!(submit(s), VQ_E_INVALID_STATE, "source {s}");
        assert!(last_error().contains("source inconnue"), "{}", last_error());
        assert_eq!(vqrx_stop_source(h, s), VQ_E_INVALID_ARGUMENT, "source {s}");
    }
    for s in [VQRX_MAX_SOURCES, u32::MAX] {
        assert_eq!(declare(h, s, &default), VQ_E_INVALID_ARGUMENT, "source {s}");
    }
    for bad in [
        source(9, 0, 0),
        source(u32::MAX, 0, 0),
        source(0, 9, 0),
        source(0, 0, 3),
        source(0, 0, u32::MAX),
        // 5 fils pour la source 0, 12 de plus : au-delà des 16 par défaut.
        source(8, 3, 0),
    ] {
        assert_eq!(declare(h, 1, &bad), VQ_E_INVALID_ARGUMENT, "{bad:?}");
    }
    assert!(last_error().contains("max_pipeline_threads"));
    assert_eq!(
        submit(1),
        VQ_E_INVALID_STATE,
        "aucun refus n'a créé la source"
    );
    // Déclarée deux fois : sans effet si rien ne change ; autre nombre de fils refusé.
    let small = source(1, 1, VQRX_STANDBY_DEFAULT);
    assert_eq!(declare(h, 1, &small), VQ_OK, "{}", last_error());
    assert_eq!(submit(1), VQ_OK);
    assert_eq!(declare(h, 1, &small), VQ_OK);
    assert_eq!(unsafe { vqrx_declare_source(h, 1, null()) }, VQ_OK);
    assert_eq!(declare(h, 1, &source(2, 0, 0)), VQ_E_INVALID_STATE);
    // Chaque champ arrive au moteur : [front, 1, LDPC], exemption.
    let view = |i: usize| json_of(h, vqrx_snapshot_json)["sources"][i].clone();
    assert_eq!(view(1)["threads_config"], serde_json::json!([1, 1, 1]));
    assert_eq!(view(1)["standby"]["exempt"], false);
    assert_eq!(declare(h, 1, &source(0, 0, VQRX_STANDBY_EXEMPT)), VQ_OK);
    assert_eq!(view(1)["standby"]["exempt"], true);
    assert_eq!(declare(h, 1, &source(0, 0, VQRX_STANDBY_DEFAULT)), VQ_OK);
    assert_eq!(view(1)["standby"]["exempt"], true, "inchangée");
    // Arrêtée : image refusée, second arrêt sans effet, redémarrée avec d'autres réglages.
    assert_eq!(vqrx_stop_source(h, 1), VQ_OK);
    assert_eq!(vqrx_stop_source(h, 1), VQ_OK);
    assert_eq!(submit(1), VQ_E_INVALID_STATE);
    assert_eq!(declare(h, 1, &source(2, 0, 0)), VQ_OK);
    assert_eq!(view(1)["threads_config"], serde_json::json!([2, 1, 1]));
    assert_eq!(submit(1), VQ_OK);
    // Pause : toutes les sources ; une source déclarée pendant la pause part à la reprise.
    assert_eq!(vqrx_pause(h), VQ_OK);
    assert_eq!(declare(h, 2, &small), VQ_OK);
    assert_eq!((submit(1), submit(2)), (VQ_E_PAUSED, VQ_E_PAUSED));
    assert_eq!(vqrx_resume(h), VQ_OK);
    assert_eq!((submit(1), submit(2)), (VQ_OK, VQ_OK));
    // La source 0 s'arrête comme les autres, pour vqrx_submit_frame aussi.
    assert_eq!(vqrx_stop_source(h, 0), VQ_OK);
    assert_eq!(unsafe { vqrx_submit_frame(h, &f) }, VQ_E_INVALID_STATE);
    assert_eq!(view(0)["stopped"], true);
    assert_eq!(view(1)["frames"]["refused_unknown_source"], 1);
    assert_eq!(vqrx_destroy(h), VQ_OK);
}

/// Images d'un écran absent soumises à chaque source ; rend, par source, le nombre de VQ_SKIPPED.
/// La source 0 passe par `vqrx_submit_frame`.
fn skipped(h: u64, sources: u32) -> Vec<u32> {
    let px = vec![16u8; 64 * 48];
    let f = frame(&px, VQ_PIXEL_Y8, 64, 48, 64);
    let mut n = vec![0u32; sources as usize];
    for _ in 0..160 {
        for s in 0..sources {
            let code = if s == 0 {
                unsafe { vqrx_submit_frame(h, &f) }
            } else {
                unsafe { vqrx_submit_source_frame(h, s, &f, null()) }
            };
            assert!(code == VQ_OK || code == VQ_SKIPPED, "{code}");
            n[s as usize] += u32::from(code == VQ_SKIPPED);
        }
        settle(h);
    }
    n
}

/// Veille : 60 images traitées sans bandeau, puis une sur dix, dès qu'une seconde source est en
/// marche. La source 0 garde son exemption quoi qu'il arrive aux autres, sauf si l'hôte en décide.
#[test]
fn source_zero_is_never_put_on_standby_unless_the_host_says_so() {
    let small = |standby| source(1, 1, standby);
    // (déclarations, sources attendues en veille)
    type Case = (&'static [(u32, u32)], &'static [bool]);
    let cases: [Case; 6] = [
        (&[], &[false]),
        (&[(1, VQRX_STANDBY_DEFAULT)], &[false, true]),
        (&[(1, VQRX_STANDBY_EXEMPT)], &[false, false]),
        (
            &[(0, VQRX_STANDBY_ALLOWED), (1, VQRX_STANDBY_EXEMPT)],
            &[true, false],
        ),
        (
            &[(1, VQRX_STANDBY_EXEMPT), (0, VQRX_STANDBY_ALLOWED)],
            &[true, false],
        ),
        // Aucune exempte : la première déclarée l'est.
        (
            &[(0, VQRX_STANDBY_ALLOWED), (1, VQRX_STANDBY_ALLOWED)],
            &[false, true],
        ),
    ];
    for (declared, want) in cases {
        let d = tempdir();
        let h = open(
            d.path().to_str().unwrap(),
            r#"{"front_threads": 1, "ldpc_threads": 1}"#,
        );
        for (s, standby) in declared {
            assert_eq!(declare(h, *s, &small(*standby)), VQ_OK, "{}", last_error());
        }
        let n = skipped(h, want.len() as u32);
        for (s, (n, standby)) in n.iter().zip(want).enumerate() {
            // 160 images, 60 avant la veille : 100 en veille, dont une sur dix analysée.
            let expected = if *standby { 85..=90 } else { 0..=0 };
            assert!(expected.contains(n), "{declared:?}, source {s} : {n}");
        }
        assert_eq!(vqrx_destroy(h), VQ_OK);
    }
}

/// Course : l'hôte déclare la source 0 avec `VQRX_STANDBY_ALLOWED` pendant qu'un autre fil déclare la
/// source 1, arrêté au pire moment (drapeau lu, exemption pas encore posée). Les déclarations passent
/// l'une après l'autre : la décision de l'hôte tient.
#[test]
fn a_concurrent_declaration_does_not_undo_the_choice_for_source_zero() {
    let d = tempdir();
    let h = open(d.path().to_str().unwrap(), WIDE);
    let (reached, wait_reached) = std::sync::mpsc::channel();
    let (done, wait_done) = std::sync::mpsc::channel();
    *crate::receiver::get(h).unwrap().between.lock().unwrap() = Some(Box::new(move || {
        reached.send(()).unwrap();
        // Avec le verrou, l'autre déclaration attend celle-ci : l'attente va à son terme.
        let _ = wait_done.recv_timeout(Duration::from_millis(500));
    }));
    std::thread::scope(|s| {
        s.spawn(|| {
            let c = source(1, 1, VQRX_STANDBY_EXEMPT);
            assert_eq!(declare(h, 1, &c), VQ_OK, "{}", last_error());
        });
        wait_reached.recv().unwrap();
        let c = source(0, 0, VQRX_STANDBY_ALLOWED);
        assert_eq!(declare(h, 0, &c), VQ_OK, "{}", last_error());
        let _ = done.send(());
    });
    let snap = json_of(h, vqrx_snapshot_json);
    assert_eq!(snap["sources"][0]["standby"]["exempt"], false);
    assert_eq!(snap["sources"][1]["standby"]["exempt"], true);
    assert_eq!(vqrx_destroy(h), VQ_OK);
}

/// `standby_exempt` de `advanced_json` vaut pour les sources déclarées sans rien dire ; une
/// déclaration l'emporte.
#[test]
fn the_advanced_exemption_list_is_a_default() {
    let d = tempdir();
    let h = open(d.path().to_str().unwrap(), r#"{"standby_exempt": [1, 2]}"#);
    assert_eq!(declare(h, 1, &source(1, 1, VQRX_STANDBY_DEFAULT)), VQ_OK);
    assert_eq!(declare(h, 2, &source(1, 1, VQRX_STANDBY_ALLOWED)), VQ_OK);
    let snap = json_of(h, vqrx_snapshot_json);
    for (s, exempt) in [(0, true), (1, true), (2, false)] {
        assert_eq!(snap["sources"][s]["standby"]["exempt"], exempt, "{s}");
    }
    assert_eq!(vqrx_destroy(h), VQ_OK);
}

/// Une perte annoncée démesurée ne déborde pas les compteurs et ne ferme pas la poignée ;
/// horodatages extrêmes compris.
#[test]
fn absurd_counters_and_timestamps_do_not_close_the_handle() {
    let d = tempdir();
    let h = open(d.path().to_str().unwrap(), WIDE);
    let px = vec![16u8; 64 * 48];
    let mut f = frame(&px, VQ_PIXEL_Y8, 64, 48, 64);
    f.present = VQRX_FRAME_HAS_DROPPED_BEFORE | VQRX_FRAME_HAS_TIMESTAMP;
    f.dropped_before = u64::MAX;
    for ts in [i64::MIN, 0, i64::MAX] {
        f.timestamp_ns = ts;
        assert_eq!(
            unsafe { vqrx_submit_source_frame(h, 0, &f, null()) },
            VQ_OK,
            "{}",
            last_error()
        );
    }
    // Avec une seconde source, la somme des deux déborderait aussi.
    assert_eq!(declare(h, 1, &source(1, 1, 0)), VQ_OK, "{}", last_error());
    assert_eq!(unsafe { vqrx_submit_source_frame(h, 1, &f, null()) }, VQ_OK);
    let snap = json_of(h, vqrx_snapshot_json);
    for s in 0..2 {
        assert_eq!(snap["sources"][s]["frames"]["camera_dropped"], u64::MAX);
    }
    assert_eq!(snap["frames"]["camera_dropped"], u64::MAX);
    assert_eq!(vqrx_destroy(h), VQ_OK);
}

/// Génération : un changement fait repartir la numérotation, sans perte déduite d'un saut, y compris
/// la première fois qu'elle est donnée ; une perte annoncée par l'hôte reste comptée.
#[test]
fn a_new_generation_restarts_the_frame_numbers() {
    let d = tempdir();
    let h = open(d.path().to_str().unwrap(), WIDE);
    let px = vec![16u8; 64 * 48];
    let mut f = frame(&px, VQ_PIXEL_Y8, 64, 48, 64);
    f.present = VQRX_FRAME_HAS_FRAME_NUMBER;
    // Sans génération d'abord, par la voie de la 3.3 : 11 et 12 perdues.
    for number in [10, 13] {
        f.frame_number = number;
        assert_eq!(unsafe { vqrx_submit_frame(h, &f) }, VQ_OK);
    }
    let mut o = VqrxObservation {
        present: VQRX_OBSERVATION_HAS_GENERATION,
        ..VqrxObservation::zeroed()
    };
    for (generation, number, dropped) in [(1, 400, 2), (1, 403, 4), (2, 900, 4), (2, 902, 5)] {
        (o.generation, f.frame_number) = (generation, number);
        assert_eq!(unsafe { vqrx_submit_source_frame(h, 0, &f, &o) }, VQ_OK);
        let snap = json_of(h, vqrx_snapshot_json);
        assert_eq!(snap["frames"]["camera_dropped"], dropped, "image {number}");
        let last = &snap["sources"][0]["observation"]["last"];
        assert_eq!(last["generation"], generation);
        assert_eq!(last["exposure_ns"], Value::Null, "absente, donc inconnue");
        assert_eq!(last["iso"], Value::Null);
    }
    (o.generation, f.frame_number, f.dropped_before) = (3, 5_000, 7);
    f.present |= VQRX_FRAME_HAS_DROPPED_BEFORE;
    assert_eq!(unsafe { vqrx_submit_source_frame(h, 0, &f, &o) }, VQ_OK);
    let snap = json_of(h, vqrx_snapshot_json);
    assert_eq!(snap["frames"]["camera_dropped"], 5 + 7);
    assert_eq!(vqrx_destroy(h), VQ_OK);
}

/// Pointeurs nuls, tailles fausses, champs invalides, poignées fausses : un code, rien d'autre.
#[test]
fn hostile_arguments_are_refused() {
    let d = tempdir();
    let h = open(d.path().to_str().unwrap(), WIDE);
    let px = vec![16u8; 2 * 64 * 48];
    let f = frame(&px, VQ_PIXEL_Y8, 64, 48, 64);
    let none = VqrxObservation::zeroed();
    let submit = |f: *const VqrxFrame, o: *const VqrxObservation| unsafe {
        vqrx_submit_source_frame(h, 0, f, o)
    };
    assert_eq!(submit(&f, &none), VQ_OK);
    assert_eq!(submit(null(), &none), VQ_E_INVALID_ARGUMENT);
    let size = std::mem::size_of::<VqrxObservation>() as u32;
    let bad = [
        VqrxObservation {
            struct_size: 0,
            ..none
        },
        VqrxObservation {
            struct_size: size - 1,
            ..none
        },
        VqrxObservation {
            reserved: 1,
            ..none
        },
        VqrxObservation {
            present: 1 << 3,
            ..none
        },
        VqrxObservation {
            present: u32::MAX,
            ..none
        },
        VqrxObservation {
            present: VQRX_OBSERVATION_HAS_EXPOSURE,
            exposure_ns: -1,
            ..none
        },
    ];
    for o in &bad {
        assert_eq!(submit(&f, o), VQ_E_INVALID_ARGUMENT, "{o:?}");
    }
    for struct_size in [0, 15] {
        let c = VqrxSourceConfig {
            struct_size,
            ..VqrxSourceConfig::zeroed()
        };
        assert_eq!(declare(h, 1, &c), VQ_E_INVALID_ARGUMENT);
    }
    // Hôte plus récent : octets inconnus nuls admis, non nuls refusés.
    #[repr(C)]
    struct Newer(VqrxObservation, u64);
    let mut newer = Newer(
        VqrxObservation {
            struct_size: size + 8,
            ..none
        },
        0,
    );
    assert_eq!(submit(&f, std::ptr::from_ref(&newer).cast()), VQ_OK);
    newer.1 = 1;
    assert_eq!(
        submit(&f, std::ptr::from_ref(&newer).cast()),
        VQ_E_INVALID_ARGUMENT
    );
    // Valeurs sans bit de présence : ignorées, comme pour vqrx_frame.
    let unannounced = VqrxObservation {
        exposure_ns: -1,
        ..none
    };
    assert_eq!(submit(&f, &unannounced), VQ_OK);
    // Mêmes refus d'image que vqrx_submit_frame.
    for (image, code) in [
        (frame(&px, 5, 64, 48, 64), VQ_E_INVALID_ARGUMENT),
        (
            frame(&px, VQ_PIXEL_YUYV, 63, 48, 128),
            VQ_E_INVALID_ARGUMENT,
        ),
        (frame(&px, VQ_PIXEL_Y8, 64, 48, 63), VQ_E_INVALID_ARGUMENT),
        (
            frame(&px[..64], VQ_PIXEL_Y8, 64, 48, 64),
            VQ_E_BUFFER_TOO_SMALL,
        ),
    ] {
        assert_eq!(submit(&image, &none), code, "{image:?}");
        assert_eq!(unsafe { vqrx_submit_frame(h, &image) }, code);
    }
    // Chaînes : pointeur nul avec une longueur, octets non UTF-8.
    let raw = [0xFFu8, 0xFE];
    for (p, n) in [(null::<c_char>(), 3usize), (raw.as_ptr().cast(), 2)] {
        assert_eq!(
            unsafe { vqrx_set_device_state(h, p, n) },
            VQ_E_INVALID_ARGUMENT
        );
        assert_eq!(
            unsafe { vqrx_start_trace(h, p, n, 0) },
            VQ_E_INVALID_ARGUMENT
        );
    }
    // Poignées fausses, puis détruite.
    let all = |h: u64| {
        [
            declare(h, 1, &VqrxSourceConfig::zeroed()),
            unsafe { vqrx_submit_source_frame(h, 0, &f, null()) },
            vqrx_stop_source(h, 0),
            device(h, ""),
            trace(h, &d.path().join("jamais.jsonl")),
            stop_trace(h).0,
        ]
    };
    assert_eq!(all(0), [VQ_E_INVALID_HANDLE; 6]);
    assert_eq!(all(u64::MAX), [VQ_E_INVALID_HANDLE; 6]);
    assert_eq!(vqrx_destroy(h), VQ_OK);
    assert_eq!(all(h), [VQ_E_INVALID_HANDLE; 6]);
    assert!(!d.path().join("jamais.jsonl").exists());
}

/// Chaque champ de l'état de l'appareil, seul : recopié tel quel, les autres restent inconnus.
#[test]
fn each_device_field_is_copied_alone() {
    let d = tempdir();
    let h = open(d.path().to_str().unwrap(), WIDE);
    let fields = [
        ("thermal_status", "6"),
        ("thermal_headroom", "0.75"),
        ("battery_current_ua", "-420000"),
        ("battery_voltage_mv", "3900"),
        ("battery_temperature_dc", "-15"),
        ("battery_level_pct", "80"),
        ("charging", "true"),
        ("plugged", "8"),
    ];
    for (name, value) in fields {
        assert_eq!(device(h, &format!(r#"{{"{name}": {value}}}"#)), VQ_OK);
        let v = json_of(h, vqrx_snapshot_json)["device"].clone();
        for (other, _) in fields {
            let want = if other == name { value } else { "null" };
            assert_eq!(v[other].to_string(), want, "{name} donné, {other} lu");
        }
    }
    assert_eq!(vqrx_destroy(h), VQ_OK);
}

/// État de l'appareil : recopié dans l'instantané, remplacé en entier à chaque appel, effacé par un
/// appel vide ; JSON refusé sans rien changer.
#[test]
fn the_device_state_is_only_reported() {
    let d = tempdir();
    let h = open(d.path().to_str().unwrap(), WIDE);
    let state = || json_of(h, vqrx_snapshot_json)["device"].clone();
    assert_eq!(state()["age_ms"], Value::Null);
    assert_eq!(
        device(
            h,
            r#"{"thermal_status": 2, "thermal_headroom": 0.5, "battery_level_pct": 80, "charging": false}"#
        ),
        VQ_OK
    );
    let v = state();
    assert_eq!(
        (&v["thermal_status"], &v["battery_level_pct"]),
        (&2.into(), &80.into())
    );
    assert!(
        v["age_ms"].is_u64() && v["thermal_status_name"].is_string(),
        "{v}"
    );
    for bad in [
        "{",
        "[]",
        "[1]",
        "7",
        r#"{"thermal_status": 7}"#,
        r#"{"cpu": 1}"#,
        r#"{"charging": 3}"#,
    ] {
        assert_eq!(device(h, bad), VQ_E_INVALID_ARGUMENT, "{bad}");
    }
    assert_eq!(state()["thermal_status"], 2, "un refus ne change rien");
    assert_eq!(device(h, r#"{"thermal_status": -1, "plugged": 2}"#), VQ_OK);
    let v = state();
    assert_eq!(
        (&v["thermal_status"], &v["plugged"]),
        (&Value::Null, &2.into())
    );
    assert_eq!(
        v["battery_level_pct"],
        Value::Null,
        "état remplacé en entier"
    );
    assert_eq!(unsafe { vqrx_set_device_state(h, null(), 0) }, VQ_OK);
    assert_eq!(state()["plugged"], Value::Null);
    assert_eq!(vqrx_destroy(h), VQ_OK);
}

fn lines(path: &Path) -> Vec<Value> {
    std::fs::read_to_string(path)
        .expect("trace UTF-8")
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e} : {l:.200}")))
        .collect()
}

/// Trace : un objet JSON par ligne, du départ à l'arrêt ; le même chemin peut être repris ; chemin
/// vide, dossier absent, dossier au lieu d'un fichier, fichier en lecture seule refusés, et plus
/// aucune trace ensuite ; l'arrêt dit comment elle a fini ; la destruction la ferme.
#[test]
fn the_trace_is_written_only_where_the_host_asks() {
    let d = tempdir();
    let h = open(d.path().join("magasin").to_str().unwrap(), "");
    let path = d.path().join("trace é.jsonl");
    assert_eq!(stop_trace(h), (VQ_OK, VQRX_TRACE_NONE));
    assert_eq!(
        unsafe { vqrx_start_trace(h, null(), 0, 0) },
        VQ_E_INVALID_ARGUMENT
    );
    let locked = d.path().join("lecture-seule.jsonl");
    std::fs::write(&locked, "à garder").unwrap();
    let mut rights = std::fs::metadata(&locked).unwrap().permissions();
    rights.set_readonly(true);
    std::fs::set_permissions(&locked, rights.clone()).unwrap();
    for bad in [
        d.path().join("absent").join("t.jsonl"),
        d.path().to_path_buf(),
        locked.clone(),
    ] {
        // Une trace en cours est fermée, même si la nouvelle ne démarre pas.
        assert_eq!(trace(h, &path), VQ_OK, "{}", last_error());
        assert_eq!(trace(h, &bad), VQ_E_IO, "{bad:?}");
        assert_eq!(json_of(h, vqrx_snapshot_json)["trace"]["active"], false);
        assert_eq!(stop_trace(h), (VQ_OK, VQRX_TRACE_NONE), "{bad:?}");
        assert_eq!(lines(&path).last().unwrap()["event"], "stop");
    }
    assert_eq!(std::fs::read_to_string(&locked).unwrap(), "à garder");
    #[allow(clippy::permissions_set_readonly_false)]
    rights.set_readonly(false);
    std::fs::set_permissions(&locked, rights).unwrap();
    assert_eq!(trace(h, &path), VQ_OK, "{}", last_error());
    assert_eq!(device(h, r#"{"thermal_status": 3}"#), VQ_OK);
    // Même chemin : l'ancienne trace est fermée d'abord, et n'écrit plus rien dans le fichier.
    // Relu aussitôt : les lignes suivantes recouvriraient une fin abîmée.
    assert_eq!(trace(h, &path), VQ_OK);
    let v = lines(&path);
    assert_eq!(v[0]["event"], "start");
    assert!(v.iter().all(|l| l["event"] != "stop"));
    assert_eq!(vqrx_pause(h), VQ_OK);
    // Ligne écrite par le fil d'ingestion, une fois les images en file traitées.
    let t0 = Instant::now();
    while !String::from_utf8_lossy(&std::fs::read(&path).unwrap()).contains(r#""event":"pause""#)
        && t0.elapsed() < Duration::from_secs(10)
    {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(vqrx_resume(h), VQ_OK);
    assert_eq!(stop_trace(h), (VQ_OK, VQRX_TRACE_CLOSED));
    assert_eq!(
        stop_trace(h),
        (VQ_OK, VQRX_TRACE_NONE),
        "dite une seule fois"
    );
    let v = lines(&path);
    let events: Vec<&str> = v
        .iter()
        .map(|l| l["event"].as_str().unwrap())
        .filter(|e| *e != "progress")
        .collect();
    assert_eq!(events, ["start", "pause", "resume", "stop"]);
    assert!(v.iter().all(|l| l["device"]["thermal_status"] == 3));
    // Fermée par la destruction ; `outcome` nul admis.
    let second = d.path().join("b.jsonl");
    assert_eq!(trace(h, &second), VQ_OK);
    assert_eq!(unsafe { vqrx_stop_trace(h, std::ptr::null_mut()) }, VQ_OK);
    assert_eq!(trace(h, &second), VQ_OK);
    let mut r = VqrxResult::zeroed();
    assert_eq!(unsafe { vqrx_finalize(h, &mut r) }, VQ_OK);
    assert_eq!(vqrx_destroy(h), VQ_OK);
    let v = lines(&second);
    assert_eq!(v.last().unwrap()["event"], "stop");
    assert!(v.iter().any(|l| l["event"] == "finish"));
}

/// Ce que l'en-tête dit des démarrages : un argument refusé laisse la trace en cours ; un démarrage,
/// réussi ou non, oublie la fin de la trace d'avant.
#[test]
fn a_start_forgets_the_previous_end_but_a_refused_argument_changes_nothing() {
    let d = tempdir();
    let h = open(d.path().join("magasin").to_str().unwrap(), "");
    let path = d.path().join("t.jsonl");
    let active = || json_of(h, vqrx_snapshot_json)["trace"]["active"] == true;
    assert_eq!(trace(h, &path), VQ_OK);
    let raw = [0xFFu8];
    for (p, n) in [(null::<c_char>(), 0usize), (raw.as_ptr().cast(), 1)] {
        assert_eq!(
            unsafe { vqrx_start_trace(h, p, n, 0) },
            VQ_E_INVALID_ARGUMENT
        );
        assert!(active(), "la trace en cours continue");
    }
    assert_eq!(stop_trace(h), (VQ_OK, VQRX_TRACE_CLOSED));
    // Borne atteinte, puis démarrage en échec : la fin de la première n'est plus dite.
    assert_eq!(trace_max(h, &path, 1), VQ_OK);
    assert!(!active());
    assert_eq!(trace(h, d.path()), VQ_E_IO);
    assert_eq!(stop_trace(h), (VQ_OK, VQRX_TRACE_NONE));
    assert_eq!(trace_max(h, &path, 1), VQ_OK);
    assert_eq!(trace(h, &path), VQ_OK);
    assert_eq!(stop_trace(h), (VQ_OK, VQRX_TRACE_CLOSED));
    assert_eq!(vqrx_destroy(h), VQ_OK);
}

/// Borne : la trace s'arrête d'elle-même avant de la dépasser, sur une ligne entière, et l'arrêt le
/// dit ; une borne plus petite que la première ligne donne un fichier vide.
#[test]
fn the_trace_stops_at_its_limit() {
    let d = tempdir();
    let h = open(d.path().join("magasin").to_str().unwrap(), "");
    let path = d.path().join("t.jsonl");
    assert_eq!(trace(h, &path), VQ_OK);
    let one = std::fs::metadata(&path).unwrap().len();
    assert!((8_000..20_000).contains(&one), "une ligne : {one} octets");
    let max = 2 * one + one / 2;
    assert_eq!(trace_max(h, &path, max), VQ_OK);
    let active = || json_of(h, vqrx_snapshot_json)["trace"]["active"] == true;
    assert!(active());
    let t0 = Instant::now();
    while active() && t0.elapsed() < Duration::from_secs(30) {
        std::thread::sleep(Duration::from_millis(50));
    }
    let size = std::fs::metadata(&path).unwrap().len();
    assert!(size <= max && size > one, "{size} pour {max}");
    assert_eq!(lines(&path)[0]["event"], "start");
    let mut p = VqrxProgressInfo::zeroed();
    assert_eq!(
        unsafe { vqrx_progress(h, &mut p) },
        VQ_OK,
        "la réception continue"
    );
    assert_eq!(stop_trace(h), (VQ_OK, VQRX_TRACE_LIMIT_REACHED));
    assert_eq!(stop_trace(h), (VQ_OK, VQRX_TRACE_NONE));
    assert_eq!(
        std::fs::metadata(&path).unwrap().len(),
        size,
        "plus rien écrit"
    );
    // La ligne d'arrêt compte aussi.
    assert_eq!(trace_max(h, &path, one + one / 2), VQ_OK);
    assert_eq!(stop_trace(h), (VQ_OK, VQRX_TRACE_LIMIT_REACHED));
    assert_eq!(trace_max(h, &path, 1), VQ_OK);
    assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
    assert_eq!(stop_trace(h), (VQ_OK, VQRX_TRACE_LIMIT_REACHED));
    assert_eq!(vqrx_destroy(h), VQ_OK);
}

/// Démarrages simultanés sur le même chemin : mis l'un après l'autre, tous réussissent et le fichier
/// reste lisible ligne à ligne.
#[test]
fn simultaneous_starts_on_one_path_do_not_mix() {
    let d = tempdir();
    let h = open(d.path().join("magasin").to_str().unwrap(), "");
    let path = d.path().join("t.jsonl");
    for _ in 0..40 {
        let go = std::sync::Barrier::new(4);
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    go.wait();
                    assert_eq!(trace(h, &path), VQ_OK, "{}", last_error());
                });
            }
        });
        assert_eq!(lines(&path)[0]["event"], "start");
    }
    assert_eq!(stop_trace(h), (VQ_OK, VQRX_TRACE_CLOSED));
    assert_eq!(vqrx_destroy(h), VQ_OK);
}

/// Disque plein (`/dev/full`) : fichier ouvert, première ligne impossible à écrire.
#[test]
#[cfg(target_os = "linux")]
fn a_full_disk_leaves_no_trace_running() {
    let d = tempdir();
    let h = open(d.path().to_str().unwrap(), WIDE);
    assert_eq!(trace(h, Path::new("/dev/full")), VQ_E_IO);
    assert_eq!(json_of(h, vqrx_snapshot_json)["trace"]["active"], false);
    assert_eq!(stop_trace(h), (VQ_OK, VQRX_TRACE_NONE));
    assert_eq!(vqrx_destroy(h), VQ_OK);
}

/// Un lien symbolique est suivi : sa cible est remplacée, ce que dit l'en-tête.
#[test]
#[cfg(unix)]
fn a_symbolic_link_is_followed() {
    let d = tempdir();
    let h = open(d.path().join("magasin").to_str().unwrap(), "");
    let (target, link) = (d.path().join("cible"), d.path().join("lien"));
    std::fs::write(&target, "avant").unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();
    assert_eq!(trace(h, &link), VQ_OK);
    assert_eq!(stop_trace(h), (VQ_OK, VQRX_TRACE_CLOSED));
    assert_eq!(lines(&target)[0]["event"], "start");
    assert_eq!(vqrx_destroy(h), VQ_OK);
}

/// Les structures de la 3.3 gardent leur taille : un programme compilé pour elle marche tel quel.
#[test]
#[cfg(target_pointer_width = "64")]
fn the_3_3_structures_keep_their_sizes() {
    let want = [
        ("vqrx_config", 88),
        ("vqrx_frame", 64),
        ("vqrx_offer", 344),
        ("vqrx_progress_info", 80),
        ("vqrx_result", 80),
    ];
    for (name, size) in want {
        assert!(SIZES.contains(&(name, size)), "{name}");
    }
}
