//! Erreurs typées du récepteur.

use std::io;

/// Erreur d'une opération du récepteur. Aucune n'est produite par le contenu d'un paquet :
/// les paquets invalides, conflits et symboles corrompus sont des issues
/// ([`crate::IngestOutcome`]) et des compteurs, jamais des erreurs ni des paniques.
#[derive(Debug, thiserror::Error)]
pub enum RxError {
    #[error("entrée/sortie ({context}) : {source}")]
    Io {
        context: &'static str,
        #[source]
        source: io::Error,
    },
    #[error("limites invalides : {0}")]
    InvalidLimits(&'static str),
    #[error("manifeste inconnu ou non en attente de confirmation")]
    UnknownManifest,
    #[error("aucune session active")]
    NoActiveSession,
    #[error("collision de tag : les sessions de ce tag sont suspendues")]
    TagCollision,
    #[error("fichier de {size} octets au-delà de la limite configurée ({limit} octets)")]
    FileTooLarge { size: u64, limit: u64 },
    #[error("espace insuffisant : {needed} octets nécessaires, budget {budget} octets")]
    InsufficientStorage { needed: u64, budget: u64 },
    #[error("transfert incomplet : {verified}/{total} chunks vérifiés")]
    NotComplete { verified: u32, total: u32 },
    #[error("SHA-256 du fichier reconstruit différent de celui du manifeste")]
    FinalHashMismatch,
    #[error("mémoire insuffisante pour l'état de {chunks} chunks")]
    OutOfMemory { chunks: u32 },
    #[error("session persistée corrompue : {0}")]
    Corrupt(String),
    #[error("session suspendue : {0}")]
    Suspended(String),
}

/// Ajoute un contexte statique à une erreur d'E/S.
pub(crate) trait IoContext<T> {
    fn ctx(self, context: &'static str) -> Result<T, RxError>;
}

impl<T> IoContext<T> for io::Result<T> {
    fn ctx(self, context: &'static str) -> Result<T, RxError> {
        self.map_err(|source| RxError::Io { context, source })
    }
}
