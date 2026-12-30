//! DONNÉES de la règle d'émission du candidat (spécification § 16.5, UP-10 et programmes recommandés).
//!
//! Tout ce que les séances PU-1 et PU-1W peuvent changer est ici, et n'est écrit nulle part ailleurs dans
//! le moteur. Issues prévues d'avance (ADR 0023, § 7.4) :
//!
//! - grandes trames, `c6:0` admis : la ligne `C8_0` disparaît de [`CANDIDATE`]`.universal` ;
//! - trames moyennes, `c4:0` admis : `min_blocks` de la ligne `C6_0` passe de 2 à 3.
//!
//! Les numéros de type ne bougent pas pour autant : un récepteur accepte les trois types universels sur
//! toute trame (UP-8). Après une modification, [`RuleTable::check`] dit si UP-7 et UP-11 tiennent encore
//! (essais : `tests/universal_candidate.rs`).

use super::kinds::UpType;

/// États de la période du programme (`compteur mod 16`).
pub const PERIOD: usize = 16;

/// Symboles par seconde que le type universel doit porter au moins (UP-11), soit 10,89 Kio/s en NET D5
/// (CALCUL, ADR 0023 § 3). Provisoire comme la part (ADR 0015, OU-4).
pub const MIN_SYMBOLS_PER_S: f64 = 48.0;
/// États universels au moins par période (UP-11). Provisoire aussi.
pub const MIN_UNIVERSAL_STATES: usize = 4;

/// Ligne d'UP-10 : un type universel et le nombre de blocs par état qu'il exige.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UniversalRow {
    /// Type universel.
    pub kind: UpType,
    /// Blocs par état au moins.
    pub min_blocks: usize,
}

/// Type d'un résidu du compteur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// Type universel de la session.
    U,
    /// Premier type rapide.
    A,
    /// Deuxième.
    B,
    /// Troisième.
    C,
}

/// Programme recommandé à partir de `min_blocks` blocs du type universel. La part (`kU`) est le nombre
/// de [`Slot::U`] : elle n'est écrite qu'une fois.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShareRow {
    /// Blocs par état du type universel, au moins.
    pub min_blocks: usize,
    /// Type de chaque résidu, de 0 à 15.
    pub order: [Slot; PERIOD],
}

/// La règle, en données.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleTable {
    /// Types universels, dans l'ordre de préférence : le premier qui convient est pris.
    pub universal: &'static [UniversalRow],
    /// Types rapides A, B et C.
    pub fast: [UpType; 3],
    /// Le module est le petit côté divisé par ce nombre, par excès ou par défaut…
    pub module_divisor: u16,
    /// … entre cette borne…
    pub module_min: u8,
    /// … et celle-ci.
    pub module_max: u8,
    /// Programmes, du plus grand `min_blocks` au plus petit.
    pub shares: &'static [ShareRow],
}

use Slot::{A, B, C, U};

/// Règle du candidat (règle C de l'ADR 0023, § 2.2), PROVISOIRE jusqu'aux séances PU-1 et PU-1W.
pub const CANDIDATE: RuleTable = RuleTable {
    universal: &[
        UniversalRow {
            kind: UpType::C8_0,
            min_blocks: 3,
        },
        UniversalRow {
            kind: UpType::C6_0,
            min_blocks: 2,
        },
        UniversalRow {
            kind: UpType::C4_0,
            min_blocks: 2,
        },
    ],
    fast: [UpType::C2_3, UpType::C2_2, UpType::C4_3],
    module_divisor: 100,
    module_min: 6,
    module_max: 20,
    shares: &[
        ShareRow {
            min_blocks: 4,
            order: [U, U, B, C, C, A, U, B, A, C, A, U, B, A, C, A],
        },
        ShareRow {
            min_blocks: 3,
            order: [U, B, U, C, U, A, B, U, C, A, U, B, A, U, C, A],
        },
        ShareRow {
            min_blocks: 2,
            order: [U, U, B, U, C, U, U, A, U, B, U, C, U, A, U, A],
        },
    ],
};
