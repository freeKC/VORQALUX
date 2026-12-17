//! `vq-fast`, profil rapide FF1 (ADR 0012) : front de réception porté du labo (lot L1) et format
//! FF1 complet hors E/S (lot L3, module [`ff1`] : bandeau, géométrie, blocs, rendu, récepteur
//! aveugle ; spécification dans `research/reports/FF1_L3_format.md`).
//!
//! Depuis MIG-4, le format (lab-frame et FF1), la permutation des cellules et le rendu sont
//! définis dans la crate `vq-ff1` ; ils restent accessibles ici sous leurs anciens chemins
//! ([`header`], [`interleave`], [`labgen`], [`layout`], modules de format de [`ff1`]).
//!
//! Cette crate n'est branchée nulle part et ne fait aucune E/S. Elle porte PAR COPIE ADAPTÉE le
//! front du labo (`research/lab/crates/vq-lab-core`, qui reste intact et dont la crate ne dépend pas)
//! pour le seul binaire dense, et y ajoute ce que le produit fera en plus du labo :
//!
//! - [`front`] : marqueurs ArUco 0..3 et homographie, bandeaux d'en-tête (RS(32,24) + CRC32C),
//!   règles temporelles (état et pureté de chaque rangée sous obturateur déroulant), recalage
//!   fin par pilotes, échantillonnage des cellules, égalisation locale ([`equalize`]) ;
//! - [`assemble`] : réunion des observations d'un même état vues sur plusieurs images
//!   (meilleure, union des rangées propres, moyenne), sans synchronisation avec l'émetteur ;
//! - [`calib`] : LLR `i8` à l'échelle de `vq-softfec`, variantes AVEUGLES seulement (pilotes,
//!   mélange) ;
//! - [`interleave`] : permutation π des cellules d'un état ;
//! - [`ff1`] : format FF1 v1 (lot L3) ; [`ff1::Ff1Renderer`] (charges de blocs → image luma) et
//!   [`ff1::Ff1Receiver`] (images de caméra → charges vérifiées par CRC, sans connaître l'écran).
//!
//! Cette crate ne contient AUCUN chemin vers la vérité terrain : ni bit de donnée émis, ni flux
//! de données du générateur, ni étalonnage oracle, ni mesure d'erreurs. L'oracle (contrôle du
//! portage), la GMI et les intervalles par états vivent dans l'outil de rejeu
//! (`crates/fast/labreplay/src/{oracle,eval}.rs`), seul à recevoir les bits affichés.
//!
//! Ce qui n'est PAS ici (lots suivants de l'ADR 0012) : transport (`FastCarousel`, RaptorQ,
//! `vq-rx` : lot L4), émetteur wgpu (L5), récepteur temps réel et fils (L6, L8). Les vecteurs
//! dorés FF1 (`tests/vectors/ff1_golden_vectors.txt`) sont produits par `tests/ff1_golden.rs`.
//!
//! # Vecteurs figés et outil de rejeu
//!
//! Les deux fichiers de `tests/vectors/` sont PRODUITS PAR LE CODE DU LABO au moyen de l'outil
//! hors workspace `crates/fast/labreplay` (comme `crates/softfec/labref`) :
//! `lab_frame_vectors.txt` (empreintes du rendu d'une trame réduite, niveaux des pilotes,
//! permutation « etat ») et `lab_front_vectors.txt` (sorties du front du labo sur les captures
//! synthétiques dégradées de `tests/common/synth.rs`, fichier que l'outil inclut aussi). Si
//! `synth.rs` change, les régénérer. Régénération (aucune modification de `research/lab/`) :
//!
//! ```text
//! source tools/env.sh
//! cd crates/fast/labreplay
//! cp ../../../research/lab/Cargo.lock .        # mêmes versions que le labo, résolution hors ligne
//! CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/ff1-labreplay \
//!     cargo run --release --offline -- vectors ../tests/vectors
//! rm Cargo.lock                       # non versionné
//! git diff --stat ../tests/vectors    # vide tant que ni le labo ni le format n'ont changé
//! ```
//!
//! Le rejeu de la rafale réelle A-d1 (`labreplay run`) est décrit dans
//! `research/reports/FF1_L1_rejeu.md`.
//!
//! # Features
//!
//! Étape MIG-9d (`docs/product/SDK_ARCHITECTURE.md` § 17), toutes actives par défaut :
//!
//! - `rayon` : lecture des règles, recalage, échantillonnage et LDPC hors ligne en parallèle
//!   ([`par`]) ; sans elle, tout est calculé sur le fil appelant, mêmes résultats ;
//! - `timing` : durées de diagnostic des comptes rendus (champs `*_ms`) ; sans elle, aucune
//!   lecture d'horloge et durées nulles (aucune décision n'en dépend) ;
//! - `threads` : pipeline temps réel à fils `ff1::realtime` (implique `timing` : ses files, son
//!   chien de garde et ses compteurs se mesurent à l'horloge) ; sans elle, le module n'est pas
//!   compilé et le récepteur hors ligne [`ff1::Ff1Receiver`] reste entier.
//!
//! `rayon` et `timing` sont transmises à `vq-phy` et `vq-ff1`. Sans aucune feature, la crate ne
//! lance aucun fil et ne lit pas l'horloge (WebAssembly mono-fil).

#![forbid(unsafe_code)]

pub mod assemble;
pub mod calib;
mod chrono;
pub mod equalize;
pub mod ff1;
pub mod front;
pub mod par;
pub mod schedule;

// Modules de format lab-frame et FF1 : définis dans vq-ff1 depuis MIG-4, réexportés ici sous
// leurs anciens chemins (mêmes modules).
pub use vq_ff1::{header, interleave, labgen, layout};

pub use assemble::{combine, AssembledState, Combine, StateAssembler};
pub use front::{
    CondFormat, FrameInput, FrameOutput, FrontEnd, FrontOptions, LabFrameFormat, StateObservation,
};
pub use layout::{CellGrid, FrameLayout, HeaderPlacement};
pub use schedule::CycleSchedule;
