//! Permutation π des cellules de données d'un état (ADR 0012 D3), identique pour tous les états :
//! Fisher-Yates sur SplitMix64. Le flux lu par le décodeur est `flux[i] = cellule[π[i]]` ; le
//! bloc `j` d'un code de longueur `n` prend `flux[j·n .. (j+1)·n]`, le reste (moins d'un bloc)
//! est perdu à chaque état.
//!
//! Deux graines : celle de l'entrelacement « etat » du labo (`softcode.rs`, `CodesOptions::seed`
//! = `0x434F_4445_5300_0001`, graine `mix64(seed ⊕ n)`), pour comparer bloc à bloc au labo, et
//! celle de FF1 (`FF1_PERM_SEED ⊕ n`, ADR 0012 D3), qui ne se compare qu'en nombre de blocs.

use vq_softfec::prng::{mix64, SplitMix};

/// Graine de l'entrelacement « etat » du labo.
pub const LAB_STATE_SEED: u64 = 0x434F_4445_5300_0001;
/// Constante de la permutation FF1 (« FF1PERM1 »).
pub const FF1_PERM_SEED: u64 = 0x4646_3150_4552_4D31;

/// Permutation pseudo-aléatoire de `0..len` (Fisher-Yates, graine `seed`), comme le labo.
pub fn permutation(len: usize, seed: u64) -> Vec<u32> {
    let mut p: Vec<u32> = (0..len as u32).collect();
    let mut rng = SplitMix::new(seed);
    for i in (1..len).rev() {
        let j = rng.below(i + 1);
        p.swap(i, j);
    }
    p
}

/// Permutation de l'entrelacement « etat » du labo pour `len` cellules.
pub fn lab_state(len: usize) -> Vec<u32> {
    permutation(len, mix64(LAB_STATE_SEED ^ len as u64))
}

/// Permutation π de FF1 pour `len` cellules de données.
pub fn ff1(len: usize) -> Vec<u32> {
    permutation(len, FF1_PERM_SEED ^ len as u64)
}

/// Applique `perm` : `out[i] = src[perm[i]]`.
pub fn apply<T: Copy>(src: &[T], perm: &[u32], out: &mut Vec<T>) {
    out.clear();
    out.extend(perm.iter().map(|&p| src[p as usize]));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permutations_are_bijective_and_distinct() {
        for n in [1usize, 2, 17, 1000] {
            let mut a = lab_state(n);
            let b = ff1(n);
            if n > 2 {
                assert_ne!(a, b);
            }
            a.sort_unstable();
            assert_eq!(a, (0..n as u32).collect::<Vec<_>>());
        }
    }

    /// Vecteur de la spécification (`research/reports/FF1_L3_format.md` §2.4), recalculé par un
    /// script Python indépendant : graine `0x4646_3150_4552_4D31 ⊕ D`, état SplitMix64 = graine,
    /// pour `i = D − 1 … 1` : `j = (next_u64 · (i + 1)) >> 64` (produit 128 bits), échange
    /// `p[i]`, `p[j]`.
    #[test]
    fn ff1_permutation_matches_the_specification_vector() {
        assert_eq!(
            ff1(16),
            vec![5, 7, 2, 13, 3, 12, 11, 9, 4, 15, 6, 0, 10, 1, 8, 14]
        );
        let p = ff1(1_102_500);
        assert_eq!(
            p[..8],
            [682_715, 1_087_929, 578_105, 256_978, 359_276, 560_440, 817_752, 889_390]
        );
        assert_eq!(p[p.len() - 4..], [59_377, 670_279, 700_102, 547_049]);
    }
}
