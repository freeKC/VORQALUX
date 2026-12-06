//! Décodeur ENTIER du produit : min-somme normalisé par couches, LLR d'entrée sur `i8`,
//! messages entiers, arrêt dès que le syndrome est nul. Aucun flottant dans la boucle de
//! décodage.
//!
//! # Formats
//!
//! - Entrée : LLR `i8` du bit de CODE (après débrouillage), `ln P(0)/P(1)` multiplié par une
//!   échelle choisie par la couche physique (recommandée : [`crate::LLR_SCALE`] = 8 pas par
//!   népère, voir [`crate::quantize_llr`]). `−128` est lu `−127` : la plage est symétrique, condition de
//!   la symétrie du min-somme (décoder `c`, ou le mot nul avec les signes ramenés, donne la même
//!   issue aux égalités près, CODES.md §2.1). Le min-somme normalisé est invariant par
//!   changement d'échelle ; l'échelle ne règle que la résolution et la saturation.
//! - Messages ligne → colonne : `i8`, module ≤ [`MSG_MAX`] = 127.
//! - A posteriori : `i16`. Borne : `|L| ≤ 127 · (1 + degré de colonne) ≤ 127 · 201 < 32 767`
//!   ([`crate::code::MAX_COLUMN_DEGREE`]) : aucune addition ne peut déborder, `|q| < 32 767`
//!   (donc `abs` est sûr) et `q = L − R` restitue exactement l'extrinsèque.
//! - Normalisation : `R = min(127, (α₈ · min + 128) >> 8)`, `α₈ = round(256 α)` (0,9 → 230,
//!   0,8 → 205 pour les codes standard).
//! - Décision : `L ≤ 0` → « 1 » (une égalité n'est jamais lue comme « 0 » : un bloc effacé
//!   n'est jamais « décodé » en mot nul).
//!
//! # Arrêt
//!
//! Comme le labo : syndrome des décisions dures vérifié avant la première itération puis à la
//! fin de chaque itération ; arrêt au premier syndrome nul (le mot rendu satisfait alors tous
//! les contrôles) ou après `max_iter` itérations.
//!
//! # Plusieurs blocs à la fois
//!
//! Le cœur du décodeur traite `W` blocs côte à côte (« voies ») : ils partagent la matrice, donc
//! les mêmes indices de colonnes, et chaque opération porte sur un tableau `[i16; W]` que le
//! compilateur vectorise sans intrinsèque (SSE2 sur x86_64, NEON sur arm64). Une voie qui a
//! convergé est GELÉE (ses a posteriori ne changent plus) ; une voie ne voit jamais les autres.
//! [`IntMinSum::decode`] est ce même cœur avec `W = 1`, [`IntMinSum::decode_batch`] avec `W`
//! voies ([`BATCH`] = 16 par défaut ; 8 reste disponible, la meilleure largeur sur le téléphone
//! n'est pas mesurée) : chaque voie d'un lot donne exactement le résultat du décodage seul
//! (test `batch_lanes_equal_single_decoding`). Le lot coûte le nombre d'itérations de sa voie la
//! plus lente. Le noyau d'une couche est une fonction non inlinée à paramètres tranches : sans
//! cela LLVM ne peut pas exclure les alias entre a posteriori et messages et ne vectorise pas.
//!
//! # Reproductibilité
//!
//! Toutes les opérations de la boucle sont des opérations entières sur `i8`/`i16`/`i32` dont
//! Rust définit exactement le résultat (aucun débordement possible, voir les bornes ci-dessus),
//! l'ordre de parcours est fixé (lignes dans l'ordre, colonnes triées), aucune table de hachage,
//! aucun fil, aucun flottant n'intervient, et la vectorisation ne change pas le résultat
//! d'opérations entières élément par élément. Décisions, itérations et a posteriori sont donc
//! identiques bit à bit sur x86_64, arm64 ou toute autre cible ; `tests/int_vectors.rs` les
//! fige, et `softfec_bench selftest` permet de le revérifier sur le téléphone.

use crate::code::LdpcCode;
use crate::float::Outcome;
use crate::LengthError;

/// Module maximal d'un message ligne → colonne.
pub const MSG_MAX: i16 = 127;

/// Nombre de blocs décodés ensemble par défaut par [`IntMinSum::decode_batch`].
pub const BATCH: usize = 16;

/// Décodeur min-somme normalisé par couches, entier.
#[derive(Clone, Copy, Debug)]
pub struct IntMinSum {
    /// Normalisation `α · 256` (`None` : `round(256 α)` du code).
    pub alpha_q8: Option<u16>,
    /// Itérations au plus.
    pub max_iter: u32,
}

impl Default for IntMinSum {
    fn default() -> Self {
        IntMinSum {
            alpha_q8: None,
            max_iter: 50,
        }
    }
}

/// `round(256 α)` borné à `[1, 256]` (calcul hors de la boucle de décodage ; la multiplication
/// par 256 est exacte en `f32`, l'arrondi aussi).
pub fn alpha_q8(alpha: f32) -> u16 {
    let a = (alpha * 256.0).round();
    if a.is_nan() || a < 1.0 {
        1
    } else if a > 256.0 {
        256
    } else {
        a as u16
    }
}

/// Mémoire de `W` voies : a posteriori, messages, extrinsèques d'une ligne.
#[derive(Clone, Debug)]
struct Core<const W: usize> {
    l: Vec<[i16; W]>,
    r: Vec<[i8; W]>,
    q: Vec<[i16; W]>,
}

impl<const W: usize> Default for Core<W> {
    fn default() -> Self {
        Core {
            l: Vec::new(),
            r: Vec::new(),
            q: Vec::new(),
        }
    }
}

impl<const W: usize> Core<W> {
    fn prepare(&mut self, code: &LdpcCode) {
        self.l.resize(code.n(), [0; W]);
        self.r.resize(code.edges(), [0; W]);
        self.q.resize(code.max_row_degree(), [0; W]);
    }

    /// Masque des voies dont le syndrome n'est PAS nul, parmi les voies `active` ; s'arrête dès
    /// que toutes les voies actives sont trouvées en défaut.
    fn unsatisfied(&self, code: &LdpcCode, active: &[bool; W]) -> [bool; W] {
        let mut bad = [0i16; W];
        let idle = lane::from_bool(&active.map(|a| !a));
        let m = code.m();
        for r in 0..m {
            let cols = &code.cols[code.row_ptr[r] as usize..code.row_ptr[r + 1] as usize];
            bad = lane::or(&bad, &row_parity(&self.l, cols));
            if lane::or(&bad, &idle).iter().all(|&x| x != 0) {
                break;
            }
        }
        bad.map(|x| x != 0)
    }

    /// Décode les voies `active` ; rend l'issue de chaque voie. Une voie inactive (sans bloc)
    /// rend toujours `converged = false, iterations = 0` : elle ne peut jamais passer pour un
    /// bloc décodé.
    fn run(
        &mut self,
        code: &LdpcCode,
        alpha: i32,
        max_iter: u32,
        active: [bool; W],
    ) -> [Outcome; W] {
        let mut out = [Outcome {
            converged: false,
            iterations: 0,
        }; W];
        for x in self.r.iter_mut() {
            *x = [0; W];
        }
        let mut act = active;
        let bad = self.unsatisfied(code, &act);
        for j in 0..W {
            out[j].converged = act[j] && !bad[j];
            act[j] = act[j] && bad[j];
        }
        let m = code.m();
        let mut iterations = 0u32;
        while act.iter().any(|&a| a) && iterations < max_iter {
            iterations += 1;
            let mut keep = [0i16; W];
            for j in 0..W {
                keep[j] = if act[j] { -1 } else { 0 };
            }
            iterate(
                &mut self.l,
                &code.row_ptr[..m + 1],
                &code.cols,
                &mut self.r,
                &mut self.q,
                &keep,
                alpha,
            );
            let bad = self.unsatisfied(code, &act);
            for j in 0..W {
                if act[j] {
                    out[j].iterations = iterations;
                    if !bad[j] {
                        out[j].converged = true;
                        act[j] = false;
                    } else {
                        out[j].converged = false;
                    }
                }
            }
        }
        out
    }
}

/// Une itération (toutes les couches, dans l'ordre) sur `W` voies. Fonction à part, non
/// inlinée : ses tranches sont des paramètres distincts (`noalias` pour LLVM), condition de la
/// vectorisation.
#[inline(never)]
fn iterate<const W: usize>(
    l: &mut [[i16; W]],
    row_ptr: &[u32],
    cols: &[u32],
    r: &mut [[i8; W]],
    q: &mut [[i16; W]],
    keep: &[i16; W],
    alpha: i32,
) {
    for w in row_ptr.windows(2) {
        let (a, b) = (w[0] as usize, w[1] as usize);
        update_row(l, &cols[a..b], &mut r[a..b], &mut q[..b - a], keep, alpha);
    }
}

/// Mise à jour d'une couche (ligne de `H`) sur `W` voies.
#[inline(always)]
fn update_row<const W: usize>(
    l: &mut [[i16; W]],
    cols: &[u32],
    rr: &mut [[i8; W]],
    q: &mut [[i16; W]],
    keep: &[i16; W],
    alpha: i32,
) {
    let mut min1 = [i16::MAX; W];
    let mut min2 = [i16::MAX; W];
    let mut imin = [0i16; W];
    let mut neg = [0i16; W];
    for (t, ((&c, re), qt)) in cols.iter().zip(rr.iter()).zip(q.iter_mut()).enumerate() {
        let v = lane::sub_i8(&l[c as usize], re);
        *qt = v;
        neg = lane::xor(&neg, &lane::sign(&v));
        let av = lane::abs(&v);
        let lt = lane::lt(&av, &min1);
        min2 = lane::min(&min2, &lane::max(&av, &min1));
        min1 = lane::min(&min1, &av);
        imin = lane::blend(&lt, &[t as i16; W], &imin);
    }
    let m1 = lane::norm(&min1, alpha);
    let m2 = lane::norm(&min2, alpha);
    for (t, ((&c, re), qt)) in cols.iter().zip(rr.iter_mut()).zip(q.iter()).enumerate() {
        let lc = &mut l[c as usize];
        let eq = lane::eq(&imin, &[t as i16; W]);
        let mag = lane::blend(&eq, &m2, &m1);
        let s = lane::xor(&neg, &lane::sign(qt));
        let v = lane::sub(&lane::xor(&mag, &s), &s);
        *re = lane::narrow(&v);
        *lc = lane::blend(keep, &lane::add(qt, &v), lc);
    }
}

/// Parité (masque −1 / 0 par voie) d'une ligne pour les décisions dures de `l`.
#[inline(always)]
fn row_parity<const W: usize>(l: &[[i16; W]], cols: &[u32]) -> [i16; W] {
    let mut par = [0i16; W];
    for &c in cols {
        par = lane::xor(&par, &lane::le0(&l[c as usize]));
    }
    par
}

/// Mémoire de travail réutilisable du décodeur entier (un bloc) ; dimensionnée par le code
/// (`n`, nombre d'arêtes, degré maximal de ligne), jamais par l'entrée.
#[derive(Clone, Debug, Default)]
pub struct IntScratch {
    core: Core<1>,
    /// Décisions dures du dernier décodage (bits 0/1).
    pub hard: Vec<u8>,
}

impl IntScratch {
    /// Mémoire dimensionnée pour `code` : aucun décodage de ce code n'alloue ensuite.
    pub fn for_code(code: &LdpcCode) -> IntScratch {
        let mut s = IntScratch::default();
        s.core.prepare(code);
        s.hard.resize(code.n(), 0);
        s
    }

    /// A posteriori du dernier décodage (`n` valeurs, même échelle que l'entrée).
    pub fn posterior(&self) -> impl Iterator<Item = i16> + '_ {
        self.core.l.iter().map(|x| x[0])
    }
}

/// Mémoire de travail réutilisable de [`IntMinSum::decode_batch`] (`W` blocs, [`BATCH`] par
/// défaut). Taille : `n · 2W` octets d'a posteriori, `arêtes · W` octets de messages, `n · W`
/// octets de décisions (LDPC(16128,8064), W = 16 : ≈ 0,5 + 0,87 + 0,26 Mio).
#[derive(Clone, Debug)]
pub struct BatchScratch<const W: usize = BATCH> {
    core: Core<W>,
    hard: Vec<Vec<u8>>,
}

impl<const W: usize> Default for BatchScratch<W> {
    fn default() -> Self {
        BatchScratch {
            core: Core::default(),
            hard: Vec::new(),
        }
    }
}

impl<const W: usize> BatchScratch<W> {
    /// Mémoire dimensionnée pour `code`.
    pub fn for_code(code: &LdpcCode) -> BatchScratch<W> {
        let mut s = BatchScratch::default();
        s.core.prepare(code);
        s.hard = vec![vec![0; code.n()]; W];
        s
    }

    /// Décisions dures du bloc `lane` du dernier lot (`lane < W`).
    pub fn hard(&self, lane: usize) -> &[u8] {
        &self.hard[lane]
    }

    /// A posteriori du bloc `lane` du dernier lot.
    pub fn posterior(&self, lane: usize) -> impl Iterator<Item = i16> + '_ {
        self.core.l.iter().map(move |x| x[lane])
    }
}

impl IntMinSum {
    fn alpha(&self, code: &LdpcCode) -> i32 {
        i32::from(self.alpha_q8.unwrap_or_else(|| alpha_q8(code.alpha())))
    }

    /// Décode `llr` (`n` valeurs `i8`) ; les décisions sont dans `scratch.hard`.
    pub fn decode(
        &self,
        code: &LdpcCode,
        llr: &[i8],
        s: &mut IntScratch,
    ) -> Result<Outcome, LengthError> {
        if llr.len() != code.n() {
            return Err(LengthError {
                expected: code.n(),
                got: llr.len(),
            });
        }
        s.core.prepare(code);
        for (d, &x) in s.core.l.iter_mut().zip(llr) {
            *d = [i16::from(x.max(-127))];
        }
        let [o] = s.core.run(code, self.alpha(code), self.max_iter, [true]);
        s.hard.resize(code.n(), 0);
        for (h, x) in s.hard.iter_mut().zip(&s.core.l) {
            *h = u8::from(x[0] <= 0);
        }
        Ok(o)
    }

    /// Décode jusqu'à `W` blocs ensemble (`llrs.len() ≤ W`, chacun de `n` valeurs). L'issue du
    /// bloc `i` est `out[i]`, ses décisions `scratch.hard(i)` ; chaque bloc donne exactement le
    /// résultat de [`IntMinSum::decode`]. Seules les `llrs.len()` premières issues ont un sens :
    /// une voie sans bloc (`i ≥ llrs.len()`) rend `converged = false, iterations = 0` et des
    /// décisions sans signification (test `inactive_batch_lanes_are_never_reported_converged`).
    /// Erreur (rien n'est décodé) si un bloc n'a pas `n` valeurs ou s'il y a plus de `W` blocs.
    pub fn decode_batch<const W: usize>(
        &self,
        code: &LdpcCode,
        llrs: &[&[i8]],
        s: &mut BatchScratch<W>,
    ) -> Result<[Outcome; W], LengthError> {
        if llrs.len() > W {
            return Err(LengthError {
                expected: W,
                got: llrs.len(),
            });
        }
        if let Some(bad) = llrs.iter().find(|l| l.len() != code.n()) {
            return Err(LengthError {
                expected: code.n(),
                got: bad.len(),
            });
        }
        s.core.prepare(code);
        let mut active = [false; W];
        for (j, a) in active.iter_mut().enumerate() {
            *a = j < llrs.len();
        }
        for (i, d) in s.core.l.iter_mut().enumerate() {
            for (j, x) in d.iter_mut().enumerate() {
                *x = llrs.get(j).map_or(0, |l| i16::from(l[i].max(-127)));
            }
        }
        let out = s.core.run(code, self.alpha(code), self.max_iter, active);
        s.hard.resize(W, Vec::new());
        for (j, h) in s.hard.iter_mut().enumerate() {
            h.resize(code.n(), 0);
            for (hb, x) in h.iter_mut().zip(&s.core.l) {
                *hb = u8::from(x[j] <= 0);
            }
        }
        Ok(out)
    }
}

/// Opérations élément par élément sur `W` voies, écrites sous la forme que le vectoriseur de
/// LLVM reconnaît (aucune intrinsèque : SSE2 sur x86_64, NEON sur arm64). Masques : −1 / 0.
mod lane {
    use super::MSG_MAX;

    macro_rules! map {
        ($w:ident, |$j:ident| $e:expr) => {{
            let mut o = [0; $w];
            for $j in 0..$w {
                o[$j] = $e;
            }
            o
        }};
    }

    #[inline(always)]
    pub fn sub_i8<const W: usize>(a: &[i16; W], b: &[i8; W]) -> [i16; W] {
        map!(W, |j| a[j] - i16::from(b[j]))
    }
    #[inline(always)]
    pub fn sub<const W: usize>(a: &[i16; W], b: &[i16; W]) -> [i16; W] {
        map!(W, |j| a[j] - b[j])
    }
    #[inline(always)]
    pub fn add<const W: usize>(a: &[i16; W], b: &[i16; W]) -> [i16; W] {
        map!(W, |j| a[j] + b[j])
    }
    #[inline(always)]
    pub fn xor<const W: usize>(a: &[i16; W], b: &[i16; W]) -> [i16; W] {
        map!(W, |j| a[j] ^ b[j])
    }
    #[inline(always)]
    pub fn or<const W: usize>(a: &[i16; W], b: &[i16; W]) -> [i16; W] {
        map!(W, |j| a[j] | b[j])
    }
    /// −1 si `a ≤ 0` (décision « 1 »), 0 sinon.
    #[inline(always)]
    pub fn le0<const W: usize>(a: &[i16; W]) -> [i16; W] {
        map!(W, |j| -i16::from(a[j] <= 0))
    }
    #[inline(always)]
    pub fn from_bool<const W: usize>(a: &[bool; W]) -> [i16; W] {
        map!(W, |j| -i16::from(a[j]))
    }
    /// −1 si négatif, 0 sinon.
    #[inline(always)]
    pub fn sign<const W: usize>(a: &[i16; W]) -> [i16; W] {
        map!(W, |j| a[j] >> 15)
    }
    /// Valeur absolue (jamais appelée sur `i16::MIN`, voir les bornes du module).
    #[inline(always)]
    pub fn abs<const W: usize>(a: &[i16; W]) -> [i16; W] {
        map!(W, |j| a[j].max(-a[j]))
    }
    #[inline(always)]
    pub fn min<const W: usize>(a: &[i16; W], b: &[i16; W]) -> [i16; W] {
        map!(W, |j| a[j].min(b[j]))
    }
    #[inline(always)]
    pub fn max<const W: usize>(a: &[i16; W], b: &[i16; W]) -> [i16; W] {
        map!(W, |j| a[j].max(b[j]))
    }
    #[inline(always)]
    pub fn lt<const W: usize>(a: &[i16; W], b: &[i16; W]) -> [i16; W] {
        map!(W, |j| -i16::from(a[j] < b[j]))
    }
    #[inline(always)]
    pub fn eq<const W: usize>(a: &[i16; W], b: &[i16; W]) -> [i16; W] {
        map!(W, |j| -i16::from(a[j] == b[j]))
    }
    /// `m ? a : b` par voie (`m` = −1 ou 0).
    #[inline(always)]
    pub fn blend<const W: usize>(m: &[i16; W], a: &[i16; W], b: &[i16; W]) -> [i16; W] {
        map!(W, |j| (a[j] & m[j]) | (b[j] & !m[j]))
    }
    /// Message borné à ± 127 → `i8` (exact : `|a| ≤ MSG_MAX`).
    #[inline(always)]
    pub fn narrow<const W: usize>(a: &[i16; W]) -> [i8; W] {
        map!(W, |j| a[j] as i8)
    }
    /// `min(127, (α₈ · x + 128) >> 8)` par voie (`0 ≤ x`, `α₈ ≤ 256`).
    #[inline(always)]
    pub fn norm<const W: usize>(a: &[i16; W], alpha: i32) -> [i16; W] {
        map!(
            W,
            |j| ((i32::from(a[j]) * alpha + 128) >> 8).min(i32::from(MSG_MAX)) as i16
        )
    }
}
