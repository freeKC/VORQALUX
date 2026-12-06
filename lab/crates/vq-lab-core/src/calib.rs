//! Conditions d'étalonnage (FORMAT.md §5.4) : aplats, damiers, mires de fréquences spatiales,
//! échelons temporels. Elles ne portent pas de symboles de données : leur vérité terrain est une
//! fonction simple de (cellule, état), recalculée par l'analyse.
//!
//! - `flat` : toute la zone au niveau `état mod L` du jeu de niveaux (L = `levels`, 17 par
//!   défaut) : bruit, vignettage, uniformité, courbe de transfert.
//! - `checker` : damier de cellules haut/bas, phase inversée à chaque état : contraste reçu en
//!   fonction de la taille de cellule.
//! - `spatial_freq` : moitié haute en barres verticales, moitié basse en barres horizontales ;
//!   chaque moitié est partagée en bandes de largeurs de barre [`FREQ_WIDTHS`] cellules ; phase
//!   inversée à chaque état.
//! - `temporal_step` : toute la zone alterne bas/haut à chaque état : temps de réponse de
//!   l'écran et mélange dû à la pose, ligne par ligne, confrontés à la règle temporelle.
//!
//! « bas » et « haut » sont les bornes `level_range` de la condition.

use rayon::prelude::*;

use crate::campaign::Condition;
use crate::error::{LabError, LabResult};
use crate::layout::CellGrid;
use crate::levels::LevelSet;
use crate::modulation::{channel_rgb, CellPlane};

/// Largeurs de barre (cellules) des bandes de `spatial_freq`.
pub const FREQ_WIDTHS: [u32; 8] = [1, 2, 3, 4, 6, 8, 12, 16];
/// Paliers par défaut des aplats.
pub const FLAT_DEFAULT_LEVELS: u32 = 17;

/// Type d'étalonnage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalibKind {
    /// Aplats.
    Flat,
    /// Damier.
    Checker,
    /// Mire de fréquences spatiales.
    SpatialFreq,
    /// Échelons temporels.
    TemporalStep,
}

impl CalibKind {
    /// Type d'après le nom de modulation.
    pub fn parse(name: &str) -> Option<CalibKind> {
        match name {
            "flat" => Some(CalibKind::Flat),
            "checker" => Some(CalibKind::Checker),
            "spatial_freq" => Some(CalibKind::SpatialFreq),
            "temporal_step" => Some(CalibKind::TemporalStep),
            _ => None,
        }
    }
}

/// Vérifie une condition d'étalonnage.
pub fn check(cond: &Condition) -> LabResult<()> {
    let kind = CalibKind::parse(&cond.modulation)
        .ok_or_else(|| LabError::Modulation(format!("{} : étalonnage inconnu", cond.label)))?;
    if kind == CalibKind::Flat {
        let l = cond.levels.unwrap_or(FLAT_DEFAULT_LEVELS);
        if !(2..=256).contains(&l) {
            return Err(LabError::Modulation(format!(
                "{} : aplats 2..=256 paliers",
                cond.label
            )));
        }
    } else if cond.levels.is_some_and(|l| l != 2) {
        return Err(LabError::Modulation(format!(
            "{} : {} n'utilise que 2 niveaux (level_range)",
            cond.label, cond.modulation
        )));
    }
    if !matches!(cond.coding, crate::campaign::Coding::Uncoded) {
        return Err(LabError::Modulation(format!(
            "{} : une condition d'étalonnage ne peut pas être codée",
            cond.label
        )));
    }
    Ok(())
}

/// Jeu de niveaux d'une condition d'étalonnage.
pub fn level_set(cond: &Condition) -> LevelSet {
    let n = if CalibKind::parse(&cond.modulation) == Some(CalibKind::Flat) {
        cond.levels.unwrap_or(FLAT_DEFAULT_LEVELS)
    } else {
        2
    };
    LevelSet::new(
        n as usize,
        cond.level_range[0],
        cond.level_range[1],
        cond.level_space,
    )
}

/// Bande de la mire de fréquences contenant la cellule : (orientation 0 = barres verticales,
/// 1 = horizontales ; indice de largeur ; coordonnée locale le long de la modulation).
pub fn freq_band(grid: &CellGrid, cx: u32, cy: u32) -> (u8, usize, u32) {
    let half = grid.rows / 2;
    let orient = u8::from(cy >= half);
    let nb = FREQ_WIDTHS.len() as u32;
    let bw = (grid.cols / nb).max(1);
    let band = ((cx / bw).min(nb - 1)) as usize;
    let local = if orient == 0 {
        cx - band as u32 * bw
    } else {
        cy - u32::from(orient) * half
    };
    (orient, band, local)
}

/// Niveau (indice dans [`level_set`]) de la cellule `(cx, cy)` à l'état `state`.
pub fn truth_level(
    kind: CalibKind,
    levels: usize,
    grid: &CellGrid,
    state: u32,
    cx: u32,
    cy: u32,
) -> u16 {
    match kind {
        CalibKind::Flat => (state as usize % levels.max(1)) as u16,
        CalibKind::Checker => ((cx + cy + state) % 2) as u16,
        CalibKind::SpatialFreq => {
            let (_, band, local) = freq_band(grid, cx, cy);
            ((local / FREQ_WIDTHS[band] + state) % 2) as u16
        }
        CalibKind::TemporalStep => (state % 2) as u16,
    }
}

/// Vrai si la cellule est au centre d'une barre de la mire (mesure du contraste sans les bords).
pub fn freq_bar_center(grid: &CellGrid, cx: u32, cy: u32) -> bool {
    let (_, band, local) = freq_band(grid, cx, cy);
    let w = FREQ_WIDTHS[band];
    let pos = local % w;
    // Barre impaire : cellule centrale ; paire : les deux cellules centrales.
    if w % 2 == 1 {
        pos == w / 2
    } else {
        pos == w / 2 || pos + 1 == w / 2
    }
}

/// Rend une condition d'étalonnage en codes par cellule.
pub fn render_cells(
    cond: &Condition,
    grid: &CellGrid,
    state: u32,
    levels: &LevelSet,
    out: &mut CellPlane,
) {
    let Some(kind) = CalibKind::parse(&cond.modulation) else {
        return;
    };
    let n = levels.len();
    let cols = grid.cols as usize;
    let rgb: Vec<[u8; 3]> = levels
        .codes
        .iter()
        .map(|&c| channel_rgb(cond.channels, [c; 3]))
        .collect();
    out.rgb
        .par_chunks_mut(cols)
        .enumerate()
        .for_each(|(cy, row)| {
            let cy = cy as u32;
            match kind {
                CalibKind::Flat | CalibKind::TemporalStep => {
                    let l = truth_level(kind, n, grid, state, 0, cy) as usize;
                    row.fill(rgb[l.min(n - 1)]);
                }
                _ => {
                    for (cx, px) in row.iter_mut().enumerate() {
                        let l = truth_level(kind, n, grid, state, cx as u32, cy) as usize;
                        *px = rgb[l.min(n - 1)];
                    }
                }
            }
        });
}
