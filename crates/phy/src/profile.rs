//! Géométrie normative du profil P0 version 1 (DOSSIER.md §4.1).
//!
//! # Repères
//!
//! Trois repères entiers coexistent, tous avec l'origine en haut à gauche, `x` vers la droite,
//! `y` vers le bas, parcours ligne-major :
//!
//! * **macro-cellule** `(mx, my)` : grille logique 208 × 112. C'est le repère de toutes les
//!   coordonnées normatives du DOSSIER (tuiles, marqueurs, étalons) ;
//! * **sous-cellule** `(sx, sy)` : canvas 416 × 224 ; la macro-cellule `(mx, my)` couvre les
//!   sous-cellules `(2mx..=2mx+1, 2my..=2my+1)` ;
//! * **local de tuile** `(lx, ly)` : 0..=31 à partir de l'origine de la tuile en macro-cellules.
//!
//! Dans une macro-cellule, les quatre sous-cellules sont indexées par le quadrant
//! `q = 2*ry + rx` (`ry`, `rx` ∈ {0,1}) : `q=0` ↔ `p00` haut-gauche, `q=1` ↔ `p01` haut-droit,
//! `q=2` ↔ `p10` bas-gauche, `q=3` ↔ `p11` bas-droit. C'est l'ordre des formules Haar du §4.2
//! (premier indice = ligne, second = colonne) et l'ordre « quadrants 00,01,10,11 » de P1.
//!
//! Pour les coordonnées continues (coins de marqueurs, homographie), la sous-cellule `(sx, sy)`
//! occupe le carré `[sx, sx+1) × [sy, sy+1)`. OpenCV place le *centre* du pixel `i` à la
//! coordonnée `i` : un bord continu `e` (en pixels écran) correspond donc à `e − 0,5` dans les
//! coordonnées renvoyées par `cv2.aruco`.
//!
//! # Choix d'interprétation (non précisés par le DOSSIER)
//!
//! * Damier de l'anneau interne des tuiles : la parité est celle de `mx + my` en coordonnées
//!   **globales** de macro-cellule ; pair → 0,25, impair → 0,75. Comme toutes les origines de
//!   tuile sont paires (8 + 32k), la parité locale `lx + ly` donne exactement le même damier :
//!   le récepteur peut utiliser l'une ou l'autre.
//! * Marqueurs : noir = 0,0 et blanc = 1,0 en lumière linéaire (extrêmes de l'écran, contraste
//!   maximal pour la détection) ; l'anneau blanc d'une macro-cellule entoure le carré 6 × 6.
//! * Tout ce qui n'est ni marqueur, ni étalon, ni tuile est le fond gris 0,5.

use crate::aruco;

/// Largeur de la grille logique, en macro-cellules.
pub const GRID_W: u32 = 208;
/// Hauteur de la grille logique, en macro-cellules.
pub const GRID_H: u32 = 112;
/// Sous-cellules par côté de macro-cellule.
pub const SUB: u32 = 2;
/// Largeur du canvas P0, en sous-cellules.
pub const CANVAS_W: u32 = GRID_W * SUB;
/// Hauteur du canvas P0, en sous-cellules.
pub const CANVAS_H: u32 = GRID_H * SUB;

/// Nombre de colonnes de tuiles.
pub const TILE_COLS: u32 = 6;
/// Nombre de rangées de tuiles.
pub const TILE_ROWS: u32 = 3;
/// Nombre de tuiles (indices 0..18 en ordre ligne-major).
pub const TILE_COUNT: usize = 18;
/// Côté d'une tuile, en macro-cellules.
pub const TILE_SIZE: u32 = 32;
/// Origine de la zone de données (coin haut-gauche de la tuile 0), en macro-cellules.
pub const TILE_ORIGIN: (u32, u32) = (8, 8);
/// Épaisseur de la bordure de tuile (anneau externe + anneau interne).
pub const TILE_BORDER: u32 = 2;
/// Côté de l'intérieur d'une tuile (coordonnées locales 2..=29).
pub const INTERIOR_SIZE: u32 = 28;
/// Nombre de positions intérieures par tuile.
pub const POSITIONS: usize = 784;
/// Nombre de bits de données par voie et par tuile (positions 0..768).
pub const DATA_BITS: usize = 768;
/// Taille d'un mot de code par voie et par tuile (RS(96,60) du Wire V1).
pub const WORD_BYTES: usize = 96;
/// Nombre de pilotes par tuile (positions 768..784).
pub const PILOT_COUNT: usize = 16;

/// Côté d'un marqueur ArUco (bordure noire incluse), en macro-cellules.
pub const MARKER_SIZE: u32 = 6;
/// Largeur de l'anneau blanc autour d'un marqueur, en macro-cellules.
pub const MARKER_QUIET: u32 = 1;
/// Origines (coin haut-gauche du carré noir) des marqueurs d'ID 0, 1, 2, 3 :
/// haut-gauche, haut-droit, bas-droit, bas-gauche.
pub const MARKER_ORIGINS: [(u32, u32); 4] = [(1, 1), (201, 1), (201, 105), (1, 105)];

/// Niveaux des étalons 0,05..0,95 en millièmes de luminance linéaire.
pub const CALIBRATION_MILLI: [u16; 7] = [50, 200, 350, 500, 650, 800, 950];
/// Largeur d'un étalon, en macro-cellules.
pub const CALIBRATION_W: u32 = 8;
/// Hauteur d'un étalon, en macro-cellules.
pub const CALIBRATION_H: u32 = 4;
/// Abscisse du premier étalon ; l'étalon `i` commence à `48 + 16*i`.
pub const CALIBRATION_X0: u32 = 48;
/// Pas horizontal entre étalons.
pub const CALIBRATION_STEP: u32 = 16;
/// Ordonnée de la rangée d'étalons du haut.
pub const CALIBRATION_Y_TOP: u32 = 2;
/// Ordonnée de la rangée d'étalons du bas.
pub const CALIBRATION_Y_BOTTOM: u32 = 106;

/// Fond de marge, en millièmes.
pub const BACKGROUND_MILLI: u16 = 500;
/// Anneau externe des tuiles, en millièmes.
pub const TILE_OUTER_MILLI: u16 = 500;
/// Damier de l'anneau interne, parité paire de `mx + my`.
pub const CHECKER_EVEN_MILLI: u16 = 250;
/// Damier de l'anneau interne, parité impaire de `mx + my`.
pub const CHECKER_ODD_MILLI: u16 = 750;
/// Cellule noire de marqueur.
pub const MARKER_BLACK_MILLI: u16 = 0;
/// Cellule blanche de marqueur et anneau blanc.
pub const MARKER_WHITE_MILLI: u16 = 1000;
/// Borne basse garantie dans la zone de données P0 (§4.2).
pub const DATA_ZONE_MIN_MILLI: u16 = 135;
/// Borne haute garantie dans la zone de données P0 (§4.2).
pub const DATA_ZONE_MAX_MILLI: u16 = 865;

/// Voie de modulation P0. Les valeurs sont celles de `lane` du DOSSIER §7.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Lane {
    /// Moyenne de la macro-cellule (couche fondamentale, autonome).
    B = 0,
    /// Détail horizontal (gauche − droite).
    H = 1,
    /// Détail vertical (haut − bas).
    V = 2,
    /// Détail diagonal.
    D = 3,
}

impl Lane {
    /// Les quatre voies dans l'ordre normatif.
    pub const ALL: [Lane; 4] = [Lane::B, Lane::H, Lane::V, Lane::D];

    /// Indice 0..4 de la voie.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Voie d'indice donné, `None` hors 0..4.
    pub const fn from_index(index: usize) -> Option<Lane> {
        match index {
            0 => Some(Lane::B),
            1 => Some(Lane::H),
            2 => Some(Lane::V),
            3 => Some(Lane::D),
            _ => None,
        }
    }
}

/// Coordonnées d'une macro-cellule dans la grille 208 × 112.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MacroCell {
    /// Colonne 0..208.
    pub x: u32,
    /// Ligne 0..112.
    pub y: u32,
}

impl MacroCell {
    /// Sous-cellule haut-gauche `(2x, 2y)` de cette macro-cellule.
    pub const fn top_left_subcell(self) -> (u32, u32) {
        (self.x * SUB, self.y * SUB)
    }

    /// Sous-cellule du quadrant `q` (0 = p00 … 3 = p11), `None` si `q >= 4`.
    pub const fn subcell(self, q: usize) -> Option<(u32, u32)> {
        if q >= 4 {
            return None;
        }
        Some((
            self.x * SUB + (q as u32 & 1),
            self.y * SUB + (q as u32 >> 1),
        ))
    }
}

/// Rectangle entier `[x, x+w) × [y, y+h)` dans le repère indiqué par son contexte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rect {
    /// Abscisse du coin haut-gauche.
    pub x: u32,
    /// Ordonnée du coin haut-gauche.
    pub y: u32,
    /// Largeur.
    pub w: u32,
    /// Hauteur.
    pub h: u32,
}

impl Rect {
    /// Vrai si `(px, py)` appartient au rectangle.
    pub const fn contains(&self, px: u32, py: u32) -> bool {
        px >= self.x && py >= self.y && px - self.x < self.w && py - self.y < self.h
    }

    /// Vrai si les deux rectangles partagent au moins une cellule.
    pub const fn intersects(&self, other: &Rect) -> bool {
        self.x < other.x + other.w
            && other.x < self.x + self.w
            && self.y < other.y + other.h
            && other.y < self.y + self.h
    }

    /// Même rectangle exprimé en sous-cellules (facteur 2).
    pub const fn to_subcells(self) -> Rect {
        Rect {
            x: self.x * SUB,
            y: self.y * SUB,
            w: self.w * SUB,
            h: self.h * SUB,
        }
    }
}

/// Rôle d'une position intérieure `k` (0..784) d'une tuile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PositionRole {
    /// Bit de données `bit` (0..768) du mot de 96 octets, émis MSB-first :
    /// octet `bit / 8`, masque `0x80 >> (bit % 8)`.
    Data {
        /// Indice du bit dans le mot.
        bit: usize,
    },
    /// Pilote `j` (0..16).
    Pilot {
        /// Indice du pilote.
        j: usize,
    },
}

/// Nature statique d'une macro-cellule du canvas P0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellKind {
    /// Fond de marge 0,5.
    Background,
    /// Anneau blanc autour du marqueur `marker`.
    MarkerQuiet {
        /// ID du marqueur (0..4).
        marker: usize,
    },
    /// Cellule du carré 6 × 6 du marqueur `marker`.
    Marker {
        /// ID du marqueur (0..4).
        marker: usize,
        /// Vrai si la cellule est blanche.
        white: bool,
    },
    /// Étalon d'indice `index` (0..7), rangée du haut si `top`.
    Calibration {
        /// Indice du niveau dans [`CALIBRATION_MILLI`].
        index: usize,
        /// Rangée du haut (y=2) ou du bas (y=106).
        top: bool,
    },
    /// Anneau externe (x/y local = 0 ou 31) de la tuile `tile`.
    TileOuter {
        /// Indice de tuile.
        tile: usize,
    },
    /// Anneau interne (x/y local = 1 ou 30) de la tuile `tile`.
    TileInner {
        /// Indice de tuile.
        tile: usize,
        /// Parité impaire de `mx + my` (→ 0,75).
        odd: bool,
    },
    /// Position intérieure modulée `position` (0..784) de la tuile `tile`.
    Interior {
        /// Indice de tuile.
        tile: usize,
        /// Position intérieure ligne-major.
        position: usize,
    },
}

impl CellKind {
    /// Luminance linéaire fixe (millièmes) d'une cellule non modulée ; `None` pour l'intérieur.
    pub const fn static_milli(self) -> Option<u16> {
        match self {
            CellKind::Background => Some(BACKGROUND_MILLI),
            CellKind::MarkerQuiet { .. } => Some(MARKER_WHITE_MILLI),
            CellKind::Marker { white: true, .. } => Some(MARKER_WHITE_MILLI),
            CellKind::Marker { white: false, .. } => Some(MARKER_BLACK_MILLI),
            CellKind::Calibration { index, .. } => Some(CALIBRATION_MILLI[index]),
            CellKind::TileOuter { .. } => Some(TILE_OUTER_MILLI),
            CellKind::TileInner { odd: false, .. } => Some(CHECKER_EVEN_MILLI),
            CellKind::TileInner { odd: true, .. } => Some(CHECKER_ODD_MILLI),
            CellKind::Interior { .. } => None,
        }
    }
}

/// Origine (coin haut-gauche, en macro-cellules) de la tuile `tile` (0..18, ligne-major).
pub const fn tile_origin(tile: usize) -> Option<MacroCell> {
    if tile >= TILE_COUNT {
        return None;
    }
    let col = tile as u32 % TILE_COLS;
    let row = tile as u32 / TILE_COLS;
    Some(MacroCell {
        x: TILE_ORIGIN.0 + TILE_SIZE * col,
        y: TILE_ORIGIN.1 + TILE_SIZE * row,
    })
}

/// Emprise 32 × 32 de la tuile `tile`, en macro-cellules.
pub const fn tile_rect(tile: usize) -> Option<Rect> {
    match tile_origin(tile) {
        Some(o) => Some(Rect {
            x: o.x,
            y: o.y,
            w: TILE_SIZE,
            h: TILE_SIZE,
        }),
        None => None,
    }
}

/// Emprise de la zone de données (les 18 tuiles), en macro-cellules : 192 × 96 à (8,8).
pub const fn data_zone_rect() -> Rect {
    Rect {
        x: TILE_ORIGIN.0,
        y: TILE_ORIGIN.1,
        w: TILE_SIZE * TILE_COLS,
        h: TILE_SIZE * TILE_ROWS,
    }
}

/// Coordonnées locales `(lx, ly)` (2..=29) de la position intérieure `k`.
pub const fn position_local(k: usize) -> Option<(u32, u32)> {
    if k >= POSITIONS {
        return None;
    }
    let n = INTERIOR_SIZE as usize;
    Some((TILE_BORDER + (k % n) as u32, TILE_BORDER + (k / n) as u32))
}

/// Position intérieure `k` des coordonnées locales `(lx, ly)`, `None` hors intérieur.
pub const fn local_position(lx: u32, ly: u32) -> Option<usize> {
    let lo = TILE_BORDER;
    let hi = TILE_BORDER + INTERIOR_SIZE; // exclu
    if lx < lo || ly < lo || lx >= hi || ly >= hi {
        return None;
    }
    Some(((ly - lo) * INTERIOR_SIZE + (lx - lo)) as usize)
}

/// Macro-cellule globale de la position intérieure `k` de la tuile `tile`.
pub const fn position_cell(tile: usize, k: usize) -> Option<MacroCell> {
    match (tile_origin(tile), position_local(k)) {
        (Some(o), Some((lx, ly))) => Some(MacroCell {
            x: o.x + lx,
            y: o.y + ly,
        }),
        _ => None,
    }
}

/// Rôle de la position intérieure `k` : 768 bits de données puis 16 pilotes.
pub const fn position_role(k: usize) -> Option<PositionRole> {
    if k < DATA_BITS {
        Some(PositionRole::Data { bit: k })
    } else if k < POSITIONS {
        Some(PositionRole::Pilot { j: k - DATA_BITS })
    } else {
        None
    }
}

/// Position intérieure portant le bit de données `bit` (0..768) d'un mot.
pub const fn data_bit_position(bit: usize) -> Option<usize> {
    if bit < DATA_BITS {
        Some(bit)
    } else {
        None
    }
}

/// Position intérieure du pilote `j` (0..16).
pub const fn pilot_position(j: usize) -> Option<usize> {
    if j < PILOT_COUNT {
        Some(DATA_BITS + j)
    } else {
        None
    }
}

/// Bit du pilote `j` pour la voie `lane` : B=j&1, H=(j>>1)&1, V=(j>>2)&1, D=(j>>3)&1.
pub const fn pilot_bit(j: usize, lane: Lane) -> Option<bool> {
    if j >= PILOT_COUNT {
        return None;
    }
    Some((j >> lane.index()) & 1 == 1)
}

/// Bit `bit` (0..768) d'un mot de 96 octets, MSB-first.
pub const fn word_bit(word: &[u8; WORD_BYTES], bit: usize) -> Option<bool> {
    if bit >= DATA_BITS {
        return None;
    }
    Some(word[bit / 8] & (0x80 >> (bit % 8)) != 0)
}

/// Macro-cellule globale portant le bit de données `bit` de la tuile `tile`.
pub const fn data_bit_cell(tile: usize, bit: usize) -> Option<MacroCell> {
    match data_bit_position(bit) {
        Some(k) => position_cell(tile, k),
        None => None,
    }
}

/// Inverse de [`position_cell`] : `(tuile, position)` d'une macro-cellule intérieure.
pub const fn cell_position(cell: MacroCell) -> Option<(usize, usize)> {
    let zone = data_zone_rect();
    if !zone.contains(cell.x, cell.y) {
        return None;
    }
    let dx = cell.x - TILE_ORIGIN.0;
    let dy = cell.y - TILE_ORIGIN.1;
    let tile = ((dy / TILE_SIZE) * TILE_COLS + dx / TILE_SIZE) as usize;
    match local_position(dx % TILE_SIZE, dy % TILE_SIZE) {
        Some(k) => Some((tile, k)),
        None => None,
    }
}

/// Macro-cellule et quadrant (0..4) d'une sous-cellule du canvas P0.
pub const fn subcell_macro(sx: u32, sy: u32) -> Option<(MacroCell, usize)> {
    if sx >= CANVAS_W || sy >= CANVAS_H {
        return None;
    }
    Some((
        MacroCell {
            x: sx / SUB,
            y: sy / SUB,
        },
        ((sy % SUB) * 2 + sx % SUB) as usize,
    ))
}

/// Emprise du carré noir 6 × 6 du marqueur `marker` (0..4), en macro-cellules.
pub const fn marker_rect(marker: usize) -> Option<Rect> {
    if marker >= 4 {
        return None;
    }
    let (x, y) = MARKER_ORIGINS[marker];
    Some(Rect {
        x,
        y,
        w: MARKER_SIZE,
        h: MARKER_SIZE,
    })
}

/// Emprise du marqueur et de son anneau blanc (8 × 8), en macro-cellules.
pub const fn marker_quiet_rect(marker: usize) -> Option<Rect> {
    match marker_rect(marker) {
        Some(r) => Some(Rect {
            x: r.x - MARKER_QUIET,
            y: r.y - MARKER_QUIET,
            w: r.w + 2 * MARKER_QUIET,
            h: r.h + 2 * MARKER_QUIET,
        }),
        None => None,
    }
}

/// Coins du marqueur `marker` en coordonnées **continues de sous-cellule** du canvas P0, dans
/// l'ordre OpenCV : 0 haut-gauche, 1 haut-droit, 2 bas-droit, 3 bas-gauche (sens horaire).
///
/// Ce sont les bords extérieurs du carré noir. Pour un rendu à l'échelle `s` décalé de
/// `(ox, oy)` pixels, le coin écran vaut `(ox + s*x, oy + s*y)` ; la valeur comparable à
/// `cv2.aruco.detectMarkers` (centre de pixel = entier) est ce point moins `(0,5, 0,5)`.
pub fn marker_corners(marker: usize) -> Option<[(f64, f64); 4]> {
    let r = marker_rect(marker)?.to_subcells();
    let (x0, y0) = (f64::from(r.x), f64::from(r.y));
    let (x1, y1) = (f64::from(r.x + r.w), f64::from(r.y + r.h));
    Some([(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
}

/// Emprise de l'étalon `index` (0..7), rangée du haut si `top`, en macro-cellules.
pub const fn calibration_rect(index: usize, top: bool) -> Option<Rect> {
    if index >= CALIBRATION_MILLI.len() {
        return None;
    }
    Some(Rect {
        x: CALIBRATION_X0 + CALIBRATION_STEP * index as u32,
        y: if top {
            CALIBRATION_Y_TOP
        } else {
            CALIBRATION_Y_BOTTOM
        },
        w: CALIBRATION_W,
        h: CALIBRATION_H,
    })
}

/// Nature de la macro-cellule `cell`, `None` hors de la grille 208 × 112.
pub fn classify(cell: MacroCell) -> Option<CellKind> {
    if cell.x >= GRID_W || cell.y >= GRID_H {
        return None;
    }
    let zone = data_zone_rect();
    if zone.contains(cell.x, cell.y) {
        let dx = cell.x - TILE_ORIGIN.0;
        let dy = cell.y - TILE_ORIGIN.1;
        let tile = ((dy / TILE_SIZE) * TILE_COLS + dx / TILE_SIZE) as usize;
        let (lx, ly) = (dx % TILE_SIZE, dy % TILE_SIZE);
        let last = TILE_SIZE - 1;
        if lx == 0 || ly == 0 || lx == last || ly == last {
            return Some(CellKind::TileOuter { tile });
        }
        if lx == 1 || ly == 1 || lx == last - 1 || ly == last - 1 {
            return Some(CellKind::TileInner {
                tile,
                odd: (cell.x + cell.y) % 2 == 1,
            });
        }
        let position = local_position(lx, ly)?;
        return Some(CellKind::Interior { tile, position });
    }
    for marker in 0..4 {
        let quiet = marker_quiet_rect(marker)?;
        if !quiet.contains(cell.x, cell.y) {
            continue;
        }
        let r = marker_rect(marker)?;
        if !r.contains(cell.x, cell.y) {
            return Some(CellKind::MarkerQuiet { marker });
        }
        let (i, j) = ((cell.x - r.x) as usize, (cell.y - r.y) as usize);
        let white = aruco::marker_cell_white(marker, i, j)?;
        return Some(CellKind::Marker { marker, white });
    }
    for top in [true, false] {
        for index in 0..CALIBRATION_MILLI.len() {
            if calibration_rect(index, top)?.contains(cell.x, cell.y) {
                return Some(CellKind::Calibration { index, top });
            }
        }
    }
    Some(CellKind::Background)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canvas_dimensions() {
        assert_eq!((CANVAS_W, CANVAS_H), (416, 224));
        assert_eq!(
            data_zone_rect(),
            Rect {
                x: 8,
                y: 8,
                w: 192,
                h: 96
            }
        );
        assert_eq!(POSITIONS, (INTERIOR_SIZE * INTERIOR_SIZE) as usize);
        assert_eq!(DATA_BITS + PILOT_COUNT, POSITIONS);
        assert_eq!(WORD_BYTES * 8, DATA_BITS);
    }

    #[test]
    fn tiles_do_not_overlap_and_fill_zone() {
        let mut covered = 0u32;
        for a in 0..TILE_COUNT {
            let ra = tile_rect(a).unwrap();
            assert!(ra.x >= 8 && ra.y >= 8 && ra.x + ra.w <= 200 && ra.y + ra.h <= 104);
            covered += ra.w * ra.h;
            for b in (a + 1)..TILE_COUNT {
                assert!(!ra.intersects(&tile_rect(b).unwrap()), "tuiles {a} et {b}");
            }
        }
        assert_eq!(covered, 192 * 96);
        assert_eq!(tile_origin(0), Some(MacroCell { x: 8, y: 8 }));
        assert_eq!(tile_origin(5), Some(MacroCell { x: 168, y: 8 }));
        assert_eq!(tile_origin(17), Some(MacroCell { x: 168, y: 72 }));
        assert_eq!(tile_origin(18), None);
    }

    #[test]
    fn markers_and_calibration_positions() {
        assert_eq!(
            marker_rect(0),
            Some(Rect {
                x: 1,
                y: 1,
                w: 6,
                h: 6
            })
        );
        assert_eq!(
            marker_rect(1),
            Some(Rect {
                x: 201,
                y: 1,
                w: 6,
                h: 6
            })
        );
        assert_eq!(
            marker_rect(2),
            Some(Rect {
                x: 201,
                y: 105,
                w: 6,
                h: 6
            })
        );
        assert_eq!(
            marker_rect(3),
            Some(Rect {
                x: 1,
                y: 105,
                w: 6,
                h: 6
            })
        );
        assert_eq!(marker_rect(4), None);
        let zone = data_zone_rect();
        let mut regions = Vec::new();
        for m in 0..4 {
            let q = marker_quiet_rect(m).unwrap();
            // L'anneau blanc reste dans la grille et hors zone de données.
            assert!(q.x + q.w <= GRID_W && q.y + q.h <= GRID_H);
            assert!(!q.intersects(&zone));
            regions.push(q);
        }
        for top in [true, false] {
            for i in 0..7 {
                let r = calibration_rect(i, top).unwrap();
                assert_eq!(r.x, 48 + 16 * i as u32);
                assert_eq!(r.y, if top { 2 } else { 106 });
                assert_eq!((r.w, r.h), (8, 4));
                assert!(!r.intersects(&zone));
                regions.push(r);
            }
        }
        for (i, a) in regions.iter().enumerate() {
            for b in &regions[i + 1..] {
                assert!(!a.intersects(b), "{a:?} {b:?}");
            }
        }
        // Coins OpenCV du marqueur 0 en sous-cellules.
        assert_eq!(
            marker_corners(0).unwrap(),
            [(2.0, 2.0), (14.0, 2.0), (14.0, 14.0), (2.0, 14.0)]
        );
        assert_eq!(marker_corners(2).unwrap()[2], (414.0, 222.0));
    }

    #[test]
    fn position_mapping_roundtrip() {
        for tile in 0..TILE_COUNT {
            for k in 0..POSITIONS {
                let c = position_cell(tile, k).unwrap();
                assert_eq!(cell_position(c), Some((tile, k)));
                assert_eq!(classify(c), Some(CellKind::Interior { tile, position: k }));
            }
        }
        assert_eq!(position_local(0), Some((2, 2)));
        assert_eq!(position_local(27), Some((29, 2)));
        assert_eq!(position_local(28), Some((2, 3)));
        assert_eq!(position_local(783), Some((29, 29)));
        assert_eq!(position_local(784), None);
        assert_eq!(position_role(767), Some(PositionRole::Data { bit: 767 }));
        assert_eq!(position_role(768), Some(PositionRole::Pilot { j: 0 }));
        assert_eq!(position_role(783), Some(PositionRole::Pilot { j: 15 }));
        assert_eq!(pilot_position(15), Some(783));
        assert_eq!(data_bit_cell(0, 0), Some(MacroCell { x: 10, y: 10 }));
        assert_eq!(cell_position(MacroCell { x: 9, y: 10 }), None);
    }

    #[test]
    fn pilot_bits_follow_spec() {
        for j in 0..16 {
            assert_eq!(pilot_bit(j, Lane::B), Some(j & 1 == 1));
            assert_eq!(pilot_bit(j, Lane::H), Some((j >> 1) & 1 == 1));
            assert_eq!(pilot_bit(j, Lane::V), Some((j >> 2) & 1 == 1));
            assert_eq!(pilot_bit(j, Lane::D), Some((j >> 3) & 1 == 1));
        }
        assert_eq!(pilot_bit(16, Lane::B), None);
    }

    #[test]
    fn border_rings_and_checker_parity() {
        for tile in 0..TILE_COUNT {
            let o = tile_origin(tile).unwrap();
            for ly in 0..32 {
                for lx in 0..32 {
                    let c = MacroCell {
                        x: o.x + lx,
                        y: o.y + ly,
                    };
                    let kind = classify(c).unwrap();
                    let outer = lx == 0 || ly == 0 || lx == 31 || ly == 31;
                    let inner = !outer && (lx == 1 || ly == 1 || lx == 30 || ly == 30);
                    if outer {
                        assert_eq!(kind, CellKind::TileOuter { tile });
                    } else if inner {
                        // Parité globale = parité locale car les origines sont paires.
                        assert_eq!(
                            kind,
                            CellKind::TileInner {
                                tile,
                                odd: (lx + ly) % 2 == 1
                            }
                        );
                    } else {
                        assert!(matches!(kind, CellKind::Interior { .. }));
                    }
                }
            }
        }
    }

    #[test]
    fn subcell_quadrants() {
        let c = MacroCell { x: 10, y: 20 };
        assert_eq!(c.subcell(0), Some((20, 40)));
        assert_eq!(c.subcell(1), Some((21, 40)));
        assert_eq!(c.subcell(2), Some((20, 41)));
        assert_eq!(c.subcell(3), Some((21, 41)));
        assert_eq!(c.subcell(4), None);
        assert_eq!(subcell_macro(21, 41), Some((c, 3)));
        assert_eq!(subcell_macro(416, 0), None);
    }
}
