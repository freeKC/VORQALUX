//! Ajouts de l'ABI 3.1 (`IND-I1-35`), essayés par les points d'entrée `extern "C"` dans le
//! processus des essais : `VQ_PIXEL_YUYV` (refus, puis même scène en plan entrelacé et en plan
//! compact : mêmes états décodés, même SHA-256), `profile_details` du JSON d'identité,
//! `vqrx_classify_delivered` (mêmes cas que la fonction Rust de la règle, ADR 0019). Des
//! programmes C rejouent la comparaison YUYV (`tests/exemple_c.rs`) et les cas de la règle
//! (`tests/contenu_livre_c.rs`), compilés par le compilateur C du poste.

#![allow(unsafe_code)]

use std::ffi::{c_char, CStr};
use std::ptr::null_mut;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use vorqalux_tx::runtime::host::engine::{PixelFormat, Stage, TxEngine, Vsync};
use vorqalux_tx::runtime::TxPlatform;
use vq_abi::status::*;

use crate::exports::*;
use crate::types::*;

fn tempdir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("vqrx-capi-31-")
        .tempdir()
        .expect("dossier temporaire")
}

pub(crate) fn open(root: &str, adv: &str) -> u64 {
    let c = VqrxConfig {
        struct_size: std::mem::size_of::<VqrxConfig>() as u32,
        consent: VQRX_CONSENT_MANUAL,
        storage_root: root.as_ptr().cast(),
        storage_root_len: root.len(),
        disk_budget: 1 << 30,
        max_file_size: 0,
        expected_sha256: [0; 32],
        advanced_json: adv.as_ptr().cast(),
        advanced_json_len: adv.len(),
    };
    let mut h = 0u64;
    assert_eq!(unsafe { vqrx_open(&c, &mut h) }, VQ_OK);
    h
}

pub(crate) fn frame(data: &[u8], format: u32, w: u32, h: u32, stride: u32) -> VqrxFrame {
    VqrxFrame {
        struct_size: std::mem::size_of::<VqrxFrame>() as u32,
        present: 0,
        width: w,
        height: h,
        pixel_format: format,
        row_stride: stride,
        data: data.as_ptr(),
        len: data.len(),
        timestamp_ns: 0,
        frame_number: 0,
        dropped_before: 0,
    }
}

pub(crate) fn last_error() -> String {
    let mut n = 0usize;
    let mut buf = vec![0 as c_char; 4096];
    assert_eq!(
        unsafe { vqrx_last_error_message(buf.as_mut_ptr(), buf.len(), &mut n) },
        VQ_OK
    );
    unsafe { CStr::from_ptr(buf.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

/// Plan Y8 `w × h` compact en image YUYV (`Y0 U Y1 V`) de pas de ligne `stride` (≥ 2·w) ;
/// octets de couleur et de bourrage tirés d'un générateur : ils ne doivent rien changer.
pub(crate) fn to_yuyv(y8: &[u8], w: usize, h: usize, stride: usize, seed: &mut u64) -> Vec<u8> {
    let mut out = vec![0u8; (h - 1) * stride + 2 * w];
    for (k, b) in out.iter_mut().enumerate() {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *b = (*seed >> 24) as u8 ^ k as u8;
    }
    for y in 0..h {
        for x in 0..w {
            out[y * stride + 2 * x] = y8[y * w + x];
        }
    }
    out
}

/// Refus propres d'une image YUYV : largeur impaire, pas de ligne trop court, format inconnu
/// (VQ_E_INVALID_ARGUMENT), tampon trop court (VQ_E_BUFFER_TOO_SMALL, comme une image Y8) ;
/// les mêmes images bien formées sont acceptées ; Y8 ne change pas.
#[test]
fn yuyv_frames_are_checked_like_y8_frames() {
    let d = tempdir();
    let h = open(d.path().to_str().unwrap(), "");
    let (w, ht) = (64u32, 48u32);
    let buf = vec![16u8; (2 * w * ht) as usize];
    let submit = |f: &VqrxFrame| unsafe { vqrx_submit_frame(h, f) };
    // Bien formées : pas de ligne exact, pas de ligne avec bourrage, tampon juste suffisant.
    assert_eq!(
        submit(&frame(&buf, VQ_PIXEL_YUYV, w, ht, 2 * w)),
        VQ_OK,
        "{}",
        last_error()
    );
    let padded = vec![16u8; ((2 * w + 6) * (ht - 1) + 2 * w) as usize];
    assert_eq!(
        submit(&frame(&padded, VQ_PIXEL_YUYV, w, ht, 2 * w + 6)),
        VQ_OK
    );
    // Largeur impaire.
    assert_eq!(
        submit(&frame(&buf, VQ_PIXEL_YUYV, w - 1, ht, 2 * w)),
        VQ_E_INVALID_ARGUMENT
    );
    assert!(last_error().contains("impaire"), "{}", last_error());
    // Pas de ligne trop court (sous 2 × largeur), y compris la valeur admise en Y8.
    for stride in [w, 2 * w - 2, 2 * w - 1] {
        assert_eq!(
            submit(&frame(&buf, VQ_PIXEL_YUYV, w, ht, stride)),
            VQ_E_INVALID_ARGUMENT,
            "pas de ligne {stride}"
        );
    }
    // Tampon trop court d'un octet.
    let short = &buf[..(2 * w * (ht - 1) + 2 * w - 1) as usize];
    assert_eq!(
        submit(&frame(short, VQ_PIXEL_YUYV, w, ht, 2 * w)),
        VQ_E_BUFFER_TOO_SMALL
    );
    assert!(last_error().contains("YUYV"), "{}", last_error());
    // Formats inconnus ou d'émission seulement.
    for format in [0, 2, 3, 4, 5, 7, 8, 11, 12, 0xFFFF_FFFF] {
        assert_eq!(
            submit(&frame(&buf, format, w, ht, 2 * w)),
            VQ_E_INVALID_ARGUMENT,
            "format {format}"
        );
    }
    // Y8 inchangé : même tampon lu comme plan compact, puis tampon trop court.
    assert_eq!(submit(&frame(&buf, VQ_PIXEL_Y8, w, ht, w)), VQ_OK);
    assert_eq!(
        submit(&frame(&buf[..(w * ht - 1) as usize], VQ_PIXEL_Y8, w, ht, w)),
        VQ_E_BUFFER_TOO_SMALL
    );
    assert!(
        last_error().contains("plan Y plus court"),
        "{}",
        last_error()
    );
    let mut p = VqrxProgressInfo::zeroed();
    assert_eq!(unsafe { vqrx_progress(h, &mut p) }, VQ_OK);
    // Refus du format et de la largeur avant la session : non comptés ; les autres le sont.
    assert_eq!(p.frames_accepted, 3);
    assert_eq!(p.frames_submitted, 3 + 3 + 1 + 1);
    assert_eq!(vqrx_destroy(h), VQ_OK);
}

pub(crate) const W: u32 = 1280;
pub(crate) const H: u32 = 800;
const HZ: f64 = 120.0;

/// États FF1 montrés par le moteur d'émission (mêmes appels que les liaisons) pour `data`, une
/// image Y8 compacte par état montré, `count` images.
pub(crate) fn emitted_frames(data: &[u8], count: usize) -> Vec<Vec<u8>> {
    emitted_frames_named("source.bin", data, count)
}

/// [`emitted_frames`] sous un autre nom de fichier.
pub(crate) fn emitted_frames_named(name: &str, data: &[u8], count: usize) -> Vec<Vec<u8>> {
    let engine = TxEngine::new(TxPlatform::PORTABLE);
    engine.prepare_bytes(name, data.to_vec()).unwrap();
    let settings = r#"{"program":null,"code":1,"cell":2,"module":8,"render_threads":1,
        "initial_counter":4294967200}"#;
    let screen = format!(r#"{{"width":{W},"height":{H},"refresh_hz":{HZ}}}"#);
    let start = engine.start(settings, &screen, None).unwrap();
    assert_eq!((start.frame_width, start.frame_height), (W, H));
    let mut pending = vec![0u8; (W * H) as usize];
    let (mut out, mut staged) = (Vec::new(), false);
    let mut t = 1_000_000_000u64;
    while out.len() < count {
        if !staged {
            match engine
                .stage(
                    &mut pending,
                    PixelFormat::Luma8,
                    Some(Duration::from_secs(60)),
                )
                .unwrap()
            {
                Stage::Staged(_) => {
                    assert!(engine.commit().unwrap());
                    staged = true;
                }
                s => panic!("état attendu : {s:?}"),
            }
        }
        match engine.on_vsync(t).unwrap() {
            Vsync::Show => {
                staged = false;
                out.push(pending.clone());
            }
            Vsync::Keep => {}
            v => panic!("rafraîchissement inattendu : {v:?}"),
        }
        t += (1e9 / HZ) as u64;
    }
    engine.finish("fin des images").unwrap();
    out
}

/// Bilan d'une réception par l'interface C : images soumises une à une (attente du traitement
/// après chacune, comme l'exemple C), accord à la première offre, finalisation.
fn receive(root: &str, frames: &[Vec<u8>], yuyv: bool) -> (VqrxResult, serde_json::Value) {
    let h = open(
        root,
        r#"{"input_queue": 4096, "degrade": false, "fingerprint": true}"#,
    );
    let mut seed = 0x0123_4567_89AB_CDEFu64;
    let mut agreed = false;
    for (i, y8) in frames.iter().enumerate() {
        let stride = 2 * W + 8;
        let image = if yuyv {
            to_yuyv(y8, W as usize, H as usize, stride as usize, &mut seed)
        } else {
            y8.clone()
        };
        let mut f = if yuyv {
            frame(&image, VQ_PIXEL_YUYV, W, H, stride)
        } else {
            frame(&image, VQ_PIXEL_Y8, W, H, W)
        };
        f.present = VQRX_FRAME_HAS_TIMESTAMP | VQRX_FRAME_HAS_FRAME_NUMBER;
        f.timestamp_ns = i as i64 * 8_333_333;
        f.frame_number = i as u64;
        assert_eq!(
            unsafe { vqrx_submit_frame(h, &f) },
            VQ_OK,
            "{}",
            last_error()
        );
        let t0 = Instant::now();
        loop {
            let mut p = VqrxProgressInfo::zeroed();
            assert_eq!(unsafe { vqrx_progress(h, &mut p) }, VQ_OK);
            if p.frames_processed >= p.frames_accepted || t0.elapsed() > Duration::from_secs(60) {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        if !agreed {
            let mut o = VqrxOffer::zeroed();
            if unsafe { vqrx_pending_offer(h, &mut o) } == VQ_OK {
                assert_eq!(unsafe { vqrx_confirm(h, o.session_id.as_ptr()) }, VQ_OK);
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
    let mut n = 0usize;
    assert_eq!(
        unsafe { vqrx_result_json(h, null_mut(), 0, &mut n) },
        VQ_E_BUFFER_TOO_SMALL
    );
    let mut buf = vec![0 as c_char; n];
    assert_eq!(
        unsafe { vqrx_result_json(h, buf.as_mut_ptr(), n, &mut n) },
        VQ_OK
    );
    let json =
        serde_json::from_str(unsafe { CStr::from_ptr(buf.as_ptr()) }.to_str().unwrap()).unwrap();
    assert_eq!(vqrx_destroy(h), VQ_OK);
    (r, json)
}

/// Critère de `IND-I1-35` : la même scène donnée en plan entrelacé YUYV (couleur et bourrage
/// quelconques, pas de ligne plus large que la ligne) et en plan compact Y8 donne les mêmes états
/// décodés (empreintes du décodage) et le même fichier, de même SHA-256. Caméra identité :
/// SIMULATION, valide la chaîne logicielle, pas le canal optique.
#[test]
fn the_same_scene_in_yuyv_and_y8_decodes_the_same_states_and_file() {
    let mut s = 0x5EED_0031_u64;
    let data: Vec<u8> = (0..30_000)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 24) as u8
        })
        .collect();
    let want: [u8; 32] = Sha256::digest(&data).into();
    let frames = emitted_frames(&data, 40);
    let d = tempdir();
    let root = |k: &str| d.path().join(k).to_str().unwrap().to_string();
    let (r8, j8) = receive(&root("y8"), &frames, false);
    let (ry, jy) = receive(&root("yuyv"), &frames, true);
    for (r, j) in [(&r8, &j8), (&ry, &jy)] {
        assert_eq!(r.status, VQRX_RESULT_PASS, "{j}");
        assert_eq!(r.sha256, want);
        assert_eq!(r.file_size, data.len() as u64);
        let path = j["final_file"]["path"].as_str().unwrap();
        assert_eq!(std::fs::read(path).unwrap(), data);
    }
    assert_eq!(r8.session_id, ry.session_id);
    let (f8, fy) = (
        &j8["snapshot"]["fingerprint"],
        &jy["snapshot"]["fingerprint"],
    );
    assert!(f8["states"].as_u64().unwrap() > 0, "{f8}");
    for k in ["states", "decode_sha256", "states_sha256"] {
        assert_eq!(f8[k], fy[k], "empreinte {k}");
    }
    assert_eq!(j8["snapshot"]["frames"]["accepted"], frames.len());
    assert_eq!(jy["snapshot"]["frames"]["accepted"], frames.len());
}

/// JSON d'identité : les champs de la 3.0 gardent leurs valeurs (`profiles` compris), seul
/// `profile_details` s'ajoute, avec l'identifiant, la révision et l'octet du bandeau du profil
/// pris dans son code (façade `ff1`) : FF1, révision H, 0xF1.
#[test]
fn engine_info_adds_profile_details_and_keeps_the_3_0_fields() {
    let mut n = 0usize;
    assert_eq!(
        unsafe { vqrx_engine_info_json(null_mut(), 0, &mut n) },
        VQ_E_BUFFER_TOO_SMALL
    );
    let mut buf = vec![0 as c_char; n];
    assert_eq!(
        unsafe { vqrx_engine_info_json(buf.as_mut_ptr(), n, &mut n) },
        VQ_OK
    );
    let v: serde_json::Value =
        serde_json::from_str(unsafe { CStr::from_ptr(buf.as_ptr()) }.to_str().unwrap()).unwrap();
    let keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    let mut want = vec![
        "library",
        "package",
        "version",
        "abi_major",
        "abi_minor",
        "experimental",
        "direction",
        "profiles",
        "accelerations",
        "runtime",
        "profile_details",
    ];
    want.sort_unstable();
    let mut got = keys.clone();
    got.sort_unstable();
    assert_eq!(got, want);
    assert_eq!(v["library"], "vorqalux_rx");
    assert_eq!(v["package"], "vorqalux-capi-rx");
    assert_eq!(v["abi_major"], 3);
    assert_eq!(v["abi_minor"], 5);
    assert_eq!(v["experimental"], true);
    assert_eq!(v["direction"], "rx");
    assert_eq!(v["profiles"], serde_json::json!(["FF1"]));
    assert_eq!(v["accelerations"], serde_json::json!([]));
    assert!(v["runtime"].is_object());
    assert_eq!(
        v["profile_details"],
        serde_json::json!([{"id": "FF1", "revision": "H", "banner_version": 0xF1}])
    );
    assert_eq!(
        v["profile_details"][0]["banner_version"],
        facade::ff1::VERSION
    );
    assert_eq!(v["profile_details"][0]["id"], facade::ff1::PROFILE_ID);
    assert_eq!(
        v["profile_details"][0]["revision"],
        facade::ff1::PROFILE_REVISION
    );
}

/// Réponse de `vqrx_classify_delivered` (appel en deux temps), ou son code d'erreur.
fn classify(name: &[u8], data: Option<&[u8]>) -> Result<String, i32> {
    let (dp, dl) = data.map_or((std::ptr::null(), 0), |d| (d.as_ptr(), d.len()));
    let mut n = 0usize;
    let s = unsafe {
        vqrx_classify_delivered(
            name.as_ptr().cast(),
            name.len(),
            dp,
            dl,
            null_mut(),
            0,
            &mut n,
        )
    };
    if s != VQ_E_BUFFER_TOO_SMALL {
        return Err(s);
    }
    let mut buf = vec![0 as c_char; n];
    let mut m = 0usize;
    let s = unsafe {
        vqrx_classify_delivered(
            name.as_ptr().cast(),
            name.len(),
            dp,
            dl,
            buf.as_mut_ptr(),
            n,
            &mut m,
        )
    };
    if s != VQ_OK {
        return Err(s);
    }
    assert_eq!(m, n, "needed stable d'un appel à l'autre");
    let text = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_str().unwrap();
    assert_eq!(text.len() + 1, n, "needed compte le zéro terminal");
    Ok(text.to_string())
}

/// Les mêmes cas que l'essai Rust de la règle (vecteurs écrits à la main et corpus engendré),
/// rejoués par le point d'entrée C : réponse identique, à l'octet, au JSON de la fonction Rust
/// du cœur (`classify_delivered(…).to_json()`), et sens attendu par chaque cas.
#[test]
fn classify_delivered_replays_the_rust_cases_through_the_c_entry_point() {
    let cases = crate::contenu_livre::all_cases();
    assert!(cases.len() >= 130 + 400, "{} cas", cases.len());
    let mut bad = Vec::new();
    for c in &cases {
        let got = classify(c.name.as_bytes(), Some(&c.bytes)).expect(&c.id);
        let rust = facade::delivered::classify_delivered(&c.name, &c.bytes).to_json();
        if got != rust {
            bad.push(format!("{} : C {got} ; Rust {rust}", c.id));
        }
        bad.extend(crate::contenu_livre::mismatch(c, &got));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    for kind in ["file", "text", "link"] {
        assert!(
            cases.iter().filter(|c| c.kind == kind).count() >= 50,
            "{kind}"
        );
    }
}

/// Bornes et erreurs du point d'entrée : nom vide ou nul avec une longueur nulle (fichier),
/// contenu vide (texte vide), fichier de plus de 64 Kio passé en entier ou par son début
/// (`VQRX_DELIVERED_HEAD_BYTES` octets : même réponse), nom non UTF-8 et pointeurs nuls avec une
/// longueur (VQ_E_INVALID_ARGUMENT), tampon trop petit (rien d'écrit).
#[test]
fn classify_delivered_bounds_and_errors() {
    let file = facade::delivered::Delivered::File.to_json();
    assert!(file.contains(r#""kind":"file""#), "{file}");
    assert_eq!(classify(b"", Some(b"https://example.com/")).unwrap(), file);
    let mut n = 0usize;
    // Nom nul de longueur 0, contenu nul de longueur 0.
    let s = unsafe {
        vqrx_classify_delivered(
            std::ptr::null(),
            0,
            std::ptr::null(),
            0,
            null_mut(),
            0,
            &mut n,
        )
    };
    assert_eq!(s, VQ_E_BUFFER_TOO_SMALL);
    assert_eq!(n, file.len() + 1);
    let empty = classify(b"vide.txt", None).unwrap();
    assert_eq!(
        empty,
        facade::delivered::classify_delivered("vide.txt", b"").to_json()
    );
    assert!(empty.contains(r#""kind":"text""#));
    // Plus de 64 Kio : fichier, que l'hôte passe tout ou seulement le début.
    assert_eq!(
        VQRX_DELIVERED_HEAD_BYTES as usize,
        facade::delivered::MAX_TEXT_BYTES + 1
    );
    let big = vec![b'a'; 3 * facade::delivered::MAX_TEXT_BYTES];
    let head = &big[..VQRX_DELIVERED_HEAD_BYTES as usize];
    assert_eq!(classify(b"long.txt", Some(&big)).unwrap(), file);
    assert_eq!(classify(b"long.txt", Some(head)).unwrap(), file);
    let just = &big[..facade::delivered::MAX_TEXT_BYTES];
    assert!(classify(b"long.txt", Some(just))
        .unwrap()
        .contains(r#""kind":"text""#));
    // Erreurs : nom non UTF-8, pointeurs nuls avec une longueur.
    assert_eq!(
        classify(b"a\xFF.txt", Some(b"x")),
        Err(VQ_E_INVALID_ARGUMENT)
    );
    assert!(last_error().contains("non UTF-8"), "{}", last_error());
    let s = unsafe {
        vqrx_classify_delivered(std::ptr::null(), 4, b"x".as_ptr(), 1, null_mut(), 0, &mut n)
    };
    assert_eq!(s, VQ_E_INVALID_ARGUMENT);
    let s = unsafe {
        vqrx_classify_delivered(
            b"a.txt".as_ptr().cast(),
            5,
            std::ptr::null(),
            3,
            null_mut(),
            0,
            &mut n,
        )
    };
    assert_eq!(s, VQ_E_INVALID_ARGUMENT);
    // Tampon trop petit d'un octet : rien n'est écrit, needed rendu.
    let want = classify(b"a.txt", Some(b"https://example.com/")).unwrap();
    let mut buf = vec![0x55 as c_char; want.len()];
    let s = unsafe {
        vqrx_classify_delivered(
            b"a.txt".as_ptr().cast(),
            5,
            b"https://example.com/".as_ptr(),
            20,
            buf.as_mut_ptr(),
            buf.len(),
            &mut n,
        )
    };
    assert_eq!(s, VQ_E_BUFFER_TOO_SMALL);
    assert_eq!(n, want.len() + 1);
    assert!(buf.iter().all(|&b| b == 0x55), "rien d'écrit");
    assert!(want.contains(r#""kind":"link""#) && want.contains(r#""host":"example.com""#));
}

/// Symboles stockés d'après les compteurs du récepteur (deux versions d'un conflit comptent).
fn stored_symbols(c: &serde_json::Value) -> u64 {
    c["symbols_unique"].as_u64().unwrap() + c["symbol_conflicts"].as_u64().unwrap()
}

/// Instantané JSON par le point d'entrée C (tampon assez grand pour un seul appel).
fn snapshot(h: u64) -> serde_json::Value {
    let mut buf = vec![0 as c_char; 1 << 20];
    let mut n = 0usize;
    let s = unsafe { vqrx_snapshot_json(h, buf.as_mut_ptr(), buf.len(), &mut n) };
    assert_eq!(s, VQ_OK, "{}", last_error());
    serde_json::from_str(unsafe { CStr::from_ptr(buf.as_ptr()) }.to_str().unwrap()).unwrap()
}

/// Progression par l'interface C pour un petit fichier (ADR 0022, règle 10) : `symbols_needed` vaut
/// ce que le fichier demande vraiment et ne change pas, `symbols_useful` monte jusqu'à lui sans le
/// dépasser. Le bilan montre par quel chemin le fichier a fini : moins de K = 1 024 symboles
/// stockés pour un seul chunk, ce que les règles ordinaires ne permettent pas.
#[test]
fn small_file_progress_counts_only_what_the_file_needs() {
    for (taille, besoin) in [(55usize, 1u64), (30_000, 118)] {
        let data: Vec<u8> = (0..taille).map(|i| (i * 31 + 7) as u8).collect();
        let frames = emitted_frames(&data, 40);
        let dir = tempdir();
        let h = open(
            dir.path().to_str().unwrap(),
            r#"{"input_queue": 4096, "degrade": false}"#,
        );
        let (mut utiles, mut sans_session, mut fini) = (0, 0, false);
        let mut partiel = false;
        for (i, y8) in frames.iter().enumerate() {
            let mut f = frame(y8, VQ_PIXEL_Y8, W, H, W);
            f.present = VQRX_FRAME_HAS_FRAME_NUMBER;
            f.frame_number = i as u64;
            assert_eq!(unsafe { vqrx_submit_frame(h, &f) }, VQ_OK);
            let t0 = Instant::now();
            let mut p = VqrxProgressInfo::zeroed();
            loop {
                assert_eq!(unsafe { vqrx_progress(h, &mut p) }, VQ_OK);
                if p.flags & VQRX_PROGRESS_HAS_SESSION == 0 {
                    assert_eq!((p.symbols_needed, p.symbols_useful), (0, 0));
                    sans_session += 1;
                } else {
                    assert_eq!(p.symbols_needed, besoin);
                    assert!(p.symbols_useful >= utiles && p.symbols_useful <= besoin);
                    utiles = p.symbols_useful;
                    partiel |= utiles > 0 && utiles < besoin;
                    // Jamais plus que les symboles reçus : le relevé des compteurs est pris APRÈS.
                    if p.chunks_verified == 0 {
                        let recus = stored_symbols(&snapshot(h)["rx_counters"]);
                        assert!(utiles <= recus, "{utiles} utiles, {recus} reçus");
                    }
                }
                if p.frames_processed >= p.frames_accepted || t0.elapsed() > Duration::from_secs(60)
                {
                    break;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            let mut o = VqrxOffer::zeroed();
            if unsafe { vqrx_pending_offer(h, &mut o) } == VQ_OK {
                assert_eq!(unsafe { vqrx_confirm(h, o.session_id.as_ptr()) }, VQ_OK);
            }
            if p.chunk_count == 1 && p.chunks_verified == 1 {
                assert_eq!((p.symbols_needed, p.symbols_useful), (besoin, besoin));
                fini = true;
                break;
            }
        }
        assert!(fini && sans_session > 0);
        // Plusieurs états nécessaires à 30 000 octets : une valeur intermédiaire a été vue.
        assert_eq!(partiel, besoin > 1, "{taille} octets");
        let mut r = VqrxResult::zeroed();
        assert_eq!(
            unsafe { vqrx_finalize(h, &mut r) },
            VQ_OK,
            "{}",
            last_error()
        );
        let mut n = 0usize;
        assert_eq!(
            unsafe { vqrx_result_json(h, null_mut(), 0, &mut n) },
            VQ_E_BUFFER_TOO_SMALL
        );
        let mut buf = vec![0 as c_char; n];
        assert_eq!(
            unsafe { vqrx_result_json(h, buf.as_mut_ptr(), n, &mut n) },
            VQ_OK
        );
        let j: serde_json::Value =
            serde_json::from_str(unsafe { CStr::from_ptr(buf.as_ptr()) }.to_str().unwrap())
                .unwrap();
        let c = &j["snapshot"]["rx_counters"];
        let stockes = stored_symbols(c);
        assert_eq!(c["segment_records_recovered"], 0, "réception sans reprise");
        assert_eq!(c["sessions_resumed"], 0, "réception sans reprise");
        assert!(
            stockes < 1024,
            "{taille} octets : {stockes} symboles stockés"
        );
        assert_eq!(vqrx_destroy(h), VQ_OK);
    }
}

/// Attend que la progression remplisse `ok` (60 s au plus).
fn wait_progress(h: u64, ok: impl Fn(&VqrxProgressInfo) -> bool) -> VqrxProgressInfo {
    let t0 = Instant::now();
    loop {
        let mut p = VqrxProgressInfo::zeroed();
        assert_eq!(unsafe { vqrx_progress(h, &mut p) }, VQ_OK);
        if ok(&p) {
            return p;
        }
        assert!(
            t0.elapsed() < Duration::from_secs(60),
            "état {}, morceaux {}",
            p.state,
            p.chunks_verified
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// `VQRX_STATE_COMPLETE` : fichier reçu et vérifié, sans attendre `vqrx_finalize`.
/// `VQRX_PROGRESS_FINISHED` : `vqrx_finalize` appelée, même si rien n'a été reçu. Sans publication
/// automatique, l'état reste à `FINAL_VERIFY` jusqu'à `vqrx_finalize`.
#[test]
fn complete_means_received_and_finished_means_finalized() {
    let frames = emitted_frames(&[7u8; 55], 40);
    for (adv, avant) in [
        (
            r#"{"input_queue": 4096, "degrade": false}"#,
            VQRX_STATE_COMPLETE,
        ),
        (
            r#"{"input_queue": 4096, "degrade": false, "auto_finalize": false}"#,
            VQRX_STATE_FINAL_VERIFY,
        ),
    ] {
        let dir = tempdir();
        let h = open(dir.path().to_str().unwrap(), adv);
        for (i, y8) in frames.iter().enumerate() {
            let mut f = frame(y8, VQ_PIXEL_Y8, W, H, W);
            f.present = VQRX_FRAME_HAS_FRAME_NUMBER;
            f.frame_number = i as u64;
            assert_eq!(unsafe { vqrx_submit_frame(h, &f) }, VQ_OK);
            wait_progress(h, |p| p.frames_processed >= p.frames_accepted);
            let mut o = VqrxOffer::zeroed();
            if unsafe { vqrx_pending_offer(h, &mut o) } == VQ_OK {
                assert_eq!(unsafe { vqrx_confirm(h, o.session_id.as_ptr()) }, VQ_OK);
            }
        }
        let p = wait_progress(h, |p| p.state == avant);
        assert_eq!(p.chunks_verified, 1);
        assert_eq!(p.flags & VQRX_PROGRESS_FINISHED, 0, "avant vqrx_finalize");
        if avant == VQRX_STATE_FINAL_VERIFY {
            std::thread::sleep(Duration::from_millis(300));
            assert_eq!(wait_progress(h, |_| true).state, VQRX_STATE_FINAL_VERIFY);
        }
        let mut r = VqrxResult::zeroed();
        assert_eq!(unsafe { vqrx_finalize(h, &mut r) }, VQ_OK);
        assert_eq!(r.status, VQRX_RESULT_PASS);
        let p = wait_progress(h, |_| true);
        assert_eq!(p.state, VQRX_STATE_COMPLETE);
        assert_ne!(p.flags & VQRX_PROGRESS_FINISHED, 0);
        assert_eq!(vqrx_destroy(h), VQ_OK);
    }
    // Rien reçu : le drapeau est posé quand même, l'état ne dit pas « reçu ».
    let dir = tempdir();
    let h = open(dir.path().to_str().unwrap(), "{}");
    assert_eq!(wait_progress(h, |_| true).flags & VQRX_PROGRESS_FINISHED, 0);
    let mut r = VqrxResult::zeroed();
    assert_eq!(unsafe { vqrx_finalize(h, &mut r) }, VQ_OK);
    assert_eq!(r.status, VQRX_RESULT_NOTHING_RECEIVED);
    let p = wait_progress(h, |_| true);
    assert_ne!(p.flags & VQRX_PROGRESS_FINISHED, 0);
    assert_eq!((p.state, p.chunks_verified), (VQRX_STATE_SEARCHING, 0));
    assert_eq!(vqrx_destroy(h), VQ_OK);
}
