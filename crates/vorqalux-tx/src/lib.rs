//! # `vorqalux-tx` : façade d'émission VORQALUX
//!
//! **Prototype de recherche. API 0.x instable.** Cette crate est l'étape MIG-1b du plan de
//! migration (`docs/product/SDK_ARCHITECTURE.md` § 17) : elle **réexporte** le moteur d'émission
//! existant, par une liste blanche explicite, sans aucun code propre. Aucun format, aucun
//! identifiant, aucun algorithme ni aucun comportement d'émission n'est changé : appeler un
//! élément par la façade revient exactement à l'appeler dans sa crate d'origine (mêmes types,
//! pas d'enveloppe). Depuis l'étape MIG-8c, elle porte en outre, hors liste blanche, le runtime
//! d'émission EXPÉRIMENTAL et INSTABLE de l'émetteur de bureau ([`runtime`], ancien moteur de
//! `apps/desktop`).
//!
//! Transfert écran vers caméra, sans canal de retour : l'émetteur est aveugle, rien ici ne
//! dépend d'un récepteur ni n'en reflète la progression ; aucun accès réseau. La façade produit
//! des **tampons CPU** (image de luminance FF1, canvas sRGB 8 bits P0) : l'affichage (fenêtre,
//! GPU, cadence de l'écran) reste à l'application.
//!
//! Le paquet de l'application de bureau, qui portait ce nom jusqu'à MIG-1b, s'appelle désormais
//! `vorqalux-desktop` ; son binaire, qui gardait le nom `vorqalux-tx`, s'appelle `vorqalux`
//! depuis le renommage IND-I2-13 (`SDK_ARCHITECTURE.md` § 15).
//!
//! ## Profils expérimentaux
//!
//! Les profils optiques P0 et FF1 (y compris la révision FF1-H, sessions à types mêlés) sont
//! **EXPÉRIMENTAUX HISTORIQUES** (ADR 0014 § 1) : leurs identifiants sont gelés (par exemple la
//! version `0xF1` du bandeau FF1), ils restent rejouables, mais **aucun n'est normatif ni
//! stabilisé**. Les codes LDPC 4 à 6 ne sont admis qu'avec
//! [`ff1::Ff1CodeSet::WithExperimental`]. Le transport commun (manifeste V1, Merkle, SHA-256
//! final) est provisoire, candidat à la voie normative. La famille de reconstruction actuelle
//! (RaptorQ, seule implémentée) n'est exposée par aucun type de `vq-fountain` ni de la crate
//! `raptorq` (ADR 0017 § 3.3), mais elle reste visible : nom `esi` de l'identifiant de symbole
//! (`TxSession::symbols_into`, [`wire::PacketV1`]), identifiant de famille du manifeste V1
//! ([`wire::ManifestV1`]`::FEC_RAPTORQ` = 1, gelé), variante `TxError::Fountain` (son erreur,
//! `FountainError`, n'est pas nommable par la façade).
//!
//! ## Liste blanche
//!
//! | Chemin | Contenu | Origine |
//! |---|---|---|
//! | racine | session d'émission persistante : [`TxSession`], [`TxConfig`], [`PolicyChoice`], géométrie d'ordonnancement ([`Geometry`]), compteurs, erreurs | `vq-sched` |
//! | [`content`] | source d'émission (trait `Source`, identité `SourceStamp`, contenu en mémoire `MemorySource`, depuis MIG-9b), fichier préparé et erreurs de contenu remontées par la session (fichier modifié pendant l'émission) | `vq-content` |
//! | [`wire`] | paquets V1 et manifeste V1 produits par la session | `vq-wire` |
//! | [`p0`] | P0 (EXPÉRIMENTAL) : voies, diffuseur et horloge de présentation, pré-calcul borné à fil, modulateur, disposition à l'écran, constantes du canvas | `vq-sched`, `vq-p0` |
//! | [`ff1`] | FF1 et FF1-H (EXPÉRIMENTAUX) : carrousel et producteur d'états, format, géométrie, programme de types, bandeau, rendu des états, jeu de codes LDPC admis (`Ff1CodeSet`) | `vq-sched`, `vq-ff1` (`Ff1CodeSet` : `vq-softfec`, réexporté par `vq-ff1`) |
//! | [`runtime`] (hors liste blanche) | runtime d'émission EXPÉRIMENTAL et INSTABLE : cadence, pré-calcul et rendu FF1 à fils, comptes de présentation, journaux d'émission JSON, chemins hors écran (`--offscreen`, `simulate`), moteur de l'émission tirée par l'hôte (`runtime::host`) ; interface interne de l'émetteur de bureau, des liaisons JNI et C | code propre depuis MIG-8c (ancien moteur de `apps/desktop`) ; `runtime::host` depuis MIG-10b (ancien cœur de `vq-ffi-tx`) |
//!
//! Critère de la liste : ce qu'un intégrateur d'émission emploie aujourd'hui dans le dépôt
//! (émetteur de bureau `apps/desktop` : session, diffusion P0, producteur et rendu FF1, chemin
//! hors écran ; émetteur synthétique `fastsynth` et exports de la CLI `apps/cli` ; régénération
//! des états de `crates/fast/labreplay/src/ff1ref.rs`), et les types nécessaires pour nommer
//! leurs résultats. Des types restent atteignables par les champs et les méthodes sans être
//! nommables par la façade (politiques d'ordonnancement concrètes et leur état, `PolicyKind`,
//! `LaneState`, entrées de programme FF1, permutation et disposition de la géométrie FF1,
//! `FountainError`) : seules les valeurs par défaut et les chemins des appelants actuels sont
//! prévus.
//!
//! **Pas exposé** : la réception (démodulateur P0, détection, récepteur et front FF1,
//! étalonnage, décodeurs LDPC, récepteur logique `vq-rx`), les politiques d'ordonnancement
//! concrètes et le banc logique `packet_sim`, l'adaptateur RaptorQ, P1 et `BulkV2`, le générateur
//! `labgen`, les fonctions internes du format FF1 (brouillage, flux du générateur, mire) ; les
//! types de format réexportés ([`wire::PacketV1`], [`wire::ManifestV1`], [`ff1::Ff1Header`])
//! gardent toutefois leurs analyseurs, qui servent aussi à la réception. Les crates internes
//! restent accessibles directement aux outils de recherche, qui ne passent pas par cette façade.
//!
//! **Caché** (`#[doc(hidden)]`, module `interne`) : aides du calcul de cadence de l'émetteur de
//! bureau (tranche de la fenêtre conjointe, période du manifeste), que `runtime::cadence` importe
//! directement de `vq-sched`. Aucune promesse : ces chemins peuvent disparaître sans préavis.
//!
//! ## Ce que la façade ne fait pas encore
//!
//! - Aucune des API proposées par `docs/product/PUBLIC_API_DESIGN.md` (`TxConfig` public unifié,
//!   événements, recommandations d'affichage, codes d'erreur numériques stables) n'existe : seule
//!   l'API interne actuelle est réexportée. La source d'émission est le trait interne
//!   [`content::Source`] de MIG-9b (fichier, [`content::MemorySource`] ou source de l'hôte,
//!   émise par [`TxSession::from_source`]), pas encore le type `Source` proposé.
//! - Runtime d'émission : descendu ici à MIG-8c ([`runtime`]) tel qu'il était dans l'application
//!   de bureau, sans API stable ; horloge, crochet de démarrage des fils et identité du logiciel
//!   sont fournis par l'hôte ([`runtime::TxPlatform`]) ; la fenêtre, le GPU et la présentation
//!   restent dans l'application, et la façade ne dépend pas d'elle.
//! - Deux features Cargo seulement, actives par défaut : `threads` (hachage de la préparation sur
//!   un second fil, pré-calcul P0 à fil `p0::FramePipeline` et `runtime::offscreen`) et `timing`
//!   (durées du rendu FF1). Sans elles (émetteur WebAssembly `crates/web-tx`, IND-I3-02), la
//!   façade compile pour `wasm32-unknown-unknown` : préparation mono-fil aux empreintes
//!   identiques, rendu FF1 sans lecture d'horloge ; le runtime à fils y compile encore mais n'y
//!   sert pas (seules ses parties pures : `runtime::surface`, `runtime::fast_settings`,
//!   `runtime::fast_prod::producer_and_renderer`). `fs`, `rayon` et `experimental` restent
//!   toujours actives (rayon se replie sur le fil appelant en wasm, mesuré à MIG-9a) ; P0 et FF1
//!   sont toujours compilés, les codes expérimentaux se refusent à l'exécution
//!   ([`ff1::Ff1CodeSet`]).
//! - Système de fichiers évitable depuis MIG-9b ([`TxSession::from_source`] émet une source sans
//!   chemin) ; rayon et, par défaut, horloge système dans le rendu FF1.
//! - Engagements envers des bibliothèques tierces : [`ff1::Ff1Renderer::set_thread_pool`] prend
//!   un `rayon::ThreadPool` (feature `rayon` envisagée, dérogation DEP-3 du rendu jusqu'à
//!   MIG-9) ; les états sérialisés de reprise (`save_state`, `restore_state`) sont des octets
//!   opaques sans version publique.
//! - Graphe de dépendances : le format et le rendu FF1 viennent de `vq-ff1` depuis MIG-4, le
//!   modulateur et le profil P0 de `vq-p0` depuis MIG-5 ; ni `vq-fast` (réception FF1), ni
//!   `vq-phy` (réception P0), ni `vq-rx`, ni `vq-ffi`, ni `vorqalux-rx` n'y figurent (règle
//!   DEP-1, contrôle bloquant de `tools/ci.sh` depuis MIG-6). Le runtime (MIG-8c) ajoute serde
//!   et serde_json (journaux JSON) ; rayon, sha2 et thiserror y étaient déjà par `vq-sched` et
//!   `vq-ff1`. Ni clap ni code propre à Windows.
//!
//! ## Exemple : premiers paquets P0 d'une émission
//!
//! ```no_run
//! # fn main() -> Result<(), vorqalux_tx::TxError> {
//! use std::sync::atomic::AtomicBool;
//! use vorqalux_tx::p0::{BroadcastConfig, Broadcaster, LaneSet, Modulator};
//! use vorqalux_tx::{TxConfig, TxSession};
//!
//! let annuler = AtomicBool::new(false);
//! let session = TxSession::open(
//!     std::path::Path::new("fichier.bin"),
//!     &TxConfig::default(),
//!     &mut |fait, total| println!("préparation {fait}/{total}"),
//!     &annuler,
//! )?;
//! let mut diffuseur = Broadcaster::new(session, BroadcastConfig::p0_120hz(LaneSet::ALL))?;
//! let mut modulateur = Modulator::new();
//! for _ in 0..4 {
//!     let image = diffuseur.step()?; // présentation suivante
//!     modulateur.render(&image.state);
//!     let _srgb: &[u8] = modulateur.srgb8(); // canvas sRGB 8 bits à placer à l'écran
//! }
//! # Ok(()) }
//! ```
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
//! use vq_phy::Demodulator; // vq-phy (réception P0) non plus, depuis MIG-5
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
/// recherche ; le modulateur est dans `vq-p0` depuis MIG-5 (`vq_phy::modulator` le réexporte).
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
/// de l'émission tirée par l'hôte ([`runtime::host`], descendu de la liaison JNI d'émission à
/// l'étape MIG-10b : préparation, tampons d'états fournis par l'hôte, synchronisation verticale,
/// arrêt immédiat, bilan). Ce sont les modules
/// du moteur de `apps/desktop`, descendus ici à l'étape MIG-8c
/// (`docs/product/SDK_ARCHITECTURE.md` § 17) par simple déplacement, sans changement de
/// comportement. L'hôte passe à chaque point d'entrée sa [`runtime::TxPlatform`] (horloge,
/// fréquence et libellé de son compteur, crochet de démarrage des fils, identité du logiciel) ;
/// [`runtime::TxPlatform::PORTABLE`] ne sert qu'aux tests. Ce module n'est pas couvert par la
/// liste blanche et tout peut y changer sans préavis (API prévue :
/// `docs/product/PUBLIC_API_DESIGN.md`).
#[allow(missing_docs)]
pub mod runtime;

/// Éléments employés par le calcul de cadence de l'émetteur de bureau, hors liste blanche :
/// aucune promesse de stabilité, chemins susceptibles de disparaître sans préavis.
#[doc(hidden)]
pub mod interne {
    pub use vq_sched::{joint_slice, MANIFEST_CYCLE_SLOTS};
}
