//! Modulateur P0 : `FrameState` → canvas linéaire 416 × 224 → sRGB 8 bits → écran.
//!
//! # Voies inactives
//!
//! Une voie inactive (`None`) a un coefficient nul sur **toutes** ses 784 positions, pilotes
//! compris : un récepteur reconnaît ainsi une voie éteinte par l'amplitude nulle de ses
//! pilotes au lieu de tenter un décodage RS sur du bruit. Pour la voie B, « coefficient nul »
//! n'a pas de sens (la moyenne est le signal) : on choisit B = 0,5, gris neutre équidistant des
//! niveaux 0,30 et 0,70, ce qui garde la luminance moyenne de la tuile et laisse aux détails la
//! marge maximale (valeurs dans [0,335 ; 0,665]).
//!
//! # Mise à jour incrémentale
//!
//! Le modulateur conserve le dernier état rendu et ne redessine que les tuiles dont au moins une
//! voie a changé. La granularité est la tuile et non la voie : chaque sous-cellule combine les
//! quatre coefficients, donc changer une voie impose de toute façon de réécrire les 4 × 784
//! sous-cellules de la tuile, ce qui coûte quelques microsecondes. Marqueurs, étalons et
//! bordures sont dessinés une fois pour toutes à la construction.

use crate::haar;
use crate::profile::{self, CellKind, Lane, MacroCell, PositionRole, TILE_COUNT, WORD_BYTES};
use crate::srgb::{self, LayoutError, ScreenLayout};

/// Mot de code d'une voie dans une tuile : 96 octets RS(96,60) (Wire V1).
pub type LaneWord = [u8; WORD_BYTES];
/// Les quatre voies `[B, H, V, D]` d'une tuile ; `None` = voie inactive.
pub type TileLanes = [Option<LaneWord>; 4];

/// Image en lumière linéaire, ligne-major, valeurs dans [0, 1].
#[derive(Clone, Debug, PartialEq)]
pub struct Canvas {
    width: u32,
    height: u32,
    data: Vec<f32>,
}

impl Canvas {
    /// Canvas uniforme ; `None` si une dimension est nulle ou si la taille déborde.
    pub fn new(width: u32, height: u32, fill: f32) -> Option<Canvas> {
        if width == 0 || height == 0 {
            return None;
        }
        let len = usize::try_from(width)
            .ok()?
            .checked_mul(usize::try_from(height).ok()?)?;
        Some(Canvas {
            width,
            height,
            data: vec![fill; len],
        })
    }

    /// Largeur.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Hauteur.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Valeurs ligne-major.
    pub fn data(&self) -> &[f32] {
        &self.data
    }

    /// Valeur en `(x, y)`, `None` hors image.
    pub fn get(&self, x: u32, y: u32) -> Option<f32> {
        if x >= self.width || y >= self.height {
            return None;
        }
        self.data
            .get(y as usize * self.width as usize + x as usize)
            .copied()
    }

    /// Ligne `y`.
    pub fn row(&self, y: u32) -> Option<&[f32]> {
        if y >= self.height {
            return None;
        }
        let w = self.width as usize;
        self.data.get(y as usize * w..(y as usize + 1) * w)
    }

    /// Construction interne à partir de dimensions constantes déjà cohérentes avec `data`
    /// (employée par le seul profil P1, feature `experimental`).
    #[cfg(feature = "experimental")]
    pub(crate) fn from_parts(width: u32, height: u32, data: Vec<f32>) -> Canvas {
        debug_assert_eq!(data.len(), width as usize * height as usize);
        Canvas {
            width,
            height,
            data,
        }
    }

    /// Pixels modifiables (employés par le seul profil P1, feature `experimental`).
    #[cfg(feature = "experimental")]
    pub(crate) fn data_mut(&mut self) -> &mut [f32] {
        &mut self.data
    }
}

/// État optique d'une frame P0 : pour chaque tuile (0..18) et chaque voie, un mot de code de
/// 96 octets ou `None` (voie inactive).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameState {
    /// Voies de chaque tuile, indexées par `Lane::index()`.
    pub tiles: [TileLanes; TILE_COUNT],
}

impl Default for FrameState {
    fn default() -> Self {
        FrameState {
            tiles: [[None; 4]; TILE_COUNT],
        }
    }
}

impl FrameState {
    /// État où toutes les voies de toutes les tuiles sont inactives.
    pub fn inactive() -> FrameState {
        FrameState::default()
    }

    /// Mot de la voie `lane` de la tuile `tile` (`None` si inactive ou tuile hors bornes).
    pub fn word(&self, tile: usize, lane: Lane) -> Option<&LaneWord> {
        self.tiles.get(tile)?[lane.index()].as_ref()
    }

    /// Fixe la voie `lane` de la tuile `tile` ; faux si `tile >= 18`.
    pub fn set(&mut self, tile: usize, lane: Lane, word: Option<LaneWord>) -> bool {
        match self.tiles.get_mut(tile) {
            Some(t) => {
                t[lane.index()] = word;
                true
            }
            None => false,
        }
    }
}

/// Bits `[B, H, V, D]` portés par la position intérieure `k` d'une tuile (`None` par voie
/// inactive) ; `None` global si `k >= 784`.
pub fn position_bits(lanes: &TileLanes, k: usize) -> Option<[Option<bool>; 4]> {
    let role = profile::position_role(k)?;
    let mut bits = [None; 4];
    for (lane, (out, word)) in Lane::ALL.iter().zip(bits.iter_mut().zip(lanes.iter())) {
        if let Some(w) = word {
            *out = match role {
                PositionRole::Data { bit } => profile::word_bit(w, bit),
                PositionRole::Pilot { j } => profile::pilot_bit(j, *lane),
            };
        }
    }
    Some(bits)
}

/// Modulateur P0 incrémental.
#[derive(Clone, Debug)]
pub struct Modulator {
    current: Box<FrameState>,
    milli: Vec<u16>,
    canvas: Canvas,
    srgb: Vec<u8>,
    redrawn: [bool; TILE_COUNT],
}

impl Default for Modulator {
    fn default() -> Self {
        Self::new()
    }
}

impl Modulator {
    /// Modulateur dont le canvas contient la géométrie fixe et des tuiles toutes inactives.
    pub fn new() -> Modulator {
        let (w, h) = (profile::CANVAS_W as usize, profile::CANVAS_H as usize);
        let mut milli = vec![profile::BACKGROUND_MILLI; w * h];
        for my in 0..profile::GRID_H {
            for mx in 0..profile::GRID_W {
                let cell = MacroCell { x: mx, y: my };
                let value = match profile::classify(cell) {
                    Some(CellKind::Interior { .. }) | None => haar::B_NEUTRAL_MILLI as u16,
                    Some(kind) => kind.static_milli().unwrap_or(profile::BACKGROUND_MILLI),
                };
                for q in 0..4 {
                    if let Some((sx, sy)) = cell.subcell(q) {
                        milli[sy as usize * w + sx as usize] = value;
                    }
                }
            }
        }
        let canvas = Canvas {
            width: profile::CANVAS_W,
            height: profile::CANVAS_H,
            data: milli.iter().map(|&m| milli_to_f32(m)).collect(),
        };
        let srgb = milli.iter().map(|&m| srgb::srgb8_of_milli(m)).collect();
        Modulator {
            current: Box::default(),
            milli,
            canvas,
            srgb,
            redrawn: [false; TILE_COUNT],
        }
    }

    /// Rend `state` en ne redessinant que les tuiles modifiées depuis le rendu précédent.
    pub fn render(&mut self, state: &FrameState) -> &Canvas {
        for tile in 0..TILE_COUNT {
            let changed = state.tiles[tile] != self.current.tiles[tile];
            self.redrawn[tile] = changed;
            if changed {
                self.draw_tile(tile, &state.tiles[tile]);
                self.current.tiles[tile] = state.tiles[tile];
            }
        }
        &self.canvas
    }

    /// Rend `state` en redessinant toutes les tuiles (mesure de performance, reprise).
    pub fn render_full(&mut self, state: &FrameState) -> &Canvas {
        for tile in 0..TILE_COUNT {
            self.draw_tile(tile, &state.tiles[tile]);
            self.redrawn[tile] = true;
        }
        *self.current = state.clone();
        &self.canvas
    }

    fn draw_tile(&mut self, tile: usize, lanes: &TileLanes) {
        let w = profile::CANVAS_W as usize;
        let table = srgb::srgb8_table();
        for k in 0..profile::POSITIONS {
            let (Some(bits), Some(cell)) =
                (position_bits(lanes, k), profile::position_cell(tile, k))
            else {
                continue;
            };
            let values = haar::p0_cell(bits);
            let (sx, sy) = cell.top_left_subcell();
            let top = sy as usize * w + sx as usize;
            for (q, &v) in values.iter().enumerate() {
                // Quadrant q en (sx + q%2, sy + q/2), voir `MacroCell::subcell`.
                let i = top + (q >> 1) * w + (q & 1);
                // Valeurs dans [135, 865] par construction (voir haar::P0_RANGE_MILLI).
                let m = v.clamp(0, 1000) as u16;
                self.milli[i] = m;
                self.canvas.data[i] = milli_to_f32(m);
                self.srgb[i] = table[usize::from(m)];
            }
        }
    }

    /// Canvas linéaire courant (416 × 224).
    pub fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    /// Canvas courant en millièmes entiers (représentation exacte).
    pub fn milli(&self) -> &[u16] {
        &self.milli
    }

    /// Canvas courant converti une fois en sRGB 8 bits (416 × 224), pour une texture R8.
    pub fn srgb8(&self) -> &[u8] {
        &self.srgb
    }

    /// Dernier état rendu.
    pub fn state(&self) -> &FrameState {
        &self.current
    }

    /// Tuiles redessinées par le dernier appel à `render` / `render_full`.
    pub fn redrawn_tiles(&self) -> &[bool; TILE_COUNT] {
        &self.redrawn
    }

    /// Placement entier centré du canvas P0 sur un écran `w × h`.
    pub fn layout(screen_w: u32, screen_h: u32) -> Result<ScreenLayout, LayoutError> {
        ScreenLayout::fit(profile::CANVAS_W, profile::CANVAS_H, screen_w, screen_h)
    }

    /// Écrit l'écran en niveaux de gris sRGB 8 bits.
    pub fn write_gray(&self, layout: &ScreenLayout, out: &mut [u8]) -> Result<(), LayoutError> {
        check_canvas_layout(layout, profile::CANVAS_W, profile::CANVAS_H)?;
        layout.blit_gray(&self.srgb, out)
    }

    /// Écrit l'écran en RGBA8 (gris sRGB, alpha 255).
    pub fn write_rgba(&self, layout: &ScreenLayout, out: &mut [u8]) -> Result<(), LayoutError> {
        check_canvas_layout(layout, profile::CANVAS_W, profile::CANVAS_H)?;
        layout.blit_rgba(&self.srgb, out)
    }
}

pub(crate) fn check_canvas_layout(
    layout: &ScreenLayout,
    w: u32,
    h: u32,
) -> Result<(), LayoutError> {
    if layout.canvas_w != w || layout.canvas_h != h {
        let expected = (w as usize).saturating_mul(h as usize);
        let actual = (layout.canvas_w as usize).saturating_mul(layout.canvas_h as usize);
        return Err(LayoutError::BufferSize { expected, actual });
    }
    Ok(())
}

/// Luminance linéaire `f32` d'un niveau en millièmes.
pub fn milli_to_f32(m: u16) -> f32 {
    f32::from(m) / 1000.0
}

/// Rendu complet, sans état : pratique pour les tests et les outils.
pub fn render_canvas(state: &FrameState) -> Canvas {
    let mut m = Modulator::new();
    m.render(state);
    m.canvas
}

/// Lecture d'une voie par [`read_ideal`] (`W` = type du mot ; P1 l'utilise avec 384 octets).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LaneReading<W = LaneWord> {
    /// Coefficient nul (B = 0,5) sur les 784 positions.
    Inactive,
    /// Coefficient non nul partout : mot relu et conformité des 16 pilotes.
    Active {
        /// Mot relu.
        word: W,
        /// Vrai si les 16 pilotes ont les signes attendus.
        pilots_ok: bool,
    },
    /// Mélange de positions nulles et non nulles : canvas incohérent avec P0.
    Mixed,
}

/// Relecture **idéale** d'une tuile sur un canvas P0 sans canal (pas de flou, pas de bruit,
/// géométrie exacte) : analyse Haar directe des sous-cellules. Ce n'est pas un démodulateur ;
/// cela sert de référence d'aller-retour et d'oracle pour le futur démodulateur.
pub fn read_ideal(canvas: &Canvas, tile: usize) -> Option<[LaneReading; 4]> {
    if canvas.width() != profile::CANVAS_W
        || canvas.height() != profile::CANVAS_H
        || tile >= TILE_COUNT
    {
        return None;
    }
    // Seuil : la moitié du plus petit écart non nul (0,055), très au-dessus de l'erreur f32.
    const ZERO: f32 = 0.0275;
    let mut words = [[0u8; WORD_BYTES]; 4];
    let mut zero = [0usize; 4];
    let mut pilots_ok = [true; 4];
    for k in 0..profile::POSITIONS {
        let cell = profile::position_cell(tile, k)?;
        let mut p = [0f32; 4];
        for (q, out) in p.iter_mut().enumerate() {
            let (sx, sy) = cell.subcell(q)?;
            *out = canvas.get(sx, sy)?;
        }
        let c = haar::analyze_f32(p);
        let signed = [c[0] - 0.5, c[1], c[2], c[3]];
        for lane in Lane::ALL {
            let s = signed[lane.index()];
            if s.abs() < ZERO {
                zero[lane.index()] += 1;
                continue;
            }
            let bit = s > 0.0;
            match profile::position_role(k)? {
                PositionRole::Data { bit: b } => {
                    if bit {
                        words[lane.index()][b / 8] |= 0x80 >> (b % 8);
                    }
                }
                PositionRole::Pilot { j } => {
                    if profile::pilot_bit(j, lane)? != bit {
                        pilots_ok[lane.index()] = false;
                    }
                }
            }
        }
    }
    Some(std::array::from_fn(|l| match zero[l] {
        0 => LaneReading::Active {
            word: words[l],
            pilots_ok: pilots_ok[l],
        },
        profile::POSITIONS => LaneReading::Inactive,
        _ => LaneReading::Mixed,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::{random_state, SplitMix64};

    #[test]
    fn roundtrip_random_states() {
        let mut rng = SplitMix64(0x5651_2026);
        let mut m = Modulator::new();
        for _ in 0..8 {
            let state = random_state(&mut rng, true);
            let canvas = m.render(&state).clone();
            for (tile, lanes) in state.tiles.iter().enumerate() {
                let read = read_ideal(&canvas, tile).unwrap();
                for lane in Lane::ALL {
                    let expected = match lanes[lane.index()] {
                        Some(word) => LaneReading::Active {
                            word,
                            pilots_ok: true,
                        },
                        None => LaneReading::Inactive,
                    };
                    assert_eq!(read[lane.index()], expected, "tuile {tile} voie {lane:?}");
                }
            }
        }
    }

    #[test]
    fn roundtrip_all_lanes_active() {
        let mut rng = SplitMix64(7);
        let state = random_state(&mut rng, false);
        let canvas = render_canvas(&state);
        let mut found = 0;
        for (tile, lanes) in state.tiles.iter().enumerate() {
            for (lane, r) in read_ideal(&canvas, tile).unwrap().iter().enumerate() {
                assert_eq!(
                    r,
                    &LaneReading::Active {
                        word: lanes[lane].unwrap(),
                        pilots_ok: true
                    }
                );
                found += 1;
            }
        }
        assert_eq!(found, 4 * 18);
    }

    #[test]
    fn incremental_matches_full_render() {
        let mut rng = SplitMix64(99);
        let mut inc = Modulator::new();
        let mut state = random_state(&mut rng, true);
        inc.render(&state);
        assert!(inc.redrawn_tiles().iter().any(|&r| r));
        // Même état : aucune tuile redessinée.
        inc.render(&state);
        assert!(inc.redrawn_tiles().iter().all(|&r| !r));
        // Une seule voie d'une seule tuile change.
        let mut w = [0u8; WORD_BYTES];
        w[0] = 0xA5;
        state.set(4, Lane::V, Some(w));
        inc.render(&state);
        let redrawn: Vec<usize> = (0..TILE_COUNT)
            .filter(|&t| inc.redrawn_tiles()[t])
            .collect();
        assert_eq!(redrawn, vec![4]);
        let full = render_canvas(&state);
        assert_eq!(inc.canvas(), &full);
        let mut fresh = Modulator::new();
        fresh.render_full(&state);
        assert_eq!(fresh.milli(), inc.milli());
        assert_eq!(fresh.srgb8(), inc.srgb8());
    }

    #[test]
    fn data_zone_stays_in_range() {
        let mut rng = SplitMix64(1234);
        for with_inactive in [false, true] {
            let m = {
                let mut m = Modulator::new();
                m.render(&random_state(&mut rng, with_inactive));
                m
            };
            let zone = profile::data_zone_rect().to_subcells();
            for sy in zone.y..zone.y + zone.h {
                for sx in zone.x..zone.x + zone.w {
                    let v = m.milli()[sy as usize * 416 + sx as usize];
                    assert!(
                        (profile::DATA_ZONE_MIN_MILLI..=profile::DATA_ZONE_MAX_MILLI).contains(&v),
                        "({sx},{sy}) = {v}"
                    );
                    let f = m.canvas().get(sx, sy).unwrap();
                    assert!((0.135..=0.865).contains(&f));
                }
            }
        }
    }

    #[test]
    fn static_geometry_in_canvas() {
        let m = Modulator::new();
        let c = m.canvas();
        // Coin du marqueur 0 : bordure noire ; anneau blanc autour ; fond 0,5.
        assert_eq!(c.get(2, 2), Some(0.0));
        assert_eq!(c.get(0, 0), Some(1.0));
        assert_eq!(c.get(1, 15), Some(1.0));
        assert_eq!(c.get(16, 0), Some(0.5));
        // Étalons haut et bas.
        for i in 0..7u32 {
            let lvl = f32::from(profile::CALIBRATION_MILLI[i as usize]) / 1000.0;
            let x = 2 * (48 + 16 * i);
            assert_eq!(c.get(x, 4), Some(lvl));
            assert_eq!(c.get(x + 15, 11), Some(lvl));
            assert_eq!(c.get(x + 15, 212), Some(lvl));
            assert_eq!(c.get(x + 16, 4), Some(0.5));
        }
        // Damier : (9,9) pair -> 0,25 ; (10,9) impair -> 0,75 ; anneau externe 0,5.
        assert_eq!(c.get(18, 18), Some(0.25));
        assert_eq!(c.get(20, 18), Some(0.75));
        assert_eq!(c.get(16, 16), Some(0.5));
        assert!(Modulator::layout(1920, 1080).is_ok());
    }
}
