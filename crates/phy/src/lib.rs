//! `vq-phy` : couche physique VORQALUX (voir `docs/ARCHITECTURE.md` §3.5).
//!
//! Partie émission et contrats d'acquisition :
//!
//! * [`profile`] : géométrie normative P0 v1 (grille, tuiles, marqueurs, étalons, bordures,
//!   pilotes) et correspondances position ↔ coordonnées, partagées avec le démodulateur ;
//! * [`aruco`] : motifs `DICT_4X4_50` IDs 0..3 extraits d'OpenCV et ordre des coins ;
//! * [`haar`] : synthèse/analyse exactes (premier étage P0, deuxième étage P1) ;
//! * [`modulator`] : `FrameState` → canvas linéaire 416 × 224, rendu incrémental ;
//! * [`srgb`] : conversion sRGB 8 bits unique et placement entier au plus proche voisin ;
//! * [`p1`] : profil expérimental P1-Turbo (canvas 832 × 448, voies H2/V2/D2) ;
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

pub mod aruco;
pub mod calib;
pub mod demod;
pub mod detect;
pub use vq_frame as frame;
pub mod haar;
pub mod homography;
mod linalg;
pub mod modulator;
pub mod p1;
pub mod profile;
pub mod rxprofile;
pub mod sample;
pub mod srgb;

pub use demod::{CaptureReport, DemodConfig, Demodulator, PacketObservation};
pub use modulator::{Canvas, FrameState, LaneReading, LaneWord, Modulator, TileLanes};
pub use profile::Lane;
pub use srgb::{LayoutError, ScreenLayout};

#[cfg(test)]
pub(crate) mod test_util {
    use crate::modulator::FrameState;
    use crate::profile::WORD_BYTES;

    /// Générateur déterministe minimal (SplitMix64) : les tests restent reproductibles sans
    /// dépendance de hasard.
    pub struct SplitMix64(pub u64);

    impl SplitMix64 {
        pub fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }

        pub fn fill(&mut self, out: &mut [u8]) {
            for chunk in out.chunks_mut(8) {
                let v = self.next().to_le_bytes();
                chunk.copy_from_slice(&v[..chunk.len()]);
            }
        }
    }

    /// État aléatoire ; avec `with_inactive`, environ une voie sur cinq est inactive.
    pub fn random_state(rng: &mut SplitMix64, with_inactive: bool) -> FrameState {
        let mut s = FrameState::default();
        for tile in s.tiles.iter_mut() {
            for lane in tile.iter_mut() {
                if with_inactive && rng.next() % 5 == 0 {
                    *lane = None;
                } else {
                    let mut w = [0u8; WORD_BYTES];
                    rng.fill(&mut w);
                    *lane = Some(w);
                }
            }
        }
        s
    }
}
