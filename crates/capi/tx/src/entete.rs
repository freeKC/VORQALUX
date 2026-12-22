//! Contrôle de `vorqalux.h` contre la bibliothèque d'émission : voir
//! `crates/capi/testsupport/entete_checks.rs` (fonctions et types, macros, champs, décalages et
//! tailles vus par le compilateur C en C et en C++, programme qui appelle chaque fonction, symboles
//! exportés, signatures JNI).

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
        prefix: "vqtx_",
        upper: "VQTX_",
        other: "vqrx_",
        package: "vorqalux-capi-tx",
        exports: include_str!("exports.rs"),
        jni: include_str!("jni_sdk.rs"),
        kotlin_class: "TxNative",
        constants: CONSTANTS,
        structs: vec![
            fields!(VqtxPrepared, "vqtx_prepared": struct_size, chunk_count, file_size,
                prepare_ms, file_sha256, session_id),
            fields!(VqtxSurface, "vqtx_surface": struct_size, width, height, reserved,
                refresh_hz, mode_hz, label, label_len),
            fields!(VqtxStartInfo, "vqtx_start_info": struct_size, frame_width, frame_height,
                origin_x, origin_y, hold, module, reserved, refresh_hz, state_ms_effective),
        ],
        abi: (crate::sender::ABI_MAJOR, crate::sender::ABI_MINOR),
        call_all: "tout_tx.c",
        min_functions: 19,
        // TxNative n'a pas de liste figée (précision du 2026-12-20 de l'ADR 0018 : non visée).
        frozen_jni: None,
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

#[test]
fn jni_functions_match_the_kotlin_declarations() {
    check::jni_signatures(&lib());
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
