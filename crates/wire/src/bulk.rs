//! Paquet bulk V2 du profil P1-Turbo (DOSSIER §4.5, proposition normative à tester avant gel).
//!
//! Message de 288 octets : en-tête de 24 octets comme V1 sauf version = 2, octet 19 = 0,
//! payload_len u16 big-endian aux offsets 20..21 (256 pour manifest/data, 0 pour idle),
//! réservés 22..23 = 0 ; payload complet 24..279 ; CRC32C de 0..279 aux offsets 280..283 ;
//! bourrage nul 284..287. Le message est coupé en deux moitiés de 144 octets, chacune codée en
//! RS(192,144) ; les deux mots sont concaténés dans cet ordre (384 octets sur le fil).

use crate::error::WireError;
use crate::header::{check_block_esi, check_crc, read_common, write_common, PacketType, NO_BLOCK};
use crate::rs::{self, RsError};

/// Paquet bulk V2 : un symbole RaptorQ entier (ou le manifeste entier) par paquet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BulkV2 {
    pub ptype: PacketType,
    pub tag: [u8; 8],
    pub block: u32,
    pub esi: u32,
    pub payload: [u8; 256],
}

impl BulkV2 {
    pub const VERSION: u8 = 2;
    pub const MESSAGE_LEN: usize = 288;
    pub const WIRE_LEN: usize = 384;
    pub const PAYLOAD_LEN: usize = 256;
    /// Longueur d'une moitié de message (k du code RS(192,144)).
    pub const HALF_MESSAGE_LEN: usize = 144;
    /// Longueur d'un mot RS d'une moitié (n du code RS(192,144)).
    pub const HALF_WIRE_LEN: usize = 192;
    const CRC_OFFSET: usize = 280;

    /// Paquet portant les 256 octets du manifeste.
    pub fn manifest(tag: [u8; 8], manifest: [u8; 256]) -> BulkV2 {
        BulkV2 {
            ptype: PacketType::Manifest,
            tag,
            block: NO_BLOCK,
            esi: 0,
            payload: manifest,
        }
    }

    /// Paquet portant le symbole (`block`, `esi`).
    pub fn data(
        tag: [u8; 8],
        block: u32,
        esi: u32,
        symbol: [u8; 256],
    ) -> Result<BulkV2, WireError> {
        let p = BulkV2 {
            ptype: PacketType::Data,
            tag,
            block,
            esi,
            payload: symbol,
        };
        p.validate()?;
        Ok(p)
    }

    /// Paquet de bourrage.
    pub fn idle(tag: [u8; 8]) -> BulkV2 {
        BulkV2 {
            ptype: PacketType::Idle,
            tag,
            block: NO_BLOCK,
            esi: 0,
            payload: [0; 256],
        }
    }

    /// Vérifie les règles de champ (mêmes règles block/ESI que V1, payload nul pour idle).
    pub fn validate(&self) -> Result<(), WireError> {
        check_block_esi(self.ptype, self.block, self.esi)?;
        if self.ptype == PacketType::Idle && self.payload.iter().any(|&b| b != 0) {
            return Err(WireError::IdlePayload);
        }
        Ok(())
    }

    fn payload_len(ptype: PacketType) -> u16 {
        if ptype == PacketType::Idle {
            0
        } else {
            Self::PAYLOAD_LEN as u16
        }
    }

    /// Sérialise en message de 288 octets après validation.
    pub fn try_to_message(&self) -> Result<[u8; 288], WireError> {
        self.validate()?;
        let mut m = [0u8; 288];
        write_common(
            &mut m,
            Self::VERSION,
            self.ptype,
            &self.tag,
            self.block,
            self.esi,
        );
        // m[19] (fragment) reste nul : un paquet bulk n'est jamais fragmenté.
        m[20..22].copy_from_slice(&Self::payload_len(self.ptype).to_be_bytes());
        m[24..280].copy_from_slice(&self.payload);
        let crc = crate::crc32c(&m[..Self::CRC_OFFSET]);
        m[280..284].copy_from_slice(&crc.to_be_bytes());
        Ok(m)
    }

    /// Sérialise en message de 288 octets.
    ///
    /// # Panics
    /// Si le paquet viole une règle de champ ; variante faillible : [`BulkV2::try_to_message`].
    pub fn to_message(&self) -> [u8; 288] {
        match self.try_to_message() {
            Ok(m) => m,
            Err(e) => panic!("BulkV2 invalide : {e}"),
        }
    }

    /// Variante faillible de [`BulkV2::to_wire`].
    pub fn try_to_wire(&self) -> Result<[u8; 384], WireError> {
        let msg = self.try_to_message()?;
        let mut wire = [0u8; 384];
        let codec = rs::v2_half();
        let (first, second) = wire.split_at_mut(Self::HALF_WIRE_LEN);
        codec.encode_into(&msg[..Self::HALF_MESSAGE_LEN], first)?;
        codec.encode_into(&msg[Self::HALF_MESSAGE_LEN..], second)?;
        Ok(wire)
    }

    /// Deux mots RS(192,144) concaténés (384 octets).
    ///
    /// # Panics
    /// Comme [`BulkV2::to_message`].
    pub fn to_wire(&self) -> [u8; 384] {
        match self.try_to_wire() {
            Ok(w) => w,
            Err(e) => panic!("BulkV2 invalide : {e}"),
        }
    }

    /// Valide un message de 288 octets : CRC, en-tête, payload_len, réservés, bourrage.
    pub fn parse_message(msg: &[u8; 288]) -> Result<BulkV2, WireError> {
        check_crc(msg, Self::CRC_OFFSET)?;
        let h = read_common(msg, Self::VERSION)?;
        if msg[19] != 0 {
            return Err(WireError::Fragment {
                ptype: h.ptype,
                frag: msg[19],
            });
        }
        let payload_len = u16::from_be_bytes([msg[20], msg[21]]);
        let expected = Self::payload_len(h.ptype);
        if payload_len != expected {
            return Err(WireError::PayloadLen {
                expected,
                got: payload_len,
            });
        }
        if let Some(offset) = (22..24).find(|&i| msg[i] != 0) {
            return Err(WireError::Reserved { offset });
        }
        if msg[284..288].iter().any(|&b| b != 0) {
            return Err(WireError::Padding);
        }
        let mut payload = [0u8; 256];
        payload.copy_from_slice(&msg[24..280]);
        let p = BulkV2 {
            ptype: h.ptype,
            tag: h.tag,
            block: h.block,
            esi: h.esi,
            payload,
        };
        p.validate()?;
        Ok(p)
    }

    /// Comme [`BulkV2::parse_message`] pour un tampon de longueur quelconque.
    pub fn parse_slice(msg: &[u8]) -> Result<BulkV2, WireError> {
        let msg: &[u8; 288] = msg.try_into().map_err(|_| WireError::Length {
            expected: Self::MESSAGE_LEN,
            got: msg.len(),
        })?;
        Self::parse_message(msg)
    }

    /// Décode 384 octets reçus. `erasures` : positions 0..384 dans le paquet complet, réparties
    /// sur les deux mots RS. Retourne le paquet et le total d'octets corrigés.
    pub fn from_wire(
        codeword: &[u8; 384],
        erasures: &[usize],
    ) -> Result<(BulkV2, usize), WireError> {
        const HALF: usize = BulkV2::HALF_WIRE_LEN;
        // Répartition sans allocation ni doublon : bornée par 2 x 192 positions quelle que
        // soit la longueur de la liste fournie.
        let mut marked = [[false; HALF]; 2];
        for &position in erasures {
            if position >= Self::WIRE_LEN {
                return Err(RsError::ErasureOutOfRange {
                    position,
                    n: Self::WIRE_LEN,
                }
                .into());
            }
            marked[position / HALF][position % HALF] = true;
        }
        let codec = rs::v2_half();
        let mut msg = [0u8; 288];
        let mut corrected = 0usize;
        for (half, marks) in marked.iter().enumerate() {
            let mut list = [0usize; HALF];
            let mut count = 0usize;
            for (p, _) in marks.iter().enumerate().filter(|(_, &m)| m) {
                list[count] = p;
                count += 1;
            }
            let mut word = [0u8; HALF];
            word.copy_from_slice(&codeword[half * HALF..(half + 1) * HALF]);
            corrected += codec.decode(&mut word, &list[..count])?;
            let k = Self::HALF_MESSAGE_LEN;
            msg[half * k..(half + 1) * k].copy_from_slice(&word[..k]);
        }
        Ok((Self::parse_message(&msg)?, corrected))
    }

    /// Comme [`BulkV2::from_wire`] pour un tampon de longueur quelconque.
    pub fn from_wire_slice(
        codeword: &[u8],
        erasures: &[usize],
    ) -> Result<(BulkV2, usize), WireError> {
        let word: &[u8; 384] = codeword.try_into().map_err(|_| WireError::Length {
            expected: Self::WIRE_LEN,
            got: codeword.len(),
        })?;
        Self::from_wire(word, erasures)
    }
}
