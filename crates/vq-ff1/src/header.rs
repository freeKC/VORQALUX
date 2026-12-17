//! Bandeau d'en-tête lab-frame v2 (`research/lab/docs/FORMAT.md` §4.1), porté de
//! `research/lab/crates/vq-lab-core/src/header.rs` (décodage seulement).
//!
//! Message de 20 octets gros-boutistes, CRC32C, RS(32, 24) systématique ; 256 bits MSB d'abord
//! dans 64 × 4 cellules, bit 1 = blanc. Le bandeau FF1 (ADR 0012 D1) garde ce codage
//! ([`message_bits`], [`decode_message`]) avec un autre contenu : [`crate::banner`].

use std::sync::OnceLock;

use vq_wire::RsCodec;

/// Longueur du message (hors CRC).
pub const HEADER_MSG: usize = 20;
/// Longueur du mot RS.
pub const HEADER_N: usize = 32;
/// Longueur du message RS (message + CRC).
pub const HEADER_K: usize = 24;
/// Bits d'un bandeau.
pub const HEADER_BITS: usize = HEADER_N * 8;
/// Version de la trame lab-frame affichée par A-d1.
pub const LAB_FRAME_VERSION: u8 = 2;

fn codec() -> &'static RsCodec {
    static C: OnceLock<RsCodec> = OnceLock::new();
    C.get_or_init(|| RsCodec::new(HEADER_N, HEADER_K).expect("RS(32,24) valide"))
}

/// Contenu d'un bandeau lab-frame v2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LabHeader {
    /// Version (2).
    pub version: u8,
    /// Mode codé.
    pub coded: bool,
    /// Canaux couleur.
    pub color: bool,
    /// Étiquette de campagne.
    pub campaign_tag: u32,
    /// Condition.
    pub cond: u16,
    /// État dans la condition.
    pub state: u32,
    /// Largeur écran.
    pub screen_w: u16,
    /// Hauteur écran.
    pub screen_h: u16,
    /// Cadence en centièmes de Hz.
    pub refresh_centi_hz: u16,
    /// Tenue.
    pub hold: u8,
}

impl LabHeader {
    /// Message de 20 octets.
    pub fn to_message(&self) -> [u8; HEADER_MSG] {
        let mut m = [0u8; HEADER_MSG];
        m[0] = self.version;
        m[1] = u8::from(self.coded) | (u8::from(self.color) << 1);
        m[2..6].copy_from_slice(&self.campaign_tag.to_be_bytes());
        m[6..8].copy_from_slice(&self.cond.to_be_bytes());
        m[8..12].copy_from_slice(&self.state.to_be_bytes());
        m[12..14].copy_from_slice(&self.screen_w.to_be_bytes());
        m[14..16].copy_from_slice(&self.screen_h.to_be_bytes());
        m[16..18].copy_from_slice(&self.refresh_centi_hz.to_be_bytes());
        m[18] = self.hold;
        m
    }

    /// 256 bits du bandeau (MSB d'abord) ; sert au rendu des tests.
    pub fn bits(&self) -> [bool; HEADER_BITS] {
        message_bits(&self.to_message())
    }
}

/// 256 bits (MSB d'abord) d'un message de bandeau : message, CRC32C gros-boutiste, RS(32, 24)
/// systématique (codage commun à lab-frame v2 et à FF1).
pub fn message_bits(msg: &[u8; HEADER_MSG]) -> [bool; HEADER_BITS] {
    let mut k = [0u8; HEADER_K];
    k[..HEADER_MSG].copy_from_slice(msg);
    k[HEADER_MSG..].copy_from_slice(&vq_wire::crc32c(msg).to_be_bytes());
    let mut word = [0u8; HEADER_N];
    codec()
        .encode_into(&k, &mut word)
        .expect("longueurs fixes RS(32,24)");
    let mut bits = [false; HEADER_BITS];
    for (i, b) in bits.iter_mut().enumerate() {
        *b = (word[i / 8] >> (7 - i % 8)) & 1 == 1;
    }
    bits
}

/// Message de 20 octets de 256 décisions ; `None` si la longueur est fausse ou si RS ou CRC
/// échoue (codage commun à lab-frame v2 et à FF1).
pub fn decode_message(bits: &[bool]) -> Option<[u8; HEADER_MSG]> {
    if bits.len() != HEADER_BITS {
        return None;
    }
    let mut word = [0u8; HEADER_N];
    for (i, &b) in bits.iter().enumerate() {
        if b {
            word[i / 8] |= 1 << (7 - i % 8);
        }
    }
    codec().decode(&mut word, &[]).ok()?;
    let crc = u32::from_be_bytes([word[20], word[21], word[22], word[23]]);
    if vq_wire::crc32c(&word[..HEADER_MSG]) != crc {
        return None;
    }
    let mut msg = [0u8; HEADER_MSG];
    msg.copy_from_slice(&word[..HEADER_MSG]);
    Some(msg)
}

/// Décode 256 décisions ; `None` si RS ou CRC échoue.
pub fn decode_bits(bits: &[bool]) -> Option<LabHeader> {
    let msg = decode_message(bits)?;
    let be16 = |i: usize| u16::from_be_bytes([msg[i], msg[i + 1]]);
    let be32 = |i: usize| u32::from_be_bytes([msg[i], msg[i + 1], msg[i + 2], msg[i + 3]]);
    Some(LabHeader {
        version: msg[0],
        coded: msg[1] & 1 == 1,
        color: msg[1] & 2 == 2,
        campaign_tag: be32(2),
        cond: be16(6),
        state: be32(8),
        screen_w: be16(12),
        screen_h: be16(14),
        refresh_centi_hz: be16(16),
        hold: msg[18],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_with_four_byte_errors() {
        let h = LabHeader {
            version: 2,
            coded: true,
            color: false,
            campaign_tag: 0x2287_94F4,
            cond: 15,
            state: 3,
            screen_w: 3200,
            screen_h: 2000,
            refresh_centi_hz: 12_000,
            hold: 8,
        };
        let mut bits = h.bits().to_vec();
        assert_eq!(decode_bits(&bits), Some(h));
        for byte in [0usize, 7, 19, 31] {
            bits[byte * 8 + 3] ^= true;
        }
        assert_eq!(decode_bits(&bits), Some(h));
    }
}
