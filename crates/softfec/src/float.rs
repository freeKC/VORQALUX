//! Décodeur de RÉFÉRENCE en flottant : min-somme normalisé par couches, recopie du `MinSum` du
//! labo (`research/lab/crates/vq-lab-core/src/ldpc.rs`) avec le même ordre des opérations `f32`. Sur les
//! mêmes LLR il prend les mêmes décisions, au même nombre d'itérations (vecteurs produits par le
//! labo, test `tests/lab_conformance.rs`).
//!
//! Convention : LLR = `ln P(bit = 0) / P(bit = 1)`, positif = « 0 » probable, borné à
//! ± [`LLR_MAX`], `NaN` lu comme 0. Un LLR a posteriori exactement nul est décidé « 1 » (règle du
//! labo : un bloc entièrement effacé n'est jamais « décodé » en mot nul).
//!
//! Ce décodeur sert d'étalon ; le produit utilise le décodeur entier ([`crate::int`]).

use crate::code::LdpcCode;
use crate::LengthError;

/// LLR maximal admis à l'entrée (au-delà, la décision est certaine en `f32`).
pub const LLR_MAX: f32 = 40.0;

/// Décodeur min-somme normalisé par couches, en `f32`.
#[derive(Clone, Copy, Debug)]
pub struct FloatMinSum {
    /// Facteur de normalisation des messages ligne → colonne (`None` : celui du code).
    pub alpha: Option<f32>,
    /// Itérations au plus.
    pub max_iter: u32,
}

impl Default for FloatMinSum {
    fn default() -> Self {
        FloatMinSum {
            alpha: None,
            max_iter: 50,
        }
    }
}

/// Mémoire de travail réutilisable du décodeur flottant.
#[derive(Clone, Debug, Default)]
pub struct FloatScratch {
    l: Vec<f32>,
    r: Vec<f32>,
    q: Vec<f32>,
    /// Décisions dures du dernier décodage (bits 0/1).
    pub hard: Vec<u8>,
}

impl FloatScratch {
    /// Mémoire dimensionnée pour `code` (aucune allocation ensuite pour ce code).
    pub fn for_code(code: &LdpcCode) -> FloatScratch {
        FloatScratch {
            l: Vec::with_capacity(code.n()),
            r: Vec::with_capacity(code.edges()),
            q: vec![0.0; code.max_row_degree()],
            hard: Vec::with_capacity(code.n()),
        }
    }
}

/// Issue d'un décodage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// Syndrome nul atteint.
    pub converged: bool,
    /// Itérations effectuées (0 si l'entrée était déjà un mot de code).
    pub iterations: u32,
}

impl FloatMinSum {
    /// Décode `llr` (`n` valeurs) ; les décisions sont dans `scratch.hard`.
    pub fn decode(
        &self,
        code: &LdpcCode,
        llr: &[f32],
        s: &mut FloatScratch,
    ) -> Result<Outcome, LengthError> {
        if llr.len() != code.n() {
            return Err(LengthError {
                expected: code.n(),
                got: llr.len(),
            });
        }
        s.l.clear();
        s.l.extend(llr.iter().map(|&x| {
            if x.is_nan() {
                0.0
            } else {
                x.clamp(-LLR_MAX, LLR_MAX)
            }
        }));
        s.r.clear();
        s.r.resize(code.edges(), 0.0);
        s.q.resize(code.max_row_degree().max(s.q.len()), 0.0);
        let m = code.m();
        let alpha = self.alpha.unwrap_or(code.alpha());
        let mut iterations = 0;
        let mut converged = syndrome_ok(code, &s.l);
        while !converged && iterations < self.max_iter {
            iterations += 1;
            for r in 0..m {
                let a = code.row_ptr[r] as usize;
                let b = code.row_ptr[r + 1] as usize;
                let cols = &code.cols[a..b];
                let rr = &mut s.r[a..b];
                let q = &mut s.q[..b - a];
                let (mut min1, mut min2, mut imin, mut neg) =
                    (f32::INFINITY, f32::INFINITY, 0, false);
                for (t, ((&c, &re), qt)) in cols.iter().zip(rr.iter()).zip(q.iter_mut()).enumerate()
                {
                    let v = s.l[c as usize] - re;
                    *qt = v;
                    neg ^= v < 0.0;
                    let av = v.abs();
                    if av < min1 {
                        min2 = min1;
                        min1 = av;
                        imin = t;
                    } else if av < min2 {
                        min2 = av;
                    }
                }
                let (m1, m2) = (alpha * min1, alpha * min2);
                for (t, ((&c, re), &qt)) in cols.iter().zip(rr.iter_mut()).zip(q.iter()).enumerate()
                {
                    let mag = if t == imin { m2 } else { m1 };
                    let v = if neg ^ (qt < 0.0) { -mag } else { mag };
                    *re = v;
                    s.l[c as usize] = qt + v;
                }
            }
            converged = syndrome_ok(code, &s.l);
        }
        s.hard.clear();
        s.hard.extend(s.l.iter().map(|&x| hard_bit(x)));
        Ok(Outcome {
            converged,
            iterations,
        })
    }
}

/// Décision dure d'un LLR ; une égalité (`L = 0`) décide « 1 ».
#[inline]
fn hard_bit(l: f32) -> u8 {
    u8::from(l <= 0.0)
}

/// Syndrome nul pour les décisions dures de `l`.
fn syndrome_ok(code: &LdpcCode, l: &[f32]) -> bool {
    (0..code.m()).all(|r| {
        code.row(r)
            .iter()
            .fold(0u8, |a, &c| a ^ hard_bit(l[c as usize]))
            == 0
    })
}
