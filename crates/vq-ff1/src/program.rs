//! Programme de types d'une session FF1 à types mêlés (ADR 0012, révision FF1-H « sessions à
//! types mêlés (8-MR) », § 1 et § 2 ; lot A5).
//!
//! Un **type** est un couple (cellule `c`, identifiant de code) : celui que l'octet \[7\] du
//! bandeau annonce pour CHAQUE état. Un **programme** est une liste ordonnée de couples
//! (type, `k_t`), `k_t ≥ 1`, de 1 à [`MAX_TYPES`] types distincts, de période `p = Σ k_t` ∈
//! {16, 32, 64} ([`PERIODS`]). Le type de l'état de compteur `x` est `T[x mod p]` ; `p` divise
//! 2³², la règle tient donc à travers le rebouclage du compteur.
//!
//! Grammaire de l'option `--program` : entrées séparées par des virgules, entrée =
//! `c<cellule>:<code>x<nombre>` (exemple : `c2:3x10,c2:0x6`). Les nombres sont décimaux ; des
//! blancs ASCII autour d'une entrée sont tolérés ; rien d'autre.
//!
//! **Règle de disposition** (§ 1.2, exacte et déterministe, fixée par ses vecteurs de test) :
//! les types sont placés par fréquence croissante (`k` croissant, puis ordre de déclaration) ;
//! le plus fréquent prend toutes les cases restantes. Un type de `k` états essaie les décalages
//! `o` ∈ [0, ⌈p/k⌉), positions `o + ⌊j·p/k⌋` (j = 0 … k − 1) ; parmi les décalages dont toutes les
//! positions sont libres, il retient celui qui maximise la plus petite distance cyclique aux
//! cases déjà prises (égalité : plus petit `o` ; premier type : `o = 0`) ; si aucun décalage
//! n'est entièrement libre, chaque position avance jusqu'à la première case libre et le décalage
//! de déplacement total minimal est retenu (égalité : plus petit `o`). Implémentation de
//! référence : `disposition` de `research/reports/data/architectures_plan/apres_c0_ff1h_programmes.py`.
//!
//! Un programme à un seul type est une session FF1 à un type (drapeaux nuls, bandeaux
//! identiques octet pour octet à FF1 d'avant A5) : [`Ff1Program::is_mixed`] est faux.

use std::fmt;

use super::geometry::{Capacity, Ff1CodeSet, Ff1Format, FormatError};

/// Types distincts au plus dans un programme (révision FF1-H § 1.1).
pub const MAX_TYPES: usize = 6;
/// Périodes admises (annoncées par les bits 2-3 des drapeaux, [`super::mixed_flags`]).
pub const PERIODS: [u32; 3] = [16, 32, 64];
/// Période maximale (taille de la table `T`).
pub const MAX_PERIOD: usize = 64;
/// Cellules admises dans un programme (pixels écran, révision FF1-H § 1.1). La géométrie les
/// contrôle encore ([`Ff1Format::validate`]) : une cellule que celle-ci refuse est refusée par
/// [`Ff1Program::capacities`].
pub const PROGRAM_CELLS: [u8; 6] = [2, 3, 4, 6, 8, 12];
/// Longueur maximale du texte de `--program` (octets) : borne l'analyse.
pub const MAX_PROGRAM_TEXT: usize = 256;
/// Chiffres au plus d'un nombre du texte (aucun dépassement de `u32`).
const MAX_DIGITS: usize = 9;

/// Type d'un état : cellule et identifiant de code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ff1Type {
    /// Côté de cellule `c` (pixels écran).
    pub cell_px: u8,
    /// Identifiant de code FF1.
    pub code: u8,
}

impl Ff1Type {
    /// Type d'un format (sa cellule et son code).
    pub fn of(format: &Ff1Format) -> Ff1Type {
        Ff1Type {
            cell_px: format.cell_px,
            code: format.code,
        }
    }

    /// Format de ce type sur l'écran `width × height` au module `module`.
    pub fn format(self, width: u16, height: u16, module: u8) -> Ff1Format {
        Ff1Format {
            width,
            height,
            module,
            cell_px: self.cell_px,
            code: self.code,
        }
    }

    /// Octet \[7\] du bandeau : cellule (4 bits forts) ‖ code (4 bits faibles). Jamais nul pour
    /// un type admis (cellule ≥ 2) : 0 désigne « aucun type » (front du labo).
    pub fn byte(self) -> u8 {
        (self.cell_px << 4) | (self.code & 0x0F)
    }

    /// Type de l'octet \[7\] `b` (sans contrôle : le format le contrôle).
    pub fn from_byte(b: u8) -> Ff1Type {
        Ff1Type {
            cell_px: b >> 4,
            code: b & 0x0F,
        }
    }
}

/// Indice du type le plus robuste de `kinds` : plus grande cellule, puis plus petit rendement
/// (jeu de codes `set`), puis premier de la liste (révision FF1-H § 4.5 et § 4.6). 0 pour une
/// liste vide.
pub fn most_robust_of(kinds: &[Ff1Type], set: Ff1CodeSet) -> usize {
    let rate = |code: u8| {
        set.params(code)
            .map_or((1, 1), |(_, num, den)| (u64::from(num), u64::from(den)))
    };
    let mut best = 0usize;
    for (i, a) in kinds.iter().enumerate().skip(1) {
        let c = kinds[best];
        let ((na, da), (nb, db)) = (rate(a.code), rate(c.code));
        // Rendement plus petit : na/da < nb/db.
        let lower_rate = na * db < nb * da;
        if a.cell_px > c.cell_px || (a.cell_px == c.cell_px && lower_rate) {
            best = i;
        }
    }
    best
}

impl fmt::Display for Ff1Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "c{}:{}", self.cell_px, self.code)
    }
}

/// Entrée d'un programme : un type et son nombre d'états par période.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ProgramEntry {
    /// Type.
    pub kind: Ff1Type,
    /// Nombre d'états `k_t` du type par période.
    pub count: u32,
}

/// Programme refusé (avant toute préparation de l'émission).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProgramError {
    /// Aucune entrée.
    Empty,
    /// Texte plus long que [`MAX_PROGRAM_TEXT`] octets.
    TooLong(usize),
    /// Entrée mal formée (rang à partir de 1).
    Syntax {
        /// Rang de l'entrée.
        entry: usize,
    },
    /// Nombre d'états nul (rang à partir de 1).
    ZeroCount {
        /// Rang de l'entrée.
        entry: usize,
    },
    /// Cellule hors de [`PROGRAM_CELLS`].
    Cell(u32),
    /// Identifiant de code hors du jeu admis.
    Code(u32),
    /// Type déclaré deux fois.
    Repeated(Ff1Type),
    /// Plus de [`MAX_TYPES`] types.
    TooManyTypes(usize),
    /// Période `Σ k_t` hors de [`PERIODS`].
    Period(u64),
    /// Format d'un type refusé sur l'écran de l'émission (`NoBlock` : aucun bloc).
    Format {
        /// Type refusé.
        kind: Ff1Type,
        /// Raison.
        error: FormatError,
    },
}

impl fmt::Display for ProgramError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProgramError::Empty => write!(f, "programme vide"),
            ProgramError::TooLong(n) => write!(
                f,
                "programme trop long : {n} octets (au plus {MAX_PROGRAM_TEXT})"
            ),
            ProgramError::Syntax { entry } => write!(
                f,
                "entrée {entry} mal formée (attendu c<cellule>:<code>x<nombre>, ex. c2:3x10)"
            ),
            ProgramError::ZeroCount { entry } => {
                write!(f, "entrée {entry} : nombre d'états nul")
            }
            ProgramError::Cell(c) => {
                write!(f, "cellule refusée : {c} px (admises : 2, 3, 4, 6, 8, 12)")
            }
            ProgramError::Code(c) => write!(f, "code refusé : {c}"),
            ProgramError::Repeated(t) => write!(f, "type répété : {t}"),
            ProgramError::TooManyTypes(n) => {
                write!(f, "{n} types (au plus {MAX_TYPES})")
            }
            ProgramError::Period(p) => {
                write!(f, "période {p} (somme des nombres : 16, 32 ou 64)")
            }
            ProgramError::Format { kind, error } => write!(f, "type {kind} : {error}"),
        }
    }
}

impl std::error::Error for ProgramError {}

/// Programme de types d'une session, validé, avec sa table `T` (résidu du compteur → indice du
/// type dans l'ordre de déclaration).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ff1Program {
    set: Ff1CodeSet,
    entries: Vec<ProgramEntry>,
    slots: Vec<u8>,
}

/// Nombre décimal de 1 à [`MAX_DIGITS`] chiffres ASCII, rien d'autre.
fn number(s: &str) -> Option<u32> {
    if s.is_empty() || s.len() > MAX_DIGITS || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// Entrée `c<cellule>:<code>x<nombre>` → (cellule, code, nombre), non bornés.
fn entry(s: &str) -> Option<(u32, u32, u32)> {
    let rest = s.strip_prefix('c')?;
    let (cell, rest) = rest.split_once(':')?;
    let (code, count) = rest.split_once('x')?;
    Some((number(cell)?, number(code)?, number(count)?))
}

/// Distance cyclique entre deux cases d'une table de période `p`.
fn cyclic(a: usize, b: usize, p: usize) -> usize {
    let d = (a + p - b) % p;
    d.min(p - d)
}

/// Règle de disposition du § 1.2 (voir l'en-tête du module) : table `T` de période `Σ counts`
/// et, par type, vrai s'il a été placé sans collision (écarts ⌊p/k⌋ ou ⌈p/k⌉). `counts` est
/// validé (1 à [`MAX_TYPES`] entrées non nulles, somme ≤ [`MAX_PERIOD`]).
fn dispose(counts: &[u32]) -> (Vec<u8>, Vec<bool>) {
    let p: usize = counts.iter().map(|&k| k as usize).sum();
    let mut slot: Vec<Option<u8>> = vec![None; p];
    let mut regular = vec![false; counts.len()];
    let mut order: Vec<usize> = (0..counts.len()).collect();
    order.sort_by_key(|&t| (counts[t], t));
    for (idx, &t) in order.iter().enumerate() {
        let k = counts[t] as usize;
        let tt = t as u8;
        if idx + 1 == order.len() {
            for s in slot.iter_mut().filter(|s| s.is_none()) {
                *s = Some(tt);
            }
            break;
        }
        let taken: Vec<usize> = (0..p).filter(|&r| slot[r].is_some()).collect();
        let offsets = p.div_ceil(k);
        // Décalages entièrement libres : plus grande distance minimale, puis plus petit `o`.
        let mut best: Option<(usize, usize)> = None; // (distance, o)
        for o in 0..offsets {
            let xs = (0..k).map(|j| (o + j * p / k) % p);
            if xs.clone().all(|x| slot[x].is_none()) {
                let score = xs
                    .flat_map(|x| taken.iter().map(move |&r| cyclic(x, r, p)))
                    .min()
                    .unwrap_or(p);
                if best.is_none_or(|(s, _)| score > s) {
                    best = Some((score, o));
                }
            }
        }
        if let Some((_, o)) = best {
            for j in 0..k {
                slot[(o + j * p / k) % p] = Some(tt);
            }
            regular[t] = true;
            continue;
        }
        // Aucun décalage libre : chaque position avance jusqu'à la première case libre ;
        // déplacement total minimal, puis plus petit `o`.
        let mut fallback: Option<(usize, Vec<Option<u8>>)> = None;
        for o in 0..offsets {
            let mut trial = slot.clone();
            let mut cost = 0usize;
            for j in 0..k {
                let x = o + j * p / k;
                let mut d = 0usize;
                // Il reste au moins `k − j` cases libres (les types suivants sont au moins aussi
                // fréquents et la somme vaut `p`) ; `d < p` borne la boucle en tout état de cause.
                while d < p && trial[(x + d) % p].is_some() {
                    d += 1;
                }
                trial[(x + d) % p] = Some(tt);
                cost += d;
            }
            if fallback.as_ref().is_none_or(|(c, _)| cost < *c) {
                fallback = Some((cost, trial));
            }
        }
        if let Some((_, trial)) = fallback {
            slot = trial;
        }
    }
    let slots = slot.into_iter().map(|s| s.unwrap_or(0)).collect();
    (slots, regular)
}

impl Ff1Program {
    /// Analyse et valide le texte de `--program` (jeu de codes `set`). La capacité sur l'écran
    /// de l'émission se contrôle ensuite par [`Self::capacities`].
    pub fn parse(text: &str, set: Ff1CodeSet) -> Result<Ff1Program, ProgramError> {
        if text.len() > MAX_PROGRAM_TEXT {
            return Err(ProgramError::TooLong(text.len()));
        }
        if text.trim().is_empty() {
            return Err(ProgramError::Empty);
        }
        let mut raw = Vec::new();
        for (i, part) in text.split(',').enumerate() {
            let (cell, code, count) = entry(part.trim_matches(|c: char| c.is_ascii_whitespace()))
                .ok_or(ProgramError::Syntax { entry: i + 1 })?;
            raw.push((cell, code, count));
        }
        let mut entries = Vec::with_capacity(raw.len());
        for (i, &(cell, code, count)) in raw.iter().enumerate() {
            if count == 0 {
                return Err(ProgramError::ZeroCount { entry: i + 1 });
            }
            let cell_px = u8::try_from(cell)
                .ok()
                .filter(|c| PROGRAM_CELLS.contains(c))
                .ok_or(ProgramError::Cell(cell))?;
            let code = u8::try_from(code)
                .ok()
                .filter(|&c| set.params(c).is_some())
                .ok_or(ProgramError::Code(code))?;
            entries.push(ProgramEntry {
                kind: Ff1Type { cell_px, code },
                count,
            });
        }
        Ff1Program::new(&entries, set)
    }

    /// Programme des entrées `entries` (ordre de déclaration), validé pour le jeu `set`.
    pub fn new(entries: &[ProgramEntry], set: Ff1CodeSet) -> Result<Ff1Program, ProgramError> {
        if entries.is_empty() {
            return Err(ProgramError::Empty);
        }
        for (i, e) in entries.iter().enumerate() {
            if e.count == 0 {
                return Err(ProgramError::ZeroCount { entry: i + 1 });
            }
            if !PROGRAM_CELLS.contains(&e.kind.cell_px) {
                return Err(ProgramError::Cell(u32::from(e.kind.cell_px)));
            }
            if set.params(e.kind.code).is_none() {
                return Err(ProgramError::Code(u32::from(e.kind.code)));
            }
            if entries[..i].iter().any(|x| x.kind == e.kind) {
                return Err(ProgramError::Repeated(e.kind));
            }
        }
        if entries.len() > MAX_TYPES {
            return Err(ProgramError::TooManyTypes(entries.len()));
        }
        let p: u64 = entries.iter().map(|e| u64::from(e.count)).sum();
        if !PERIODS.iter().any(|&x| u64::from(x) == p) {
            return Err(ProgramError::Period(p));
        }
        let counts: Vec<u32> = entries.iter().map(|e| e.count).collect();
        let (slots, _) = dispose(&counts);
        Ok(Ff1Program {
            set,
            entries: entries.to_vec(),
            slots,
        })
    }

    /// Entrées, dans l'ordre de déclaration (l'indice d'un type est son rang ici).
    pub fn entries(&self) -> &[ProgramEntry] {
        &self.entries
    }

    /// Types, dans l'ordre de déclaration.
    pub fn types(&self) -> impl Iterator<Item = Ff1Type> + '_ {
        self.entries.iter().map(|e| e.kind)
    }

    /// Nombre de types.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Toujours faux pour un programme validé (au moins un type).
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Jeu de codes du programme.
    pub fn code_set(&self) -> Ff1CodeSet {
        self.set
    }

    /// Période `p` (16, 32 ou 64).
    pub fn period(&self) -> u32 {
        self.slots.len() as u32
    }

    /// Vrai si la session est à types mêlés (au moins deux types) ; un programme à un seul
    /// type est une session FF1 à un type.
    pub fn is_mixed(&self) -> bool {
        self.entries.len() > 1
    }

    /// Drapeaux du bandeau : [`super::FLAG_MIXED`] et la période en session mêlée ; 0 pour un
    /// programme à un seul type (FF1 d'avant A5).
    pub fn flags(&self) -> u8 {
        if self.is_mixed() {
            super::mixed_flags(self.period()).unwrap_or(0)
        } else {
            0
        }
    }

    /// Table `T` : indice du type de chaque résidu du compteur.
    pub fn slots(&self) -> &[u8] {
        &self.slots
    }

    /// Indice du type de l'état de compteur `counter` (`T[counter mod p]`).
    pub fn type_index_at(&self, counter: u32) -> usize {
        usize::from(self.slots[counter as usize % self.slots.len()])
    }

    /// Type de l'état de compteur `counter`.
    pub fn type_at(&self, counter: u32) -> Ff1Type {
        self.entries[self.type_index_at(counter)].kind
    }

    /// Indice du type `kind`, s'il est au programme.
    pub fn index_of(&self, kind: Ff1Type) -> Option<usize> {
        self.entries.iter().position(|e| e.kind == kind)
    }

    /// Indice du type le plus robuste : plus grande cellule, puis plus petit rendement, puis
    /// premier déclaré (révision FF1-H § 4.5 et § 4.6, `--types robust`).
    pub fn most_robust(&self) -> usize {
        let kinds: Vec<Ff1Type> = self.types().collect();
        most_robust_of(&kinds, self.set)
    }

    /// Formats des types (ordre de déclaration) sur l'écran `width × height`, module `module`.
    pub fn formats(&self, width: u16, height: u16, module: u8) -> Vec<Ff1Format> {
        self.types()
            .map(|t| t.format(width, height, module))
            .collect()
    }

    /// Capacité par type sur l'écran RÉEL de l'émission (révision FF1-H § 3) : refus du premier
    /// type dont le format est refusé (cellule refusée par la géométrie, écran trop petit,
    /// aucun bloc : `FormatError::NoBlock`).
    pub fn capacities(
        &self,
        width: u16,
        height: u16,
        module: u8,
    ) -> Result<Vec<Capacity>, ProgramError> {
        self.types()
            .map(|kind| {
                kind.format(width, height, module)
                    .capacity_in(self.set)
                    .map_err(|error| ProgramError::Format { kind, error })
            })
            .collect()
    }
}

impl fmt::Display for Ff1Program {
    /// Forme canonique (`c2:3x10,c2:0x6`), relue à l'identique par [`Ff1Program::parse`].
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, e) in self.entries.iter().enumerate() {
            if i > 0 {
                f.write_str(",")?;
            }
            write!(f, "{}x{}", e.kind, e.count)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{flags_period, FLAG_MIXED};
    use vq_softfec::prng::mix64;

    const D: Ff1CodeSet = Ff1CodeSet::Decided;

    /// Table `T` écrite en types (`c2:3 …`), comme `apres_c0_*.out`.
    fn table(p: &Ff1Program) -> String {
        p.slots()
            .iter()
            .map(|&i| p.entries()[usize::from(i)].kind.to_string())
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn residues(p: &Ff1Program, kind: &str) -> Vec<usize> {
        let t = p.types().position(|t| t.to_string() == kind).unwrap();
        (0..p.slots().len())
            .filter(|&r| usize::from(p.slots()[r]) == t)
            .collect()
    }

    /// Vecteurs du registre de G (ADR 0013, révision après C0 ; `apres_c0_registre.out`
    /// l. 117 et 132) et de la première rédaction (`apres_c0_ff1h_programmes.out` § 6).
    #[test]
    fn registry_and_draft_vectors() {
        let ga = Ff1Program::parse("c2:3x10,c2:0x6", D).unwrap();
        assert_eq!(
            table(&ga),
            "c2:0 c2:3 c2:0 c2:3 c2:3 c2:0 c2:3 c2:3 c2:0 c2:3 c2:0 c2:3 c2:3 c2:0 c2:3 c2:3"
        );
        assert_eq!(residues(&ga, "c2:0"), [0, 2, 5, 8, 10, 13]);

        let gc = Ff1Program::parse("c2:3x4,c2:2x3,c4:3x4,c8:0x5", D).unwrap();
        assert_eq!(
            table(&gc),
            "c2:2 c4:3 c8:0 c2:3 c4:3 c2:2 c8:0 c2:3 c4:3 c8:0 c2:2 c2:3 c4:3 c8:0 c8:0 c2:3"
        );
        assert_eq!(residues(&gc, "c2:2"), [0, 5, 10]);
        assert_eq!(residues(&gc, "c2:3"), [3, 7, 11, 15]);
        assert_eq!(residues(&gc, "c4:3"), [1, 4, 8, 12]);
        assert_eq!(residues(&gc, "c8:0"), [2, 6, 9, 13, 14]);

        let pa = Ff1Program::parse("c2:3x12,c2:0x4", D).unwrap();
        assert_eq!(
            table(&pa),
            "c2:0 c2:3 c2:3 c2:3 c2:0 c2:3 c2:3 c2:3 c2:0 c2:3 c2:3 c2:3 c2:0 c2:3 c2:3 c2:3"
        );
        let pc = Ff1Program::parse("c2:3x10,c3:3x3,c4:3x1,c8:3x1,c12:3x1", D).unwrap();
        assert_eq!(
            table(&pc),
            "c4:3 c3:3 c2:3 c2:3 c12:3 c2:3 c3:3 c2:3 c8:3 c2:3 c2:3 c3:3 c2:3 c2:3 c2:3 c2:3"
        );
        for p in [&ga, &gc, &pa, &pc] {
            assert_eq!(p.period(), 16);
            assert!(p.is_mixed());
            assert_eq!(p.flags(), FLAG_MIXED);
        }
    }

    /// Autres vecteurs, sortis de la fonction de référence `disposition` du script versé
    /// (`apres_c0_ff1h_programmes.py`), dont P-B et P-D (§ 6 du `.out`) et les périodes 32
    /// et 64 (fonction appelée hors dépôt, sortie recopiée ici).
    #[test]
    fn reference_function_vectors() {
        let cases: [(&str, &[u8]); 7] = [
            (
                "c2:3x12,c3:3x4",
                &[1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0],
            ),
            (
                "c2:3x8,c3:3x3,c4:3x2,c8:3x2,c12:3x1",
                &[4, 1, 3, 0, 2, 0, 1, 0, 0, 0, 3, 1, 2, 0, 0, 0],
            ),
            (
                "c2:3x17,c3:0x7,c4:1x5,c8:0x3",
                &[
                    3, 2, 1, 0, 0, 1, 0, 2, 0, 0, 3, 1, 0, 2, 1, 0, 0, 0, 0, 1, 2, 3, 0, 1, 0, 0,
                    2, 0, 1, 0, 0, 0,
                ],
            ),
            (
                "c2:3x30,c2:1x13,c3:3x9,c4:0x7,c8:3x4,c12:0x1",
                &[
                    5, 3, 2, 1, 0, 0, 0, 1, 4, 2, 3, 0, 1, 0, 0, 0, 2, 1, 0, 3, 0, 0, 1, 2, 4, 0,
                    0, 1, 3, 0, 2, 0, 1, 0, 0, 0, 0, 3, 2, 1, 4, 0, 1, 0, 2, 0, 3, 1, 0, 0, 0, 2,
                    1, 0, 0, 3, 4, 1, 2, 0, 0, 0, 1, 0,
                ],
            ),
            (
                "c2:3x5,c3:0x5,c4:0x5,c6:0x5,c8:0x22,c12:0x22",
                &[
                    0, 4, 4, 2, 5, 4, 1, 5, 4, 3, 5, 4, 0, 5, 4, 2, 5, 4, 1, 5, 4, 3, 5, 4, 5, 0,
                    4, 5, 2, 4, 5, 1, 4, 5, 3, 4, 5, 4, 0, 5, 4, 2, 5, 4, 1, 5, 4, 3, 5, 4, 5, 0,
                    4, 5, 2, 4, 5, 1, 4, 5, 3, 4, 5, 5,
                ],
            ),
            (
                "c2:3x3,c3:3x3,c4:3x3,c6:3x3,c8:3x2,c12:3x2",
                &[4, 0, 2, 3, 5, 1, 0, 2, 4, 3, 1, 0, 5, 2, 3, 1],
            ),
            ("c2:3x16", &[0; 16]),
        ];
        for (text, want) in cases {
            let p = Ff1Program::parse(text, D).unwrap();
            assert_eq!(p.slots(), want, "{text}");
            assert_eq!(p.to_string(), text);
        }
    }

    /// Un programme à un type est FF1 à un type : drapeaux nuls.
    #[test]
    fn single_type_program_is_plain_ff1() {
        for (text, p) in [("c2:3x16", 16), ("c3:0x32", 32), ("c4:1x64", 64)] {
            let prog = Ff1Program::parse(text, D).unwrap();
            assert!(!prog.is_mixed());
            assert_eq!(prog.flags(), 0);
            assert_eq!(prog.period(), p);
            assert!(prog.slots().iter().all(|&s| s == 0));
            assert_eq!(prog.most_robust(), 0);
        }
        // Périodes 32 et 64 : drapeaux d'une session mêlée qui annoncent la période.
        let p32 = Ff1Program::parse("c2:3x20,c3:0x12", D).unwrap();
        assert_eq!(flags_period(p32.flags()), Some(32));
        let p64 = Ff1Program::parse("c2:3x40,c3:0x24", D).unwrap();
        assert_eq!(flags_period(p64.flags()), Some(64));
    }

    /// Grammaire et refus (révision FF1-H § 3). Feature `experimental` : les refus de codes
    /// emploient les deux jeux.
    #[cfg(feature = "experimental")]
    #[test]
    fn grammar_and_refusals() {
        let x = Ff1CodeSet::WithExperimental;
        // Blancs autour des entrées tolérés ; forme canonique sans blancs.
        let p = Ff1Program::parse(" c2:3x10 , c2:0x6 ", D).unwrap();
        assert_eq!(p.to_string(), "c2:3x10,c2:0x6");
        let syntax = [
            ("c2:3x10,", 2),
            (",c2:3x16", 1),
            ("c2:3x10,,c2:0x6", 2),
            ("C2:3x16", 1),
            ("c2-3x16", 1),
            ("c2:3X16", 1),
            ("c2:3x", 1),
            ("c:3x16", 1),
            ("c2:x16", 1),
            ("c2:3x+16", 1),
            ("c2:3x-16", 1),
            ("c2:3x1 6", 1),
            ("c2:3x16;c3:0x16", 1),
            ("c2:3x10,c2:0x6x", 2),
            ("c2:3x10,c2:0:6", 2),
            ("c2:3x1234567890", 1),
            ("c２:3x16", 1),
        ];
        for (t, entry) in syntax {
            assert_eq!(
                Ff1Program::parse(t, D),
                Err(ProgramError::Syntax { entry }),
                "{t:?}"
            );
        }
        assert_eq!(Ff1Program::parse("", D), Err(ProgramError::Empty));
        assert_eq!(Ff1Program::parse("  ", D), Err(ProgramError::Empty));
        let long = "c2:3x16,".repeat(40);
        assert_eq!(
            Ff1Program::parse(&long, D),
            Err(ProgramError::TooLong(long.len()))
        );
        assert_eq!(
            Ff1Program::parse("c2:3x16,c3:0x0", D),
            Err(ProgramError::ZeroCount { entry: 2 })
        );
        for c in [0u32, 1, 5, 7, 9, 10, 11, 13, 16, 256, 999_999_999] {
            assert_eq!(
                Ff1Program::parse(&format!("c{c}:3x16"), D),
                Err(ProgramError::Cell(c)),
                "{c}"
            );
        }
        // Codes : jeu décidé 0 à 3 ; 4 à 6 seulement avec le jeu expérimental ; 7 et plus jamais.
        for c in 4u32..=6 {
            assert_eq!(
                Ff1Program::parse(&format!("c2:{c}x16"), D),
                Err(ProgramError::Code(c))
            );
            assert!(Ff1Program::parse(&format!("c2:{c}x16"), x).is_ok());
        }
        for c in [7u32, 15, 16, 300] {
            assert_eq!(
                Ff1Program::parse(&format!("c2:{c}x16"), x),
                Err(ProgramError::Code(c))
            );
        }
        assert_eq!(
            Ff1Program::parse("c2:3x8,c2:3x8", D),
            Err(ProgramError::Repeated(Ff1Type {
                cell_px: 2,
                code: 3
            }))
        );
        assert_eq!(
            Ff1Program::parse("c2:0x2,c2:1x2,c2:2x2,c2:3x2,c3:0x2,c3:1x2,c3:2x4", D),
            Err(ProgramError::TooManyTypes(7))
        );
        for (t, p) in [
            ("c2:3x15", 15),
            ("c2:3x17", 17),
            ("c2:3x8", 8),
            ("c2:3x10,c2:0x4", 14),
            ("c2:3x48", 48),
            ("c2:3x100,c2:0x28", 128),
            ("c2:3x999999999,c2:0x999999999", 1_999_999_998),
        ] {
            assert_eq!(Ff1Program::parse(t, D), Err(ProgramError::Period(p)), "{t}");
        }
        // Le registre ne contient que des programmes admis par le jeu décidé.
        assert!(Ff1Program::parse("c2:3x4,c2:2x3,c4:3x4,c8:0x5", D).is_ok());
        // Messages d'erreur en français, non vides.
        for e in [
            ProgramError::Empty,
            ProgramError::Period(15),
            ProgramError::Cell(5),
            ProgramError::Format {
                kind: Ff1Type {
                    cell_px: 8,
                    code: 0,
                },
                error: FormatError::NoBlock,
            },
        ] {
            assert!(!e.to_string().is_empty());
        }
    }

    /// `T[x mod p]` à travers le rebouclage du compteur (`p` divise 2³²).
    #[test]
    fn type_of_a_counter_survives_the_counter_wrap() {
        let gc = Ff1Program::parse("c2:3x4,c2:2x3,c4:3x4,c8:0x5", D).unwrap();
        let p = gc.period();
        for x in (u32::MAX - 3 * p)..=u32::MAX {
            assert_eq!(
                gc.type_index_at(x),
                usize::from(gc.slots()[(x % p) as usize])
            );
            assert_eq!(
                gc.type_index_at(x.wrapping_add(p)),
                gc.type_index_at(x),
                "{x}"
            );
        }
        // Le résidu suit 2³² − 1 → 0 sans saut.
        assert_eq!(gc.type_index_at(u32::MAX), usize::from(gc.slots()[15]));
        assert_eq!(gc.type_index_at(0), usize::from(gc.slots()[0]));
        assert_eq!(
            gc.type_at(0),
            Ff1Type {
                cell_px: 2,
                code: 2
            }
        );
        assert_eq!(
            gc.index_of(Ff1Type {
                cell_px: 8,
                code: 0
            }),
            Some(3)
        );
        assert_eq!(
            gc.index_of(Ff1Type {
                cell_px: 8,
                code: 3
            }),
            None
        );
    }

    /// Type le plus robuste : plus grande cellule, puis plus petit rendement, puis premier.
    #[test]
    fn most_robust_type() {
        let robust = |t: &str| {
            let p = Ff1Program::parse(t, D).unwrap();
            p.entries()[p.most_robust()].kind.to_string()
        };
        assert_eq!(robust("c2:3x10,c2:0x6"), "c2:0");
        assert_eq!(robust("c2:3x4,c2:2x3,c4:3x4,c8:0x5"), "c8:0");
        assert_eq!(robust("c2:3x10,c3:3x3,c4:3x1,c8:3x1,c12:3x1"), "c12:3");
        assert_eq!(robust("c3:1x8,c3:0x8"), "c3:0");
        assert_eq!(robust("c3:0x8,c3:1x8"), "c3:0");
        assert_eq!(robust("c2:0x8,c3:3x8"), "c3:3");
    }

    /// Propriétés de la disposition sur des programmes tirés (graine fixe) : chaque type
    /// exactement `k_t` fois ; déterministe ; un type placé sans collision a des écarts de
    /// ⌊p/k⌋ ou ⌈p/k⌉ ; forme canonique relue à l'identique ; drapeaux de la période.
    #[test]
    fn disposition_properties_on_drawn_programs() {
        let cells = PROGRAM_CELLS;
        let mut regular_seen = 0usize;
        let mut collisions_seen = 0usize;
        for draw in 0..3000u64 {
            let r = |i: u64| mix64(draw.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ i);
            let p = PERIODS[(r(0) % 3) as usize] as usize;
            let n = 1 + (r(1) % MAX_TYPES as u64) as usize;
            // `n` nombres ≥ 1 de somme `p` : coupures distinctes dans [1, p).
            let mut cuts: Vec<usize> = Vec::new();
            let mut i = 2u64;
            while cuts.len() < n - 1 {
                let c = 1 + (r(i) % (p as u64 - 1)) as usize;
                if !cuts.contains(&c) {
                    cuts.push(c);
                }
                i += 1;
            }
            cuts.sort_unstable();
            cuts.insert(0, 0);
            cuts.push(p);
            let counts: Vec<u32> = cuts.windows(2).map(|w| (w[1] - w[0]) as u32).collect();
            let entries: Vec<ProgramEntry> = counts
                .iter()
                .enumerate()
                .map(|(t, &count)| ProgramEntry {
                    kind: Ff1Type {
                        cell_px: cells[t],
                        code: (r(100 + t as u64) % 4) as u8,
                    },
                    count,
                })
                .collect();
            let prog = Ff1Program::new(&entries, D).unwrap();
            assert_eq!(prog.period() as usize, p);
            for (t, e) in prog.entries().iter().enumerate() {
                let n_t = prog
                    .slots()
                    .iter()
                    .filter(|&&s| usize::from(s) == t)
                    .count();
                assert_eq!(n_t, e.count as usize, "{prog} type {t}");
            }
            assert_eq!(Ff1Program::new(&entries, D).unwrap(), prog);
            assert_eq!(Ff1Program::parse(&prog.to_string(), D).unwrap(), prog);
            let (slots, regular) = dispose(&counts);
            assert_eq!(slots, prog.slots());
            for (t, &reg) in regular.iter().enumerate() {
                if !reg {
                    collisions_seen += usize::from(
                        prog.len() > 1 && {
                            // le dernier placé (le plus fréquent) n'est pas compté
                            let last = (0..counts.len()).max_by_key(|&u| (counts[u], u)).unwrap();
                            t != last
                        },
                    );
                    continue;
                }
                regular_seen += 1;
                let k = counts[t] as usize;
                let pos: Vec<usize> = (0..p)
                    .filter(|&x| usize::from(prog.slots()[x]) == t)
                    .collect();
                for j in 0..k {
                    let gap = (pos[(j + 1) % k] + p - pos[j]) % p;
                    let gap = if gap == 0 { p } else { gap };
                    assert!(
                        gap == p / k || gap == p.div_ceil(k),
                        "{prog} type {t} écart {gap}"
                    );
                }
            }
            if prog.is_mixed() {
                assert_eq!(flags_period(prog.flags()), Some(p as u32));
            } else {
                assert_eq!(prog.flags(), 0);
            }
        }
        // Les deux branches de la règle sont exercées.
        assert!(regular_seen > 1000, "{regular_seen}");
        assert!(collisions_seen > 0, "{collisions_seen}");
    }
}
