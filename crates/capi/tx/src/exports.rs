//! Points d'entrée `vqtx_*` de `vorqalux.h` (avec `jni_sdk`, seuls modules de la crate où
//! `unsafe` est permis) :
//! lecture des arguments bruts par `vq_capi` (nullité, longueur, `struct_size`, UTF-8 contrôlés
//! avant toute vue), un appel du cœur ([`crate::sender`]) sous la garde anti-panique, écriture des
//! sorties. Fonctions `unsafe extern "C"` : leur contrat est celui de l'en-tête.

#![allow(unsafe_code)]
#![deny(unsafe_op_in_unsafe_fn)]

use std::ffi::c_char;

use vq_abi::status::*;
use vq_capi::{
    call, check_out, in_bytes, in_str, read_in, write_out, write_str, write_value, Fail, Res,
};

use crate::sender::{self as core, ABI, ABI_MAJOR, ABI_MINOR};
use crate::types::*;

// Règle `struct_size` (relecture MIG-10, C6) : taille minimale = taille de la version 3.0, qui est
// aujourd'hui celle des types ; le jour où un type grandit, sa constante doit rester la taille 3.0
// (valeur figée, ou taille d'un type `…V30` gardé à côté).
// SAFETY : `VqtxPrepared` est `repr(C)`, `struct_size: u32` en tête, champs entiers, flottants,
// tableaux et pointeurs bruts (types.rs) : toute suite d'octets en est une valeur valide.
unsafe impl vq_capi::CStruct for VqtxPrepared {
    const MIN_SIZE: usize = std::mem::size_of::<VqtxPrepared>();
}
// SAFETY : `VqtxSurface` est `repr(C)`, `struct_size: u32` en tête, champs entiers, flottants,
// tableaux et pointeurs bruts (types.rs) : toute suite d'octets en est une valeur valide.
unsafe impl vq_capi::CStruct for VqtxSurface {
    const MIN_SIZE: usize = std::mem::size_of::<VqtxSurface>();
}
// SAFETY : `VqtxStartInfo` est `repr(C)`, `struct_size: u32` en tête, champs entiers, flottants,
// tableaux et pointeurs bruts (types.rs) : toute suite d'octets en est une valeur valide.
unsafe impl vq_capi::CStruct for VqtxStartInfo {
    const MIN_SIZE: usize = std::mem::size_of::<VqtxStartInfo>();
}

/// Une erreur interne ou une panique ferme la poignée (`core::with`).
pub(crate) fn on_handle(h: u64, f: impl FnOnce(&core::Tx) -> Res<i32>) -> i32 {
    call(|| core::with(h, f), || core::poison(h))
}

/// Zone lue d'une `vqtx_surface`, en JSON du moteur.
///
/// # Safety
/// `surface` : nul ou `vqtx_surface` lisible de `struct_size` octets, dont `label` désigne
/// `label_len` octets lisibles pendant l'appel.
unsafe fn surface_json(surface: *const VqtxSurface) -> Res<String> {
    // SAFETY : contrat de la fonction.
    let s = unsafe { read_in(surface, "vqtx_surface") }?;
    if s.reserved != 0 {
        return Err(Fail::arg("vqtx_surface.reserved doit valoir 0"));
    }
    let label = unsafe { in_str(s.label, s.label_len, "label") }?;
    core::screen_json(s.width, s.height, s.refresh_hz, s.mode_hz, label)
}

#[unsafe(no_mangle)]
pub extern "C" fn vqtx_abi_version() -> u32 {
    ABI
}

#[unsafe(no_mangle)]
pub extern "C" fn vqtx_check_abi(major: u32, min_minor: u32) -> i32 {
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
pub unsafe extern "C" fn vqtx_last_error_message(
    buf: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> i32 {
    // Hors de `call` : un tampon trop petit ne remplace pas le message lu (appel en deux temps).
    let text = vq_abi::last_error();
    // SAFETY : contrat de la fonction, transmis à `write_str`.
    match unsafe { write_str(&text, buf, cap, needed) } {
        Ok(code) => code,
        Err(e) => e.status,
    }
}

/// # Safety
/// Comme [`vqtx_last_error_message`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqtx_engine_info_json(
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

#[unsafe(no_mangle)]
pub extern "C" fn vqtx_set_clock_anchor(host_now_ns: u64) -> i32 {
    call(
        || {
            Ok(if core::set_clock_anchor(host_now_ns) {
                VQ_OK
            } else {
                VQ_NO_EVENT
            })
        },
        || (),
    )
}

/// # Safety
/// `out` : nul ou inscriptible.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqtx_create(out: *mut u64) -> i32 {
    call(
        || {
            if out.is_null() {
                return Err(Fail::arg("out : pointeur nul"));
            }
            let h = core::create()?;
            // SAFETY : `out` non nul, inscriptible (contrat).
            unsafe { write_value(out, h, "out") }?;
            Ok(VQ_OK)
        },
        || (),
    )
}

/// # Safety
/// `path` : `path_len` octets lisibles ; `out` : nul ou `vqtx_prepared` inscriptible de
/// `struct_size` octets.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqtx_prepare_file(
    h: u64,
    path: *const c_char,
    path_len: usize,
    out: *mut VqtxPrepared,
) -> i32 {
    on_handle(h, |tx| {
        // SAFETY : contrat de la fonction (sortie contrôlée avant la préparation).
        unsafe { check_out(out, "vqtx_prepared") }?;
        let p = unsafe { in_str(path, path_len, "path") }?;
        let info = tx.prepare_file(p)?;
        unsafe { write_out(out, info, "vqtx_prepared") }?;
        Ok(VQ_OK)
    })
}

/// # Safety
/// `name` : `name_len` octets lisibles ; `data` : `len` octets lisibles pendant l'appel (copiés) ;
/// `out` comme [`vqtx_prepare_file`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqtx_prepare_bytes(
    h: u64,
    name: *const c_char,
    name_len: usize,
    data: *const u8,
    len: usize,
    out: *mut VqtxPrepared,
) -> i32 {
    on_handle(h, |tx| {
        // SAFETY : contrat de la fonction (sortie contrôlée avant la préparation).
        unsafe { check_out(out, "vqtx_prepared") }?;
        let n = unsafe { in_str(name, name_len, "name") }?;
        let d = unsafe { in_bytes(data, len, "data") }?;
        let info = tx.prepare_bytes(n, d)?;
        unsafe { write_out(out, info, "vqtx_prepared") }?;
        Ok(VQ_OK)
    })
}

/// # Safety
/// `done`, `total` : nuls ou inscriptibles.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqtx_prepare_progress(h: u64, done: *mut u64, total: *mut u64) -> i32 {
    on_handle(h, |tx| {
        let (d, t) = tx.progress();
        // SAFETY : contrat de la fonction.
        unsafe { write_value(done, d, "done") }?;
        unsafe { write_value(total, t, "total") }?;
        Ok(VQ_OK)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn vqtx_cancel(h: u64) -> i32 {
    on_handle(h, |tx| {
        tx.cancel();
        Ok(VQ_OK)
    })
}

/// # Safety
/// `settings_json` : `settings_len` octets lisibles (nul si 0) ; `surface` comme dans
/// [`vqtx_start`] ; `buf`, `cap`, `needed` comme [`vqtx_last_error_message`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqtx_preview_json(
    settings_json: *const c_char,
    settings_len: usize,
    surface: *const VqtxSurface,
    buf: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> i32 {
    call(
        || {
            // SAFETY : contrat de la fonction.
            let settings = unsafe { in_str(settings_json, settings_len, "settings_json") }?;
            let screen = unsafe { surface_json(surface) }?;
            let text = core::preview_json(settings, &screen)?;
            unsafe { write_str(&text, buf, cap, needed) }
        },
        || (),
    )
}

/// # Safety
/// `settings_json`, `txlog_path` : leurs longueurs d'octets lisibles (nuls si 0) ; `surface` :
/// nul ou `vqtx_surface` lisible de `struct_size` octets ; `out` : nul ou `vqtx_start_info`
/// inscriptible de `struct_size` octets.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqtx_start(
    h: u64,
    settings_json: *const c_char,
    settings_len: usize,
    surface: *const VqtxSurface,
    txlog_path: *const c_char,
    txlog_path_len: usize,
    out: *mut VqtxStartInfo,
) -> i32 {
    on_handle(h, |tx| {
        // SAFETY : contrat de la fonction (sortie contrôlée avant le démarrage).
        unsafe { check_out(out, "vqtx_start_info") }?;
        let settings = unsafe { in_str(settings_json, settings_len, "settings_json") }?;
        let screen = unsafe { surface_json(surface) }?;
        let log = unsafe { in_str(txlog_path, txlog_path_len, "txlog_path") }?;
        let info = tx.start(settings, &screen, (!log.is_empty()).then_some(log))?;
        unsafe { write_out(out, info, "vqtx_start_info") }?;
        Ok(VQ_OK)
    })
}

/// # Safety
/// Comme [`vqtx_last_error_message`] pour `buf`, `cap`, `needed`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqtx_start_json(
    h: u64,
    buf: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> i32 {
    on_handle(h, |tx| {
        let text = tx.start_json()?;
        // SAFETY : contrat de la fonction, transmis à `write_str`.
        unsafe { write_str(&text, buf, cap, needed) }
    })
}

/// # Safety
/// `pixels` : `len` octets inscriptibles, auxquels l'hôte ne touche pas pendant l'appel ;
/// `outcome` : nul ou inscriptible.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqtx_stage(
    h: u64,
    pixels: *mut u8,
    len: usize,
    pixel_format: u32,
    timeout_ms: u32,
    outcome: *mut u32,
) -> i32 {
    on_handle(h, |tx| {
        if outcome.is_null() {
            return Err(Fail::arg("outcome : pointeur nul"));
        }
        if pixels.is_null() {
            return Err(Fail::arg("pixels : pointeur nul"));
        }
        if len > isize::MAX as usize {
            return Err(Fail::arg("len aberrante"));
        }
        let mut copied = Ok(());
        let o = tx.stage(len, pixel_format, timeout_ms, |state| {
            // SAFETY : `pixels` non nul désigne `len` octets inscriptibles pendant l'appel
            // (contrat), `state.len()` ≤ `len` (contrôlé par `stage`) ; le tampon interne ne
            // recouvre pas la mémoire de l'hôte.
            copied = unsafe { vq_capi::write_bytes(pixels, len, state) };
        })?;
        copied?;
        // SAFETY : `outcome` non nul, inscriptible (contrat).
        unsafe { write_value(outcome, o, "outcome") }?;
        Ok(VQ_OK)
    })
}

/// # Safety
/// `committed` : nul ou inscriptible.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqtx_commit(h: u64, committed: *mut u32) -> i32 {
    on_handle(h, |tx| {
        if committed.is_null() {
            return Err(Fail::arg("committed : pointeur nul"));
        }
        let c = tx.commit()?;
        // SAFETY : contrat de la fonction.
        unsafe { write_value(committed, c, "committed") }?;
        Ok(VQ_OK)
    })
}

/// # Safety
/// `action` : nul ou inscriptible.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqtx_on_vsync(h: u64, t_ns: u64, action: *mut u32) -> i32 {
    on_handle(h, |tx| {
        if action.is_null() {
            return Err(Fail::arg("action : pointeur nul"));
        }
        let a = tx.on_vsync(t_ns)?;
        // SAFETY : contrat de la fonction.
        unsafe { write_value(action, a, "action") }?;
        Ok(VQ_OK)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn vqtx_halt(h: u64) -> i32 {
    call(|| core::halt(h).map(|()| VQ_OK), || ())
}

/// # Safety
/// `stopped_by` : `stopped_by_len` octets lisibles (nul si 0) ; `buf`, `cap`, `needed` comme
/// [`vqtx_last_error_message`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vqtx_finish_json(
    h: u64,
    stopped_by: *const c_char,
    stopped_by_len: usize,
    buf: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> i32 {
    on_handle(h, |tx| {
        // SAFETY : contrat de la fonction.
        let by = unsafe { in_str(stopped_by, stopped_by_len, "stopped_by") }?;
        let text = tx.finish_json(by)?;
        unsafe { write_str(&text, buf, cap, needed) }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn vqtx_destroy(h: u64) -> i32 {
    call(|| core::destroy(h).map(|()| VQ_OK), || ())
}
