//! Interface des modulations de données et modulations de référence (binaire dense, PAM-L).
//!
//! Une modulation de données ne voit que des **cellules** : le front-end commun (détection,
//! homographie, identification d'état, recalage fin, échantillonnage, égalisation par pilotes)
//! et les métriques sont les mêmes pour toutes. Une modulation déclare :
//! - un nombre de symboles de données par état et leur largeur en bits ([`SymbolLayout`]) ;
//! - le rendu de ces symboles en codes sRGB par cellule ([`DataModulation::render`]) ;
//! - la démodulation à partir des observations de cellules ([`DataModulation::demodulate`]),
//!   qui rend une décision dure et une valeur souple par symbole.
//!
//! Les symboles viennent soit du générateur (mode non codé : symbole `i` = symbole `i` du flux
//! `STREAM_DATA`), soit du codeur par blocs (mode codé, [`crate::coded`]) : la modulation n'a
//! pas à le savoir. Les modulations Haar P0 / P1 se branchent en implémentant ce trait et en
//! s'enregistrant dans un [`ModulationRegistry`].

use std::collections::BTreeMap;
use std::sync::Arc;

use rayon::prelude::*;
use serde::Serialize;

use crate::campaign::{Campaign, Channels, Condition};
use crate::equalize::Equalizer;
use crate::error::{LabError, LabResult};
use crate::layout::CellGrid;
use crate::levels::LevelSet;
use crate::prng::{gray, gray_inverse};

/// Symboles de données d'un état.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SymbolLayout {
    /// Nombre de symboles par état.
    pub count: usize,
    /// Bits par symbole (1..=16).
    pub bits: u32,
}

/// Contexte d'une condition pour une modulation.
#[derive(Clone, Copy, Debug)]
pub struct ModContext<'a> {
    /// Campagne.
    pub campaign: &'a Campaign,
    /// Indice de condition.
    pub cond_index: u16,
    /// Condition.
    pub cond: &'a Condition,
    /// Grille de cellules (granule et pilotes de la modulation).
    pub grid: CellGrid,
    /// Jeu de niveaux de la condition (aussi celui des pilotes).
    pub levels: &'a LevelSet,
}

impl ModContext<'_> {
    /// Nombre de valeurs observées par cellule (1 en luma ou canal seul, 3 en RVB).
    pub fn obs_channels(&self) -> usize {
        self.cond.channels.symbols_per_cell()
    }
}

/// Codes sRGB par cellule (`cols × rows`, ligne-major).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellPlane {
    /// Colonnes.
    pub cols: u32,
    /// Rangées.
    pub rows: u32,
    /// Codes R, V, B de chaque cellule.
    pub rgb: Vec<[u8; 3]>,
}

impl CellPlane {
    /// Plan rempli d'une couleur.
    pub fn new(cols: u32, rows: u32, fill: [u8; 3]) -> CellPlane {
        CellPlane {
            cols,
            rows,
            rgb: vec![fill; cols as usize * rows as usize],
        }
    }
}

/// Observations de cellules d'un groupe (un état vu dans une image).
#[derive(Clone, Copy, Debug)]
pub struct CellObs<'a> {
    /// Valeurs par cellule et par canal observé (`(cy·cols + cx)·nch + ch`), unités caméra.
    pub values: &'a [f32],
    /// Canaux observés par cellule.
    pub nch: usize,
    /// Cellule échantillonnée ET appartenant proprement à l'état du groupe.
    pub valid: &'a [bool],
}

/// Décision sur un symbole.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Decision {
    /// Symbole décidé (bits de données).
    pub symbol: u16,
    /// Valeur souple (domaine propre à la modulation, voir [`DataModulation::soft_range`]).
    pub soft: f32,
    /// Faux si le symbole n'a pas été observé (cellule rejetée).
    pub valid: bool,
}

/// Classe de symboles d'une modulation hiérarchique (étage d'une pyramide de Haar…) : les
/// symboles `[start, end)` ont même nature, et l'analyse en tire des métriques séparées
/// (`stages.csv`, MODULATIONS.md §4).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SymbolClass {
    /// Nom court (`B`, `E1`, `E2`…).
    pub name: String,
    /// Premier symbole de la classe.
    pub start: usize,
    /// Fin (exclue).
    pub end: usize,
    /// Plage de la valeur souple de cette classe (histogramme de l'information mutuelle).
    pub soft_range: (f32, f32),
    /// Amplitude nominale émise, dans l'unité de la valeur souple (si elle a un sens).
    pub nominal_amplitude: Option<f32>,
    /// Côté, en cellules, des blocs dont la classe compare les moyennes (échelle spatiale).
    pub feature_cells: u32,
}

/// Modulation de données branchable.
pub trait DataModulation: Send + Sync {
    /// Nom (valeur du champ `modulation` des conditions).
    fn name(&self) -> &str;

    /// Vérifie les paramètres de la condition.
    fn check(&self, cond: &Condition) -> LabResult<()>;

    /// Côté du granule en cellules (pilotes alignés sur les granules) ; 1 par défaut.
    fn granule(&self, _cond: &Condition) -> u32 {
        1
    }

    /// Symboles de données par état.
    fn symbol_layout(&self, ctx: &ModContext<'_>) -> SymbolLayout;

    /// Rend les symboles en codes sRGB par cellule. Les cellules pilotes sont ensuite
    /// réécrites par le front-end : la modulation peut les ignorer.
    fn render(&self, ctx: &ModContext<'_>, symbols: &[u16], out: &mut CellPlane);

    /// Cellule (indice ligne-major) portant chaque symbole, dans l'ordre des symboles (cartes
    /// spatiales d'erreurs).
    fn symbol_cells(&self, ctx: &ModContext<'_>) -> Vec<u32>;

    /// Niveau (indice dans le jeu de niveaux) représenté par un symbole, pour les matrices de
    /// confusion ; identité par défaut.
    fn level_of_symbol(&self, s: u16) -> u16 {
        s
    }

    /// Vrai si le symbole `i` est directement la valeur observée de sa cellule, canal `i mod nch`
    /// (PAM) : l'analyse en tire la courbe de transfert et le bruit par niveau sur les données.
    fn symbol_is_cell_value(&self) -> bool {
        false
    }

    /// Plage de la valeur souple (histogrammes de l'information mutuelle).
    fn soft_range(&self, ctx: &ModContext<'_>) -> (f32, f32);

    /// Classes de symboles contiguës et ordonnées couvrant tous les symboles (étages d'une
    /// modulation hiérarchique) ; vide par défaut (une seule classe implicite).
    fn symbol_classes(&self, _ctx: &ModContext<'_>) -> Vec<SymbolClass> {
        Vec::new()
    }

    /// Plages de symboles codées séparément en mode codé ([`crate::coded`] : un bloc ne
    /// chevauche jamais deux plages) ; par défaut une seule plage couvrant tous les symboles
    /// (blocs contigus de FORMAT.md §6, inchangés pour le binaire, le PAM et Haar).
    fn coding_segments(&self, ctx: &ModContext<'_>) -> Vec<std::ops::Range<usize>> {
        std::iter::once(0..self.symbol_layout(ctx).count).collect()
    }

    /// Démodule tous les symboles d'un état ; `out` reçoit `symbol_layout().count` décisions.
    fn demodulate(
        &self,
        ctx: &ModContext<'_>,
        obs: &CellObs<'_>,
        eq: &Equalizer,
        out: &mut Vec<Decision>,
    );
}

/// Modulation d'amplitude à L niveaux en code de Gray, un symbole par cellule et par canal
/// (binaire dense = PAM-2). Pilotes : niveaux uniformes pseudo-aléatoires du jeu de la
/// condition ; égalisation : [`Equalizer`].
#[derive(Clone, Debug)]
pub struct Pam {
    name: &'static str,
}

impl Pam {
    /// PAM-L (`pam`).
    pub const fn multilevel() -> Pam {
        Pam { name: "pam" }
    }
    /// Binaire dense (`binary`), PAM-2.
    pub const fn binary() -> Pam {
        Pam { name: "binary" }
    }
}

fn bits_of_levels(l: u32) -> Option<u32> {
    match l {
        2 => Some(1),
        4 => Some(2),
        8 => Some(3),
        16 => Some(4),
        _ => None,
    }
}

/// Code sRGB d'une cellule selon les canaux modulés.
#[inline]
pub fn channel_rgb(channels: Channels, codes: [u8; 3]) -> [u8; 3] {
    match channels {
        Channels::Luma => [codes[0]; 3],
        Channels::Rgb => codes,
        Channels::R => [codes[0], 0, 0],
        Channels::G => [0, codes[0], 0],
        Channels::B => [0, 0, codes[0]],
    }
}

impl DataModulation for Pam {
    fn name(&self) -> &str {
        self.name
    }

    fn check(&self, cond: &Condition) -> LabResult<()> {
        let l = cond.level_count();
        if self.name == "binary" && l != 2 {
            return Err(LabError::Modulation(format!(
                "{} : binaire exige 2 niveaux, {l} demandés",
                cond.label
            )));
        }
        if bits_of_levels(l).is_none() {
            return Err(LabError::Modulation(format!(
                "{} : PAM exige 2, 4, 8 ou 16 niveaux, {l} demandés",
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

    fn symbol_layout(&self, ctx: &ModContext<'_>) -> SymbolLayout {
        SymbolLayout {
            count: ctx.grid.data_cells() * ctx.obs_channels(),
            bits: bits_of_levels(ctx.cond.level_count()).unwrap_or(1),
        }
    }

    fn render(&self, ctx: &ModContext<'_>, symbols: &[u16], out: &mut CellPlane) {
        let grid = ctx.grid;
        let nch = ctx.obs_channels();
        let codes = &ctx.levels.codes;
        let channels = ctx.cond.channels;
        let cols = grid.cols as usize;
        // Table symbole → code du niveau (code de Gray inversé), et symbole → couleur en luma ou
        // canal seul : une lecture de table par cellule.
        let nsym = 1usize << self.symbol_layout(ctx).bits;
        let level_code: Vec<u8> = (0..nsym)
            .map(|s| codes[gray_inverse(s as u32) as usize % codes.len()])
            .collect();
        let lut: Vec<[u8; 3]> = level_code
            .iter()
            .map(|&c| channel_rgb(channels, [c; 3]))
            .collect();
        let mask = nsym - 1;
        out.rgb
            .par_chunks_mut(cols)
            .enumerate()
            .for_each(|(cy, row)| {
                let cy = cy as u32;
                let start = grid.data_ordinal_row_start(cy) * nch;
                let has_pilots = grid.row_has_pilots(cy);
                let row_syms = symbols.get(start..).unwrap_or(&[]);
                let mut k = 0usize;
                for (cx, px) in row.iter_mut().enumerate() {
                    if has_pilots && grid.pilot_at(cx as u32, cy).is_some() {
                        continue;
                    }
                    if nch == 1 {
                        let s = row_syms.get(k).copied().unwrap_or(0) as usize;
                        *px = lut[s & mask];
                    } else {
                        let mut c = [0u8; 3];
                        for (ch, cc) in c.iter_mut().enumerate() {
                            let s = row_syms.get(k + ch).copied().unwrap_or(0) as usize;
                            *cc = level_code[s & mask];
                        }
                        *px = c;
                    }
                    k += nch;
                }
            });
    }

    fn symbol_cells(&self, ctx: &ModContext<'_>) -> Vec<u32> {
        let grid = ctx.grid;
        let nch = ctx.obs_channels();
        let mut v = Vec::with_capacity(grid.data_cells() * nch);
        for cy in 0..grid.rows {
            for cx in 0..grid.cols {
                if grid.pilot_at(cx, cy).is_none() {
                    let cell = cy * grid.cols + cx;
                    for _ in 0..nch {
                        v.push(cell);
                    }
                }
            }
        }
        v
    }

    fn level_of_symbol(&self, s: u16) -> u16 {
        gray_inverse(u32::from(s)) as u16
    }

    fn symbol_is_cell_value(&self) -> bool {
        true
    }

    fn soft_range(&self, ctx: &ModContext<'_>) -> (f32, f32) {
        let l = ctx.cond.level_count() as f32;
        (-0.5, l - 0.5)
    }

    fn demodulate(
        &self,
        ctx: &ModContext<'_>,
        obs: &CellObs<'_>,
        eq: &Equalizer,
        out: &mut Vec<Decision>,
    ) {
        let grid = ctx.grid;
        let nch = ctx.obs_channels();
        let n = self.symbol_layout(ctx).count;
        out.clear();
        out.resize(n, Decision::default());
        let cols = grid.cols as usize;
        // Découpage par rangée : chaque rangée écrit une tranche contiguë de `out`.
        let mut slices: Vec<&mut [Decision]> = Vec::with_capacity(grid.rows as usize);
        let mut rest: &mut [Decision] = out.as_mut_slice();
        for cy in 0..grid.rows {
            let next = if cy + 1 < grid.rows {
                grid.data_ordinal_row_start(cy + 1)
            } else {
                grid.data_cells()
            };
            let len = (next - grid.data_ordinal_row_start(cy)) * nch;
            let (a, b) = rest.split_at_mut(len);
            slices.push(a);
            rest = b;
        }
        slices.into_par_iter().enumerate().for_each(|(cy, dst)| {
            let cy32 = cy as u32;
            let mut k = 0usize;
            for cx in 0..grid.cols {
                if grid.pilot_at(cx, cy32).is_some() {
                    continue;
                }
                let cell = cy * cols + cx as usize;
                let ok = obs.valid[cell];
                for ch in 0..nch {
                    let d = &mut dst[k];
                    k += 1;
                    if !ok {
                        continue;
                    }
                    let y = obs.values[cell * obs.nch + ch];
                    let (level, soft) = eq.decide(ch, cx, cy32, y);
                    *d = Decision {
                        symbol: gray(u32::from(level)) as u16,
                        soft,
                        valid: true,
                    };
                }
            }
        });
    }
}

/// Binaire ou PAM à décision ADAPTÉE AUX DONNÉES (`binary_dd`, `pam_dd`) : même rendu, même
/// égalisation par les pilotes, puis les seuils de décision sont réajustés sur les valeurs
/// souples de toutes les cellules de l'état (k-moyennes 1D à `L` classes, initialisées aux
/// seuils nominaux `l + ½`, par canal). C'est l'analogue, pour le binaire et le PAM, du seuil de
/// `B` des modulations Haar (k-moyennes sur les macro-cellules de l'état) : au rejeu
/// (`--decoder étiquette=binary_dd`), il mesure ce que cette asymétrie de décodeur vaut
/// (MODULATIONS.md §6, règle 5).
#[derive(Clone, Debug)]
pub struct PamDataDriven {
    inner: Pam,
    name: &'static str,
}

impl PamDataDriven {
    /// `binary_dd`.
    pub const fn binary() -> PamDataDriven {
        PamDataDriven {
            inner: Pam::binary(),
            name: "binary_dd",
        }
    }
    /// `pam_dd`.
    pub const fn multilevel() -> PamDataDriven {
        PamDataDriven {
            inner: Pam::multilevel(),
            name: "pam_dd",
        }
    }
}

/// Seuils de Lloyd-Max (k-moyennes 1D) de `l` classes sur `v`, initialisés à `k + ½`.
pub fn lloyd_thresholds(v: &[f32], l: usize) -> Vec<f32> {
    let mut thr: Vec<f32> = (0..l.saturating_sub(1)).map(|k| k as f32 + 0.5).collect();
    if v.len() < 4 * l || l < 2 {
        return thr;
    }
    for _ in 0..30 {
        let mut sum = vec![0f64; l];
        let mut n = vec![0u64; l];
        for &x in v {
            let k = thr.partition_point(|&t| t <= x);
            sum[k] += f64::from(x);
            n[k] += 1;
        }
        if n.contains(&0) {
            break;
        }
        let c: Vec<f32> = sum
            .iter()
            .zip(&n)
            .map(|(s, &k)| (s / k as f64) as f32)
            .collect();
        let next: Vec<f32> = c.windows(2).map(|w| (w[0] + w[1]) / 2.0).collect();
        let moved = next
            .iter()
            .zip(&thr)
            .map(|(a, b)| (a - b).abs())
            .fold(0f32, f32::max);
        thr = next;
        if moved < 1e-4 {
            break;
        }
    }
    thr
}

impl DataModulation for PamDataDriven {
    fn name(&self) -> &str {
        self.name
    }
    fn check(&self, cond: &Condition) -> LabResult<()> {
        self.inner.check(cond)
    }
    fn symbol_layout(&self, ctx: &ModContext<'_>) -> SymbolLayout {
        self.inner.symbol_layout(ctx)
    }
    fn render(&self, ctx: &ModContext<'_>, symbols: &[u16], out: &mut CellPlane) {
        self.inner.render(ctx, symbols, out)
    }
    fn symbol_cells(&self, ctx: &ModContext<'_>) -> Vec<u32> {
        self.inner.symbol_cells(ctx)
    }
    fn level_of_symbol(&self, s: u16) -> u16 {
        self.inner.level_of_symbol(s)
    }
    fn symbol_is_cell_value(&self) -> bool {
        true
    }
    fn soft_range(&self, ctx: &ModContext<'_>) -> (f32, f32) {
        self.inner.soft_range(ctx)
    }
    fn demodulate(
        &self,
        ctx: &ModContext<'_>,
        obs: &CellObs<'_>,
        eq: &Equalizer,
        out: &mut Vec<Decision>,
    ) {
        self.inner.demodulate(ctx, obs, eq, out);
        let nch = ctx.obs_channels();
        let l = ctx.cond.level_count() as usize;
        for ch in 0..nch {
            let v: Vec<f32> = out
                .iter()
                .skip(ch)
                .step_by(nch)
                .filter(|d| d.valid)
                .map(|d| d.soft)
                .collect();
            let thr = lloyd_thresholds(&v, l);
            for d in out.iter_mut().skip(ch).step_by(nch).filter(|d| d.valid) {
                let level = thr.partition_point(|&t| t <= d.soft) as u32;
                d.symbol = gray(level) as u16;
            }
        }
    }
}

/// Registre des modulations de données (intégrées + greffons).
#[derive(Clone)]
pub struct ModulationRegistry {
    mods: BTreeMap<String, Arc<dyn DataModulation>>,
}

impl Default for ModulationRegistry {
    fn default() -> Self {
        Self::with_builtins()
    }
}

/// Modulations d'étalonnage traitées par [`crate::calib`] (pas de symboles de données).
pub const CALIBRATION_KINDS: [&str; 4] = ["flat", "checker", "spatial_freq", "temporal_step"];

impl ModulationRegistry {
    /// Registre vide.
    pub fn empty() -> ModulationRegistry {
        ModulationRegistry {
            mods: BTreeMap::new(),
        }
    }

    /// Registre avec `binary`, `pam`, leurs décodeurs à seuils adaptés aux données
    /// (`binary_dd`, `pam_dd`), les modulations Haar (`haar_p0`, `haar_p1` et leurs
    /// décodeurs limités aux étages grossiers, [`crate::haar`]) et le témoin multirésolution
    /// non ondelette `binary_mix` et ses décodeurs limités aux classes grossières
    /// ([`crate::mixed`]).
    pub fn with_builtins() -> ModulationRegistry {
        let mut r = ModulationRegistry::empty();
        r.register(Arc::new(Pam::binary()));
        r.register(Arc::new(Pam::multilevel()));
        r.register(Arc::new(PamDataDriven::binary()));
        r.register(Arc::new(PamDataDriven::multilevel()));
        crate::haar::register_all(&mut r);
        crate::mixed::register_all(&mut r);
        r
    }

    /// Ajoute ou remplace une modulation.
    pub fn register(&mut self, m: Arc<dyn DataModulation>) {
        self.mods.insert(m.name().to_string(), m);
    }

    /// Modulation de données nommée.
    pub fn get(&self, name: &str) -> Option<Arc<dyn DataModulation>> {
        self.mods.get(name).cloned()
    }

    /// Noms connus.
    pub fn names(&self) -> Vec<String> {
        self.mods.keys().cloned().collect()
    }

    /// Vérifie toutes les conditions d'une campagne.
    pub fn check_campaign(&self, c: &Campaign) -> LabResult<()> {
        for cond in &c.conditions {
            if CALIBRATION_KINDS.contains(&cond.modulation.as_str()) {
                crate::calib::check(cond)?;
            } else if let Some(m) = self.get(&cond.modulation) {
                m.check(cond)?;
            } else {
                return Err(LabError::Modulation(format!(
                    "{} : modulation « {} » inconnue (connues : {:?} + {:?})",
                    cond.label,
                    cond.modulation,
                    self.names(),
                    CALIBRATION_KINDS
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lloyd_thresholds_follow_shifted_clusters() {
        // Deux classes décalées de +0,4 (égalisation par pilotes biaisée) : le seuil nominal 0,5
        // classerait mal la classe basse, le seuil adapté passe au milieu des données.
        let mut v: Vec<f32> = (0..200).map(|i| 0.4 + 0.01 * (i % 7) as f32).collect();
        v.extend((0..200).map(|i| 1.4 + 0.01 * (i % 5) as f32));
        let t = lloyd_thresholds(&v, 2);
        assert_eq!(t.len(), 1);
        assert!((t[0] - 0.91).abs() < 0.05, "{t:?}");
        // Trop peu de valeurs : seuils nominaux.
        assert_eq!(lloyd_thresholds(&[0.1, 0.9], 2), vec![0.5]);
        // PAM-4 sans biais : seuils proches de 0,5 / 1,5 / 2,5.
        let w: Vec<f32> = (0..400).map(|i| (i % 4) as f32).collect();
        let t = lloyd_thresholds(&w, 4);
        for (k, x) in t.iter().enumerate() {
            assert!((x - (k as f32 + 0.5)).abs() < 1e-3, "{t:?}");
        }
    }
}
