//! Numéros de type du candidat (spécification § 16.4). Registre propre au profil : un numéro n'est pas
//! l'octet [7] de FF1.

use std::fmt;

use crate::program::Ff1Type;

/// Type d'un état : numéro, cellule et code, et son rôle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct UpType {
    number: u8,
    kind: Ff1Type,
    universal: bool,
}

const fn def(number: u8, cell_px: u8, code: u8, universal: bool) -> UpType {
    UpType {
        number,
        kind: Ff1Type { cell_px, code },
        universal,
    }
}

impl UpType {
    /// `c2:3`, rapide.
    pub const C2_3: UpType = def(0x01, 2, 3, false);
    /// `c2:2`, rapide.
    pub const C2_2: UpType = def(0x02, 2, 2, false);
    /// `c4:3`, rapide.
    pub const C4_3: UpType = def(0x03, 4, 3, false);
    /// `c6:0`, universel.
    pub const C6_0: UpType = def(0x10, 6, 0, true);
    /// `c4:0`, universel.
    pub const C4_0: UpType = def(0x11, 4, 0, true);
    /// `c8:0`, universel.
    pub const C8_0: UpType = def(0x12, 8, 0, true);

    /// Tous les types connus. `0x13` (cellule de 12 px) est réservé, donc inconnu.
    pub const ALL: [UpType; 6] = [
        UpType::C2_3,
        UpType::C2_2,
        UpType::C4_3,
        UpType::C6_0,
        UpType::C4_0,
        UpType::C8_0,
    ];

    /// Type de numéro `number` (7 bits) ; `None` s'il n'est pas connu.
    pub fn from_number(number: u8) -> Option<UpType> {
        UpType::ALL.into_iter().find(|t| t.number == number)
    }

    /// Numéro (bits 0 à 6 de l'octet 7).
    pub const fn number(self) -> u8 {
        self.number
    }

    /// Cellule et code.
    pub const fn kind(self) -> Ff1Type {
        self.kind
    }

    /// Vrai pour un type universel (bit 7 de l'octet 7).
    pub const fn is_universal(self) -> bool {
        self.universal
    }
}

impl fmt::Display for UpType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.kind.fmt(f)
    }
}
