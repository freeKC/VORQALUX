// Runtime d'émission (étape MIG-8c de docs/product/SDK_ARCHITECTURE.md § 17) : modules descendus
// de l'application de bureau (apps/desktop/src) par simple déplacement, seuls les chemins
// `crate::` y deviennent `super::` (`crate::runtime::` dans les modules de test). Documentation
// du module : crate racine (lib.rs). Module `host` : moteur de l'émission tirée par l'hôte,
// descendu de la liaison JNI d'émission `vq-ffi-tx` à l'étape MIG-10b.

pub mod cadence;
pub mod emission;
pub mod fast_log;
pub mod fast_offscreen;
pub mod fast_present;
pub mod fast_prod;
pub mod fast_settings;
// Émission tirée par l'hôte (MIG-10b) : fil de pré-calcul FF1 et horloge, inutilisable en
// WebAssembly sans fils : feature `threads`, comme `offscreen`.
#[cfg(feature = "threads")]
pub mod host;
// Pré-calcul P0 à fil (`FramePipeline` de vq-sched) : feature `threads`.
#[cfg(feature = "threads")]
pub mod offscreen;
pub mod prepare;
pub mod surface;
pub mod txlog;

pub use cadence::{TxPlatform, TxSoftware, TxThread, PIPELINE_DEPTH};
