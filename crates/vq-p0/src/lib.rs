//! `vq-p0` : format et émission du profil P0 (voir `docs/ARCHITECTURE.md` §3.5), hors E/S.
//! Étape MIG-5 de `docs/product/SDK_ARCHITECTURE.md` § 17 : modules sortis de `vq-phy`,
//! déplacés à l'identique ; `vq-phy` (réception P0) les réexporte sous leurs anciens chemins
//! (`vq_phy::profile`, `vq_phy::aruco`, `vq_phy::haar`, `vq_phy::modulator`, `vq_phy::srgb`,
//! `vq_phy::p1` et les réexports de tête).
//!
//! * [`profile`] : géométrie normative P0 v1 (grille, tuiles, marqueurs, étalons, bordures,
//!   pilotes) et correspondances position ↔ coordonnées, partagées avec le démodulateur ;
//! * [`aruco`] : motifs `DICT_4X4_50` IDs 0..3 extraits d'OpenCV et ordre des coins ;
//! * [`haar`] : synthèse/analyse exactes (premier étage P0, deuxième étage P1) ;
//! * [`modulator`] : `FrameState` → canvas linéaire 416 × 224, rendu incrémental ;
//! * [`srgb`] : conversion sRGB 8 bits unique et placement entier au plus proche voisin ;
//! * [`p1`] : profil expérimental P1-Turbo (canvas 832 × 448, voies H2/V2/D2), compilé
//!   seulement avec la feature `experimental` (active par défaut ; règle DEP-6 de
//!   `docs/product/SDK_ARCHITECTURE.md` § 5, étape MIG-9e), comme le deuxième étage P1 de
//!   [`haar`].
//!
//! [`modulator::read_ideal`] reste la référence sans canal du démodulateur de `vq-phy`.

#![forbid(unsafe_code)]

pub mod aruco;
pub mod haar;
pub mod modulator;
#[cfg(feature = "experimental")]
pub mod p1;
pub mod profile;
pub mod srgb;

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
