#![doc = include_str!("../README.md")]
//!
//! # Détail de l'API (en français)
//!
//! La façade **réexporte** le moteur d'émission par une liste blanche explicite, sans enveloppe :
//! les types sont ceux des crates internes. Elle y ajoute, hors liste blanche, le runtime
//! d'émission EXPÉRIMENTAL et INSTABLE de l'application de bureau ([`runtime`]).
//!
//! Transfert écran vers caméra, sans canal de retour : l'émetteur est aveugle, rien ici ne
//! dépend d'un récepteur ni n'en reflète la progression ; aucun accès réseau. La façade produit
//! des **tampons CPU** (image de luminance FF1, canvas sRGB 8 bits P0) : l'affichage (fenêtre,
//! GPU, cadence de l'écran) reste à l'application.
//!
//! ## Profils expérimentaux
//!
//! FF1 (y compris sa révision FF1-H, sessions à types mêlés) est le signal des applications. P0,
//! plus ancien, reste exposé ; les applications ne l'emploient plus. Leurs identifiants sont gelés
//! (par exemple la version `0xF1` du bandeau FF1), mais **aucun des deux n'est normatif ni
//! stabilisé**. Les codes LDPC 4 à 6, expérimentaux, ne sont admis qu'avec
//! [`ff1::Ff1CodeSet::WithExperimental`]. Le transport commun (manifeste V1, Merkle, SHA-256
//! final) est provisoire. La famille de reconstruction actuelle (RaptorQ, seule implémentée) n'est
//! exposée par aucun type de `vq-fountain` ni de la crate `raptorq`, mais elle reste visible : nom
//! `esi` de l'identifiant de symbole (`TxSession::symbols_into`, [`wire::PacketV1`]), identifiant de
//! famille du manifeste V1 ([`wire::ManifestV1`]`::FEC_RAPTORQ` = 1, gelé), variante
//! `TxError::Fountain` (son erreur, `FountainError`, n'est pas nommable par la façade).
//!
//! ## Liste blanche
//!
//! | Chemin | Contenu | Origine |
//! |---|---|---|
//! | racine | session d'émission persistante : [`TxSession`], [`TxConfig`], [`PolicyChoice`], géométrie d'ordonnancement ([`Geometry`]), compteurs, erreurs | `vq-sched` |
//! | [`content`] | source d'émission (trait `Source`, identité `SourceStamp`, contenu en mémoire `MemorySource`), fichier préparé et erreurs de contenu remontées par la session (fichier modifié pendant l'émission) | `vq-content` |
//! | [`wire`] | paquets V1 et manifeste V1 produits par la session | `vq-wire` |
//! | [`ff1`] | FF1 et FF1-H (EXPÉRIMENTAUX) : carrousel et producteur d'états, format, géométrie, programme de types, bandeau, rendu des états, jeu de codes LDPC admis (`Ff1CodeSet`) | `vq-sched`, `vq-ff1` |
//! | [`p0`] | P0 (EXPÉRIMENTAL) : voies, diffuseur et horloge de présentation, pré-calcul borné à fil, modulateur, disposition à l'écran, constantes du canvas | `vq-sched`, `vq-p0` |
//! | [`runtime`] (hors liste blanche) | runtime d'émission EXPÉRIMENTAL et INSTABLE : cadence, pré-calcul et rendu FF1 à fils, comptes de présentation, journaux d'émission JSON, chemins hors écran, moteur de l'émission tirée par l'hôte (`runtime::host`) ; interface interne des applications et des liaisons JNI et C | code propre |
//!
//! Des types restent atteignables par les champs et les méthodes sans être nommables par la
//! façade (politiques d'ordonnancement concrètes et leur état, `PolicyKind`, `LaneState`, entrées
//! de programme FF1, permutation et disposition de la géométrie FF1, `FountainError`) : seules
//! les valeurs par défaut sont prévues.
//!
//! **Pas exposé** : la réception (démodulateur P0, détection, récepteur et front FF1,
//! étalonnage, décodeurs LDPC, récepteur logique), les politiques d'ordonnancement concrètes,
//! l'adaptateur RaptorQ, les fonctions internes du format FF1. Les types de format réexportés
//! ([`wire::PacketV1`], [`wire::ManifestV1`], [`ff1::Ff1Header`]) gardent toutefois leurs
//! analyseurs, qui servent aussi à la réception.
//!
//! ## Ce que la façade ne fait pas encore
//!
//! - Pas de `TxConfig` unifié, d'événements, de recommandations d'affichage ni de codes d'erreur
//!   numériques stables.
//! - Runtime d'émission ([`runtime`]) sans API stable ; horloge, crochet de démarrage des fils et
//!   identité du logiciel sont fournis par l'hôte ([`runtime::TxPlatform`]) ; la fenêtre, le GPU et
//!   la présentation restent dans l'application.
//! - Les états sérialisés de reprise (`save_state`, `restore_state`) sont des octets opaques sans
//!   version publique.
//!
//! ## Features et dépendances visibles
//!
//! - Deux features Cargo, actives par défaut : `threads` (hachage de la préparation sur un second
//!   fil, pré-calcul P0 à fil `p0::FramePipeline` et `runtime::offscreen`) et `timing` (durées du
//!   rendu FF1). Sans elles, la façade compile pour `wasm32-unknown-unknown` : préparation
//!   mono-fil aux empreintes identiques, rendu FF1 sans lecture d'horloge ; le runtime à fils y
//!   compile encore mais n'y sert pas (seules ses parties pures : `runtime::surface`,
//!   `runtime::fast_settings`, `runtime::fast_prod::producer_and_renderer`).
//! - Système de fichiers évitable : [`TxSession::from_source`] émet une source sans chemin
//!   ([`content::MemorySource`], ou une source de l'hôte).
//! - [`ff1::Ff1Renderer::set_thread_pool`] prend un `rayon::ThreadPool` : même version majeure de
//!   `rayon` que la façade.
//!
//! ## Contrôle : la réception n'est pas atteignable par la façade
//!
//! Chacun de ces blocs doit échouer à la compilation (doc-tests `compile_fail`, import non
//! résolu) ; `tests/liste_blanche.rs` vérifie, lui, que chaque élément exposé est celui d'origine.
//!
//! ```compile_fail,E0432
//! use vorqalux_tx::p0::Demodulator;
//! ```
//!
//! ```compile_fail,E0432
//! use vorqalux_tx::ff1::Ff1Receiver;
//! ```
//!
//! ```compile_fail,E0432
//! use vorqalux_tx::Receiver;
//! ```
//!
//! ```compile_fail,E0432
//! use vq_rx::Receiver; // vq-rx n'est pas dans le graphe de la façade
//! ```
//!
//! ```compile_fail,E0432
//! use vq_phy::Demodulator; // vq-phy (réception P0) non plus
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

// --- Session d'émission (vq-sched, couche 2) --------------------------------------------------

pub use vq_sched::{
    Geometry, PolicyChoice, SchedError, TxConfig, TxError, TxSession, TxStats, MAX_ENCODER_CACHE,
};

/// Source d'émission, fichier préparé (SHA-256, racine Merkle, nombre de chunks) et erreurs de
/// contenu.
///
/// La préparation est faite par [`TxSession::open`](crate::TxSession::open) (chemin) ou
/// [`TxSession::from_source`](crate::TxSession::from_source) ([`Source`](content::Source) :
/// [`MemorySource`](content::MemorySource), fichier ouvert ou source de l'hôte, dont l'identité
/// est un [`SourceStamp`](content::SourceStamp)) ;
/// `SourceChange` décrit la modification de la source qui arrête une émission.
pub mod content {
    pub use vq_content::{ContentError, MemorySource, Prepared, Source, SourceChange, SourceStamp};
}

/// Paquets et manifeste du transport commun, tels que la session les produit.
pub mod wire {
    pub use vq_wire::{ManifestV1, PacketType, PacketV1, WireError};
}

/// Émission du profil P0 (EXPÉRIMENTAL HISTORIQUE, ADR 0014) : quatre voies, horloge de
/// présentation, état optique de 18 tuiles, modulateur vers un canvas sRGB 8 bits.
///
/// Les modules d'origine `vq_sched::broadcast` et `vq_p0::modulator` restent ceux de la
/// recherche ; `vq_phy::modulator` réexporte aussi le modulateur de `vq-p0`.
pub mod p0 {
    pub use vq_p0::profile::{Rect, CANVAS_H, CANVAS_W, SUB, TILE_COUNT};
    pub use vq_p0::srgb::NEUTRAL_FILL_SRGB8;
    pub use vq_p0::{Canvas, FrameState, LaneWord, LayoutError, Modulator, ScreenLayout};
    pub use vq_sched::{
        BroadcastConfig, BroadcastCounters, Broadcaster, DataId, Lane, LaneSet, StateSummary,
        ThroughputEstimate, TickFrame, CODEWORD_BYTES, FRAGMENTS_PER_SYMBOL,
        FRAGMENT_PAYLOAD_BYTES, PACKET_BYTES, SYMBOL_BYTES, TILES_PER_STATE,
    };
    /// Pré-calcul P0 à fil (feature `threads`, active par défaut).
    #[cfg(feature = "threads")]
    pub use vq_sched::{FramePipeline, PipelineEvent};
}

pub mod ff1 {
    //! Émission du profil FF1 et de sa révision FF1-H (EXPÉRIMENTAUX HISTORIQUES, ADR 0014).
    //!
    //! Chaîne actuelle : [`Ff1StateProducer`] (au-dessus d'une `TxSession`) rend les charges des
    //! blocs de chaque état ([`ProducedState`]) ; [`Ff1Renderer`] en fait l'image de luminance
    //! de l'état, sur la géométrie ([`Ff1Geometry`]) du format ([`Ff1Format`]) ou de chaque type
    //! d'un programme ([`Ff1Program`], sessions mêlées). [`render_state`] est la fonction de
    //! rendu unique, sans tampon réutilisable, qui sert de référence.
    //!
    //! Le compteur initial est tiré au hasard par l'émetteur de bureau à chaque démarrage
    //! (ADR 0012 D1) ; la façade le laisse à l'appelant.

    pub use vq_ff1::geometry::{Capacity, DEFAULT_CELL_PX, DEFAULT_MODULE};
    pub use vq_ff1::render::{RenderTimes, BACKGROUND};
    pub use vq_ff1::{
        render_state, Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1GeometryCache, Ff1Header, Ff1Program,
        Ff1Renderer, Ff1Type, FormatError, ProgramError, RenderError, MAX_TYPES,
    };
    /// Identité du profil émis (ABI C 3.1, `profile_details` de `vqtx_engine_info_json`) :
    /// identifiant, révision (FF1-H, ADR 0014) et octet de version du bandeau (`0xF1`).
    pub use vq_ff1::{PROFILE_ID, PROFILE_REVISION, VERSION};
    pub use vq_sched::{
        BlockSpec, CriterionEPrediction, CriterionERatio, FastCarousel, FastConfig, FastParams,
        FastProgram, Ff1StateProducer, ProducedState, SymbolGroup, TypeShape, CRITERION_E_ARRIVALS,
        CRITERION_E_LIMIT, DEFAULT_EPSILON_PPM, DEFAULT_FAST_WINDOW, MAX_CATCHUP_PERMILLE,
        MAX_FAST_WINDOW, MAX_FAST_WINDOW_MULTI,
    };
}

/// Runtime d'émission (EXPÉRIMENTAL, INSTABLE : interface interne de l'émetteur de bureau, pas
/// une API publiée) : cadences P0 ([`runtime::cadence`]), producteur et pré-calcul FF1 à fils
/// ([`runtime::fast_prod`]), comptes de présentation, enregistreur d'émission et journaux JSON
/// (`txlog`, `fast_log`), chemins hors écran FF1 ([`runtime::fast_offscreen`]) et P0
/// ([`runtime::offscreen`]), préparation du fichier, réglages FF1 sans clap, et règle PURE
/// d'ajustement de la trame FF1 à une surface de taille quelconque ([`runtime::surface`] :
/// fenêtre redimensionnable, zone d'une application, élément HTML ; formats inchangés), et moteur
/// de l'émission tirée par l'hôte ([`runtime::host`] : préparation, tampons d'états fournis par
/// l'hôte, synchronisation verticale, arrêt immédiat, bilan). L'hôte passe à chaque point d'entrée sa [`runtime::TxPlatform`] (horloge,
/// fréquence et libellé de son compteur, crochet de démarrage des fils, identité du logiciel) ;
/// [`runtime::TxPlatform::PORTABLE`] ne sert qu'aux tests. Ce module n'est pas couvert par la
/// liste blanche et tout peut y changer sans préavis.
#[allow(missing_docs)]
pub mod runtime;

/// Éléments employés par le calcul de cadence de l'émetteur de bureau, hors liste blanche :
/// aucune promesse de stabilité, chemins susceptibles de disparaître sans préavis.
#[doc(hidden)]
pub mod interne {
    pub use vq_sched::{joint_slice, MANIFEST_CYCLE_SLOTS};
}
