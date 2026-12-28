//! `vq-fast` : réception du profil rapide FF1 (ADR 0012), des images de caméra aux charges
//! vérifiées. Employée par `vorqalux-rx`.
//!
//! La crate ne lit ni n'écrit aucun fichier : l'appelant lui donne des plans de luminance. Le format
//! (lab-frame et FF1), la permutation des cellules et le rendu sont définis dans la crate `vq-ff1` ;
//! ils sont aussi accessibles ici ([`header`], [`interleave`], [`labgen`], [`layout`], modules de
//! format de [`ff1`]).
//!
//! - [`front`] : marqueurs ArUco 0..3 et homographie, bandeaux d'en-tête (RS(32,24) + CRC32C),
//!   règles temporelles (état et pureté de chaque rangée sous obturateur déroulant), recalage
//!   fin par pilotes, échantillonnage des cellules, égalisation locale ([`equalize`]) ;
//! - [`assemble`] : réunion des observations d'un même état vues sur plusieurs images
//!   (meilleure, union des rangées propres, moyenne), sans synchronisation avec l'émetteur ;
//! - [`calib`] : LLR `i8` à l'échelle de `vq-softfec`, variantes AVEUGLES seulement (pilotes,
//!   mélange) ;
//! - [`interleave`] : permutation π des cellules d'un état ;
//! - [`ff1`] : format FF1 v1 ; [`ff1::Ff1Renderer`] (charges de blocs → image luma),
//!   [`ff1::Ff1Receiver`] (images de caméra → charges vérifiées par CRC, sans connaître l'écran, sur
//!   le fil appelant) et, avec la feature `threads`, le récepteur temps réel à fils
//!   `ff1::realtime::Ff1Realtime`.
//!
//! Le récepteur est aveugle : la crate ne contient aucun chemin vers les bits émis, ni étalonnage
//! qui les connaîtrait, ni mesure d'erreurs.
//!
//! Ce qui n'est PAS ici : le transport (carrousel d'émission dans `vq-sched`, RaptorQ dans
//! `vq-fountain`, reconstruction du fichier dans `vq-rx`) et l'affichage.
//!
//! # Features
//!
//! Toutes actives par défaut :
//!
//! - `rayon` : lecture des règles, recalage, échantillonnage et LDPC hors ligne en parallèle
//!   ([`par`]) ; sans elle, tout est calculé sur le fil appelant, mêmes résultats ;
//! - `timing` : durées de diagnostic des comptes rendus (champs `*_ms`) ; sans elle, aucune
//!   lecture d'horloge et durées nulles (aucune décision n'en dépend) ;
//! - `threads` : pipeline temps réel à fils `ff1::realtime` (implique `timing` : ses files, son
//!   chien de garde et ses compteurs se mesurent à l'horloge) ; sans elle, le module n'est pas
//!   compilé et le récepteur hors ligne [`ff1::Ff1Receiver`] reste entier ;
//! - `experimental` : codes LDPC FF1 expérimentaux 4 à 6, admis sur demande explicite ; sans elle,
//!   codes 0 à 3 seuls.
//!
//! `rayon` et `timing` sont transmises à `vq-phy` et `vq-ff1`. Sans aucune feature, la crate ne
//! lance aucun fil et ne lit pas l'horloge (WebAssembly mono-fil).

// Vecteurs figés de tests/vectors/ : procédure de régénération en tête de labreplay/src/main.rs
// (ff1_golden_vectors.txt : produits par tests/ff1_golden.rs).

#![forbid(unsafe_code)]

pub mod assemble;
pub mod calib;
mod chrono;
pub mod equalize;
pub mod ff1;
pub mod front;
pub mod par;
pub mod schedule;

// Modules de format lab-frame et FF1 : définis dans vq-ff1, réexportés ici sous
// leurs anciens chemins (mêmes modules).
pub use vq_ff1::{header, interleave, labgen, layout};

pub use assemble::{combine, AssembledState, Combine, StateAssembler};
pub use front::{
    CondFormat, FrameInput, FrameOutput, FrontEnd, FrontOptions, LabFrameFormat, StateObservation,
};
pub use layout::{CellGrid, FrameLayout, HeaderPlacement};
pub use schedule::CycleSchedule;
