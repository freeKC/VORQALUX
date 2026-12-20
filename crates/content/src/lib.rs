//! vq-content : préparation du contenu côté émetteur et vérification côté récepteur.
//!
//! Contrat : `docs/ARCHITECTURE.md` §3.2. Spécification normative : `DOSSIER.md` §6
//! (arbre Merkle VQ, record de bloc) et `RECHERCHE_V3.md` §3 (identités, catalogue D1).
//!
//! Cette crate ne dépend pas de `vq-wire` : elle ne connaît ni le manifeste binaire ni les
//! paquets, seulement les octets du fichier, l'arbre Merkle et les records.
//!
//! Principes :
//! - lecture strictement en flux (tampons bornés), jamais le fichier entier en RAM ;
//! - la seule structure proportionnelle au fichier est l'arbre Merkle (≈ 64 octets par chunk) ;
//! - toute longueur ou tout offset venant du disque ou du fil passe par de l'arithmétique vérifiée ;
//! - les parseurs renvoient une erreur typée et ne paniquent jamais.
//!
//! Le contenu émis est une [`Source`] (taille connue, lecture positionnelle, identité
//! observable) : fichier ou [`MemorySource`], ou source fournie par l'hôte. Features, actives par
//! défaut : `fs` (préparation d'un chemin, [`Source`] pour `std::fs::File`, catalogue D1 d'un
//! fichier) et `threads` (SHA-256 du contenu sur un second fil pendant la préparation ; sans
//! elle, passe mono-fil aux résultats identiques).

#![forbid(unsafe_code)]

pub mod cdc;
pub mod d1;
mod error;
mod merkle;
mod name;
mod prepare;
mod source;

use sha2::{Digest, Sha256};

pub use error::{ContentError, SourceChange};
pub use merkle::{
    depth_for_chunk_count, leaf_hash, padding_leaf_hash, parent_hash, record_len_for_depth,
    verify_proof, verify_record, MAX_DEPTH,
};
pub use name::{is_invisible_format, sanitize_name, DEFAULT_NAME, MAX_NAME_BYTES};
#[cfg(feature = "fs")]
pub use prepare::prepare;
pub use prepare::{chunk_count_for_size, prepare_source, Prepared, MAX_CHUNK_COUNT};
pub use source::{MemorySource, Source, SourceStamp};

/// Empreinte SHA-256 brute (32 octets).
pub type Hash = [u8; 32];

/// Taille normative d'un chunk V1 (DOSSIER §6) : 256 Kio.
pub const CHUNK_SIZE: usize = 262_144;

/// [`CHUNK_SIZE`] en `u64`, pour les calculs d'offsets de fichier.
pub const CHUNK_SIZE_U64: u64 = CHUNK_SIZE as u64;

/// Longueur d'une empreinte SHA-256.
pub const HASH_LEN: usize = 32;

/// Préfixe de domaine de [`blob_id`] : ASCII `VQ3-BLOB` suivi d'un unique octet nul.
pub const BLOB_DOMAIN: &[u8; 9] = b"VQ3-BLOB\0";

/// Identité de contenu d'un chunk, indépendante de sa position (RECHERCHE_V3 §3.1) :
/// `SHA256("VQ3-BLOB\0" || u64be(len) || données)`.
///
/// À ne pas confondre avec une feuille Merkle V1, qui encode la position du chunk.
pub fn blob_id(data: &[u8]) -> Hash {
    let mut h = Sha256::new();
    h.update(BLOB_DOMAIN);
    // usize -> u64 ne peut pas perdre d'information sur les plateformes visées (≤ 64 bits).
    h.update((data.len() as u64).to_be_bytes());
    h.update(data);
    finalize(h)
}

/// SHA-256 d'un tampon en mémoire (utilitaire pour les appelants et les tests).
pub fn sha256(data: &[u8]) -> Hash {
    let mut h = Sha256::new();
    h.update(data);
    finalize(h)
}

/// Convertit la sortie générique de `sha2` en tableau fixe sans dépendre des conversions
/// de `hybrid-array`, dont l'API a changé entre versions.
pub(crate) fn finalize(h: Sha256) -> Hash {
    let mut out = [0u8; HASH_LEN];
    out.copy_from_slice(&h.finalize());
    out
}

/// Lit jusqu'à remplir `buf` ou atteindre la fin du flux ; retourne le nombre d'octets lus.
///
/// `Read::read_exact` ne dit pas combien d'octets ont été lus avant la fin de fichier :
/// on en a besoin pour distinguer un fichier raccourci d'une erreur d'E/S.
pub(crate) fn read_full<R: std::io::Read + ?Sized>(
    reader: &mut R,
    buf: &mut [u8],
) -> std::io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match reader.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(filled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blob_id_domain_and_length_prefix() {
        // Calcul indépendant de la formule, pour figer l'ordre des champs.
        let mut manual = Vec::new();
        manual.extend_from_slice(b"VQ3-BLOB\0");
        manual.extend_from_slice(&8u64.to_be_bytes());
        manual.extend_from_slice(b"VORQALUX");
        assert_eq!(blob_id(b"VORQALUX"), sha256(&manual));
        assert_ne!(blob_id(b""), sha256(b""));
    }

    #[test]
    fn sha256_known_vector() {
        assert_eq!(
            sha256(b"abc"),
            [
                0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae,
                0x22, 0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61,
                0xf2, 0x00, 0x15, 0xad
            ]
        );
    }
}
