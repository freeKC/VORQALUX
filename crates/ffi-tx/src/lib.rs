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
//!   immédiat, bilan. Depuis l'étape MIG-10b, ce moteur vit dans la façade
//!   (`vorqalux_tx::runtime::host`, partagé avec l'ABI C d'émission) et ce module le réexporte ;
//!   restent ici l'horloge ancrée sur celle d'Android et [`ANDROID_PLATFORM`] ;
//! * [`settings`] : réglages de l'émission Android (défauts : émission pour une webcam, type
//!   robuste c6:0, durée d'état en TEMPS) et leur résolution en réglages du runtime ; la trame émise
//!   dans la zone donnée par l'hôte vient de la règle partagée de la façade
//!   (`vorqalux_tx::runtime::surface::fit_surface`, [`engine::fit_zone`], [`engine::preview`]) ;
//!   réexport de `vorqalux_tx::runtime::host::settings` depuis MIG-10b ; [`error`] de même
//!   (`vorqalux_tx::runtime::host::error`), plus le texte d'une panique propre à la liaison ;
//! * [`registry`] : poignées opaques remises à Kotlin ;
//! * [`jni_api`] : fonctions `extern "system"` de `com.vorqalux.receiver.tx.TxNative`, seul
//!   module où `unsafe` est permis.
//!
//! Transfert sans canal de retour : l'émetteur est aveugle ; aucune dépendance réseau, aucun
//! socket, aucune télémétrie ; le journal d'émission n'est écrit que dans le fichier local
//! demandé par l'application.

pub mod engine {
    //! Cœur d'émission de la liaison : moteur de la façade (`vorqalux_tx::runtime::host::engine`,
    //! descendu de cette crate à l'étape MIG-10b, réexporté ici sous ses anciens chemins) et ce qui
    //! reste propre à Android : l'horloge ancrée sur celle de l'hôte et la plateforme
    //! [`ANDROID_PLATFORM`] (identité de cette bibliothèque).

    #![forbid(unsafe_code)]

    use std::sync::OnceLock;
    use std::time::Instant;

    use vorqalux_tx::runtime::{TxPlatform, TxSoftware, TxThread};

    pub use vorqalux_tx::runtime::host::engine::*;

    // ------------------------------------------------------------------------- horloge de l'hôte

    /// Ancre de l'horloge : instant Rust et valeur de l'horloge de l'hôte au même moment.
    static CLOCK_ANCHOR: OnceLock<(Instant, u64)> = OnceLock::new();

    /// Ancre l'horloge du runtime sur celle de l'hôte (`System.nanoTime()` sous Android, base
    /// `CLOCK_MONOTONIC`, celle des instants de `Choreographer`) : rend faux si elle l'était déjà.
    /// Sans ancre, l'horloge part de 0 à la première lecture (tests).
    pub fn set_clock_anchor(host_ns: u64) -> bool {
        CLOCK_ANCHOR.set((Instant::now(), host_ns)).is_ok()
    }

    /// Horloge de l'hôte (ns) : ancre + temps monotone écoulé depuis l'ancre.
    pub fn host_now_ns() -> u64 {
        let (at, base) = *CLOCK_ANCHOR.get_or_init(|| (Instant::now(), 0));
        base.saturating_add(at.elapsed().as_nanos() as u64)
    }

    fn no_frequency() -> Option<u64> {
        None
    }

    fn no_thread_hook(_: TxThread) -> bool {
        false
    }

    /// Plateforme de l'émission Android : horloge ancrée sur celle de l'hôte, aucun relèvement de
    /// priorité des fils de calcul (l'appel système serait du code non sûr hors de `vq-sys` ; le
    /// bilan le dit par `precalc_priority_raised` faux), identité de cette bibliothèque.
    pub const ANDROID_PLATFORM: TxPlatform = TxPlatform {
        now_ns: host_now_ns,
        frequency_hz: no_frequency,
        clock_label: "horloge monotone de l'hôte (ns ; Android : System.nanoTime, CLOCK_MONOTONIC)",
        on_thread_start: no_thread_hook,
        software: TxSoftware {
            name: "vorqalux-android-tx",
            version: env!("CARGO_PKG_VERSION"),
        },
    };

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn host_clock_is_monotonic() {
            let a = host_now_ns();
            let b = host_now_ns();
            assert!(b >= a);
        }

        /// L'identité annoncée reste celle de cette bibliothèque (version de `vq-ffi-tx`), pas
        /// celle de la façade où le moteur est descendu.
        #[test]
        fn android_platform_names_this_library() {
            assert_eq!(ANDROID_PLATFORM.software.name, "vorqalux-android-tx");
            assert_eq!(ANDROID_PLATFORM.software.version, env!("CARGO_PKG_VERSION"));
        }
    }
}

pub mod error {
    //! Erreurs du cœur d'émission : type de la façade (`vorqalux_tx::runtime::host::error`,
    //! descendu de cette crate à l'étape MIG-10b, réexporté ici sous ses anciens chemins) et texte
    //! d'une panique, propre à cette liaison.

    #![forbid(unsafe_code)]

    pub use vorqalux_tx::runtime::host::error::*;

    /// Texte d'une charge de panique (`String` ou `&str`, [`vq_abi::panic_text`]) ; repli propre à
    /// la liaison d'émission : « cause inconnue ».
    pub fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
        vq_abi::panic_text(payload).unwrap_or_else(|| "cause inconnue".into())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn panic_text_with_the_emission_fallback() {
            let p: Box<dyn std::any::Any + Send> = Box::new("boum");
            assert_eq!(panic_message(p.as_ref()), "boum");
            let p: Box<dyn std::any::Any + Send> = Box::new(String::from("boum 2"));
            assert_eq!(panic_message(p.as_ref()), "boum 2");
            let p: Box<dyn std::any::Any + Send> = Box::new(3u8);
            assert_eq!(panic_message(p.as_ref()), "cause inconnue");
        }

        /// Les chemins d'avant MIG-10b désignent les types de la façade.
        #[test]
        fn reexported_paths_are_the_facade_types() {
            let e: vorqalux_tx::runtime::host::error::TxCoreError = TxCoreError::Cancelled;
            assert_eq!(e.java_exception(), JavaException::IllegalState);
            assert_eq!(e.to_string(), "[CANCELLED] préparation annulée");
        }
    }
}

pub mod jni_api;
pub mod registry;

pub mod settings {
    //! Réglages de l'émission Android : module de la façade
    //! (`vorqalux_tx::runtime::host::settings`, descendu de cette crate à l'étape MIG-10b),
    //! réexporté ici sous ses anciens chemins.

    #![forbid(unsafe_code)]

    pub use vorqalux_tx::runtime::host::settings::*;
}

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
