//! Géométrie de la trame lab-frame v2 (`research/lab/docs/FORMAT.md` §3, §5.1), portée de
//! `research/lab/crates/vq-lab-core/src/layout.rs` pour le seul binaire dense (granule d'une cellule).
//!
//! Pixels écran entiers, origine en haut à gauche, rectangles semi-ouverts. Module
//! `M = max(6, ⌊min(L, H) / 100⌋)`. Seul ajout par rapport au labo : la position des bandeaux
//! d'en-tête est un paramètre ([`HeaderPlacement`]) : centrée (lab-frame v2, ce qu'affiche A-d1)
//! ou ancrée à `x = 10M` (FF1, ADR 0012 D1 ; jamais filmée).

/// Colonnes de cellules d'un bandeau d'en-tête.
pub const HEADER_COLS: u32 = 64;
/// Rangées de cellules d'un bandeau d'en-tête.
pub const HEADER_ROWS: u32 = 4;
/// Bits portés par la règle temporelle.
pub const RULER_BITS: u32 = 6;
/// Bandes verticales d'une règle.
pub const RULER_STRIPES: u32 = 2 * RULER_BITS;

/// Rectangle semi-ouvert en pixels écran.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    /// Abscisse de début.
    pub x0: u32,
    /// Ordonnée de début.
    pub y0: u32,
    /// Abscisse de fin (exclue).
    pub x1: u32,
    /// Ordonnée de fin (exclue).
    pub y1: u32,
}

impl Rect {
    /// `[x0, x1) × [y0, y1)`.
    pub const fn new(x0: u32, y0: u32, x1: u32, y1: u32) -> Rect {
        Rect { x0, y0, x1, y1 }
    }
    /// Largeur.
    pub const fn w(&self) -> u32 {
        self.x1 - self.x0
    }
    /// Hauteur.
    pub const fn h(&self) -> u32 {
        self.y1 - self.y0
    }
}

/// Position horizontale des bandeaux d'en-tête.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderPlacement {
    /// Centrés : `x0 = ⌊(L − 64M)/2⌋` (lab-frame v2).
    Centered,
    /// Ancrés : `x0 = 10M` (FF1, ADR 0012 D1).
    Anchored,
}

/// Géométrie d'une trame pour un écran donné.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameLayout {
    /// Largeur de l'écran (pixels).
    pub width: u32,
    /// Hauteur de l'écran (pixels).
    pub height: u32,
    /// Module M (pixels).
    pub module: u32,
    /// Carré noir des marqueurs 0 (haut gauche), 1 (haut droit), 2 (bas droit), 3 (bas gauche).
    pub marker: [Rect; 4],
    /// Anneau blanc (8M × 8M) de chaque marqueur.
    pub marker_quiet: [Rect; 4],
    /// Bandeaux : 0 = haut, 1 = bas.
    pub header: [Rect; 2],
    /// Rampes : 0 = haut, 1 = bas.
    pub ramp: [Rect; 2],
    /// Règles : 0 = gauche, 1 = droite.
    pub ruler: [Rect; 2],
    /// Zone de données.
    pub data: Rect,
}

impl FrameLayout {
    /// Géométrie lab-frame v2 (bandeaux centrés) ; `None` si l'écran est hors limites.
    pub fn lab_v2(width: u32, height: u32) -> Option<FrameLayout> {
        Self::new(width, height, HeaderPlacement::Centered)
    }

    /// Géométrie pour un écran `width × height` au module par défaut
    /// `M = max(6, ⌊min(L, H) / 100⌋)`.
    pub fn new(width: u32, height: u32, placement: HeaderPlacement) -> Option<FrameLayout> {
        if width == 0 || height == 0 || width > 16_384 || height > 16_384 {
            return None;
        }
        Self::with_module(width, height, (width.min(height) / 100).max(6), placement)
    }

    /// Géométrie pour un écran `width × height` au module `module` imposé (FF1 annonce M dans
    /// son bandeau, ADR 0012 D1 ; le labo le déduit de l'écran). `None` si l'écran est hors
    /// limites ou trop petit pour ce module (`L ≥ 84M`, `H ≥ 30M`, `M ≥ 1`).
    pub fn with_module(
        width: u32,
        height: u32,
        module: u32,
        placement: HeaderPlacement,
    ) -> Option<FrameLayout> {
        if width == 0 || height == 0 || width > 16_384 || height > 16_384 {
            return None;
        }
        if module == 0 || module > 16_384 / 84 {
            return None;
        }
        let m = module;
        if width < 84 * m || height < 30 * m {
            return None;
        }
        let (w, h) = (width, height);
        let quiet = |x: u32, y: u32| Rect::new(x, y, x + 8 * m, y + 8 * m);
        let marker_quiet = [
            quiet(m, m),
            quiet(w - 9 * m, m),
            quiet(w - 9 * m, h - 9 * m),
            quiet(m, h - 9 * m),
        ];
        let marker = marker_quiet.map(|q| Rect::new(q.x0 + m, q.y0 + m, q.x1 - m, q.y1 - m));
        let hx0 = match placement {
            HeaderPlacement::Centered => (w - HEADER_COLS * m) / 2,
            HeaderPlacement::Anchored => 10 * m,
        };
        let hx1 = hx0 + HEADER_COLS * m;
        Some(FrameLayout {
            width,
            height,
            module: m,
            marker,
            marker_quiet,
            header: [
                Rect::new(hx0, 2 * m, hx1, 6 * m),
                Rect::new(hx0, h - 6 * m, hx1, h - 2 * m),
            ],
            ramp: [
                Rect::new(10 * m, 7 * m, w - 10 * m, 9 * m),
                Rect::new(10 * m, h - 9 * m, w - 10 * m, h - 7 * m),
            ],
            ruler: [
                Rect::new(m, 10 * m, 9 * m, h - 10 * m),
                Rect::new(w - 9 * m, 10 * m, w - m, h - 10 * m),
            ],
            data: Rect::new(10 * m, 10 * m, w - 10 * m, h - 10 * m),
        })
    }

    /// Coins écran du marqueur `id` (ordre OpenCV : haut-gauche, haut-droit, bas-droit,
    /// bas-gauche du carré noir).
    pub fn marker_corners(&self, id: usize) -> [(f64, f64); 4] {
        let r = self.marker[id];
        let (x0, y0, x1, y1) = (
            f64::from(r.x0),
            f64::from(r.y0),
            f64::from(r.x1),
            f64::from(r.y1),
        );
        [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    }

    /// Centre écran de la cellule `(col, row)` du bandeau `band`.
    pub fn header_cell_center(&self, band: usize, col: u32, row: u32) -> (f64, f64) {
        let r = self.header[band];
        let m = f64::from(self.module);
        (
            f64::from(r.x0) + (f64::from(col) + 0.5) * m,
            f64::from(r.y0) + (f64::from(row) + 0.5) * m,
        )
    }

    /// Largeur d'une bande de règle et décalage de la première bande.
    pub fn ruler_stripe(&self) -> (u32, u32) {
        let w = self.ruler[0].w();
        let s = w / RULER_STRIPES;
        (s, (w - s * RULER_STRIPES) / 2)
    }

    /// Abscisse écran du centre de la bande `k` de la règle `side`.
    pub fn ruler_stripe_center(&self, side: usize, k: u32) -> f64 {
        let (s, off) = self.ruler_stripe();
        f64::from(self.ruler[side].x0 + off + k * s) + f64::from(s) / 2.0
    }

    /// Plage `j` d'une rampe partagée en `n`.
    pub fn ramp_patch(&self, band: usize, n: u32, j: u32) -> Rect {
        let r = self.ramp[band];
        let pw = r.w() / n.max(1);
        let off = (r.w() - pw * n.max(1)) / 2;
        Rect::new(r.x0 + off + j * pw, r.y0, r.x0 + off + (j + 1) * pw, r.y1)
    }
}

/// Grille de cellules binaires de la zone de données et treillis de pilotes (granule 1).
///
/// Pilotes aux cellules `(cx, cy)` telles que `cx mod P = ⌊P/2⌋` et `cy mod P = ⌊P/2⌋`,
/// d'indice `(cy / P) · pilot_cols + cx / P`. Les cellules de données sont les autres, en ordre
/// ligne-major.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellGrid {
    /// Côté de cellule (pixels écran).
    pub cell_px: u32,
    /// Colonnes.
    pub cols: u32,
    /// Rangées.
    pub rows: u32,
    /// Pixel écran du coin haut-gauche de la cellule (0, 0).
    pub x0: u32,
    /// Idem, ordonnée.
    pub y0: u32,
    /// Pas du treillis de pilotes (0 = aucun).
    pub pilot_spacing: u32,
}

impl CellGrid {
    /// Grille centrée dans `zone`.
    pub fn new(zone: Rect, cell_px: u32, pilot_spacing: u32) -> Option<CellGrid> {
        if cell_px == 0 {
            return None;
        }
        let cols = zone.w() / cell_px;
        let rows = zone.h() / cell_px;
        if cols < 2 || rows < 2 {
            return None;
        }
        Some(CellGrid {
            cell_px,
            cols,
            rows,
            x0: zone.x0 + (zone.w() - cols * cell_px) / 2,
            y0: zone.y0 + (zone.h() - rows * cell_px) / 2,
            pilot_spacing,
        })
    }

    /// Nombre total de cellules.
    pub fn cells(&self) -> usize {
        self.cols as usize * self.rows as usize
    }

    fn pilot_axis_count(&self, n: u32) -> u32 {
        let p = self.pilot_spacing;
        if p == 0 || n <= p / 2 {
            0
        } else {
            (n - p / 2 - 1) / p + 1
        }
    }

    /// Pilotes par rangée de pilotes.
    pub fn pilot_cols(&self) -> u32 {
        self.pilot_axis_count(self.cols)
    }

    /// Rangées de pilotes.
    pub fn pilot_rows(&self) -> u32 {
        self.pilot_axis_count(self.rows)
    }

    /// Nombre de pilotes.
    pub fn pilot_count(&self) -> usize {
        self.pilot_cols() as usize * self.pilot_rows() as usize
    }

    /// Indice du pilote en `(cx, cy)`, s'il y en a un.
    #[inline]
    pub fn pilot_at(&self, cx: u32, cy: u32) -> Option<u32> {
        let p = self.pilot_spacing;
        if p != 0 && cx % p == p / 2 && cy % p == p / 2 {
            Some((cy / p) * self.pilot_cols() + cx / p)
        } else {
            None
        }
    }

    /// Cellule du pilote `idx`.
    pub fn pilot_cell(&self, idx: u32) -> (u32, u32) {
        let pc = self.pilot_cols().max(1);
        let p = self.pilot_spacing;
        ((idx % pc) * p + p / 2, (idx / pc) * p + p / 2)
    }

    /// Vrai si la rangée `cy` porte des pilotes.
    #[inline]
    pub fn row_has_pilots(&self, cy: u32) -> bool {
        let p = self.pilot_spacing;
        p != 0 && cy % p == p / 2
    }

    /// Nombre de cellules de données.
    pub fn data_cells(&self) -> usize {
        self.cells() - self.pilot_count()
    }

    /// Rang (parmi les cellules de données) de la première cellule de données de la rangée `cy`.
    pub fn data_row_start(&self, cy: u32) -> usize {
        let pilot_rows_before = self.pilot_axis_count(cy) as usize;
        cy as usize * self.cols as usize - pilot_rows_before * self.pilot_cols() as usize
    }

    /// Cellules de données de la rangée `cy`.
    pub fn data_row_len(&self, cy: u32) -> usize {
        if self.row_has_pilots(cy) {
            (self.cols - self.pilot_cols()) as usize
        } else {
            self.cols as usize
        }
    }

    /// Centre écran (continu) de la cellule `(cx, cy)`.
    #[inline]
    pub fn cell_center(&self, cx: u32, cy: u32) -> (f64, f64) {
        let c = f64::from(self.cell_px);
        (
            f64::from(self.x0) + (f64::from(cx) + 0.5) * c,
            f64::from(self.y0) + (f64::from(cy) + 0.5) * c,
        )
    }

    /// Cellule `(cx, cy)` de chaque cellule de données, dans l'ordre des données.
    pub fn data_cell_positions(&self) -> Vec<(u32, u32)> {
        let mut v = Vec::with_capacity(self.data_cells());
        for cy in 0..self.rows {
            for cx in 0..self.cols {
                if self.pilot_at(cx, cy).is_none() {
                    v.push((cx, cy));
                }
            }
        }
        v
    }
}

/// Format d'une condition de la trame (connu du récepteur).
#[derive(Clone, Debug, PartialEq)]
pub struct CondFormat {
    /// Binaire dense en luma (seules conditions démodulées par ce front).
    pub binary: bool,
    /// Côté de cellule (pixels écran).
    pub cell_px: u32,
    /// Pas des pilotes.
    pub pilot_spacing: u32,
    /// Codes sRGB des niveaux (binaire : bas, haut).
    pub level_codes: Vec<u8>,
    /// Rampe : (code affiché, niveau de la condition s'il y a lieu), dans l'ordre des plages.
    pub ramp: Vec<(u8, Option<u16>)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_3200x2000_matches_format() {
        let l = FrameLayout::lab_v2(3200, 2000).unwrap();
        assert_eq!(l.module, 20);
        assert_eq!(l.marker[0], Rect::new(40, 40, 160, 160));
        assert_eq!(l.marker[2], Rect::new(3040, 1840, 3160, 1960));
        assert_eq!(l.header[0], Rect::new(960, 40, 2240, 120));
        assert_eq!(l.data, Rect::new(200, 200, 3000, 1800));
        assert_eq!(l.ruler_stripe(), (13, 2));
        let a = FrameLayout::new(3200, 2000, HeaderPlacement::Anchored).unwrap();
        assert_eq!(a.header[0], Rect::new(200, 40, 1480, 120));
        // Module imposé (FF1) : M = 12 en 3200 × 2000 ; refus des modules hors limites.
        let b = FrameLayout::with_module(3200, 2000, 12, HeaderPlacement::Anchored).unwrap();
        assert_eq!(b.header[0], Rect::new(120, 24, 888, 72));
        assert_eq!(b.data, Rect::new(120, 120, 3080, 1880));
        assert_eq!(
            FrameLayout::with_module(3200, 2000, 20, HeaderPlacement::Centered),
            Some(l)
        );
        for m in [0, 39, 195, u32::MAX] {
            assert!(FrameLayout::with_module(3200, 2000, m, HeaderPlacement::Anchored).is_none());
        }
    }

    #[test]
    fn binary_2px_grid_counts() {
        // ADR 0012 : 1 120 000 cellules de 2 px dont 17 500 pilotes en 3200 × 2000, M = 20.
        let l = FrameLayout::lab_v2(3200, 2000).unwrap();
        let g = CellGrid::new(l.data, 2, 8).unwrap();
        assert_eq!(g.cells(), 1_120_000);
        assert_eq!(g.pilot_count(), 17_500);
        assert_eq!(g.data_cells(), 1_102_500);
        let g3 = CellGrid::new(l.data, 3, 8).unwrap();
        assert_eq!(g3.data_cells(), 489_450);
    }

    #[test]
    fn data_ordinals_follow_row_major_order() {
        let l = FrameLayout::lab_v2(960, 600).unwrap();
        for (cell, p) in [(1u32, 8u32), (2, 8), (3, 4), (5, 0)] {
            let g = CellGrid::new(l.data, cell, p).unwrap();
            let mut ord = 0usize;
            for cy in 0..g.rows {
                assert_eq!(g.data_row_start(cy), ord);
                let mut n = 0;
                for cx in 0..g.cols {
                    match g.pilot_at(cx, cy) {
                        Some(i) => assert_eq!(g.pilot_cell(i), (cx, cy)),
                        None => n += 1,
                    }
                }
                assert_eq!(g.data_row_len(cy), n);
                ord += n;
            }
            assert_eq!(ord, g.data_cells());
        }
    }
}
