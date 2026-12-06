//! Micro-paquet universel V1 : 60 octets de message + 36 octets de parité RS = 96 octets
//! (DOSSIER §5).
//!
//! | Offset | Taille | Champ |
//! |---|---:|---|
//! | 0 | 2 | magic « VQ » |
//! | 2 | 1 | version = 1 |
//! | 3 | 1 | type 0 manifest, 1 data, 2 idle |
//! | 4 | 8 | manifest_tag |
//! | 12 | 4 | block_id |
//! | 16 | 3 | ESI |
//! | 19 | 1 | fragment 0..7 (0 pour idle) |
//! | 20 | 1 | payload_len = 32 (0 pour idle) |
//! | 21 | 1 | flags = 0 |
//! | 22 | 2 | réservé = 0 |
//! | 24 | 32 | payload (zéros pour idle) |
//! | 56 | 4 | CRC32C des octets 0..55 |

use crate::error::WireError;
use crate::header::{check_block_esi, check_crc, read_common, write_common, PacketType, NO_BLOCK};
use crate::rs;

/// Micro-paquet V1 décodé et validé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PacketV1 {
    pub ptype: PacketType,
    pub tag: [u8; 8],
    pub block: u32,
    pub esi: u32,
    pub frag: u8,
    pub payload: [u8; 32],
}

impl PacketV1 {
    pub const VERSION: u8 = 1;
    pub const MESSAGE_LEN: usize = 60;
    pub const WIRE_LEN: usize = 96;
    pub const PAYLOAD_LEN: usize = 32;
    /// Un manifeste ou un symbole de 256 octets est découpé en 8 fragments de 32 octets.
    pub const FRAGMENTS: u8 = 8;
    const CRC_OFFSET: usize = 56;

    /// Fragment `frag` du manifeste (`payload` = octets 32·frag .. 32·frag+31 du manifeste).
    pub fn manifest(tag: [u8; 8], frag: u8, payload: [u8; 32]) -> Result<PacketV1, WireError> {
        let p = PacketV1 {
            ptype: PacketType::Manifest,
            tag,
            block: NO_BLOCK,
            esi: 0,
            frag,
            payload,
        };
        p.validate()?;
        Ok(p)
    }

    /// Fragment `frag` du symbole RaptorQ (`block`, `esi`).
    pub fn data(
        tag: [u8; 8],
        block: u32,
        esi: u32,
        frag: u8,
        payload: [u8; 32],
    ) -> Result<PacketV1, WireError> {
        let p = PacketV1 {
            ptype: PacketType::Data,
            tag,
            block,
            esi,
            frag,
            payload,
        };
        p.validate()?;
        Ok(p)
    }

    /// Paquet de bourrage.
    pub fn idle(tag: [u8; 8]) -> PacketV1 {
        PacketV1 {
            ptype: PacketType::Idle,
            tag,
            block: NO_BLOCK,
            esi: 0,
            frag: 0,
            payload: [0; 32],
        }
    }

    /// Vérifie toutes les règles de champ du format (celles de l'oracle Python).
    pub fn validate(&self) -> Result<(), WireError> {
        check_block_esi(self.ptype, self.block, self.esi)?;
        let max_frag = if self.ptype == PacketType::Idle {
            0
        } else {
            Self::FRAGMENTS - 1
        };
        if self.frag > max_frag {
            return Err(WireError::Fragment {
                ptype: self.ptype,
                frag: self.frag,
            });
        }
        if self.ptype == PacketType::Idle && self.payload != [0; 32] {
            return Err(WireError::IdlePayload);
        }
        Ok(())
    }

    /// Sérialise en message de 60 octets (CRC compris) après validation.
    pub fn try_to_message(&self) -> Result<[u8; 60], WireError> {
        self.validate()?;
        let mut m = [0u8; 60];
        write_common(
            &mut m,
            Self::VERSION,
            self.ptype,
            &self.tag,
            self.block,
            self.esi,
        );
        m[19] = self.frag;
        m[20] = if self.ptype == PacketType::Idle {
            0
        } else {
            Self::PAYLOAD_LEN as u8
        };
        // m[21] (flags) et m[22..24] (réservés) restent nuls.
        m[24..56].copy_from_slice(&self.payload);
        let crc = crate::crc32c(&m[..Self::CRC_OFFSET]);
        m[56..60].copy_from_slice(&crc.to_be_bytes());
        Ok(m)
    }

    /// Sérialise en message de 60 octets.
    ///
    /// # Panics
    /// Si le paquet viole une règle de champ (champs publics modifiés à la main) : émettre un
    /// paquet que tout récepteur rejetterait serait une faute silencieuse. Variante faillible :
    /// [`PacketV1::try_to_message`].
    pub fn to_message(&self) -> [u8; 60] {
        match self.try_to_message() {
            Ok(m) => m,
            Err(e) => panic!("PacketV1 invalide : {e}"),
        }
    }

    /// Variante faillible de [`PacketV1::to_wire`].
    pub fn try_to_wire(&self) -> Result<[u8; 96], WireError> {
        let msg = self.try_to_message()?;
        let mut wire = [0u8; 96];
        rs::v1().encode_into(&msg, &mut wire)?;
        Ok(wire)
    }

    /// Mot de code de 96 octets : message puis parité RS(96,60).
    ///
    /// # Panics
    /// Comme [`PacketV1::to_message`].
    pub fn to_wire(&self) -> [u8; 96] {
        match self.try_to_wire() {
            Ok(w) => w,
            Err(e) => panic!("PacketV1 invalide : {e}"),
        }
    }

    /// Valide un message de 60 octets : CRC d'abord, puis chaque champ.
    pub fn parse_message(msg: &[u8; 60]) -> Result<PacketV1, WireError> {
        check_crc(msg, Self::CRC_OFFSET)?;
        let h = read_common(msg, Self::VERSION)?;
        let frag = msg[19];
        let payload_len = msg[20];
        let expected_len = if h.ptype == PacketType::Idle {
            0
        } else {
            Self::PAYLOAD_LEN as u8
        };
        if payload_len != expected_len {
            return Err(WireError::PayloadLen {
                expected: expected_len.into(),
                got: payload_len.into(),
            });
        }
        if let Some(offset) = (21..24).find(|&i| msg[i] != 0) {
            return Err(WireError::Reserved { offset });
        }
        let mut payload = [0u8; 32];
        payload.copy_from_slice(&msg[24..56]);
        let p = PacketV1 {
            ptype: h.ptype,
            tag: h.tag,
            block: h.block,
            esi: h.esi,
            frag,
            payload,
        };
        p.validate()?;
        Ok(p)
    }

    /// Comme [`PacketV1::parse_message`] pour un tampon de longueur quelconque.
    pub fn parse_slice(msg: &[u8]) -> Result<PacketV1, WireError> {
        let msg: &[u8; 60] = msg.try_into().map_err(|_| WireError::Length {
            expected: Self::MESSAGE_LEN,
            got: msg.len(),
        })?;
        Self::parse_message(msg)
    }

    /// Décode un mot reçu : correction RS(96,60) avec effacements, puis CRC et validation.
    /// Retourne le paquet et le nombre d'octets corrigés par RS.
    pub fn from_wire(
        codeword: &[u8; 96],
        erasures: &[usize],
    ) -> Result<(PacketV1, usize), WireError> {
        let mut word = *codeword;
        let corrected = rs::v1().decode(&mut word, erasures)?;
        let mut msg = [0u8; 60];
        msg.copy_from_slice(&word[..60]);
        Ok((Self::parse_message(&msg)?, corrected))
    }

    /// Comme [`PacketV1::from_wire`] pour un tampon de longueur quelconque.
    pub fn from_wire_slice(
        codeword: &[u8],
        erasures: &[usize],
    ) -> Result<(PacketV1, usize), WireError> {
        let word: &[u8; 96] = codeword.try_into().map_err(|_| WireError::Length {
            expected: Self::WIRE_LEN,
            got: codeword.len(),
        })?;
        Self::from_wire(word, erasures)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_enforce_oracle_rules() {
        let tag = [7u8; 8];
        assert!(PacketV1::manifest(tag, 7, [1; 32]).is_ok());
        assert!(PacketV1::manifest(tag, 8, [1; 32]).is_err());
        assert!(PacketV1::data(tag, 0, 0xff_ffff, 7, [1; 32]).is_ok());
        assert!(PacketV1::data(tag, NO_BLOCK, 0, 0, [1; 32]).is_err());
        assert!(PacketV1::data(tag, 0, 0x100_0000, 0, [1; 32]).is_err());
        let mut idle = PacketV1::idle(tag);
        assert!(idle.validate().is_ok());
        idle.frag = 1;
        assert!(idle.try_to_message().is_err());
        let mut idle = PacketV1::idle(tag);
        idle.payload[3] = 1;
        assert_eq!(idle.validate(), Err(WireError::IdlePayload));
        let mut manifest = PacketV1::manifest(tag, 0, [0; 32]).expect("valide");
        manifest.esi = 1;
        assert!(manifest.validate().is_err());
    }
}
