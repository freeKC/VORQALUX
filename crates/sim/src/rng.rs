//! Aléa reproductible : dérivation de clés ChaCha par domaine, gaussiennes, Gilbert-Elliott.
//!
//! Chaque usage (bruit, horloge, écran) dispose de son propre domaine, de sorte qu'ajouter un
//! tirage dans l'un ne décale jamais les tirages des autres : une même seed reste comparable
//! entre deux configurations qui ne diffèrent que sur un aspect.

use rand_chacha::rand_core::{Rng, SeedableRng};
use rand_chacha::{ChaCha20Rng, ChaCha8Rng};
use serde::{Deserialize, Serialize};

use crate::error::{check_prob, SimError};

/// Domaines de dérivation (valeurs arbitraires mais figées : les changer casse la reproductibilité).
pub(crate) const DOMAIN_NOISE: u64 = 0x6e6f_6973_6500_0001;
pub(crate) const DOMAIN_CLOCK: u64 = 0x636c_6f63_6b00_0002;
pub(crate) const DOMAIN_DISPLAY: u64 = 0x6469_7370_6c00_0003;

/// Clé ChaCha 256 bits dérivée de la seed maîtresse pour un domaine.
pub(crate) fn derive_key(seed: u64, domain: u64) -> [u8; 32] {
    let mut master = ChaCha20Rng::seed_from_u64(seed);
    master.set_stream(domain);
    let mut key = [0u8; 32];
    master.fill_bytes(&mut key);
    key
}

/// Générateur positionné : flux `stream`, à partir du mot `word_pos`. Permet un accès direct
/// (par ligne, par présentation) indépendant de l'ordre d'exécution des threads.
pub(crate) fn positioned_rng(key: &[u8; 32], stream: u64, word_pos: u128) -> ChaCha8Rng {
    let mut rng = ChaCha8Rng::from_seed(*key);
    rng.set_stream(stream);
    rng.set_word_pos(word_pos);
    rng
}

/// Uniforme dans `[0, 1)` sur 53 bits.
#[inline]
pub(crate) fn uniform01<R: Rng + ?Sized>(rng: &mut R) -> f64 {
    (rng.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
}

/// Paire de gaussiennes centrées réduites indépendantes (méthode polaire de Marsaglia :
/// pas de trigonométrie, un logarithme et une racine par paire).
#[inline]
pub(crate) fn gaussian_pair<R: Rng + ?Sized>(rng: &mut R) -> (f64, f64) {
    const SCALE: f64 = 1.0 / (1u64 << 31) as f64;
    loop {
        let u = (rng.next_u32() as f64 + 0.5) * SCALE - 1.0;
        let v = (rng.next_u32() as f64 + 0.5) * SCALE - 1.0;
        let s = u * u + v * v;
        if s < 1.0 && s > 0.0 {
            let f = (-2.0 * s.ln() / s).sqrt();
            return (u * f, v * f);
        }
    }
}

/// Tables de la méthode ziggurat (Marsaglia & Tsang 2000, variante de Doornik 2005 à
/// 128 couches) : `x[i]` bornes des couches, `f[i] = exp(-x[i]^2 / 2)`.
struct Ziggurat {
    x: [f64; 129],
    f: [f64; 129],
}

/// Abscisse de départ de la queue et aire commune des couches, pour 128 couches.
const ZIG_R: f64 = 3.442_619_855_899;
const ZIG_V: f64 = 9.912_563_035_262_17e-3;

fn ziggurat() -> &'static Ziggurat {
    static TABLES: std::sync::OnceLock<Ziggurat> = std::sync::OnceLock::new();
    TABLES.get_or_init(|| {
        let pdf = |x: f64| (-0.5 * x * x).exp();
        let mut x = [0f64; 129];
        x[0] = ZIG_V / pdf(ZIG_R);
        x[1] = ZIG_R;
        for i in 2..128 {
            x[i] = (-2.0 * (ZIG_V / x[i - 1] + pdf(x[i - 1])).ln()).sqrt();
        }
        x[128] = 0.0;
        let mut f = [0f64; 129];
        for i in 0..129 {
            f[i] = pdf(x[i]);
        }
        Ziggurat { x, f }
    })
}

/// Gaussienne centrée réduite par ziggurat : dans ~99 % des cas un seul mot de 32 bits
/// (7 bits de couche, 1 bit de signe, 24 bits d'abscisse) et une multiplication, sans
/// logarithme ni racine : le bruit d'une image 1080p demande 2 millions de tirages.
/// La résolution de 24 bits par couche est très en deçà du pas de quantification 8 bits.
#[inline]
pub(crate) fn gaussian<R: Rng + ?Sized>(rng: &mut R) -> f64 {
    let z = ziggurat();
    loop {
        let bits = rng.next_u32();
        let i = (bits & 0x7f) as usize;
        let sign = if bits & 0x80 != 0 { -1.0 } else { 1.0 };
        let u = ((bits >> 8) as f64 + 0.5) * (1.0 / (1u32 << 24) as f64);
        let x = u * z.x[i];
        if x < z.x[i + 1] {
            return sign * x;
        }
        if i == 0 {
            // Queue au-delà de R (Marsaglia 1964).
            loop {
                let a = -(1.0 - uniform01(rng)).ln() / ZIG_R;
                let b = -(1.0 - uniform01(rng)).ln();
                if 2.0 * b > a * a {
                    return sign * (ZIG_R + a);
                }
            }
        }
        // Coin de la couche : acceptation sous la densité.
        if z.f[i] + uniform01(rng) * (z.f[i + 1] - z.f[i]) < (-0.5 * x * x).exp() {
            return sign * x;
        }
    }
}

/// Modèle de pertes en rafale de Gilbert-Elliott (chaîne de Markov à deux états).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GilbertElliott {
    /// Probabilité de passer de l'état bon à l'état mauvais à chaque image.
    pub p_good_to_bad: f64,
    /// Probabilité de revenir à l'état bon.
    pub p_bad_to_good: f64,
    /// Probabilité de perte dans l'état bon.
    pub loss_good: f64,
    /// Probabilité de perte dans l'état mauvais.
    pub loss_bad: f64,
}

impl GilbertElliott {
    /// Aucune perte.
    pub fn none() -> Self {
        GilbertElliott {
            p_good_to_bad: 0.0,
            p_bad_to_good: 1.0,
            loss_good: 0.0,
            loss_bad: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), SimError> {
        check_prob("loss.p_good_to_bad", self.p_good_to_bad)?;
        check_prob("loss.p_bad_to_good", self.p_bad_to_good)?;
        check_prob("loss.loss_good", self.loss_good)?;
        check_prob("loss.loss_bad", self.loss_bad)?;
        Ok(())
    }

    /// Probabilité stationnaire de l'état mauvais.
    pub fn stationary_bad(&self) -> f64 {
        let s = self.p_good_to_bad + self.p_bad_to_good;
        if s <= 0.0 {
            0.0
        } else {
            self.p_good_to_bad / s
        }
    }

    /// Taux de perte moyen à long terme : `pi_B * loss_bad + pi_G * loss_good`.
    pub fn mean_loss_rate(&self) -> f64 {
        let pb = self.stationary_bad();
        pb * self.loss_bad + (1.0 - pb) * self.loss_good
    }
}

/// État courant de la chaîne (démarre dans l'état bon).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GilbertElliottState {
    pub bad: bool,
}

impl GilbertElliottState {
    /// Tire la perte de l'image courante puis fait évoluer l'état ; renvoie `true` si perdue.
    pub fn step<R: Rng + ?Sized>(&mut self, model: &GilbertElliott, rng: &mut R) -> bool {
        let p_loss = if self.bad {
            model.loss_bad
        } else {
            model.loss_good
        };
        let lost = uniform01(rng) < p_loss;
        let u = uniform01(rng);
        if self.bad {
            if u < model.p_bad_to_good {
                self.bad = false;
            }
        } else if u < model.p_good_to_bad {
            self.bad = true;
        }
        lost
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaussian_moments() {
        let mut rng = positioned_rng(&derive_key(7, DOMAIN_NOISE), 0, 0);
        let n = 200_000;
        let (mut s1, mut s2, mut s4) = (0.0, 0.0, 0.0);
        for _ in 0..n / 2 {
            let (a, b) = gaussian_pair(&mut rng);
            for z in [a, b] {
                s1 += z;
                s2 += z * z;
                s4 += z * z * z * z;
            }
        }
        let n = n as f64;
        let mean = s1 / n;
        let var = s2 / n - mean * mean;
        assert!(mean.abs() < 0.01, "moyenne {mean}");
        assert!((var - 1.0).abs() < 0.015, "variance {var}");
        // Kurtosis 3 : écarte une approximation par somme d'uniformes.
        assert!((s4 / n - 3.0).abs() < 0.08, "kurtosis {}", s4 / n);
    }

    #[test]
    fn ziggurat_moments_and_tails() {
        let mut rng = positioned_rng(&derive_key(11, DOMAIN_NOISE), 0, 0);
        let n = 1_000_000usize;
        let (mut s1, mut s2, mut s4) = (0.0, 0.0, 0.0);
        let (mut over2, mut over3) = (0usize, 0usize);
        for _ in 0..n {
            let z = gaussian(&mut rng);
            s1 += z;
            s2 += z * z;
            s4 += z * z * z * z;
            over2 += (z.abs() > 2.0) as usize;
            over3 += (z.abs() > 3.5) as usize;
        }
        let nf = n as f64;
        assert!((s1 / nf).abs() < 0.005);
        assert!((s2 / nf - 1.0).abs() < 0.006, "variance {}", s2 / nf);
        assert!((s4 / nf - 3.0).abs() < 0.04, "kurtosis {}", s4 / nf);
        // P(|Z| > 2) = 0.0455 ; P(|Z| > 3.5) = 4.65e-4 (la queue est bien produite).
        assert!((over2 as f64 / nf - 0.0455).abs() < 0.001);
        assert!((over3 as f64 / nf - 4.65e-4).abs() < 1e-4);
        let z = ziggurat();
        // Toutes les couches ont la même aire V (vérifie la construction de la table).
        for i in 1..127 {
            let area = z.x[i] * (z.f[i + 1] - z.f[i]);
            assert!((area - ZIG_V).abs() < 1e-9, "couche {i} : {area}");
        }
    }

    #[test]
    fn positioned_streams_are_independent_and_reproducible() {
        let key = derive_key(1, DOMAIN_NOISE);
        let a = positioned_rng(&key, 3, 1 << 32).next_u64();
        let b = positioned_rng(&key, 3, 1 << 32).next_u64();
        let c = positioned_rng(&key, 4, 1 << 32).next_u64();
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_ne!(derive_key(1, DOMAIN_NOISE), derive_key(1, DOMAIN_CLOCK));
    }
}
