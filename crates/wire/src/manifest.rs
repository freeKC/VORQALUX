//! Manifeste V1 de 256 octets (DOSSIER §6).
//!
//! | Offset | Taille | Champ |
//! |---|---:|---|
//! | 0 | 8 | ASCII « VORQALUX » |
//! | 8 | 1 | version = 1 |
//! | 9 | 1 | FEC = 1 (RaptorQ) |
//! | 10 | 2 | réservé = 0 |
//! | 12 | 8 | taille du fichier S |
//! | 20 | 4 | chunk_size = 262144 |
//! | 24 | 2 | T = 256 |
//! | 26 | 4 | C = max(1, ceil(S/262144)) |
//! | 30 | 32 | SHA-256 du fichier |
//! | 62 | 32 | racine Merkle VQ |
//! | 94 | 2 | N, longueur du nom en octets (0..128) |
//! | 96 | 128 | nom NFC UTF-8 complété de zéros |
//! | 224 | 32 | réservé = 0 |

use sha2::{Digest, Sha256};
use unicode_normalization::{is_nfc, UnicodeNormalization};

use crate::error::WireError;

/// Manifeste V1 validé.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ManifestV1 {
    pub file_size: u64,
    pub chunk_count: u32,
    pub file_sha256: [u8; 32],
    pub merkle_root: [u8; 32],
    pub name: String,
}

impl ManifestV1 {
    pub const CHUNK_SIZE: u32 = 262_144;
    pub const SYMBOL_SIZE: u16 = 256;
    pub const LEN: usize = 256;
    pub const MAGIC: [u8; 8] = *b"VORQALUX";
    pub const VERSION: u8 = 1;
    /// Identifiant FEC : RaptorQ RFC 6330.
    pub const FEC_RAPTORQ: u8 = 1;
    pub const MAX_NAME_LEN: usize = 128;
    /// block_id 0xffffffff est réservé aux paquets manifest/idle.
    pub const MAX_CHUNK_COUNT: u32 = 0xffff_fffe;
    /// Plus grande taille telle que C <= 0xfffffffe (environ 1 Pio).
    pub const MAX_FILE_SIZE: u64 = Self::MAX_CHUNK_COUNT as u64 * Self::CHUNK_SIZE as u64;

    /// C = max(1, ceil(S/262144)), refusé au-delà de 0xfffffffe.
    pub fn chunk_count_for(file_size: u64) -> Result<u32, WireError> {
        let c = file_size.div_ceil(u64::from(Self::CHUNK_SIZE)).max(1);
        u32::try_from(c)
            .ok()
            .filter(|&c| c <= Self::MAX_CHUNK_COUNT)
            .ok_or(WireError::FileTooLarge(file_size))
    }

    /// Construit le manifeste ; le nom est normalisé NFC et doit tenir en 128 octets UTF-8.
    pub fn new(
        file_size: u64,
        file_sha256: [u8; 32],
        merkle_root: [u8; 32],
        name: &str,
    ) -> Result<ManifestV1, WireError> {
        let chunk_count = Self::chunk_count_for(file_size)?;
        let name: String = name.nfc().collect();
        check_name(&name)?;
        Ok(ManifestV1 {
            file_size,
            chunk_count,
            file_sha256,
            merkle_root,
            name,
        })
    }

    /// Vérifie la cohérence des champs publics (utile s'ils ont été modifiés à la main).
    pub fn validate(&self) -> Result<(), WireError> {
        let expected = Self::chunk_count_for(self.file_size)?;
        if self.chunk_count != expected {
            return Err(WireError::ChunkCount {
                expected,
                got: self.chunk_count,
            });
        }
        check_name(&self.name)
    }

    /// Sérialise les 256 octets après validation.
    pub fn try_to_bytes(&self) -> Result<[u8; 256], WireError> {
        self.validate()?;
        let mut m = [0u8; 256];
        m[0..8].copy_from_slice(&Self::MAGIC);
        m[8] = Self::VERSION;
        m[9] = Self::FEC_RAPTORQ;
        m[12..20].copy_from_slice(&self.file_size.to_be_bytes());
        m[20..24].copy_from_slice(&Self::CHUNK_SIZE.to_be_bytes());
        m[24..26].copy_from_slice(&Self::SYMBOL_SIZE.to_be_bytes());
        m[26..30].copy_from_slice(&self.chunk_count.to_be_bytes());
        m[30..62].copy_from_slice(&self.file_sha256);
        m[62..94].copy_from_slice(&self.merkle_root);
        let name = self.name.as_bytes();
        // validate() garantit name.len() <= 128 : la conversion en u16 et la copie sont sûres.
        m[94..96].copy_from_slice(&(name.len() as u16).to_be_bytes());
        m[96..96 + name.len()].copy_from_slice(name);
        Ok(m)
    }

    /// Sérialise les 256 octets.
    ///
    /// # Panics
    /// Si les champs publics ont été rendus incohérents à la main ; variante faillible :
    /// [`ManifestV1::try_to_bytes`].
    pub fn to_bytes(&self) -> [u8; 256] {
        match self.try_to_bytes() {
            Ok(m) => m,
            Err(e) => panic!("ManifestV1 invalide : {e}"),
        }
    }

    /// Parseur strict : chaque champ fixe, réservés et bourrage nuls, C cohérent avec S,
    /// nom UTF-8 valide et NFC. Un manifeste accepté se resérialise octet pour octet.
    pub fn parse(bytes: &[u8; 256]) -> Result<ManifestV1, WireError> {
        if bytes[0..8] != Self::MAGIC {
            return Err(WireError::Magic);
        }
        if bytes[8] != Self::VERSION {
            return Err(WireError::Version {
                expected: Self::VERSION,
                got: bytes[8],
            });
        }
        if bytes[9] != Self::FEC_RAPTORQ {
            return Err(WireError::Fec(bytes[9]));
        }
        if let Some(offset) = (10..12).find(|&i| bytes[i] != 0) {
            return Err(WireError::Reserved { offset });
        }
        let file_size = u64::from_be_bytes(array(&bytes[12..20]));
        let chunk_size = u32::from_be_bytes(array(&bytes[20..24]));
        if chunk_size != Self::CHUNK_SIZE {
            return Err(WireError::ChunkSize(chunk_size));
        }
        let symbol_size = u16::from_be_bytes(array(&bytes[24..26]));
        if symbol_size != Self::SYMBOL_SIZE {
            return Err(WireError::SymbolSize(symbol_size));
        }
        let chunk_count = u32::from_be_bytes(array(&bytes[26..30]));
        let expected = Self::chunk_count_for(file_size)?;
        if chunk_count != expected {
            return Err(WireError::ChunkCount {
                expected,
                got: chunk_count,
            });
        }
        let file_sha256: [u8; 32] = array(&bytes[30..62]);
        let merkle_root: [u8; 32] = array(&bytes[62..94]);
        let name_len = usize::from(u16::from_be_bytes(array(&bytes[94..96])));
        if name_len > Self::MAX_NAME_LEN {
            return Err(WireError::NameTooLong(name_len));
        }
        let name_end = 96 + name_len;
        if bytes[name_end..224].iter().any(|&b| b != 0) {
            return Err(WireError::Padding);
        }
        if let Some(offset) = (224..256).find(|&i| bytes[i] != 0) {
            return Err(WireError::Reserved { offset });
        }
        let name = std::str::from_utf8(&bytes[96..name_end]).map_err(|_| WireError::NameUtf8)?;
        check_name(name)?;
        Ok(ManifestV1 {
            file_size,
            chunk_count,
            file_sha256,
            merkle_root,
            name: name.to_owned(),
        })
    }

    /// Comme [`ManifestV1::parse`] pour un tampon de longueur quelconque.
    pub fn parse_slice(bytes: &[u8]) -> Result<ManifestV1, WireError> {
        let bytes: &[u8; 256] = bytes.try_into().map_err(|_| WireError::Length {
            expected: Self::LEN,
            got: bytes.len(),
        })?;
        Self::parse(bytes)
    }

    /// manifest_id = SHA-256 des 256 octets.
    ///
    /// # Panics
    /// Comme [`ManifestV1::to_bytes`].
    pub fn id(&self) -> [u8; 32] {
        Sha256::digest(self.to_bytes()).into()
    }

    /// manifest_tag = 8 premiers octets de manifest_id.
    pub fn tag(&self) -> [u8; 8] {
        let id = self.id();
        let mut tag = [0u8; 8];
        tag.copy_from_slice(&id[..8]);
        tag
    }

    /// d = ceil(log2(C)) ; 0 pour C = 1.
    pub fn merkle_depth(&self) -> u32 {
        if self.chunk_count <= 1 {
            0
        } else {
            u32::BITS - (self.chunk_count - 1).leading_zeros()
        }
    }

    /// F = 262144 + 32·d, identique pour tous les blocs.
    pub fn record_len(&self) -> u64 {
        u64::from(Self::CHUNK_SIZE) + 32 * u64::from(self.merkle_depth())
    }

    /// K = ceil(F/256).
    pub fn symbols_per_block(&self) -> u32 {
        // F <= 262144 + 32·32 : K tient largement dans un u32.
        self.record_len().div_ceil(u64::from(Self::SYMBOL_SIZE)) as u32
    }

    /// Longueur réelle du chunk `index` ; `None` hors de 0..C ou si les champs sont incohérents.
    pub fn chunk_len(&self, index: u32) -> Option<u32> {
        if index >= self.chunk_count {
            return None;
        }
        let chunk = u64::from(Self::CHUNK_SIZE);
        let start = u64::from(index).checked_mul(chunk)?;
        let remaining = self.file_size.checked_sub(start)?;
        if index + 1 < self.chunk_count {
            // Un chunk intermédiaire est toujours plein ; sinon les champs sont incohérents.
            return (remaining > chunk).then_some(Self::CHUNK_SIZE);
        }
        u32::try_from(remaining)
            .ok()
            .filter(|&len| len <= Self::CHUNK_SIZE)
    }
}

/// Règles du nom : <= 128 octets UTF-8, NFC, sans NUL. Le NUL est refusé (écart assumé à
/// l'oracle, qui ne le teste pas) parce qu'il rendrait la frontière nom/bourrage ambiguë : en
/// augmentant N, « a.bin » deviendrait « a.bin » suivi de NUL, un autre manifeste valide. Aucun système de
/// fichiers n'admet NUL dans un nom.
fn check_name(name: &str) -> Result<(), WireError> {
    if name.len() > ManifestV1::MAX_NAME_LEN {
        return Err(WireError::NameTooLong(name.len()));
    }
    if name.contains('\0') {
        return Err(WireError::NameNul);
    }
    if !is_nfc(name) {
        return Err(WireError::NameNotNfc);
    }
    Ok(())
}

/// Copie d'une tranche de longueur constante (offsets fixes du format) vers un tableau.
fn array<const N: usize>(slice: &[u8]) -> [u8; N] {
    let mut out = [0u8; N];
    out.copy_from_slice(slice);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(size: u64) -> ManifestV1 {
        ManifestV1::new(size, [1; 32], [2; 32], "a.bin").expect("valide")
    }

    #[test]
    fn chunk_count_and_derived_sizes() {
        assert_eq!(ManifestV1::chunk_count_for(0), Ok(1));
        assert_eq!(ManifestV1::chunk_count_for(1), Ok(1));
        assert_eq!(ManifestV1::chunk_count_for(262_144), Ok(1));
        assert_eq!(ManifestV1::chunk_count_for(262_145), Ok(2));
        assert_eq!(
            ManifestV1::chunk_count_for(ManifestV1::MAX_FILE_SIZE),
            Ok(0xffff_fffe)
        );
        assert_eq!(
            ManifestV1::chunk_count_for(ManifestV1::MAX_FILE_SIZE + 1),
            Err(WireError::FileTooLarge(ManifestV1::MAX_FILE_SIZE + 1))
        );
        assert_eq!(
            ManifestV1::chunk_count_for(u64::MAX),
            Err(WireError::FileTooLarge(u64::MAX))
        );

        let m = manifest(0);
        assert_eq!(
            (m.merkle_depth(), m.record_len(), m.symbols_per_block()),
            (0, 262_144, 1024)
        );
        assert_eq!(m.chunk_len(0), Some(0));
        assert_eq!(m.chunk_len(1), None);

        let m = manifest(2 * 262_144 + 3);
        assert_eq!(m.chunk_count, 3);
        assert_eq!(
            (m.merkle_depth(), m.record_len(), m.symbols_per_block()),
            (2, 262_208, 1025)
        );
        assert_eq!(m.chunk_len(0), Some(262_144));
        assert_eq!(m.chunk_len(1), Some(262_144));
        assert_eq!(m.chunk_len(2), Some(3));
        assert_eq!(m.chunk_len(3), None);

        // 10 Gio : 40960 chunks, d = 16, preuve de 512 octets (DOSSIER §6).
        let m = manifest(10 << 30);
        assert_eq!(
            (m.chunk_count, m.merkle_depth(), m.record_len()),
            (40_960, 16, 262_656)
        );
        assert_eq!(m.symbols_per_block(), 1026);

        let m = manifest(ManifestV1::MAX_FILE_SIZE);
        assert_eq!(m.merkle_depth(), 32);
        assert_eq!(m.chunk_len(0xffff_fffd), Some(262_144));
    }

    #[test]
    fn name_is_normalized_and_bounded() {
        let m = ManifestV1::new(1, [0; 32], [0; 32], "e\u{301}t\u{301}e.txt").expect("valide");
        // « é » se recompose ; « t » + accent aigu n'a pas de forme précomposée.
        assert_eq!(m.name, "\u{e9}t\u{301}e.txt");
        assert!(is_nfc(&m.name));
        assert!(ManifestV1::new(1, [0; 32], [0; 32], &"a".repeat(128)).is_ok());
        assert_eq!(
            ManifestV1::new(1, [0; 32], [0; 32], &"a".repeat(129)),
            Err(WireError::NameTooLong(129))
        );
        // 43 x 3 octets = 129 octets UTF-8 pour 43 caractères.
        assert_eq!(
            ManifestV1::new(1, [0; 32], [0; 32], &"\u{20ac}".repeat(43)),
            Err(WireError::NameTooLong(129))
        );
    }

    #[test]
    fn inconsistent_fields_are_refused() {
        let mut m = manifest(5);
        m.chunk_count = 2;
        assert_eq!(
            m.try_to_bytes(),
            Err(WireError::ChunkCount {
                expected: 1,
                got: 2
            })
        );
        assert_eq!(m.chunk_len(0), None);
        let mut m = manifest(5);
        m.name = "e\u{301}".into();
        assert_eq!(m.try_to_bytes(), Err(WireError::NameNotNfc));
        assert_eq!(
            ManifestV1::new(1, [0; 32], [0; 32], "a\0b"),
            Err(WireError::NameNul)
        );
        let mut bytes = manifest(5).to_bytes();
        bytes[95] += 1;
        assert_eq!(ManifestV1::parse(&bytes), Err(WireError::NameNul));
    }
}
