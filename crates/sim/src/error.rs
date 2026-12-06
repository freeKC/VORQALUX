//! Erreurs typées du simulateur.

use thiserror::Error;

/// Erreurs du canal synthétique. Aucune entrée (paramètres JSON, PNG, images fournies) ne
/// provoque de panique : tout écart est rapporté ici.
#[derive(Debug, Error)]
pub enum SimError {
    /// Paramètre hors domaine ou non fini ; le message nomme le champ.
    #[error("paramètre invalide : {0}")]
    InvalidParam(String),
    /// Image dont la taille du tampon ne correspond pas à ses dimensions déclarées.
    #[error("image incohérente : {0}")]
    ImageSize(String),
    /// Homographie singulière ou correspondances dégénérées (points alignés).
    #[error("homographie dégénérée : {0}")]
    DegenerateHomography(String),
    /// Erreur de (dé)sérialisation JSON des paramètres.
    #[error("JSON : {0}")]
    Json(#[from] serde_json::Error),
    /// Erreur d'entrée/sortie fichier.
    #[error("E/S : {0}")]
    Io(#[from] std::io::Error),
    /// Erreur d'encodage ou de décodage PNG.
    #[error("PNG : {0}")]
    Png(String),
    /// Le modèle de pertes ne délivre plus aucune image (taux de perte effectif de 100 %).
    #[error("aucune image délivrée après {0} pertes consécutives")]
    Starved(u64),
}

/// Vérifie qu'un réel est fini et dans `[lo, hi]`.
pub(crate) fn check_range(name: &str, v: f64, lo: f64, hi: f64) -> Result<(), SimError> {
    if v.is_finite() && v >= lo && v <= hi {
        Ok(())
    } else {
        Err(SimError::InvalidParam(format!(
            "{name} = {v} hors de [{lo}, {hi}]"
        )))
    }
}

/// Vérifie une probabilité.
pub(crate) fn check_prob(name: &str, v: f64) -> Result<(), SimError> {
    check_range(name, v, 0.0, 1.0)
}
