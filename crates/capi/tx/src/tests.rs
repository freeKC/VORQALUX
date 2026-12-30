//! Entrées invalides aux points d'entrée d'émission (pointeur nul, poignée inconnue ou détruite,
//! tampon trop court, chaîne non UTF-8, `struct_size` trop petit, ordre des appels) et arrêt
//! immédiat : un code de la table, jamais un accès mémoire ni une panique qui traverse.

#![allow(unsafe_code)]

use std::ffi::{c_char, CStr};
use std::ptr::{null, null_mut};

use vq_abi::status::*;

use crate::exports::*;
use crate::types::*;

const SETTINGS: &str =
    r#"{"program":null,"code":1,"cell":2,"module":8,"render_threads":1,"initial_counter":77}"#;

fn last_error() -> String {
    let mut n = 0usize;
    let mut buf = vec![0 as c_char; 4096];
    assert_eq!(
        unsafe { vqtx_last_error_message(buf.as_mut_ptr(), buf.len(), &mut n) },
        VQ_OK
    );
    unsafe { CStr::from_ptr(buf.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

fn surface(w: u32, h: u32) -> VqtxSurface {
    VqtxSurface {
        struct_size: std::mem::size_of::<VqtxSurface>() as u32,
        width: w,
        height: h,
        reserved: 0,
        refresh_hz: 120.0,
        mode_hz: 0.0,
        label: null(),
        label_len: 0,
    }
}

fn prepared() -> VqtxPrepared {
    VqtxPrepared {
        struct_size: std::mem::size_of::<VqtxPrepared>() as u32,
        chunk_count: 0,
        file_size: 0,
        prepare_ms: 0,
        file_sha256: [0; 32],
        session_id: [0; 32],
    }
}

fn start_info() -> VqtxStartInfo {
    VqtxStartInfo {
        struct_size: std::mem::size_of::<VqtxStartInfo>() as u32,
        frame_width: 0,
        frame_height: 0,
        origin_x: 0,
        origin_y: 0,
        hold: 0,
        module: 0,
        reserved: 0,
        refresh_hz: 0.0,
        state_ms_effective: 0.0,
    }
}

fn create() -> u64 {
    let mut h = 0u64;
    assert_eq!(unsafe { vqtx_create(&mut h) }, VQ_OK);
    assert!(h >= 1);
    h
}

fn prepare(h: u64, data: &[u8]) -> VqtxPrepared {
    let mut p = prepared();
    let name = "essai.bin";
    assert_eq!(
        unsafe {
            vqtx_prepare_bytes(
                h,
                name.as_ptr().cast(),
                name.len(),
                data.as_ptr(),
                data.len(),
                &mut p,
            )
        },
        VQ_OK,
        "{}",
        last_error()
    );
    p
}

fn start(h: u64, w: u32, hh: u32) -> (i32, VqtxStartInfo) {
    let mut i = start_info();
    let s = surface(w, hh);
    let code = unsafe {
        vqtx_start(
            h,
            SETTINGS.as_ptr().cast(),
            SETTINGS.len(),
            &s,
            null(),
            0,
            &mut i,
        )
    };
    (code, i)
}

#[test]
fn version_and_identity() {
    assert_eq!(vqtx_abi_version(), (3 << 16) | 5);
    // Un hôte écrit pour la 3.0 à la 3.4 est accepté par la 3.5 ; une mineure future ne l'est pas.
    assert_eq!(vqtx_check_abi(3, 0), VQ_OK);
    assert_eq!(vqtx_check_abi(3, 1), VQ_OK);
    assert_eq!(vqtx_check_abi(3, 2), VQ_OK);
    assert_eq!(vqtx_check_abi(3, 3), VQ_OK);
    assert_eq!(vqtx_check_abi(3, 4), VQ_OK);
    assert_eq!(vqtx_check_abi(3, 5), VQ_OK);
    assert_eq!(vqtx_check_abi(3, 6), VQ_E_ABI_MISMATCH);
    assert_eq!(vqtx_check_abi(4, 0), VQ_E_ABI_MISMATCH);
    let mut n = 0usize;
    assert_eq!(
        unsafe { vqtx_engine_info_json(null_mut(), 0, &mut n) },
        VQ_E_BUFFER_TOO_SMALL
    );
    let mut buf = vec![0 as c_char; n];
    assert_eq!(
        unsafe { vqtx_engine_info_json(buf.as_mut_ptr(), n, &mut n) },
        VQ_OK
    );
    let v: serde_json::Value =
        serde_json::from_str(unsafe { CStr::from_ptr(buf.as_ptr()) }.to_str().unwrap()).unwrap();
    assert_eq!(v["library"], "vorqalux_tx");
    assert_eq!(v["experimental"], true);
    // ABI 3.1 : profile_details ajouté, profiles et les autres champs de la 3.0 gardés.
    let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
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
        "txlog_format",
        "clock",
        "profile_details",
    ];
    want.sort_unstable();
    assert_eq!(keys, want);
    assert_eq!(v["abi_major"], 3);
    assert_eq!(v["abi_minor"], 5);
    assert_eq!(v["direction"], "tx");
    assert_eq!(v["profiles"], serde_json::json!(["FF1"]));
    assert_eq!(
        v["profile_details"],
        serde_json::json!([{"id": "FF1", "revision": "H", "banner_version": 0xF1}])
    );
    assert_eq!(
        v["profile_details"][0]["banner_version"],
        facade::ff1::VERSION
    );
}

#[test]
fn invalid_handles_pointers_and_strings_are_refused() {
    let mut p = prepared();
    let mut o = 0u32;
    for h in [0u64, 1 << 41, u64::MAX] {
        assert_eq!(unsafe { vqtx_commit(h, &mut o) }, VQ_E_INVALID_HANDLE);
        assert_eq!(vqtx_halt(h), VQ_E_INVALID_HANDLE);
        assert_eq!(vqtx_destroy(h), VQ_E_INVALID_HANDLE);
    }
    assert_eq!(unsafe { vqtx_create(null_mut()) }, VQ_E_INVALID_ARGUMENT);
    let h = create();
    // Chemin non UTF-8, pointeur nul avec longueur, chemin vide, sortie nulle, struct_size court.
    let bad = [b'f', 0xFE, b'x'];
    assert_eq!(
        unsafe { vqtx_prepare_file(h, bad.as_ptr().cast(), 3, &mut p) },
        VQ_E_INVALID_ARGUMENT
    );
    assert!(last_error().contains("non UTF-8"));
    assert_eq!(
        unsafe { vqtx_prepare_file(h, null(), 4, &mut p) },
        VQ_E_INVALID_ARGUMENT
    );
    assert_eq!(
        unsafe { vqtx_prepare_file(h, null(), 0, &mut p) },
        VQ_E_INVALID_ARGUMENT
    );
    let path = "absent.bin";
    assert_eq!(
        unsafe { vqtx_prepare_file(h, path.as_ptr().cast(), path.len(), null_mut()) },
        VQ_E_INVALID_ARGUMENT
    );
    let mut short = prepared();
    short.struct_size = 12;
    let data = vec![5u8; 1000];
    assert_eq!(
        unsafe {
            vqtx_prepare_bytes(
                h,
                "a".as_ptr().cast(),
                1,
                data.as_ptr(),
                data.len(),
                &mut short,
            )
        },
        VQ_E_INVALID_ARGUMENT
    );
    // Fichier absent : erreur d'entrée-sortie, la poignée reste utilisable.
    assert_eq!(
        unsafe { vqtx_prepare_file(h, path.as_ptr().cast(), path.len(), &mut p) },
        VQ_E_IO,
        "{}",
        last_error()
    );
    // Ordre : ni état, ni rafraîchissement, ni bilan avant le démarrage.
    let mut px = vec![0u8; 16];
    assert_eq!(
        unsafe { vqtx_stage(h, px.as_mut_ptr(), px.len(), VQ_PIXEL_Y8, 0, &mut o) },
        VQ_E_INVALID_STATE
    );
    assert_eq!(unsafe { vqtx_on_vsync(h, 1, &mut o) }, VQ_E_INVALID_STATE);
    let mut n = 0usize;
    assert_eq!(
        unsafe { vqtx_finish_json(h, null(), 0, null_mut(), 0, &mut n) },
        VQ_E_INVALID_STATE
    );
    assert_eq!(
        unsafe { vqtx_start_json(h, null_mut(), 0, &mut n) },
        VQ_E_INVALID_STATE
    );
    assert_eq!(start(h, 1280, 800).0, VQ_E_INVALID_STATE, "non préparé");
    assert_eq!(vqtx_destroy(h), VQ_OK);
    assert_eq!(vqtx_destroy(h), VQ_E_INVALID_HANDLE);
}

#[test]
fn stage_commit_vsync_then_immediate_halt() {
    let h = create();
    let data: Vec<u8> = (0..50_000u32).map(|i| (i * 7 + 3) as u8).collect();
    let p = prepare(h, &data);
    assert_eq!(p.file_size, 50_000);
    assert_eq!(p.chunk_count, 1);
    // Zone trop petite : refus, la préparation reste.
    assert_eq!(start(h, 100, 100).0, VQ_E_INVALID_ARGUMENT);
    // Surface à struct_size court, réglages non UTF-8 : refus.
    let mut i = start_info();
    let mut s = surface(1280, 800);
    s.struct_size = 8;
    assert_eq!(
        unsafe { vqtx_start(h, null(), 0, &s, null(), 0, &mut i) },
        VQ_E_INVALID_ARGUMENT
    );
    let bad = [b'{', 0xFF];
    let s = surface(1280, 800);
    assert_eq!(
        unsafe { vqtx_start(h, bad.as_ptr().cast(), 2, &s, null(), 0, &mut i) },
        VQ_E_INVALID_ARGUMENT
    );
    let (code, info) = start(h, 1280, 800);
    assert_eq!(code, VQ_OK, "{}", last_error());
    assert_eq!(
        (info.frame_width, info.frame_height, info.hold),
        (1280, 800, 6)
    );
    let mut o = 0u32;
    // Tampon trop court, format inconnu, sortie nulle.
    let mut small = vec![0u8; 1000];
    assert_eq!(
        unsafe { vqtx_stage(h, small.as_mut_ptr(), small.len(), VQ_PIXEL_Y8, 0, &mut o) },
        VQ_E_BUFFER_TOO_SMALL
    );
    let len = (info.frame_width * info.frame_height) as usize;
    let mut buf = vec![0u8; len * 4];
    assert_eq!(
        unsafe { vqtx_stage(h, buf.as_mut_ptr(), len, 3, 0, &mut o) },
        VQ_E_INVALID_ARGUMENT
    );
    assert_eq!(
        unsafe { vqtx_stage(h, buf.as_mut_ptr(), len, VQ_PIXEL_Y8, 0, null_mut()) },
        VQ_E_INVALID_ARGUMENT
    );
    assert_eq!(
        unsafe { vqtx_stage(h, null_mut(), len, VQ_PIXEL_Y8, 0, &mut o) },
        VQ_E_INVALID_ARGUMENT
    );
    // Rien d'écrit : pas encore d'état.
    assert_eq!(unsafe { vqtx_on_vsync(h, 10, &mut o) }, VQ_OK);
    assert_eq!(o, VQTX_VSYNC_NOT_STARTED);
    // Un état écrit (RGBA), rendu montrable, montré.
    assert_eq!(
        unsafe {
            vqtx_stage(
                h,
                buf.as_mut_ptr(),
                buf.len(),
                VQ_PIXEL_RGBA8,
                60_000,
                &mut o,
            )
        },
        VQ_OK
    );
    assert_eq!(o, VQTX_STAGE_STAGED);
    assert!(buf
        .chunks_exact(4)
        .all(|p| p[0] == p[1] && p[1] == p[2] && p[3] == 255));
    let mut c = 0u32;
    assert_eq!(unsafe { vqtx_commit(h, &mut c) }, VQ_OK);
    assert_eq!(c, 1);
    assert_eq!(unsafe { vqtx_on_vsync(h, 20, &mut o) }, VQ_OK);
    assert_eq!(o, VQTX_VSYNC_SHOW);
    // Arrêt immédiat depuis un autre fil : plus rien n'est écrit ni montré.
    std::thread::spawn(move || assert_eq!(vqtx_halt(h), VQ_OK))
        .join()
        .unwrap();
    buf.fill(0xAB);
    assert_eq!(
        unsafe { vqtx_stage(h, buf.as_mut_ptr(), buf.len(), VQ_PIXEL_Y8, 0, &mut o) },
        VQ_OK
    );
    assert_eq!(o, VQTX_STAGE_STOPPED);
    assert!(
        buf.iter().all(|&b| b == 0xAB),
        "tampon intact après l'arrêt"
    );
    assert_eq!(unsafe { vqtx_on_vsync(h, 30, &mut o) }, VQ_OK);
    assert_eq!(o, VQTX_VSYNC_STOPPED);
    // Bilan en deux temps, deux fois le même.
    let by = "essai";
    let mut n = 0usize;
    assert_eq!(
        unsafe { vqtx_finish_json(h, by.as_ptr().cast(), by.len(), null_mut(), 0, &mut n) },
        VQ_E_BUFFER_TOO_SMALL
    );
    let mut out = vec![0 as c_char; n];
    assert_eq!(
        unsafe { vqtx_finish_json(h, by.as_ptr().cast(), by.len(), out.as_mut_ptr(), n, &mut n) },
        VQ_OK
    );
    let r: serde_json::Value =
        serde_json::from_str(unsafe { CStr::from_ptr(out.as_ptr()) }.to_str().unwrap()).unwrap();
    assert_eq!(r["states_shown"], 1);
    assert_eq!(r["stopped_by"], "essai");
    // Base de l'horloge dite dans le bilan (R10) ; l'ancre est globale au processus d'essai.
    let anchor = r["clock_anchor"].as_str().unwrap();
    assert!(
        anchor.starts_with("hôte") || anchor.starts_with("base 0"),
        "{anchor}"
    );
    assert_eq!(r["nature"], crate::sender::NATURE);
    assert_eq!(vqtx_destroy(h), VQ_OK);
}

#[test]
fn preview_without_handle() {
    let s = surface(1280, 800);
    let mut n = 0usize;
    assert_eq!(
        unsafe {
            vqtx_preview_json(
                SETTINGS.as_ptr().cast(),
                SETTINGS.len(),
                &s,
                null_mut(),
                0,
                &mut n,
            )
        },
        VQ_E_BUFFER_TOO_SMALL
    );
    let mut buf = vec![0 as c_char; n];
    assert_eq!(
        unsafe {
            vqtx_preview_json(
                SETTINGS.as_ptr().cast(),
                SETTINGS.len(),
                &s,
                buf.as_mut_ptr(),
                n,
                &mut n,
            )
        },
        VQ_OK
    );
    let v: serde_json::Value =
        serde_json::from_str(unsafe { CStr::from_ptr(buf.as_ptr()) }.to_str().unwrap()).unwrap();
    assert_eq!(v["ok"], true);
    assert_eq!(v["fit"]["frame_width"], 1280);
    // Zone trop petite : réponse ok = false, pas une erreur.
    let s = surface(50, 50);
    let mut buf = vec![0 as c_char; 4096];
    assert_eq!(
        unsafe { vqtx_preview_json(null(), 0, &s, buf.as_mut_ptr(), buf.len(), &mut n) },
        VQ_OK
    );
    let v: serde_json::Value =
        serde_json::from_str(unsafe { CStr::from_ptr(buf.as_ptr()) }.to_str().unwrap()).unwrap();
    assert_eq!(v["ok"], false);
    assert_eq!(
        unsafe { vqtx_preview_json(null(), 0, null(), buf.as_mut_ptr(), buf.len(), &mut n) },
        VQ_E_INVALID_ARGUMENT
    );
}

/// Une panique pendant un appel ferme la poignée et arrête l'émission ; `vqtx_halt` et la
/// destruction restent permis.
#[test]
fn a_panic_closes_the_handle() {
    let h = create();
    let code = vq_capi::call(
        || -> vq_capi::Res<i32> {
            let _t = crate::sender::get(h)?;
            panic!("essai de panique")
        },
        || crate::sender::poison(h),
    );
    assert_eq!(code, VQ_E_INTERNAL);
    let mut o = 0u32;
    assert_eq!(unsafe { vqtx_commit(h, &mut o) }, VQ_E_CLOSED);
    assert_eq!(vqtx_halt(h), VQ_OK);
    assert_eq!(vqtx_destroy(h), VQ_OK);
}

/// Relecture MIG-10, C3 : poignées marquées par sens ; une poignée de réception (même numéro) est
/// refusée par l'émission.
#[test]
fn handles_of_the_other_direction_are_refused() {
    let h = create();
    assert_eq!(h >> 56, 0x54, "poignée d'émission marquée");
    let same_number_rx = (0x52u64 << 56) | (h & 0x00FF_FFFF_FFFF_FFFF);
    let mut o = 0u32;
    assert_eq!(
        unsafe { vqtx_commit(same_number_rx, &mut o) },
        VQ_E_INVALID_HANDLE
    );
    assert_eq!(vqtx_halt(same_number_rx), VQ_E_INVALID_HANDLE);
    assert_eq!(vqtx_destroy(same_number_rx), VQ_E_INVALID_HANDLE);
    assert_eq!(vqtx_destroy(h), VQ_OK);
}

/// Relecture MIG-10, C4 : une erreur interne sans panique ferme la poignée et arrête l'émission ;
/// `vqtx_halt` et la destruction restent permis.
#[test]
fn an_internal_error_closes_the_handle() {
    let h = create();
    let code = crate::exports::on_handle(h, |_| {
        Err(vq_capi::Fail::new(VQ_E_INTERNAL, "[INTERNAL] essai"))
    });
    assert_eq!(code, VQ_E_INTERNAL);
    let mut o = 0u32;
    assert_eq!(unsafe { vqtx_commit(h, &mut o) }, VQ_E_CLOSED);
    assert_eq!(vqtx_halt(h), VQ_OK);
    assert_eq!(vqtx_destroy(h), VQ_OK);
}

/// Relecture MIG-10, C6 : champ `reserved` exigé nul ; `vqtx_surface` d'une version plus récente
/// (octets en plus nuls) admise ; sortie `vqtx_start_info` plus grande : taille connue écrite.
#[test]
fn reserved_must_be_zero_and_larger_structs_are_accepted() {
    let mut buf = vec![0 as c_char; 4096];
    let mut n = 0usize;
    let mut s = surface(1280, 800);
    s.reserved = 1;
    assert_eq!(
        unsafe {
            vqtx_preview_json(
                SETTINGS.as_ptr().cast(),
                SETTINGS.len(),
                &s,
                buf.as_mut_ptr(),
                buf.len(),
                &mut n,
            )
        },
        VQ_E_INVALID_ARGUMENT
    );
    assert!(last_error().contains("reserved"));
    #[repr(C)]
    struct Bigger {
        s: VqtxSurface,
        extra: [u64; 2],
    }
    let mut big = Bigger {
        s: surface(1280, 800),
        extra: [0; 2],
    };
    big.s.struct_size = std::mem::size_of::<Bigger>() as u32;
    assert_eq!(
        unsafe {
            vqtx_preview_json(
                SETTINGS.as_ptr().cast(),
                SETTINGS.len(),
                &big.s,
                buf.as_mut_ptr(),
                buf.len(),
                &mut n,
            )
        },
        VQ_OK
    );
    big.extra[1] = 5;
    assert_eq!(
        unsafe {
            vqtx_preview_json(
                SETTINGS.as_ptr().cast(),
                SETTINGS.len(),
                &big.s,
                buf.as_mut_ptr(),
                buf.len(),
                &mut n,
            )
        },
        VQ_E_INVALID_ARGUMENT
    );
    // Sortie plus grande : la bibliothèque écrit sa taille et la dit dans struct_size.
    let h = create();
    prepare(h, &[9u8; 30_000]);
    #[repr(C)]
    struct BiggerInfo {
        i: VqtxStartInfo,
        extra: u64,
    }
    let mut out = BiggerInfo {
        i: start_info(),
        extra: 0xABCD,
    };
    out.i.struct_size = std::mem::size_of::<BiggerInfo>() as u32;
    let s = surface(1280, 800);
    assert_eq!(
        unsafe {
            vqtx_start(
                h,
                SETTINGS.as_ptr().cast(),
                SETTINGS.len(),
                &s,
                null(),
                0,
                &mut out.i,
            )
        },
        VQ_OK
    );
    assert_eq!(
        out.i.struct_size as usize,
        std::mem::size_of::<VqtxStartInfo>()
    );
    assert_eq!(out.i.frame_width, 1280);
    assert_eq!(out.extra, 0xABCD, "octets de l'hôte au-delà non touchés");
    assert_eq!(vqtx_halt(h), VQ_OK);
    assert_eq!(vqtx_destroy(h), VQ_OK);
}

/// Relecture MIG-10, R5 : `vqtx_halt` depuis un autre fil PENDANT un `vqtx_stage` bloqué (attente
/// d'un état du pré-calcul, délai de 60 s) : l'appel en cours rend `VQTX_STAGE_STOPPED` en
/// quelques millisecondes, sans écrire le tampon, et les appels suivants aussi. Le fil d'arrêt
/// n'agit qu'après avoir VU un appel en cours depuis au moins 5 ms (un appel réellement bloqué).
#[test]
fn halt_interrupts_a_blocked_stage_from_another_thread() {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    let h = create();
    let data: Vec<u8> = (0..4_000_000u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    prepare(h, &data);
    let (code, info) = start(h, 1920, 1080);
    assert_eq!(code, VQ_OK, "{}", last_error());
    let len = (info.frame_width * info.frame_height) as usize;
    let base = Instant::now();
    // Début de l'appel en cours (µs depuis `base`, + 1), 0 hors appel.
    let in_call = Arc::new(AtomicU64::new(0));
    let flag = Arc::clone(&in_call);
    let stager = std::thread::spawn(move || {
        let mut buf = vec![0u8; len];
        let mut t = 1_000_000_000u64;
        let mut staged = 0u32;
        loop {
            buf.fill(0xCD);
            let mut o = 0u32;
            flag.store(base.elapsed().as_micros() as u64 + 1, Ordering::SeqCst);
            let start = Instant::now();
            let code =
                unsafe { vqtx_stage(h, buf.as_mut_ptr(), buf.len(), VQ_PIXEL_Y8, 60_000, &mut o) };
            let took = start.elapsed();
            flag.store(0, Ordering::SeqCst);
            assert_eq!(code, VQ_OK, "{}", last_error());
            match o {
                VQTX_STAGE_STAGED => {
                    staged += 1;
                    let mut c = 0u32;
                    assert_eq!(unsafe { vqtx_commit(h, &mut c) }, VQ_OK);
                }
                VQTX_STAGE_STOPPED => {
                    assert!(buf.iter().all(|&b| b == 0xCD), "tampon écrit après l'arrêt");
                    return (staged, took);
                }
                VQTX_STAGE_BUSY | VQTX_STAGE_NOT_READY => {}
                other => panic!("issue {other}"),
            }
            let mut v = 0u32;
            assert_eq!(unsafe { vqtx_on_vsync(h, t, &mut v) }, VQ_OK);
            t += 8_333_333;
        }
    });
    // Attendre un appel en cours depuis au moins 5 ms, puis arrêter.
    let limit = Instant::now() + Duration::from_secs(30);
    let blocked_for = loop {
        let s = in_call.load(Ordering::SeqCst);
        if s != 0 {
            let age = base.elapsed().as_micros() as u64 + 1 - s;
            if age >= 5_000 {
                break Duration::from_micros(age);
            }
        }
        assert!(
            Instant::now() < limit,
            "aucun vqtx_stage bloqué observé en 30 s"
        );
        std::thread::sleep(Duration::from_micros(200));
    };
    let halted_at = Instant::now();
    assert_eq!(vqtx_halt(h), VQ_OK);
    let (staged, last_call) = stager.join().unwrap();
    let after_halt = halted_at.elapsed();
    assert!(
        after_halt < Duration::from_millis(500),
        "vqtx_stage rendu {after_halt:?} après vqtx_halt"
    );
    assert!(
        last_call >= blocked_for,
        "l'appel interrompu est celui vu bloqué ({last_call:?} >= {blocked_for:?})"
    );
    eprintln!(
        "R5 : {staged} états écrits ; appel bloqué {blocked_for:?} avant l'arrêt, rendu STOPPED \
         {after_halt:?} après"
    );
    let mut o = 0u32;
    let mut buf = vec![0u8; len];
    assert_eq!(
        unsafe { vqtx_stage(h, buf.as_mut_ptr(), buf.len(), VQ_PIXEL_Y8, 60_000, &mut o) },
        VQ_OK
    );
    assert_eq!(o, VQTX_STAGE_STOPPED);
    assert_eq!(vqtx_destroy(h), VQ_OK);
}
