//! Erreurs typées de la crate.

use std::io;

/// Nature d'une divergence détectée entre le fichier source et l'état mémorisé par `prepare`.
///
/// DOSSIER §6 impose d'arrêter et de signaler toute divergence : chaque cas est distingué
/// pour que l'interface puisse expliquer précisément ce qui a changé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceChange {
    /// La taille du fichier ne correspond plus.
    Size {
        /// Taille mémorisée.
        expected: u64,
        /// Taille observée.
        actual: u64,
    },
    /// La date de dernière modification a changé.
    ModifiedTime,
    /// Le fichier s'est terminé avant la fin attendue du chunk.
    Truncated {
        /// Index du chunk lu.
        index: u32,
    },
    /// Des octets existent au-delà de la taille mémorisée.
    Grown,
    /// Le contenu relu du chunk ne redonne pas la feuille Merkle calculée par `prepare`.
    ChunkContent {
        /// Index du chunk lu.
        index: u32,
    },
}

impl std::fmt::Display for SourceChange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SourceChange::Size { expected, actual } => {
                write!(f, "taille {actual} octets au lieu de {expected}")
            }
            SourceChange::ModifiedTime => write!(f, "date de modification différente"),
            SourceChange::Truncated { index } => write!(f, "chunk {index} tronqué"),
            SourceChange::Grown => write!(f, "octets en trop après la fin attendue"),
            SourceChange::ChunkContent { index } => {
                write!(f, "contenu du chunk {index} différent de la préparation")
            }
        }
    }
}

/// Erreur de la crate `vq-content`.
#[derive(Debug, thiserror::Error)]
pub enum ContentError {
    /// Erreur d'entrée/sortie sous-jacente.
    #[error("erreur d'entrée/sortie : {0}")]
    Io(#[from] io::Error),

    /// Préparation interrompue à la demande de l'appelant.
    #[error("opération annulée")]
    Cancelled,

    /// Le chemin ne désigne pas un fichier régulier.
    #[error("le chemin ne désigne pas un fichier régulier")]
    NotAFile,

    /// Le fichier dépasse la limite protocolaire (C ≤ 0xfffffffe chunks).
    #[error("fichier trop grand pour le protocole V1 : {size} octets")]
    FileTooLarge {
        /// Taille du fichier.
        size: u64,
    },

    /// Allocation de l'arbre Merkle impossible.
    #[error("mémoire insuffisante pour l'arbre Merkle ({chunk_count} chunks)")]
    OutOfMemory {
        /// Nombre de chunks demandé.
        chunk_count: u32,
    },

    /// Le fichier source a changé depuis `prepare`.
    #[error("le fichier source a changé depuis la préparation : {0}")]
    SourceChanged(SourceChange),

    /// Index de chunk hors limites.
    #[error("index de chunk {index} hors limites (borne {bound})")]
    IndexOutOfRange {
        /// Index demandé.
        index: u64,
        /// Borne exclusive.
        bound: u64,
    },

    /// Profondeur Merkle invalide (> 32).
    #[error("profondeur Merkle invalide : {0}")]
    InvalidDepth(u32),

    /// Longueur réelle de chunk invalide (> 262144).
    #[error("longueur de chunk invalide : {0}")]
    InvalidChunkLength(u64),

    /// Longueur de record différente de F = 262144 + 32·d.
    #[error("longueur de record {actual} au lieu de {expected}")]
    RecordLength {
        /// Longueur attendue.
        expected: usize,
        /// Longueur reçue.
        actual: usize,
    },

    /// Octet non nul dans le bourrage entre la longueur réelle et 262144.
    #[error("bourrage non nul à l'offset {offset} du record")]
    NonZeroPadding {
        /// Offset dans le record.
        offset: usize,
    },

    /// La preuve Merkle ne mène pas à la racine attendue.
    #[error("preuve Merkle invalide")]
    ProofMismatch,

    /// Chunk vide fourni au constructeur de catalogue (interdit par D1).
    #[error("chunk vide interdit dans un catalogue D1")]
    EmptyChunk,

    /// Paramètre invalide fourni par l'appelant.
    #[error("paramètre invalide : {0}")]
    InvalidParameter(&'static str),

    /// En-tête de catalogue D1 invalide (magic).
    #[error("en-tête de catalogue D1 invalide")]
    CatalogHeader,

    /// Nombre d'entrées supérieur au plafond fourni par l'appelant.
    #[error("catalogue D1 : {count} entrées, plafond {max}")]
    CatalogTooManyEntries {
        /// Nombre annoncé.
        count: u64,
        /// Plafond.
        max: u64,
    },

    /// Le nombre d'entrées annoncé est incompatible avec la taille totale (chaque entrée ≥ 1 octet).
    #[error("catalogue D1 : {count} entrées pour {size} octets")]
    CatalogCountExceedsSize {
        /// Nombre annoncé.
        count: u64,
        /// Taille totale annoncée.
        size: u64,
    },

    /// Catalogue tronqué.
    #[error("catalogue D1 tronqué")]
    CatalogTruncated,

    /// Octets après la dernière entrée.
    #[error("catalogue D1 : octets en trop après la dernière entrée")]
    CatalogTrailingData,

    /// Longueur totale du catalogue incohérente avec son en-tête.
    #[error("catalogue D1 : longueur {actual} octets au lieu de {expected}")]
    CatalogLength {
        /// Longueur attendue.
        expected: u64,
        /// Longueur reçue.
        actual: u64,
    },

    /// Offset d'entrée non contigu.
    #[error("catalogue D1 : entrée {index} à l'offset {found} au lieu de {expected}")]
    CatalogOffset {
        /// Index de l'entrée.
        index: u64,
        /// Offset attendu.
        expected: u64,
        /// Offset lu.
        found: u64,
    },

    /// Entrée de longueur nulle.
    #[error("catalogue D1 : entrée {index} de longueur nulle")]
    CatalogZeroLength {
        /// Index de l'entrée.
        index: u64,
    },

    /// Entrée dépassant la taille totale annoncée (ou débordement u64).
    #[error("catalogue D1 : entrée {index} dépasse la taille totale")]
    CatalogOverflow {
        /// Index de l'entrée.
        index: u64,
    },

    /// Somme des longueurs différente de la taille totale.
    #[error("catalogue D1 : couverture {covered} octets au lieu de {size}")]
    CatalogCoverage {
        /// Octets couverts par les entrées.
        covered: u64,
        /// Taille totale annoncée.
        size: u64,
    },

    /// Erreur interne de la bibliothèque FastCDC.
    #[error("segmentation FastCDC : {0}")]
    Cdc(String),
}
