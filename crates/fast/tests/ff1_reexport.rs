//! Étape MIG-4 (`docs/product/SDK_ARCHITECTURE.md` § 17) : les modules de format (`header`,
//! `interleave`, `labgen`, `layout`, `ff1::{banner, geometry, packet, program, render}`) et les
//! constantes et fonctions de `ff1` vivent dans `vq-ff1` ; `vq-fast` les réexporte sous leurs
//! anciens chemins. Ce test vérifie à la compilation que chaque ancien chemin désigne le MÊME
//! élément (identité, pas une copie) :
//!
//! - types : une fonction identité ne compile que si les deux chemins désignent le même type ;
//! - fonctions : `meme(a, b)` exige que `a` et `b` aient le même type d'élément de fonction, ce
//!   qui n'est vrai que pour une seule et même fonction (deux fonctions distinctes ont des types
//!   distincts, même à signature égale) ;
//! - constantes : même type et même valeur.

macro_rules! meme_type {
    ($($ancien:ty => $nouveau:ty),* $(,)?) => {
        $( const _: fn($nouveau) -> $ancien = |x| x; )*
    };
}

meme_type! {
    // ff1 (racine de vq-ff1)
    vq_fast::ff1::Ff1Header => vq_ff1::Ff1Header,
    vq_fast::ff1::Ff1Renderer => vq_ff1::Ff1Renderer,
    vq_fast::ff1::Ff1CodeSet => vq_ff1::Ff1CodeSet,
    // ff1::banner
    vq_fast::ff1::banner::Ff1Header => vq_ff1::banner::Ff1Header,
    vq_fast::ff1::banner::SessionKey => vq_ff1::banner::SessionKey,
    vq_fast::ff1::banner::BannerError => vq_ff1::banner::BannerError,
    // ff1::geometry
    vq_fast::ff1::geometry::Ff1Format => vq_ff1::geometry::Ff1Format,
    vq_fast::ff1::geometry::FormatError => vq_ff1::geometry::FormatError,
    vq_fast::ff1::geometry::Capacity => vq_ff1::geometry::Capacity,
    vq_fast::ff1::geometry::Ff1Permutation => vq_ff1::geometry::Ff1Permutation,
    vq_fast::ff1::geometry::KnownCell => vq_ff1::geometry::KnownCell,
    vq_fast::ff1::geometry::Ff1Geometry => vq_ff1::geometry::Ff1Geometry,
    vq_fast::ff1::geometry::Ff1GeometryCache => vq_ff1::geometry::Ff1GeometryCache,
    vq_fast::calib::pilots::KnownCell => vq_ff1::geometry::KnownCell,
    // ff1::packet
    vq_fast::ff1::packet::BlockKind => vq_ff1::packet::BlockKind,
    vq_fast::ff1::packet::BlockHeader => vq_ff1::packet::BlockHeader,
    vq_fast::ff1::packet::PacketError => vq_ff1::packet::PacketError,
    vq_fast::ff1::packet::BlockView<'static> => vq_ff1::packet::BlockView<'static>,
    // ff1::program
    vq_fast::ff1::program::Ff1Type => vq_ff1::program::Ff1Type,
    vq_fast::ff1::program::ProgramEntry => vq_ff1::program::ProgramEntry,
    vq_fast::ff1::program::ProgramError => vq_ff1::program::ProgramError,
    vq_fast::ff1::program::Ff1Program => vq_ff1::program::Ff1Program,
    // ff1::render
    vq_fast::ff1::render::RenderError => vq_ff1::render::RenderError,
    vq_fast::ff1::render::RenderTimes => vq_ff1::render::RenderTimes,
    vq_fast::ff1::render::Ff1Renderer => vq_ff1::render::Ff1Renderer,
    // header, layout (trame lab-frame)
    vq_fast::header::LabHeader => vq_ff1::header::LabHeader,
    vq_fast::layout::Rect => vq_ff1::layout::Rect,
    vq_fast::layout::HeaderPlacement => vq_ff1::layout::HeaderPlacement,
    vq_fast::layout::FrameLayout => vq_ff1::layout::FrameLayout,
    vq_fast::layout::CellGrid => vq_ff1::layout::CellGrid,
    vq_fast::layout::CondFormat => vq_ff1::layout::CondFormat,
    vq_fast::front::CondFormat => vq_ff1::layout::CondFormat,
    vq_fast::CondFormat => vq_ff1::layout::CondFormat,
    vq_fast::CellGrid => vq_ff1::layout::CellGrid,
    vq_fast::FrameLayout => vq_ff1::layout::FrameLayout,
    vq_fast::HeaderPlacement => vq_ff1::layout::HeaderPlacement,
}

/// Ne compile que si `a` et `b` ont le même type (pour une fonction : la même fonction).
fn meme<T>(_a: T, _b: T) {}

#[test]
fn fonctions_reexportees_sont_les_memes() {
    // Racine de ff1.
    meme(vq_fast::ff1::flags_valid, vq_ff1::flags_valid);
    meme(vq_fast::ff1::flags_period, vq_ff1::flags_period);
    meme(vq_fast::ff1::mixed_flags, vq_ff1::mixed_flags);
    meme(vq_fast::ff1::tag_u64, vq_ff1::tag_u64);
    meme(vq_fast::ff1::scramble_seed, vq_ff1::scramble_seed);
    meme(vq_fast::ff1::stream_key, vq_ff1::stream_key);
    meme(vq_fast::ff1::pilot_levels, vq_ff1::pilot_levels);
    meme(vq_fast::ff1::pilot_levels_into, vq_ff1::pilot_levels_into);
    meme(vq_fast::ff1::pad_bit, vq_ff1::pad_bit);
    meme(vq_fast::ff1::mire_payload, vq_ff1::mire_payload);
    meme(vq_fast::ff1::mire_payload_into, vq_ff1::mire_payload_into);
    meme(vq_fast::ff1::cond_format, vq_ff1::cond_format);
    meme(vq_fast::ff1::render_state, vq_ff1::render_state);
    // Modules.
    meme(vq_fast::header::message_bits, vq_ff1::header::message_bits);
    meme(
        vq_fast::header::decode_message,
        vq_ff1::header::decode_message,
    );
    meme(vq_fast::header::decode_bits, vq_ff1::header::decode_bits);
    meme(
        vq_fast::interleave::permutation,
        vq_ff1::interleave::permutation,
    );
    meme(
        vq_fast::interleave::lab_state,
        vq_ff1::interleave::lab_state,
    );
    meme(vq_fast::interleave::ff1, vq_ff1::interleave::ff1);
    meme(
        vq_fast::interleave::apply::<u8>,
        vq_ff1::interleave::apply::<u8>,
    );
    meme(vq_fast::labgen::absorb, vq_ff1::labgen::absorb);
    meme(vq_fast::labgen::stream_key, vq_ff1::labgen::stream_key);
    meme(vq_fast::labgen::symbol, vq_ff1::labgen::symbol);
    meme(vq_fast::labgen::pilot_levels, vq_ff1::labgen::pilot_levels);
    meme(vq_fast::labgen::gray, vq_ff1::labgen::gray);
    meme(vq_fast::labgen::gray_inverse, vq_ff1::labgen::gray_inverse);
    meme(
        vq_fast::ff1::packet::payload_len,
        vq_ff1::packet::payload_len,
    );
    meme(
        vq_fast::ff1::packet::build_payload,
        vq_ff1::packet::build_payload,
    );
    meme(
        vq_fast::ff1::packet::padding_payload,
        vq_ff1::packet::padding_payload,
    );
    meme(
        vq_fast::ff1::program::most_robust_of,
        vq_ff1::program::most_robust_of,
    );
    meme(
        vq_fast::ff1::render::render_state,
        vq_ff1::render::render_state,
    );
}

#[test]
fn constantes_reexportees_ont_meme_type_et_valeur() {
    macro_rules! meme_valeur {
        ($($a:expr => $b:expr),* $(,)?) => {
            $( meme(&$a, &$b); assert_eq!($a, $b, stringify!($a)); )*
        };
    }
    meme_valeur! {
        vq_fast::ff1::VERSION => vq_ff1::VERSION,
        vq_fast::ff1::FLAG_MIRE => vq_ff1::FLAG_MIRE,
        vq_fast::ff1::FLAG_MIXED => vq_ff1::FLAG_MIXED,
        vq_fast::ff1::FLAGS_PERIOD_MASK => vq_ff1::FLAGS_PERIOD_MASK,
        vq_fast::ff1::FLAGS_PERIOD_SHIFT => vq_ff1::FLAGS_PERIOD_SHIFT,
        vq_fast::ff1::FLAGS_KNOWN => vq_ff1::FLAGS_KNOWN,
        vq_fast::ff1::PILOT_SPACING => vq_ff1::PILOT_SPACING,
        vq_fast::ff1::LEVEL_CODES => vq_ff1::LEVEL_CODES,
        vq_fast::ff1::RAMP => vq_ff1::RAMP,
        vq_fast::ff1::GEN_COND => vq_ff1::GEN_COND,
        vq_fast::ff1::STREAM_PILOT => vq_ff1::STREAM_PILOT,
        vq_fast::ff1::STREAM_PAD => vq_ff1::STREAM_PAD,
        vq_fast::ff1::STREAM_MIRE => vq_ff1::STREAM_MIRE,
        vq_fast::ff1::COUNTER_CYCLE => vq_ff1::COUNTER_CYCLE,
        vq_fast::ff1::NOMINAL_STATES_PER_S => vq_ff1::NOMINAL_STATES_PER_S,
        vq_fast::ff1::MAX_TYPES => vq_ff1::MAX_TYPES,
        vq_fast::ff1::geometry::DEFAULT_CELL_PX => vq_ff1::geometry::DEFAULT_CELL_PX,
        vq_fast::ff1::geometry::DEFAULT_MODULE => vq_ff1::geometry::DEFAULT_MODULE,
        vq_fast::ff1::packet::SYMBOL_LEN => vq_ff1::packet::SYMBOL_LEN,
        vq_fast::ff1::packet::MAX_ESI => vq_ff1::packet::MAX_ESI,
        vq_fast::ff1::program::PERIODS => vq_ff1::program::PERIODS,
        vq_fast::ff1::render::BACKGROUND => vq_ff1::render::BACKGROUND,
        vq_fast::header::HEADER_BITS => vq_ff1::header::HEADER_BITS,
        vq_fast::layout::HEADER_COLS => vq_ff1::layout::HEADER_COLS,
        vq_fast::labgen::STREAM_PILOT => vq_ff1::labgen::STREAM_PILOT,
        vq_fast::interleave::FF1_PERM_SEED => vq_ff1::interleave::FF1_PERM_SEED,
    }
    // Une valeur construite par un chemin s'emploie telle quelle par l'autre.
    let f: vq_fast::ff1::Ff1Format = vq_ff1::Ff1Format::default_for(1280, 720);
    assert_eq!(f, vq_fast::ff1::Ff1Format::default_for(1280, 720));
}
