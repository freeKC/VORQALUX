//! `vq-lab-core` : cœur de VORQALUX Optical Lab.
//!
//! Le labo caractérise expérimentalement la capacité physique du couple écran-caméra,
//! indépendamment du transport RaptorQ et du stockage (voir `research/lab/README.md`).
//!
//! * [`prng`] : générateur déterministe à accès direct (contrat « séquences reproductibles ») ;
//! * [`campaign`] : campagnes JSON versionnées, ordonnancement des états ;
//! * [`layout`] : géométrie normative de l'image lab-frame v1 (marqueurs, en-têtes, règles,
//!   rampes, zone de données, treillis de pilotes) ;
//! * [`header`] : bandeaux d'en-tête RS(32,24) + CRC32C (identité de l'image lue dans l'image) ;
//! * [`levels`] : niveaux photométriques, sRGB, YUV ;
//! * [`modulation`] : trait [`modulation::DataModulation`] et modulations de référence (binaire
//!   dense, PAM-L), registre des greffons ;
//! * [`haar`] : modulations Haar à moyenne préservée P0 et P1 récursive, et leurs décodeurs ;
//! * [`mixed`] : témoin multirésolution non ondelette (binaire à cellules de tailles mixtes) ;
//! * [`multires`] : rejeu d'un jeu de captures sous-échantillonné (récepteurs moins résolus) ;
//! * [`calib`] : conditions d'étalonnage (aplats, damiers, mires de fréquences, échelons) ;
//! * [`coded`] : mode codé (blocs RS + CRC32C) ;
//! * [`render`] : rendu des images à la résolution exacte de l'écran ;
//! * [`capture`] : contrat « jeu de captures » (`vqlab-capture-1`) ;
//! * [`frontend`] : front-end géométrique commun (détection, homographie, en-têtes, règles,
//!   recalage fin, échantillonnage) ;
//! * [`equalize`] : égalisation par pilotes ;
//! * [`metrics`] : information mutuelle, statistiques ;
//! * [`analyze`] : rejeu et métriques par condition ;
//! * [`simulate`] : jeux de captures synthétiques par `vq-sim` ;
//! * [`output`] : écriture des résultats (JSON, CSV, résumé texte).

pub mod analyze;
pub mod calib;
pub mod campaign;
pub mod capture;
pub mod codebench;
pub mod coded;
pub mod equalize;
pub mod error;
pub mod frontend;
pub mod haar;
pub mod header;
pub mod layout;
pub mod ldpc;
pub mod levels;
pub mod llr;
pub mod metrics;
pub mod mixed;
pub mod modulation;
pub mod multires;
pub mod output;
pub mod prng;
pub mod render;
pub mod simulate;
pub mod softcode;

pub use analyze::{analyze_capture, AlignMode, AnalysisReport, AnalyzeOptions, Analyzer};
pub use campaign::{Campaign, Channels, Coding, Condition, Schedule};
pub use capture::{CaptureMeta, CaptureSet, CaptureWriter, FrameRecord};
pub use equalize::EqMode;
pub use error::{LabError, LabResult};
pub use layout::{CellGrid, LabLayout};
pub use modulation::{DataModulation, ModulationRegistry};
pub use render::{FrameRenderer, PixelFormat};
