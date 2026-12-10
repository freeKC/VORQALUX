//! Erreurs du cœur natif et leur traduction en exceptions Java.
//!
//! Chaque message commence par un code stable entre crochets (`[FILE_TOO_LARGE] …`) que
//! l'application peut tester sans analyser le texte français qui suit.

use std::io;
use std::path::PathBuf;

use vq_rx::RxError;

/// Classe d'exception Java levée pour une erreur (voir `jni_api`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JavaException {
    /// `java.lang.IllegalArgumentException` : argument ou configuration invalide.
    IllegalArgument,
    /// `java.lang.IllegalStateException` : opération impossible dans l'état courant.
    IllegalState,
    /// `java.io.IOException` : erreur d'entrée/sortie du stockage.
    Io,
    /// `java.lang.RuntimeException` : erreur interne (panique rattrapée, échec JNI).
    Runtime,
}

/// Erreur d'une opération du cœur natif.
#[derive(Debug, thiserror::Error)]
pub enum FfiError {
    #[error("[INVALID_ARGUMENT] {0}")]
    InvalidArgument(String),
    #[error("[INVALID_STATE] {0}")]
    InvalidState(String),
    #[error("[INVALID_HANDLE] handle natif inconnu ou déjà détruit")]
    InvalidHandle,
    #[error("[CLOSED] session native fermée")]
    Closed,
    #[error("[STORE_IN_USE] le magasin {0} est déjà ouvert par un autre handle")]
    StoreInUse(PathBuf),
    #[error("[IO] {context} : {source}")]
    Io {
        context: String,
        #[source]
        source: io::Error,
    },
    #[error("[{code}] {source}")]
    Rx {
        code: &'static str,
        #[source]
        source: RxError,
    },
    #[error("[INTERNAL] {0}")]
    Internal(String),
    #[error("[JNI] {0}")]
    Jni(String),
}

impl FfiError {
    /// Code stable (le contenu des crochets du message).
    pub fn code(&self) -> &'static str {
        match self {
            FfiError::InvalidArgument(_) => "INVALID_ARGUMENT",
            FfiError::InvalidState(_) => "INVALID_STATE",
            FfiError::InvalidHandle => "INVALID_HANDLE",
            FfiError::Closed => "CLOSED",
            FfiError::StoreInUse(_) => "STORE_IN_USE",
            FfiError::Io { .. } => "IO",
            FfiError::Rx { code, .. } => code,
            FfiError::Internal(_) => "INTERNAL",
            FfiError::Jni(_) => "JNI",
        }
    }

    /// Exception Java correspondante.
    pub fn java_exception(&self) -> JavaException {
        match self {
            FfiError::InvalidArgument(_) => JavaException::IllegalArgument,
            FfiError::Io { .. } => JavaException::Io,
            FfiError::Rx {
                source: RxError::Io { .. },
                ..
            } => JavaException::Io,
            FfiError::Rx {
                source: RxError::InvalidLimits(_),
                ..
            } => JavaException::IllegalArgument,
            FfiError::Internal(_) | FfiError::Jni(_) => JavaException::Runtime,
            FfiError::InvalidState(_)
            | FfiError::InvalidHandle
            | FfiError::Closed
            | FfiError::StoreInUse(_)
            | FfiError::Rx { .. } => JavaException::IllegalState,
        }
    }

    pub(crate) fn io(context: impl Into<String>, source: io::Error) -> FfiError {
        FfiError::Io {
            context: context.into(),
            source,
        }
    }
}

impl From<RxError> for FfiError {
    fn from(e: RxError) -> FfiError {
        // Un joker garde la traduction valide si vq-rx ajoute une variante.
        #[allow(unreachable_patterns)]
        let code = match &e {
            RxError::Io { .. } => "IO",
            RxError::InvalidLimits(_) => "INVALID_CONFIG",
            RxError::UnknownManifest => "UNKNOWN_MANIFEST",
            RxError::NoActiveSession => "NO_ACTIVE_SESSION",
            RxError::TagCollision => "TAG_COLLISION",
            RxError::FileTooLarge { .. } => "FILE_TOO_LARGE",
            RxError::InsufficientStorage { .. } => "INSUFFICIENT_STORAGE",
            RxError::NotComplete { .. } => "NOT_COMPLETE",
            RxError::FinalHashMismatch => "FINAL_HASH_MISMATCH",
            RxError::OutOfMemory { .. } => "OUT_OF_MEMORY",
            RxError::Corrupt(_) => "CORRUPT",
            RxError::Suspended(_) => "SUSPENDED",
            _ => "RX",
        };
        FfiError::Rx { code, source: e }
    }
}

/// Texte d'une charge de panique (`&str` ou `String`), sans jamais paniquer.
#[doc(hidden)]
pub fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&'static str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "charge de panique non textuelle".to_owned()
    }
}
