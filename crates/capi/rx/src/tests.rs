//! Entrées invalides aux points d'entrée (pointeur nul, poignée inconnue, détruite ou inventée,
//! tampon trop court, chaîne non UTF-8, `struct_size` trop petit) : un code de la table, un
//! message, jamais un accès mémoire ni une panique qui traverse. Le transfert complet est essayé
//! par `tests/exemple_c.rs` (programme C) ; ici, la poignée vit sur un magasin temporaire.

#![allow(unsafe_code)]

use std::ffi::{c_char, CStr};
use std::ptr::{null, null_mut};

use vq_abi::status::*;

use crate::exports::*;
use crate::types::*;

fn last_error() -> String {
    let mut n = 0usize;
    let mut buf = vec![0 as c_char; 4096];
    let s = unsafe { vqrx_last_error_message(buf.as_mut_ptr(), buf.len(), &mut n) };
    assert_eq!(s, VQ_OK);
    unsafe { CStr::from_ptr(buf.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

fn config(root: &str, adv: &str) -> VqrxConfig {
    VqrxConfig {
        struct_size: std::mem::size_of::<VqrxConfig>() as u32,
        consent: VQRX_CONSENT_MANUAL,
        storage_root: root.as_ptr().cast(),
        storage_root_len: root.len(),
        disk_budget: 1 << 30,
        max_file_size: 0,
        expected_sha256: [0; 32],
        advanced_json: adv.as_ptr().cast(),
        advanced_json_len: adv.len(),
    }
}

fn open(root: &str) -> u64 {
    let c = config(root, "");
    let mut h = 0u64;
    assert_eq!(unsafe { vqrx_open(&c, &mut h) }, VQ_OK, "{}", last_error());
    assert!(h >= 1);
    h
}

fn frame(data: &[u8], w: u32, h: u32, stride: u32) -> VqrxFrame {
    VqrxFrame {
        struct_size: std::mem::size_of::<VqrxFrame>() as u32,
        present: 0,
        width: w,
        height: h,
        pixel_format: VQ_PIXEL_Y8,
        row_stride: stride,
        data: data.as_ptr(),
        len: data.len(),
        timestamp_ns: 0,
        frame_number: 0,
        dropped_before: 0,
    }
}

fn tempdir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("vqrx-capi-")
        .tempdir()
        .expect("dossier temporaire")
}

#[test]
fn version_and_abi_check() {
    assert_eq!(vqrx_abi_version(), (3 << 16) | 5);
    // Un hôte écrit pour la 3.0 à la 3.4 est accepté par la 3.5 ; une mineure future ne l'est pas.
    assert_eq!(vqrx_check_abi(3, 0), VQ_OK);
    assert_eq!(vqrx_check_abi(3, 1), VQ_OK);
    assert_eq!(vqrx_check_abi(3, 2), VQ_OK);
    assert_eq!(vqrx_check_abi(3, 3), VQ_OK);
    assert_eq!(vqrx_check_abi(3, 4), VQ_OK);
    assert_eq!(vqrx_check_abi(3, 5), VQ_OK);
    assert_eq!(vqrx_check_abi(3, 6), VQ_E_ABI_MISMATCH);
    assert_eq!(vqrx_check_abi(2, 0), VQ_E_ABI_MISMATCH);
    assert!(last_error().starts_with("[ABI_MISMATCH]"));
    // Identité en deux temps.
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
    let text = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_str().unwrap();
    let v: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(v["library"], "vorqalux_rx");
    assert_eq!(v["abi_major"], 3);
    assert_eq!(v["experimental"], true);
}

#[test]
fn last_error_reads_in_two_steps_without_being_replaced() {
    assert_eq!(vqrx_check_abi(9, 0), VQ_E_ABI_MISMATCH);
    let mut n = 0usize;
    assert_eq!(
        unsafe { vqrx_last_error_message(null_mut(), 0, &mut n) },
        VQ_E_BUFFER_TOO_SMALL
    );
    let mut buf = vec![0 as c_char; n];
    assert_eq!(
        unsafe { vqrx_last_error_message(buf.as_mut_ptr(), n, &mut n) },
        VQ_OK
    );
    let m = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_str().unwrap();
    assert!(m.starts_with("[ABI_MISMATCH]"), "{m}");
}

#[test]
fn unknown_stale_or_invented_handles_are_refused() {
    let mut p = VqrxProgressInfo::zeroed();
    for h in [0u64, 1 << 40, u64::MAX] {
        assert_eq!(unsafe { vqrx_progress(h, &mut p) }, VQ_E_INVALID_HANDLE);
        assert_eq!(vqrx_pause(h), VQ_E_INVALID_HANDLE);
        assert_eq!(vqrx_destroy(h), VQ_E_INVALID_HANDLE);
    }
    assert!(last_error().starts_with("[INVALID_HANDLE]"));
    let d = tempdir();
    let h = open(d.path().to_str().unwrap());
    assert_eq!(unsafe { vqrx_progress(h, &mut p) }, VQ_OK);
    assert_eq!(p.state, VQRX_STATE_SEARCHING);
    assert_eq!(
        p.struct_size as usize,
        std::mem::size_of::<VqrxProgressInfo>()
    );
    assert_eq!(vqrx_destroy(h), VQ_OK);
    // Détruite : refusée, jamais réutilisée.
    assert_eq!(unsafe { vqrx_progress(h, &mut p) }, VQ_E_INVALID_HANDLE);
    assert_eq!(vqrx_destroy(h), VQ_E_INVALID_HANDLE);
    let h2 = open(d.path().to_str().unwrap());
    assert!(h2 > h);
    assert_eq!(vqrx_destroy(h2), VQ_OK);
}

#[test]
fn null_pointers_short_structs_and_non_utf8_are_refused() {
    let d = tempdir();
    let root = d.path().to_str().unwrap().to_string();
    let mut h = 0u64;
    // Configuration nulle, sortie nulle, struct_size trop petit.
    assert_eq!(unsafe { vqrx_open(null(), &mut h) }, VQ_E_INVALID_ARGUMENT);
    let c = config(&root, "");
    assert_eq!(unsafe { vqrx_open(&c, null_mut()) }, VQ_E_INVALID_ARGUMENT);
    let short = VqrxConfig {
        struct_size: 8,
        ..c
    };
    assert_eq!(unsafe { vqrx_open(&short, &mut h) }, VQ_E_INVALID_ARGUMENT);
    assert!(last_error().contains("struct_size"));
    // Chemin non UTF-8 ; pointeur nul avec une longueur.
    let bad = [b'a', 0xFF, b'b'];
    let c2 = VqrxConfig {
        storage_root: bad.as_ptr().cast(),
        storage_root_len: 3,
        ..c
    };
    assert_eq!(unsafe { vqrx_open(&c2, &mut h) }, VQ_E_INVALID_ARGUMENT);
    assert!(last_error().contains("non UTF-8"));
    let c3 = VqrxConfig {
        storage_root: null(),
        storage_root_len: 5,
        ..c
    };
    assert_eq!(unsafe { vqrx_open(&c3, &mut h) }, VQ_E_INVALID_ARGUMENT);
    // Configuration refusée : budget nul, clé réservée, clé inconnue du runtime.
    let c4 = VqrxConfig {
        disk_budget: 0,
        ..c
    };
    assert_eq!(unsafe { vqrx_open(&c4, &mut h) }, VQ_E_INVALID_CONFIG);
    for adv in [r#"{"accept":"first"}"#, r#"{"champ_inconnu":1}"#] {
        let c5 = config(&root, adv);
        assert_eq!(
            unsafe { vqrx_open(&c5, &mut h) },
            VQ_E_INVALID_CONFIG,
            "{adv}"
        );
    }
    assert_eq!(h, 0, "aucune poignée rendue sur un refus");
    // Poignée vivante : sorties nulles, identifiant nul, image invalide.
    let h = open(&root);
    assert_eq!(
        unsafe { vqrx_progress(h, null_mut()) },
        VQ_E_INVALID_ARGUMENT
    );
    assert_eq!(
        unsafe { vqrx_pending_offer(h, null_mut()) },
        VQ_E_INVALID_ARGUMENT
    );
    assert_eq!(
        unsafe { vqrx_finalize(h, null_mut()) },
        VQ_E_INVALID_ARGUMENT
    );
    assert_eq!(unsafe { vqrx_confirm(h, null()) }, VQ_E_INVALID_ARGUMENT);
    assert_eq!(
        unsafe { vqrx_submit_frame(h, null()) },
        VQ_E_INVALID_ARGUMENT
    );
    let mut short_out = VqrxProgressInfo::zeroed();
    short_out.struct_size = 4;
    assert_eq!(
        unsafe { vqrx_progress(h, &mut short_out) },
        VQ_E_INVALID_ARGUMENT
    );
    assert_eq!(short_out.state, 0, "rien d'écrit");
    // Aucune offre : VQ_NO_EVENT ; identifiant inconnu : session inconnue.
    let mut o = VqrxOffer::zeroed();
    assert_eq!(unsafe { vqrx_pending_offer(h, &mut o) }, VQ_NO_EVENT);
    assert_eq!(
        unsafe { vqrx_confirm(h, [3u8; 32].as_ptr()) },
        VQ_E_UNKNOWN_SESSION
    );
    // Images : tampon trop court, format inconnu, dimensions nulles, pointeur nul.
    let px = vec![0u8; 100];
    let f = frame(&px, 16, 16, 16);
    assert_eq!(unsafe { vqrx_submit_frame(h, &f) }, VQ_E_BUFFER_TOO_SMALL);
    let f = VqrxFrame {
        pixel_format: VQ_PIXEL_Y8 + 6,
        ..frame(&px, 10, 10, 10)
    };
    assert_eq!(unsafe { vqrx_submit_frame(h, &f) }, VQ_E_INVALID_ARGUMENT);
    let f = frame(&px, 0, 10, 10);
    assert_eq!(unsafe { vqrx_submit_frame(h, &f) }, VQ_E_INVALID_ARGUMENT);
    let f = VqrxFrame {
        data: null(),
        ..frame(&px, 10, 10, 10)
    };
    assert_eq!(unsafe { vqrx_submit_frame(h, &f) }, VQ_E_INVALID_ARGUMENT);
    assert_eq!(
        unsafe { vqrx_submit_frame(h, &frame(&px, 10, 10, 10)) },
        VQ_OK
    );
    // Avant la finalisation : ni bilan ni chemin.
    let mut n = 0usize;
    assert_eq!(
        unsafe { vqrx_result_json(h, null_mut(), 0, &mut n) },
        VQ_E_INVALID_STATE
    );
    assert_eq!(
        unsafe { vqrx_final_path(h, null_mut(), 0, &mut n) },
        VQ_E_INVALID_STATE
    );
    // Deux poignées sur un même magasin : refus.
    let c = config(&root, "");
    let mut h2 = 0u64;
    assert_eq!(unsafe { vqrx_open(&c, &mut h2) }, VQ_E_STORE_IN_USE);
    // Finalisation sans rien reçu, deux fois : même résultat ; ensuite plus d'image.
    let mut r = VqrxResult::zeroed();
    assert_eq!(unsafe { vqrx_finalize(h, &mut r) }, VQ_OK);
    assert_eq!(r.status, VQRX_RESULT_NOTHING_RECEIVED);
    let mut r2 = VqrxResult::zeroed();
    assert_eq!(unsafe { vqrx_finalize(h, &mut r2) }, VQ_OK);
    assert_eq!(r, r2);
    assert_eq!(
        unsafe { vqrx_final_path(h, null_mut(), 0, &mut n) },
        VQ_E_NOT_COMPLETE
    );
    assert_eq!(
        unsafe { vqrx_submit_frame(h, &frame(&px, 10, 10, 10)) },
        VQ_E_CLOSED
    );
    assert_eq!(vqrx_destroy(h), VQ_OK);
}

#[test]
fn sessions_without_handle() {
    let d = tempdir();
    let root = d.path().to_str().unwrap();
    let mut n = 0usize;
    assert_eq!(
        unsafe { vqrx_sessions_json(root.as_ptr().cast(), root.len(), null_mut(), 0, &mut n) },
        VQ_E_BUFFER_TOO_SMALL
    );
    let mut buf = vec![0 as c_char; n];
    assert_eq!(
        unsafe {
            vqrx_sessions_json(
                root.as_ptr().cast(),
                root.len(),
                buf.as_mut_ptr(),
                n,
                &mut n,
            )
        },
        VQ_OK
    );
    let v: serde_json::Value =
        serde_json::from_str(unsafe { CStr::from_ptr(buf.as_ptr()) }.to_str().unwrap()).unwrap();
    assert_eq!(v["sessions"].as_array().map(Vec::len), Some(0));
    assert_eq!(
        unsafe { vqrx_delete_session(root.as_ptr().cast(), root.len(), [1u8; 32].as_ptr()) },
        VQ_E_UNKNOWN_SESSION
    );
    assert_eq!(
        unsafe { vqrx_delete_session(root.as_ptr().cast(), root.len(), null()) },
        VQ_E_INVALID_ARGUMENT
    );
    assert_eq!(
        unsafe { vqrx_sessions_json(null(), 0, null_mut(), 0, &mut n) },
        VQ_E_INVALID_ARGUMENT
    );
    // Magasin ouvert : suppression refusée.
    let h = open(root);
    assert_eq!(
        unsafe { vqrx_delete_session(root.as_ptr().cast(), root.len(), [1u8; 32].as_ptr()) },
        VQ_E_STORE_IN_USE
    );
    assert_eq!(vqrx_destroy(h), VQ_OK);
}

/// Une panique dans un appel ne traverse pas la frontière et ferme la poignée.
#[test]
fn a_panic_closes_the_handle() {
    let d = tempdir();
    let h = open(d.path().to_str().unwrap());
    let code = vq_capi::call(
        || -> vq_capi::Res<i32> {
            let _rx = crate::receiver::get(h)?;
            panic!("essai de panique")
        },
        || crate::receiver::poison(h),
    );
    assert_eq!(code, VQ_E_INTERNAL);
    assert!(last_error().contains("essai de panique"));
    let mut p = VqrxProgressInfo::zeroed();
    assert_eq!(unsafe { vqrx_progress(h, &mut p) }, VQ_E_CLOSED);
    assert_eq!(vqrx_destroy(h), VQ_OK, "la destruction reste permise");
}

/// Relecture MIG-10, C3 : poignées marquées par sens ; une poignée d'émission (même numéro) est
/// refusée par la réception.
#[test]
fn handles_of_the_other_direction_are_refused() {
    let d = tempdir();
    let h = open(d.path().to_str().unwrap());
    assert_eq!(h >> 56, 0x52, "poignée de réception marquée");
    let same_number_tx = (0x54u64 << 56) | (h & 0x00FF_FFFF_FFFF_FFFF);
    let mut p = VqrxProgressInfo::zeroed();
    assert_eq!(
        unsafe { vqrx_progress(same_number_tx, &mut p) },
        VQ_E_INVALID_HANDLE
    );
    assert_eq!(vqrx_destroy(same_number_tx), VQ_E_INVALID_HANDLE);
    assert_eq!(
        unsafe { vqrx_progress(h, &mut p) },
        VQ_OK,
        "la vraie reste ouverte"
    );
    assert_eq!(vqrx_destroy(h), VQ_OK);
}

/// Relecture MIG-10, C4 : une erreur interne sans panique ferme aussi la poignée (VQ_E_CLOSED
/// ensuite) ; la destruction reste permise.
#[test]
fn an_internal_error_closes_the_handle() {
    let d = tempdir();
    let h = open(d.path().to_str().unwrap());
    let code = crate::exports::on_handle(h, |_| {
        Err(vq_capi::Fail::new(VQ_E_INTERNAL, "[INTERNAL] essai"))
    });
    assert_eq!(code, VQ_E_INTERNAL);
    let mut p = VqrxProgressInfo::zeroed();
    assert_eq!(unsafe { vqrx_progress(h, &mut p) }, VQ_E_CLOSED);
    // Une autre erreur ne ferme pas : vérifiée sur une poignée neuve.
    assert_eq!(vqrx_destroy(h), VQ_OK);
    let h = open(d.path().to_str().unwrap());
    let code = crate::exports::on_handle(h, |_| Err(vq_capi::Fail::arg("essai")));
    assert_eq!(code, VQ_E_INVALID_ARGUMENT);
    assert_eq!(unsafe { vqrx_progress(h, &mut p) }, VQ_OK);
    assert_eq!(vqrx_destroy(h), VQ_OK);
}
