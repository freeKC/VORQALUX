//! Géométrie normative de l'image de test « lab-frame » v1 (FORMAT.md §3).
//!
//! Tout est exprimé en pixels écran entiers, origine en haut à gauche, rectangles semi-ouverts
//! `[x0, x1) × [y0, y1)`. L'unité de construction est le module `M = max(6, ⌊min(L, H) / 100⌋)`.
//!
//! ```text
//!  ┌───────────┬──────────────────────────────────────────┬───────────┐
//!  │ ArUco 0   │ en-tête haut (64 × 4 cellules de M)       │ ArUco 1   │
//!  │ (8M × 8M) │ rampe photométrique haute (2M)            │           │
//!  ├────┬──────┴──────────────────────────────────────────┴──────┬────┤
//!  │règle│                                                       │règle│
//!  │ G  │             zone de données (cellules + pilotes)       │ D  │
//!  │(8M)│                                                        │(8M)│
//!  ├────┴──────┬──────────────────────────────────────────┬──────┴────┤
//!  │ ArUco 3   │ rampe photométrique basse                 │ ArUco 2   │
//!  │           │ en-tête bas                               │           │
//!  └───────────┴──────────────────────────────────────────┴───────────┘
//! ```

use crate::error::{LabError, LabResult};

/// Version du format lab-frame décrit par ce module.
pub const LAB_FRAME_VERSION: u8 = 2;
/// Colonnes de cellules d'un bandeau d'en-tête.
pub const HEADER_COLS: u32 = 64;
/// Rangées de cellules d'un bandeau d'en-tête.
pub const HEADER_ROWS: u32 = 4;
/// Bits portés par la règle temporelle (position de campagne modulo 64).
pub const RULER_BITS: u32 = 6;
/// Bandes verticales de la règle : chaque bit et son complément.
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
    /// Construit `[x0, x1) × [y0, y1)`.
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
    /// Vrai si le pixel `(x, y)` est dans le rectangle.
    pub const fn contains(&self, x: u32, y: u32) -> bool {
        x >= self.x0 && x < self.x1 && y >= self.y0 && y < self.y1
    }
}

/// Géométrie d'une image lab-frame pour un écran donné.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabLayout {
    /// Largeur de l'écran (pixels).
    pub width: u32,
    /// Hauteur de l'écran (pixels).
    pub height: u32,
    /// Module M (pixels).
    pub module: u32,
    /// Carré noir des marqueurs ArUco 0 (haut gauche), 1 (haut droit), 2 (bas droit),
    /// 3 (bas gauche) : 6 × 6 modules, bordure noire comprise.
    pub marker: [Rect; 4],
    /// Anneau blanc d'un module autour de chaque marqueur (rectangle extérieur, 8M × 8M).
    pub marker_quiet: [Rect; 4],
    /// Bandeaux d'en-tête : 0 = haut, 1 = bas (64 × 4 cellules de M × M).
    pub header: [Rect; 2],
    /// Rampes photométriques : 0 = haut, 1 = bas (hauteur 2M).
    pub ramp: [Rect; 2],
    /// Règles temporelles : 0 = gauche, 1 = droite (largeur 8M).
    pub ruler: [Rect; 2],
    /// Zone de données (la grille de cellules y est centrée).
    pub data: Rect,
}

impl LabLayout {
    /// Géométrie pour un écran `width × height` (paysage ou carré).
    pub fn new(width: u32, height: u32) -> LabResult<LabLayout> {
        if width == 0 || height == 0 || width > 16_384 || height > 16_384 {
            return Err(LabError::Layout(format!(
                "écran {width}×{height} hors limites"
            )));
        }
        let m = (width.min(height) / 100).max(6);
        if width < 84 * m || height < 30 * m {
            return Err(LabError::Layout(format!(
                "écran {width}×{height} trop petit (M = {m} : exigé largeur ≥ 84M et hauteur ≥ 30M)"
            )));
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
        let hx0 = (w - HEADER_COLS * m) / 2;
        let hx1 = hx0 + HEADER_COLS * m;
        let header = [
            Rect::new(hx0, 2 * m, hx1, 6 * m),
            Rect::new(hx0, h - 6 * m, hx1, h - 2 * m),
        ];
        let ramp = [
            Rect::new(10 * m, 7 * m, w - 10 * m, 9 * m),
            Rect::new(10 * m, h - 9 * m, w - 10 * m, h - 7 * m),
        ];
        let ruler = [
            Rect::new(m, 10 * m, 9 * m, h - 10 * m),
            Rect::new(w - 9 * m, 10 * m, w - m, h - 10 * m),
        ];
        let data = Rect::new(10 * m, 10 * m, w - 10 * m, h - 10 * m);
        Ok(LabLayout {
            width,
            height,
            module: m,
            marker,
            marker_quiet,
            header,
            ramp,
            ruler,
            data,
        })
    }

    /// Coins écran (continus) du marqueur `id`, dans l'ordre OpenCV : haut-gauche, haut-droit,
    /// bas-droit, bas-gauche du carré noir (le marqueur n'est jamais tourné à l'émission).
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

    /// Centre écran de la cellule d'en-tête `(col, row)` du bandeau `band`.
    pub fn header_cell_center(&self, band: usize, col: u32, row: u32) -> (f64, f64) {
        let r = self.header[band];
        let m = f64::from(self.module);
        (
            f64::from(r.x0) + (f64::from(col) + 0.5) * m,
            f64::from(r.y0) + (f64::from(row) + 0.5) * m,
        )
    }

    /// Largeur d'une bande de règle et décalage de la première bande dans la règle.
    pub fn ruler_stripe(&self) -> (u32, u32) {
        let w = self.ruler[0].w();
        let s = w / RULER_STRIPES;
        (s, (w - s * RULER_STRIPES) / 2)
    }

    /// Abscisse écran du centre de la bande `k` (0..12) de la règle `side`.
    pub fn ruler_stripe_center(&self, side: usize, k: u32) -> f64 {
        let (s, off) = self.ruler_stripe();
        f64::from(self.ruler[side].x0 + off + k * s) + f64::from(s) / 2.0
    }

    /// Partage d'une rampe en `n` plages : (x0, largeur) de la plage `j`.
    pub fn ramp_patch(&self, band: usize, n: u32, j: u32) -> Rect {
        let r = self.ramp[band];
        let pw = r.w() / n.max(1);
        let off = (r.w() - pw * n.max(1)) / 2;
        Rect::new(r.x0 + off + j * pw, r.y0, r.x0 + off + (j + 1) * pw, r.y1)
    }
}

/// Grille de cellules de la zone de données, avec son treillis de pilotes.
///
/// Les pilotes occupent un granule entier (`granule × granule` cellules ; 1 pour PAM/binaire)
/// aux granules `(gx, gy)` tels que `gx mod P = ⌊P/2⌋` et `gy mod P = ⌊P/2⌋` (P = pas du
/// treillis). Pilote `(pi, pj) = (gx / P, gy / P)`, d'indice `pj · pilot_cols + pi`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellGrid {
    /// Côté de cellule (pixels écran).
    pub cell_px: u32,
    /// Colonnes de cellules.
    pub cols: u32,
    /// Rangées de cellules.
    pub rows: u32,
    /// Pixel écran du coin haut-gauche de la cellule (0, 0).
    pub x0: u32,
    /// Idem, ordonnée.
    pub y0: u32,
    /// Côté du granule de la modulation (cellules).
    pub granule: u32,
    /// Pas du treillis de pilotes (granules ; 0 = aucun).
    pub pilot_spacing: u32,
}

impl CellGrid {
    /// Grille centrée dans `zone`, en granules entiers.
    pub fn new(zone: Rect, cell_px: u32, granule: u32, pilot_spacing: u32) -> LabResult<CellGrid> {
        let g = granule.max(1);
        let gpx = cell_px * g;
        let gcols = zone.w() / gpx;
        let grows = zone.h() / gpx;
        if gcols < 2 || grows < 2 {
            return Err(LabError::Layout(format!(
                "zone {}×{} trop petite pour des granules de {gpx} px",
                zone.w(),
                zone.h()
            )));
        }
        let cols = gcols * g;
        let rows = grows * g;
        Ok(CellGrid {
            cell_px,
            cols,
            rows,
            x0: zone.x0 + (zone.w() - cols * cell_px) / 2,
            y0: zone.y0 + (zone.h() - rows * cell_px) / 2,
            granule: g,
            pilot_spacing,
        })
    }

    /// Nombre total de cellules.
    pub fn cells(&self) -> usize {
        self.cols as usize * self.rows as usize
    }

    fn pilot_axis_count(&self, granules: u32) -> u32 {
        let p = self.pilot_spacing;
        if p == 0 || granules <= p / 2 {
            0
        } else {
            (granules - p / 2 - 1) / p + 1
        }
    }

    /// Pilotes par rangée de pilotes.
    pub fn pilot_cols(&self) -> u32 {
        self.pilot_axis_count(self.cols / self.granule)
    }

    /// Rangées de pilotes.
    pub fn pilot_rows(&self) -> u32 {
        self.pilot_axis_count(self.rows / self.granule)
    }

    /// Nombre de pilotes.
    pub fn pilot_count(&self) -> usize {
        self.pilot_cols() as usize * self.pilot_rows() as usize
    }

    /// Indice du pilote couvrant la cellule `(cx, cy)`, s'il y en a un.
    #[inline]
    pub fn pilot_at(&self, cx: u32, cy: u32) -> Option<u32> {
        let p = self.pilot_spacing;
        if p == 0 {
            return None;
        }
        let (gx, gy) = (cx / self.granule, cy / self.granule);
        if gx % p == p / 2 && gy % p == p / 2 {
            Some((gy / p) * self.pilot_cols() + gx / p)
        } else {
            None
        }
    }

    /// Cellule haut-gauche du pilote `idx`.
    pub fn pilot_origin(&self, idx: u32) -> (u32, u32) {
        let pc = self.pilot_cols().max(1);
        let (pi, pj) = (idx % pc, idx / pc);
        let p = self.pilot_spacing;
        (
            (pi * p + p / 2) * self.granule,
            (pj * p + p / 2) * self.granule,
        )
    }

    /// Vrai si la rangée de cellules `cy` contient des pilotes.
    #[inline]
    pub fn row_has_pilots(&self, cy: u32) -> bool {
        let p = self.pilot_spacing;
        p != 0 && (cy / self.granule) % p == p / 2
    }

    /// Cellules pilotes sur une rangée qui en contient.
    pub fn pilot_cells_per_row(&self) -> u32 {
        self.pilot_cols() * self.granule
    }

    /// Nombre de cellules de données (hors pilotes).
    pub fn data_cells(&self) -> usize {
        self.cells() - self.pilot_count() * (self.granule as usize).pow(2)
    }

    /// Rang (parmi les cellules de données, ordre ligne-major) de la première cellule de
    /// données de la rangée `cy`.
    pub fn data_ordinal_row_start(&self, cy: u32) -> usize {
        let p = self.pilot_spacing;
        let g = self.granule;
        let pilot_rows_before = if p == 0 {
            0usize
        } else {
            // Rangées de cellules pilotes strictement avant cy.
            let full_granule_rows = cy / g;
            let pilot_granule_rows = self.pilot_axis_count(full_granule_rows) as usize;
            let mut rows = pilot_granule_rows * g as usize;
            if self.row_has_pilots(cy) {
                rows += (cy % g) as usize;
            }
            rows
        };
        cy as usize * self.cols as usize - pilot_rows_before * self.pilot_cells_per_row() as usize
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_3200x2000() {
        let l = LabLayout::new(3200, 2000).unwrap();
        assert_eq!(l.module, 20);
        assert_eq!(l.marker[0], Rect::new(40, 40, 160, 160));
        assert_eq!(l.marker[2], Rect::new(3040, 1840, 3160, 1960));
        assert_eq!(l.header[0], Rect::new(960, 40, 2240, 120));
        assert_eq!(l.data, Rect::new(200, 200, 3000, 1800));
        assert_eq!(l.ruler_stripe(), (13, 2));
        // Aucune zone ne chevauche une autre.
        let mut all = vec![l.data];
        all.extend(l.marker_quiet);
        all.extend(l.header);
        all.extend(l.ramp);
        all.extend(l.ruler);
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                let overlap = a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1;
                assert!(!overlap, "{a:?} chevauche {b:?}");
            }
        }
    }

    #[test]
    fn small_and_large_screens() {
        assert_eq!(LabLayout::new(1920, 1080).unwrap().module, 10);
        assert_eq!(LabLayout::new(1280, 720).unwrap().module, 7);
        assert_eq!(LabLayout::new(640, 400).unwrap().module, 6);
        assert!(LabLayout::new(400, 400).is_err());
        assert!(LabLayout::new(3840, 2160).is_ok());
    }

    #[test]
    fn pilot_lattice_and_ordinals() {
        let l = LabLayout::new(960, 600).unwrap();
        for (cell, g, p) in [
            (1u32, 1u32, 8u32),
            (3, 1, 8),
            (2, 2, 4),
            (5, 1, 0),
            (1, 4, 3),
        ] {
            let grid = CellGrid::new(l.data, cell, g, p).unwrap();
            let mut ordinal = 0usize;
            let mut pilots = std::collections::BTreeSet::new();
            for cy in 0..grid.rows {
                assert_eq!(
                    grid.data_ordinal_row_start(cy),
                    ordinal,
                    "c={cell} g={g} p={p} cy={cy}"
                );
                for cx in 0..grid.cols {
                    match grid.pilot_at(cx, cy) {
                        Some(i) => {
                            pilots.insert(i);
                            let (ox, oy) = grid.pilot_origin(i);
                            assert!(cx >= ox && cx < ox + g && cy >= oy && cy < oy + g);
                        }
                        None => ordinal += 1,
                    }
                }
            }
            assert_eq!(ordinal, grid.data_cells());
            assert_eq!(pilots.len(), grid.pilot_count());
        }
    }
}
