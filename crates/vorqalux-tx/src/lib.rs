//! # `vorqalux-tx` : façade d'émission VORQALUX
//!
//! **Prototype de recherche. API 0.x instable.** Cette crate est l'étape MIG-1b du plan de
//! migration (`docs/product/SDK_ARCHITECTURE.md` § 17) : elle **réexporte** le moteur d'émission
//! existant, par une liste blanche explicite, sans aucun code propre. Aucun format, aucun
//! identifiant, aucun algorithme ni aucun comportement d'émission n'est changé : appeler un
//! élément par la façade revient exactement à l'appeler dans sa crate d'origine (mêmes types,
//! pas d'enveloppe).
//!
//! Transfert écran vers caméra, sans canal de retour : l'émetteur est aveugle, rien ici ne
//! dépend d'un récepteur ni n'en reflète la progression ; aucun accès réseau. La façade produit
//! des **tampons CPU** (image de luminance FF1, canvas sRGB 8 bits P0) : l'affichage (fenêtre,
//! GPU, cadence de l'écran) reste à l'application.
//!
//! Le paquet de l'application de bureau, qui portait ce nom jusqu'à MIG-1b, s'appelle désormais
//! `vorqalux-desktop` ; son binaire garde le nom `vorqalux-tx` (renommage prévu au jalon I2,
//! `SDK_ARCHITECTURE.md` § 15).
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
//! | [`content`] | fichier préparé et erreurs de contenu remontées par la session (fichier modifié pendant l'émission) | `vq-content` |
//! | [`wire`] | paquets V1 et manifeste V1 produits par la session | `vq-wire` |
//! | [`p0`] | P0 (EXPÉRIMENTAL) : voies, diffuseur et horloge de présentation, pré-calcul borné à fil, modulateur, disposition à l'écran, constantes du canvas | `vq-sched`, `vq-phy` |
//! | [`ff1`] | FF1 et FF1-H (EXPÉRIMENTAUX) : carrousel et producteur d'états, format, géométrie, programme de types, bandeau, rendu des états, jeu de codes LDPC admis (`Ff1CodeSet`) | `vq-sched`, `vq-ff1` (`Ff1CodeSet` : `vq-softfec`, réexporté par `vq-ff1`) |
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
//! bureau (tranche de la fenêtre conjointe, période du manifeste), qui descendront avec son
//! runtime (MIG-8c). Aucune promesse : ces chemins peuvent disparaître sans préavis.
//!
//! ## Ce que la façade ne fait pas encore
//!
//! - Aucune des API proposées par `docs/product/PUBLIC_API_DESIGN.md` (`TxConfig` public unifié,
//!   événements, `Source`, recommandations d'affichage, codes d'erreur numériques stables)
//!   n'existe : seule l'API interne actuelle est réexportée.
//! - Pas de runtime d'émission : la cadence, le pré-calcul FF1 à fils, les journaux d'émission
//!   (`txlog`) et le chemin hors écran vivent encore dans l'application de bureau
//!   (`apps/desktop`) et descendront ici à MIG-8c ; la façade ne dépend pas de l'application.
//! - Pas de features Cargo (`experimental`, `fs`, `threads`, `rayon`…) : P0 et FF1 sont toujours
//!   compilés, les codes expérimentaux se refusent à l'exécution ([`ff1::Ff1CodeSet`]).
//! - Système de fichiers obligatoire ([`TxSession::open`] prend un chemin et garde le fichier
//!   ouvert), fil de travail dans [`p0::FramePipeline`], rayon et horloge système dans le rendu
//!   FF1 : rien n'est portable vers `wasm32` (MIG-9).
//! - Engagements envers des bibliothèques tierces : [`ff1::Ff1Renderer::set_thread_pool`] prend
//!   un `rayon::ThreadPool` (feature `rayon` envisagée, dérogation DEP-3 du rendu jusqu'à
//!   MIG-9) ; les états sérialisés de reprise (`save_state`, `restore_state`) sont des octets
//!   opaques sans version publique.
//! - Graphe de dépendances : il contient encore la crate mixte `vq-phy`, qui porte aussi la
//!   réception P0 (la façade n'en réexporte que la part format et émission ; `vq-ff1` en tire
//!   les motifs ArUco du rendu). La règle DEP-1 n'est donc pas encore tenue :
//!   `tools/check_deps.py` signale ce lien, levé quand le modulateur sort dans `vq-p0` (MIG-5) ;
//!   le contrôle devient bloquant à MIG-6. Le format et le rendu FF1 viennent de `vq-ff1`
//!   depuis MIG-4 : `vq-fast` (réception FF1) n'y figure plus. Ni `vq-rx`, ni `vq-ffi`, ni
//!   `vorqalux-rx` n'y figurent.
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

#![forbid(unsafe_code)]
#![warn(missing_docs)]

// --- Session d'émission (vq-sched, couche 2) --------------------------------------------------

pub use vq_sched::{
    Geometry, PolicyChoice, SchedError, TxConfig, TxError, TxSession, TxStats, MAX_ENCODER_CACHE,
};

/// Fichier préparé (SHA-256, racine Merkle, nombre de chunks) et erreurs de contenu.
///
/// La préparation est faite par [`TxSession::open`](crate::TxSession::open) ; `SourceChange`
/// décrit la modification du fichier source qui arrête une émission.
pub mod content {
    pub use vq_content::{ContentError, Prepared, SourceChange};
}

/// Paquets et manifeste du transport commun, tels que la session les produit.
pub mod wire {
    pub use vq_wire::{ManifestV1, PacketType, PacketV1, WireError};
}

/// Émission du profil P0 (EXPÉRIMENTAL HISTORIQUE, ADR 0014) : quatre voies, horloge de
/// présentation, état optique de 18 tuiles, modulateur vers un canvas sRGB 8 bits.
///
/// Les modules d'origine `vq_sched::broadcast` et `vq_phy::modulator` restent ceux de la
/// recherche ; le modulateur ira dans `vq-p0` à MIG-5 (chemins d'origine conservés par réexport).
pub mod p0 {
    pub use vq_phy::profile::{Rect, CANVAS_H, CANVAS_W, SUB, TILE_COUNT};
    pub use vq_phy::srgb::NEUTRAL_FILL_SRGB8;
    pub use vq_phy::{Canvas, FrameState, LaneWord, LayoutError, Modulator, ScreenLayout};
    pub use vq_sched::{
        BroadcastConfig, BroadcastCounters, Broadcaster, DataId, FramePipeline, Lane, LaneSet,
        PipelineEvent, StateSummary, ThroughputEstimate, TickFrame, CODEWORD_BYTES,
        FRAGMENTS_PER_SYMBOL, FRAGMENT_PAYLOAD_BYTES, PACKET_BYTES, SYMBOL_BYTES, TILES_PER_STATE,
    };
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
    pub use vq_sched::{
        BlockSpec, CriterionEPrediction, CriterionERatio, FastCarousel, FastConfig, FastParams,
        FastProgram, Ff1StateProducer, ProducedState, SymbolGroup, TypeShape, CRITERION_E_ARRIVALS,
        CRITERION_E_LIMIT, DEFAULT_EPSILON_PPM, DEFAULT_FAST_WINDOW, MAX_CATCHUP_PERMILLE,
        MAX_FAST_WINDOW, MAX_FAST_WINDOW_MULTI,
    };
}

/// Éléments employés par le calcul de cadence de l'émetteur de bureau, hors liste blanche :
/// aucune promesse de stabilité, chemins susceptibles de disparaître sans préavis.
#[doc(hidden)]
pub mod interne {
    pub use vq_sched::{joint_slice, MANIFEST_CYCLE_SLOTS};
}
