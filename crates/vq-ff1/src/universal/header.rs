//! En-tête commun à l'écran (spécification § 16.3 ; ADR 0023 § 5), à la place du bandeau FF1 : même
//! position, mêmes 256 carrés, même codage ([`crate::header::message_bits`]).
//!
//! | Octets | Champ |
//! |---|---|
//! | [0] | version de l'en-tête ([`HEADER_VERSION`]) |
//! | [1] | identifiant du profil ([`PROFILE`]) |
//! | [2] | révision (4 bits forts) ; drapeaux : bits 3 et 2 critiques, bits 1 et 0 ignorables |
//! | [3..7] | `((L − 1) << 19) \| ((H − 1) << 6) \| (M − 1)`, gros-boutiste |
//! | [7] | bit 7 : état du type universel ; bits 0 à 6 : numéro de type |
//! | [8..12] | compteur |
//! | [12..20] | étiquette |
//!
//! Ordre des contrôles ([`UpHeader::from_message`]) : version, profil, révision, drapeaux critiques,
//! type, bit « type universel », dimensions. Un drapeau critique inconnu peut changer le sens de tout ce
//! qui le suit : rien n'est lu au-delà du premier refus, et rien n'est alloué.

use std::fmt;

use super::kinds::UpType;
use super::{HEADER_VERSION, PROFILE, REVISION};
use crate::geometry::{Ff1Format, FormatError};
use crate::header::{decode_message, message_bits, HEADER_BITS, HEADER_MSG};

/// Drapeaux critiques (octet 2) : inconnus, ils font ignorer l'état. Aucun n'est défini en révision 1.
pub const CRITICAL_FLAGS: u8 = 0b1100;
/// Drapeaux ignorables (octet 2) : inconnus, ils sont sans effet. Aucun n'est défini en révision 1.
pub const IGNORABLE_FLAGS: u8 = 0b0011;
/// Bit « type universel » de l'octet 7.
const UNIVERSAL_BIT: u8 = 0x80;

/// En-tête d'un état. Les champs sont privés : un en-tête existant a des réglages admis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpHeader {
    width: u16,
    height: u16,
    module: u8,
    kind: UpType,
    revision: u8,
    flags: u8,
    counter: u32,
    tag: [u8; 8],
}

/// Clé de session (§ 16.5) : le type n'en fait pas partie, il change d'un état à l'autre. Les drapeaux
/// ignorables non plus : un drapeau inconnu et ignorable est sans effet (ADR 0014, § 3.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct UpSessionKey {
    /// Largeur `L`.
    pub width: u16,
    /// Hauteur `H`.
    pub height: u16,
    /// Module `M`.
    pub module: u8,
    /// Identifiant du profil.
    pub profile: u8,
    /// Révision annoncée.
    pub revision: u8,
    /// Drapeaux critiques.
    pub critical_flags: u8,
    /// Étiquette.
    pub tag: [u8; 8],
}

/// En-tête refusé : l'état est ignoré, les autres états de la session continuent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpHeaderError {
    /// RS ou CRC en échec.
    Unreadable,
    /// Version d'en-tête non lue (dont `0xF1`, FF1, et `0x03`, non attribuée).
    Version(u8),
    /// Profil non lu.
    Profile(u8),
    /// Révision interdite (0 ou 15).
    Revision(u8),
    /// Drapeau critique inconnu.
    CriticalFlags(u8),
    /// Type inconnu ; `universal` : bit 7 de l'octet 7.
    Type {
        /// Numéro annoncé.
        number: u8,
        /// Bit « type universel » annoncé.
        universal: bool,
    },
    /// Le bit « type universel » contredit la table des types.
    UniversalBit(UpType),
    /// Dimensions, module ou cellule refusés (OP-1).
    Format(FormatError),
}

impl fmt::Display for UpHeaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UpHeaderError::Unreadable => write!(f, "en-tête illisible (RS ou CRC)"),
            UpHeaderError::Version(v) => write!(f, "version d'en-tête non lue : {v:#04x}"),
            UpHeaderError::Profile(p) => write!(f, "profil non lu : {p:#04x}"),
            UpHeaderError::Revision(r) => write!(f, "révision interdite : {r}"),
            UpHeaderError::CriticalFlags(x) => write!(f, "drapeau critique inconnu : {x:#x}"),
            UpHeaderError::Type { number, universal } => {
                let role = if *universal { "universel" } else { "rapide" };
                write!(f, "type {role} inconnu : {number:#04x}")
            }
            UpHeaderError::UniversalBit(t) => {
                write!(f, "bit « type universel » faux pour le type {t}")
            }
            UpHeaderError::Format(e) => write!(f, "réglages refusés : {e}"),
        }
    }
}

impl std::error::Error for UpHeaderError {}

impl UpHeader {
    /// En-tête de l'état `counter`, de type `kind`, sur la trame `width × height` au module `module` :
    /// révision [`REVISION`], drapeaux à 0 (UP-2). Refusé si OP-1 n'est pas tenue.
    pub fn new(
        (width, height, module): (u16, u16, u8),
        kind: UpType,
        counter: u32,
        tag: [u8; 8],
    ) -> Result<UpHeader, UpHeaderError> {
        let h = UpHeader {
            width,
            height,
            module,
            kind,
            revision: REVISION,
            flags: 0,
            counter,
            tag,
        };
        h.format().validate().map_err(UpHeaderError::Format)?;
        Ok(h)
    }

    /// Réglages géométriques de l'état.
    pub fn format(&self) -> Ff1Format {
        self.kind
            .kind()
            .format(self.width, self.height, self.module)
    }

    /// Type de l'état.
    pub fn kind(&self) -> UpType {
        self.kind
    }

    /// Révision annoncée (1 à 14) ; plus haute que [`REVISION`], l'état se lit quand même (UP-4).
    pub fn revision(&self) -> u8 {
        self.revision
    }

    /// Drapeaux annoncés (4 bits) : au plus des drapeaux ignorables.
    pub fn flags(&self) -> u8 {
        self.flags
    }

    /// Compteur de l'état.
    pub fn counter(&self) -> u32 {
        self.counter
    }

    /// Étiquette du manifeste.
    pub fn tag(&self) -> [u8; 8] {
        self.tag
    }

    /// Clé de session.
    pub fn session_key(&self) -> UpSessionKey {
        UpSessionKey {
            width: self.width,
            height: self.height,
            module: self.module,
            profile: PROFILE,
            revision: self.revision,
            critical_flags: self.flags & CRITICAL_FLAGS,
            tag: self.tag,
        }
    }

    /// Message de 20 octets.
    pub fn to_message(&self) -> [u8; HEADER_MSG] {
        // Dimensions validées : 1 ≤ L, H ≤ 8192 (13 bits après −1) et 6 ≤ M ≤ 64 (6 bits).
        let geo = (u32::from(self.width - 1) << 19)
            | (u32::from(self.height - 1) << 6)
            | u32::from(self.module - 1);
        let mut m = [0u8; HEADER_MSG];
        m[0] = HEADER_VERSION;
        m[1] = PROFILE;
        m[2] = (self.revision << 4) | self.flags;
        m[3..7].copy_from_slice(&geo.to_be_bytes());
        m[7] = self.kind.number() | (u8::from(self.kind.is_universal()) << 7);
        m[8..12].copy_from_slice(&self.counter.to_be_bytes());
        m[12..].copy_from_slice(&self.tag);
        m
    }

    /// 256 bits de l'en-tête (MSB d'abord).
    pub fn bits(&self) -> [bool; HEADER_BITS] {
        message_bits(&self.to_message())
    }

    /// Lecture d'un message déjà vérifié par RS et CRC (ordre des contrôles : en-tête du module).
    pub fn from_message(m: &[u8; HEADER_MSG]) -> Result<UpHeader, UpHeaderError> {
        if m[0] != HEADER_VERSION {
            return Err(UpHeaderError::Version(m[0]));
        }
        if m[1] != PROFILE {
            return Err(UpHeaderError::Profile(m[1]));
        }
        let (revision, flags) = (m[2] >> 4, m[2] & 0x0F);
        if matches!(revision, 0 | 15) {
            return Err(UpHeaderError::Revision(revision));
        }
        if flags & CRITICAL_FLAGS != 0 {
            return Err(UpHeaderError::CriticalFlags(flags & CRITICAL_FLAGS));
        }
        let (number, universal) = (m[7] & !UNIVERSAL_BIT, m[7] & UNIVERSAL_BIT != 0);
        let kind = UpType::from_number(number).ok_or(UpHeaderError::Type { number, universal })?;
        if kind.is_universal() != universal {
            return Err(UpHeaderError::UniversalBit(kind));
        }
        let geo = u32::from_be_bytes([m[3], m[4], m[5], m[6]]);
        let mut tag = [0u8; 8];
        tag.copy_from_slice(&m[12..]);
        let h = UpHeader {
            width: (geo >> 19) as u16 + 1,
            height: ((geo >> 6) & 0x1FFF) as u16 + 1,
            module: (geo & 0x3F) as u8 + 1,
            kind,
            revision,
            flags,
            counter: u32::from_be_bytes([m[8], m[9], m[10], m[11]]),
            tag,
        };
        h.format().validate().map_err(UpHeaderError::Format)?;
        Ok(h)
    }

    /// Décode 256 décisions (RS, CRC, puis [`Self::from_message`]).
    pub fn decode_bits(bits: &[bool]) -> Result<UpHeader, UpHeaderError> {
        let m = decode_message(bits).ok_or(UpHeaderError::Unreadable)?;
        Self::from_message(&m)
    }
}
