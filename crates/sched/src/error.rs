//! Erreurs typées de l'ordonnanceur et de la session d'émission.

use vq_content::{ContentError, SourceChange};
use vq_fountain::FountainError;
use vq_wire::WireError;

/// Erreur de paramétrage d'une politique ou de restauration d'un état sérialisé.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SchedError {
    /// C doit être compris entre 1 et 0xfffffffe (block_id 0xffffffff réservé).
    #[error("nombre de blocs C={0} invalide (1..=0xfffffffe)")]
    ChunkCount(u32),
    /// K doit être non nul et représentable comme ESI.
    #[error("nombre de symboles sources K={0} invalide")]
    SourceSymbols(u32),
    /// Borne d'ESI au-delà du domaine 24 bits du fil.
    #[error("borne d'ESI {0:#x} au-delà de 0xffffff")]
    EsiLimit(u32),
    /// Même la visite e=0 de la voie D ne tient pas sous la borne d'ESI : aucun ordre valide.
    #[error("plage de réparation e=0 hors du domaine d'ESI (K={k}, R={r}, borne {limit:#x})")]
    EsiSpace { k: u32, r: u32, limit: u32 },
    /// Fenêtre d'entrelacement nulle.
    #[error("fenêtre d'entrelacement nulle")]
    Window,
    /// État sérialisé illisible ou incohérent.
    #[error("état d'ordonnanceur invalide : {0}")]
    State(&'static str),
    /// État sérialisé produit par une autre politique ou d'autres paramètres.
    #[error("état d'ordonnanceur d'une autre politique ou d'autres paramètres")]
    StateMismatch,
}

/// Erreur de la session d'émission et de l'horloge de présentation.
#[derive(Debug, thiserror::Error)]
pub enum TxError {
    #[error("entrée/sortie : {0}")]
    Io(#[from] std::io::Error),
    /// Le chemin ne désigne pas un fichier ordinaire.
    #[error("le chemin ne désigne pas un fichier ordinaire")]
    NotAFile,
    /// Le fichier source a changé depuis la préparation : l'émission doit s'arrêter, sinon
    /// tous les récepteurs recevraient des records dont la preuve Merkle échoue.
    #[error("fichier source modifié pendant l'émission : {0}")]
    SourceChanged(SourceChange),
    /// Préparation annulée par l'appelant.
    #[error("préparation annulée")]
    Cancelled,
    #[error("contenu : {0}")]
    Content(ContentError),
    #[error("format filaire : {0}")]
    Wire(#[from] WireError),
    #[error("RaptorQ : {0}")]
    Fountain(#[from] FountainError),
    #[error("ordonnanceur : {0}")]
    Sched(#[from] SchedError),
    /// Incohérence entre la préparation et le manifeste (ne devrait jamais arriver).
    #[error("incohérence interne : {0}")]
    Inconsistent(&'static str),
    /// Configuration refusée.
    #[error("configuration invalide : {0}")]
    Config(&'static str),
    /// Compteur de présentation en recul : l'appelant doit fournir un compteur monotone.
    #[error("présentation {got} antérieure à la précédente ({last})")]
    PresentationOrder { last: u64, got: u64 },
    /// Session arrêtée par une erreur antérieure (fichier modifié, E/S…) : on ne reprend
    /// jamais silencieusement après une divergence.
    #[error("session arrêtée après une erreur antérieure : {0}")]
    Halted(String),
    /// Thread de pré-calcul arrêté de façon inattendue.
    #[error("thread de pré-calcul arrêté")]
    WorkerGone,
    /// Profil rapide FF1 (ADR 0012, lot L4) : format ou charge de bloc refusés.
    #[error("profil rapide FF1 : {0}")]
    Fast(String),
}

impl From<ContentError> for TxError {
    fn from(e: ContentError) -> Self {
        // Les cas qui exigent une réaction précise de l'interface sont remontés à plat.
        match e {
            ContentError::SourceChanged(c) => TxError::SourceChanged(c),
            ContentError::Cancelled => TxError::Cancelled,
            ContentError::NotAFile => TxError::NotAFile,
            ContentError::Io(io) => TxError::Io(io),
            other => TxError::Content(other),
        }
    }
}
