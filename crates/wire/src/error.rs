//! Erreurs typées des formats filaires.

use crate::header::PacketType;
use crate::rs::RsError;

/// Toute raison de rejet d'un paquet, d'un manifeste ou d'une construction invalide.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WireError {
    #[error("Reed-Solomon : {0}")]
    Rs(#[from] RsError),
    #[error("tampon de {got} octets, {expected} attendus")]
    Length { expected: usize, got: usize },
    #[error("CRC32C invalide : stocké {stored:08x}, calculé {computed:08x}")]
    Crc { stored: u32, computed: u32 },
    #[error("magic invalide")]
    Magic,
    #[error("version {got} au lieu de {expected}")]
    Version { expected: u8, got: u8 },
    #[error("type de paquet {0} inconnu ou non admis par ce format")]
    PacketType(u8),
    #[error("octet réservé ou drapeau non nul à l'offset {offset}")]
    Reserved { offset: usize },
    #[error("payload_len {got} au lieu de {expected}")]
    PayloadLen { expected: u16, got: u16 },
    #[error("block_id {block:#010x} interdit pour un paquet {ptype:?}")]
    Block { ptype: PacketType, block: u32 },
    #[error("ESI {esi:#x} interdit pour un paquet {ptype:?}")]
    Esi { ptype: PacketType, esi: u32 },
    #[error("fragment {frag} interdit pour un paquet {ptype:?}")]
    Fragment { ptype: PacketType, frag: u8 },
    #[error("payload non nul dans un paquet idle")]
    IdlePayload,
    #[error("bourrage non nul")]
    Padding,
    #[error("champ FEC {0} inconnu (1 = RaptorQ attendu)")]
    Fec(u8),
    #[error("chunk_size {0} au lieu de 262144")]
    ChunkSize(u32),
    #[error("taille de symbole {0} au lieu de 256")]
    SymbolSize(u16),
    #[error("nombre de chunks {got} incohérent avec la taille (attendu {expected})")]
    ChunkCount { expected: u32, got: u32 },
    #[error("taille de fichier {0} au-delà de la limite du protocole V1")]
    FileTooLarge(u64),
    #[error("nom de {0} octets UTF-8 (128 au plus)")]
    NameTooLong(usize),
    #[error("nom non UTF-8")]
    NameUtf8,
    #[error("nom non normalisé NFC")]
    NameNotNfc,
    #[error("nom contenant un caractère NUL")]
    NameNul,
    #[error("paramètres E3 invalides : C={chunk_count}, K={k}")]
    E3Parameters { chunk_count: u32, k: u32 },
}
