//! Bandeau d'en-tête FF1 (ADR 0012 D1) : message de 20 octets gros-boutistes, CRC32C, RS(32, 24)
//! (codage de lab-frame v2, [`crate::header::message_bits`]), 256 bits MSB d'abord dans 64 × 4
//! cellules de M × M, bit 1 = blanc ; répété en haut (`[10M, 74M) × [2M, 6M)`) et en bas
//! (`[10M, 74M) × [H − 6M, H − 2M)`).
//!
//! | Octets | Contenu |
//! |---|---|
//! | [0] | version 0xF1 |
//! | [1] | drapeaux : bit 0 = mode mire ; bit 1 = session à types mêlés ; bits 2-3 = période `v` (`p = 16 · 2^v`) ; bits 4 à 7 écrits à 0 et REFUSÉS à la lecture (révision FF1-H § 2 ; [`super::flags_valid`]) |
//! | [2..4], [4..6] | L, H (u16) |
//! | [6] | M |
//! | [7] | cellule `c` (4 bits forts) ‖ identifiant de code (4 bits faibles) : le type de L'ÉTAT |
//! | [8..12] | compteur d'état u32, valeur initiale tirée au hasard à chaque démarrage de l'émetteur |
//! | [12..20] | étiquette `ManifestV1::tag` (0 en mode mire, exigé) |
//!
//! Identité de session ([`Ff1Header::session_key`]) : en session à un type (bit 1 à 0), format,
//! drapeaux et étiquette, comme [`Ff1Header::same_session`] ; en session mêlée (bit 1 à 1),
//! `(L, H, M, drapeaux, étiquette)`, sans la cellule ni le code, qui changent d'un état à l'autre.

use std::fmt;

use super::geometry::{Ff1CodeSet, Ff1Format, FormatError};
use super::program::Ff1Type;
use super::{flags_period, flags_valid, FLAG_MIRE, FLAG_MIXED, VERSION};
use crate::header::{decode_message, message_bits, HEADER_BITS, HEADER_MSG};

/// Contenu d'un bandeau FF1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ff1Header {
    /// Réglages géométriques et code.
    pub format: Ff1Format,
    /// Drapeaux ([`FLAG_MIRE`]).
    pub flags: u8,
    /// Compteur d'état.
    pub counter: u32,
    /// Étiquette du manifeste (`ManifestV1::tag`).
    pub tag: [u8; 8],
}

/// Clé de session (révision FF1-H § 2) : deux bandeaux de même clé appartiennent à la même
/// session d'émission, quel que soit leur compteur. En session mêlée, `kind` est `None` : la
/// cellule et le code (le type de l'état) n'en font pas partie.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SessionKey {
    /// Largeur `L`.
    pub width: u16,
    /// Hauteur `H`.
    pub height: u16,
    /// Module `M`.
    pub module: u8,
    /// Type de la session à un type ; `None` en session mêlée.
    pub kind: Option<Ff1Type>,
    /// Drapeaux (mire, types mêlés, période).
    pub flags: u8,
    /// Étiquette.
    pub tag: [u8; 8],
}

/// Bandeau lu mais refusé.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerError {
    /// RS ou CRC en échec (ou contraste insuffisant).
    Unreadable,
    /// Autre version (2 : lab-frame v2 ; P0 n'a pas de bandeau).
    Foreign(u8),
    /// Bits de drapeaux réservés non nuls, ou combinaison incohérente (période sans types
    /// mêlés, `v = 3`, mire avec types mêlés ; [`super::flags_valid`]).
    ReservedFlags(u8),
    /// Mode mire avec une étiquette non nulle.
    MireWithTag,
    /// Réglages géométriques refusés.
    Format(FormatError),
}

impl fmt::Display for BannerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BannerError::Unreadable => write!(f, "bandeau illisible (RS ou CRC)"),
            BannerError::Foreign(v) => write!(f, "bandeau d'une autre version : {v:#04x}"),
            BannerError::ReservedFlags(x) => write!(f, "drapeaux réservés non nuls : {x:#04x}"),
            BannerError::MireWithTag => write!(f, "mode mire avec une étiquette non nulle"),
            BannerError::Format(e) => write!(f, "réglages refusés : {e}"),
        }
    }
}

impl std::error::Error for BannerError {}

impl Ff1Header {
    /// Vrai en mode mire.
    pub fn mire(&self) -> bool {
        self.flags & FLAG_MIRE != 0
    }

    /// Vrai en session à types mêlés ([`FLAG_MIXED`]).
    pub fn mixed(&self) -> bool {
        self.flags & FLAG_MIXED != 0
    }

    /// Période du programme d'une session mêlée (16, 32 ou 64) ; `None` en session à un type.
    pub fn period(&self) -> Option<u32> {
        flags_period(self.flags)
    }

    /// Type (cellule, code) de l'état de ce bandeau.
    pub fn kind(&self) -> Ff1Type {
        Ff1Type::of(&self.format)
    }

    /// Message de 20 octets.
    pub fn to_message(&self) -> [u8; HEADER_MSG] {
        let f = &self.format;
        let mut m = [0u8; HEADER_MSG];
        m[0] = VERSION;
        m[1] = self.flags;
        m[2..4].copy_from_slice(&f.width.to_be_bytes());
        m[4..6].copy_from_slice(&f.height.to_be_bytes());
        m[6] = f.module;
        m[7] = (f.cell_px << 4) | (f.code & 0x0F);
        m[8..12].copy_from_slice(&self.counter.to_be_bytes());
        m[12..20].copy_from_slice(&self.tag);
        m
    }

    /// 256 bits du bandeau (MSB d'abord).
    pub fn bits(&self) -> [bool; HEADER_BITS] {
        message_bits(&self.to_message())
    }

    /// Lecture d'un message déjà vérifié par RS et CRC : version, drapeaux, réglages (codes
    /// décidés seulement : un identifiant 4 à 15 est refusé).
    pub fn from_message(m: &[u8; HEADER_MSG]) -> Result<Ff1Header, BannerError> {
        Self::from_message_in(m, Ff1CodeSet::Decided)
    }

    /// [`Self::from_message`] avec le jeu de codes `set` (`WithExperimental` : outils de labo).
    pub fn from_message_in(
        m: &[u8; HEADER_MSG],
        set: Ff1CodeSet,
    ) -> Result<Ff1Header, BannerError> {
        if m[0] != VERSION {
            return Err(BannerError::Foreign(m[0]));
        }
        if !flags_valid(m[1]) {
            return Err(BannerError::ReservedFlags(m[1]));
        }
        let format = Ff1Format {
            width: u16::from_be_bytes([m[2], m[3]]),
            height: u16::from_be_bytes([m[4], m[5]]),
            module: m[6],
            cell_px: m[7] >> 4,
            code: m[7] & 0x0F,
        };
        format.validate_in(set).map_err(BannerError::Format)?;
        let mut tag = [0u8; 8];
        tag.copy_from_slice(&m[12..20]);
        let h = Ff1Header {
            format,
            flags: m[1],
            counter: u32::from_be_bytes([m[8], m[9], m[10], m[11]]),
            tag,
        };
        if h.mire() && h.tag != [0; 8] {
            return Err(BannerError::MireWithTag);
        }
        Ok(h)
    }

    /// Décode 256 décisions (RS, CRC, puis [`Self::from_message`]).
    pub fn decode_bits(bits: &[bool]) -> Result<Ff1Header, BannerError> {
        Self::decode_bits_in(bits, Ff1CodeSet::Decided)
    }

    /// [`Self::decode_bits`] avec le jeu de codes `set`.
    pub fn decode_bits_in(bits: &[bool], set: Ff1CodeSet) -> Result<Ff1Header, BannerError> {
        let m = decode_message(bits).ok_or(BannerError::Unreadable)?;
        Self::from_message_in(&m, set)
    }

    /// Même session d'émission (format, drapeaux, étiquette), compteur mis à part. Comparaison
    /// STRICTE (type compris) : en session mêlée, comparer les clés ([`Self::same_session_key`]).
    pub fn same_session(&self, other: &Ff1Header) -> bool {
        self.format == other.format && self.flags == other.flags && self.tag == other.tag
    }

    /// Clé de session (révision FF1-H § 2) : `(L, H, M, type, drapeaux, étiquette)` en session à
    /// un type, `(L, H, M, drapeaux, étiquette)` en session mêlée.
    pub fn session_key(&self) -> SessionKey {
        let f = &self.format;
        SessionKey {
            width: f.width,
            height: f.height,
            module: f.module,
            kind: (!self.mixed()).then(|| self.kind()),
            flags: self.flags,
            tag: self.tag,
        }
    }

    /// Même clé de session : identique à [`Self::same_session`] en session à un type ; en
    /// session mêlée, la cellule et le code peuvent différer.
    pub fn same_session_key(&self, other: &Ff1Header) -> bool {
        self.session_key() == other.session_key()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header() -> Ff1Header {
        Ff1Header {
            format: Ff1Format::default_for(3200, 2000),
            flags: 0,
            counter: 0xDEAD_BEEF,
            tag: *b"\x01\x23\x45\x67\x89\xAB\xCD\xEF",
        }
    }

    #[test]
    fn every_counter_of_a_session_roundtrips() {
        let mut h = Ff1Header {
            format: Ff1Format {
                module: 12,
                ..Ff1Format::default_for(3200, 2000)
            },
            tag: *b"L3-IDEAL",
            ..header()
        };
        let mut bad = Vec::new();
        for c in (0xFFFF_FF00u32..=0xFFFF_FFFF).chain(0..256) {
            h.counter = c;
            if Ff1Header::decode_bits(&h.bits()) != Ok(h) {
                bad.push(c);
            }
        }
        assert!(bad.is_empty(), "{bad:x?}");
    }

    #[test]
    fn roundtrip_and_four_byte_errors() {
        let h = header();
        let m = h.to_message();
        assert_eq!(m[0], 0xF1);
        assert_eq!(m[7], 0x20);
        assert_eq!(&m[8..12], &[0xDE, 0xAD, 0xBE, 0xEF]);
        let mut bits = h.bits().to_vec();
        assert_eq!(Ff1Header::decode_bits(&bits), Ok(h));
        for byte in [0usize, 7, 19, 31] {
            bits[byte * 8 + 5] ^= true;
        }
        assert_eq!(Ff1Header::decode_bits(&bits), Ok(h));
        // Cinq octets faux : au-delà de RS(32, 24), refusé (jamais un autre en-tête).
        bits[12 * 8] ^= true;
        assert_eq!(Ff1Header::decode_bits(&bits), Err(BannerError::Unreadable));
        assert_eq!(
            Ff1Header::decode_bits(&bits[..100]),
            Err(BannerError::Unreadable)
        );
    }

    #[test]
    fn foreign_reserved_and_invalid_banners_are_refused() {
        let h = header();
        let mut m = h.to_message();
        m[0] = 2;
        assert_eq!(Ff1Header::from_message(&m), Err(BannerError::Foreign(2)));
        let mut m = h.to_message();
        m[1] = 0x80;
        assert_eq!(
            Ff1Header::from_message(&m),
            Err(BannerError::ReservedFlags(0x80))
        );
        let mut m = h.to_message();
        m[1] = FLAG_MIRE;
        assert_eq!(Ff1Header::from_message(&m), Err(BannerError::MireWithTag));
        let mut m = h.to_message();
        m[7] = 0x27;
        assert_eq!(
            Ff1Header::from_message(&m),
            Err(BannerError::Format(FormatError::Code(7)))
        );
        // Code 3 (décidé le 2026-12-03) : admis par défaut. Code expérimental 4 : refusé par
        // défaut, admis sur demande explicite.
        let mut m = h.to_message();
        m[7] = (m[7] & 0xF0) | 3;
        assert_eq!(Ff1Header::from_message(&m).map(|x| x.format.code), Ok(3));
        let mut m = h.to_message();
        m[7] = (m[7] & 0xF0) | 4;
        assert_eq!(
            Ff1Header::from_message(&m),
            Err(BannerError::Format(FormatError::Code(4)))
        );
        #[cfg(feature = "experimental")]
        assert_eq!(
            Ff1Header::from_message_in(&m, Ff1CodeSet::WithExperimental).map(|x| x.format.code),
            Ok(4)
        );
        let mut m = h.to_message();
        m[6] = 0;
        assert!(matches!(
            Ff1Header::from_message(&m),
            Err(BannerError::Format(FormatError::Module(0)))
        ));
        // Un en-tête lab-frame v2 bien formé n'est pas lu comme FF1.
        let lab = crate::header::LabHeader {
            version: 2,
            coded: false,
            color: false,
            campaign_tag: 1,
            cond: 0,
            state: 0,
            screen_w: 3200,
            screen_h: 2000,
            refresh_centi_hz: 12_000,
            hold: 8,
        };
        assert_eq!(
            Ff1Header::decode_bits(&lab.bits()),
            Err(BannerError::Foreign(2))
        );
    }

    /// Révision FF1-H § 2 : aller-retour des drapeaux d'une session mêlée (trois périodes, par
    /// RS et CRC) ; une session à un type garde son message octet pour octet.
    #[test]
    fn mixed_flags_roundtrip_and_single_type_message_is_unchanged() {
        let h = header();
        // Session à un type : octet [1] nul, message inchangé (vecteurs figés : `ff1_golden`).
        let m = h.to_message();
        assert_eq!(m[1], 0);
        assert!(!h.mixed());
        assert_eq!(h.period(), None);
        for (p, v) in [(16u32, 0u8), (32, 1), (64, 2)] {
            for (cell_px, code) in [(2u8, 3u8), (3, 0), (4, 1)] {
                let x = Ff1Header {
                    flags: FLAG_MIXED | (v << 2),
                    format: Ff1Format {
                        cell_px,
                        code,
                        ..h.format
                    },
                    ..h
                };
                let mm = x.to_message();
                assert_eq!(mm[1], 0x02 | (v << 2));
                assert_eq!(mm[7], (cell_px << 4) | code);
                let back = Ff1Header::decode_bits(&x.bits()).unwrap();
                assert_eq!(back, x);
                assert!(back.mixed() && !back.mire());
                assert_eq!(back.period(), Some(p));
                assert_eq!(back.kind(), Ff1Type { cell_px, code });
            }
        }
    }

    /// Révision FF1-H § 2 et § 6 : `v = 3`, période sans bit 1, mire avec bit 1, bits 4 à 7 :
    /// refusés (`ReservedFlags`), avant toute lecture du format.
    #[test]
    fn incoherent_flags_are_refused() {
        let h = header();
        for f in [
            0x0E, 0x04, 0x08, 0x0C, 0x03, 0x07, 0x0B, 0x10, 0x12, 0x20, 0x40, 0x80, 0xFF,
        ] {
            let mut m = h.to_message();
            m[1] = f;
            assert_eq!(
                Ff1Header::from_message(&m),
                Err(BannerError::ReservedFlags(f)),
                "{f:#04x}"
            );
            // Refus des drapeaux avant le format : même avec une cellule refusée.
            m[7] = 0xF0;
            assert_eq!(
                Ff1Header::from_message(&m),
                Err(BannerError::ReservedFlags(f)),
                "{f:#04x}"
            );
        }
        // Mire seule : admise avec une étiquette nulle (inchangé).
        let mut m = h.to_message();
        m[1] = FLAG_MIRE;
        m[12..20].fill(0);
        assert!(Ff1Header::from_message(&m).is_ok_and(|x| x.mire() && !x.mixed()));
        // Session mêlée : le format de l'état reste contrôlé (cellule hors bornes refusée).
        let mut m = h.to_message();
        m[1] = FLAG_MIXED;
        m[7] = 0x10;
        assert_eq!(
            Ff1Header::from_message(&m),
            Err(BannerError::Format(FormatError::CellPx(1)))
        );
    }

    /// Révision FF1-H § 2 : clé de session. Session à un type : la clé compare exactement ce que
    /// compare `same_session`. Session mêlée : la cellule et le code n'en font pas partie ; tout
    /// le reste (L, H, M, drapeaux dont la période, étiquette) en fait partie.
    #[test]
    fn session_key_ignores_the_type_only_in_a_mixed_session() {
        let one = header();
        let other_type = Ff1Header {
            format: Ff1Format {
                cell_px: 3,
                code: 1,
                ..one.format
            },
            counter: 5,
            ..one
        };
        assert!(!one.same_session(&other_type));
        assert!(!one.same_session_key(&other_type));
        assert_eq!(one.session_key().kind, Some(one.kind()));
        assert!(one.same_session_key(&Ff1Header { counter: 9, ..one }));

        let mixed = Ff1Header {
            flags: FLAG_MIXED,
            ..one
        };
        let mixed_other = Ff1Header {
            flags: FLAG_MIXED,
            ..other_type
        };
        assert!(!mixed.same_session(&mixed_other));
        assert!(mixed.same_session_key(&mixed_other));
        assert_eq!(mixed.session_key(), mixed_other.session_key());
        assert_eq!(mixed.session_key().kind, None);
        // Une session mêlée n'est jamais la même qu'une session à un type de même étiquette.
        assert!(!mixed.same_session_key(&one));
        // Chaque autre champ distingue les sessions mêlées.
        let variants = [
            Ff1Header {
                flags: FLAG_MIXED | 0x04,
                ..mixed
            },
            Ff1Header {
                tag: *b"AUTRE-ET",
                ..mixed
            },
            Ff1Header {
                format: Ff1Format {
                    module: 12,
                    ..mixed.format
                },
                ..mixed
            },
            Ff1Header {
                format: Ff1Format {
                    width: 3840,
                    ..mixed.format
                },
                ..mixed
            },
            Ff1Header {
                format: Ff1Format {
                    height: 2160,
                    ..mixed.format
                },
                ..mixed
            },
        ];
        for v in variants {
            assert!(!mixed.same_session_key(&v), "{v:?}");
        }
        // Propriété : en session à un type, la clé et `same_session` concordent.
        let formats = [
            one.format,
            other_type.format,
            Ff1Format::default_for(1920, 1080),
        ];
        let tags = [one.tag, [0; 8]];
        let hs: Vec<Ff1Header> = formats
            .iter()
            .flat_map(|&format| tags.map(|tag| Ff1Header { format, tag, ..one }))
            .collect();
        for a in &hs {
            for b in &hs {
                assert_eq!(a.same_session(b), a.same_session_key(b), "{a:?} {b:?}");
            }
        }
    }
}
