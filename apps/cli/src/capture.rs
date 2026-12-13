//! Jeu de captures `vqlab-capture-1` : lecteur en flux (politique tolérante) et écrivain
//! (caméra synthétique de `fast-synth`), déplacés dans la crate d'outil `vq-replay` à MIG-9f
//! (duplication n° 4, `docs/product/SDK_ARCHITECTURE.md` § 4 et § 17) et réexportés ici sous leurs
//! anciens chemins. Les erreurs `vq_replay::ReplayError` deviennent des [`crate::CliError`] de
//! même variante et de même message (`From` dans `common.rs`).

pub use vq_replay::{
    read_meta, CaptureMeta, CaptureReader, CaptureWriter, FrameFields, FrameIssue, FrameRecord,
    CAPTURE_FORMAT, MAX_PLANE, MAX_SIDE,
};
