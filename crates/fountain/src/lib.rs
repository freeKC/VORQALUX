//! vq-fountain : adaptateur RaptorQ RFC 6330 pour les records VORQALUX (contrat docs/ARCHITECTURE.md §3.3).
//!
//! Chaque record de bloc (F = 262144 + 32*d octets, DOSSIER §6) est un objet RaptorQ indépendant,
//! codé avec des paramètres **fixés** et non négociés : T = 256 octets, Z = 1 bloc source,
//! N = 1 sous-bloc, Al = 4, SBN = 0, ESI sur 24 bits (DOSSIER §7). Le codage lui-même est
//! entièrement délégué à la crate `raptorq` (aucun RaptorQ maison) ; cette crate se limite à :
//!
//! - construire explicitement l'OTI correspondant et refuser tout autre mapping
//!   ([`BlockParams`]) ;
//! - distinguer K (symboles sources réels, ESI 0..K-1) de K' (taille étendue interne, jamais
//!   transmise) ;
//! - servir n'importe quel ESI < 2^24 sans régénérer de plage ([`BlockEncoder`]) en partageant
//!   le plan d'encodage entre blocs de même K ([`EncodingPlan`]) ;
//! - accumuler des symboles de façon idempotente et ne retenter un décodage que lorsque
//!   l'ensemble reçu a changé ([`BlockDecoder`]).
//!
//! Un décodage réussi signifie seulement « système linéaire résolu » : le résultat n'est
//! **jamais** vérifié ici. Seule la preuve Merkle (crate `vq-content` / `vq-rx`) l'authentifie.

#![forbid(unsafe_code)]

mod decoder;
mod encoder;
mod error;
pub mod esi;
mod params;
mod plan;

pub use decoder::{BlockDecoder, DecodeStatus, DecoderStats, PushOutcome};
pub use encoder::BlockEncoder;
pub use error::FountainError;
pub use params::BlockParams;
pub use plan::EncodingPlan;

/// Types de la crate `raptorq` apparaissant dans l'API publique (OTI, identifiant de paquet).
/// Ré-exportés pour que les appelants n'aient pas à dépendre eux-mêmes d'une version
/// éventuellement différente de `raptorq`.
pub use raptorq::{ObjectTransmissionInformation, PayloadId};

/// Taille de symbole T (octets), fixée par le protocole V1.
pub const SYMBOL_SIZE: usize = 256;

/// Alignement Al (octets) annoncé dans l'OTI ; T doit en être multiple (RFC 6330 §4.3).
pub const SYMBOL_ALIGNMENT: u8 = 4;

/// Numéro de bloc source : un record = un seul bloc source (Z = 1), donc toujours 0.
pub const SOURCE_BLOCK_NUMBER: u8 = 0;

/// Nombre de valeurs d'ESI représentables sur le fil (24 bits).
pub const ESI_LIMIT: u32 = 1 << 24;

/// Plus grand ESI valide (0xffffff).
pub const MAX_ESI: u32 = ESI_LIMIT - 1;

/// K'max de RFC 6330 §5.1.2 : borne supérieure de K pour un bloc source unique.
pub const MAX_SOURCE_SYMBOLS: u32 = 56_403;

/// Plus grande longueur de record acceptée : K'max symboles de T octets.
pub const MAX_RECORD_LEN: u64 = MAX_SOURCE_SYMBOLS as u64 * SYMBOL_SIZE as u64;
