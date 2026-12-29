//! Contrôle de `vorqalux.h` contre la bibliothèque de réception : voir
//! `crates/capi/testsupport/entete_checks.rs` (fonctions et types, macros, champs, décalages et
//! tailles vus par le compilateur C en C et en C++, programme qui appelle chaque fonction, symboles
//! exportés, signatures JNI et liste figée des fonctions JNI de `RxNative`).

use std::mem::{offset_of, size_of};

use crate::entete_checks::{self as check, Lib};
use crate::types::*;

macro_rules! fields {
    ($t:ty, $c:literal: $($f:ident),* $(,)?) => {
        ($c, size_of::<$t>(), vec![$((stringify!($f), offset_of!($t, $f))),*])
    };
}

fn lib() -> Lib {
    Lib {
        prefix: "vqrx_",
        upper: "VQRX_",
        other: "vqtx_",
        package: "vorqalux-capi-rx",
        exports: include_str!("exports.rs"),
        jni: include_str!("jni_sdk.rs"),
        kotlin_class: "RxNative",
        constants: CONSTANTS,
        structs: vec![
            fields!(VqrxConfig, "vqrx_config": struct_size, consent, storage_root,
                storage_root_len, disk_budget, max_file_size, expected_sha256, advanced_json,
                advanced_json_len),
            fields!(VqrxFrame, "vqrx_frame": struct_size, present, width, height, pixel_format,
                row_stride, data, len, timestamp_ns, frame_number, dropped_before),
            fields!(VqrxSourceConfig, "vqrx_source_config": struct_size, front_threads,
                ldpc_threads, standby),
            fields!(VqrxObservation, "vqrx_observation": struct_size, present, generation,
                exposure_ns, iso, reserved),
            fields!(VqrxOffer, "vqrx_offer": struct_size, flags, session_id, file_sha256,
                file_size, chunk_count, name_len, name),
            fields!(VqrxProgressInfo, "vqrx_progress_info": struct_size, state, flags,
                chunk_count, chunks_verified, reserved, file_size, verified_bytes,
                symbols_needed, symbols_useful, frames_submitted, frames_accepted,
                frames_processed),
            fields!(VqrxResult, "vqrx_result": struct_size, status, file_size, sha256,
                session_id),
        ],
        abi: (crate::receiver::ABI_MAJOR, crate::receiver::ABI_MINOR),
        call_all: "tout_rx.c",
        min_functions: 25,
        // ABI 3.1 : liste figée des fonctions JNI de RxNative (précision du 2026-12-20 de
        // l'ADR 0018).
        frozen_jni: Some(include_str!("../jni_rxnative.txt")),
    }
}

#[test]
fn header_functions_match_the_exported_functions() {
    check::functions(&lib());
}

#[test]
fn header_macros_match_the_code() {
    check::macros(&lib());
}

#[test]
fn header_struct_fields_match_the_code() {
    check::struct_fields(&lib());
}

#[test]
fn init_macros_initialize_every_field() {
    check::init_macros(&lib());
}

#[test]
fn the_init_macro_check_catches_a_missing_field() {
    check::init_macro_check_catches_errors();
}

#[test]
fn the_c_and_cpp_compilers_see_the_same_values_offsets_and_sizes() {
    check::c_compiler_view(&lib());
}

#[test]
fn a_c_and_cpp_program_calls_every_function() {
    check::call_every_function(&lib());
}

#[test]
fn the_library_exports_exactly_the_header_and_jni_functions() {
    check::exported_symbols(&lib());
}

#[test]
fn the_nm_reader_keeps_only_code_exports() {
    check::nm_reader_keeps_only_code_exports();
}

#[test]
fn a_missing_cpp_compiler_is_named() {
    check::missing_cpp_compiler_is_named();
}

/// Mêmes noms et mêmes types JNI dans `RxNative.kt` et dans le Rust, et égaux à la liste figée
/// `crates/capi/rx/jni_rxnative.txt` (ABI 3.1) : un changement de signature, même fait des deux
/// côtés, fait échouer cet essai.
#[test]
fn jni_functions_match_the_kotlin_declarations() {
    check::jni_signatures(&lib());
}

#[test]
fn the_frozen_jni_list_check_catches_changes() {
    check::frozen_jni_check_catches_changes();
}

/// Les tailles de `types.rs` sont celles des structures listées ici.
#[test]
fn sizes_table_matches() {
    for (n, s) in SIZES {
        assert!(
            lib().structs.iter().any(|(c, z, _)| c == n && z == s),
            "{n}"
        );
    }
}

#[test]
fn the_kotlin_status_table_matches_the_rust_table() {
    check::kotlin_status_table();
}
