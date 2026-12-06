//! Paramètres RaptorQ d'un record : construction explicite de l'OTI et contrôle du mapping.

use raptorq::{extended_source_block_symbols, partition, ObjectTransmissionInformation};

use crate::{FountainError, MAX_RECORD_LEN, MAX_SOURCE_SYMBOLS, SYMBOL_ALIGNMENT, SYMBOL_SIZE};

/// Paramètres d'un objet RaptorQ « record » : F octets, T = 256, Z = 1, N = 1, Al = 4.
///
/// K (symboles sources, ESI 0..K-1) et K' (taille étendue de RFC 6330 §5.3.1, utilisée
/// seulement à l'intérieur du codeur) sont conservés séparément : seul K apparaît sur le fil,
/// les symboles de bourrage K..K'-1 ne sont jamais transmis et l'ESI K est déjà une réparation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockParams {
    record_len: u64,
    k: u32,
    k_prime: u32,
}

impl BlockParams {
    /// Valide F et vérifie que `raptorq` le découperait exactement en un bloc de K symboles.
    pub fn new(record_len: u64) -> Result<BlockParams, FountainError> {
        if record_len == 0 {
            return Err(FountainError::EmptyRecord);
        }
        if record_len % u64::from(SYMBOL_ALIGNMENT) != 0 {
            return Err(FountainError::UnalignedRecord(record_len));
        }
        let k64 = record_len.div_ceil(SYMBOL_SIZE as u64);
        if record_len > MAX_RECORD_LEN || k64 > u64::from(MAX_SOURCE_SYMBOLS) {
            return Err(FountainError::RecordTooLarge {
                len: record_len,
                k: k64,
                max: MAX_SOURCE_SYMBOLS,
            });
        }
        // k64 <= 56403 vient d'être vérifié : la conversion ne peut pas échouer, mais on reste
        // dans le style « jamais de cast silencieux » pour les longueurs externes.
        let k = u32::try_from(k64).map_err(|_| FountainError::RecordTooLarge {
            len: record_len,
            k: k64,
            max: MAX_SOURCE_SYMBOLS,
        })?;
        let k_prime = extended_source_block_symbols(k);
        if k_prime < k {
            return Err(FountainError::UnexpectedMapping("K' < K"));
        }
        let params = BlockParams {
            record_len,
            k,
            k_prime,
        };
        params.check_mapping()?;
        Ok(params)
    }

    /// Reconstruit l'OTI à partir des paramètres et vérifie, avec les fonctions mêmes de
    /// `raptorq`, que l'objet donnerait bien Z = 1 bloc de K symboles, N = 1, T = 256, Al = 4.
    /// L'OTI n'est pas choisi par `raptorq` (pas d'`EncoderBuilder` ni de `with_defaults`) :
    /// ses heuristiques choisiraient d'autres T/Al/N.
    fn check_mapping(&self) -> Result<(), FountainError> {
        let oti = self.oti();
        if oti.transfer_length() != self.record_len {
            return Err(FountainError::UnexpectedMapping(
                "F de l'OTI différent du record",
            ));
        }
        if usize::from(oti.symbol_size()) != SYMBOL_SIZE {
            return Err(FountainError::UnexpectedMapping("T différent de 256"));
        }
        if oti.source_blocks() != 1 {
            return Err(FountainError::UnexpectedMapping("Z différent de 1"));
        }
        if oti.sub_blocks() != 1 {
            return Err(FountainError::UnexpectedMapping("N différent de 1"));
        }
        if oti.symbol_alignment() != SYMBOL_ALIGNMENT {
            return Err(FountainError::UnexpectedMapping("Al différent de 4"));
        }
        // Partition RFC 6330 §4.4.1.2 de Kt symboles en Z blocs : (KL, KS, ZL, ZS).
        // Avec Z = 1 on doit obtenir un unique bloc « court » de K symboles.
        let kt = self.record_len.div_ceil(u64::from(oti.symbol_size()));
        if kt != u64::from(self.k) {
            return Err(FountainError::UnexpectedMapping("Kt différent de K"));
        }
        let (kl, ks, zl, zs) = partition(self.k, u32::from(oti.source_blocks()));
        if (kl, ks, zl, zs) != (self.k, self.k, 0, 1) {
            return Err(FountainError::UnexpectedMapping(
                "partition en blocs sources différente de Z=1",
            ));
        }
        // La forme sérialisée (12 octets, RFC 6330 §3.3.2-3) doit être stable.
        if ObjectTransmissionInformation::deserialize(&oti.serialize()) != oti {
            return Err(FountainError::UnexpectedMapping(
                "OTI non stable à la sérialisation",
            ));
        }
        Ok(())
    }

    /// OTI explicite : F, T = 256, Z = 1, N = 1, Al = 4.
    ///
    /// Les préconditions de `ObjectTransmissionInformation::new` (qui panique sinon :
    /// F <= 942574504275, T multiple de Al, K <= K'max) sont garanties par [`BlockParams::new`].
    pub fn oti(&self) -> ObjectTransmissionInformation {
        ObjectTransmissionInformation::new(
            self.record_len,
            SYMBOL_SIZE as u16,
            1,
            1,
            SYMBOL_ALIGNMENT,
        )
    }

    /// Longueur F du record en octets.
    pub fn record_len(&self) -> u64 {
        self.record_len
    }

    /// K : nombre de symboles sources (ESI 0..K-1).
    pub fn k(&self) -> u32 {
        self.k
    }

    /// K' : taille étendue interne (RFC 6330 table 2). Jamais transmise ni comptée sur le fil.
    pub fn k_prime(&self) -> u32 {
        self.k_prime
    }

    /// Longueur du bloc source bourré de zéros : K*T octets.
    pub fn padded_len(&self) -> usize {
        // K <= 56403 donc K*256 < 2^24 : pas de débordement possible, même sur 32 bits.
        self.k as usize * SYMBOL_SIZE
    }

    /// Vrai si l'ESI désigne un symbole source (copie exacte d'une tranche du record).
    pub fn is_source(&self, esi: u32) -> bool {
        esi < self.k
    }

    /// Longueur F en `usize` (bornée par K'max*T, donc toujours représentable).
    pub(crate) fn record_len_usize(&self) -> usize {
        // record_len <= MAX_RECORD_LEN < 2^24.
        self.record_len as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_records() {
        let p = BlockParams::new(262_144).unwrap();
        assert_eq!((p.k(), p.k_prime(), p.padded_len()), (1024, 1032, 262_144));
        let p = BlockParams::new(262_144 + 32 * 16).unwrap();
        assert_eq!(
            (p.k(), p.k_prime(), p.padded_len()),
            (1026, 1032, 1026 * 256)
        );
        // d = 32 : borne du protocole (C <= 0xfffffffe).
        let p = BlockParams::new(262_144 + 32 * 32).unwrap();
        assert_eq!(p.k(), 1028);
    }

    #[test]
    fn rejects_invalid_lengths() {
        assert_eq!(BlockParams::new(0), Err(FountainError::EmptyRecord));
        assert_eq!(
            BlockParams::new(1001),
            Err(FountainError::UnalignedRecord(1001))
        );
        assert!(matches!(
            BlockParams::new(MAX_RECORD_LEN + 4),
            Err(FountainError::RecordTooLarge { .. })
        ));
        assert!(matches!(
            BlockParams::new(u64::MAX - 3),
            Err(FountainError::RecordTooLarge { .. })
        ));
        assert!(BlockParams::new(MAX_RECORD_LEN).is_ok());
    }

    #[test]
    fn oti_is_explicit() {
        let p = BlockParams::new(1000).unwrap();
        let oti = p.oti();
        assert_eq!(oti.transfer_length(), 1000);
        assert_eq!(oti.symbol_size(), 256);
        assert_eq!(oti.source_blocks(), 1);
        assert_eq!(oti.sub_blocks(), 1);
        assert_eq!(oti.symbol_alignment(), 4);
        // Forme sérialisée RFC 6330 §3.3.2/3.3.3 : F sur 40 bits, réservé, T, Z, N, Al.
        assert_eq!(
            oti.serialize(),
            [0, 0, 0, 0x03, 0xe8, 0, 0x01, 0x00, 1, 0, 1, 4]
        );
        assert_eq!(p.k(), 4);
        assert_eq!(p.k_prime(), 10);
    }
}
