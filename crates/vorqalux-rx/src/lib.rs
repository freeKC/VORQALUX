//! # `vorqalux-rx` : façade de réception VORQALUX
//!
//! **Prototype de recherche. API 0.x instable.** Cette crate est l'étape MIG-1a du plan de
//! migration (`docs/product/SDK_ARCHITECTURE.md` § 17) : elle **réexporte** le moteur de
//! réception existant, par une liste blanche explicite, sans code propre pour cette liste. Aucun
//! format, aucun identifiant, aucun algorithme ni aucun comportement de décodage n'est changé :
//! appeler un élément par la façade revient exactement à l'appeler dans sa crate d'origine (mêmes
//! types, pas d'enveloppe). Depuis l'étape MIG-7a, elle porte en outre, hors liste blanche, le
//! runtime de réception EXPÉRIMENTAL et INSTABLE de l'application Android ([`runtime`], ancien
//! module `session` de `vq-ffi`, déplacé sans changement de comportement).
//!
//! Transfert écran vers caméra, sans canal de retour : le récepteur ne renvoie jamais rien à
//! l'émetteur ; aucun accès réseau.
//!
//! ## Profils expérimentaux
//!
//! Les profils optiques P0 et FF1 (y compris la révision FF1-H) sont **EXPÉRIMENTAUX
//! HISTORIQUES** (ADR 0014 § 1) : leurs identifiants sont gelés (par exemple la version `0xF1`
//! du bandeau FF1), ils restent rejouables, mais **aucun n'est normatif ni stabilisé**, et un
//! récepteur futur peut les retirer. Les codes LDPC 4 à 6 ne sont admis qu'avec
//! [`ff1::Ff1CodeSet::WithExperimental`]. Le transport commun (manifeste V1, Merkle, SHA-256
//! final) est provisoire, candidat à la voie normative. La famille de reconstruction actuelle
//! (RaptorQ, seule implémentée) n'est exposée par aucun type de `vq-fountain` ni de la crate
//! `raptorq` (ADR 0017 § 3.3) ; restent visibles le nom `esi` de l'identifiant de symbole du fil
//! V1 (24 bits, [`wire::PacketV1`], [`Receiver::ingest_symbol`]) et, dans le module caché,
//! l'identifiant de famille du manifeste V1 (`ManifestV1::FEC_RAPTORQ` = 1, gelé).
//!
//! ## Liste blanche
//!
//! | Chemin | Contenu | Origine |
//! |---|---|---|
//! | racine | récepteur logique persistant : [`Receiver`], [`Limits`], états, résultats d'ingestion, progression, erreurs ; stockage en mémoire [`MemoryStorage`] (depuis le 2026-12-16) ; [`sanitize_name`] | `vq-rx`, `vq-content` |
//! | [`wire`] | paquets V1 lus par le récepteur | `vq-wire` |
//! | [`frame`] | métadonnées d'une image de caméra | `vq-frame` (depuis MIG-2) |
//! | [`p0`] | démodulateur P0 (EXPÉRIMENTAL) et voies | `vq-phy` |
//! | [`ff1`] | ingestion FF1 vers le récepteur, récepteur FF1 hors ligne, bandeau, format, filtre des types FF1-H (EXPÉRIMENTAL) | `vq-rx::ff1`, `vq-fast` |
//! | [`ff1::realtime`] | pipeline FF1 temps réel à fils | `vq-fast::ff1::realtime` |
//! | [`delivered`] | reconnaissance d'un fichier livré et vérifié : fichier, texte ou lien (règle de l'ADR 0019, fonction pure), rendu d'affichage d'un texte, revalidation d'une adresse (depuis le 2026-12-18 ; appelée par l'application Android, par `nativeClassifyDelivered`, dans une version pas encore publiée) | `vq-rx::delivered` |
//! | [`multi`] | réception multi-sources EXPÉRIMENTALE et INSTABLE : contrat d'entrée générique (source, description, métadonnées d'observation), collecteur commun de fragments au-dessus de l'ingestion FF1, statistiques par source et croisées | `vq-rx::multi` |
//! | [`runtime`] (hors liste blanche) | runtime de réception EXPÉRIMENTAL et INSTABLE : sessions P0 et FF1 à fils, consentement, instantanés et traces JSON, magasin persistant ; interface interne de l'application Android | code propre depuis MIG-7a (ancien `vq_ffi::session`) |
//!
//! Critère de la liste : ce qu'un intégrateur de réception emploie aujourd'hui dans le dépôt
//! (récepteur de la CLI `apps/cli` : `rxdrive`, `decode`, `fastdecode`, `fastrealtime` ;
//! runtime de réception [`runtime`], ancien `crates/ffi/src/session` ; bancs
//! `crates/fast/devbench`), et les
//! types nécessaires pour nommer leurs résultats. Des types de configuration et de diagnostic
//! restent atteignables par les champs et les méthodes sans être nommables par la façade
//! (réglages de détection et d'échantillonnage P0, homographie, options du front FF1, en-tête de
//! bloc, `BulkV2`) : seules les valeurs par défaut sont prévues.
//!
//! **Pas exposé** : l'émission (ordonnancement `vq-sched`, rendu FF1, modulateur P0, P1 et
//! `BulkV2`, générateur `labgen`), les étages internes des récepteurs (front, assemblage,
//! étalonnage, LDPC, détection des marqueurs, homographie), l'adaptateur RaptorQ, les sources de
//! rejeu (`ReplaySource`, `FakeSource`) ; les types de format réexportés ([`wire::PacketV1`],
//! [`ff1::Ff1Header`]) gardent toutefois leurs constructeurs et sérialiseurs, qui servent aussi à
//! l'émission. Les crates internes restent accessibles directement aux outils de recherche, qui
//! ne passent pas par cette façade.
//!
//! **Caché** (`#[doc(hidden)]`, module `interne`) : instrumentation employée par la CLI de
//! recherche et le runtime de réception (entonnoir de débits, compteurs physiques, types de
//! champs du compte rendu FF1), manifeste V1 brut (persistance du runtime). Aucune promesse :
//! ces chemins peuvent disparaître sans préavis.
//!
//! ## Ce que la façade ne fait pas encore
//!
//! - Aucune des API proposées par `docs/product/PUBLIC_API_DESIGN.md` § 6 (`RxConfig`,
//!   `FrameView`, `submit_frame`, événements, `Storage`, `CameraAdvice`, codes d'erreur
//!   numériques stables) n'existe : seule l'API interne actuelle est réexportée.
//! - Runtime de réception : descendu ici à MIG-7a ([`runtime`]) tel qu'il était dans `vq-ffi`
//!   (API interne de la FFI, noms et codes compris), sans les API du § 6 ci-dessus ; `vq-ffi`
//!   dépend de la façade, jamais l'inverse. La CLI de recherche en emploie la fenêtre de
//!   paquets, l'analyse d'étiquette et le verdict de repli, et garde sa propre politique
//!   d'ingestion FF1, voulue (MIG-7c, `research/reports/MIG7C_duplication_ingestion.md`) ;
//!   l'ingestion FF1 (`Ff1Ingest`) vit dans `vq-rx`, qui ne dépend plus du décodeur (MIG-7b).
//! - Pas de features Cargo (`experimental`, `fs`, `threads`…) : P0 et FF1 sont toujours
//!   compilés, les codes expérimentaux se refusent à l'exécution (`Ff1CodeSet`).
//! - Système de fichiers évitable par [`Receiver::with_storage`] sur un [`MemoryStorage`]
//!   (le trait `Storage` d'un stockage fourni par l'hôte n'est pas nommable par la façade) ;
//!   la façade active toutefois toujours les features `fs` et `threads` de `vq-rx`. Fils dans
//!   [`ff1::realtime::Ff1Realtime`], horloge système dans les récepteurs optiques : rien n'est
//!   portable vers `wasm32` (MIG-9).
//! - Le consentement reste à l'appelant : rien ici ne confirme une session à sa place.
//! - Types de configuration et de diagnostic non nommables par la façade (voir le critère de la
//!   liste) : un réglage autre que la valeur par défaut exige aujourd'hui la crate d'origine.
//! - Pas de constante de dimensionnement du récepteur FF1 : voir [`ff1`] (fenêtre 128).
//! - Les types du récepteur logique implémentent `serde::Serialize` (serde 1) : engagement envers
//!   une bibliothèque tierce à réexaminer avant une API 0.x publiée (feature `serde`
//!   envisageable).
//! - Graphe de dépendances : il contient encore le rendu FF1 et le modulateur P0 (dans `vq-ff1`,
//!   tiré par `vq-fast` depuis MIG-4, et dans `vq-p0`, tiré par `vq-phy` depuis MIG-5 : crates de
//!   format admises par la règle DEP-2), mais ni `vq-sched` ni aucun runtime d'émission.
//!
//! ## Exemple : transport logique P0 (paquets V1 déjà démodulés)
//!
//! ```no_run
//! # fn main() -> Result<(), vorqalux_rx::RxError> {
//! use vorqalux_rx::wire::PacketV1;
//! use vorqalux_rx::{Limits, Receiver, RxState};
//!
//! let mut rx = Receiver::open(std::path::Path::new("reception"), Limits::default())?;
//! # let packets: Vec<PacketV1> = Vec::new();
//! for (t, pkt) in packets.iter().enumerate() {
//!     rx.set_time(t as u64); // horloge injectée par l'hôte (ms)
//!     rx.ingest_v1(pkt);
//!     if let Some(m) = rx.pending_manifest() {
//!         // L'application montre m.name et m.file_size, puis demande l'accord.
//!         rx.confirm(m.manifest_id)?;
//!     }
//!     rx.poll()?;
//! }
//! if rx.state() == RxState::FinalVerify {
//!     let done = rx.finalize()?; // SHA-256 complet vérifié avant publication
//!     println!("{} octets vérifiés", done.size);
//! }
//! # Ok(()) }
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

// --- Récepteur logique persistant (vq-rx, couche 2) -------------------------------------------

// `GIB` et `MIB` sont des aides d'écriture des plafonds de `Limits` ; `MAX_MAP_CELLS` borne la
// carte de progression (`Progress`).
pub use vq_rx::{
    ChunkCell, ChunkCounts, ChunkState, Counters, FinalFile, FragmentOutcome, IngestOutcome,
    Limits, ManifestInfo, ManifestOutcome, ManifestReject, MemoryReport, Progress, Receiver,
    RxError, RxState, SymbolOutcome, GIB, MAX_MAP_CELLS, MIB,
};

/// Stockage en mémoire du récepteur (MIG-9c), à passer à
/// [`Receiver::with_storage`](crate::Receiver::with_storage) : réception sans système de
/// fichiers (tests, exemples, hôte sans disque) ; le fichier publié se relit par
/// [`Receiver::open_final_file`](crate::Receiver::open_final_file). Réexporté le 2026-12-16 pour
/// les exemples des SDK (`examples/rust`) ; le trait `Storage` et ses types restent hors de la
/// façade.
pub use vq_rx::MemoryStorage;

/// Assainissement du nom de fichier reçu (le nom reçu n'est jamais un chemin).
pub use vq_content::sanitize_name;

pub mod delivered {
    //! Reconnaissance du contenu livré (ADR 0019) : après la vérification du SHA-256,
    //! [`classify_delivered`] dit si le fichier livré est un fichier ordinaire, un petit texte ou
    //! une seule adresse `http` ou `https`. Fonction pure (ni réseau, ni résolution de nom, ni
    //! fichier) ; le fichier livré reste écrit comme avant et rien n'est ouvert sans geste de
    //! l'utilisateur. Montrer un texte par [`display_text`] ; avant d'ouvrir un lien, repasser
    //! l'adresse par [`parse_link`] et n'ouvrir que l'adresse rendue. L'hôte à montrer seul
    //! ([`Link::host`]) est en minuscules ASCII ([`display_host`]) ; l'adresse garde sa casse.
    //!
    //! Exemple :
    //!
    //! ```
    //! use vorqalux_rx::delivered::{classify_delivered, Delivered};
    //!
    //! match classify_delivered("partage.txt", b"https://example.com/page\n") {
    //!     Delivered::Link(link) => {
    //!         assert_eq!(link.host, "example.com");
    //!         assert_eq!(link.url, "https://example.com/page");
    //!     }
    //!     autre => panic!("{autre:?}"),
    //! }
    //! assert_eq!(classify_delivered("photo.jpg", b"https://example.com/"), Delivered::File);
    //! ```
    pub use vq_rx::delivered::{
        classify_delivered, display_host, display_text, is_display_hidden, parse_link, Delivered,
        Link, DELIVERED_JSON_SCHEMA, DISPLAY_KEPT_FORMAT, DISPLAY_REPLACEMENT, MAX_HOST_BYTES,
        MAX_LABEL_BYTES, MAX_LINK_BYTES, MAX_TEXT_BYTES,
    };
}

/// Paquets du transport commun, tels que le récepteur les lit.
pub mod wire {
    pub use vq_wire::{PacketType, PacketV1, WireError};
}

/// Contrats d'une image de caméra : métadonnées, horodatage, nature de la source.
///
/// Ces types vivent dans la crate `vq-frame` depuis MIG-2 ; `vq-phy` les réexporte aussi sous
/// son ancien chemin `vq_phy::frame` (mêmes types).
pub mod frame {
    pub use vq_frame::{
        CodecKind, CropRect, FrameError, FrameMeta, FrameTimestamp, SampleRange, SourceKind,
        TimestampOrigin,
    };
}

/// Réception du profil P0 (EXPÉRIMENTAL HISTORIQUE, ADR 0014) : image de luminance vers paquets
/// V1, à remettre à [`Receiver::ingest_v1`](crate::Receiver::ingest_v1).
pub mod p0 {
    pub use vq_phy::demod::{
        CaptureReport, CaptureStatus, DemodConfig, Demodulator, LaneMetrics, PacketObservation,
        ScreenLock, StageTimings, TileMetrics,
    };
    pub use vq_phy::profile::TILE_COUNT;
    pub use vq_phy::Lane;
}

pub mod ff1 {
    //! Réception du profil FF1 et de sa révision FF1-H (EXPÉRIMENTAUX HISTORIQUES, ADR 0014).
    //!
    //! Deux chemins existent aujourd'hui : [`Ff1Receiver`] (hors ligne, pas à pas, sur le fil
    //! appelant) et [`realtime::Ff1Realtime`] (fils et files bornées). Les deux rendent des
    //! [`StateDecoded`], que [`Ff1Ingest`] remet au [`Receiver`](crate::Receiver) logique.
    //! [`TypeFilter`] choisit les types décodés d'une session FF1-H à types mêlés (champ `types`
    //! de [`Ff1ReceiverConfig`]).
    //!
    //! Dimensionnement : les récepteurs existants (CLI `fast-decode`, `fast-realtime`, runtime
    //! de réception) ouvrent le récepteur logique avec `ff1_limits(128)`. 128 est la fenêtre W
    //! maximale de l'émetteur (`MAX_FAST_WINDOW` de `vq-sched`), que la façade ne réexporte pas
    //! (règle DEP-2). La constante de réception [`MAX_RX_WINDOW`] la donne : à passer à
    //! [`ff1_limits`] pour accepter toute fenêtre que l'émetteur peut choisir. Elle est définie
    //! par la valeur du runtime (`runtime::fast::config::FAST_WINDOW`, une seule valeur) et son
    //! égalité avec la constante de l'émetteur est vérifiée par un test de cette crate.

    /// Fenêtre W maximale (en chunks) du carrousel FF1 pour laquelle le récepteur est
    /// dimensionné : `ff1_limits(MAX_RX_WINDOW)` donne les limites du récepteur logique qui
    /// acceptent toute fenêtre de l'émetteur (égale à `MAX_FAST_WINDOW` de l'émetteur, vérifié
    /// par test). Valeur du runtime de réception, sans dépendance à l'ordonnancement d'émission.
    pub const MAX_RX_WINDOW: u32 = crate::runtime::fast::config::FAST_WINDOW;

    pub use vq_fast::ff1::{
        BannerError, DecodedBlock, Ff1CodeSet, Ff1Format, Ff1Header, Ff1Receiver,
        Ff1ReceiverConfig, Ff1Step, FrameReport, NeighborEqConfig, StateDecoded, StateReport,
        TrackingOptions, TypeFilter,
    };
    /// Identité du profil lu (ABI C 3.1, `profile_details` de `vqrx_engine_info_json`) :
    /// identifiant, révision (FF1-H, ADR 0014) et octet de version du bandeau (`0xF1`).
    pub use vq_fast::ff1::{PROFILE_ID, PROFILE_REVISION, VERSION};
    pub use vq_fast::front::FrameInput;
    pub use vq_rx::ff1::{
        ff1_limits, BlockOutcome, BlockRefusal, Ff1Ingest, Ff1IngestStats, IngestObserver,
        StateIngest, SymbolSeen, FF1_PREBUFFER_BYTES,
    };

    /// Pipeline FF1 temps réel : fils à grain grossier, files bornées, dégradation graduée.
    pub mod realtime {
        pub use vq_fast::ff1::realtime::{
            AbandonCause, AbandonEvent, Ff1Realtime, FrameEvent, FramePlane, FrontWatch, Latency,
            QueueStats, RealtimeConfig, RealtimeEvent, RealtimeStats, StateEvent, Submit,
            ThreadBusy, DEFAULT_REGISTER_EVERY, MAX_THREADS,
        };
    }
}

/// Réception multi-sources (EXPÉRIMENTALE, INSTABLE : tout peut changer avant les premières
/// validations physiques) : 1 à N sources optiques démodulées chacune par le moteur existant
/// contribuent à UNE session de reconstruction persistante par le collecteur commun
/// [`MultiCollector`](multi::MultiCollector). Aucune fusion de LLR à ce niveau.
pub mod multi {
    pub use vq_rx::multi::{
        CollectorLimits, Contradiction, CropZone, Extrinsics, FusionIngest, FusionStats,
        Intrinsics, MultiCollector, ObservationMeta, RefusalCounts, SourceId, SourceInfo,
        SourceStats, WindowStats, CONTRADICTIONS_KEPT, DEFAULT_STATE_WINDOW, DEFAULT_SYMBOL_WINDOW,
        MAX_SOURCES,
    };
}

/// Runtime de réception (EXPÉRIMENTAL, INSTABLE : interface interne de l'application Android,
/// pas une API publiée) : sessions P0 ([`runtime::NativeSession`]) et FF1
/// ([`runtime::fast::FastSession`]) avec leurs fils, files bornées, consentement, instantanés et
/// traces JSON, entonnoir de débits, magasin persistant. C'est l'ancien module `session` de
/// `vq-ffi`, descendu ici à l'étape MIG-7a (`docs/product/SDK_ARCHITECTURE.md` § 17) par simple
/// déplacement, sans changement de comportement ; `vq-ffi` le réexporte sous son ancien chemin
/// `vq_ffi::session` (mêmes types) et n'en garde que la liaison JNI et la table des poignées. Les
/// noms (`FfiError`, `JavaException`, codes de l'ABI JNI `ABI_VERSION` et `ABI_MINOR`) sont ceux
/// de la FFI ; ce module n'est pas couvert par la liste blanche et tout peut y changer sans
/// préavis (API de runtime prévue : `docs/product/PUBLIC_API_DESIGN.md` § 6).
#[allow(missing_docs)]
pub mod runtime;

/// Éléments employés par les outils de recherche et le runtime de réception, hors liste
/// blanche : aucune promesse de stabilité, chemins susceptibles de disparaître sans préavis.
#[doc(hidden)]
pub mod interne {
    pub use vq_fast::calib::pilots::PilotReport;
    pub use vq_fast::ff1::Ff1FrameOutput;
    pub use vq_rx::{Funnel, FunnelGeometry, FunnelRates, PhyCounters};
    pub use vq_wire::ManifestV1;
}

/// Dossiers des essais qui écrivent des fichiers (`VQ_TEST_TMP`, sinon le dossier temporaire du
/// système), règle commune aux crates qui l'incluent ; compilé pour les essais seulement.
#[cfg(test)]
#[path = "../../testsupport/dossier_essais.rs"]
mod dossier_essais;
