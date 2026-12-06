//! Profil expérimental P1-Turbo (DOSSIER §4.5) : deuxième étage Haar au-dessus de P0.
//!
//! P1 conserve strictement la géométrie P0 (18 tuiles, marqueurs, étalons, bordures, pilotes,
//! voies B/H/V/D) et subdivise chaque sous-cellule P0 en 2 × 2 pixels : canvas 832 × 448. Ce
//! module n'altère pas P0 : il réutilise le [`Modulator`] P0 comme premier étage.
//!
//! # Repère
//!
//! Le pixel P1 `(X, Y)` appartient à la sous-cellule P0 `(X/2, Y/2)` et y occupe l'enfant
//! `c = 2*(Y%2) + (X%2)` (même ordre p00, p01, p10, p11 que le premier étage). La sous-cellule
//! P0 est elle-même le quadrant `q = 2*((Y/2)%2) + (X/2)%2` de sa macro-cellule.
//!
//! # Affectation des bits
//!
//! Pour une voie fine `H2`, `V2` ou `D2` (mot de 384 octets = 3072 bits, MSB-first), la
//! position intérieure `k < 768` porte les quatre bits consécutifs `4k .. 4k+3`, attribués aux
//! quadrants 00, 01, 10, 11 (`q = 0..3`) : bit `4k + q`. Le coefficient de même orientation de
//! l'enfant 2 × 2 du quadrant `q` vaut `±0,025`.
//!
//! # Pilotes (choix d'interprétation)
//!
//! Le DOSSIER dit : « les 16 pilotes réutilisent les signes des pilotes P0, décalés
//! circulairement de q positions pour le quadrant q », sans préciser le sens. Choix retenu :
//! au pilote `j` et au quadrant `q`, la voie fine prend le bit de la voie P0 de même
//! orientation du pilote `(j + q) mod 16` : `H2 = bit H de (j+q)%16`, `V2 = bit V`,
//! `D2 = bit D`. Ainsi chaque quadrant voit la même séquence de pilotes, avancée de `q`.
//!
//! # Voie fine inactive
//!
//! `None` → coefficients du deuxième étage nuls sur toute la tuile (pilotes compris) : chaque
//! groupe 2 × 2 reproduit exactement sa sous-cellule P0.
//!
//! Hors des positions intérieures (marqueurs, étalons, bordures, fond), chaque sous-cellule P0
//! est simplement répliquée sur ses 2 × 2 pixels : ces zones ne portent aucun détail.

use crate::haar;
use crate::modulator::{
    check_canvas_layout, milli_to_f32, Canvas, FrameState, LaneReading, Modulator,
};
use crate::profile::{self, Lane, MacroCell, PositionRole, TILE_COUNT};
use crate::srgb::{self, LayoutError, ScreenLayout};

/// Largeur du canvas P1, en pixels logiques.
pub const CANVAS_W: u32 = profile::CANVAS_W * 2;
/// Hauteur du canvas P1.
pub const CANVAS_H: u32 = profile::CANVAS_H * 2;
/// Taille d'un mot de voie fine par tuile.
pub const FINE_WORD_BYTES: usize = 384;
/// Nombre de bits d'un mot de voie fine.
pub const FINE_BITS: usize = FINE_WORD_BYTES * 8;

/// Mot d'une voie fine dans une tuile (bulk V2 : 2 × RS(192,144)).
pub type FineWord = [u8; FINE_WORD_BYTES];
/// Les trois voies fines `[H2, V2, D2]` d'une tuile ; `None` = inactive.
pub type TileFine = [Option<FineWord>; 3];

/// Voie du deuxième étage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FineLane {
    /// Détail horizontal du deuxième étage.
    H2 = 0,
    /// Détail vertical du deuxième étage.
    V2 = 1,
    /// Détail diagonal du deuxième étage.
    D2 = 2,
}

impl FineLane {
    /// Les trois voies fines dans l'ordre (`lane2` = 0, 1, 2 du DOSSIER §4.5).
    pub const ALL: [FineLane; 3] = [FineLane::H2, FineLane::V2, FineLane::D2];

    /// Indice 0..3.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Voie P0 de même orientation, dont les pilotes sont réutilisés.
    pub const fn p0_lane(self) -> Lane {
        match self {
            FineLane::H2 => Lane::H,
            FineLane::V2 => Lane::V,
            FineLane::D2 => Lane::D,
        }
    }
}

/// Indice du bit (0..3072) porté par la position `k` (0..768) au quadrant `q` (0..4).
pub const fn fine_bit(k: usize, q: usize) -> Option<usize> {
    if k >= profile::DATA_BITS || q >= 4 {
        return None;
    }
    Some(4 * k + q)
}

/// Inverse de [`fine_bit`] : `(k, q)` du bit `bit`.
pub const fn fine_bit_location(bit: usize) -> Option<(usize, usize)> {
    if bit >= FINE_BITS {
        return None;
    }
    Some((bit / 4, bit % 4))
}

/// Bit du pilote `j` (0..16) au quadrant `q` (0..4) pour la voie fine `lane`.
pub const fn fine_pilot_bit(j: usize, q: usize, lane: FineLane) -> Option<bool> {
    if j >= profile::PILOT_COUNT || q >= 4 {
        return None;
    }
    profile::pilot_bit((j + q) % profile::PILOT_COUNT, lane.p0_lane())
}

/// Bit `bit` (0..3072) d'un mot fin, MSB-first.
pub const fn fine_word_bit(word: &FineWord, bit: usize) -> Option<bool> {
    if bit >= FINE_BITS {
        return None;
    }
    Some(word[bit / 8] & (0x80 >> (bit % 8)) != 0)
}

/// Bits `[H2, V2, D2]` de la position `k` au quadrant `q` (`None` par voie inactive).
pub fn fine_position_bits(fine: &TileFine, k: usize, q: usize) -> Option<[Option<bool>; 3]> {
    if q >= 4 {
        return None;
    }
    let role = profile::position_role(k)?;
    let mut bits = [None; 3];
    for (lane, (out, word)) in FineLane::ALL.iter().zip(bits.iter_mut().zip(fine.iter())) {
        if let Some(w) = word {
            *out = match role {
                PositionRole::Data { bit } => fine_word_bit(w, fine_bit(bit, q)?),
                PositionRole::Pilot { j } => fine_pilot_bit(j, q, *lane),
            };
        }
    }
    Some(bits)
}

/// Les quatre bits (quadrants 0..3, quadrant 0 en bit de poids fort) de la position `k`,
/// par voie fine. Pour une donnée, les bits `4k..4k+3` forment exactement un demi-octet
/// (octet `k/2`, moitié haute si `k` est pair) : on le lit d'un coup au lieu de quatre
/// extractions bit à bit. Équivalent à [`fine_position_bits`] (vérifié par les tests).
fn position_nibbles(fine: &TileFine, k: usize) -> Option<[Option<u8>; 3]> {
    let role = profile::position_role(k)?;
    let mut out = [None; 3];
    for (lane, (o, word)) in FineLane::ALL.iter().zip(out.iter_mut().zip(fine.iter())) {
        if let Some(w) = word {
            *o = Some(match role {
                PositionRole::Data { bit } => {
                    (w[bit / 2] >> if bit % 2 == 0 { 4 } else { 0 }) & 0x0f
                }
                PositionRole::Pilot { j } => {
                    let mut n = 0u8;
                    for q in 0..4 {
                        n = (n << 1) | u8::from(fine_pilot_bit(j, q, *lane)?);
                    }
                    n
                }
            });
        }
    }
    Some(out)
}

/// Pixel P1 de l'enfant `c` (0..4) du quadrant `q` (0..4) de la macro-cellule `cell`.
pub const fn child_pixel(cell: MacroCell, q: usize, c: usize) -> Option<(u32, u32)> {
    if c >= 4 {
        return None;
    }
    match cell.subcell(q) {
        Some((sx, sy)) => Some((2 * sx + (c as u32 & 1), 2 * sy + (c as u32 >> 1))),
        None => None,
    }
}

/// État d'une frame P1 : état P0 complet plus trois voies fines par tuile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct P1FrameState {
    /// Premier étage (B, H, V, D), identique à P0.
    pub base: FrameState,
    /// Voies fines `[H2, V2, D2]` de chaque tuile.
    pub fine: Box<[TileFine; TILE_COUNT]>,
}

impl Default for P1FrameState {
    fn default() -> Self {
        P1FrameState {
            base: FrameState::default(),
            fine: Box::new([[None; 3]; TILE_COUNT]),
        }
    }
}

/// Modulateur P1-Turbo incrémental (canvas 832 × 448).
#[derive(Clone, Debug)]
pub struct P1Modulator {
    base: Modulator,
    fine: Box<[TileFine; TILE_COUNT]>,
    milli: Vec<u16>,
    canvas: Canvas,
    srgb: Vec<u8>,
    redrawn: [bool; TILE_COUNT],
}

impl Default for P1Modulator {
    fn default() -> Self {
        Self::new()
    }
}

impl P1Modulator {
    /// Modulateur dont toutes les voies (P0 et fines) sont inactives.
    pub fn new() -> P1Modulator {
        let base = Modulator::new();
        let (w, h) = (CANVAS_W as usize, CANVAS_H as usize);
        let pw = profile::CANVAS_W as usize;
        let mut milli = vec![0u16; w * h];
        for (y, row) in milli.chunks_exact_mut(w).enumerate() {
            let src = &base.milli()[(y / 2) * pw..(y / 2 + 1) * pw];
            for (x, out) in row.iter_mut().enumerate() {
                *out = src[x / 2];
            }
        }
        let canvas = Canvas::from_parts(
            CANVAS_W,
            CANVAS_H,
            milli.iter().map(|&m| milli_to_f32(m)).collect(),
        );
        let srgb = milli.iter().map(|&m| srgb::srgb8_of_milli(m)).collect();
        P1Modulator {
            base,
            fine: Box::new([[None; 3]; TILE_COUNT]),
            milli,
            canvas,
            srgb,
            redrawn: [false; TILE_COUNT],
        }
    }

    /// Rend `state` ; seules les tuiles dont une voie (P0 ou fine) a changé sont redessinées.
    pub fn render(&mut self, state: &P1FrameState) -> &Canvas {
        self.base.render(&state.base);
        for tile in 0..TILE_COUNT {
            let changed = self.base.redrawn_tiles()[tile] || state.fine[tile] != self.fine[tile];
            self.redrawn[tile] = changed;
            if changed {
                self.fine[tile] = state.fine[tile];
                self.draw_tile(tile);
            }
        }
        &self.canvas
    }

    /// Rend `state` en redessinant toutes les tuiles.
    pub fn render_full(&mut self, state: &P1FrameState) -> &Canvas {
        self.base.render_full(&state.base);
        *self.fine = *state.fine;
        for tile in 0..TILE_COUNT {
            self.draw_tile(tile);
            self.redrawn[tile] = true;
        }
        &self.canvas
    }

    fn draw_tile(&mut self, tile: usize) {
        let w = CANVAS_W as usize;
        let pw = profile::CANVAS_W as usize;
        let fine = &self.fine[tile];
        let table = srgb::srgb8_table();
        let parents = self.base.milli();
        let data = self.canvas.data_mut();
        for k in 0..profile::POSITIONS {
            let (Some(cell), Some(nibbles)) =
                (profile::position_cell(tile, k), position_nibbles(fine, k))
            else {
                continue;
            };
            for q in 0..4 {
                let Some((sx, sy)) = cell.subcell(q) else {
                    continue;
                };
                let bits = nibbles.map(|n| n.map(|n| (n >> (3 - q)) & 1 == 1));
                let parent = i32::from(parents[sy as usize * pw + sx as usize]);
                let children = haar::p1_children(parent, bits);
                // Enfant c en (2sx + c%2, 2sy + c/2), voir `child_pixel`.
                let top = 2 * sy as usize * w + 2 * sx as usize;
                for (c, &v) in children.iter().enumerate() {
                    let i = top + (c >> 1) * w + (c & 1);
                    // Valeurs dans [60, 940] par construction (haar::P1_RANGE_MILLI).
                    let m = v.clamp(0, 1000) as u16;
                    self.milli[i] = m;
                    data[i] = milli_to_f32(m);
                    self.srgb[i] = table[usize::from(m)];
                }
            }
        }
    }

    /// Canvas linéaire P1 courant.
    pub fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    /// Canvas courant en millièmes entiers.
    pub fn milli(&self) -> &[u16] {
        &self.milli
    }

    /// Canvas courant en sRGB 8 bits (832 × 448).
    pub fn srgb8(&self) -> &[u8] {
        &self.srgb
    }

    /// Premier étage (modulateur P0 interne).
    pub fn base(&self) -> &Modulator {
        &self.base
    }

    /// Tuiles redessinées au dernier rendu.
    pub fn redrawn_tiles(&self) -> &[bool; TILE_COUNT] {
        &self.redrawn
    }

    /// Placement entier centré du canvas P1 (facteur 2 sur 1920 × 1080).
    pub fn layout(screen_w: u32, screen_h: u32) -> Result<ScreenLayout, LayoutError> {
        ScreenLayout::fit(CANVAS_W, CANVAS_H, screen_w, screen_h)
    }

    /// Écrit l'écran en niveaux de gris sRGB 8 bits.
    pub fn write_gray(&self, layout: &ScreenLayout, out: &mut [u8]) -> Result<(), LayoutError> {
        check_canvas_layout(layout, CANVAS_W, CANVAS_H)?;
        layout.blit_gray(&self.srgb, out)
    }

    /// Écrit l'écran en RGBA8.
    pub fn write_rgba(&self, layout: &ScreenLayout, out: &mut [u8]) -> Result<(), LayoutError> {
        check_canvas_layout(layout, CANVAS_W, CANVAS_H)?;
        layout.blit_rgba(&self.srgb, out)
    }
}

/// Moyenne 2 × 2 d'un canvas P1 : ce que voit un récepteur P0 qui intègre chaque sous-cellule.
pub fn downsample_to_p0(canvas: &Canvas) -> Option<Canvas> {
    if canvas.width() != CANVAS_W || canvas.height() != CANVAS_H {
        return None;
    }
    let mut out = Canvas::new(profile::CANVAS_W, profile::CANVAS_H, 0.0)?;
    let pw = profile::CANVAS_W as usize;
    for (i, dst) in out.data_mut().iter_mut().enumerate() {
        let (sx, sy) = ((i % pw) as u32, (i / pw) as u32);
        let mut s = 0.0;
        for c in 0..4u32 {
            s += canvas.get(2 * sx + (c & 1), 2 * sy + (c >> 1))?;
        }
        *dst = s * 0.25;
    }
    Some(out)
}

/// Relecture idéale des trois voies fines d'une tuile sur un canvas P1 sans canal.
pub fn read_ideal_fine(canvas: &Canvas, tile: usize) -> Option<[LaneReading<FineWord>; 3]> {
    if canvas.width() != CANVAS_W || canvas.height() != CANVAS_H || tile >= TILE_COUNT {
        return None;
    }
    // Moitié de l'amplitude 0,025.
    const ZERO: f32 = 0.0125;
    let mut words = [[0u8; FINE_WORD_BYTES]; 3];
    let mut zero = [0usize; 3];
    let mut pilots_ok = [true; 3];
    for k in 0..profile::POSITIONS {
        let cell = profile::position_cell(tile, k)?;
        for q in 0..4 {
            let mut p = [0f32; 4];
            for (c, out) in p.iter_mut().enumerate() {
                let (x, y) = child_pixel(cell, q, c)?;
                *out = canvas.get(x, y)?;
            }
            let coeffs = haar::analyze_f32(p);
            for lane in FineLane::ALL {
                let s = coeffs[1 + lane.index()];
                if s.abs() < ZERO {
                    zero[lane.index()] += 1;
                    continue;
                }
                let bit = s > 0.0;
                match profile::position_role(k)? {
                    PositionRole::Data { bit: b } => {
                        let b = fine_bit(b, q)?;
                        if bit {
                            words[lane.index()][b / 8] |= 0x80 >> (b % 8);
                        }
                    }
                    PositionRole::Pilot { j } => {
                        if fine_pilot_bit(j, q, lane)? != bit {
                            pilots_ok[lane.index()] = false;
                        }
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
        n if n == 4 * profile::POSITIONS => LaneReading::Inactive,
        _ => LaneReading::Mixed,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modulator::read_ideal;
    use crate::test_util::{random_state, SplitMix64};

    fn random_p1(rng: &mut SplitMix64, with_inactive: bool) -> P1FrameState {
        let mut s = P1FrameState {
            base: random_state(rng, with_inactive),
            ..Default::default()
        };
        for tile in s.fine.iter_mut() {
            for lane in tile.iter_mut() {
                if with_inactive && rng.next() % 5 == 0 {
                    *lane = None;
                } else {
                    let mut w = [0u8; FINE_WORD_BYTES];
                    rng.fill(&mut w);
                    *lane = Some(w);
                }
            }
        }
        s
    }

    #[test]
    fn geometry_and_pilots() {
        assert_eq!((CANVAS_W, CANVAS_H), (832, 448));
        assert_eq!(FINE_BITS, 4 * profile::DATA_BITS);
        assert_eq!(fine_bit(767, 3), Some(3071));
        assert_eq!(fine_bit(768, 0), None);
        assert_eq!(fine_bit_location(3071), Some((767, 3)));
        for j in 0..16 {
            for q in 0..4 {
                let s = (j + q) % 16;
                assert_eq!(fine_pilot_bit(j, q, FineLane::H2), Some((s >> 1) & 1 == 1));
                assert_eq!(fine_pilot_bit(j, q, FineLane::V2), Some((s >> 2) & 1 == 1));
                assert_eq!(fine_pilot_bit(j, q, FineLane::D2), Some((s >> 3) & 1 == 1));
            }
        }
        // Pixel P1 de l'enfant 3 du quadrant 3 de la macro-cellule (10,10).
        assert_eq!(
            child_pixel(MacroCell { x: 10, y: 10 }, 3, 3),
            Some((43, 43))
        );
        assert_eq!(
            child_pixel(MacroCell { x: 10, y: 10 }, 0, 0),
            Some((40, 40))
        );
    }

    #[test]
    fn nibbles_match_bitwise_reference() {
        let mut rng = SplitMix64(0xABC);
        let state = random_p1(&mut rng, true);
        for fine in state.fine.iter() {
            for k in 0..profile::POSITIONS {
                let n = position_nibbles(fine, k).unwrap();
                for q in 0..4 {
                    let from_nibble = n.map(|n| n.map(|n| (n >> (3 - q)) & 1 == 1));
                    assert_eq!(
                        Some(from_nibble),
                        fine_position_bits(fine, k, q),
                        "k={k} q={q}"
                    );
                }
            }
        }
        assert_eq!(position_nibbles(&[None; 3], 784), None);
    }

    #[test]
    fn roundtrip_fine_and_base() {
        let mut rng = SplitMix64(0xF1);
        let mut m = P1Modulator::new();
        for with_inactive in [false, true, true] {
            let state = random_p1(&mut rng, with_inactive);
            let canvas = m.render(&state).clone();
            let down = downsample_to_p0(&canvas).unwrap();
            for tile in 0..TILE_COUNT {
                let fine = read_ideal_fine(&canvas, tile).unwrap();
                for lane in FineLane::ALL {
                    let expected = match state.fine[tile][lane.index()] {
                        Some(word) => LaneReading::Active {
                            word,
                            pilots_ok: true,
                        },
                        None => LaneReading::Inactive,
                    };
                    assert_eq!(fine[lane.index()], expected, "tuile {tile} {lane:?}");
                }
                // Compatibilité : un lecteur P0 de la moyenne 2x2 retrouve le premier étage.
                let base = read_ideal(&down, tile).unwrap();
                for lane in Lane::ALL {
                    let expected = match state.base.tiles[tile][lane.index()] {
                        Some(word) => LaneReading::Active {
                            word,
                            pilots_ok: true,
                        },
                        None => LaneReading::Inactive,
                    };
                    assert_eq!(base[lane.index()], expected);
                }
            }
            // La moyenne de chaque groupe 2x2 reproduit exactement le canvas P0 (millièmes).
            let pw = profile::CANVAS_W as usize;
            for (i, &parent) in m.base().milli().iter().enumerate() {
                let (sx, sy) = (i % pw, i / pw);
                let mut s = 0u32;
                for c in 0..4 {
                    s +=
                        u32::from(m.milli()[(2 * sy + c / 2) * CANVAS_W as usize + 2 * sx + c % 2]);
                }
                assert_eq!(s, 4 * u32::from(parent));
            }
            // Bornes P1 : tout le canvas sauf marqueurs dans [60, 940] ; zone de données incluse.
            let zone = profile::data_zone_rect().to_subcells();
            for y in 2 * zone.y..2 * (zone.y + zone.h) {
                for x in 2 * zone.x..2 * (zone.x + zone.w) {
                    let v = m.milli()[y as usize * CANVAS_W as usize + x as usize];
                    assert!((60..=940).contains(&v));
                }
            }
        }
    }

    #[test]
    fn incremental_matches_full() {
        let mut rng = SplitMix64(3);
        let mut inc = P1Modulator::new();
        let mut state = random_p1(&mut rng, true);
        inc.render(&state);
        inc.render(&state);
        assert!(inc.redrawn_tiles().iter().all(|&r| !r));
        state.fine[9][FineLane::D2.index()] = Some([0x3C; FINE_WORD_BYTES]);
        inc.render(&state);
        let redrawn: Vec<usize> = (0..TILE_COUNT)
            .filter(|&t| inc.redrawn_tiles()[t])
            .collect();
        assert_eq!(redrawn, vec![9]);
        state.base.set(2, Lane::B, None);
        inc.render(&state);
        let mut full = P1Modulator::new();
        full.render_full(&state);
        assert_eq!(full.milli(), inc.milli());
        assert_eq!(full.srgb8(), inc.srgb8());
        let l = P1Modulator::layout(1920, 1080).unwrap();
        assert_eq!((l.scale, l.offset_x, l.offset_y), (2, 128, 92));
    }
}
