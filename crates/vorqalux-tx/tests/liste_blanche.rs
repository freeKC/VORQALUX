//! Identité des éléments de la liste blanche de `vorqalux-tx` (étape MIG-1b) : chaque type
//! réexporté est le type d'origine (contrôle À LA COMPILATION : une enveloppe ou un aiguillage
//! vers un autre type ne compilerait pas), chaque constante a le type et la valeur d'origine,
//! chaque fonction a la signature d'origine. L'absence des éléments de réception est contrôlée
//! par les doc-tests `compile_fail` de `src/lib.rs`.

#![allow(clippy::type_complexity)]

use std::fmt::Debug;

/// Pour chaque couple, une fonction identité `façade -> origine` : ne compile que si les deux
/// chemins désignent le même type.
macro_rules! meme_type {
    ($($f:ty => $o:ty),* $(,)?) => {
        $( const _: fn($f) -> $o = |x| x; )*
    };
}

meme_type! {
    // racine
    vorqalux_tx::TxSession => vq_sched::TxSession,
    vorqalux_tx::TxConfig => vq_sched::TxConfig,
    vorqalux_tx::TxStats => vq_sched::TxStats,
    vorqalux_tx::TxError => vq_sched::TxError,
    vorqalux_tx::SchedError => vq_sched::SchedError,
    vorqalux_tx::PolicyChoice => vq_sched::PolicyChoice,
    vorqalux_tx::Geometry => vq_sched::Geometry,
    // content
    vorqalux_tx::content::Prepared => vq_content::Prepared,
    vorqalux_tx::content::ContentError => vq_content::ContentError,
    vorqalux_tx::content::SourceChange => vq_content::SourceChange,
    vorqalux_tx::content::SourceStamp => vq_content::SourceStamp,
    vorqalux_tx::content::MemorySource => vq_content::MemorySource,
    Box<dyn vorqalux_tx::content::Source + Send> => Box<dyn vq_content::Source + Send>,
    // wire
    vorqalux_tx::wire::PacketV1 => vq_wire::PacketV1,
    vorqalux_tx::wire::PacketType => vq_wire::PacketType,
    vorqalux_tx::wire::ManifestV1 => vq_wire::ManifestV1,
    vorqalux_tx::wire::WireError => vq_wire::WireError,
    // p0
    vorqalux_tx::p0::Lane => vq_p0::Lane,
    vorqalux_tx::p0::LaneSet => vq_sched::LaneSet,
    vorqalux_tx::p0::BroadcastConfig => vq_sched::BroadcastConfig,
    vorqalux_tx::p0::Broadcaster => vq_sched::Broadcaster,
    vorqalux_tx::p0::BroadcastCounters => vq_sched::BroadcastCounters,
    vorqalux_tx::p0::TickFrame => vq_sched::TickFrame,
    vorqalux_tx::p0::StateSummary => vq_sched::StateSummary,
    vorqalux_tx::p0::DataId => vq_sched::DataId,
    vorqalux_tx::p0::ThroughputEstimate => vq_sched::ThroughputEstimate,
    vorqalux_tx::p0::FramePipeline => vq_sched::FramePipeline,
    vorqalux_tx::p0::PipelineEvent => vq_sched::PipelineEvent,
    vorqalux_tx::p0::Modulator => vq_p0::Modulator,
    vorqalux_tx::p0::FrameState => vq_p0::FrameState,
    vorqalux_tx::p0::Canvas => vq_p0::Canvas,
    vorqalux_tx::p0::LaneWord => vq_p0::LaneWord,
    vorqalux_tx::p0::ScreenLayout => vq_p0::ScreenLayout,
    vorqalux_tx::p0::LayoutError => vq_p0::LayoutError,
    vorqalux_tx::p0::Rect => vq_p0::profile::Rect,
    // ff1
    vorqalux_tx::ff1::Ff1StateProducer => vq_sched::Ff1StateProducer,
    vorqalux_tx::ff1::ProducedState<'static> => vq_sched::ProducedState<'static>,
    vorqalux_tx::ff1::BlockSpec => vq_sched::BlockSpec,
    vorqalux_tx::ff1::SymbolGroup => vq_sched::SymbolGroup,
    vorqalux_tx::ff1::FastConfig => vq_sched::FastConfig,
    vorqalux_tx::ff1::FastCarousel => vq_sched::FastCarousel,
    vorqalux_tx::ff1::FastParams => vq_sched::FastParams,
    vorqalux_tx::ff1::FastProgram => vq_sched::FastProgram,
    vorqalux_tx::ff1::TypeShape => vq_sched::TypeShape,
    vorqalux_tx::ff1::CriterionEPrediction => vq_sched::CriterionEPrediction,
    vorqalux_tx::ff1::CriterionERatio => vq_sched::CriterionERatio,
    vorqalux_tx::ff1::Ff1Renderer => vq_ff1::Ff1Renderer,
    vorqalux_tx::ff1::RenderError => vq_ff1::RenderError,
    vorqalux_tx::ff1::RenderTimes => vq_ff1::render::RenderTimes,
    vorqalux_tx::ff1::Ff1Format => vq_ff1::Ff1Format,
    vorqalux_tx::ff1::Ff1CodeSet => vq_ff1::Ff1CodeSet,
    vorqalux_tx::ff1::FormatError => vq_ff1::FormatError,
    vorqalux_tx::ff1::Capacity => vq_ff1::geometry::Capacity,
    vorqalux_tx::ff1::Ff1Geometry => vq_ff1::Ff1Geometry,
    vorqalux_tx::ff1::Ff1GeometryCache => vq_ff1::Ff1GeometryCache,
    vorqalux_tx::ff1::Ff1Program => vq_ff1::Ff1Program,
    vorqalux_tx::ff1::Ff1Type => vq_ff1::Ff1Type,
    vorqalux_tx::ff1::ProgramError => vq_ff1::ProgramError,
    vorqalux_tx::ff1::Ff1Header => vq_ff1::Ff1Header,
}

/// Même type (inférence commune) et même valeur.
fn meme<T: PartialEq + Debug>(facade: T, origine: T) {
    assert_eq!(facade, origine);
}

#[test]
fn constantes_identiques() {
    use vorqalux_tx::{ff1, p0};
    meme(vorqalux_tx::MAX_ENCODER_CACHE, vq_sched::MAX_ENCODER_CACHE);
    meme(p0::CODEWORD_BYTES, vq_sched::CODEWORD_BYTES);
    meme(p0::FRAGMENTS_PER_SYMBOL, vq_sched::FRAGMENTS_PER_SYMBOL);
    meme(p0::FRAGMENT_PAYLOAD_BYTES, vq_sched::FRAGMENT_PAYLOAD_BYTES);
    meme(p0::PACKET_BYTES, vq_sched::PACKET_BYTES);
    meme(p0::SYMBOL_BYTES, vq_sched::SYMBOL_BYTES);
    meme(p0::TILES_PER_STATE, vq_sched::TILES_PER_STATE);
    meme(p0::CANVAS_W, vq_p0::profile::CANVAS_W);
    meme(p0::CANVAS_H, vq_p0::profile::CANVAS_H);
    meme(p0::SUB, vq_p0::profile::SUB);
    meme(p0::TILE_COUNT, vq_p0::profile::TILE_COUNT);
    meme(p0::NEUTRAL_FILL_SRGB8, vq_p0::srgb::NEUTRAL_FILL_SRGB8);
    meme(ff1::CRITERION_E_ARRIVALS, vq_sched::CRITERION_E_ARRIVALS);
    meme(ff1::CRITERION_E_LIMIT, vq_sched::CRITERION_E_LIMIT);
    meme(ff1::DEFAULT_EPSILON_PPM, vq_sched::DEFAULT_EPSILON_PPM);
    meme(ff1::DEFAULT_FAST_WINDOW, vq_sched::DEFAULT_FAST_WINDOW);
    meme(ff1::MAX_CATCHUP_PERMILLE, vq_sched::MAX_CATCHUP_PERMILLE);
    meme(ff1::MAX_FAST_WINDOW, vq_sched::MAX_FAST_WINDOW);
    meme(ff1::MAX_FAST_WINDOW_MULTI, vq_sched::MAX_FAST_WINDOW_MULTI);
    meme(ff1::BACKGROUND, vq_ff1::render::BACKGROUND);
    meme(ff1::DEFAULT_CELL_PX, vq_ff1::geometry::DEFAULT_CELL_PX);
    meme(ff1::DEFAULT_MODULE, vq_ff1::geometry::DEFAULT_MODULE);
    meme(ff1::MAX_TYPES, vq_ff1::MAX_TYPES);
    meme(ff1::PROFILE_ID, vq_ff1::PROFILE_ID);
    meme(ff1::PROFILE_REVISION, vq_ff1::PROFILE_REVISION);
    meme(ff1::VERSION, vq_ff1::VERSION);
    meme(
        vorqalux_tx::interne::MANIFEST_CYCLE_SLOTS,
        vq_sched::MANIFEST_CYCLE_SLOTS,
    );
}

#[test]
fn fonctions_de_signature_identique() {
    let rendu: fn(&vq_ff1::Ff1Header, &[&[u8]]) -> Result<Vec<u8>, vq_ff1::RenderError> =
        vorqalux_tx::ff1::render_state;
    let tranche: fn(&vq_sched::Geometry, vq_p0::Lane) -> u32 = vorqalux_tx::interne::joint_slice;
    // Même élément d'origine : mêmes résultats sur une entrée simple.
    let g = vq_sched::Geometry::new(3, 1025).expect("géométrie");
    assert_eq!(
        tranche(&g, vq_p0::Lane::B),
        vq_sched::joint_slice(&g, vq_p0::Lane::B)
    );
    let _ = rendu;
    // Constructeur depuis une source (MIG-9b) : signature d'origine.
    let depuis_source: fn(
        &str,
        Box<dyn vq_content::Source + Send>,
        &vq_sched::TxConfig,
        &mut dyn FnMut(u64, u64),
        &std::sync::atomic::AtomicBool,
    ) -> Result<vq_sched::TxSession, vq_sched::TxError> = vorqalux_tx::TxSession::from_source;
    let _ = depuis_source;
}
