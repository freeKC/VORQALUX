//! Témoin multirésolution NON ondelette : binaire dense à cellules de tailles mixtes
//! (`binary_mix`, `research/lab/docs/MODULATIONS.md` §1.5 et §6.1).
//!
//! # Question
//!
//! Une émission Haar P1 sert-elle plusieurs résolutions de réception mieux qu'un simple
//! multiplexage spatial de cellules binaires de tailles différentes ? Ce témoin EST ce
//! multiplexage : chaque granule de la zone de données porte des cellules binaires d'une seule
//! taille (sa classe), les tailles sont entrelacées sur toute la zone, et un récepteur peu résolu
//! lit les classes grossières pendant qu'un récepteur résolu lit tout. Il partage avec les autres
//! modulations le front-end, les pilotes, l'égalisation, le mode codé (une plage codée par classe)
//! et les métriques (une classe de symboles par taille de cellule, `stages.csv`).
//!
//! # Paramètres (`params` de la condition, obligatoires)
//!
//! `{"cells": [2, 4, 8], "shares": [0.3, 0.3, 0.4]}` : côté des cellules de chaque classe, en
//! cellules de grille (`cell_px` pixels écran), strictement croissant, chacun divisant le plus
//! grand ; part de la surface de données (granules non pilotes) de chaque classe, ≥ 0,001, de
//! somme 1 à 10⁻⁶ près. Le granule de la grille (donc la taille des pilotes) est la plus grande
//! cellule `G` (≤ 16 cellules de grille). Deux à cinq classes. Binaire seulement (`levels` = 2,
//! luma).
//!
//! # Affectation des granules aux classes
//!
//! Granule `(gx, gy)` : clé `κ = frac(gx·α1 + gy·α2)` de la suite R2 de Roberts (`α1 = 1/ρ`,
//! `α2 = 1/ρ²`, ρ = 1,324 717 95… nombre plastique), calculée en entiers 32 bits (déterministe) ;
//! la classe est l'intervalle des parts cumulées (dans l'ordre de `cells`) qui contient κ. Les
//! tailles forment des bandes obliques finement entrelacées, sans période alignée sur les rangées
//! ni sur les colonnes : chaque taille couvre toute la zone et voit les mêmes conditions de champ
//! (vignettage, netteté, obturateur déroulant). Les parts réalisées s'écartent des parts demandées
//! de moins de 0,5 % de la zone sur l'écran A (test `shares_are_respected_and_spread`).
//!
//! # Symboles (1 bit chacun), ordre « classe majeure »
//!
//! Classes rangées de la PLUS GRANDE cellule à la plus petite (comme B, E1, E2… de Haar) ; dans
//! une classe, granules en ordre ligne-major, puis cellules du granule en ordre ligne-major. En
//! mode codé, chaque classe est une plage codée séparément ([`crate::coded`]) : aucun bloc ne
//! mélange deux tailles, et un récepteur qui ne lit que les classes grossières décode leurs blocs.
//!
//! # Démodulation
//!
//! Valeur d'une cellule de côté `c` : moyenne des valeurs caméra de ses cellules de grille
//! centrales (la cellule centrale si `c` est impair, les 2 × 2 centrales si `c` est pair),
//! toutes observées : sinon symbole non observé (effacement en mode codé) ; décision au centroïde
//! le plus proche des pilotes égalisés au centre de la cellule (comme `binary`) ; sortie souple
//! `indice continu − ½` (signe = décision, ±½ nominal : `gain` = transfert de contraste à
//! l'échelle de la classe, relatif aux pilotes). Les décodeurs `binary_mix_sK` ne décodent que
//! les `K + 1` classes les plus grossières (récepteur peu résolu, ou rejeu « classes grossières
//! seulement »), avec des décisions identiques à celles du décodeur complet.

use std::ops::Range;
use std::sync::Arc;

use rayon::prelude::*;
use serde::Deserialize;

use crate::campaign::{Channels, Condition};
use crate::equalize::Equalizer;
use crate::error::{LabError, LabResult};
use crate::layout::CellGrid;
use crate::modulation::{
    CellObs, CellPlane, DataModulation, Decision, ModContext, ModulationRegistry, SymbolClass,
    SymbolLayout,
};

/// Plus grand granule (côté de la plus grande cellule, en cellules de grille).
pub const MAX_GRANULE: u32 = 16;
/// Nombre maximal de classes (tailles de cellule).
pub const MAX_CLASSES: usize = 5;
/// Part de surface minimale d'une classe.
pub const MIN_SHARE: f64 = 0.001;
/// `round(2^32 / ρ)`, ρ = nombre plastique (suite R2 de Roberts).
const R2_A1: u32 = 0xC13F_A9A9;
/// `round(2^32 / ρ²)`.
const R2_A2: u32 = 0x91E1_0DA6;

/// Paramètres d'une condition `binary_mix`.
#[derive(Clone, Debug, PartialEq)]
pub struct MixParams {
    /// Côté de cellule de chaque classe, en cellules de grille, strictement croissant.
    pub cells: Vec<u32>,
    /// Part de surface de chaque classe (même ordre que `cells`).
    pub shares: Vec<f64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawParams {
    cells: Vec<u32>,
    shares: Vec<f64>,
}

impl MixParams {
    /// Lit et valide les paramètres d'une condition.
    pub fn from_condition(cond: &Condition) -> LabResult<MixParams> {
        let err = |m: String| LabError::Modulation(format!("{} : {m}", cond.label));
        if cond.params.is_null() {
            return Err(err(
                "binary_mix exige params {\"cells\": [...], \"shares\": [...]}".into(),
            ));
        }
        let raw: RawParams = serde_json::from_value(cond.params.clone())
            .map_err(|e| err(format!("params binary_mix : {e}")))?;
        let p = MixParams {
            cells: raw.cells,
            shares: raw.shares,
        };
        p.validate().map_err(err)?;
        Ok(p)
    }

    /// Cohérence des paramètres (indépendante de l'écran).
    pub fn validate(&self) -> Result<(), String> {
        let k = self.cells.len();
        if !(2..=MAX_CLASSES).contains(&k) {
            return Err(format!(
                "{k} taille(s) de cellule : un témoin à cellules mixtes en exige 2 à {MAX_CLASSES}"
            ));
        }
        if self.shares.len() != k {
            return Err(format!("{} parts pour {k} tailles", self.shares.len()));
        }
        if self.cells[0] == 0 || !self.cells.windows(2).all(|w| w[0] < w[1]) {
            return Err(format!(
                "cells {:?} : exigé ≥ 1 et strictement croissant",
                self.cells
            ));
        }
        let g = self.granule();
        if g > MAX_GRANULE {
            return Err(format!(
                "plus grande cellule {g} > {MAX_GRANULE} cellules de grille"
            ));
        }
        if let Some(c) = self.cells.iter().find(|&&c| g % c != 0) {
            return Err(format!(
                "la cellule {c} ne divise pas la plus grande ({g}) : granule non pavé"
            ));
        }
        if self
            .shares
            .iter()
            .any(|s| !(s.is_finite() && *s >= MIN_SHARE))
        {
            return Err(format!(
                "parts {:?} : chacune doit valoir au moins {MIN_SHARE}",
                self.shares
            ));
        }
        let sum: f64 = self.shares.iter().sum();
        if (sum - 1.0).abs() > 1e-6 {
            return Err(format!("parts {:?} de somme {sum} ≠ 1", self.shares));
        }
        Ok(())
    }

    /// Côté du granule (plus grande cellule), en cellules de grille.
    pub fn granule(&self) -> u32 {
        self.cells.last().copied().unwrap_or(1)
    }

    /// Bornes de clé (32 bits) de fin de chaque classe, ordre de `cells` ; la dernière vaut 2^32.
    fn thresholds(&self) -> Vec<u64> {
        let n = self.shares.len();
        let mut acc = 0f64;
        self.shares
            .iter()
            .enumerate()
            .map(|(i, s)| {
                acc += s;
                if i + 1 == n {
                    1u64 << 32
                } else {
                    (acc * 4_294_967_296.0).round().clamp(0.0, 4_294_967_296.0) as u64
                }
            })
            .collect()
    }
}

/// Clé R2 (32 bits) du granule `(gx, gy)`.
#[inline]
pub fn r2_key(gx: u32, gy: u32) -> u32 {
    gx.wrapping_mul(R2_A1).wrapping_add(gy.wrapping_mul(R2_A2))
}

/// Affectation des granules d'une grille aux classes.
#[derive(Clone, Debug)]
pub struct MixMap {
    /// Côté du granule (cellules de grille).
    pub g: u32,
    /// Granules par rangée.
    pub gcols: u32,
    /// Rangées de granules.
    pub grows: u32,
    /// Classe (ordre des symboles : 0 = plus grande cellule) de chaque granule
    /// (`gy·gcols + gx`), `u8::MAX` pour un pilote.
    pub class_of: Vec<u8>,
    /// Rang du granule parmi ceux de sa classe (ligne-major).
    pub rank: Vec<u32>,
    /// Granules `(gx, gy)` de chaque classe, dans l'ordre des rangs.
    pub members: Vec<Vec<(u32, u32)>>,
    /// Côté de cellule de chaque classe (cellules de grille), ordre des symboles.
    pub size: Vec<u32>,
    /// Premier symbole de chaque classe ; le dernier élément est le nombre total de symboles.
    pub offsets: Vec<usize>,
}

impl MixMap {
    /// Calcule l'affectation pour une grille dont le granule est la plus grande cellule.
    pub fn new(grid: &CellGrid, p: &MixParams) -> MixMap {
        let g = grid.granule.max(1);
        let (gcols, grows) = (grid.cols / g, grid.rows / g);
        let k = p.cells.len();
        let thr = p.thresholds();
        let n = (gcols * grows) as usize;
        let mut class_of = vec![u8::MAX; n];
        let mut rank = vec![0u32; n];
        let mut members: Vec<Vec<(u32, u32)>> = vec![Vec::new(); k];
        for gy in 0..grows {
            for gx in 0..gcols {
                if grid.pilot_at(gx * g, gy * g).is_some() {
                    continue;
                }
                let key = u64::from(r2_key(gx, gy));
                let pc = thr.iter().position(|&t| key < t).unwrap_or(k - 1);
                let ci = k - 1 - pc;
                let idx = (gy * gcols + gx) as usize;
                class_of[idx] = ci as u8;
                rank[idx] = members[ci].len() as u32;
                members[ci].push((gx, gy));
            }
        }
        let size: Vec<u32> = (0..k).map(|ci| p.cells[k - 1 - ci]).collect();
        let mut offsets = vec![0usize; k + 1];
        for ci in 0..k {
            let q = (g / size[ci].max(1)) as usize;
            offsets[ci + 1] = offsets[ci] + members[ci].len() * q * q;
        }
        MixMap {
            g,
            gcols,
            grows,
            class_of,
            rank,
            members,
            size,
            offsets,
        }
    }

    /// Nombre de classes.
    pub fn classes(&self) -> usize {
        self.size.len()
    }

    /// Cellules de la classe `ci` par granule.
    pub fn per_granule(&self, ci: usize) -> usize {
        let q = (self.g / self.size[ci].max(1)) as usize;
        q * q
    }

    /// Nombre total de symboles par état.
    pub fn total(&self) -> usize {
        self.offsets.last().copied().unwrap_or(0)
    }
}

/// Fenêtre centrale `[lo, hi)` (cellules de grille) d'une cellule de côté `c`.
#[inline]
pub fn central_window(c: u32) -> (u32, u32) {
    if c % 2 == 0 {
        (c / 2 - 1, c / 2 + 1)
    } else {
        (c / 2, c.div_ceil(2))
    }
}

/// Binaire à cellules mixtes (`binary_mix`) ; avec `max_class`, décodeur limité aux classes
/// `0..=K` (les plus grossières) ; avec `data_driven`, seuils adaptés aux données par classe.
#[derive(Clone, Debug)]
pub struct MixedBinary {
    name: String,
    max_class: Option<usize>,
    data_driven: bool,
}

impl MixedBinary {
    /// `binary_mix` (modulation et décodeur complet).
    pub fn full() -> MixedBinary {
        MixedBinary {
            name: "binary_mix".into(),
            max_class: None,
            data_driven: false,
        }
    }

    /// Décodeur `binary_mix_sK` : seules les `K + 1` classes les plus grossières sont décodées.
    pub fn up_to(k: usize) -> MixedBinary {
        MixedBinary {
            name: format!("binary_mix_s{k}"),
            max_class: Some(k),
            data_driven: false,
        }
    }

    /// Décodeur `binary_mix_dd` (rejeu seulement, MODULATIONS.md §6.1 « Seuil ») : mêmes valeurs
    /// que `binary_mix`, puis seuil de chaque classe réajusté sur les valeurs souples de l'état
    /// (k-moyennes 1D à deux classes, [`crate::modulation::lloyd_thresholds`]) : pendant, pour le
    /// témoin, de `binary_dd` et du seuil de B de Haar. Il chiffre ce que coûte au témoin de
    /// décider ses petites cellules aux centroïdes de pilotes de 8 px.
    pub fn data_driven() -> MixedBinary {
        MixedBinary {
            name: "binary_mix_dd".into(),
            max_class: None,
            data_driven: true,
        }
    }

    fn params(&self, cond: &Condition) -> Option<MixParams> {
        MixParams::from_condition(cond).ok()
    }

    fn map(&self, ctx: &ModContext<'_>) -> Option<MixMap> {
        self.params(ctx.cond).map(|p| MixMap::new(&ctx.grid, &p))
    }
}

/// Enregistre `binary_mix`, `binary_mix_dd` et `binary_mix_s0` … `binary_mix_s3`.
pub fn register_all(reg: &mut ModulationRegistry) {
    reg.register(Arc::new(MixedBinary::full()));
    reg.register(Arc::new(MixedBinary::data_driven()));
    for k in 0..MAX_CLASSES - 1 {
        reg.register(Arc::new(MixedBinary::up_to(k)));
    }
}

impl DataModulation for MixedBinary {
    fn name(&self) -> &str {
        &self.name
    }

    fn check(&self, cond: &Condition) -> LabResult<()> {
        MixParams::from_condition(cond)?;
        if cond.level_count() != 2 {
            return Err(LabError::Modulation(format!(
                "{} : binary_mix est binaire (2 niveaux), {} demandés",
                cond.label,
                cond.level_count()
            )));
        }
        if cond.channels != Channels::Luma {
            return Err(LabError::Modulation(format!(
                "{} : binary_mix n'est défini qu'en luma",
                cond.label
            )));
        }
        if !cond.level_set().is_strictly_increasing() {
            return Err(LabError::Modulation(format!(
                "{} : niveaux confondus après quantification 8 bits",
                cond.label
            )));
        }
        Ok(())
    }

    fn granule(&self, cond: &Condition) -> u32 {
        self.params(cond).map_or(1, |p| p.granule())
    }

    fn symbol_layout(&self, ctx: &ModContext<'_>) -> SymbolLayout {
        SymbolLayout {
            count: self.map(ctx).map_or(0, |m| m.total()),
            bits: 1,
        }
    }

    fn render(&self, ctx: &ModContext<'_>, symbols: &[u16], out: &mut CellPlane) {
        let Some(map) = self.map(ctx) else {
            return;
        };
        let codes = &ctx.levels.codes;
        let lut = [[codes[0]; 3], [codes[codes.len() - 1]; 3]];
        let g = map.g as usize;
        let cols = ctx.grid.cols as usize;
        let gcols = map.gcols as usize;
        out.rgb
            .par_chunks_mut(cols * g)
            .enumerate()
            .for_each(|(gy, band)| {
                for gx in 0..gcols {
                    let idx = gy * gcols + gx;
                    let ci = map.class_of[idx];
                    if ci == u8::MAX {
                        continue;
                    }
                    let ci = usize::from(ci);
                    let c = map.size[ci] as usize;
                    let q = g / c;
                    let base = map.offsets[ci] + map.rank[idx] as usize * q * q;
                    for j in 0..g {
                        let row = &mut band[j * cols + gx * g..j * cols + (gx + 1) * g];
                        let line = base + (j / c) * q;
                        for (i, px) in row.iter_mut().enumerate() {
                            let s = symbols.get(line + i / c).copied().unwrap_or(0) & 1;
                            *px = lut[usize::from(s)];
                        }
                    }
                }
            });
    }

    fn symbol_cells(&self, ctx: &ModContext<'_>) -> Vec<u32> {
        let Some(map) = self.map(ctx) else {
            return Vec::new();
        };
        let cols = ctx.grid.cols;
        let g = map.g;
        let mut v = Vec::with_capacity(map.total());
        for ci in 0..map.classes() {
            let c = map.size[ci];
            let q = g / c;
            for &(gx, gy) in &map.members[ci] {
                for ly in 0..q {
                    for lx in 0..q {
                        let (x, y) = (gx * g + lx * c + c / 2, gy * g + ly * c + c / 2);
                        v.push(y * cols + x);
                    }
                }
            }
        }
        v
    }

    fn soft_range(&self, _ctx: &ModContext<'_>) -> (f32, f32) {
        (-1.0, 1.0)
    }

    fn symbol_classes(&self, ctx: &ModContext<'_>) -> Vec<SymbolClass> {
        let Some(map) = self.map(ctx) else {
            return Vec::new();
        };
        (0..map.classes())
            .map(|ci| SymbolClass {
                name: format!("{}px", map.size[ci] * ctx.cond.cell_px),
                start: map.offsets[ci],
                end: map.offsets[ci + 1],
                soft_range: (-1.0, 1.0),
                nominal_amplitude: Some(0.5),
                feature_cells: map.size[ci],
            })
            .collect()
    }

    fn coding_segments(&self, ctx: &ModContext<'_>) -> Vec<Range<usize>> {
        match self.map(ctx) {
            Some(map) => map.offsets.windows(2).map(|w| w[0]..w[1]).collect(),
            None => Vec::new(),
        }
    }

    fn demodulate(
        &self,
        ctx: &ModContext<'_>,
        obs: &CellObs<'_>,
        eq: &Equalizer,
        out: &mut Vec<Decision>,
    ) {
        out.clear();
        let Some(map) = self.map(ctx) else {
            return;
        };
        out.resize(map.total(), Decision::default());
        let cols = ctx.grid.cols as usize;
        let g = map.g;
        let k = map.classes();
        let keep = self.max_class.map_or(k, |m| (m + 1).min(k));
        let mut rest: &mut [Decision] = out.as_mut_slice();
        for ci in 0..k {
            let (cls, tail) = rest.split_at_mut(map.offsets[ci + 1] - map.offsets[ci]);
            rest = tail;
            if ci >= keep {
                continue;
            }
            let c = map.size[ci];
            let q = g / c;
            let (lo, hi) = central_window(c);
            let nwin = ((hi - lo) * (hi - lo)) as f32;
            cls.par_chunks_mut(map.per_granule(ci))
                .zip(map.members[ci].par_iter())
                .for_each(|(dst, &(gx, gy))| {
                    for (local, d) in dst.iter_mut().enumerate() {
                        let (lx, ly) = (local as u32 % q, local as u32 / q);
                        let (x0, y0) = (gx * g + lx * c, gy * g + ly * c);
                        let mut sum = 0f32;
                        let mut ok = true;
                        'win: for y in y0 + lo..y0 + hi {
                            for x in x0 + lo..x0 + hi {
                                let cell = y as usize * cols + x as usize;
                                if !obs.valid.get(cell).copied().unwrap_or(false) {
                                    ok = false;
                                    break 'win;
                                }
                                sum += obs.values[cell * obs.nch];
                            }
                        }
                        if !ok {
                            continue;
                        }
                        let (level, soft) = eq.decide(0, x0 + c / 2, y0 + c / 2, sum / nwin);
                        *d = Decision {
                            symbol: level.min(1),
                            soft: soft - 0.5,
                            valid: true,
                        };
                    }
                });
            if self.data_driven {
                // Seuil de Lloyd-Max de la classe (valeurs souples remises sur l'indice continu).
                let v: Vec<f32> = cls
                    .iter()
                    .filter(|d| d.valid)
                    .map(|d| d.soft + 0.5)
                    .collect();
                let thr = crate::modulation::lloyd_thresholds(&v, 2)[0];
                for d in cls.iter_mut().filter(|d| d.valid) {
                    d.symbol = u16::from(d.soft + 0.5 >= thr);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::Campaign;
    use crate::equalize::{EqMode, PilotObs};
    use crate::layout::LabLayout;
    use crate::render::FrameRenderer;

    fn cond(params: &str, extra: &str) -> Condition {
        let text = format!(
            r#"{{"label":"m","modulation":"binary_mix","cell_px":1,"hold":1,"duration_s":0.02,
                "params":{params}{extra}}}"#
        );
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn parameters_are_validated() {
        let m = MixedBinary::full();
        for good in [
            r#"{"cells":[1,2,4],"shares":[0.3,0.3,0.4]}"#,
            r#"{"cells":[2,4,8],"shares":[0.0476,0.1905,0.7619]}"#,
            r#"{"cells":[1,3],"shares":[0.5,0.5]}"#,
            r#"{"cells":[1,2,4,8,16],"shares":[0.2,0.2,0.2,0.2,0.2]}"#,
        ] {
            let c = cond(good, "");
            assert!(m.check(&c).is_ok(), "{good} refusé : {:?}", m.check(&c));
        }
        for bad in [
            "null",
            r#"{"cells":[4],"shares":[1.0]}"#,
            r#"{"cells":[1,2],"shares":[0.5]}"#,
            r#"{"cells":[2,1],"shares":[0.5,0.5]}"#,
            r#"{"cells":[0,2],"shares":[0.5,0.5]}"#,
            r#"{"cells":[2,3],"shares":[0.5,0.5]}"#,
            r#"{"cells":[1,32],"shares":[0.5,0.5]}"#,
            r#"{"cells":[1,2],"shares":[0.6,0.6]}"#,
            r#"{"cells":[1,2],"shares":[1.0,0.0]}"#,
            r#"{"cells":[1,2],"shares":[-0.5,1.5]}"#,
            r#"{"cells":[1,2,4,8,16,32],"shares":[0.1,0.1,0.2,0.2,0.2,0.2]}"#,
            r#"{"cells":[1,2],"shares":[0.5,0.5],"bogus":1}"#,
            r#"{"cells":[1,2]}"#,
        ] {
            assert!(m.check(&cond(bad, "")).is_err(), "{bad} accepté");
        }
        let ok = r#"{"cells":[1,2],"shares":[0.5,0.5]}"#;
        assert!(m.check(&cond(ok, r#","levels":4"#)).is_err());
        assert!(m.check(&cond(ok, r#","channels":"rgb""#)).is_err());
        assert!(m.check(&cond(ok, r#","level_range":[128,128]"#)).is_err());
        assert_eq!(m.granule(&cond(ok, "")), 2);
    }

    #[test]
    fn shares_are_respected_and_spread() {
        // Écran A (zone 2 800 × 1 600), cellule de grille 1 px, granule 8 px, pas de pilotes 8.
        let zone = LabLayout::new(3200, 2000).unwrap().data;
        let grid = CellGrid::new(zone, 1, 8, 8).unwrap();
        for shares in [
            vec![0.2308, 0.2308, 0.2308, 0.3076],
            vec![0.0118, 0.0471, 0.1882, 0.7529],
        ] {
            let p = MixParams {
                cells: vec![1, 2, 4, 8],
                shares: shares.clone(),
            };
            let map = MixMap::new(&grid, &p);
            let data: usize = map.members.iter().map(Vec::len).sum();
            assert_eq!(
                data,
                (map.gcols * map.grows) as usize - grid.pilot_count(),
                "chaque granule non pilote a une classe"
            );
            assert_eq!(map.total(), {
                let mut t = 0;
                for ci in 0..4 {
                    t += map.members[ci].len() * map.per_granule(ci);
                }
                t
            });
            // Parts réalisées (classe ci ↔ cells[3 − ci]) à 0,5 % près de la zone.
            for ci in 0..4 {
                let got = map.members[ci].len() as f64 / data as f64;
                let want = shares[3 - ci];
                assert!((got - want).abs() < 0.005, "{shares:?} : {got} pour {want}");
            }
            // Répartition : chaque quart de la zone (gauche / droite × haut / bas) et chaque
            // dixième des rangées contient chaque taille dans sa part, à 2 % près de la zone.
            let mut regions: Vec<Vec<(u32, u32)>> = Vec::new();
            for (x0, x1, y0, y1) in [
                (0, map.gcols / 2, 0, map.grows / 2),
                (map.gcols / 2, map.gcols, 0, map.grows / 2),
                (0, map.gcols / 2, map.grows / 2, map.grows),
                (map.gcols / 2, map.gcols, map.grows / 2, map.grows),
            ] {
                regions.push(vec![(x0, x1), (y0, y1)]);
            }
            for b in 0..10 {
                regions.push(vec![
                    (0, map.gcols),
                    (b * map.grows / 10, (b + 1) * map.grows / 10),
                ]);
            }
            for r in &regions {
                let (xr, yr) = (r[0], r[1]);
                let mut counts = [0usize; 4];
                for gy in yr.0..yr.1 {
                    for gx in xr.0..xr.1 {
                        let ci = map.class_of[(gy * map.gcols + gx) as usize];
                        if ci != u8::MAX {
                            counts[usize::from(ci)] += 1;
                        }
                    }
                }
                let n: usize = counts.iter().sum();
                for ci in 0..4 {
                    let got = counts[ci] as f64 / n as f64;
                    assert!(
                        (got - shares[3 - ci]).abs() < 0.02,
                        "{shares:?} région {r:?} classe {ci} : {got}"
                    );
                }
            }
        }
    }

    fn render_ctx(params: &str, cell_px: u32, pilot_spacing: u32, coded: bool) -> Campaign {
        let coding = if coded {
            r#","coding":{"mode":"coded","rs_n":255,"rs_k":191}"#
        } else {
            ""
        };
        Campaign::from_json(&format!(
            r#"{{"format":"vqlab-campaign-1","name":"m","seed":17,"conditions":[
              {{"label":"m","modulation":"binary_mix","cell_px":{cell_px},"pilot_spacing":{pilot_spacing},
                "hold":1,"duration_s":0.05,"params":{params}{coding}}}]}}"#
        ))
        .unwrap()
    }

    /// Rend un état, observe chaque cellule sans canal (valeur caméra = code émis), ajuste
    /// l'égaliseur sur les pilotes exacts et démodule : 0 erreur dans chaque classe, signe de la
    /// sortie souple = décision, |souple| = ½ ; décodeurs limités : mêmes décisions sur les
    /// classes gardées, rien au-delà.
    #[test]
    fn noiseless_roundtrip_every_class() {
        for (params, cell_px, ps) in [
            (r#"{"cells":[1,2,4],"shares":[0.3,0.3,0.4]}"#, 1, 8),
            (r#"{"cells":[2,4,8],"shares":[0.3,0.3,0.4]}"#, 1, 8),
            (
                r#"{"cells":[1,2,4,8],"shares":[0.25,0.25,0.25,0.25]}"#,
                1,
                4,
            ),
            (r#"{"cells":[1,3],"shares":[0.6,0.4]}"#, 2, 6),
            (
                r#"{"cells":[1,2,4,8,16],"shares":[0.2,0.2,0.2,0.2,0.2]}"#,
                1,
                3,
            ),
        ] {
            let camp = render_ctx(params, cell_px, ps, false);
            let mut reg = ModulationRegistry::empty();
            register_all(&mut reg);
            let r = FrameRenderer::new(&camp, &reg, 960, 600, 60.0).unwrap();
            let ctx = r.mod_context(0);
            let m = MixedBinary::full();
            let truth = r.symbols(0, 1);
            assert_eq!(truth.len(), m.symbol_layout(&ctx).count);
            let plane = r.cell_plane(0, 1);
            let values: Vec<f32> = plane.rgb.iter().map(|c| f32::from(c[0])).collect();
            let valid = vec![true; values.len()];
            let grid = ctx.grid;
            let mut pilots = Vec::new();
            for idx in 0..grid.pilot_count() as u32 {
                let (ox, oy) = grid.pilot_origin(idx);
                let l = r.pilot_level(0, 1, idx, 0);
                pilots.push(PilotObs {
                    cx: ox,
                    cy: oy,
                    ch: 0,
                    level: l,
                    value: f32::from(ctx.levels.codes[usize::from(l)]),
                });
            }
            let eq = Equalizer::fit(&grid, 1, 2, &pilots, None, EqMode::Local);
            let obs = CellObs {
                values: &values,
                nch: 1,
                valid: &valid,
            };
            let mut dec = Vec::new();
            m.demodulate(&ctx, &obs, &eq, &mut dec);
            assert_eq!(dec.len(), truth.len());
            let classes = m.symbol_classes(&ctx);
            assert_eq!(classes.first().unwrap().start, 0);
            assert_eq!(classes.last().unwrap().end, truth.len());
            assert!(classes.windows(2).all(|w| w[0].end == w[1].start));
            assert!(classes
                .windows(2)
                .all(|w| w[0].feature_cells > w[1].feature_cells));
            let segs = m.coding_segments(&ctx);
            assert_eq!(segs.len(), classes.len());
            for (s, c) in segs.iter().zip(&classes) {
                assert_eq!((s.start, s.end), (c.start, c.end));
                assert!(c.end > c.start, "{params} : classe {} vide", c.name);
                for i in c.start..c.end {
                    let d = dec[i];
                    assert!(d.valid);
                    assert_eq!(d.symbol, truth[i], "{params} {} symbole {i}", c.name);
                    assert_eq!(d.soft > 0.0, d.symbol == 1);
                    assert!((d.soft.abs() - 0.5).abs() < 0.01, "{}", d.soft);
                }
            }
            // Cartes d'erreur : une cellule par symbole, jamais un pilote.
            let cells = m.symbol_cells(&ctx);
            assert_eq!(cells.len(), truth.len());
            assert!(cells
                .iter()
                .all(|&c| grid.pilot_at(c % grid.cols, c / grid.cols).is_none()));
            // Décodeur limité à la classe la plus grossière, puis aux deux plus grossières.
            for (k, class) in classes.iter().enumerate().take(2) {
                let mut dk = Vec::new();
                MixedBinary::up_to(k).demodulate(&ctx, &obs, &eq, &mut dk);
                let cut = class.end;
                assert!(dk[..cut].iter().zip(&dec[..cut]).all(|(a, b)| a == b));
                assert!(dk[cut..].iter().all(|d| !d.valid));
            }
            // Seuils adaptés aux données : sans canal, mêmes décisions que le décodeur nominal.
            let mut dd = Vec::new();
            MixedBinary::data_driven().demodulate(&ctx, &obs, &eq, &mut dd);
            assert_eq!(dd, dec, "{params} : binary_mix_dd");
        }
    }

    #[test]
    fn data_driven_thresholds_follow_a_biased_class() {
        // Données dont les « noirs » sont relevés (105 à 135 au lieu de 0, comme une petite
        // cellule floue lue à travers une réponse gamma) et les blancs à 245, avec des pilotes
        // exacts (0 et 255) : le seuil aux centroïdes des pilotes (127,5) classe une partie des
        // noirs en blanc, le seuil de Lloyd-Max de la classe passe entre les deux nuages.
        let camp = render_ctx(r#"{"cells":[1,2],"shares":[0.5,0.5]}"#, 2, 8, false);
        let r = FrameRenderer::new(&camp, &ModulationRegistry::default(), 960, 600, 60.0).unwrap();
        let ctx = r.mod_context(0);
        let truth = r.symbols(0, 0);
        let plane = r.cell_plane(0, 0);
        let values: Vec<f32> = plane
            .rgb
            .iter()
            .enumerate()
            .map(|(i, c)| {
                if c[0] == 0 {
                    105.0 + 7.5 * ((i * 7) % 5) as f32
                } else {
                    245.0
                }
            })
            .collect();
        let valid = vec![true; values.len()];
        let grid = ctx.grid;
        let pilots: Vec<PilotObs> = (0..grid.pilot_count() as u32)
            .map(|idx| {
                let (ox, oy) = grid.pilot_origin(idx);
                let l = r.pilot_level(0, 0, idx, 0);
                PilotObs {
                    cx: ox,
                    cy: oy,
                    ch: 0,
                    level: l,
                    value: f32::from(ctx.levels.codes[usize::from(l)]),
                }
            })
            .collect();
        let eq = Equalizer::fit(&grid, 1, 2, &pilots, None, EqMode::Local);
        let obs = CellObs {
            values: &values,
            nch: 1,
            valid: &valid,
        };
        let errors = |m: MixedBinary| {
            let mut d = Vec::new();
            m.demodulate(&ctx, &obs, &eq, &mut d);
            d.iter().zip(&truth).filter(|(a, &t)| a.symbol != t).count()
        };
        assert!(errors(MixedBinary::full()) > truth.len() / 50);
        assert_eq!(errors(MixedBinary::data_driven()), 0);
    }

    #[test]
    fn rendered_cells_are_uniform_blocks_of_their_class() {
        let camp = render_ctx(r#"{"cells":[1,2,4],"shares":[0.3,0.3,0.4]}"#, 1, 8, false);
        let r = FrameRenderer::new(&camp, &ModulationRegistry::default(), 960, 600, 60.0).unwrap();
        let ctx = r.mod_context(0);
        let p = MixParams::from_condition(ctx.cond).unwrap();
        let map = MixMap::new(&ctx.grid, &p);
        let plane = r.cell_plane(0, 0);
        let cols = ctx.grid.cols;
        let truth = r.symbols(0, 0);
        for ci in 0..map.classes() {
            let c = map.size[ci];
            let q = map.g / c;
            for (rank, &(gx, gy)) in map.members[ci].iter().enumerate().take(50) {
                for ly in 0..q {
                    for lx in 0..q {
                        let s = truth
                            [map.offsets[ci] + rank * (q * q) as usize + (ly * q + lx) as usize];
                        let want = if s == 1 { 255 } else { 0 };
                        for y in 0..c {
                            for x in 0..c {
                                let (cx, cy) = (gx * map.g + lx * c + x, gy * map.g + ly * c + y);
                                assert_eq!(plane.rgb[(cy * cols + cx) as usize][0], want);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn empty_class_or_block_less_class_is_refused_on_small_screens() {
        // 960 × 600 à cellule 1 px, granule 16 : ≈ 1 600 granules ; une part de 0,001 donne au
        // plus quelques granules de 16 px, moins qu'un bloc RS(255,191) de 2 040 bits.
        let camp = render_ctx(r#"{"cells":[1,16],"shares":[0.999,0.001]}"#, 1, 8, true);
        let res = FrameRenderer::new(&camp, &ModulationRegistry::default(), 960, 600, 60.0);
        assert!(res.is_err());
    }
}
