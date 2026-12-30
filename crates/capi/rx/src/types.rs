//! Structures et constantes de réception de `vorqalux.h` (miroir exact, `repr(C)` ; contrôle par
//! `entete.rs` : mêmes noms, mêmes valeurs, mêmes tailles que le compilateur C).

#![forbid(unsafe_code)]

use std::ffi::c_char;

/// `VQRX_CONSENT_MANUAL`.
pub const VQRX_CONSENT_MANUAL: u32 = 0;
/// `VQRX_CONSENT_EXPECTED_SHA256`.
pub const VQRX_CONSENT_EXPECTED_SHA256: u32 = 1;
/// `VQRX_CONSENT_MANUAL_AUTO_RESUME` (ABI 3.5).
pub const VQRX_CONSENT_MANUAL_AUTO_RESUME: u32 = 2;

/// `VQ_PIXEL_Y8`.
pub const VQ_PIXEL_Y8: u32 = 1;
/// `VQ_PIXEL_YUYV` (ABI 3.1, valeur de `PUBLIC_API_DESIGN.md` § 7.2).
pub const VQ_PIXEL_YUYV: u32 = 6;

/// `VQRX_FRAME_HAS_TIMESTAMP`.
pub const VQRX_FRAME_HAS_TIMESTAMP: u32 = 1 << 0;
/// `VQRX_FRAME_HAS_FRAME_NUMBER`.
pub const VQRX_FRAME_HAS_FRAME_NUMBER: u32 = 1 << 1;
/// `VQRX_FRAME_HAS_DROPPED_BEFORE`.
pub const VQRX_FRAME_HAS_DROPPED_BEFORE: u32 = 1 << 2;

/// `VQRX_MAX_SOURCES` (ABI 3.4) : sources d'une réception au plus, d'indices 0 à 7.
pub const VQRX_MAX_SOURCES: u32 = facade::runtime::fast::MAX_FAST_SOURCES as u32;

/// `VQRX_OBSERVATION_HAS_GENERATION` (ABI 3.4).
pub const VQRX_OBSERVATION_HAS_GENERATION: u32 = 1 << 0;
/// `VQRX_OBSERVATION_HAS_EXPOSURE` (ABI 3.4).
pub const VQRX_OBSERVATION_HAS_EXPOSURE: u32 = 1 << 1;
/// `VQRX_OBSERVATION_HAS_ISO` (ABI 3.4).
pub const VQRX_OBSERVATION_HAS_ISO: u32 = 1 << 2;

/// `VQRX_STANDBY_DEFAULT` (ABI 3.4).
pub const VQRX_STANDBY_DEFAULT: u32 = 0;
/// `VQRX_STANDBY_EXEMPT` (ABI 3.4).
pub const VQRX_STANDBY_EXEMPT: u32 = 1;
/// `VQRX_STANDBY_ALLOWED` (ABI 3.4).
pub const VQRX_STANDBY_ALLOWED: u32 = 2;

/// `VQRX_TRACE_DEFAULT_MAX_BYTES` (ABI 3.4) : 128 Mio, plus de deux heures à une source.
pub const VQRX_TRACE_DEFAULT_MAX_BYTES: u32 = 128 << 20;
/// `VQRX_TRACE_NONE` (ABI 3.4).
pub const VQRX_TRACE_NONE: u32 = 0;
/// `VQRX_TRACE_CLOSED` (ABI 3.4).
pub const VQRX_TRACE_CLOSED: u32 = 1;
/// `VQRX_TRACE_LIMIT_REACHED` (ABI 3.4).
pub const VQRX_TRACE_LIMIT_REACHED: u32 = 2;

/// `VQRX_OFFER_RESUMABLE`.
pub const VQRX_OFFER_RESUMABLE: u32 = 1 << 0;

/// `VQRX_DELIVERED_HEAD_BYTES` (ABI 3.1) : octets du début d'un fichier livré qui suffisent à
/// `vqrx_classify_delivered` (borne d'affichage d'un texte de la règle, plus un).
pub const VQRX_DELIVERED_HEAD_BYTES: u32 = (facade::delivered::MAX_TEXT_BYTES + 1) as u32;

/// `VQRX_STATE_*`.
pub const VQRX_STATE_UNKNOWN: u32 = 0;
pub const VQRX_STATE_SEARCHING: u32 = 1;
pub const VQRX_STATE_MANIFEST_PENDING: u32 = 2;
pub const VQRX_STATE_AWAIT_CONFIRMATION: u32 = 3;
pub const VQRX_STATE_RECEIVING: u32 = 4;
pub const VQRX_STATE_FINAL_VERIFY: u32 = 5;
pub const VQRX_STATE_COMPLETE: u32 = 6;
pub const VQRX_STATE_PAUSED: u32 = 7;
pub const VQRX_STATE_LOW_STORAGE: u32 = 8;
pub const VQRX_STATE_ERROR: u32 = 9;
pub const VQRX_STATE_LOST: u32 = 10;

/// `VQRX_PROGRESS_*`.
pub const VQRX_PROGRESS_HAS_SESSION: u32 = 1 << 0;
pub const VQRX_PROGRESS_PAUSED: u32 = 1 << 1;
pub const VQRX_PROGRESS_FINISHED: u32 = 1 << 2;

/// `VQRX_RESULT_*`.
pub const VQRX_RESULT_UNKNOWN: u32 = 0;
pub const VQRX_RESULT_PASS: u32 = 1;
pub const VQRX_RESULT_FAIL: u32 = 2;
pub const VQRX_RESULT_INCOMPLETE: u32 = 3;
pub const VQRX_RESULT_REFUSED: u32 = 4;
pub const VQRX_RESULT_SUSPENDED: u32 = 5;
pub const VQRX_RESULT_NOTHING_RECEIVED: u32 = 6;

/// Constantes de réception et leurs valeurs (contrôle de l'en-tête).
pub const CONSTANTS: &[(&str, u32)] = &[
    ("VQRX_CONSENT_MANUAL", VQRX_CONSENT_MANUAL),
    ("VQRX_CONSENT_EXPECTED_SHA256", VQRX_CONSENT_EXPECTED_SHA256),
    (
        "VQRX_CONSENT_MANUAL_AUTO_RESUME",
        VQRX_CONSENT_MANUAL_AUTO_RESUME,
    ),
    ("VQ_PIXEL_Y8", VQ_PIXEL_Y8),
    ("VQ_PIXEL_YUYV", VQ_PIXEL_YUYV),
    ("VQRX_FRAME_HAS_TIMESTAMP", VQRX_FRAME_HAS_TIMESTAMP),
    ("VQRX_FRAME_HAS_FRAME_NUMBER", VQRX_FRAME_HAS_FRAME_NUMBER),
    (
        "VQRX_FRAME_HAS_DROPPED_BEFORE",
        VQRX_FRAME_HAS_DROPPED_BEFORE,
    ),
    ("VQRX_MAX_SOURCES", VQRX_MAX_SOURCES),
    (
        "VQRX_OBSERVATION_HAS_GENERATION",
        VQRX_OBSERVATION_HAS_GENERATION,
    ),
    (
        "VQRX_OBSERVATION_HAS_EXPOSURE",
        VQRX_OBSERVATION_HAS_EXPOSURE,
    ),
    ("VQRX_OBSERVATION_HAS_ISO", VQRX_OBSERVATION_HAS_ISO),
    ("VQRX_STANDBY_DEFAULT", VQRX_STANDBY_DEFAULT),
    ("VQRX_STANDBY_EXEMPT", VQRX_STANDBY_EXEMPT),
    ("VQRX_STANDBY_ALLOWED", VQRX_STANDBY_ALLOWED),
    ("VQRX_TRACE_DEFAULT_MAX_BYTES", VQRX_TRACE_DEFAULT_MAX_BYTES),
    ("VQRX_TRACE_NONE", VQRX_TRACE_NONE),
    ("VQRX_TRACE_CLOSED", VQRX_TRACE_CLOSED),
    ("VQRX_TRACE_LIMIT_REACHED", VQRX_TRACE_LIMIT_REACHED),
    ("VQRX_OFFER_RESUMABLE", VQRX_OFFER_RESUMABLE),
    ("VQRX_DELIVERED_HEAD_BYTES", VQRX_DELIVERED_HEAD_BYTES),
    ("VQRX_STATE_UNKNOWN", VQRX_STATE_UNKNOWN),
    ("VQRX_STATE_SEARCHING", VQRX_STATE_SEARCHING),
    ("VQRX_STATE_MANIFEST_PENDING", VQRX_STATE_MANIFEST_PENDING),
    (
        "VQRX_STATE_AWAIT_CONFIRMATION",
        VQRX_STATE_AWAIT_CONFIRMATION,
    ),
    ("VQRX_STATE_RECEIVING", VQRX_STATE_RECEIVING),
    ("VQRX_STATE_FINAL_VERIFY", VQRX_STATE_FINAL_VERIFY),
    ("VQRX_STATE_COMPLETE", VQRX_STATE_COMPLETE),
    ("VQRX_STATE_PAUSED", VQRX_STATE_PAUSED),
    ("VQRX_STATE_LOW_STORAGE", VQRX_STATE_LOW_STORAGE),
    ("VQRX_STATE_ERROR", VQRX_STATE_ERROR),
    ("VQRX_STATE_LOST", VQRX_STATE_LOST),
    ("VQRX_PROGRESS_HAS_SESSION", VQRX_PROGRESS_HAS_SESSION),
    ("VQRX_PROGRESS_PAUSED", VQRX_PROGRESS_PAUSED),
    ("VQRX_PROGRESS_FINISHED", VQRX_PROGRESS_FINISHED),
    ("VQRX_RESULT_UNKNOWN", VQRX_RESULT_UNKNOWN),
    ("VQRX_RESULT_PASS", VQRX_RESULT_PASS),
    ("VQRX_RESULT_FAIL", VQRX_RESULT_FAIL),
    ("VQRX_RESULT_INCOMPLETE", VQRX_RESULT_INCOMPLETE),
    ("VQRX_RESULT_REFUSED", VQRX_RESULT_REFUSED),
    ("VQRX_RESULT_SUSPENDED", VQRX_RESULT_SUSPENDED),
    ("VQRX_RESULT_NOTHING_RECEIVED", VQRX_RESULT_NOTHING_RECEIVED),
];

/// `vqrx_config`.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct VqrxConfig {
    pub struct_size: u32,
    pub consent: u32,
    pub storage_root: *const c_char,
    pub storage_root_len: usize,
    pub disk_budget: u64,
    pub max_file_size: u64,
    pub expected_sha256: [u8; 32],
    pub advanced_json: *const c_char,
    pub advanced_json_len: usize,
}

/// `vqrx_frame`.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct VqrxFrame {
    pub struct_size: u32,
    pub present: u32,
    pub width: u32,
    pub height: u32,
    pub pixel_format: u32,
    pub row_stride: u32,
    pub data: *const u8,
    pub len: usize,
    pub timestamp_ns: i64,
    pub frame_number: u64,
    pub dropped_before: u64,
}

/// `vqrx_source_config` (ABI 3.4).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct VqrxSourceConfig {
    pub struct_size: u32,
    pub front_threads: u32,
    pub ldpc_threads: u32,
    pub standby: u32,
}

/// `vqrx_observation` (ABI 3.4).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct VqrxObservation {
    pub struct_size: u32,
    pub present: u32,
    pub generation: u64,
    pub exposure_ns: i64,
    pub iso: u32,
    pub reserved: u32,
}

/// `vqrx_offer`.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct VqrxOffer {
    pub struct_size: u32,
    pub flags: u32,
    pub session_id: [u8; 32],
    pub file_sha256: [u8; 32],
    pub file_size: u64,
    pub chunk_count: u32,
    pub name_len: u32,
    pub name: [c_char; 256],
}

/// `vqrx_progress_info`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct VqrxProgressInfo {
    pub struct_size: u32,
    pub state: u32,
    pub flags: u32,
    pub chunk_count: u32,
    pub chunks_verified: u32,
    pub reserved: u32,
    pub file_size: u64,
    pub verified_bytes: u64,
    pub symbols_needed: u64,
    pub symbols_useful: u64,
    pub frames_submitted: u64,
    pub frames_accepted: u64,
    pub frames_processed: u64,
}

/// `vqrx_result`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct VqrxResult {
    pub struct_size: u32,
    pub status: u32,
    pub file_size: u64,
    pub sha256: [u8; 32],
    pub session_id: [u8; 32],
}

/// Tailles des structures (contrôle de l'en-tête : `sizeof` du compilateur C).
pub const SIZES: &[(&str, usize)] = &[
    ("vqrx_config", std::mem::size_of::<VqrxConfig>()),
    ("vqrx_frame", std::mem::size_of::<VqrxFrame>()),
    (
        "vqrx_source_config",
        std::mem::size_of::<VqrxSourceConfig>(),
    ),
    ("vqrx_observation", std::mem::size_of::<VqrxObservation>()),
    ("vqrx_offer", std::mem::size_of::<VqrxOffer>()),
    (
        "vqrx_progress_info",
        std::mem::size_of::<VqrxProgressInfo>(),
    ),
    ("vqrx_result", std::mem::size_of::<VqrxResult>()),
];

impl VqrxSourceConfig {
    /// Structure nulle (tout par défaut), `struct_size` renseigné.
    pub fn zeroed() -> VqrxSourceConfig {
        VqrxSourceConfig {
            struct_size: std::mem::size_of::<VqrxSourceConfig>() as u32,
            front_threads: 0,
            ldpc_threads: 0,
            standby: VQRX_STANDBY_DEFAULT,
        }
    }
}

impl VqrxObservation {
    /// Structure nulle, `struct_size` renseigné.
    pub fn zeroed() -> VqrxObservation {
        VqrxObservation {
            struct_size: std::mem::size_of::<VqrxObservation>() as u32,
            present: 0,
            generation: 0,
            exposure_ns: 0,
            iso: 0,
            reserved: 0,
        }
    }
}

impl VqrxOffer {
    /// Structure nulle, `struct_size` renseigné.
    pub fn zeroed() -> VqrxOffer {
        VqrxOffer {
            struct_size: std::mem::size_of::<VqrxOffer>() as u32,
            flags: 0,
            session_id: [0; 32],
            file_sha256: [0; 32],
            file_size: 0,
            chunk_count: 0,
            name_len: 0,
            name: [0; 256],
        }
    }
}

impl VqrxProgressInfo {
    /// Structure nulle, `struct_size` renseigné.
    pub fn zeroed() -> VqrxProgressInfo {
        VqrxProgressInfo {
            struct_size: std::mem::size_of::<VqrxProgressInfo>() as u32,
            state: 0,
            flags: 0,
            chunk_count: 0,
            chunks_verified: 0,
            reserved: 0,
            file_size: 0,
            verified_bytes: 0,
            symbols_needed: 0,
            symbols_useful: 0,
            frames_submitted: 0,
            frames_accepted: 0,
            frames_processed: 0,
        }
    }
}

impl VqrxResult {
    /// Structure nulle, `struct_size` renseigné.
    pub fn zeroed() -> VqrxResult {
        VqrxResult {
            struct_size: std::mem::size_of::<VqrxResult>() as u32,
            status: 0,
            file_size: 0,
            sha256: [0; 32],
            session_id: [0; 32],
        }
    }
}
