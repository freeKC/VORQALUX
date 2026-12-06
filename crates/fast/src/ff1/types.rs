//! Types d'une session à types mêlés, côté récepteur (ADR 0012, révision FF1-H § 4.2, § 4.5 et
//! § 4.6 ; lot A5) : table `T` apprise des bandeaux ([`TypeTable`]), filtre des types décodés
//! ([`TypeFilter`]) et politique de saut sans retour ([`SkipPolicy`]).
//!
//! Le récepteur ne connaît pas le programme de l'émetteur : il lit le type (cellule, code) de
//! chaque état dans l'octet \[7\] de ses bandeaux et le range sous le résidu `compteur mod p` (`p`
//! annoncé par les drapeaux). Une lecture contraire à une entrée la rend « contestée » jusqu'à
//! deux lectures concordantes consécutives ; les rangées d'un état dont l'entrée est vide ou
//! contestée ne sont pas démodulées. Un septième type distinct LU depuis la dernière remise à
//! zéro (nouvelle session, nouvelle époque) est refusé (`TypesEnTrop`), même si un type lu plus
//! tôt a disparu de la table : des bandeaux forgés qui font tourner les types d'un même résidu
//! ne peuvent donc pas faire construire plus de [`MAX_TYPES`] géométries par époque.
//!
//! Bornes : au plus [`MAX_TYPES`] types et [`MAX_PERIOD`] entrées ; aucune allocation dépendant
//! d'un octet de bandeau au-delà.

use super::banner::{Ff1Header, SessionKey};
use super::geometry::Ff1CodeSet;
use super::program::{most_robust_of, Ff1Type, MAX_PERIOD, MAX_TYPES};

/// Entrée de la table `T` pour le résidu d'un compteur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeEntry {
    /// Aucune lecture encore : l'état est sans type.
    Empty,
    /// Lecture contraire non confirmée : l'état est écarté.
    Contested,
    /// Type connu.
    Known(Ff1Type),
}

/// Issue d'une lecture de bandeau ([`TypeTable::observe`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeReading {
    /// Table inactive (session à un type).
    Inactive,
    /// Entrée vide remplie.
    Filled,
    /// Lecture conforme à l'entrée.
    Agreed,
    /// Lecture contraire (ou contestation encore ouverte).
    Contested,
    /// Contestation close : deux lectures concordantes consécutives fixent l'entrée.
    Settled,
    /// Septième type distinct : lecture refusée (`TypesEnTrop`).
    TooMany,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Slot {
    kind: Option<Ff1Type>,
    /// Contestation ouverte : dernière lecture contraire et nombre de lectures consécutives
    /// qui la confirment.
    candidate: Option<Ff1Type>,
    streak: u8,
}

/// Table `T` d'une session mêlée (révision FF1-H § 4.2).
#[derive(Clone, Debug)]
pub struct TypeTable {
    /// Période `p` (16, 32 ou 64) ; 0 : table inactive (session à un type ou aucune session).
    period: usize,
    slots: [Slot; MAX_PERIOD],
    /// Lectures contraires à une entrée (cumul).
    conflicts: u64,
    /// Lectures refusées, septième type (cumul).
    refused: u64,
    /// Types distincts lus depuis la dernière remise à zéro (entrées, contestations et
    /// lectures écartées depuis comprises), [`MAX_TYPES`] au plus.
    seen: [Option<Ff1Type>; MAX_TYPES],
}

impl Default for TypeTable {
    fn default() -> Self {
        TypeTable {
            period: 0,
            slots: [Slot::default(); MAX_PERIOD],
            conflicts: 0,
            refused: 0,
            seen: [None; MAX_TYPES],
        }
    }
}

impl TypeTable {
    /// Table vide et inactive.
    pub fn new() -> TypeTable {
        TypeTable::default()
    }

    /// Vide la table (nouvelle session, nouvelle époque) et l'active pour la période `period`
    /// (`None` ou une période hors de {16, 32, 64} : inactive). Les cumuls sont gardés.
    pub fn reset(&mut self, period: Option<u32>) {
        self.period = match period {
            Some(p @ (16 | 32 | 64)) => p as usize,
            _ => 0,
        };
        self.slots = [Slot::default(); MAX_PERIOD];
        self.seen = [None; MAX_TYPES];
    }

    /// Période (0 si inactive).
    pub fn period(&self) -> usize {
        self.period
    }

    /// Vrai si la table est active (session mêlée).
    pub fn is_active(&self) -> bool {
        self.period > 0
    }

    /// Lectures contraires depuis la création (`conflits_type`).
    pub fn conflicts(&self) -> u64 {
        self.conflicts
    }

    /// Lectures refusées (septième type) depuis la création (`TypesEnTrop`).
    pub fn refused(&self) -> u64 {
        self.refused
    }

    fn slot(&self, counter: u32) -> usize {
        counter as usize % self.period.max(1)
    }

    /// Types distincts lus depuis la dernière remise à zéro, dans l'ordre de leur première
    /// lecture ([`MAX_TYPES`] au plus).
    pub fn seen_kinds(&self) -> Vec<Ff1Type> {
        self.seen.iter().flatten().copied().collect()
    }

    /// Lecture d'un bandeau de la session : type `kind` de l'état `counter`. Un type qui n'est
    /// pas parmi les [`MAX_TYPES`] premiers types distincts lus depuis la dernière remise à
    /// zéro est refusé ([`TypeReading::TooMany`]) sans toucher à la table.
    pub fn observe(&mut self, counter: u32, kind: Ff1Type) -> TypeReading {
        if self.period == 0 {
            return TypeReading::Inactive;
        }
        if !self.seen.contains(&Some(kind)) {
            match self.seen.iter_mut().find(|x| x.is_none()) {
                Some(free) => *free = Some(kind),
                None => {
                    self.refused += 1;
                    return TypeReading::TooMany;
                }
            }
        }
        let r = self.slot(counter);
        let s = &mut self.slots[r];
        match (s.kind, s.candidate) {
            (None, _) => {
                *s = Slot {
                    kind: Some(kind),
                    candidate: None,
                    streak: 0,
                };
                TypeReading::Filled
            }
            (Some(k), None) if k == kind => TypeReading::Agreed,
            (Some(_), None) => {
                self.conflicts += 1;
                s.candidate = Some(kind);
                s.streak = 1;
                TypeReading::Contested
            }
            (Some(k), Some(c)) => {
                if k != kind {
                    self.conflicts += 1;
                }
                if c == kind {
                    s.streak = s.streak.saturating_add(1);
                } else {
                    s.candidate = Some(kind);
                    s.streak = 1;
                }
                if s.streak >= 2 {
                    *s = Slot {
                        kind: Some(kind),
                        candidate: None,
                        streak: 0,
                    };
                    TypeReading::Settled
                } else {
                    TypeReading::Contested
                }
            }
        }
    }

    /// Entrée de l'état `counter` (`Empty` si la table est inactive).
    pub fn lookup(&self, counter: u32) -> TypeEntry {
        if self.period == 0 {
            return TypeEntry::Empty;
        }
        let s = &self.slots[self.slot(counter)];
        match (s.kind, s.candidate) {
            (_, Some(_)) => TypeEntry::Contested,
            (Some(k), None) => TypeEntry::Known(k),
            (None, None) => TypeEntry::Empty,
        }
    }

    /// Vrai si chaque résidu a un type connu, sans contestation.
    pub fn is_complete(&self) -> bool {
        self.period > 0
            && self.slots[..self.period]
                .iter()
                .all(|s| s.kind.is_some() && s.candidate.is_none())
    }

    /// Types connus (entrées non contestées), dans l'ordre des résidus.
    pub fn known_kinds(&self) -> Vec<Ff1Type> {
        let mut v: Vec<Ff1Type> = Vec::with_capacity(MAX_TYPES);
        for s in &self.slots[..self.period] {
            if let (Some(k), None) = (s.kind, s.candidate) {
                if !v.contains(&k) {
                    v.push(k);
                }
            }
        }
        v
    }

    /// Instantané des entrées (une par résidu, `p` entrées).
    pub fn entries(&self) -> Vec<TypeEntry> {
        (0..self.period as u32).map(|r| self.lookup(r)).collect()
    }
}

/// Types décodés par le récepteur (`fast-decode --types`, révision FF1-H § 4.6) ; les
/// observations des autres types sont écartées avant démodulation et comptées.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TypeFilter {
    /// Tous les types (défaut).
    #[default]
    All,
    /// Tous sauf le plus dense (plus grand nombre de symboles de données par état, donc plus
    /// grand NET D5 plein temps ; égalité : plus petite cellule). Une session à un seul type
    /// n'en exclut aucun.
    ExcludeDensest,
    /// Le seul type le plus robuste (plus grande cellule, puis plus petit rendement, puis
    /// premier lu) : diagnostic.
    Robust,
    /// Les types de la liste (de 1 à [`MAX_TYPES`]).
    Only([Option<Ff1Type>; MAX_TYPES]),
}

impl TypeFilter {
    /// Filtre limité aux types `kinds` (de 1 à [`MAX_TYPES`]) ; `None` sinon.
    pub fn only(kinds: &[Ff1Type]) -> Option<TypeFilter> {
        if kinds.is_empty() || kinds.len() > MAX_TYPES {
            return None;
        }
        let mut a = [None; MAX_TYPES];
        for (x, k) in a.iter_mut().zip(kinds) {
            *x = Some(*k);
        }
        Some(TypeFilter::Only(a))
    }

    /// Le type `kind` est-il décodé ? `known` : types connus de la session (le seul type de la
    /// session à un type) ; `complete` : table entièrement connue ; `screen` : `(L, H, M)` ;
    /// `set` : jeu de codes. `None` : pas encore décidable (table incomplète pour
    /// [`Self::ExcludeDensest`] et [`Self::Robust`]) ; l'observation est alors écartée.
    pub fn admits(
        &self,
        kind: Ff1Type,
        known: &[Ff1Type],
        complete: bool,
        screen: (u16, u16, u8),
        set: Ff1CodeSet,
    ) -> Option<bool> {
        match self {
            TypeFilter::All => Some(true),
            TypeFilter::Only(list) => Some(list.contains(&Some(kind))),
            TypeFilter::Robust => {
                if !complete || known.is_empty() {
                    return None;
                }
                Some(known[most_robust_of(known, set)] == kind)
            }
            TypeFilter::ExcludeDensest => {
                if !complete || known.is_empty() {
                    return None;
                }
                if known.len() < 2 {
                    return Some(true);
                }
                Some(densest_of(known, screen, set) != Some(kind))
            }
        }
    }
}

/// Type le plus dense de `kinds` sur l'écran `screen` (plus grand nombre de symboles de
/// données par état ; égalité : plus petite cellule, puis premier) ; `None` si aucun format
/// n'est valide.
pub fn densest_of(kinds: &[Ff1Type], screen: (u16, u16, u8), set: Ff1CodeSet) -> Option<Ff1Type> {
    let (w, h, m) = screen;
    let mut best: Option<(usize, Ff1Type)> = None;
    for &k in kinds {
        let Ok(c) = k.format(w, h, m).capacity_in(set) else {
            continue;
        };
        let s = c.data_symbols;
        if best.is_none_or(|(bs, bk)| s > bs || (s == bs && k.cell_px < bk.cell_px)) {
            best = Some((s, k));
        }
    }
    best.map(|(_, k)| k)
}

/// Échecs consécutifs (états observés sans aucun bloc décodé) avant le premier saut.
pub const SKIP_AFTER_FAILURES: u32 = 8;
/// Fenêtre de saut au niveau 0 (états du type) ; niveau `j` : `8 · 2^j`.
pub const SKIP_BASE_STATES: u32 = 8;
/// Niveau maximal `j` (64 états).
pub const SKIP_MAX_LEVEL: u32 = 3;
/// Durée maximale d'un saut (ns) : 2 s.
pub const SKIP_MAX_NS: i64 = 2_000_000_000;
/// Garde : un type qui a décodé un bloc depuis moins de 30 s n'est jamais sauté (ns).
pub const SKIP_GUARD_NS: i64 = 30_000_000_000;

#[derive(Clone, Copy, Debug, Default)]
struct SkipEntry {
    kind: Option<Ff1Type>,
    failures: u32,
    level: u32,
    /// Saut en cours : états restant à sauter, début (ns).
    window: Option<(u32, i64)>,
    /// Fenêtre écoulée : l'état suivant est réessayé, le résultat attendu fixe la suite.
    probing: bool,
    last_success: Option<i64>,
    skipped: u64,
}

/// Politique de saut sans retour (révision FF1-H § 4.5) : un type dont les
/// [`SKIP_AFTER_FAILURES`] derniers états observés n'ont décodé aucun bloc n'est plus démodulé
/// pendant au plus `min(8 · 2^j états du type ; 2 s)` (j = 0 à 3), puis réessayé sur un état ;
/// un échec du réessai double la fenêtre (j + 1, au plus 3), un succès remet j à 0. Jamais
/// sautés : le type le plus robuste (décidé par l'appelant) et tout type qui a décodé au moins
/// un bloc depuis moins de 30 s. Rien n'est renvoyé à l'émetteur.
///
/// Temps : horodatage capteur (ns) fourni par l'appelant ; un temps qui recule clôt le saut en
/// cours (aucun saut ne dure plus de 2 s, même devant des horodatages hostiles).
#[derive(Clone, Debug, Default)]
pub struct SkipPolicy {
    session: Option<SessionKey>,
    entries: [SkipEntry; MAX_TYPES],
    now: Option<i64>,
}

impl SkipPolicy {
    /// Politique neuve (aucune session).
    pub fn new() -> SkipPolicy {
        SkipPolicy::default()
    }

    /// Nouvelle session (ou nouvelle époque) : tout repart de zéro.
    pub fn reset(&mut self, session: Option<SessionKey>) {
        *self = SkipPolicy {
            session,
            ..SkipPolicy::default()
        };
    }

    fn entry(&mut self, kind: Ff1Type) -> Option<&mut SkipEntry> {
        let i = match self.entries.iter().position(|e| e.kind == Some(kind)) {
            Some(i) => i,
            None => {
                let i = self.entries.iter().position(|e| e.kind.is_none())?;
                self.entries[i].kind = Some(kind);
                i
            }
        };
        Some(&mut self.entries[i])
    }

    /// États sautés du type `kind` depuis la dernière remise à zéro.
    pub fn skipped(&self, kind: Ff1Type) -> u64 {
        self.entries
            .iter()
            .find(|e| e.kind == Some(kind))
            .map_or(0, |e| e.skipped)
    }

    /// Niveau `j` courant du type `kind`.
    pub fn level(&self, kind: Ff1Type) -> u32 {
        self.entries
            .iter()
            .find(|e| e.kind == Some(kind))
            .map_or(0, |e| e.level)
    }

    /// Décide pour un NOUVEL état du type `kind` vu au temps `now` (ns) : `true` = sauté (ni
    /// démodulation, ni LDPC). `robust` : type le plus robuste de la session (jamais sauté).
    pub fn decide(&mut self, kind: Ff1Type, robust: bool, now: i64) -> bool {
        self.now = Some(now);
        if robust {
            return false;
        }
        let Some(e) = self.entry(kind) else {
            return false;
        };
        if e.last_success
            .is_some_and(|t| now >= t && now.saturating_sub(t) <= SKIP_GUARD_NS)
        {
            return false;
        }
        let Some((left, start)) = e.window else {
            return false;
        };
        if left > 0 && now >= start && now.saturating_sub(start) < SKIP_MAX_NS {
            e.window = Some((left - 1, start));
            e.skipped += 1;
            return true;
        }
        // Fenêtre écoulée (états ou durée) : cet état est réessayé.
        e.window = None;
        e.probing = true;
        false
    }

    /// Résultat d'un état décodé de la session `session` (bandeau porté par l'état) : au moins
    /// un bloc décodé ou aucun. Un état d'une autre session est ignoré.
    pub fn report(&mut self, session: &Ff1Header, success: bool) {
        if self.session != Some(session.session_key()) {
            return;
        }
        let now = self.now;
        let Some(e) = self.entry(session.kind()) else {
            return;
        };
        if success {
            e.failures = 0;
            e.level = 0;
            e.window = None;
            e.probing = false;
            e.last_success = now;
            return;
        }
        e.failures = e.failures.saturating_add(1);
        let open = if e.probing {
            e.probing = false;
            e.level = (e.level + 1).min(SKIP_MAX_LEVEL);
            true
        } else {
            e.window.is_none() && e.failures >= SKIP_AFTER_FAILURES
        };
        if open {
            if let Some(t) = now {
                e.window = Some((SKIP_BASE_STATES << e.level, t));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ff1::FLAG_MIXED;

    fn t(cell_px: u8, code: u8) -> Ff1Type {
        Ff1Type { cell_px, code }
    }

    /// Table `T` (révision FF1-H § 4.2) : remplissage, contestation jusqu'à deux lectures
    /// concordantes consécutives, septième type refusé, remise à zéro.
    #[test]
    fn type_table_fills_contests_and_refuses_a_seventh_type() {
        let mut tb = TypeTable::new();
        assert_eq!(tb.observe(3, t(2, 3)), TypeReading::Inactive);
        assert_eq!(tb.lookup(3), TypeEntry::Empty);
        tb.reset(Some(16));
        assert!(tb.is_active() && !tb.is_complete());
        // Remplissage : G-A `c2:3x10,c2:0x6` (résidus 0, 2, 5, 8, 10, 13 → c2:0).
        let ga = |r: u32| {
            if [0, 2, 5, 8, 10, 13].contains(&(r % 16)) {
                t(2, 0)
            } else {
                t(2, 3)
            }
        };
        let base = u32::MAX - 7; // rebouclage du compteur pendant la période
        for k in 0..16u32 {
            let c = base.wrapping_add(k);
            assert_eq!(tb.observe(c, ga(c)), TypeReading::Filled);
            assert_eq!(tb.observe(c, ga(c)), TypeReading::Agreed);
        }
        assert!(tb.is_complete());
        assert_eq!(tb.known_kinds().len(), 2);
        for c in [0u32, 7, 16 * 1000 + 5, u32::MAX] {
            assert_eq!(tb.lookup(c), TypeEntry::Known(ga(c)), "{c}");
        }
        // Lecture contraire : contestée, puis une lecture conforme ne suffit pas, deux
        // lectures concordantes consécutives fixent l'entrée.
        assert_eq!(tb.observe(16 + 1, t(4, 3)), TypeReading::Contested);
        assert_eq!(tb.lookup(1), TypeEntry::Contested);
        assert!(!tb.is_complete());
        assert_eq!(tb.observe(1, t(2, 3)), TypeReading::Contested);
        assert_eq!(tb.lookup(1), TypeEntry::Contested);
        assert_eq!(tb.observe(33, t(2, 3)), TypeReading::Settled);
        assert_eq!(tb.lookup(1), TypeEntry::Known(t(2, 3)));
        // Changement confirmé : deux lectures concordantes d'un autre type.
        assert_eq!(tb.observe(1, t(4, 3)), TypeReading::Contested);
        assert_eq!(tb.observe(1, t(4, 3)), TypeReading::Settled);
        assert_eq!(tb.lookup(1), TypeEntry::Known(t(4, 3)));
        assert_eq!(tb.conflicts(), 3);
        // Six types au plus : c2:0, c2:3, c4:3 présents ; trois de plus, puis le septième.
        for (r, k) in [(3u32, t(6, 0)), (4, t(8, 0)), (6, t(12, 0))] {
            assert_eq!(tb.observe(r, k), TypeReading::Contested);
        }
        assert_eq!(tb.observe(7, t(3, 1)), TypeReading::TooMany);
        assert_eq!(tb.refused(), 1);
        assert_eq!(tb.lookup(7), TypeEntry::Known(t(2, 3)), "entrée intacte");
        // Remise à zéro (nouvelle époque) : table vide, période relue.
        tb.reset(Some(64));
        assert_eq!(tb.period(), 64);
        assert!(tb.entries().iter().all(|e| *e == TypeEntry::Empty));
        assert_eq!(tb.observe(7, t(3, 1)), TypeReading::Filled);
        assert_eq!(tb.lookup(7 + 64), TypeEntry::Known(t(3, 1)));
        // Périodes hostiles : table inactive.
        for p in [None, Some(0), Some(8), Some(128), Some(u32::MAX)] {
            tb.reset(p);
            assert!(!tb.is_active());
            assert_eq!(tb.observe(1, t(2, 0)), TypeReading::Inactive);
        }
    }

    /// Non-régression (relecture A5) : des bandeaux forgés qui font tourner les types dans UN
    /// résidu (deux lectures contraires par image, jamais deux concordantes) ne gardaient que
    /// deux types présents dans la table et n'étaient jamais refusés ; le refus porte désormais
    /// sur les types distincts lus depuis la remise à zéro.
    #[test]
    fn seventh_type_is_refused_per_epoch_even_when_rotated_in_one_residue() {
        let mut tb = TypeTable::new();
        tb.reset(Some(16));
        assert_eq!(tb.observe(7, t(3, 3)), TypeReading::Filled);
        let forged = [
            (t(3, 0), t(3, 1)),
            (t(4, 0), t(4, 1)),
            (t(6, 0), t(6, 1)),
            (t(8, 0), t(8, 1)),
            (t(12, 0), t(3, 2)),
        ];
        let mut refused = 0;
        for (a, b) in forged {
            for k in [a, b] {
                if tb.observe(7, k) == TypeReading::TooMany {
                    refused += 1;
                }
            }
        }
        // Lus dans l'ordre : c3:3, c3:0, c3:1, c4:0, c4:1, c6:0 (six) ; c6:1, c8:0, c8:1,
        // c12:0, c3:2 refusés.
        assert_eq!(refused, 5);
        assert_eq!(tb.refused(), 5);
        assert_eq!(tb.seen_kinds().len(), MAX_TYPES);
        assert!(tb
            .seen_kinds()
            .iter()
            .all(|k| [3, 4, 6].contains(&k.cell_px)));
        // Un type déjà lu reste admis (il peut conclure la contestation).
        assert_ne!(tb.observe(7, t(4, 1)), TypeReading::TooMany);
        // Nouvelle époque : six types neufs admis.
        tb.reset(Some(16));
        assert!(tb.seen_kinds().is_empty());
        assert_eq!(tb.observe(7, t(8, 0)), TypeReading::Filled);
        assert_eq!(tb.observe(8, t(12, 0)), TypeReading::Filled);
    }

    /// Filtre `--types` : liste, type robuste, plus dense exclu ; indécidable tant que la table
    /// est incomplète.
    #[test]
    fn type_filter_rules() {
        let screen = (3200, 2000, 20);
        let set = Ff1CodeSet::Decided;
        // G-C : c2:3, c2:2, c4:3, c8:0 ; le plus dense est c2:3 (353 symboles), le plus robuste c8:0.
        let gc = [t(2, 3), t(2, 2), t(4, 3), t(8, 0)];
        assert_eq!(densest_of(&gc, screen, set), Some(t(2, 3)));
        let ex = TypeFilter::ExcludeDensest;
        assert_eq!(ex.admits(t(2, 3), &gc, true, screen, set), Some(false));
        for k in &gc[1..] {
            assert_eq!(ex.admits(*k, &gc, true, screen, set), Some(true));
        }
        assert_eq!(ex.admits(t(2, 2), &gc, false, screen, set), None);
        assert_eq!(ex.admits(t(2, 3), &gc[..1], true, screen, set), Some(true));
        let rb = TypeFilter::Robust;
        assert_eq!(rb.admits(t(8, 0), &gc, true, screen, set), Some(true));
        assert_eq!(rb.admits(t(4, 3), &gc, true, screen, set), Some(false));
        assert_eq!(rb.admits(t(8, 0), &gc, false, screen, set), None);
        let only = TypeFilter::only(&[t(8, 0), t(4, 3)]).unwrap();
        assert_eq!(only.admits(t(4, 3), &[], false, screen, set), Some(true));
        assert_eq!(only.admits(t(2, 3), &[], false, screen, set), Some(false));
        assert!(TypeFilter::only(&[]).is_none());
        assert!(TypeFilter::only(&[t(2, 0); 7]).is_none());
        assert_eq!(
            TypeFilter::All.admits(t(2, 0), &[], false, screen, set),
            Some(true)
        );
        // G-A : c2:3 (353 symboles) est le plus dense ; c2:0 (173) l'emporte sur c3:0 (77).
        assert_eq!(densest_of(&[t(2, 0), t(2, 3)], screen, set), Some(t(2, 3)));
        assert_eq!(densest_of(&[t(3, 0), t(2, 0)], screen, set), Some(t(2, 0)));
    }

    fn header(kind: Ff1Type) -> Ff1Header {
        Ff1Header {
            format: kind.format(3200, 2000, 20),
            flags: FLAG_MIXED,
            counter: 0,
            tag: *b"SAUT-TST",
        }
    }

    /// Politique de saut (révision FF1-H § 4.5, § 7) : 8 échecs, puis fenêtres de 8, 16, 32 et
    /// 64 états (64 au plus), réessai entre deux ; un succès remet tout à zéro ; le type robuste
    /// n'est jamais sauté ; aucun saut ne dépasse 2 s ; garde de 30 s.
    #[test]
    fn skip_policy_doubles_and_resets() {
        let dense = t(2, 3);
        let h = header(dense);
        let mut p = SkipPolicy::new();
        p.reset(Some(h.session_key()));
        let dt = 50_000_000i64; // 20 états/s
        let mut now = 0i64;
        let mut tick = |p: &mut SkipPolicy| {
            now += dt;
            p.decide(dense, false, now)
        };
        // Huit échecs : aucun saut avant.
        for _ in 0..SKIP_AFTER_FAILURES {
            assert!(!tick(&mut p));
            p.report(&h, false);
        }
        // Fenêtres successives : 8, 16, 32, 64, puis 64 (niveau 3 au plus) ; à 20 états/s,
        // 64 états durent 3,2 s > 2 s : la durée borne la fenêtre (40 états).
        for (want, level) in [(8u32, 0u32), (16, 1), (32, 2), (39, 3), (39, 3)] {
            let mut skipped = 0;
            while tick(&mut p) {
                skipped += 1;
            }
            assert_eq!(skipped, want, "niveau {level}");
            assert_eq!(p.level(dense), level);
            // L'état non sauté est le réessai : il échoue.
            p.report(&h, false);
        }
        // Sans contrainte de durée, la fenêtre de niveau 3 compte 64 états.
        let mut q = SkipPolicy::new();
        q.reset(Some(h.session_key()));
        for _ in 0..SKIP_AFTER_FAILURES {
            q.decide(dense, false, 0);
            q.report(&h, false);
        }
        for want in [8u32, 16, 32, 64, 64] {
            let mut n = 0;
            while q.decide(dense, false, 1) {
                n += 1;
            }
            assert_eq!(n, want);
            q.report(&h, false);
        }
        // Un réessai réussi remet j à 0 et clôt les sauts.
        let mut n = 0;
        while q.decide(dense, false, 2) {
            n += 1;
        }
        assert_eq!(n, 64);
        q.report(&h, true);
        assert_eq!(q.level(dense), 0);
        assert!(!q.decide(dense, false, 2));
        // Garde de 30 s : jamais sauté juste après un succès, même après 8 échecs.
        for _ in 0..SKIP_AFTER_FAILURES {
            q.report(&h, false);
        }
        assert!(!q.decide(dense, false, 3));
        assert!(!q.decide(dense, false, 2 + SKIP_GUARD_NS));
        // Au-delà des 30 s : la fenêtre ouverte pendant la garde a plus de 2 s, l'état est
        // réessayé ; son échec ouvre la fenêtre suivante, qui s'applique.
        assert!(!q.decide(dense, false, 3 + SKIP_GUARD_NS));
        q.report(&h, false);
        assert_eq!(q.level(dense), 1);
        assert!(q.decide(dense, false, 4 + SKIP_GUARD_NS));
        // Type robuste : jamais sauté.
        let robust = t(8, 0);
        let hr = header(robust);
        for _ in 0..100 {
            assert!(!q.decide(robust, true, 4 + SKIP_GUARD_NS));
            q.report(&hr, false);
        }
        assert_eq!(q.skipped(robust), 0);
        // Temps qui recule : la fenêtre se clôt (réessai), aucun saut sans fin.
        let mut r = SkipPolicy::new();
        r.reset(Some(h.session_key()));
        for _ in 0..SKIP_AFTER_FAILURES {
            r.decide(dense, false, 1_000);
            r.report(&h, false);
        }
        assert!(r.decide(dense, false, 1_000));
        assert!(!r.decide(dense, false, i64::MIN));
        // Autre session : ignorée.
        let other = Ff1Header {
            tag: *b"AUTRE!!!",
            ..h
        };
        let mut s = SkipPolicy::new();
        s.reset(Some(h.session_key()));
        for _ in 0..100 {
            s.decide(dense, false, 0);
            s.report(&other, false);
        }
        assert!(!s.decide(dense, false, 0));
    }
}
