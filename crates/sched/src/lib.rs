//! `vq-sched` : ordonnancement et session d'émission VORQALUX (contrat `docs/ARCHITECTURE.md`
//! §3.4).
//!
//! - [`policy`] : trait [`SchedulePolicy`], carrousel [`P0Carousel`] à l'ordre exact du
//!   DOSSIER §7.1 (profil P0 conforme), [`JointPolicy`] (fenêtre conjointe des quatre voies,
//!   hors P0), ordonnancement par défaut de l'émetteur depuis l'ADR 0010, et variantes
//!   **expérimentales** séparées ([`R1sAffinePolicy`], [`InterleavedPolicy`],
//!   [`StaggeredPolicy`], cette dernière gardée comme ablation de l'ADR 0010) ; états
//!   sérialisables pour reprise du TX ;
//! - [`packet_sim`] : banc de simulation logique au niveau paquet (temps de fin, ressources
//!   du récepteur) servant à comparer les ordonnancements ;
//! - [`session`] : [`TxSession`] ; fichier (ou source de `vq-content`) gardé ouvert,
//!   préparation SHA-256/Merkle, manifeste, cache LRU borné d'encodeurs RaptorQ,
//!   `next_packet(lane)` ;
//! - [`broadcast`] : [`Broadcaster`] ; horloge de présentation (tenues B / détails), 18 paquets
//!   par mise à jour de voie affectés aux tuiles en ordre ligne-major ;
//! - `pipeline` (feature `threads`) : `FramePipeline` ; pré-calcul borné sur un thread de
//!   travail pour ne jamais bloquer une présentation ;
//! - [`fast`] : profil rapide FF1 (ADR 0012 D5, lot L4) ; [`FastCarousel`] (une voie, fenêtre de
//!   W chunks, quota D5 par passage, réparations neuves à chaque tour, rattrapage ρ, état
//!   sérialisable) et [`Ff1StateProducer`] (charges des blocs de chaque état, prêtes pour le
//!   rendu `vq_ff1::Ff1Renderer`), servi par [`TxSession::symbols_into`].
//!
//! L'émetteur est aveugle : rien ici ne dépend d'un récepteur ni n'en reflète la progression.
//!
//! Features, actives par défaut (étape MIG-9b) : `fs` (`TxSession::open` sur un chemin) et
//! `threads` (`FramePipeline`, préparation à deux fils) ; sans elles, [`TxSession::from_source`]
//! et la préparation mono-fil de `vq-content` restent disponibles. Étape MIG-9e, actives par
//! défaut aussi, simples relais vers `vq-ff1` (et `vq-p0`) : `rayon`, `timing` et `experimental`
//! (règle DEP-6 : codes FF1 expérimentaux 4 à 6, profil P1) ; sans elles, [`Ff1StateProducer`]
//! produit les mêmes états sans tirer ni rayon ni lecture d'horloge (WebAssembly).

#![forbid(unsafe_code)]

pub mod broadcast;
mod error;
pub mod fast;
pub mod packet_sim;
#[cfg(feature = "threads")]
pub mod pipeline;
pub mod policy;
pub mod session;

pub use broadcast::{
    BroadcastConfig, BroadcastCounters, Broadcaster, DataId, LaneSet, StateSummary,
    ThroughputEstimate, TickFrame, CODEWORD_BYTES, FRAGMENTS_PER_SYMBOL, FRAGMENT_PAYLOAD_BYTES,
    MANIFEST_CYCLE_SLOTS, PACKET_BYTES, SYMBOL_BYTES, TILES_PER_STATE,
};
pub use error::{SchedError, TxError};
pub use fast::{
    BlockSpec, CriterionEPrediction, CriterionERatio, FastCarousel, FastConfig, FastParams,
    FastProgram, Ff1StateProducer, ProducedState, SymbolGroup, TypeShape, CATCHUP_ESI_BASE,
    CRITERION_E_ARRIVALS, CRITERION_E_LIMIT, DEFAULT_EPSILON_PPM, DEFAULT_FAST_WINDOW,
    MAX_CATCHUP_PERMILLE, MAX_FAST_TYPES, MAX_FAST_WINDOW, MAX_FAST_WINDOW_MULTI,
};
#[cfg(feature = "threads")]
pub use pipeline::{FramePipeline, PipelineEvent};
pub use policy::{
    joint_slice, r1s_affine_params, Geometry, InterleavedPolicy, JointPolicy, LaneState,
    P0Carousel, PacketSpec, PolicyKind, R1sAffinePolicy, SchedulePolicy, StaggeredPolicy,
    DEFAULT_JOINT_WINDOW, DEFAULT_STAGGERED_WINDOW, POLICY_STATE_LEN, R1S_DOMAIN,
};
pub use session::{
    PolicyChoice, TxConfig, TxSession, TxStats, MAX_ENCODER_CACHE, MAX_INTERLEAVE_WINDOW,
    MAX_JOINT_WINDOW,
};
/// Voies P0, définies dans `vq-p0`.
pub use vq_p0::Lane;

#[cfg(test)]
mod send_checks {
    // Le pré-calcul déplace la session sur un autre thread : elle doit rester `Send`.
    fn assert_send<T: Send>() {}
    #[test]
    fn session_types_are_send() {
        assert_send::<crate::TxSession>();
        assert_send::<crate::Broadcaster>();
        assert_send::<crate::TxError>();
        assert_send::<crate::Ff1StateProducer>();
    }
}
