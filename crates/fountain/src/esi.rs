//! Frontière entre l'ESI 24 bits du fil VORQALUX et le `PayloadId` de la crate `raptorq`.
//!
//! Sur le fil, l'ESI est un entier non signé de 24 bits (big-endian) ; le bloc est désigné par
//! `block_id` du paquet VORQALUX, **pas** par le SBN RaptorQ. Côté `raptorq`, un `PayloadId`
//! regroupe SBN (8 bits) et ESI (24 bits) comme le FEC Payload ID de RFC 6330 §3.2. Puisque
//! chaque record est un objet à un seul bloc source, le SBN vaut toujours 0 et n'est jamais
//! transmis. `PayloadId::new` panique pour ESI >= 2^24 : toute conversion passe donc par ici.

use raptorq::PayloadId;

use crate::{FountainError, ESI_LIMIT, SOURCE_BLOCK_NUMBER};

/// Valide un ESI venu de l'extérieur (fil, disque, ordonnanceur).
pub fn validate(esi: u32) -> Result<u32, FountainError> {
    if esi < ESI_LIMIT {
        Ok(esi)
    } else {
        Err(FountainError::EsiOutOfRange(esi))
    }
}

/// ESI du fil -> `PayloadId` RaptorQ (SBN = 0).
pub fn to_payload_id(esi: u32) -> Result<PayloadId, FountainError> {
    let esi = validate(esi)?;
    Ok(PayloadId::new(SOURCE_BLOCK_NUMBER, esi))
}

/// `PayloadId` RaptorQ -> ESI du fil ; refuse tout SBN différent de 0.
pub fn from_payload_id(id: &PayloadId) -> Result<u32, FountainError> {
    if id.source_block_number() != SOURCE_BLOCK_NUMBER {
        return Err(FountainError::UnexpectedSourceBlock(
            id.source_block_number(),
        ));
    }
    validate(id.encoding_symbol_id())
}

/// Décode les 3 octets big-endian du fil ; toujours valide par construction.
pub fn from_be_bytes(bytes: [u8; 3]) -> u32 {
    (u32::from(bytes[0]) << 16) | (u32::from(bytes[1]) << 8) | u32::from(bytes[2])
}

/// Encode un ESI sur 3 octets big-endian ; refuse un ESI hors domaine plutôt que de le tronquer.
pub fn to_be_bytes(esi: u32) -> Result<[u8; 3], FountainError> {
    let esi = validate(esi)?;
    let b = esi.to_be_bytes();
    Ok([b[1], b[2], b[3]])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MAX_ESI;

    #[test]
    fn payload_id_round_trip() {
        for esi in [0, 1, 1023, 1024, 0x12_3456, MAX_ESI] {
            let id = to_payload_id(esi).unwrap();
            assert_eq!(id.source_block_number(), 0);
            assert_eq!(id.encoding_symbol_id(), esi);
            assert_eq!(from_payload_id(&id).unwrap(), esi);
            // Forme 4 octets RFC 6330 §3.2 : SBN puis ESI big-endian.
            let ser = id.serialize();
            assert_eq!(ser[0], 0);
            assert_eq!(from_be_bytes([ser[1], ser[2], ser[3]]), esi);
            assert_eq!(to_be_bytes(esi).unwrap(), [ser[1], ser[2], ser[3]]);
        }
    }

    #[test]
    fn rejects_out_of_range() {
        assert_eq!(
            validate(1 << 24),
            Err(FountainError::EsiOutOfRange(1 << 24))
        );
        assert_eq!(
            to_payload_id(u32::MAX),
            Err(FountainError::EsiOutOfRange(u32::MAX))
        );
        assert!(to_be_bytes(1 << 24).is_err());
        let foreign = PayloadId::deserialize(&[3, 0, 0, 7]);
        assert_eq!(
            from_payload_id(&foreign),
            Err(FountainError::UnexpectedSourceBlock(3))
        );
    }
}
