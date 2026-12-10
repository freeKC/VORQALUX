//! Étape MIG-5 (`docs/product/SDK_ARCHITECTURE.md` § 17) : les modules de format et d'émission
//! P0 (`profile`, `aruco`, `haar`, `modulator`, `srgb`, `p1`) vivent dans `vq-p0` ; `vq-phy`
//! les réexporte entiers sous leurs anciens chemins, ainsi que ses réexports de tête. Ce test
//! vérifie à la compilation que chaque ancien chemin désigne le MÊME élément (identité, pas une
//! copie) :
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
    // Réexports de tête de vq-phy (format et émission).
    vq_phy::Canvas => vq_p0::Canvas,
    vq_phy::FrameState => vq_p0::FrameState,
    vq_phy::LaneReading => vq_p0::LaneReading,
    vq_phy::LaneWord => vq_p0::LaneWord,
    vq_phy::Modulator => vq_p0::Modulator,
    vq_phy::TileLanes => vq_p0::TileLanes,
    vq_phy::Lane => vq_p0::Lane,
    vq_phy::LayoutError => vq_p0::LayoutError,
    vq_phy::ScreenLayout => vq_p0::ScreenLayout,
    vq_phy::Canvas => vq_p0::modulator::Canvas,
    vq_phy::FrameState => vq_p0::modulator::FrameState,
    vq_phy::Modulator => vq_p0::modulator::Modulator,
    vq_phy::Lane => vq_p0::profile::Lane,
    vq_phy::LayoutError => vq_p0::srgb::LayoutError,
    vq_phy::ScreenLayout => vq_p0::srgb::ScreenLayout,
    // profile
    vq_phy::profile::Lane => vq_p0::profile::Lane,
    vq_phy::profile::MacroCell => vq_p0::profile::MacroCell,
    vq_phy::profile::Rect => vq_p0::profile::Rect,
    vq_phy::profile::PositionRole => vq_p0::profile::PositionRole,
    vq_phy::profile::CellKind => vq_p0::profile::CellKind,
    // haar
    vq_phy::haar::Coeffs => vq_p0::haar::Coeffs,
    // modulator
    vq_phy::modulator::LaneWord => vq_p0::modulator::LaneWord,
    vq_phy::modulator::TileLanes => vq_p0::modulator::TileLanes,
    vq_phy::modulator::Canvas => vq_p0::modulator::Canvas,
    vq_phy::modulator::FrameState => vq_p0::modulator::FrameState,
    vq_phy::modulator::Modulator => vq_p0::modulator::Modulator,
    vq_phy::modulator::LaneReading => vq_p0::modulator::LaneReading,
    vq_phy::modulator::LaneReading<vq_phy::p1::FineWord>
        => vq_p0::modulator::LaneReading<vq_p0::p1::FineWord>,
    // srgb
    vq_phy::srgb::LayoutError => vq_p0::srgb::LayoutError,
    vq_phy::srgb::ScreenLayout => vq_p0::srgb::ScreenLayout,
    // p1
    vq_phy::p1::FineWord => vq_p0::p1::FineWord,
    vq_phy::p1::TileFine => vq_p0::p1::TileFine,
    vq_phy::p1::FineLane => vq_p0::p1::FineLane,
    vq_phy::p1::P1FrameState => vq_p0::p1::P1FrameState,
    vq_phy::p1::P1Modulator => vq_p0::p1::P1Modulator,
}

/// Ne compile que si `a` et `b` ont le même type (pour une fonction : la même fonction).
fn meme<T>(_a: T, _b: T) {}

#[test]
fn fonctions_reexportees_sont_les_memes() {
    // profile
    meme(vq_phy::profile::tile_origin, vq_p0::profile::tile_origin);
    meme(vq_phy::profile::tile_rect, vq_p0::profile::tile_rect);
    meme(
        vq_phy::profile::data_zone_rect,
        vq_p0::profile::data_zone_rect,
    );
    meme(
        vq_phy::profile::position_local,
        vq_p0::profile::position_local,
    );
    meme(
        vq_phy::profile::local_position,
        vq_p0::profile::local_position,
    );
    meme(
        vq_phy::profile::position_cell,
        vq_p0::profile::position_cell,
    );
    meme(
        vq_phy::profile::position_role,
        vq_p0::profile::position_role,
    );
    meme(
        vq_phy::profile::data_bit_position,
        vq_p0::profile::data_bit_position,
    );
    meme(
        vq_phy::profile::pilot_position,
        vq_p0::profile::pilot_position,
    );
    meme(vq_phy::profile::pilot_bit, vq_p0::profile::pilot_bit);
    meme(vq_phy::profile::word_bit, vq_p0::profile::word_bit);
    meme(
        vq_phy::profile::data_bit_cell,
        vq_p0::profile::data_bit_cell,
    );
    meme(
        vq_phy::profile::cell_position,
        vq_p0::profile::cell_position,
    );
    meme(
        vq_phy::profile::subcell_macro,
        vq_p0::profile::subcell_macro,
    );
    meme(vq_phy::profile::marker_rect, vq_p0::profile::marker_rect);
    meme(
        vq_phy::profile::marker_quiet_rect,
        vq_p0::profile::marker_quiet_rect,
    );
    meme(
        vq_phy::profile::marker_corners,
        vq_p0::profile::marker_corners,
    );
    meme(
        vq_phy::profile::calibration_rect,
        vq_p0::profile::calibration_rect,
    );
    meme(vq_phy::profile::classify, vq_p0::profile::classify);
    // aruco
    meme(
        vq_phy::aruco::marker_cell_white,
        vq_p0::aruco::marker_cell_white,
    );
    meme(vq_phy::aruco::render_marker, vq_p0::aruco::render_marker);
    // haar
    meme(vq_phy::haar::synth, vq_p0::haar::synth);
    meme(vq_phy::haar::analyze_x4, vq_p0::haar::analyze_x4);
    meme(vq_phy::haar::analyze, vq_p0::haar::analyze);
    meme(vq_phy::haar::analyze_f32, vq_p0::haar::analyze_f32);
    meme(vq_phy::haar::level_b, vq_p0::haar::level_b);
    meme(vq_phy::haar::detail, vq_p0::haar::detail);
    meme(vq_phy::haar::p0_cell, vq_p0::haar::p0_cell);
    meme(vq_phy::haar::p1_children, vq_p0::haar::p1_children);
    // modulator (fonctions libres et constructeurs)
    meme(
        vq_phy::modulator::position_bits,
        vq_p0::modulator::position_bits,
    );
    meme(
        vq_phy::modulator::milli_to_f32,
        vq_p0::modulator::milli_to_f32,
    );
    meme(
        vq_phy::modulator::render_canvas,
        vq_p0::modulator::render_canvas,
    );
    meme(vq_phy::modulator::read_ideal, vq_p0::modulator::read_ideal);
    meme(vq_phy::Modulator::new, vq_p0::Modulator::new);
    meme(vq_phy::Modulator::layout, vq_p0::Modulator::layout);
    meme(vq_phy::Canvas::new, vq_p0::Canvas::new);
    meme(vq_phy::FrameState::inactive, vq_p0::FrameState::inactive);
    // srgb
    meme(vq_phy::srgb::linear_to_srgb, vq_p0::srgb::linear_to_srgb);
    meme(vq_phy::srgb::linear_to_srgb8, vq_p0::srgb::linear_to_srgb8);
    meme(vq_phy::srgb::srgb8_table, vq_p0::srgb::srgb8_table);
    meme(vq_phy::srgb::srgb8_of_milli, vq_p0::srgb::srgb8_of_milli);
    meme(vq_phy::ScreenLayout::fit, vq_p0::ScreenLayout::fit);
    // p1
    meme(vq_phy::p1::fine_bit, vq_p0::p1::fine_bit);
    meme(vq_phy::p1::fine_bit_location, vq_p0::p1::fine_bit_location);
    meme(vq_phy::p1::fine_pilot_bit, vq_p0::p1::fine_pilot_bit);
    meme(vq_phy::p1::fine_word_bit, vq_p0::p1::fine_word_bit);
    meme(
        vq_phy::p1::fine_position_bits,
        vq_p0::p1::fine_position_bits,
    );
    meme(vq_phy::p1::child_pixel, vq_p0::p1::child_pixel);
    meme(vq_phy::p1::downsample_to_p0, vq_p0::p1::downsample_to_p0);
    meme(vq_phy::p1::read_ideal_fine, vq_p0::p1::read_ideal_fine);
    meme(vq_phy::p1::P1Modulator::new, vq_p0::p1::P1Modulator::new);
}

#[test]
fn constantes_reexportees_ont_meme_type_et_valeur() {
    macro_rules! meme_valeur {
        ($($a:expr => $b:expr),* $(,)?) => {
            $( meme(&$a, &$b); assert_eq!($a, $b, stringify!($a)); )*
        };
    }
    meme_valeur! {
        // profile
        vq_phy::profile::GRID_W => vq_p0::profile::GRID_W,
        vq_phy::profile::GRID_H => vq_p0::profile::GRID_H,
        vq_phy::profile::SUB => vq_p0::profile::SUB,
        vq_phy::profile::CANVAS_W => vq_p0::profile::CANVAS_W,
        vq_phy::profile::CANVAS_H => vq_p0::profile::CANVAS_H,
        vq_phy::profile::TILE_COLS => vq_p0::profile::TILE_COLS,
        vq_phy::profile::TILE_ROWS => vq_p0::profile::TILE_ROWS,
        vq_phy::profile::TILE_COUNT => vq_p0::profile::TILE_COUNT,
        vq_phy::profile::TILE_SIZE => vq_p0::profile::TILE_SIZE,
        vq_phy::profile::TILE_ORIGIN => vq_p0::profile::TILE_ORIGIN,
        vq_phy::profile::TILE_BORDER => vq_p0::profile::TILE_BORDER,
        vq_phy::profile::INTERIOR_SIZE => vq_p0::profile::INTERIOR_SIZE,
        vq_phy::profile::POSITIONS => vq_p0::profile::POSITIONS,
        vq_phy::profile::DATA_BITS => vq_p0::profile::DATA_BITS,
        vq_phy::profile::WORD_BYTES => vq_p0::profile::WORD_BYTES,
        vq_phy::profile::PILOT_COUNT => vq_p0::profile::PILOT_COUNT,
        vq_phy::profile::MARKER_SIZE => vq_p0::profile::MARKER_SIZE,
        vq_phy::profile::MARKER_QUIET => vq_p0::profile::MARKER_QUIET,
        vq_phy::profile::MARKER_ORIGINS => vq_p0::profile::MARKER_ORIGINS,
        vq_phy::profile::CALIBRATION_MILLI => vq_p0::profile::CALIBRATION_MILLI,
        vq_phy::profile::CALIBRATION_W => vq_p0::profile::CALIBRATION_W,
        vq_phy::profile::CALIBRATION_H => vq_p0::profile::CALIBRATION_H,
        vq_phy::profile::CALIBRATION_X0 => vq_p0::profile::CALIBRATION_X0,
        vq_phy::profile::CALIBRATION_STEP => vq_p0::profile::CALIBRATION_STEP,
        vq_phy::profile::CALIBRATION_Y_TOP => vq_p0::profile::CALIBRATION_Y_TOP,
        vq_phy::profile::CALIBRATION_Y_BOTTOM => vq_p0::profile::CALIBRATION_Y_BOTTOM,
        vq_phy::profile::BACKGROUND_MILLI => vq_p0::profile::BACKGROUND_MILLI,
        vq_phy::profile::TILE_OUTER_MILLI => vq_p0::profile::TILE_OUTER_MILLI,
        vq_phy::profile::CHECKER_EVEN_MILLI => vq_p0::profile::CHECKER_EVEN_MILLI,
        vq_phy::profile::CHECKER_ODD_MILLI => vq_p0::profile::CHECKER_ODD_MILLI,
        vq_phy::profile::MARKER_BLACK_MILLI => vq_p0::profile::MARKER_BLACK_MILLI,
        vq_phy::profile::MARKER_WHITE_MILLI => vq_p0::profile::MARKER_WHITE_MILLI,
        vq_phy::profile::DATA_ZONE_MIN_MILLI => vq_p0::profile::DATA_ZONE_MIN_MILLI,
        vq_phy::profile::DATA_ZONE_MAX_MILLI => vq_p0::profile::DATA_ZONE_MAX_MILLI,
        // aruco
        vq_phy::aruco::MARKER_BITS_SIDE => vq_p0::aruco::MARKER_BITS_SIDE,
        vq_phy::aruco::BORDER_BITS => vq_p0::aruco::BORDER_BITS,
        vq_phy::aruco::MARKER_CELLS => vq_p0::aruco::MARKER_CELLS,
        vq_phy::aruco::MARKER_BITS => vq_p0::aruco::MARKER_BITS,
        // haar
        vq_phy::haar::B_ZERO_MILLI => vq_p0::haar::B_ZERO_MILLI,
        vq_phy::haar::B_ONE_MILLI => vq_p0::haar::B_ONE_MILLI,
        vq_phy::haar::B_NEUTRAL_MILLI => vq_p0::haar::B_NEUTRAL_MILLI,
        vq_phy::haar::A1_MILLI => vq_p0::haar::A1_MILLI,
        vq_phy::haar::A2_MILLI => vq_p0::haar::A2_MILLI,
        vq_phy::haar::P0_RANGE_MILLI => vq_p0::haar::P0_RANGE_MILLI,
        vq_phy::haar::P1_RANGE_MILLI => vq_p0::haar::P1_RANGE_MILLI,
        // srgb
        vq_phy::srgb::NEUTRAL_FILL_SRGB8 => vq_p0::srgb::NEUTRAL_FILL_SRGB8,
        // p1
        vq_phy::p1::CANVAS_W => vq_p0::p1::CANVAS_W,
        vq_phy::p1::CANVAS_H => vq_p0::p1::CANVAS_H,
        vq_phy::p1::FINE_WORD_BYTES => vq_p0::p1::FINE_WORD_BYTES,
        vq_phy::p1::FINE_BITS => vq_p0::p1::FINE_BITS,
    }
    // Une valeur construite par un chemin s'emploie telle quelle par l'autre : un état bâti
    // par vq-p0, rendu par le modulateur nommé par vq-phy, puis relu par vq-p0.
    let mut etat = vq_p0::FrameState::default();
    let mot: vq_phy::LaneWord = [0xA5; vq_phy::profile::WORD_BYTES];
    assert!(etat.set(3, vq_phy::Lane::B, Some(mot)));
    let mut modulateur = vq_phy::Modulator::new();
    let canvas: &vq_p0::Canvas = modulateur.render(&etat);
    let lectures = vq_p0::modulator::read_ideal(canvas, 3).expect("tuile 3");
    assert_eq!(
        lectures[vq_p0::Lane::B.index()],
        vq_phy::modulator::LaneReading::Active {
            word: mot,
            pilots_ok: true
        }
    );
}
