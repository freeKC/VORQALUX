//! Bandeaux d'en-tête : identité de l'image lue DANS l'image (FORMAT.md §4).
//!
//! Message de 20 octets (entiers gros-boutistes) :
//!
//! | octets | champ |
//! |---|---|
//! | 0 | version du format lab-frame (`LAB_FRAME_VERSION`, 2) |
//! | 1 | drapeaux : bit 0 = mode codé, bit 1 = canaux couleur |
//! | 2..6 | étiquette de campagne (`Campaign::tag`) |
//! | 6..8 | indice de condition |
//! | 8..12 | indice d'état dans la condition |
//! | 12..14 | largeur écran (pixels) |
//! | 14..16 | hauteur écran (pixels) |
//! | 16..18 | cadence de rafraîchissement en centièmes de Hz (0 = inconnue) |
//! | 18 | tenue (rafraîchissements par état) |
//! | 19 | réservé (0) |
//!
//! puis CRC32C (Castagnoli, `vq_wire::crc32c`) des 20 octets en gros-boutiste (octets 20..24),
//! le tout codé RS(32, 24) systématique (`vq_wire::RsCodec`, 4 octets corrigibles). Les
//! 256 bits du mot de code, MSB d'abord, occupent les 64 × 4 cellules du bandeau en ordre
//! ligne-major ; bit 1 = blanc (code 255), bit 0 = noir (code 0).

use std::sync::OnceLock;

use vq_wire::RsCodec;

/// Longueur du message d'en-tête (hors CRC).
pub const HEADER_MSG: usize = 20;
/// Longueur du mot de code RS.
pub const HEADER_N: usize = 32;
/// Longueur du message RS (message + CRC).
pub const HEADER_K: usize = 24;
/// Bits du bandeau.
pub const HEADER_BITS: usize = HEADER_N * 8;

fn codec() -> &'static RsCodec {
    static C: OnceLock<RsCodec> = OnceLock::new();
    C.get_or_init(|| RsCodec::new(HEADER_N, HEADER_K).expect("RS(32,24) valide"))
}

/// Contenu d'un en-tête.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameHeader {
    /// Version du format lab-frame.
    pub version: u8,
    /// Mode codé.
    pub coded: bool,
    /// Canaux couleur.
    pub color: bool,
    /// Étiquette de campagne.
    pub campaign_tag: u32,
    /// Indice de condition.
    pub cond: u16,
    /// Indice d'état dans la condition.
    pub state: u32,
    /// Largeur écran.
    pub screen_w: u16,
    /// Hauteur écran.
    pub screen_h: u16,
    /// Cadence en centièmes de Hz.
    pub refresh_centi_hz: u16,
    /// Tenue en rafraîchissements.
    pub hold: u8,
}

impl FrameHeader {
    /// Cadence en Hz (`None` si inconnue).
    pub fn refresh_hz(&self) -> Option<f64> {
        (self.refresh_centi_hz != 0).then(|| f64::from(self.refresh_centi_hz) / 100.0)
    }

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

    /// Mot de code de 32 octets.
    pub fn encode(&self) -> [u8; HEADER_N] {
        let msg = self.to_message();
        let mut k = [0u8; HEADER_K];
        k[..HEADER_MSG].copy_from_slice(&msg);
        k[HEADER_MSG..].copy_from_slice(&vq_wire::crc32c(&msg).to_be_bytes());
        let mut out = [0u8; HEADER_N];
        codec()
            .encode_into(&k, &mut out)
            .expect("longueurs fixes RS(32,24)");
        out
    }

    /// Bits du bandeau (256, MSB d'abord).
    pub fn bits(&self) -> [bool; HEADER_BITS] {
        let word = self.encode();
        let mut bits = [false; HEADER_BITS];
        for (i, b) in bits.iter_mut().enumerate() {
            *b = (word[i / 8] >> (7 - i % 8)) & 1 == 1;
        }
        bits
    }
}

/// Résultat du décodage d'un bandeau.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeaderDecode {
    /// En-tête lu.
    pub header: FrameHeader,
    /// Octets corrigés par RS.
    pub corrected: usize,
}

/// Décode 256 décisions de bits (avec effacements facultatifs, positions d'octets).
pub fn decode_bits(bits: &[bool], erased_bytes: &[usize]) -> Option<HeaderDecode> {
    if bits.len() != HEADER_BITS {
        return None;
    }
    let mut word = [0u8; HEADER_N];
    for (i, &b) in bits.iter().enumerate() {
        if b {
            word[i / 8] |= 1 << (7 - i % 8);
        }
    }
    let corrected = codec().decode(&mut word, erased_bytes).ok()?;
    let msg = &word[..HEADER_MSG];
    let crc = u32::from_be_bytes([word[20], word[21], word[22], word[23]]);
    if vq_wire::crc32c(msg) != crc {
        return None;
    }
    let be16 = |i: usize| u16::from_be_bytes([msg[i], msg[i + 1]]);
    let be32 = |i: usize| u32::from_be_bytes([msg[i], msg[i + 1], msg[i + 2], msg[i + 3]]);
    Some(HeaderDecode {
        header: FrameHeader {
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
        },
        corrected,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> FrameHeader {
        FrameHeader {
            version: 1,
            coded: true,
            color: false,
            campaign_tag: 0xDEAD_BEEF,
            cond: 3,
            state: 123_456,
            screen_w: 3200,
            screen_h: 2000,
            refresh_centi_hz: 12000,
            hold: 2,
        }
    }

    #[test]
    fn roundtrip_and_correction() {
        let h = sample();
        let mut bits = h.bits().to_vec();
        assert_eq!(decode_bits(&bits, &[]).unwrap().header, h);
        // 4 octets faux : corrigés.
        for byte in [0usize, 7, 19, 31] {
            bits[byte * 8 + 3] ^= true;
        }
        let d = decode_bits(&bits, &[]).unwrap();
        assert_eq!(d.header, h);
        assert_eq!(d.corrected, 4);
        // 5 octets faux sans effacement : refus (RS ou CRC), jamais un faux en-tête silencieux
        // sur ce cas.
        bits[12 * 8] ^= true;
        if let Some(d) = decode_bits(&bits, &[]) {
            assert_eq!(d.header, h);
        }
        // Avec les 5 positions effacées : corrigé.
        let d = decode_bits(&bits, &[0, 7, 12, 19, 31]).unwrap();
        assert_eq!(d.header, h);
    }
}
