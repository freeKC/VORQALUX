//! Erreurs typées de l'adaptateur.

use thiserror::Error;

/// Erreurs de paramétrage ou d'adressage. Aucune ne dépend du contenu des symboles :
/// l'échec d'un décodage n'est pas une erreur mais un état ([`crate::DecodeStatus`]).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FountainError {
    /// F = 0 : RaptorQ exige au moins un symbole source.
    #[error("longueur de record nulle : au moins un symbole source est requis")]
    EmptyRecord,

    /// F doit être multiple de Al = 4 (contrat §3.3 ; F = 262144 + 32*d l'est toujours).
    #[error("longueur de record {0} non multiple de l'alignement Al=4")]
    UnalignedRecord(u64),

    /// K = ceil(F/T) dépasse K'max : impossible avec un seul bloc source.
    #[error("record de {len} octets : K={k} dépasse K'max={max} (un seul bloc source)")]
    RecordTooLarge { len: u64, k: u64, max: u32 },

    /// ESI hors du domaine 24 bits du fil.
    #[error("ESI {0:#x} hors du domaine 24 bits")]
    EsiOutOfRange(u32),

    /// Identifiant de paquet portant un autre bloc source que SBN = 0.
    #[error("SBN {0} inattendu : seul SBN=0 est admis (Z=1)")]
    UnexpectedSourceBlock(u8),

    /// Plan d'encodage calculé pour un autre K que celui du record.
    #[error("plan d'encodage prévu pour K={plan_k}, record à K={block_k}")]
    PlanMismatch { plan_k: u32, block_k: u32 },

    /// La crate `raptorq` produirait un découpage différent de Z=1, N=1, T=256, Al=4.
    #[error("mapping raptorq inattendu : {0}")]
    UnexpectedMapping(&'static str),
}
