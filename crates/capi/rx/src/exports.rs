//! Points d'entrée `vqrx_*` de `vorqalux.h` (avec `jni_sdk`, seuls modules de la crate où
//! `unsafe` est permis) :
//! chacun lit ses arguments bruts par `vq_capi` (contrôles de nullité, de longueur, de
//! `struct_size` et d'UTF-8 avant toute vue), appelle une seule fonction du cœur
//! ([`crate::receiver`]) sous la garde anti-panique (`vq_capi::call`) et écrit ses sorties.
//! Les fonctions sont `unsafe extern "C"` : leur contrat (pointeurs valides pendant l'appel) est
//! celui de l'en-tête.

#![allow(unsafe_code)]
#![deny(unsafe_op_in_unsafe_fn)]

use std::ffi::c_char;

use facade::runtime::fast::FastFrame;
use vq_abi::status::*;
use vq_capi::{
    call, check_out, in_bytes, in_id, in_str, read_in, write_out, write_str, write_value, Fail,
};

use crate::receiver::{self as core, ABI, ABI_MAJOR, ABI_MINOR};
use crate::types::*;

// Règle `struct_size` (relecture MIG-10, C6) : taille minimale = taille de la version 3.0, qui est
// aujourd'hui celle des types ; le jour où un type grandit, sa constante doit rester la taille 3.0
// (valeur figée, ou taille d'un type `…V30` gardé à côté).
// SAFETY : `VqrxConfig` est `repr(C)`, `struct_size: u32` en tête, champs entiers, flottants,
// tableaux et pointeurs bruts (types.rs) : toute suite d'octets en est une valeur valide.
unsafe impl vq_capi::CStruct for VqrxConfig {
    const MIN_SIZE: usize = std::mem::size_of::<VqrxConfig>();
}
// SAFETY : `VqrxFrame` est `repr(C)`, `struct_size: u32` en tête, champs entiers, flottants,
// tableaux et pointeurs bruts (types.rs) : toute suite d'octets en est une valeur valide.
unsafe impl vq_capi::CStruct for VqrxFrame {
    const MIN_SIZE: usize = std::mem::size_of::<VqrxFrame>();
}
// SAFETY : `VqrxSourceConfig` est `repr(C)`, `struct_size: u32` en tête, champs entiers (types.rs) :
// toute suite d'octets en est une valeur valide. Taille minimale : celle de la 3.4, qui l'introduit.
unsafe impl vq_capi::CStruct for VqrxSourceConfig {
    const MIN_SIZE: usize = std::mem::size_of::<VqrxSourceConfig>();
}
// SAFETY : `VqrxObservation` est `repr(C)`, `struct_size: u32` en tête, champs entiers (types.rs) :
// toute suite d'octets en est une valeur valide. Taille minimale : celle de la 3.4, qui l'introduit.
unsafe impl vq_capi::CStruct for VqrxObservation {
    const MIN_SIZE: usize = std::mem::size_of::<VqrxObservation>();
}
// SAFETY : `VqrxOffer` est `repr(C)`, `struct_size: u32` en tête, champs entiers, flottants,
// tableaux et pointeurs bruts (types.rs) : toute suite d'octets en est une valeur valide.
unsafe impl vq_capi::CStruct for VqrxOffer {
    const MIN_SIZE: usize = std::mem::size_of::<VqrxOffer>();
}
// SAFETY : `VqrxProgressInfo` est `repr(C)`, `struct_size: u32` en tête, champs entiers, flottants,
// tableaux et pointeurs bruts (types.rs) : toute suite d'octets en est une valeur valide.
unsafe impl vq_capi::CStruct for VqrxProgressInfo {
    const MIN_SIZE: usize = std::mem::size_of::<VqrxProgressInfo>();
}
// SAFETY : `VqrxResult` est `repr(C)`, `struct_size: u32` en tête, champs entiers, flottants,
// tableaux et pointeurs bruts (types.rs) : toute suite d'octets en est une valeur valide.
unsafe impl vq_capi::CStruct for VqrxResult {
    const MIN_SIZE: usize = std::mem::size_of::<VqrxResult>();
}

/// Une erreur interne ou une panique ferme la poignée (`core::with`).
pub(crate) fn on_handle(h: u64, f: impl FnOnce(&core::Rx) -> vq_capi::Res<i32>) -> i32 {
    call(|| core::with(h, f), || core::poison(h))
}

#[unsafe(no_mangle)]
pub extern "C" fn vqrx_abi_version() -> u32 {
    ABI
}

#[unsafe(no_mangle)]
pub extern "C" fn vqrx_check_abi(major: u32, min_minor: u32) -> i32 {
    call(
        || {
            if vq_capi::abi_accepts(major, min_minor, ABI_MAJOR, ABI_MINOR) {
                Ok(VQ_OK)
            } else {
                Err(Fail::new(
                    VQ_E_ABI_MISMATCH,
                    format!(
                        "[ABI_MISMATCH] bibliothèque {ABI_MAJOR}.{ABI_MINOR}, demandé \
                         {major}.{min_minor} au moins"
                    ),
                ))
            }
        },
        || (),
    )
}

/// # Safety
/// `buf` : `cap` octets inscriptibles ou nul avec `cap == 0` ; `needed` : nul ou inscriptible.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqrx_last_error_message(
    buf: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> i32 {
    // Hors de `call` : un tampon trop petit ne doit pas remplacer le message qu'on lit (appel en
    // deux temps). `write_str` ne panique pas.
    let text = vq_abi::last_error();
    // SAFETY : contrat de la fonction (tampon et `needed`), transmis à `write_str`.
    match unsafe { write_str(&text, buf, cap, needed) } {
        Ok(code) => code,
        Err(e) => e.status,
    }
}

/// # Safety
/// Comme [`vqrx_last_error_message`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqrx_engine_info_json(
    buf: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> i32 {
    // SAFETY : contrat de la fonction, transmis à `write_str`.
    call(
        || unsafe { write_str(&core::engine_info_json(), buf, cap, needed) },
        || (),
    )
}

/// # Safety
/// `cfg` : nul ou `vqrx_config` lisible de `struct_size` octets, dont les chaînes désignent leurs
/// longueurs d'octets lisibles pendant l'appel ; `out` : nul ou inscriptible.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqrx_open(cfg: *const VqrxConfig, out: *mut u64) -> i32 {
    call(
        || {
            if out.is_null() {
                return Err(Fail::arg("out : pointeur nul"));
            }
            // SAFETY : contrat de la fonction pour `cfg` et ses chaînes.
            let c = unsafe { read_in(cfg, "vqrx_config") }?;
            let root = unsafe { in_str(c.storage_root, c.storage_root_len, "storage_root") }?;
            let adv = unsafe { in_str(c.advanced_json, c.advanced_json_len, "advanced_json") }?;
            let json = core::session_config(
                c.consent,
                c.disk_budget,
                c.max_file_size,
                c.expected_sha256,
                adv,
            )?;
            let h = core::open(root, &json)?;
            // SAFETY : `out` non nul, inscriptible (contrat).
            unsafe { write_value(out, h, "out") }?;
            Ok(VQ_OK)
        },
        || (),
    )
}

/// Image d'une `vqrx_frame`, contrôlée jusqu'au format ; le plan reste celui de l'appelant.
///
/// # Safety
/// `frame` : nul ou `vqrx_frame` lisible de `struct_size` octets, dont `data` désigne `len` octets
/// lisibles et non modifiés pendant `'a`.
unsafe fn in_frame<'a>(frame: *const VqrxFrame) -> vq_capi::Res<FastFrame<'a>> {
    // SAFETY : contrat de la fonction pour `frame`.
    let f = unsafe { read_in(frame, "vqrx_frame") }?;
    // Pas de pixel donné par le format : 1 (Y8), 2 (YUYV, ABI 3.1 : Y0 U Y1 V).
    let pixel_stride = core::pixel_stride(f.pixel_format, f.width)?;
    // SAFETY : contrat de la fonction pour le plan.
    let luma = unsafe { in_bytes(f.data, f.len, "data") }?;
    let has = |bit: u32| f.present & bit != 0;
    Ok(FastFrame {
        luma,
        width: f.width,
        height: f.height,
        row_stride: f.row_stride,
        pixel_stride,
        timestamp_ns: has(VQRX_FRAME_HAS_TIMESTAMP).then_some(f.timestamp_ns),
        frame_number: has(VQRX_FRAME_HAS_FRAME_NUMBER).then_some(f.frame_number),
        dropped_before: has(VQRX_FRAME_HAS_DROPPED_BEFORE).then_some(f.dropped_before),
    })
}

/// # Safety
/// `frame` : nul ou `vqrx_frame` lisible de `struct_size` octets, dont `data` désigne `len`
/// octets lisibles et non modifiés pendant l'appel.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqrx_submit_frame(h: u64, frame: *const VqrxFrame) -> i32 {
    on_handle(h, |rx| {
        // SAFETY : contrat de la fonction pour `frame` et son plan.
        let image = unsafe { in_frame(frame) }?;
        if image.pixel_stride == 1 {
            rx.submit(&image)
        } else {
            rx.submit_strided(&image)
        }
    })
}

/// # Safety
/// `out` : nul ou `vqrx_offer` inscriptible de `struct_size` octets.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqrx_pending_offer(h: u64, out: *mut VqrxOffer) -> i32 {
    on_handle(h, |rx| {
        if out.is_null() {
            return Err(Fail::arg("out : pointeur nul"));
        }
        match rx.pending_offer()? {
            Some((o, _)) => {
                // SAFETY : contrat de la fonction pour `out`.
                unsafe { write_out(out, o, "vqrx_offer") }?;
                Ok(VQ_OK)
            }
            None => Ok(VQ_NO_EVENT),
        }
    })
}

/// # Safety
/// `session_id` : nul ou 32 octets lisibles.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqrx_confirm(h: u64, session_id: *const u8) -> i32 {
    on_handle(h, |rx| {
        // SAFETY : contrat de la fonction pour `session_id`.
        let id = unsafe { in_id(session_id, "session_id") }?;
        rx.confirm(&id)?;
        Ok(VQ_OK)
    })
}

/// # Safety
/// `out` : nul ou `vqrx_progress` inscriptible de `struct_size` octets.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqrx_progress(h: u64, out: *mut VqrxProgressInfo) -> i32 {
    on_handle(h, |rx| {
        if out.is_null() {
            return Err(Fail::arg("out : pointeur nul"));
        }
        let p = rx.progress()?;
        // SAFETY : contrat de la fonction pour `out`.
        unsafe { write_out(out, p, "vqrx_progress") }?;
        Ok(VQ_OK)
    })
}

/// # Safety
/// Comme [`vqrx_last_error_message`] pour `buf`, `cap`, `needed`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqrx_snapshot_json(
    h: u64,
    buf: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> i32 {
    on_handle(h, |rx| {
        let text = rx.snapshot_json()?;
        // SAFETY : contrat de la fonction, transmis à `write_str`.
        unsafe { write_str(&text, buf, cap, needed) }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn vqrx_pause(h: u64) -> i32 {
    on_handle(h, |rx| rx.pause().map(|()| VQ_OK))
}

#[unsafe(no_mangle)]
pub extern "C" fn vqrx_resume(h: u64) -> i32 {
    on_handle(h, |rx| rx.resume().map(|()| VQ_OK))
}

/// # Safety
/// `out` : nul ou `vqrx_result` inscriptible de `struct_size` octets.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqrx_finalize(h: u64, out: *mut VqrxResult) -> i32 {
    on_handle(h, |rx| {
        // SAFETY : contrat de la fonction (sortie contrôlée avant la finalisation).
        unsafe { check_out(out, "vqrx_result") }?;
        let r = rx.finalize()?;
        // SAFETY : contrat de la fonction pour `out`.
        unsafe { write_out(out, r, "vqrx_result") }?;
        Ok(VQ_OK)
    })
}

/// # Safety
/// Comme [`vqrx_last_error_message`] pour `buf`, `cap`, `needed`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqrx_result_json(
    h: u64,
    buf: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> i32 {
    on_handle(h, |rx| {
        let text = rx.result_json()?;
        // SAFETY : contrat de la fonction, transmis à `write_str`.
        unsafe { write_str(&text, buf, cap, needed) }
    })
}

/// # Safety
/// Comme [`vqrx_last_error_message`] pour `buf`, `cap`, `needed`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqrx_final_path(
    h: u64,
    buf: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> i32 {
    on_handle(h, |rx| {
        let text = rx.final_path()?;
        // SAFETY : contrat de la fonction, transmis à `write_str`.
        unsafe { write_str(&text, buf, cap, needed) }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn vqrx_destroy(h: u64) -> i32 {
    call(|| core::destroy(h).map(|()| VQ_OK), || ())
}

/// # Safety
/// `storage_root` : `storage_root_len` octets lisibles (nul si 0) ; `buf`, `cap`, `needed` comme
/// [`vqrx_last_error_message`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqrx_sessions_json(
    storage_root: *const c_char,
    storage_root_len: usize,
    buf: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> i32 {
    call(
        || {
            // SAFETY : contrat de la fonction.
            let root = unsafe { in_str(storage_root, storage_root_len, "storage_root") }?;
            if root.is_empty() {
                return Err(Fail::arg("storage_root vide"));
            }
            let text = core::sessions_json(root)?;
            unsafe { write_str(&text, buf, cap, needed) }
        },
        || (),
    )
}

/// # Safety
/// `storage_root` : `storage_root_len` octets lisibles (nul si 0) ; `session_id` : 32 octets
/// lisibles.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqrx_delete_session(
    storage_root: *const c_char,
    storage_root_len: usize,
    session_id: *const u8,
) -> i32 {
    call(
        || {
            // SAFETY : contrat de la fonction.
            let root = unsafe { in_str(storage_root, storage_root_len, "storage_root") }?;
            if root.is_empty() {
                return Err(Fail::arg("storage_root vide"));
            }
            let id = unsafe { in_id(session_id, "session_id") }?;
            core::delete_session(root, &id)?;
            Ok(VQ_OK)
        },
        || (),
    )
}

/// ABI 3.4 : déclare une source (caméra) et démarre son pipeline si besoin (BLOQUANTE).
///
/// # Safety
/// `cfg` : nul ou `vqrx_source_config` lisible de `struct_size` octets.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqrx_declare_source(
    h: u64,
    source: u32,
    cfg: *const VqrxSourceConfig,
) -> i32 {
    on_handle(h, |rx| {
        let c = if cfg.is_null() {
            VqrxSourceConfig::zeroed()
        } else {
            // SAFETY : contrat de la fonction.
            unsafe { read_in(cfg, "vqrx_source_config") }?
        };
        rx.declare_source(source, &c)?;
        Ok(VQ_OK)
    })
}

/// ABI 3.4 : image d'une source, avec ses métadonnées facultatives.
///
/// # Safety
/// `frame` : comme [`vqrx_submit_frame`] ; `observation` : nul ou `vqrx_observation` lisible de
/// `struct_size` octets.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqrx_submit_source_frame(
    h: u64,
    source: u32,
    frame: *const VqrxFrame,
    observation: *const VqrxObservation,
) -> i32 {
    on_handle(h, |rx| {
        // SAFETY : contrat de la fonction pour `frame` et son plan.
        let image = unsafe { in_frame(frame) }?;
        let o = if observation.is_null() {
            None
        } else {
            // SAFETY : contrat de la fonction pour `observation`.
            Some(unsafe { read_in(observation, "vqrx_observation") }?)
        };
        rx.submit_source(source, &image, o.as_ref())
    })
}

/// ABI 3.4 : arrête une source (BLOQUANTE).
#[unsafe(no_mangle)]
pub extern "C" fn vqrx_stop_source(h: u64, source: u32) -> i32 {
    on_handle(h, |rx| rx.stop_source(source).map(|()| VQ_OK))
}

/// ABI 3.4 : état de l'appareil relevé par l'hôte.
///
/// # Safety
/// `device_json` : `device_json_len` octets lisibles (nul si 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqrx_set_device_state(
    h: u64,
    device_json: *const c_char,
    device_json_len: usize,
) -> i32 {
    on_handle(h, |rx| {
        // SAFETY : contrat de la fonction.
        let json = unsafe { in_str(device_json, device_json_len, "device_json") }?;
        rx.set_device_state(json)?;
        Ok(VQ_OK)
    })
}

/// ABI 3.4 : démarre la trace locale, bornée (écrit un fichier ; BLOQUANTE).
///
/// # Safety
/// `path` : `path_len` octets lisibles (nul si 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqrx_start_trace(
    h: u64,
    path: *const c_char,
    path_len: usize,
    max_bytes: u64,
) -> i32 {
    on_handle(h, |rx| {
        // SAFETY : contrat de la fonction.
        let path = unsafe { in_str(path, path_len, "path") }?;
        rx.start_trace(path, max_bytes)?;
        Ok(VQ_OK)
    })
}

/// ABI 3.4 : ferme la trace en cours et dit comment elle a fini (BLOQUANTE).
///
/// # Safety
/// `outcome` : nul ou inscriptible.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqrx_stop_trace(h: u64, outcome: *mut u32) -> i32 {
    on_handle(h, |rx| {
        let end = rx.stop_trace()?;
        if !outcome.is_null() {
            // SAFETY : `outcome` non nul, inscriptible (contrat).
            unsafe { write_value(outcome, end, "outcome") }?;
        }
        Ok(VQ_OK)
    })
}

/// ABI 3.1 : sens d'un fichier livré et vérifié (règle de l'ADR 0019, sans poignée), JSON
/// `vorqalux-delivered-1` de la fonction pure du cœur de réception.
///
/// # Safety
/// `name` : `name_len` octets lisibles (nul si 0) ; `data` : `len` octets lisibles et non
/// modifiés pendant l'appel (nul si 0) ; `buf`, `cap`, `needed` comme
/// [`vqrx_last_error_message`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqrx_classify_delivered(
    name: *const c_char,
    name_len: usize,
    data: *const u8,
    len: usize,
    buf: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> i32 {
    call(
        || {
            // SAFETY : contrat de la fonction.
            let name = unsafe { in_str(name, name_len, "name") }?;
            let bytes = unsafe { in_bytes(data, len, "data") }?;
            let text = core::classify_delivered_json(name, bytes);
            unsafe { write_str(&text, buf, cap, needed) }
        },
        || (),
    )
}
