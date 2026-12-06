//! Générateur pseudo-aléatoire déterministe du labo (contrat « séquences reproductibles »).
//!
//! Toute donnée affichée par le labo dérive de ce générateur ; l'analyse recalcule la vérité
//! terrain à partir de la seule campagne, sans aucun échange avec l'émetteur.
//!
//! # Définition normative (FORMAT.md §2)
//!
//! ```text
//! G        = 0x9E37_79B9_7F4A_7C15
//! mix64(z) : z ^= z >> 30 ; z *= 0xBF58_476D_1CE4_E5B9 ; z ^= z >> 27 ;
//!            z *= 0x94D0_49BB_1331_11EB ; z ^= z >> 31          (finaliseur SplitMix64)
//! absorb(k, x) = mix64(k ^ mix64(x + G))
//! key(seed, cond, state, stream) =
//!     absorb(absorb(absorb(mix64(seed + G), cond), state), stream)
//! word(key, i) = mix64(key + (i + 1)·G)        (i-ième sortie de SplitMix64 initialisé à key)
//! ```
//!
//! Toutes les opérations sont modulo 2^64. `word` est à accès direct : la cellule `j` d'un état
//! se calcule sans dérouler les précédentes, ce qui permet un rendu et une analyse parallèles.
//!
//! Extraction des symboles de `b` bits (1 ≤ b ≤ 16) : `spw = 64 / b` symboles par mot ;
//! `symbol(j) = (word(j / spw) >> (b · (j mod spw))) & (2^b − 1)`.
//! Octets : `byte(i) = (word(i / 8) >> (8 · (i mod 8))) & 0xFF` (petit-boutiste).

/// Incrément de Weyl de SplitMix64 (partie fractionnaire du nombre d'or).
pub const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;

/// Flux des symboles de données (mode non codé, cellules de remplissage du mode codé).
pub const STREAM_DATA: u32 = 1;
/// Flux des octets utiles du mode codé.
pub const STREAM_PAYLOAD: u32 = 2;
/// Flux des niveaux des pilotes.
pub const STREAM_PILOT: u32 = 3;
/// Premier flux réservé aux modulations externes (greffons) : `STREAM_PLUGIN + n`.
pub const STREAM_PLUGIN: u32 = 16;

/// Finaliseur de SplitMix64.
#[inline]
pub const fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Incorpore `x` dans la clé `k`.
#[inline]
pub const fn absorb(k: u64, x: u64) -> u64 {
    mix64(k ^ mix64(x.wrapping_add(GAMMA)))
}

/// Clé d'un flux : graine de campagne, indice de condition, indice d'état, numéro de flux.
#[inline]
pub const fn stream_key(seed: u64, cond: u16, state: u32, stream: u32) -> u64 {
    let k = mix64(seed.wrapping_add(GAMMA));
    let k = absorb(k, cond as u64);
    let k = absorb(k, state as u64);
    absorb(k, stream as u64)
}

/// Mot `i` du flux de clé `key` (accès direct).
#[inline]
pub const fn word(key: u64, i: u64) -> u64 {
    mix64(key.wrapping_add(i.wrapping_add(1).wrapping_mul(GAMMA)))
}

/// Flux déterministe à accès direct.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LabStream {
    key: u64,
}

impl LabStream {
    /// Flux identifié par (graine, condition, état, flux).
    pub const fn new(seed: u64, cond: u16, state: u32, stream: u32) -> LabStream {
        LabStream {
            key: stream_key(seed, cond, state, stream),
        }
    }

    /// Flux de clé brute (SplitMix64 initialisé à `key`).
    pub const fn from_key(key: u64) -> LabStream {
        LabStream { key }
    }

    /// Clé du flux.
    pub const fn key(&self) -> u64 {
        self.key
    }

    /// Mot `i`.
    #[inline]
    pub const fn word(&self, i: u64) -> u64 {
        word(self.key, i)
    }

    /// Symbole `j` de `bits` bits (1..=16).
    #[inline]
    pub fn symbol(&self, j: u64, bits: u32) -> u16 {
        debug_assert!((1..=16).contains(&bits));
        let spw = u64::from(64 / bits);
        let w = self.word(j / spw);
        let shift = bits as u64 * (j % spw);
        ((w >> shift) & ((1u64 << bits) - 1)) as u16
    }

    /// Remplit `out` avec les symboles `first..first+out.len()` (parcours séquentiel rapide).
    pub fn fill_symbols(&self, first: u64, bits: u32, out: &mut [u16]) {
        debug_assert!((1..=16).contains(&bits));
        let spw = u64::from(64 / bits);
        let mask = (1u64 << bits) - 1;
        let mut wi = first / spw;
        let mut w = self.word(wi);
        for (j, o) in (first..).zip(out.iter_mut()) {
            let wj = j / spw;
            if wj != wi {
                wi = wj;
                w = self.word(wi);
            }
            *o = ((w >> (u64::from(bits) * (j % spw))) & mask) as u16;
        }
    }

    /// Octet `i` (petit-boutiste dans chaque mot).
    #[inline]
    pub fn byte(&self, i: u64) -> u8 {
        (self.word(i / 8) >> (8 * (i % 8))) as u8
    }

    /// Remplit `out` avec les octets `first..first+out.len()`.
    pub fn fill_bytes(&self, first: u64, out: &mut [u8]) {
        let mut wi = u64::MAX;
        let mut w = 0u64;
        for (k, o) in out.iter_mut().enumerate() {
            let i = first + k as u64;
            if i / 8 != wi {
                wi = i / 8;
                w = self.word(wi);
            }
            *o = (w >> (8 * (i % 8))) as u8;
        }
    }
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

    #[test]
    fn splitmix64_reference_vector() {
        // Vecteur publié de SplitMix64 (graine 0) : la définition de `word` est exactement
        // SplitMix64, ce que ce test vérifie indépendamment des vecteurs propres au labo.
        assert_eq!(word(0, 0), 0xE220_A839_7B1D_CDAF);
        assert_eq!(word(0, 1), 0x6E78_9E6A_A1B9_65F4);
        assert_eq!(word(0, 2), 0x06C4_5D18_8009_454F);
    }

    #[test]
    fn lab_vectors_are_frozen() {
        // Vecteurs de FORMAT.md §2.3 : toute modification du générateur casse la reproductibilité
        // des campagnes déjà filmées et doit faire échouer ce test.
        let s = LabStream::new(1, 0, 0, STREAM_DATA);
        assert_eq!(s.key(), FROZEN_KEY1, "{:016X}", s.key());
        let got: Vec<u64> = (0..3).map(|i| s.word(i)).collect();
        assert_eq!(got, FROZEN_WORDS.to_vec(), "{got:016X?}");
        let s2 = LabStream::new(0x5641_4C41_4230_0001, 7, 123_456, STREAM_PAYLOAD);
        assert_eq!(s2.key(), FROZEN_KEY2, "{:016X}", s2.key());
        let sym: Vec<u16> = (0..8).map(|j| s.symbol(j, 2)).collect();
        assert_eq!(sym, vec![3, 3, 3, 2, 1, 0, 3, 2]);
    }

    /// Valeurs calculées une fois par cette implémentation et recopiées dans FORMAT.md.
    const FROZEN_WORDS: [u64; 3] = [
        0x1A17_B2AA_28E7_B1BF,
        0x2047_82B4_0224_2E05,
        0xB95F_990C_92E0_5AE9,
    ];
    const FROZEN_KEY2: u64 = 0xBBF3_B104_1585_FAE4;
    const FROZEN_KEY1: u64 = 0xC6A1_79F9_C82D_C1BF;

    #[test]
    fn symbols_random_access_matches_sequential() {
        let s = LabStream::new(42, 3, 9, STREAM_DATA);
        for bits in [1u32, 2, 3, 4, 5, 8, 12, 16] {
            let mut seq = vec![0u16; 500];
            s.fill_symbols(17, bits, &mut seq);
            for (k, &v) in seq.iter().enumerate() {
                assert_eq!(v, s.symbol(17 + k as u64, bits), "bits={bits} k={k}");
                assert!(u32::from(v) < (1 << bits));
            }
        }
        let mut b = vec![0u8; 20];
        s.fill_bytes(5, &mut b);
        assert_eq!(b[0], s.byte(5));
        assert_eq!(b[3], (s.word(1) & 0xFF) as u8);
    }

    #[test]
    fn symbols_are_roughly_uniform() {
        let s = LabStream::new(9, 1, 2, STREAM_DATA);
        let mut counts = [0u32; 16];
        for j in 0..160_000u64 {
            counts[s.symbol(j, 4) as usize] += 1;
        }
        for &c in &counts {
            assert!((9_500..10_500).contains(&c), "{counts:?}");
        }
    }

    #[test]
    fn distinct_identifiers_give_distinct_streams() {
        let base = stream_key(5, 1, 1, 1);
        assert_ne!(base, stream_key(6, 1, 1, 1));
        assert_ne!(base, stream_key(5, 2, 1, 1));
        assert_ne!(base, stream_key(5, 1, 2, 1));
        assert_ne!(base, stream_key(5, 1, 1, 2));
        // Permutation des champs : pas de collision triviale.
        assert_ne!(stream_key(5, 1, 2, 3), stream_key(5, 2, 1, 3));
    }

    #[test]
    fn gray_roundtrip_and_single_bit_steps() {
        for n in 0..1024u32 {
            assert_eq!(gray_inverse(gray(n)), n);
            assert_eq!((gray(n) ^ gray(n + 1)).count_ones(), 1);
        }
    }
}
