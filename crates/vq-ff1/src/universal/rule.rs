//! Lecture de la table [`super::table`] : trame → type universel, module et programme. Aucune valeur du
//! candidat n'est écrite ici.

use std::fmt;

use super::kinds::UpType;
use super::table::{RuleTable, ShareRow, Slot, MIN_SYMBOLS_PER_S, MIN_UNIVERSAL_STATES, PERIOD};
use crate::geometry::Capacity;

/// Réglages retenus pour une trame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    /// Module `M`.
    pub module: u8,
    /// Type universel de la session.
    pub universal: UpType,
    /// Tailles d'un état du type universel.
    pub capacity: Capacity,
    share: ShareRow,
    fast: [UpType; 3],
}

/// Table incohérente avec UP-7 ou UP-11.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleError {
    /// Liste vide, bornes de module inversées ou diviseur nul.
    Empty,
    /// Type rapide dans la liste des types universels, ou l'inverse.
    Role(UpType),
    /// Moins de [`MIN_UNIVERSAL_STATES`] états universels.
    Share(usize),
    /// Un reste modulo 4 porte trop d'états universels.
    Residue(usize),
    /// Programmes hors d'ordre, ou aucun pour le `min_blocks` d'un type universel.
    Order(usize),
}

impl fmt::Display for RuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuleError::Empty => write!(f, "table vide ou bornes de module incohérentes"),
            RuleError::Role(t) => write!(f, "type {t} dans la mauvaise liste"),
            RuleError::Share(k) => write!(f, "{k} états universels par période"),
            RuleError::Residue(r) => write!(f, "trop d'états universels au reste {r} modulo 4"),
            RuleError::Order(b) => write!(f, "programme absent ou hors d'ordre à {b} blocs"),
        }
    }
}

impl std::error::Error for RuleError {}

impl ShareRow {
    /// États du type universel par période (`kU`).
    pub fn universal_states(&self) -> usize {
        self.order.iter().filter(|&&s| s == Slot::U).count()
    }
}

impl Plan {
    /// États du type universel par période (`kU`).
    pub fn universal_states(&self) -> usize {
        self.share.universal_states()
    }

    /// Type de l'état de compteur `counter` (16 divise 2³² : la règle tient au rebouclage).
    pub fn kind_at(&self, counter: u32) -> UpType {
        match self.share.order[counter as usize % PERIOD] {
            Slot::U => self.universal,
            Slot::A => self.fast[0],
            Slot::B => self.fast[1],
            Slot::C => self.fast[2],
        }
    }

    /// Vrai si la part tient la borne d'UP-11 à `states_per_s` états par seconde, avec un manifeste dans
    /// chaque état.
    pub fn holds_floor(&self, states_per_s: f64) -> bool {
        let per_period = (self.universal_states() * self.capacity.data_symbols) as f64;
        per_period * states_per_s / PERIOD as f64 >= MIN_SYMBOLS_PER_S
    }
}

impl RuleTable {
    /// Modules essayés pour une trame : par excès, puis par défaut.
    fn modules(&self, width: u16, height: u16) -> [u8; 2] {
        let e = width.min(height);
        [e.div_ceil(self.module_divisor), e / self.module_divisor].map(|m| {
            // Borné par `module_max` : tient dans un octet.
            m.clamp(u16::from(self.module_min), u16::from(self.module_max)) as u8
        })
    }

    /// Réglages de la trame `width × height` (UP-10) ; `None` : trame hors du profil.
    pub fn plan(&self, width: u16, height: u16) -> Option<Plan> {
        let capacity =
            |kind: UpType, module| kind.kind().format(width, height, module).capacity().ok();
        self.universal.iter().find_map(|row| {
            self.modules(width, height)
                .into_iter()
                .filter_map(|module| {
                    let cap = capacity(row.kind, module).filter(|c| c.blocks >= row.min_blocks)?;
                    if self.fast.iter().any(|&t| capacity(t, module).is_none()) {
                        return None;
                    }
                    let share = self.shares.iter().find(|s| cap.blocks >= s.min_blocks)?;
                    Some(Plan {
                        module,
                        universal: row.kind,
                        capacity: cap,
                        share: *share,
                        fast: self.fast,
                    })
                })
                // À égalité, `min_by_key` garde le premier : le module par excès.
                .min_by_key(Plan::universal_states)
        })
    }

    /// Contrôle de cohérence de la table (UP-7, et UP-11 hors débit), à jouer après toute modification.
    pub fn check(&self) -> Result<(), RuleError> {
        if self.universal.is_empty()
            || self.shares.is_empty()
            || self.module_divisor == 0
            || self.module_min > self.module_max
        {
            return Err(RuleError::Empty);
        }
        for row in self.universal {
            if !row.kind.is_universal() {
                return Err(RuleError::Role(row.kind));
            }
            if !self.shares.iter().any(|s| s.min_blocks <= row.min_blocks) {
                return Err(RuleError::Order(row.min_blocks));
            }
        }
        if let Some(&t) = self.fast.iter().find(|t| t.is_universal()) {
            return Err(RuleError::Role(t));
        }
        for w in self.shares.windows(2) {
            if w[0].min_blocks <= w[1].min_blocks {
                return Err(RuleError::Order(w[1].min_blocks));
            }
        }
        for s in self.shares {
            let k = s.universal_states();
            if k < MIN_UNIVERSAL_STATES {
                return Err(RuleError::Share(k));
            }
            for r in 0..4 {
                let n = (r..PERIOD).step_by(4).filter(|&i| s.order[i] == Slot::U);
                if n.count() > k.div_ceil(4) {
                    return Err(RuleError::Residue(r));
                }
            }
        }
        Ok(())
    }
}
