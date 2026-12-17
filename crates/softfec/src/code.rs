//! Codes LDPC « répétition-accumulation irréguliers » (IRA) systématiques, construits EXACTEMENT
//! comme ceux du labo (`research/lab/crates/vq-lab-core/src/ldpc.rs`, `LdpcCode::ira` et
//! `LdpcCode::standard`) : même tirage SplitMix64, même ordre des opérations, même graine
//! canonique, mêmes profils et facteurs de normalisation par défaut. La matrice de parité d'un
//! code standard est donc bit à bit celle que le labo a évaluée (CODES.md §2.5, §4) ; les
//! vecteurs de `tests/vectors/lab_ldpc_vectors.txt`, produits par le code du labo, le vérifient.
//!
//! `H = [H_i | T]` (`m = n − k` lignes) : `H_i` creuse, colonnes de degrés donnés par le profil,
//! placées une à une en remplissant d'abord les lignes les moins chargées et sans cycle de
//! longueur 4 ; `T` bidiagonale (la colonne de parité `j` touche les lignes `j` et `j + 1`, la
//! dernière la seule ligne `m − 1`). Encodeur systématique exact en temps linéaire :
//! `p_r = p_{r−1} ⊕ (⊕ des bits d'information de la ligne r)`. Mot = `[information | parité]`.
//!
//! Seule différence avec le labo : [`LdpcCode::ira`] refuse en plus un degré de colonne
//! supérieur à [`MAX_COLUMN_DEGREE`] (borne qui garantit que le décodeur entier ne déborde
//! jamais de ses `i16`) ; aucun code standard n'en approche (degré maximal 10).

use std::collections::HashSet;

use crate::prng::{mix64, SplitMix};

/// Degré maximal d'une colonne accepté par la construction (voir le décodeur entier).
pub const MAX_COLUMN_DEGREE: u32 = 200;

/// Profil de degrés des colonnes d'information : `(degré, poids relatif)`.
pub type Profile = Vec<(u32, u32)>;

/// Les douze codes évalués par le labo : `(n, num, den)`.
pub const STANDARD_CODES: [(usize, u32, u32); 12] = [
    (2016, 1, 4),
    (2016, 1, 3),
    (2016, 1, 2),
    (2016, 2, 3),
    (2016, 3, 4),
    (2016, 5, 6),
    (16128, 1, 4),
    (16128, 1, 3),
    (16128, 1, 2),
    (16128, 2, 3),
    (16128, 3, 4),
    (16128, 5, 6),
];

/// Codes FF1 « à charge alignée » (ADR 0012 D4) : `(identifiant, n, num, den)`. Construits par
/// [`LdpcCode::standard`] (profil et normalisation par défaut, graine canonique), exactement
/// comme le labo construit ces longueurs (`vqlab codes --lengths 18720 …`, rejeu du lot L1).
/// `k = 96 + 2 048·m` : la charge utile d'un bloc ([`crate::BlockCodec::payload_len`],
/// `k/8 − 4` octets) vaut `8 + 256·m` octets (en-tête de bloc FF1 de 8 octets puis `m` symboles
/// RaptorQ de 256 octets) :
///
/// | Id | Code | Rendement | m | Charge utile | Statut |
/// |---|---|---|---|---|---|
/// | 0 | LDPC(18720, 6240) | 1/3 | 3 | 776 o | réglage S, repli (cadrage inconnu) |
/// | 1 | LDPC(16576, 8288) | 1/2 | 4 | 1 032 o | réglage R, défaut du produit |
/// | 2 | LDPC(18088, 10336) | 4/7 | 5 | 1 288 o | exploratoire |
/// | 3 | LDPC(18576, 12384) | 2/3 | 6 | 1 544 o | réglage T (« 1 Mio/s »), décidé le 2026-12-03 |
///
/// Ce sont les SEULS identifiants décidés (ADR 0012 D4, et section « Décisions après le lot des
/// hauts rendements » pour l'identifiant 3, décidé sur REJEU coset, à confirmer sur trame FF1
/// réelle en séance B) : l'identifiant est celui du bandeau FF1 (4 bits faibles de l'octet
/// [7]) ; les valeurs 4 à 15 sont réservées et refusées par le produit. Les codes expérimentaux
/// de [`FF1_EXPERIMENTAL_CODES`] ne sont admis que sur demande explicite
/// ([`Ff1CodeSet::WithExperimental`]).
pub const FF1_CODES: [(u8, usize, u32, u32); 4] = [
    (0, 18720, 1, 3),
    (1, 16576, 1, 2),
    (2, 18088, 4, 7),
    (3, 18576, 2, 3),
];

/// Codes FF1 alignés EXPÉRIMENTAUX de rendement élevé (lot « hauts rendements »,
/// `research/reports/FF1_hauts_rendements.md`) : `(identifiant, n, num, den)`, même construction et
/// même alignement `k = 96 + 2 048·m` que [`FF1_CODES`] :
///
/// | Id | Code | Rendement | m | Charge utile |
/// |---|---|---|---|---|
/// | 4 | LDPC(16512, 12384) | 3/4 | 6 | 1 544 o |
/// | 5 | LDPC(18040, 14432) | 4/5 | 7 | 1 800 o |
/// | 6 | LDPC(19776, 16480) | 5/6 | 8 | 2 056 o |
///
/// (L'identifiant 3, LDPC(18576, 12384) 2/3, était dans cette table jusqu'au 2026-12-03 ; il
/// est passé dans [`FF1_CODES`], ADR 0012, « Décisions après le lot des hauts rendements ».)
/// Ces identifiants ne sont décidés par AUCUN ADR : ils ne servent qu'aux outils de labo, aux
/// bancs, aux tests et à l'option explicite `--experimental-codes` des outils, qui les
/// demandent par [`Ff1CodeSet::WithExperimental`] ; le produit ([`Ff1CodeSet::Decided`],
/// défaut) les refuse comme des identifiants réservés, de sorte qu'un ADR futur reste libre de
/// leur attribuer d'autres paramètres. Seuls les `m` donnant `k = 96 + 2 048·m` multiple de
/// `num` ET `n` multiple de `den` existent : 3/4 n'existe qu'à `m` ∈ {3, 6, 9, 12} et 5/6 qu'à
/// `m` ∈ {3, 8} (`m ≤ 12`) ; 7/8 (`m` ∈ {4, 11} : 9 472 ou 25 856 bits) n'est pas retenu. 4/5
/// (`m` = 7) s'intercale entre 3/4 et 5/6.
///
/// Présente seulement avec la feature `experimental` (active par défaut ; règle DEP-6 de
/// `docs/product/SDK_ARCHITECTURE.md` § 5, étape MIG-9e).
#[cfg(feature = "experimental")]
pub const FF1_EXPERIMENTAL_CODES: [(u8, usize, u32, u32); 3] =
    [(4, 16512, 3, 4), (5, 18040, 4, 5), (6, 19776, 5, 6)];

/// Jeu d'identifiants de code FF1 admis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Ff1CodeSet {
    /// Identifiants décidés par l'ADR 0012 ([`FF1_CODES`], 0 à 3) : seul jeu du produit.
    #[default]
    Decided,
    /// Identifiants décidés plus les codes EXPÉRIMENTAUX 4 à 6 ([`FF1_EXPERIMENTAL_CODES`]) :
    /// outils de labo, bancs, tests et option explicite `--experimental-codes` seulement.
    /// Variante présente seulement avec la feature `experimental` (active par défaut, DEP-6).
    #[cfg(feature = "experimental")]
    WithExperimental,
}

impl Ff1CodeSet {
    /// Entrées `(identifiant, n, num, den)` du jeu, dans l'ordre des identifiants.
    pub fn entries(self) -> impl Iterator<Item = (u8, usize, u32, u32)> {
        let extra: &'static [(u8, usize, u32, u32)] = match self {
            Ff1CodeSet::Decided => &[],
            #[cfg(feature = "experimental")]
            Ff1CodeSet::WithExperimental => &FF1_EXPERIMENTAL_CODES,
        };
        FF1_CODES.iter().chain(extra).copied()
    }

    /// `(n, num, den)` du code `id` dans ce jeu (`None` : identifiant réservé pour ce jeu).
    pub fn params(self, id: u8) -> Option<(usize, u32, u32)> {
        self.entries()
            .find(|c| c.0 == id)
            .map(|(_, n, num, den)| (n, num, den))
    }

    /// Symboles RaptorQ de 256 octets portés par un bloc du code `id` dans ce jeu.
    pub fn symbols_per_block(self, id: u8) -> Option<usize> {
        self.params(id)?;
        match id {
            0 => Some(3),
            1 => Some(4),
            2 => Some(5),
            3 | 4 => Some(6),
            5 => Some(7),
            6 => Some(8),
            _ => None,
        }
    }
}

/// Symboles RaptorQ de 256 octets portés par un bloc du code FF1 DÉCIDÉ `id` (`None` :
/// identifiant réservé, les codes expérimentaux compris ; voir [`Ff1CodeSet::symbols_per_block`]).
pub fn ff1_symbols_per_block(id: u8) -> Option<usize> {
    Ff1CodeSet::Decided.symbols_per_block(id)
}

/// Profil par défaut d'un rendement `num/den` (labo : choisi parmi 4 à 6 candidats sur le seuil
/// BI-AWGN, pas par évolution de densité).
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

/// Normalisation du min-somme du labo : 0,9 jusqu'au rendement 1/2, 0,8 au-delà.
pub fn default_alpha(num: u32, den: u32) -> f32 {
    if 2 * num <= den {
        0.9
    } else {
        0.8
    }
}

/// Écrit un profil sous la forme « 3:3,10:1 ».
pub fn profile_string(p: &[(u32, u32)]) -> String {
    p.iter()
        .map(|(d, w)| format!("{d}:{w}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// Échec de construction (paramètres ou profil incompatibles).
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct BuildError(pub String);

/// Code LDPC IRA systématique : mot = `[information (k) | parité (n − k)]`.
#[derive(Clone, Debug)]
pub struct LdpcCode {
    n: usize,
    k: usize,
    profile: Profile,
    seed: u64,
    alpha: f32,
    /// Début de chaque ligne dans `cols` (`m + 1` entrées).
    pub(crate) row_ptr: Vec<u32>,
    /// Colonnes de chaque ligne, triées.
    pub(crate) cols: Vec<u32>,
    /// Début de chaque colonne dans `col_rows` (`n + 1` entrées).
    pub(crate) col_ptr: Vec<u32>,
    /// Lignes de chaque colonne, triées.
    pub(crate) col_rows: Vec<u32>,
    pub(crate) max_row_degree: usize,
}

impl LdpcCode {
    /// Graine canonique d'un code `(n, k)` du labo.
    pub fn canonical_seed(n: usize, k: usize) -> u64 {
        mix64(0x4C44_5043_0000_0001 ^ ((n as u64) << 24) ^ k as u64)
    }

    /// Code `(n, k = n·num/den)` au profil par défaut de son rendement et à la graine canonique
    /// (identique à `LdpcCode::standard` du labo).
    pub fn standard(n: usize, num: u32, den: u32) -> Result<LdpcCode, BuildError> {
        if den == 0 || num == 0 || num >= den || n % den as usize != 0 {
            return Err(BuildError(format!(
                "n = {n}, rendement {num}/{den} : paramètres invalides"
            )));
        }
        let k = n / den as usize * num as usize;
        let mut c = LdpcCode::ira(n, k, &default_profile(num, den), Self::canonical_seed(n, k))?;
        c.alpha = default_alpha(num, den);
        Ok(c)
    }

    /// Code FF1 DÉCIDÉ d'identifiant `id` ([`FF1_CODES`]) ; `None` pour un identifiant réservé
    /// (les codes expérimentaux compris : voir [`LdpcCode::ff1_in`]).
    pub fn ff1(id: u8) -> Option<LdpcCode> {
        LdpcCode::ff1_in(id, Ff1CodeSet::Decided)
    }

    /// Code FF1 d'identifiant `id` dans le jeu `set` ; `None` pour un identifiant réservé.
    pub fn ff1_in(id: u8, set: Ff1CodeSet) -> Option<LdpcCode> {
        let (n, num, den) = set.params(id)?;
        LdpcCode::standard(n, num, den).ok()
    }

    /// Construit un code IRA `(n, k)` au profil `profile`, graine `seed` (normalisation 0,8 par
    /// défaut, voir [`LdpcCode::with_alpha`]). Algorithme identique au labo.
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
        if wsum == 0
            || prof
                .iter()
                .any(|p| p.0 < 2 || p.0 as usize > m / 3 || p.0 > MAX_COLUMN_DEGREE)
        {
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
                    let Some(&last) = avail.last() else {
                        return Err(BuildError("état interne incohérent".into()));
                    };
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
        // Vue par colonnes (décodeur entier : mise à jour incrémentale du syndrome).
        let mut col_deg = vec![0u32; n];
        for &c in &cols {
            col_deg[c as usize] += 1;
        }
        let mut col_ptr = Vec::with_capacity(n + 1);
        col_ptr.push(0u32);
        for &d in &col_deg {
            let last = *col_ptr.last().unwrap_or(&0);
            col_ptr.push(last + d);
        }
        let mut fill: Vec<u32> = col_ptr[..n].to_vec();
        let mut col_rows = vec![0u32; cols.len()];
        for r in 0..m {
            for &c in &cols[row_ptr[r] as usize..row_ptr[r + 1] as usize] {
                col_rows[fill[c as usize] as usize] = r as u32;
                fill[c as usize] += 1;
            }
        }
        let max_row_degree = rows.iter().map(Vec::len).max().unwrap_or(0);
        Ok(LdpcCode {
            n,
            k,
            profile: profile.to_vec(),
            seed,
            alpha: 0.8,
            row_ptr,
            cols,
            col_ptr,
            col_rows,
            max_row_degree,
        })
    }

    /// Même code avec une autre normalisation recommandée du min-somme.
    pub fn with_alpha(mut self, alpha: f32) -> LdpcCode {
        self.alpha = alpha;
        self
    }

    /// Longueur (bits).
    pub fn n(&self) -> usize {
        self.n
    }

    /// Bits d'information.
    pub fn k(&self) -> usize {
        self.k
    }

    /// Lignes de contrôle.
    pub fn m(&self) -> usize {
        self.n - self.k
    }

    /// Rendement `k / n`.
    pub fn rate(&self) -> f64 {
        self.k as f64 / self.n as f64
    }

    /// Profil des colonnes d'information.
    pub fn profile(&self) -> &[(u32, u32)] {
        &self.profile
    }

    /// Graine de construction.
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Normalisation recommandée du min-somme.
    pub fn alpha(&self) -> f32 {
        self.alpha
    }

    /// Arêtes du graphe de Tanner (uns de `H`).
    pub fn edges(&self) -> usize {
        self.cols.len()
    }

    /// Degré maximal des lignes.
    pub fn max_row_degree(&self) -> usize {
        self.max_row_degree
    }

    /// Degré maximal des colonnes.
    pub fn max_column_degree(&self) -> usize {
        self.col_ptr
            .windows(2)
            .map(|w| (w[1] - w[0]) as usize)
            .max()
            .unwrap_or(0)
    }

    /// Nom court (`LDPC(16128,8064)`).
    pub fn name(&self) -> String {
        format!("LDPC({},{})", self.n, self.k)
    }

    /// Colonnes de la ligne `r` (`r < m`), triées.
    #[inline]
    pub fn row(&self, r: usize) -> &[u32] {
        &self.cols[self.row_ptr[r] as usize..self.row_ptr[r + 1] as usize]
    }

    /// Lignes de la colonne `c` (`c < n`), triées.
    #[inline]
    pub fn column(&self, c: usize) -> &[u32] {
        &self.col_rows[self.col_ptr[c] as usize..self.col_ptr[c + 1] as usize]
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

    /// Encode `info` (`k` bits 0/1, seul le bit de poids faible de chaque octet compte) dans
    /// `out` (`n` bits 0/1). Retourne `false` (sans rien écrire) si une longueur est fausse.
    pub fn encode_into(&self, info: &[u8], out: &mut [u8]) -> bool {
        if info.len() != self.k || out.len() != self.n {
            return false;
        }
        for (o, &b) in out[..self.k].iter_mut().zip(info) {
            *o = b & 1;
        }
        let mut prev = 0u8;
        for r in 0..self.m() {
            let mut s = prev;
            for &c in self.row(r) {
                if (c as usize) < self.k {
                    s ^= out[c as usize];
                }
            }
            out[self.k + r] = s;
            prev = s;
        }
        true
    }

    /// Mot de code systématique de `info` (`k` bits 0/1) ; `None` si la longueur est fausse.
    pub fn encode(&self, info: &[u8]) -> Option<Vec<u8>> {
        let mut w = vec![0u8; self.n];
        self.encode_into(info, &mut w).then_some(w)
    }

    /// Vrai si `word` (`n` bits 0/1) satisfait tous les contrôles.
    pub fn is_codeword(&self, word: &[u8]) -> bool {
        word.len() == self.n
            && (0..self.m()).all(|r| {
                self.row(r)
                    .iter()
                    .fold(0u8, |a, &c| a ^ (word[c as usize] & 1))
                    == 0
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_codes_are_four_cycle_free_and_encode() {
        for (num, den) in [(1, 4), (1, 3), (1, 2), (2, 3), (3, 4), (5, 6)] {
            let c = LdpcCode::standard(2016, num, den).unwrap();
            assert_eq!(c.k() * den as usize, 2016 * num as usize);
            assert!(!c.has_four_cycles(), "{num}/{den}");
            assert!(c.max_column_degree() <= 10);
            let mut rng = SplitMix::new(u64::from(num * 10 + den));
            for _ in 0..4 {
                let info: Vec<u8> = (0..c.k()).map(|_| (rng.next_u64() & 1) as u8).collect();
                let w = c.encode(&info).unwrap();
                assert!(c.is_codeword(&w));
                assert_eq!(&w[..c.k()], info.as_slice());
            }
            let mut z = vec![0u8; c.n()];
            assert!(c.is_codeword(&z));
            z[c.n() / 2] = 1;
            assert!(!c.is_codeword(&z));
            // Vue par colonnes cohérente avec la vue par lignes.
            let mut cnt = 0;
            for col in 0..c.n() {
                for &r in c.column(col) {
                    assert!(c.row(r as usize).contains(&(col as u32)));
                    cnt += 1;
                }
            }
            assert_eq!(cnt, c.edges());
        }
    }

    #[cfg(feature = "experimental")]
    #[test]
    fn ff1_aligned_codes_have_aligned_payloads() {
        for (id, n, num, den) in Ff1CodeSet::WithExperimental.entries() {
            let c = LdpcCode::ff1_in(id, Ff1CodeSet::WithExperimental).unwrap();
            let m = Ff1CodeSet::WithExperimental.symbols_per_block(id).unwrap();
            assert_eq!((c.n(), c.k() * den as usize), (n, n * num as usize));
            assert_eq!(c.k(), 96 + 2048 * m, "{}", c.name());
            assert_eq!(c.k() / 8 - 4, 8 + 256 * m);
            assert!(!c.has_four_cycles(), "{}", c.name());
            assert!(c.max_column_degree() <= 10);
            let mut rng = SplitMix::new(u64::from(id) + 77);
            let info: Vec<u8> = (0..c.k()).map(|_| (rng.next_u64() & 1) as u8).collect();
            assert!(c.is_codeword(&c.encode(&info).unwrap()));
        }
        // Produit : seuls les identifiants décidés 0 à 3 (3 décidé le 2026-12-03) ; 4 à 15
        // réservés, les codes expérimentaux compris.
        for id in 0u8..=3 {
            assert!(LdpcCode::ff1(id).is_some(), "id {id}");
            assert!(ff1_symbols_per_block(id).is_some(), "id {id}");
        }
        for id in 4u8..=15 {
            assert!(LdpcCode::ff1(id).is_none(), "id {id}");
            assert!(ff1_symbols_per_block(id).is_none(), "id {id}");
        }
        for id in 7u8..=15 {
            assert!(LdpcCode::ff1_in(id, Ff1CodeSet::WithExperimental).is_none());
            assert!(Ff1CodeSet::WithExperimental.symbols_per_block(id).is_none());
        }
        // Identifiants uniques et dans l'ordre (0 à 3 décidés puis 4 à 6 expérimentaux), et `m`
        // de la table cohérent avec `k` (`k = 96 + 2 048·m`) pour chaque entrée.
        assert_eq!(Ff1CodeSet::Decided.entries().count(), 4);
        assert_eq!(Ff1CodeSet::WithExperimental.entries().count(), 7);
        for (i, (id, n, num, den)) in Ff1CodeSet::WithExperimental.entries().enumerate() {
            assert_eq!(usize::from(id), i);
            let m = Ff1CodeSet::WithExperimental.symbols_per_block(id).unwrap();
            assert_eq!(n / den as usize * num as usize, 96 + 2048 * m, "id {id}");
            assert_eq!(
                ff1_symbols_per_block(id).is_some(),
                id <= 3,
                "id {id} : décidé ssi 0 à 3"
            );
            assert_eq!(Ff1CodeSet::Decided.symbols_per_block(id).is_some(), id <= 3);
        }
    }

    /// Codes de rendement élevé (lot « hauts rendements ») : rendements et `m` attendus, et
    /// aucun autre `m ≤ 12` ne donnerait un code aligné de rendement 3/4 ou 5/6 (contraintes de
    /// `LdpcCode::standard` : `n % den = 0`, `k % 8 = 0`).
    #[cfg(feature = "experimental")]
    #[test]
    fn ff1_high_rate_codes_and_their_alignment_constraints() {
        let want = [
            (3u8, 2u32, 3u32, 6usize),
            (4, 3, 4, 6),
            (5, 4, 5, 7),
            (6, 5, 6, 8),
        ];
        for (id, num, den, m) in want {
            let c = LdpcCode::ff1_in(id, Ff1CodeSet::WithExperimental).unwrap();
            assert_eq!(c.k() * den as usize, c.n() * num as usize);
            assert_eq!(c.k(), 96 + 2048 * m);
            assert_eq!(Ff1CodeSet::WithExperimental.symbols_per_block(id), Some(m));
            assert_eq!(c.alpha(), 0.8);
            // Profil du labo : 2/3 (≤ 0,67) garde celui des rendements moyens.
            let p: &[(u32, u32)] = if id == 3 {
                &[(3, 3), (10, 1)]
            } else {
                &[(3, 5), (10, 1)]
            };
            assert_eq!(c.profile(), p);
        }
        // `m` pour lesquels `LdpcCode::standard(n, num, den)` rend exactement `k = 96 + 2 048·m` :
        // `n = k·den/num` entier (seule condition contraignante), puis les exigences de
        // `standard` (`n % den = 0`) et son calcul `k = n/den·num` refaits sur ce `n`.
        let aligned = |num: usize, den: usize| -> Vec<usize> {
            (1..=12)
                .filter(|&m| {
                    let k = 96 + 2048 * m;
                    if k * den % num != 0 {
                        return false;
                    }
                    let n = k * den / num;
                    n % den == 0 && n / den * num == k
                })
                .collect()
        };
        assert_eq!(aligned(3, 4), vec![3, 6, 9, 12]);
        assert_eq!(aligned(5, 6), vec![3, 8]);
        assert_eq!(aligned(7, 8), vec![4, 11]);
    }

    #[test]
    fn invalid_parameters_are_errors() {
        assert!(LdpcCode::standard(2017, 1, 2).is_err());
        assert!(LdpcCode::standard(2016, 0, 2).is_err());
        assert!(LdpcCode::standard(2016, 2, 2).is_err());
        assert!(LdpcCode::standard(2016, 1, 0).is_err());
        assert!(LdpcCode::ira(100, 0, &[(3, 1)], 1).is_err());
        assert!(LdpcCode::ira(100, 50, &[(1, 1)], 1).is_err());
        assert!(LdpcCode::ira(3000, 1000, &[(201, 1)], 1).is_err());
        let c = LdpcCode::standard(2016, 1, 2).unwrap();
        assert!(c.encode(&[0u8; 10]).is_none());
        assert!(!c.is_codeword(&[0u8; 10]));
    }
}
