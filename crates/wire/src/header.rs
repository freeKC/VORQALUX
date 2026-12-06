//! Éléments communs aux en-têtes V1 (DOSSIER §5) et bulk V2 (DOSSIER §4.5).

use crate::error::WireError;

/// Magic ASCII « VQ » commun à V1, V2 et E3 : seule la version les distingue.
pub(crate) const MAGIC: [u8; 2] = *b"VQ";

/// block_id réservé aux paquets manifest et idle.
pub const NO_BLOCK: u32 = 0xffff_ffff;

/// Plus grand ESI représentable sur les 3 octets du fil.
pub const MAX_ESI: u32 = 0x00ff_ffff;

/// Type de paquet V1/V2 ; toute autre valeur est rejetée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PacketType {
    Manifest = 0,
    Data = 1,
    Idle = 2,
}

impl PacketType {
    /// Décode l'octet de type ; `None` pour toute valeur hors 0..=2.
    pub fn from_u8(value: u8) -> Option<PacketType> {
        match value {
            0 => Some(PacketType::Manifest),
            1 => Some(PacketType::Data),
            2 => Some(PacketType::Idle),
            _ => None,
        }
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }
}

impl TryFrom<u8> for PacketType {
    type Error = WireError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        PacketType::from_u8(value).ok_or(WireError::PacketType(value))
    }
}

/// Règles block/ESI de l'oracle `reference_vectors.packet`, identiques en V1 et V2 :
/// manifest et idle portent block = 0xffffffff et ESI = 0 ; data porte block < 0xffffffff.
pub(crate) fn check_block_esi(ptype: PacketType, block: u32, esi: u32) -> Result<(), WireError> {
    if esi > MAX_ESI {
        return Err(WireError::Esi { ptype, esi });
    }
    match ptype {
        PacketType::Manifest | PacketType::Idle => {
            if block != NO_BLOCK {
                return Err(WireError::Block { ptype, block });
            }
            if esi != 0 {
                return Err(WireError::Esi { ptype, esi });
            }
        }
        PacketType::Data => {
            if block == NO_BLOCK {
                return Err(WireError::Block { ptype, block });
            }
        }
    }
    Ok(())
}

/// Écrit l'en-tête commun des octets 0..19 (magic, version, type, tag, block, ESI).
/// `esi` doit avoir été validé (<= MAX_ESI).
pub(crate) fn write_common(
    out: &mut [u8],
    version: u8,
    ptype: PacketType,
    tag: &[u8; 8],
    block: u32,
    esi: u32,
) {
    out[0..2].copy_from_slice(&MAGIC);
    out[2] = version;
    out[3] = ptype.as_u8();
    out[4..12].copy_from_slice(tag);
    out[12..16].copy_from_slice(&block.to_be_bytes());
    out[16..19].copy_from_slice(&esi.to_be_bytes()[1..4]);
}

/// Champs communs lus et validés (magic, version, type) depuis un message de longueur déjà
/// vérifiée par l'appelant (au moins 24 octets).
pub(crate) struct CommonHeader {
    pub ptype: PacketType,
    pub tag: [u8; 8],
    pub block: u32,
    pub esi: u32,
}

pub(crate) fn read_common(msg: &[u8], version: u8) -> Result<CommonHeader, WireError> {
    let Some(head) = msg.get(0..19) else {
        return Err(WireError::Length {
            expected: 24,
            got: msg.len(),
        });
    };
    if head[0..2] != MAGIC {
        return Err(WireError::Magic);
    }
    if head[2] != version {
        return Err(WireError::Version {
            expected: version,
            got: head[2],
        });
    }
    let ptype = PacketType::try_from(head[3])?;
    let mut tag = [0u8; 8];
    tag.copy_from_slice(&head[4..12]);
    let block = u32::from_be_bytes([head[12], head[13], head[14], head[15]]);
    let esi = u32::from_be_bytes([0, head[16], head[17], head[18]]);
    Ok(CommonHeader {
        ptype,
        tag,
        block,
        esi,
    })
}

/// Lit le CRC32C big-endian stocké à `at` et le compare à celui de `msg[..at]`.
pub(crate) fn check_crc(msg: &[u8], at: usize) -> Result<(), WireError> {
    let (Some(covered), Some(stored)) = (msg.get(..at), msg.get(at..at.saturating_add(4))) else {
        return Err(WireError::Length {
            expected: at.saturating_add(4),
            got: msg.len(),
        });
    };
    let stored = u32::from_be_bytes([stored[0], stored[1], stored[2], stored[3]]);
    let computed = crate::crc32c(covered);
    if stored != computed {
        return Err(WireError::Crc { stored, computed });
    }
    Ok(())
}
