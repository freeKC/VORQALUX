//! Interface commune des sources d'images : la webcam ([`crate::camera`] ; module `mf` sous Windows) et
//! la source simulée (module `sim`, rejeu d'un jeu `vqlab-capture-1`). Le récepteur ne voit que
//! cette interface : la source simulée éprouve exactement le chemin de la caméra en aval de la
//! capture (filtre des horodatages, pertes, session, enregistrement, bilan).

use std::sync::atomic::AtomicBool;

/// Description statique de la source (publiée dans le bilan).
#[derive(Debug, Clone)]
pub struct SourceDesc {
    /// `webcam` ou `simulee`.
    pub kind: &'static str,
    /// Interface du système qui livre les images, telle qu'un jeu enregistré la nomme.
    pub capture_api: &'static str,
    /// Nom convivial de la caméra, ou dossier du jeu rejoué.
    pub device: String,
    /// Identifiant publiable (`webcam:<index>` ; jamais de lien symbolique ni de numéro de série).
    pub camera_id: String,
    /// Largeur du plan de luminance livré (pixels).
    pub width: u32,
    /// Hauteur du plan de luminance livré (pixels).
    pub height: u32,
    /// Cadence nominale du mode (images par seconde), si connue.
    pub fps_nominal: Option<f64>,
    /// Sous-type natif négocié avec la caméra (`MJPG`, `YUY2`, `NV12`…) ou `vqlab-capture-1`.
    pub native_subtype: String,
    /// Sous-type livré à l'outil (`NV12`, `YUY2`, `GREY`, ou `Y8` : luminance compacte, source simulée
    /// ou MJPEG décodé par l'application).
    pub output_subtype: String,
    /// Conversion faite entre les deux par le système ou par l'application (texte).
    pub conversion: String,
    /// Origine des horodatages passés à la session.
    pub timestamp_origin: String,
    /// Détails propres à la source (types de média, commandes demandées et relues…).
    pub extra: serde_json::Value,
}

/// Métadonnées d'une image livrée.
#[derive(Debug, Clone, Copy, Default)]
pub struct FrameMeta {
    /// Horodatage de la source (ns), selon l'origine déclarée ; `None` s'il manque.
    pub source_ts_ns: Option<i64>,
    /// Temps d'échantillon de la plateforme (ns, relatif au début du flux), informatif.
    pub sample_time_ns: Option<i64>,
    /// Arrivée dans l'outil (ns depuis le démarrage de la source, horloge monotone de l'hôte) :
    /// relevée, JAMAIS passée à la session.
    pub arrival_ns: i64,
    /// Latence de l'hôte (arrivée moins horodatage du pilote, même horloge QPC), si connue.
    pub host_latency_ns: Option<i64>,
    /// Trous signalés par la plateforme depuis l'image précédente.
    pub signalled_gaps: u64,
    /// Numéro d'image de la source (jeu rejoué : champ `index`).
    pub frame_number: Option<u64>,
    /// Images perdues déclarées par la source (jeu rejoué : `dropped_before`) ; `None` : à
    /// déduire des horodatages.
    pub declared_dropped: Option<u64>,
}

/// Source d'images.
pub trait FrameSource {
    /// Description.
    fn desc(&self) -> &SourceDesc;
    /// Image suivante : plan de luminance compact (`largeur × hauteur`) écrit dans `luma`.
    /// `Ok(None)` : fin du flux, ou arrêt demandé par `stop` pendant l'attente.
    fn next_frame(
        &mut self,
        luma: &mut Vec<u8>,
        stop: &AtomicBool,
    ) -> Result<Option<FrameMeta>, String>;
    /// Relevé de fin (commandes relues, compteurs propres à la source).
    fn finish(&mut self) -> serde_json::Value {
        serde_json::Value::Null
    }
}
