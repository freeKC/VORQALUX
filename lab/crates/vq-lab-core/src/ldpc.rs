//! Codes LDPC binaires reproductibles pour l'évaluation hors ligne des codes (CODES.md).
//!
//! Construction : code « répétition-accumulation irrégulier » (IRA) systématique. La matrice de
//! parité `H = [H_i | T]` (`m = n − k` lignes) a une partie d'information `H_i` creuse dont les
//! colonnes ont le degré donné par un profil, et une partie de parité `T` bidiagonale (la
//! colonne de parité `j` touche les lignes `j` et `j + 1`, la dernière la seule ligne `m − 1`).
//! L'encodeur est donc linéaire en temps et exact : `p_r = p_{r−1} ⊕ (⊕ des bits d'information
//! de la ligne r)`.
//!
//! Les arêtes de `H_i` sont placées une colonne après l'autre par un tirage pseudo-aléatoire à
//! graine fixée (SplitMix64 du labo), en remplissant d'abord les lignes les moins chargées et en
//! refusant toute ligne qui fermerait un cycle de longueur 4 : deux colonnes d'information ne
//! partagent jamais deux lignes, et une colonne d'information ne touche jamais deux lignes
//! consécutives (elle fermerait un cycle avec la colonne de parité qui les relie). C'est la
//! contrainte de distance 2 de la construction PEG, sans la recherche en largeur complète (le
//! graphe obtenu a une maille d'au moins 6, vérifiée par [`LdpcCode::has_four_cycles`]). Aucune
//! table externe : `(n, k, profil, graine)` détermine le code.
//!
//! Décodage : min-somme normalisé par couches (une couche = une ligne de `H`), facteur
//! `alpha`, arrêt dès que le syndrome est nul ou après `max_iter` itérations. Convention des
//! LLR : `ln P(bit = 0) / P(bit = 1)`, positif = « 0 » probable ; un LLR nul (égalité) est
//! décidé « 1 », donc compté faux dans l'évaluation ramenée au mot nul.

use std::collections::HashSet;

use crate::prng::{mix64, GAMMA};

/// LLR maximal admis à l'entrée du décodeur (au-delà, la décision est certaine en `f32`).
pub const LLR_MAX: f32 = 40.0;

/// Générateur SplitMix64 à graine fixée (construction et permutations reproductibles).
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

    /// Entier uniforme dans `[0, n)` (`n > 0`).
    #[inline]
    pub fn below(&mut self, n: usize) -> usize {
        ((u128::from(self.next_u64()) * n as u128) >> 64) as usize
    }

    /// Réel uniforme dans `]0, 1[`.
    #[inline]
    pub fn unit(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }

    /// Gaussienne centrée réduite (Box-Muller).
    pub fn gaussian(&mut self) -> f64 {
        let (u, v) = (self.unit(), self.unit());
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }
}

/// Permutation pseudo-aléatoire de `0..len` (Fisher-Yates, graine fixée).
pub fn permutation(len: usize, seed: u64) -> Vec<u32> {
    let mut p: Vec<u32> = (0..len as u32).collect();
    let mut rng = SplitMix::new(seed);
    for i in (1..len).rev() {
        let j = rng.below(i + 1);
        p.swap(i, j);
    }
    p
}

/// Profil de degrés des colonnes d'information : `(degré, poids relatif)`.
pub type Profile = Vec<(u32, u32)>;

/// Profil par défaut d'un rendement `num/den`, choisi parmi quelques candidats par mesure du
/// seuil sur canal gaussien synthétique (CODES.md §4) ; ce n'est pas une optimisation par
/// évolution de densité.
pub fn default_profile(num: u32, den: u32) -> Profile {
    let r = f64::from(num) / f64::from(den);
    if r <= 0.26 {
        vec![(6, 1)]
    } else if r <= 0.34 {
        vec![(4, 1)]
    } else if r <= 0.67 {
        vec![(3, 3), (10, 1)]
    } else {
        vec![(3, 5), (10, 1)]
    }
}

/// Normalisation du min-somme recommandée pour un rendement (même mesure que le profil) :
/// 0,9 jusqu'à 1/2 (lignes de faible degré, chaînes de parité de degré 2 sensibles à une
/// normalisation trop forte), 0,8 au-delà.
pub fn default_alpha(num: u32, den: u32) -> f32 {
    if 2 * num <= den {
        0.9
    } else {
        0.8
    }
}

/// Analyse un profil « 3:3,10:1 » (degré:poids, séparés par des virgules).
pub fn parse_profile(s: &str) -> Option<Profile> {
    let mut v = Vec::new();
    for part in s.split(',') {
        let (d, w) = part.split_once(':').unwrap_or((part, "1"));
        let d: u32 = d.trim().parse().ok()?;
        let w: u32 = w.trim().parse().ok()?;
        if d < 2 || w == 0 {
            return None;
        }
        v.push((d, w));
    }
    (!v.is_empty()).then_some(v)
}

/// Écrit un profil sous la forme acceptée par [`parse_profile`].
pub fn profile_string(p: &[(u32, u32)]) -> String {
    p.iter()
        .map(|(d, w)| format!("{d}:{w}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// Code LDPC IRA systématique : mot = `[information (k) | parité (n − k)]`.
#[derive(Clone, Debug)]
pub struct LdpcCode {
    /// Longueur.
    pub n: usize,
    /// Bits d'information.
    pub k: usize,
    /// Profil des colonnes d'information.
    pub profile: Profile,
    /// Graine de construction.
    pub seed: u64,
    /// Normalisation du min-somme recommandée (utilisée si le décodeur n'en impose pas).
    pub alpha: f32,
    /// Début de chaque ligne dans `cols` (`m + 1` entrées).
    row_ptr: Vec<u32>,
    /// Colonnes de chaque ligne, triées.
    cols: Vec<u32>,
}

/// Échec de construction (profil incompatible avec la contrainte de maille).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildError(pub String);

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl LdpcCode {
    /// Graine canonique d'un code `(n, k)` du labo.
    pub fn canonical_seed(n: usize, k: usize) -> u64 {
        mix64(0x4C44_5043_0000_0001 ^ ((n as u64) << 24) ^ k as u64)
    }

    /// Code `(n, k)` au profil par défaut de son rendement et à la graine canonique.
    pub fn standard(n: usize, num: u32, den: u32) -> Result<LdpcCode, BuildError> {
        if n % den as usize != 0 {
            return Err(BuildError(format!("n = {n} non divisible par {den}")));
        }
        let k = n / den as usize * num as usize;
        let mut c = LdpcCode::ira(n, k, &default_profile(num, den), Self::canonical_seed(n, k))?;
        c.alpha = default_alpha(num, den);
        Ok(c)
    }

    /// Construit un code IRA `(n, k)` au profil `profile`, graine `seed` (normalisation
    /// recommandée 0,8, à ajuster par le champ `alpha`).
    pub fn ira(
        n: usize,
        k: usize,
        profile: &[(u32, u32)],
        seed: u64,
    ) -> Result<LdpcCode, BuildError> {
        if k == 0 || k >= n || n > u32::MAX as usize / 2 {
            return Err(BuildError(format!("paramètres invalides n = {n}, k = {k}")));
        }
        let m = n - k;
        // Degrés des colonnes : répartition au plus fort reste, degrés élevés d'abord.
        let mut prof: Vec<(u32, u32)> = profile.to_vec();
        prof.sort_by_key(|p| std::cmp::Reverse(p.0));
        let wsum: u64 = prof.iter().map(|p| u64::from(p.1)).sum();
        if wsum == 0 || prof.iter().any(|p| p.0 < 2 || p.0 as usize > m / 3) {
            return Err(BuildError(format!(
                "profil {} incompatible avec m = {m}",
                profile_string(profile)
            )));
        }
        let mut degrees = Vec::with_capacity(k);
        let mut acc = 0u64;
        for (i, &(d, w)) in prof.iter().enumerate() {
            let target = if i + 1 == prof.len() {
                k as u64
            } else {
                (acc + u64::from(w) * k as u64 / wsum).min(k as u64)
            };
            let cnt = target.saturating_sub(degrees.len() as u64);
            degrees.extend(std::iter::repeat_n(d, cnt as usize));
            acc += u64::from(w) * k as u64 / wsum;
        }
        degrees.truncate(k);
        let edges: usize = degrees.iter().map(|&d| d as usize).sum();
        let mut rng = SplitMix::new(seed);
        let mut deg = vec![0u32; m];
        let mut cap = edges.div_ceil(m) as u32;
        let mut avail: Vec<u32> = (0..m as u32).collect();
        let mut pos: Vec<usize> = (0..m).collect();
        let mut pairs: HashSet<u64> = HashSet::with_capacity(edges * 3);
        let key = |a: u32, b: u32| -> u64 {
            let (a, b) = if a < b { (a, b) } else { (b, a) };
            (u64::from(a) << 32) | u64::from(b)
        };
        let mut rows: Vec<Vec<u32>> = vec![Vec::new(); m];
        let mut chosen: Vec<u32> = Vec::with_capacity(32);
        for (v, &d) in degrees.iter().enumerate() {
            chosen.clear();
            for _ in 0..d {
                let ok = |r: u32, chosen: &[u32], pairs: &HashSet<u64>| -> bool {
                    chosen
                        .iter()
                        .all(|&c| c != r && c.abs_diff(r) != 1 && !pairs.contains(&key(c, r)))
                };
                let mut pick = None;
                for _ in 0..96 {
                    if avail.is_empty() {
                        break;
                    }
                    let r = avail[rng.below(avail.len())];
                    if ok(r, &chosen, &pairs) {
                        pick = Some(r);
                        break;
                    }
                }
                if pick.is_none() {
                    // Repli : ligne admissible la moins chargée (départage pseudo-aléatoire).
                    let start = rng.below(m);
                    let mut best: Option<(u32, u32)> = None;
                    for t in 0..m {
                        let r = ((start + t) % m) as u32;
                        if ok(r, &chosen, &pairs) && best.is_none_or(|(_, bd)| deg[r as usize] < bd)
                        {
                            best = Some((r, deg[r as usize]));
                        }
                    }
                    pick = best.map(|b| b.0);
                }
                let Some(r) = pick else {
                    return Err(BuildError(format!(
                        "colonne {v} : aucune ligne admissible (profil {} trop dense pour n = {n}, k = {k})",
                        profile_string(profile)
                    )));
                };
                chosen.push(r);
                let ri = r as usize;
                deg[ri] += 1;
                if deg[ri] >= cap && pos[ri] != usize::MAX {
                    let p = pos[ri];
                    let last = *avail.last().expect("non vide");
                    avail.swap_remove(p);
                    if p < avail.len() {
                        pos[last as usize] = p;
                    }
                    pos[ri] = usize::MAX;
                }
                if avail.is_empty() {
                    cap += 1;
                    for (i, &dg) in deg.iter().enumerate() {
                        if dg < cap {
                            pos[i] = avail.len();
                            avail.push(i as u32);
                        }
                    }
                }
            }
            for a in 0..chosen.len() {
                for b in a + 1..chosen.len() {
                    pairs.insert(key(chosen[a], chosen[b]));
                }
                rows[chosen[a] as usize].push(v as u32);
            }
        }
        // Partie de parité bidiagonale.
        for (r, row) in rows.iter_mut().enumerate() {
            if r > 0 {
                row.push((k + r - 1) as u32);
            }
            row.push((k + r) as u32);
            row.sort_unstable();
        }
        let mut row_ptr = Vec::with_capacity(m + 1);
        let mut cols = Vec::with_capacity(edges + 2 * m);
        row_ptr.push(0u32);
        for row in &rows {
            cols.extend_from_slice(row);
            row_ptr.push(cols.len() as u32);
        }
        Ok(LdpcCode {
            n,
            k,
            profile: profile.to_vec(),
            seed,
            alpha: 0.8,
            row_ptr,
            cols,
        })
    }

    /// Lignes de contrôle.
    pub fn m(&self) -> usize {
        self.n - self.k
    }

    /// Rendement `k / n`.
    pub fn rate(&self) -> f64 {
        self.k as f64 / self.n as f64
    }

    /// Arêtes du graphe de Tanner.
    pub fn edges(&self) -> usize {
        self.cols.len()
    }

    /// Nom court (`LDPC(16128,8064)`).
    pub fn name(&self) -> String {
        format!("LDPC({},{})", self.n, self.k)
    }

    /// Colonnes de la ligne `r`.
    #[inline]
    pub fn row(&self, r: usize) -> &[u32] {
        &self.cols[self.row_ptr[r] as usize..self.row_ptr[r + 1] as usize]
    }

    /// Degré maximal des lignes.
    pub fn max_row_degree(&self) -> usize {
        (0..self.m()).map(|r| self.row(r).len()).max().unwrap_or(0)
    }

    /// Vrai si deux colonnes partagent deux lignes (cycle de longueur 4).
    pub fn has_four_cycles(&self) -> bool {
        let mut seen: HashSet<u64> = HashSet::new();
        for r in 0..self.m() {
            let row = self.row(r);
            for a in 0..row.len() {
                for b in a + 1..row.len() {
                    if !seen.insert((u64::from(row[a]) << 32) | u64::from(row[b])) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Mot de code systématique (bits 0/1) de `info` (`k` bits 0/1).
    pub fn encode(&self, info: &[u8]) -> Vec<u8> {
        assert_eq!(info.len(), self.k, "longueur d'information");
        let mut w = Vec::with_capacity(self.n);
        w.extend(info.iter().map(|b| b & 1));
        let mut prev = 0u8;
        for r in 0..self.m() {
            let mut s = prev;
            for &c in self.row(r) {
                if (c as usize) < self.k {
                    s ^= w[c as usize];
                }
            }
            w.push(s);
            prev = s;
        }
        w
    }

    /// Vrai si `word` (bits 0/1) satisfait tous les contrôles.
    pub fn is_codeword(&self, word: &[u8]) -> bool {
        word.len() == self.n
            && (0..self.m())
                .all(|r| self.row(r).iter().fold(0u8, |a, &c| a ^ word[c as usize]) == 0)
    }
}

/// Décodeur min-somme normalisé par couches.
#[derive(Clone, Copy, Debug)]
pub struct MinSum {
    /// Facteur de normalisation des messages ligne → colonne (`None` : celui du code).
    pub alpha: Option<f32>,
    /// Itérations au plus.
    pub max_iter: u32,
}

impl Default for MinSum {
    fn default() -> Self {
        MinSum {
            alpha: None,
            max_iter: 50,
        }
    }
}

/// Mémoire de travail d'un décodage (réutilisable).
#[derive(Clone, Debug, Default)]
pub struct DecodeScratch {
    l: Vec<f32>,
    r: Vec<f32>,
    q: Vec<f32>,
    /// Décisions dures du dernier décodage (bits 0/1).
    pub hard: Vec<u8>,
}

/// Issue d'un décodage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeOutcome {
    /// Syndrome nul atteint.
    pub converged: bool,
    /// Itérations effectuées (0 si l'entrée était déjà un mot de code).
    pub iterations: u32,
    /// Toutes les décisions dures valent 0 (mot nul).
    pub zero: bool,
}

impl MinSum {
    /// Décode `llr` (longueur `n`) ; les décisions sont dans `scratch.hard`.
    pub fn decode(&self, code: &LdpcCode, llr: &[f32], s: &mut DecodeScratch) -> DecodeOutcome {
        assert_eq!(llr.len(), code.n, "longueur des LLR");
        s.l.clear();
        s.l.extend(llr.iter().map(|&x| {
            if x.is_nan() {
                0.0
            } else {
                x.clamp(-LLR_MAX, LLR_MAX)
            }
        }));
        s.r.clear();
        s.r.resize(code.cols.len(), 0.0);
        s.q.resize(code.max_row_degree().max(s.q.len()), 0.0);
        let m = code.m();
        let alpha = self.alpha.unwrap_or(code.alpha);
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
        DecodeOutcome {
            converged,
            iterations,
            zero: s.hard.iter().all(|&h| h == 0),
        }
    }
}

/// Décision dure d'un LLR. Une égalité (`L = 0`, bit effacé sans information) décide « 1 » :
/// dans l'évaluation ramenée au mot nul, une égalité compte donc toujours comme une erreur. Sans
/// cette règle, un bloc entièrement effacé serait « décodé » en mot nul à l'itération 0
/// (succès fictif, test `erased_block_is_never_a_success`).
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

/// Capacité du canal gaussien à entrée binaire ±1, bruit d'écart-type `sigma` (bit/symbole),
/// par intégration numérique (trapèzes sur ± 12 σ).
pub fn biawgn_capacity(sigma: f64) -> f64 {
    if sigma <= 0.0 {
        return 1.0;
    }
    let s2 = sigma * sigma;
    let n = 6000;
    let (lo, hi) = (-12.0 * sigma, 12.0 * sigma);
    let h = (hi - lo) / f64::from(n);
    let mut acc = 0.0;
    for i in 0..=n {
        let z = lo + h * f64::from(i);
        let pdf = (-z * z / (2.0 * s2)).exp() / (sigma * std::f64::consts::TAU.sqrt());
        // y = 1 + z ; LLR = 2y/σ² ; perte = log2(1 + e^{−LLR}).
        let llr = 2.0 * (1.0 + z) / s2;
        let w = if i == 0 || i == n { 0.5 } else { 1.0 };
        acc += w * pdf * softplus(-llr) / std::f64::consts::LN_2;
    }
    (1.0 - acc * h).clamp(0.0, 1.0)
}

/// `ln(1 + e^x)` stable.
#[inline]
pub fn softplus(x: f64) -> f64 {
    if x > 30.0 {
        x
    } else if x < -30.0 {
        x.exp()
    } else {
        x.exp().ln_1p()
    }
}

/// Entropie binaire (bits).
pub fn h2(p: f64) -> f64 {
    if p <= 0.0 || p >= 1.0 {
        0.0
    } else {
        -p * p.log2() - (1.0 - p) * (1.0 - p).log2()
    }
}

/// `sigma` tel que la capacité BI-AWGN vaille `rate` (limite de Shannon à entrée binaire).
pub fn biawgn_sigma_limit(rate: f64) -> f64 {
    let (mut lo, mut hi) = (0.05f64, 20.0f64);
    for _ in 0..80 {
        let mid = (lo * hi).sqrt();
        if biawgn_capacity(mid) > rate {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo * hi).sqrt()
}

/// `p` tel que la capacité du canal binaire symétrique vaille `rate`.
pub fn bsc_p_limit(rate: f64) -> f64 {
    let (mut lo, mut hi) = (0.0f64, 0.5f64);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if 1.0 - h2(mid) > rate {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Fonction de queue gaussienne `Q(x)`.
pub fn q_function(x: f64) -> f64 {
    0.5 * erfc(x / std::f64::consts::SQRT_2)
}

/// Fonction d'erreur complémentaire (Numerical Recipes, erreur relative < 1,2·10⁻⁷).
pub fn erfc(x: f64) -> f64 {
    let z = x.abs();
    let t = 1.0 / (1.0 + 0.5 * z);
    let r = t
        * (-z * z - 1.265_512_23
            + t * (1.000_023_68
                + t * (0.374_091_96
                    + t * (0.096_784_18
                        + t * (-0.186_288_06
                            + t * (0.278_868_07
                                + t * (-1.135_203_98
                                    + t * (1.488_515_87
                                        + t * (-0.822_152_23 + t * 0.170_872_77)))))))))
            .exp();
    if x >= 0.0 {
        r
    } else {
        2.0 - r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_codes_are_four_cycle_free_and_encode() {
        for (num, den) in [(1, 4), (1, 3), (1, 2), (2, 3), (3, 4), (5, 6)] {
            let c = LdpcCode::standard(2016, num, den).unwrap();
            assert_eq!(c.k * den as usize, 2016 * num as usize);
            assert!(!c.has_four_cycles(), "{num}/{den}");
            let mut rng = SplitMix::new(u64::from(num * 10 + den));
            for _ in 0..4 {
                let info: Vec<u8> = (0..c.k).map(|_| (rng.next_u64() & 1) as u8).collect();
                let w = c.encode(&info);
                assert!(c.is_codeword(&w));
                assert_eq!(&w[..c.k], info.as_slice());
            }
            // Le mot nul est un mot de code ; un bit isolé n'en est pas un.
            let mut z = vec![0u8; c.n];
            assert!(c.is_codeword(&z));
            z[c.n / 2] = 1;
            assert!(!c.is_codeword(&z));
        }
    }

    #[test]
    fn construction_is_reproducible() {
        let a = LdpcCode::standard(2016, 1, 2).unwrap();
        let b = LdpcCode::standard(2016, 1, 2).unwrap();
        assert_eq!(a.cols, b.cols);
        assert_eq!(a.row_ptr, b.row_ptr);
        let c = LdpcCode::ira(2016, 1008, &a.profile, a.seed ^ 1).unwrap();
        assert_ne!(a.cols, c.cols);
    }

    #[test]
    fn decoder_corrects_noisy_codeword_and_reports_zero() {
        let c = LdpcCode::standard(2016, 1, 2).unwrap();
        let dec = MinSum::default();
        let mut s = DecodeScratch::default();
        let mut rng = SplitMix::new(5);
        let info: Vec<u8> = (0..c.k).map(|_| (rng.next_u64() & 1) as u8).collect();
        let w = c.encode(&info);
        // Canal gaussien σ = 0,6 (Es/N0 ≈ 1,4 dB, bien au-dessus du seuil du rendement 1/2).
        let sigma = 0.6f64;
        let llr: Vec<f32> = w
            .iter()
            .map(|&b| {
                let y = if b == 0 { 1.0 } else { -1.0 } + sigma * rng.gaussian();
                (2.0 * y / (sigma * sigma)) as f32
            })
            .collect();
        let o = dec.decode(&c, &llr, &mut s);
        assert!(o.converged && o.iterations > 0);
        assert_eq!(s.hard, w);
        assert!(!o.zero);
        // Même bruit ramené au mot nul par les signes : même issue, mot nul.
        let signed: Vec<f32> = llr
            .iter()
            .zip(&w)
            .map(|(&l, &b)| if b == 1 { -l } else { l })
            .collect();
        let o2 = dec.decode(&c, &signed, &mut s);
        assert!(o2.converged && o2.zero);
        assert_eq!(o2.iterations, o.iterations);
    }

    #[test]
    fn erased_block_is_never_a_success() {
        let c = LdpcCode::standard(2016, 1, 2).unwrap();
        let dec = MinSum::default();
        let mut s = DecodeScratch::default();
        // Bloc entièrement effacé : aucune information, jamais « mot nul ».
        let o = dec.decode(&c, &vec![0.0; c.n], &mut s);
        assert!(!(o.converged && o.zero), "{o:?}");
        // Quelques effacements au milieu de bits sûrs : récupérés par le code.
        let mut l = vec![4.0f32; c.n];
        for i in (0..c.n).step_by(50) {
            l[i] = 0.0;
        }
        let o = dec.decode(&c, &l, &mut s);
        assert!(o.converged && o.zero && o.iterations > 0, "{o:?}");
    }

    #[test]
    fn capacity_helpers() {
        // BI-AWGN : C(σ → 0) = 1 ; valeur de référence C(σ = 1) ≈ 0,486 bit.
        assert!((biawgn_capacity(0.1) - 1.0).abs() < 1e-6);
        assert!(
            (biawgn_capacity(1.0) - 0.4859).abs() < 2e-3,
            "{}",
            biawgn_capacity(1.0)
        );
        let s = biawgn_sigma_limit(0.5);
        assert!((biawgn_capacity(s) - 0.5).abs() < 1e-6);
        // Rendement 1/2 : Eb/N0 limite ≈ 0,187 dB à entrée binaire.
        let ebn0 = 10.0 * (1.0 / (2.0 * s * s * 0.5)).log10();
        assert!((ebn0 - 0.187).abs() < 0.02, "{ebn0}");
        assert!((1.0 - h2(bsc_p_limit(0.5)) - 0.5).abs() < 1e-9);
        assert!((bsc_p_limit(0.5) - 0.110).abs() < 1e-3);
        assert!((q_function(1.0) - 0.158_655).abs() < 1e-5);
        let p = permutation(1000, 3);
        let mut q = p.clone();
        q.sort_unstable();
        assert_eq!(q, (0..1000).collect::<Vec<u32>>());
    }
}
