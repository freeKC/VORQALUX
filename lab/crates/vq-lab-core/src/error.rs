//! Erreurs du labo.

use thiserror::Error;

/// Erreur du labo (campagne, rendu, captures, analyse).
#[derive(Debug, Error)]
pub enum LabError {
    /// Fichier de campagne ou paramètre invalide.
    #[error("campagne invalide : {0}")]
    Campaign(String),
    /// Géométrie impossible (écran trop petit, cellule trop grande…).
    #[error("géométrie invalide : {0}")]
    Layout(String),
    /// Jeu de captures non conforme au contrat.
    #[error("jeu de captures invalide : {0}")]
    Capture(String),
    /// Modulation inconnue ou mal paramétrée.
    #[error("modulation : {0}")]
    Modulation(String),
    /// Erreur du simulateur de canal.
    #[error("simulation : {0}")]
    Sim(String),
    /// Entrée/sortie.
    #[error("E/S : {0}")]
    Io(#[from] std::io::Error),
    /// JSON.
    #[error("JSON : {0}")]
    Json(#[from] serde_json::Error),
    /// PNG.
    #[error("PNG : {0}")]
    Png(String),
}

/// Résultat du labo.
pub type LabResult<T> = Result<T, LabError>;
