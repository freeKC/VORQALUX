//! `vq-wire` : formats filaires de VORQALUX (aucune E/S, aucune dépendance interne).
//!
//! Contenu, conformément au contrat §3.1 de `docs/ARCHITECTURE.md` :
//! - [`crc32c`] : CRC32C Castagnoli réfléchi (DOSSIER §5) ;
//! - [`rs`] : Reed-Solomon RS(n,k) raccourci sur GF(256), encodeur systématique et décodeur
//!   erreurs + effacements ;
//! - [`PacketV1`] : micro-paquet universel 60 -> 96 octets (DOSSIER §5) ;
//! - [`BulkV2`] : paquet bulk P1 288 -> 384 octets (DOSSIER §4.5) ;
//! - [`E3Packet`] : paquet expérimental EXT_XOR de 304 octets (RECHERCHE_V2 §4.3) ;
//! - [`ManifestV1`] : manifeste de 256 octets (DOSSIER §6).
//!
//! Tous les parseurs prennent des tampons de taille fixe ou vérifient la longueur avant toute
//! lecture : aucune entrée arbitraire ne peut provoquer de panique ni d'allocation non bornée.

#![forbid(unsafe_code)]

mod bulk;
mod crc;
pub mod e3;
mod error;
mod gf;
mod header;
mod manifest;
pub mod rs;
mod v1;

pub use bulk::BulkV2;
pub use crc::crc32c;
pub use e3::E3Packet;
pub use error::WireError;
pub use header::{PacketType, MAX_ESI, NO_BLOCK};
pub use manifest::ManifestV1;
pub use rs::{RsCodec, RsError};
pub use v1::PacketV1;
