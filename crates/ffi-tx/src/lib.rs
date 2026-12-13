//! `vq-ffi-tx` : liaison JNI d'ÉMISSION EXPÉRIMENTALE pour Android, au-dessus de la seule façade
//! `vorqalux-tx` (bibliothèque `libvq_ffi_tx.so`, distincte de la bibliothèque de réception
//! `libvq_ffi.so` : règles DEP-1 et DEP-2 de `docs/product/SDK_ARCHITECTURE.md` § 5, aucune
//! crate de réception dans le graphe normal, aucun symbole exporté en commun).
//!
//! Prototype de recherche, API instable (version d'interface [`jni_api::TX_ABI_VERSION`]) :
//! l'interface JNI d'émission prévue par le plan (ABI 3, paquet neutre, MIG-10) n'existe pas
//! encore ; cette crate en est un essai limité au profil rapide FF1 / FF1-H.
//!
//! * [`engine`] : **cœur en Rust pur**, sans JNI ni `unsafe`, testable sur PC : préparation d'un
//!   fichier ou d'octets en mémoire, émission par le runtime de la façade (producteur d'états,
//!   rendu, pré-calcul à fils, comptes de présentation, journal), écriture de l'état suivant dans
//!   un tampon fourni par l'hôte, décision d'affichage à chaque synchronisation verticale, arrêt
//!   immédiat, bilan ;
//! * [`settings`] : réglages de l'émission Android (défauts : émission pour une webcam, type
//!   robuste c6:0, durée d'état en TEMPS) et leur résolution en réglages du runtime ; la trame émise
//!   dans la zone donnée par l'hôte vient de la règle partagée de la façade
//!   (`vorqalux_tx::runtime::surface::fit_surface`, [`engine::fit_zone`], [`engine::preview`]) ;
//! * [`registry`] : poignées opaques remises à Kotlin ;
//! * [`jni_api`] : fonctions `extern "system"` de `com.vorqalux.receiver.tx.TxNative`, seul
//!   module où `unsafe` est permis.
//!
//! Transfert sans canal de retour : l'émetteur est aveugle ; aucune dépendance réseau, aucun
//! socket, aucune télémétrie ; le journal d'émission n'est écrit que dans le fichier local
//! demandé par l'application.

pub mod engine;
pub mod error;
pub mod jni_api;
pub mod registry;
pub mod settings;

pub use engine::{
    fit_zone, preview, Control, Emission, EmissionReport, FitInfo, FitType, PixelFormat,
    PrepareInfo, Prepared, PreviewInfo, ScreenSpec, Stage, StartInfo, TxEngine, Vsync, ZoneFit,
    ANDROID_PLATFORM,
};
pub use error::TxCoreError;
pub use settings::EmitSettings;

/// Identité de la bibliothèque (JSON) : nom, version du paquet, version de l'interface JNI
/// d'émission, format du journal.
pub fn version_json() -> String {
    serde_json::json!({
        "crate": env!("CARGO_PKG_NAME"),
        "version": env!("CARGO_PKG_VERSION"),
        "tx_abi": jni_api::TX_ABI_VERSION,
        "txlog_format": vorqalux_tx::runtime::fast_log::FF1_TXLOG_FORMAT,
        "experimental": true,
    })
    .to_string()
}
