//! `vq-phy` : couche physique VORQALUX (voir `docs/ARCHITECTURE.md` §3.5), réception P0.
//!
//! Format et émission P0, dans la crate `vq-p0` depuis l'étape MIG-5
//! (`docs/product/SDK_ARCHITECTURE.md` § 17) et réexportés ici sous leurs anciens chemins
//! (`vq_phy::profile`, `vq_phy::modulator`… désignent les mêmes éléments que `vq_p0::…`) :
//!
//! * [`profile`] : géométrie normative P0 v1 (grille, tuiles, marqueurs, étalons, bordures,
//!   pilotes) et correspondances position ↔ coordonnées, partagées avec le démodulateur ;
//! * [`aruco`] : motifs `DICT_4X4_50` IDs 0..3 extraits d'OpenCV et ordre des coins ;
//! * [`haar`] : synthèse/analyse exactes (premier étage P0, deuxième étage P1) ;
//! * [`modulator`] : `FrameState` → canvas linéaire 416 × 224, rendu incrémental ;
//! * [`srgb`] : conversion sRGB 8 bits unique et placement entier au plus proche voisin ;
//! * [`p1`] : profil expérimental P1-Turbo (canvas 832 × 448, voies H2/V2/D2).
//!
//! Contrats d'acquisition :
//!
//! * [`frame`] : `FrameMeta`, `FrameSource`, `FrameLease`, `FakeSource`, `ReplaySource` ;
//!   réexport de la crate `vq-frame` (étape MIG-2), chemins `vq_phy::frame::…` inchangés.
//!
//! Partie réception (démodulateur P0, Rust pur, sans OpenCV) :
//!
//! * [`rxprofile`] : géométrie d'un profil vue par le récepteur, séparée des algorithmes
//!   (P0 aujourd'hui ; P0-S, P1-Turbo ou profils denses fourniront le leur) ;
//! * [`sample`] : vue sur le plan Y (strides, recadrage), interpolation bilinéaire en lumière
//!   linéaire, échantillonnage du centre des sous-cellules ;
//! * [`detect`] : détecteur des marqueurs ArUco (seuillage local à hystérésis, composantes
//!   connexes par plages, quadrilatères, grille 6 × 6, 4 rotations, coins sous-pixel) ;
//! * [`homography`] : DLT normalisée + Gauss-Newton, raffinement local par tuile par la phase
//!   de l'anneau en damier ;
//! * [`calib`] : LUT capteur → lumière par étalons, modèle de canal par pilotes (mélange des
//!   voies, interférences entre cellules, SNR) ;
//! * [`demod`] : [`demod::Demodulator`], décisions, effacements, RS(96,60) + CRC, suivi d'image
//!   en image, rapport ([`demod::CaptureReport`]).
//!
//! [`modulator::read_ideal`] reste la référence sans canal du démodulateur.

//!
//! Features (MIG-9d, `docs/product/SDK_ARCHITECTURE.md` § 17), actives par défaut : `rayon`
//! (tuiles du démodulateur en parallèle si [`demod::DemodConfig::parallel`] ; sans elle, sur le
//! fil appelant, mêmes résultats) et `timing` (durées [`demod::CaptureReport::timings`] ; sans
//! elle, aucune lecture d'horloge et durées nulles). Sans elles, la crate ne lance aucun fil et
//! ne lit pas l'horloge (WebAssembly mono-fil). Étape MIG-9e, actives par défaut aussi : `png`
//! (active la feature `png` de `vq-frame` : lecture de captures PNG par
//! `frame::ReplaySource` ; sans elle, `vq-phy` ne lit aucun PNG) et `experimental` (règle DEP-6 :
//! profil expérimental P1 de `vq-p0`, réexporté sous [`p1`], et deuxième étage P1 de
//! [`haar`] ; sans elle, P0 seul).

#![forbid(unsafe_code)]

pub mod calib;
mod chrono;
pub mod demod;
pub mod detect;
pub use vq_frame as frame;
pub mod homography;
mod linalg;
pub mod rxprofile;
pub mod sample;
// Format et émission P0 (MIG-5) : modules de vq-p0 réexportés entiers sous leurs anciens chemins.
pub use vq_p0::{aruco, haar, modulator, profile, srgb};
// Profil expérimental P1 : feature `experimental` (DEP-6, MIG-9e).
#[cfg(feature = "experimental")]
pub use vq_p0::p1;

pub use demod::{CaptureReport, DemodConfig, Demodulator, PacketObservation};
pub use modulator::{Canvas, FrameState, LaneReading, LaneWord, Modulator, TileLanes};
pub use profile::Lane;
pub use srgb::{LayoutError, ScreenLayout};
