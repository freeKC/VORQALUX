//! Étalonnage des LLR (ADR 0012 D3) : valeur souple d'une cellule → LLR `i8` à l'échelle
//! [`vq_softfec::LLR_SCALE`] (8 pas par népère, saturation ± 127 ; positif = bit 0 probable,
//! bit 1 = cellule blanche).
//!
//! Deux variantes AVEUGLES, seules présentes dans le produit :
//! - [`pilots`] (variante a) : table apprise sur les seuls pilotes, dont le niveau est connu du
//!   récepteur par le format ; ne reçoit que des valeurs reçues, les positions et niveaux des
//!   pilotes ([`crate::assemble::AssembledState`] ne contient aucune vérité) ;
//! - [`mixture`] (variante b) : mélange à deux composantes ajusté sur la distribution des
//!   valeurs reçues des cellules de données elles-mêmes, sans aucun bit connu.
//!
//! La troisième variante mesurée par le lot L1, (o) ORACLE (modèles du labo estimés sur les bits
//! émis), reçoit des bits de données : elle est dans l'outil de rejeu
//! (`crates/fast/labreplay/src/oracle.rs`), pas ici.
//!
//! Chaîne sans fonction de la libm pour la variante a ([`log2_q16`] entier, arithmétique
//! entière) : PC et téléphone produisent les mêmes tables à partir des mêmes valeurs. La
//! variante b utilise `exp` / `ln` en `f64` (mesure seulement).

pub mod mixture;
pub mod pilots;

use crate::layout::CellGrid;

/// `8 · ln 2` en virgule fixe Q20 (`round(5,545177… × 2²⁰)`).
const EIGHT_LN2_Q20: i64 = 5_814_540;

/// LLR maximal en `i8`.
pub const LLR_I8_MAX: i32 = 127;

/// `log2(x)` en virgule fixe Q16, entiers seulement (`x ≥ 1` ; 0 rend 0). Erreur < 2⁻¹⁵.
pub fn log2_q16(x: u64) -> i64 {
    if x == 0 {
        return 0;
    }
    let n = 63 - i64::from(x.leading_zeros());
    // Mantisse dans [1, 2) en Q30.
    let mut y: u64 = if n >= 30 {
        x >> (n - 30)
    } else {
        x << (30 - n)
    };
    let mut frac = 0i64;
    for i in 1..=16 {
        y = (y * y) >> 30;
        if y >= 2u64 << 30 {
            y >>= 1;
            frac |= 1 << (16 - i);
        }
    }
    (n << 16) | frac
}

/// `round(8 · ln 2 · Δ / 2¹⁶)` pour `Δ` en Q16 : un écart de log2 converti en LLR à l'échelle 8
/// (non saturé). Arrondi symétrique, entiers seulement.
pub fn llr8_from_log2_diff(delta_q16: i64) -> i64 {
    let p = delta_q16 * EIGHT_LN2_Q20;
    let half = 1i64 << 35;
    if p >= 0 {
        (p + half) >> 36
    } else {
        -((-p + half) >> 36)
    }
}

/// Sature une valeur à ± 127.
#[inline]
pub fn sat_i8(v: i64) -> i8 {
    v.clamp(-i64::from(LLR_I8_MAX), i64::from(LLR_I8_MAX)) as i8
}

/// Classe de nombre d'observations (0 : une observation ; 1 : deux ou plus).
#[inline]
pub fn nobs_class(n: u8) -> usize {
    usize::from(n >= 2)
}

/// Nombre de classes de [`nobs_class`].
pub const NOBS_CLASSES: usize = 2;

/// Zones au plus par axe (réglages `rx`, `ry` des variantes a et b).
pub const MAX_ZONES_PER_AXIS: u32 = 64;

/// Découpage `rx × ry` valide : `1 ≤ rx, ry ≤` [`MAX_ZONES_PER_AXIS`].
#[inline]
pub fn zones_valid(rx: u32, ry: u32) -> bool {
    (1..=MAX_ZONES_PER_AXIS).contains(&rx) && (1..=MAX_ZONES_PER_AXIS).contains(&ry)
}

/// Zone de la cellule `(cx, cy)` dans un découpage `rx × ry` de la grille (`rx` ou `ry` nul est
/// traité comme 1 ; les constructeurs des variantes refusent ces réglages).
#[inline]
pub fn region_of(grid: &CellGrid, cx: u32, cy: u32, rx: u32, ry: u32) -> usize {
    let (rx, ry) = (u64::from(rx.max(1)), u64::from(ry.max(1)));
    let i = (u64::from(cx) * rx / u64::from(grid.cols.max(1))).min(rx - 1);
    let j = (u64::from(cy) * ry / u64::from(grid.rows.max(1))).min(ry - 1);
    (j * rx + i) as usize
}

/// Table y → LLR `i8` sur `[lo, hi)` en cases égales (valeurs extérieures dans les cases
/// extrêmes, comme le modèle `hist` du labo).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BinTable {
    /// Bas de la plage (×1000, entier pour la comparaison exacte des tables).
    pub lo_milli: i32,
    /// Haut de la plage (×1000).
    pub hi_milli: i32,
    /// LLR par case.
    pub table: Vec<i8>,
}

impl BinTable {
    /// Case de la valeur `y`.
    #[inline]
    pub fn bin(&self, y: f32) -> usize {
        let (lo, hi) = (self.lo_milli as f32 / 1000.0, self.hi_milli as f32 / 1000.0);
        let n = self.table.len();
        let t = (y - lo) / (hi - lo) * n as f32;
        (t.max(0.0) as usize).min(n - 1)
    }

    /// LLR de la valeur `y`.
    #[inline]
    pub fn llr(&self, y: f32) -> i8 {
        self.table[self.bin(y)]
    }

    /// Table apprise sur des comptes par case (`c0` : cellules émises noires, `c1` : blanches),
    /// lissés de ½ par case ; avec `monotone`, régression isotone (LLR non croissant avec y,
    /// pondérée par les comptes), et les cases vides prennent la valeur de la case renseignée la
    /// plus proche. Entiers seulement. `None` si un niveau n'a aucun compte.
    pub fn from_counts(
        lo_milli: i32,
        hi_milli: i32,
        c0: &[u64],
        c1: &[u64],
        monotone: bool,
    ) -> Option<BinTable> {
        let nb = c0.len();
        if nb == 0 || c1.len() != nb {
            return None;
        }
        let (n0, n1): (u64, u64) = (c0.iter().sum(), c1.iter().sum());
        if n0 == 0 || n1 == 0 {
            return None;
        }
        let b = nb as u64;
        // λ·8 = 8 ln2 · [log2(2c0+1) − log2(2n0+B) − log2(2c1+1) + log2(2n1+B)].
        let base = log2_q16(2 * n1 + b) - log2_q16(2 * n0 + b);
        let raw: Vec<i64> = (0..nb)
            .map(|i| llr8_from_log2_diff(log2_q16(2 * c0[i] + 1) - log2_q16(2 * c1[i] + 1) + base))
            .collect();
        let w: Vec<u64> = (0..nb).map(|i| c0[i] + c1[i]).collect();
        let vals = if monotone {
            isotone_non_increasing(&raw, &w)
        } else {
            raw
        };
        Some(BinTable {
            lo_milli,
            hi_milli,
            table: vals.into_iter().map(sat_i8).collect(),
        })
    }
}

/// Régression isotone non croissante pondérée (pool-adjacent-violators), entiers seulement ;
/// les cases de poids nul prennent la valeur de la case pondérée la plus proche (la plus basse
/// à égalité).
pub fn isotone_non_increasing(v: &[i64], w: &[u64]) -> Vec<i64> {
    // Blocs (somme pondérée, poids, première case, dernière case) sur les cases pondérées.
    let mut blocks: Vec<(i128, u128, usize, usize)> = Vec::new();
    for i in 0..v.len() {
        if w[i] == 0 {
            continue;
        }
        blocks.push((i128::from(v[i]) * i128::from(w[i]), u128::from(w[i]), i, i));
        while blocks.len() >= 2 {
            let n = blocks.len();
            let (s1, w1, _, _) = blocks[n - 2];
            let (s2, w2, _, e2) = blocks[n - 1];
            // Violation si moyenne(bloc précédent) < moyenne(bloc courant).
            if s1 * w2 as i128 >= s2 * w1 as i128 {
                break;
            }
            blocks.pop();
            let last = blocks.last_mut().expect("deux blocs");
            last.0 = s1 + s2;
            last.1 = w1 + w2;
            last.3 = e2;
        }
    }
    let mut out = vec![0i64; v.len()];
    if blocks.is_empty() {
        return out;
    }
    let mean = |s: i128, w: u128| -> i64 {
        let w = w as i128;
        let q = if s >= 0 {
            (2 * s + w) / (2 * w)
        } else {
            -((-2 * s + w) / (2 * w))
        };
        q as i64
    };
    let mut defined = vec![None; v.len()];
    for &(s, wt, a, e) in &blocks {
        let m = mean(s, wt);
        for d in defined.iter_mut().take(e + 1).skip(a) {
            *d = Some(m);
        }
    }
    // Cases sans poids à l'intérieur d'un bloc : déjà couvertes ; ailleurs, plus proche voisine.
    let known: Vec<usize> = (0..v.len())
        .filter(|&i| w[i] > 0 || defined[i].is_some())
        .collect();
    for (i, o) in out.iter_mut().enumerate() {
        *o = match defined[i] {
            Some(m) => m,
            None => {
                let lo = known.iter().rev().find(|&&k| k < i).copied();
                let hi = known.iter().find(|&&k| k > i).copied();
                let k = match (lo, hi) {
                    (Some(a), Some(b)) => {
                        if i - a <= b - i {
                            a
                        } else {
                            b
                        }
                    }
                    (Some(a), None) => a,
                    (None, Some(b)) => b,
                    (None, None) => continue,
                };
                defined[k].unwrap_or(0)
            }
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_log2_is_accurate() {
        for x in [
            1u64,
            2,
            3,
            5,
            7,
            10,
            100,
            1000,
            65_537,
            1 << 40,
            u64::MAX / 3,
        ] {
            let got = log2_q16(x) as f64 / 65_536.0;
            let want = (x as f64).log2();
            assert!((got - want).abs() < 4e-5, "{x} : {got} contre {want}");
        }
        // 8·ln(e²) ≈ 16 : log2(e²) = 2,885 4 → 16.
        assert_eq!(llr8_from_log2_diff(189_097), 16);
        assert_eq!(llr8_from_log2_diff(-189_097), -16);
    }

    #[test]
    fn table_from_counts_is_monotone_and_symmetric() {
        let c0 = [50u64, 40, 20, 5, 1, 0, 0, 0];
        let c1 = [0u64, 0, 1, 5, 20, 40, 50, 0];
        let t = BinTable::from_counts(-500, 1500, &c0, &c1, true).unwrap();
        assert!(t.table.windows(2).all(|w| w[0] >= w[1]), "{:?}", t.table);
        assert_eq!(t.table[3], 0);
        assert_eq!(t.table[2], -t.table[4]);
        // Case vide en haut : valeur de la plus proche renseignée.
        assert_eq!(t.table[7], t.table[6]);
        assert_eq!(t.llr(-10.0), t.table[0]);
        assert_eq!(t.llr(10.0), t.table[7]);
    }

    #[test]
    fn isotone_pools_violators() {
        let v = [10i64, 12, 4, 5, -3];
        let w = [1u64, 1, 1, 1, 1];
        assert_eq!(isotone_non_increasing(&v, &w), vec![11, 11, 5, 5, -3]);
    }
}
