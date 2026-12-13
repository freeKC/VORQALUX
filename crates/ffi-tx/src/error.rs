//! Erreurs du cœur d'émission. Chaque erreur porte un code stable, écrit entre crochets en tête
//! du message (`[INVALID_ARGUMENT] …`), comme les erreurs du pont de réception (`crates/ffi`) ;
//! la liaison JNI les convertit en exceptions Java ([`JavaException`]).

use std::fmt;

/// Exception Java levée pour une erreur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JavaException {
    /// `java.lang.IllegalArgumentException`.
    IllegalArgument,
    /// `java.lang.IllegalStateException`.
    IllegalState,
    /// `java.io.IOException`.
    Io,
    /// `java.lang.RuntimeException`.
    Runtime,
}

/// Erreur du cœur d'émission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TxCoreError {
    /// Réglage, chemin ou tampon refusé.
    InvalidArgument(String),
    /// Appel hors de l'ordre prévu (émission non préparée, déjà démarrée…).
    InvalidState(String),
    /// Poignée inconnue ou déjà détruite.
    InvalidHandle,
    /// Préparation annulée à la demande de l'application.
    Cancelled,
    /// Lecture du fichier à émettre.
    Io(String),
    /// Erreur de la session ou du runtime d'émission (format, géométrie, pré-calcul).
    Emission(String),
    /// Erreur interne (panique rattrapée, état incohérent).
    Internal(String),
}

impl TxCoreError {
    /// Code stable.
    pub fn code(&self) -> &'static str {
        match self {
            TxCoreError::InvalidArgument(_) => "INVALID_ARGUMENT",
            TxCoreError::InvalidState(_) => "INVALID_STATE",
            TxCoreError::InvalidHandle => "INVALID_HANDLE",
            TxCoreError::Cancelled => "CANCELLED",
            TxCoreError::Io(_) => "IO",
            TxCoreError::Emission(_) => "EMISSION",
            TxCoreError::Internal(_) => "INTERNAL",
        }
    }

    /// Exception Java correspondante.
    pub fn java_exception(&self) -> JavaException {
        match self {
            TxCoreError::InvalidArgument(_) => JavaException::IllegalArgument,
            TxCoreError::Io(_) => JavaException::Io,
            TxCoreError::InvalidState(_) | TxCoreError::InvalidHandle | TxCoreError::Cancelled => {
                JavaException::IllegalState
            }
            TxCoreError::Emission(_) | TxCoreError::Internal(_) => JavaException::Runtime,
        }
    }

    /// Message sans le code entre crochets (affichage d'un refus).
    pub fn detail(&self) -> &str {
        match self {
            TxCoreError::InvalidArgument(m)
            | TxCoreError::InvalidState(m)
            | TxCoreError::Io(m)
            | TxCoreError::Emission(m)
            | TxCoreError::Internal(m) => m,
            TxCoreError::InvalidHandle => "poignée d'émission inconnue",
            TxCoreError::Cancelled => "préparation annulée",
        }
    }
}

impl fmt::Display for TxCoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TxCoreError::InvalidArgument(m)
            | TxCoreError::InvalidState(m)
            | TxCoreError::Io(m)
            | TxCoreError::Emission(m)
            | TxCoreError::Internal(m) => write!(f, "[{}] {m}", self.code()),
            TxCoreError::InvalidHandle => write!(f, "[INVALID_HANDLE] poignée d'émission inconnue"),
            TxCoreError::Cancelled => write!(f, "[CANCELLED] préparation annulée"),
        }
    }
}

impl std::error::Error for TxCoreError {}

/// Texte d'une charge de panique (`String` ou `&str`, [`vq_abi::panic_text`]) ; repli propre à
/// la liaison d'émission : « cause inconnue ».
pub fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    vq_abi::panic_text(payload).unwrap_or_else(|| "cause inconnue".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_messages_and_exceptions() {
        let e = TxCoreError::InvalidArgument("durée".into());
        assert_eq!(e.to_string(), "[INVALID_ARGUMENT] durée");
        assert_eq!(e.detail(), "durée");
        assert_eq!(e.java_exception(), JavaException::IllegalArgument);
        assert_eq!(
            TxCoreError::InvalidHandle.to_string(),
            "[INVALID_HANDLE] poignée d'émission inconnue"
        );
        assert_eq!(
            TxCoreError::Cancelled.java_exception(),
            JavaException::IllegalState
        );
        assert_eq!(
            TxCoreError::Io("x".into()).java_exception(),
            JavaException::Io
        );
        assert_eq!(
            TxCoreError::Emission("x".into()).java_exception(),
            JavaException::Runtime
        );
        let p: Box<dyn std::any::Any + Send> = Box::new("boum");
        assert_eq!(panic_message(p.as_ref()), "boum");
        let p: Box<dyn std::any::Any + Send> = Box::new(String::from("boum 2"));
        assert_eq!(panic_message(p.as_ref()), "boum 2");
        let p: Box<dyn std::any::Any + Send> = Box::new(3u8);
        assert_eq!(panic_message(p.as_ref()), "cause inconnue");
    }
}
