//! Générateur SplitMix64, recopié du labo (`research/lab/crates/vq-lab-core/src/prng.rs` pour [`mix64`]
//! et [`GAMMA`], `ldpc.rs` pour [`SplitMix`]) : la construction des codes en dépend bit à bit.
//! Toute modification change les matrices de parité (test `tests/lab_conformance.rs`).

/// Incrément de Weyl de SplitMix64 (partie fractionnaire du nombre d'or).
pub const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;

/// Finaliseur de SplitMix64.
#[inline]
pub const fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Mot `i` du flux SplitMix64 initialisé à `key` (accès direct) : `mix64(key + (i + 1)·G)`.
#[inline]
pub const fn word(key: u64, i: u64) -> u64 {
    mix64(key.wrapping_add(i.wrapping_add(1).wrapping_mul(GAMMA)))
}

/// Générateur SplitMix64 à graine fixée.
#[derive(Clone, Debug)]
pub struct SplitMix(u64);

impl SplitMix {
    /// Générateur de graine `seed`.
    pub fn new(seed: u64) -> SplitMix {
        SplitMix(seed)
    }

    /// Mot suivant.
    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(GAMMA);
        mix64(self.0)
    }

    /// Entier uniforme dans `[0, n)` (`n > 0`), par multiplication 64 × 64 → 128 bits.
    #[inline]
    pub fn below(&mut self, n: usize) -> usize {
        ((u128::from(self.next_u64()) * n as u128) >> 64) as usize
    }

    /// Réel uniforme dans `]0, 1[`.
    #[inline]
    pub fn unit(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }

    /// Gaussienne centrée réduite (Box-Muller ; `ln` et `cos` de la bibliothèque mathématique
    /// de la plateforme : réservé aux simulations, jamais aux vecteurs de conformité).
    pub fn gaussian(&mut self) -> f64 {
        let (u, v) = (self.unit(), self.unit());
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }

    /// Gaussienne approchée PORTABLE (Irwin-Hall : somme de 12 uniformes moins 6, variance 1).
    /// Seules des opérations IEEE 754 de base (conversion, addition, multiplication) y
    /// interviennent : le résultat est identique bit à bit sur toute plateforme, ce qui en fait
    /// la source des vecteurs de conformité. Les queues sont tronquées à ± 6.
    pub fn gaussian_portable(&mut self) -> f64 {
        let mut s = 0.0f64;
        for _ in 0..12 {
            s += (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64);
        }
        s - 6.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitmix_reference_values() {
        // Valeurs de référence de SplitMix64 (graine 0), publiées avec l'algorithme.
        let mut g = SplitMix::new(0);
        assert_eq!(g.next_u64(), 0xE220_A839_7B1D_CDAF);
        assert_eq!(g.next_u64(), 0x6E78_9E6A_A1B9_65F4);
        assert_eq!(word(0, 0), 0xE220_A839_7B1D_CDAF);
        assert_eq!(word(0, 1), 0x6E78_9E6A_A1B9_65F4);
        for _ in 0..1000 {
            assert!(g.below(7) < 7);
            let u = g.unit();
            assert!(u > 0.0 && u < 1.0);
            let x = g.gaussian_portable();
            assert!((-6.0..=6.0).contains(&x));
        }
    }
}
