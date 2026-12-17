//! Générateur public de la trame lab-frame v2 (`research/lab/docs/FORMAT.md` §2), recopié du labo
//! (`research/lab/crates/vq-lab-core/src/prng.rs`).
//!
//! Il fait partie du FORMAT : un récepteur réel le connaît, comme il connaît la géométrie. Il
//! donne les niveaux des PILOTES (flux 3), que le front utilise pour l'égalisation et le
//! recalage aveugles. Cette crate ne nomme aucun autre flux : les symboles de données (flux 1),
//! vérité terrain du rejeu, ne sont tirés que par les tests et par l'outil de rejeu
//! (`labreplay`, au moyen du code du labo).

use vq_softfec::prng::{mix64, word, GAMMA};

/// Flux des niveaux des pilotes (connu du récepteur).
pub const STREAM_PILOT: u32 = 3;

/// Incorpore `x` dans la clé `k`.
#[inline]
pub const fn absorb(k: u64, x: u64) -> u64 {
    mix64(k ^ mix64(x.wrapping_add(GAMMA)))
}

/// Clé d'un flux : graine de campagne, condition, état, numéro de flux.
#[inline]
pub const fn stream_key(seed: u64, cond: u16, state: u32, stream: u32) -> u64 {
    let k = mix64(seed.wrapping_add(GAMMA));
    let k = absorb(k, cond as u64);
    let k = absorb(k, state as u64);
    absorb(k, stream as u64)
}

/// Symbole `j` de `bits` bits (1..=16) du flux de clé `key`.
#[inline]
pub fn symbol(key: u64, j: u64, bits: u32) -> u16 {
    let spw = u64::from(64 / bits);
    let w = word(key, j / spw);
    ((w >> (u64::from(bits) * (j % spw))) & ((1u64 << bits) - 1)) as u16
}

/// Niveaux de tous les pilotes d'un état, canal 0 (`FORMAT.md` §5.1 : niveau du pilote `idx` =
/// `symbol_16(flux 3, 3·idx + ch) mod L`).
pub fn pilot_levels(seed: u64, cond: u16, state: u32, count: usize, levels: u16) -> Vec<u8> {
    let key = stream_key(seed, cond, state, STREAM_PILOT);
    (0..count as u64)
        .map(|i| (symbol(key, i * 3, 16) % levels.max(1)) as u8)
        .collect()
}

/// Code de Gray binaire réfléchi.
#[inline]
pub const fn gray(n: u32) -> u32 {
    n ^ (n >> 1)
}

/// Inverse du code de Gray.
#[inline]
pub const fn gray_inverse(mut g: u32) -> u32 {
    let mut n = g;
    while g > 1 {
        g >>= 1;
        n ^= g;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vecteurs de `FORMAT.md` §2.1 (identiques à `prng::tests` du labo).
    #[test]
    fn format_vectors() {
        let k = stream_key(1, 0, 0, 1);
        assert_eq!(k, 0xC6A1_79F9_C82D_C1BF);
        assert_eq!(word(k, 0), 0x1A17_B2AA_28E7_B1BF);
        assert_eq!(word(k, 2), 0xB95F_990C_92E0_5AE9);
        let sym: Vec<u16> = (0..8).map(|j| symbol(k, j, 2)).collect();
        assert_eq!(sym, vec![3, 3, 3, 2, 1, 0, 3, 2]);
        assert_eq!(
            stream_key(0x5641_4C41_4230_0001, 7, 123_456, 2),
            0xBBF3_B104_1585_FAE4
        );
        for n in 0..256u32 {
            assert_eq!(gray_inverse(gray(n)), n);
        }
    }
}
