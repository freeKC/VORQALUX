//! Structures et constantes d'émission de `vorqalux.h` (miroir exact, `repr(C)` ; contrôle par
//! `entete.rs` : mêmes noms, mêmes valeurs, mêmes tailles que le compilateur C).

#![forbid(unsafe_code)]

use std::ffi::c_char;

/// `VQ_PIXEL_Y8`.
pub const VQ_PIXEL_Y8: u32 = 1;
/// `VQ_PIXEL_RGBA8`.
pub const VQ_PIXEL_RGBA8: u32 = 7;

/// `VQTX_STAGE_*` (mêmes valeurs que les codes de `nativeStage` de la liaison JNI 2).
pub const VQTX_STAGE_NOT_READY: u32 = 0;
pub const VQTX_STAGE_STAGED: u32 = 1;
pub const VQTX_STAGE_ENDED: u32 = 2;
pub const VQTX_STAGE_STOPPED: u32 = 3;
pub const VQTX_STAGE_BUSY: u32 = 4;

/// `VQTX_VSYNC_*` (mêmes valeurs que les codes de `nativeOnVsync`).
pub const VQTX_VSYNC_KEEP: u32 = 0;
pub const VQTX_VSYNC_SHOW: u32 = 1;
pub const VQTX_VSYNC_FINISHED: u32 = 2;
pub const VQTX_VSYNC_STOPPED: u32 = 3;
pub const VQTX_VSYNC_UNDERFLOW: u32 = 4;
pub const VQTX_VSYNC_NOT_STARTED: u32 = 5;

/// Constantes d'émission et leurs valeurs (contrôle de l'en-tête).
pub const CONSTANTS: &[(&str, u32)] = &[
    ("VQ_PIXEL_Y8", VQ_PIXEL_Y8),
    ("VQ_PIXEL_RGBA8", VQ_PIXEL_RGBA8),
    ("VQTX_STAGE_NOT_READY", VQTX_STAGE_NOT_READY),
    ("VQTX_STAGE_STAGED", VQTX_STAGE_STAGED),
    ("VQTX_STAGE_ENDED", VQTX_STAGE_ENDED),
    ("VQTX_STAGE_STOPPED", VQTX_STAGE_STOPPED),
    ("VQTX_STAGE_BUSY", VQTX_STAGE_BUSY),
    ("VQTX_VSYNC_KEEP", VQTX_VSYNC_KEEP),
    ("VQTX_VSYNC_SHOW", VQTX_VSYNC_SHOW),
    ("VQTX_VSYNC_FINISHED", VQTX_VSYNC_FINISHED),
    ("VQTX_VSYNC_STOPPED", VQTX_VSYNC_STOPPED),
    ("VQTX_VSYNC_UNDERFLOW", VQTX_VSYNC_UNDERFLOW),
    ("VQTX_VSYNC_NOT_STARTED", VQTX_VSYNC_NOT_STARTED),
];

/// `vqtx_prepared`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct VqtxPrepared {
    pub struct_size: u32,
    pub chunk_count: u32,
    pub file_size: u64,
    pub prepare_ms: u64,
    pub file_sha256: [u8; 32],
    pub session_id: [u8; 32],
}

/// `vqtx_surface`.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct VqtxSurface {
    pub struct_size: u32,
    pub width: u32,
    pub height: u32,
    pub reserved: u32,
    pub refresh_hz: f64,
    pub mode_hz: f64,
    pub label: *const c_char,
    pub label_len: usize,
}

/// `vqtx_start_info`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct VqtxStartInfo {
    pub struct_size: u32,
    pub frame_width: u32,
    pub frame_height: u32,
    pub origin_x: u32,
    pub origin_y: u32,
    pub hold: u32,
    pub module: u32,
    pub reserved: u32,
    pub refresh_hz: f64,
    pub state_ms_effective: f64,
}

/// Tailles des structures (contrôle de l'en-tête).
pub const SIZES: &[(&str, usize)] = &[
    ("vqtx_prepared", std::mem::size_of::<VqtxPrepared>()),
    ("vqtx_surface", std::mem::size_of::<VqtxSurface>()),
    ("vqtx_start_info", std::mem::size_of::<VqtxStartInfo>()),
];
