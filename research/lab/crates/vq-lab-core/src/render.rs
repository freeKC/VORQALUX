//! Rendu des images lab-frame à la résolution exacte de l'écran (FORMAT.md §3–§5).
//!
//! [`FrameRenderer`] est sans état mutable (`&self`) : l'émetteur peut rendre plusieurs états
//! en parallèle, et l'analyse recalcule exactement la même image (vérité terrain).

use std::sync::Arc;

use rayon::prelude::*;

use crate::calib::{self, CalibKind};
use crate::campaign::{Campaign, Channels, Coding, Schedule};
use crate::coded::CodedPlan;
use crate::error::{LabError, LabResult};
use crate::header::FrameHeader;
use crate::layout::{CellGrid, LabLayout, Rect, HEADER_COLS, LAB_FRAME_VERSION, RULER_BITS};
use crate::levels::{linear_to_code, rgb_to_y, LevelSet};
use crate::modulation::{
    channel_rgb, CellPlane, DataModulation, ModContext, ModulationRegistry, SymbolLayout,
};
use crate::prng::{gray, LabStream, STREAM_DATA, STREAM_PILOT};

/// Gris neutre du fond (sRGB 188 ≈ 0,5 en lumière linéaire, comme P0).
pub const NEUTRAL: u8 = 188;

/// Tampons de travail du rendu, réutilisables d'un état à l'autre.
#[derive(Clone, Debug)]
pub struct RenderScratch {
    /// Plan de cellules du dernier état rendu.
    pub plane: CellPlane,
    /// Symboles du dernier état rendu.
    pub symbols: Vec<u16>,
}

impl Default for RenderScratch {
    fn default() -> Self {
        RenderScratch {
            plane: CellPlane::new(0, 0, [NEUTRAL; 3]),
            symbols: Vec::new(),
        }
    }
}

/// Format des pixels produits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat {
    /// Un octet par pixel : luma BT.601 du triplet sRGB (égale au code pour une condition luma).
    Gray8,
    /// R, V, B, A.
    Rgba8,
    /// B, V, R, A (tampons DXGI `B8G8R8A8`).
    Bgra8,
}

impl PixelFormat {
    /// Octets par pixel.
    pub fn bytes_per_pixel(self) -> usize {
        match self {
            PixelFormat::Gray8 => 1,
            _ => 4,
        }
    }

    #[inline]
    fn encode(self, rgb: [u8; 3]) -> [u8; 4] {
        match self {
            PixelFormat::Gray8 => [rgb_to_y(rgb[0], rgb[1], rgb[2]), 0, 0, 0],
            PixelFormat::Rgba8 => [rgb[0], rgb[1], rgb[2], 255],
            PixelFormat::Bgra8 => [rgb[2], rgb[1], rgb[0], 255],
        }
    }
}

/// Entrée de la rampe photométrique.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RampEntry {
    /// Couleur émise.
    pub rgb: [u8; 3],
    /// Canal observé étalonné (indice dans les canaux observés), `None` pour noir/blanc.
    pub ch: Option<u8>,
    /// Indice de niveau dans le jeu de la condition, s'il s'agit d'un niveau de la condition.
    pub level: Option<u16>,
}

/// Nature d'une condition.
#[derive(Clone)]
pub enum CondKind {
    /// Modulation de données.
    Data {
        /// Modulation.
        modulation: Arc<dyn DataModulation>,
        /// Symboles par état.
        layout: SymbolLayout,
        /// Plan de codage (mode codé).
        coded: Option<CodedPlan>,
    },
    /// Étalonnage.
    Calib(CalibKind),
}

/// Plan de rendu d'une condition.
#[derive(Clone)]
pub struct CondPlan {
    /// Indice de condition.
    pub cond_index: u16,
    /// Grille de cellules.
    pub grid: CellGrid,
    /// Jeu de niveaux (aussi celui des pilotes).
    pub levels: LevelSet,
    /// Nature.
    pub kind: CondKind,
    /// Rampe photométrique.
    pub ramp: Vec<RampEntry>,
}

/// Moteur de rendu d'une campagne sur un écran.
pub struct FrameRenderer {
    /// Campagne.
    pub campaign: Campaign,
    /// Géométrie.
    pub layout: LabLayout,
    /// Cadence de l'écran (Hz).
    pub refresh_hz: f64,
    /// Ordonnancement à cette cadence.
    pub schedule: Schedule,
    /// Plans par condition.
    pub plans: Vec<CondPlan>,
    tag: u32,
}

fn ramp_for(channels: Channels, levels: &LevelSet, calibration: bool) -> Vec<RampEntry> {
    let entry = |rgb, ch, level| RampEntry { rgb, ch, level };
    if calibration {
        return (0..=16)
            .map(|k| {
                let c = linear_to_code(f64::from(k) / 16.0);
                entry([c; 3], None, None)
            })
            .collect();
    }
    let mut v = Vec::new();
    match channels {
        Channels::Rgb => {
            v.push(entry([0, 0, 0], None, None));
            v.push(entry([255, 255, 255], None, None));
            for ch in 0..3u8 {
                for (l, &c) in levels.codes.iter().enumerate() {
                    let mut rgb = [0u8; 3];
                    rgb[ch as usize] = c;
                    v.push(entry(rgb, Some(ch), Some(l as u16)));
                }
            }
        }
        _ => {
            v.push(entry(channel_rgb(channels, [0; 3]), None, None));
            for (l, &c) in levels.codes.iter().enumerate() {
                v.push(entry(
                    channel_rgb(channels, [c; 3]),
                    Some(0),
                    Some(l as u16),
                ));
            }
            v.push(entry(channel_rgb(channels, [255; 3]), None, None));
        }
    }
    v
}

impl FrameRenderer {
    /// Prépare le rendu de `campaign` sur un écran `width × height` à `refresh_hz`.
    pub fn new(
        campaign: &Campaign,
        registry: &ModulationRegistry,
        width: u32,
        height: u32,
        refresh_hz: f64,
    ) -> LabResult<FrameRenderer> {
        campaign.validate()?;
        registry.check_campaign(campaign)?;
        if !(refresh_hz > 1.0 && refresh_hz < 655.0) {
            return Err(LabError::Campaign(format!(
                "cadence {refresh_hz} Hz invalide"
            )));
        }
        let layout = LabLayout::new(width, height)?;
        let mut plans = Vec::new();
        for (i, cond) in campaign.conditions.iter().enumerate() {
            let cond_index = i as u16;
            if let Some(kind) = CalibKind::parse(&cond.modulation) {
                let grid = CellGrid::new(layout.data, cond.cell_px, 1, 0)?;
                let levels = calib::level_set(cond);
                plans.push(CondPlan {
                    cond_index,
                    grid,
                    ramp: ramp_for(cond.channels, &levels, true),
                    levels,
                    kind: CondKind::Calib(kind),
                });
                continue;
            }
            let modulation = registry
                .get(&cond.modulation)
                .ok_or_else(|| LabError::Modulation(cond.modulation.clone()))?;
            let grid = CellGrid::new(
                layout.data,
                cond.cell_px,
                modulation.granule(cond),
                cond.pilot_spacing,
            )?;
            let levels = cond.level_set();
            let ctx = ModContext {
                campaign,
                cond_index,
                cond,
                grid,
                levels: &levels,
            };
            let sl = modulation.symbol_layout(&ctx);
            if let Some(k) = modulation
                .symbol_classes(&ctx)
                .iter()
                .find(|k| k.start >= k.end)
            {
                return Err(LabError::Modulation(format!(
                    "{} : classe de symboles « {} » vide sur cet écran",
                    cond.label, k.name
                )));
            }
            let coded = match cond.coding {
                Coding::Uncoded => None,
                Coding::Coded {
                    rs_n,
                    rs_k,
                    interleave,
                } => {
                    let segs = modulation.coding_segments(&ctx);
                    let p = CodedPlan::with_segments(rs_n, rs_k, interleave, sl, &segs)
                        .ok_or_else(|| {
                            LabError::Campaign(format!(
                                "{} : RS({rs_n},{rs_k}) ou plages codées invalides",
                                cond.label
                            ))
                        })?;
                    if p.blocks == 0 {
                        return Err(LabError::Campaign(format!(
                            "{} : capacité d'un état inférieure à un bloc RS({rs_n},{rs_k})",
                            cond.label
                        )));
                    }
                    if let Some((i, s)) = p.segments.iter().enumerate().find(|(_, s)| s.blocks == 0)
                    {
                        return Err(LabError::Campaign(format!(
                            "{} : plage codée {i} (symboles {}..{}) inférieure à un bloc \
                             RS({rs_n},{rs_k}) : chaque classe doit porter au moins un bloc",
                            cond.label, s.start, s.end
                        )));
                    }
                    Some(p)
                }
            };
            plans.push(CondPlan {
                cond_index,
                grid,
                ramp: ramp_for(cond.channels, &levels, false),
                levels,
                kind: CondKind::Data {
                    modulation,
                    layout: sl,
                    coded,
                },
            });
        }
        Ok(FrameRenderer {
            tag: campaign.tag(),
            schedule: campaign.schedule(refresh_hz),
            campaign: campaign.clone(),
            layout,
            refresh_hz,
            plans,
        })
    }

    /// Contexte de modulation d'une condition.
    pub fn mod_context(&self, cond: u16) -> ModContext<'_> {
        let p = &self.plans[usize::from(cond)];
        ModContext {
            campaign: &self.campaign,
            cond_index: cond,
            cond: &self.campaign.conditions[usize::from(cond)],
            grid: p.grid,
            levels: &p.levels,
        }
    }

    /// En-tête de (condition, état).
    pub fn header(&self, cond: u16, state: u32) -> FrameHeader {
        let c = &self.campaign.conditions[usize::from(cond)];
        FrameHeader {
            version: LAB_FRAME_VERSION,
            coded: !matches!(c.coding, Coding::Uncoded),
            color: c.channels != Channels::Luma,
            campaign_tag: self.tag,
            cond,
            state,
            screen_w: self.layout.width as u16,
            screen_h: self.layout.height as u16,
            refresh_centi_hz: (self.refresh_hz * 100.0).round().min(65_535.0) as u16,
            hold: self.campaign.conditions[usize::from(cond)].hold.min(255) as u8,
        }
    }

    /// Symboles de données d'un état (vérité terrain), vide pour un étalonnage.
    pub fn symbols(&self, cond: u16, state: u32) -> Vec<u16> {
        let mut v = Vec::new();
        self.symbols_into(cond, state, &mut v);
        v
    }

    /// Comme [`FrameRenderer::symbols`], dans un tampon réutilisé.
    pub fn symbols_into(&self, cond: u16, state: u32, v: &mut Vec<u16>) {
        let p = &self.plans[usize::from(cond)];
        match &p.kind {
            CondKind::Calib(_) => v.clear(),
            CondKind::Data { layout, coded, .. } => match coded {
                Some(plan) => *v = plan.encode_state(self.campaign.seed, cond, state),
                None => {
                    let s = LabStream::new(self.campaign.seed, cond, state, STREAM_DATA);
                    v.resize(layout.count, 0);
                    const CHUNK: usize = 1 << 16;
                    v.par_chunks_mut(CHUNK).enumerate().for_each(|(i, c)| {
                        s.fill_symbols((i * CHUNK) as u64, layout.bits, c);
                    });
                }
            },
        }
    }

    /// Niveau du pilote `idx`, canal observé `ch`, à l'état `state`.
    #[inline]
    pub fn pilot_level(&self, cond: u16, state: u32, idx: u32, ch: usize) -> u16 {
        let p = &self.plans[usize::from(cond)];
        let s = LabStream::new(self.campaign.seed, cond, state, STREAM_PILOT);
        let v = s.symbol(u64::from(idx) * 3 + ch as u64, 16);
        (usize::from(v) % p.levels.len()) as u16
    }

    /// Codes par cellule d'un état (pilotes compris).
    pub fn cell_plane(&self, cond: u16, state: u32) -> CellPlane {
        let mut scratch = RenderScratch::default();
        self.cell_plane_into(cond, state, &mut scratch);
        scratch.plane
    }

    /// Comme [`FrameRenderer::cell_plane`], dans des tampons réutilisés (`scratch.plane`).
    pub fn cell_plane_into(&self, cond: u16, state: u32, scratch: &mut RenderScratch) {
        let p = &self.plans[usize::from(cond)];
        let c = &self.campaign.conditions[usize::from(cond)];
        let plane = &mut scratch.plane;
        let n = p.grid.cells();
        plane.cols = p.grid.cols;
        plane.rows = p.grid.rows;
        if plane.rgb.len() != n {
            plane.rgb.clear();
            plane.rgb.resize(n, [NEUTRAL; 3]);
        }
        match &p.kind {
            CondKind::Calib(_) => calib::render_cells(c, &p.grid, state, &p.levels, plane),
            CondKind::Data { modulation, .. } => {
                self.symbols_into(cond, state, &mut scratch.symbols);
                modulation.render(&self.mod_context(cond), &scratch.symbols, plane);
                let nch = c.channels.symbols_per_cell();
                let g = p.grid.granule;
                let ps = LabStream::new(self.campaign.seed, cond, state, STREAM_PILOT);
                let nl = p.levels.len();
                for idx in 0..p.grid.pilot_count() as u32 {
                    let mut codes = [0u8; 3];
                    for (ch, code) in codes.iter_mut().enumerate().take(nch) {
                        let v = ps.symbol(u64::from(idx) * 3 + ch as u64, 16);
                        *code = p.levels.codes[usize::from(v) % nl];
                    }
                    let rgb = channel_rgb(c.channels, codes);
                    let (ox, oy) = p.grid.pilot_origin(idx);
                    for y in oy..oy + g {
                        for x in ox..ox + g {
                            plane.rgb[(y * p.grid.cols + x) as usize] = rgb;
                        }
                    }
                }
            }
        }
    }

    /// (condition, état) affiché au rafraîchissement `k` (l'émetteur boucle sur la campagne).
    pub fn at_refresh(&self, k: u64) -> (u16, u32) {
        self.schedule.at_refresh(k)
    }

    /// Taille du tampon d'une image.
    pub fn frame_len(&self, fmt: PixelFormat) -> usize {
        self.layout.width as usize * self.layout.height as usize * fmt.bytes_per_pixel()
    }

    /// Rend (condition, état) dans `out` (ligne-major, sans bourrage).
    pub fn render(&self, cond: u16, state: u32, fmt: PixelFormat, out: &mut [u8]) -> LabResult<()> {
        if usize::from(cond) >= self.plans.len() {
            return Err(LabError::Campaign(format!("condition {cond} inexistante")));
        }
        if out.len() != self.frame_len(fmt) {
            return Err(LabError::Layout(format!(
                "tampon de {} octets, {} attendus",
                out.len(),
                self.frame_len(fmt)
            )));
        }
        let mut scratch = RenderScratch::default();
        self.render_with(cond, state, fmt, out, &mut scratch)
    }

    /// Comme [`FrameRenderer::render`] avec des tampons de travail réutilisés d'une image à
    /// l'autre (évite ~20 Mo d'allocations par état en 3200 × 2000 à cellule de 1 px).
    pub fn render_with(
        &self,
        cond: u16,
        state: u32,
        fmt: PixelFormat,
        out: &mut [u8],
        scratch: &mut RenderScratch,
    ) -> LabResult<()> {
        if usize::from(cond) >= self.plans.len() {
            return Err(LabError::Campaign(format!("condition {cond} inexistante")));
        }
        if out.len() != self.frame_len(fmt) {
            return Err(LabError::Layout(format!(
                "tampon de {} octets, {} attendus",
                out.len(),
                self.frame_len(fmt)
            )));
        }
        self.cell_plane_into(cond, state, scratch);
        self.compose(cond, state, &scratch.plane, fmt, out);
        Ok(())
    }

    /// Deuxième étage du rendu : compose une image à partir d'un plan de cellules déjà calculé
    /// par [`FrameRenderer::cell_plane`]. L'émetteur peut ainsi préparer les plans d'avance
    /// (fils de travail) et ne faire que la composition au moment de présenter.
    pub fn compose_plane(
        &self,
        cond: u16,
        state: u32,
        plane: &CellPlane,
        fmt: PixelFormat,
        out: &mut [u8],
    ) -> LabResult<()> {
        let p = self
            .plans
            .get(usize::from(cond))
            .ok_or_else(|| LabError::Campaign(format!("condition {cond} inexistante")))?;
        if out.len() != self.frame_len(fmt)
            || plane.cols != p.grid.cols
            || plane.rows != p.grid.rows
        {
            return Err(LabError::Layout(
                "tampon ou plan de cellules de mauvaise taille".into(),
            ));
        }
        self.compose(cond, state, plane, fmt, out);
        Ok(())
    }

    /// Rend en niveaux de gris (luma) dans un nouveau tampon.
    pub fn render_gray(&self, cond: u16, state: u32) -> LabResult<Vec<u8>> {
        let mut v = vec![0u8; self.frame_len(PixelFormat::Gray8)];
        self.render(cond, state, PixelFormat::Gray8, &mut v)?;
        Ok(v)
    }

    fn compose(&self, cond: u16, state: u32, plane: &CellPlane, fmt: PixelFormat, out: &mut [u8]) {
        let l = &self.layout;
        let p = &self.plans[usize::from(cond)];
        let bpp = fmt.bytes_per_pixel();
        let stride = l.width as usize * bpp;
        let grid = p.grid;
        let gx0 = grid.x0 as usize;
        let gx1 = gx0 + (grid.cols * grid.cell_px) as usize;
        let gy0 = grid.y0 as usize;
        let gy1 = gy0 + (grid.rows * grid.cell_px) as usize;
        let neutral = fmt.encode([NEUTRAL; 3]);
        // Fond neutre partout sauf dans la grille de données.
        out.par_chunks_mut(stride).enumerate().for_each(|(y, row)| {
            if y >= gy0 && y < gy1 {
                for x in (0..gx0).chain(gx1..l.width as usize) {
                    row[x * bpp..(x + 1) * bpp].copy_from_slice(&neutral[..bpp]);
                }
            } else {
                for px in row.chunks_exact_mut(bpp) {
                    px.copy_from_slice(&neutral[..bpp]);
                }
            }
        });
        // Zone de données : une rangée de cellules par tâche.
        let c = grid.cell_px as usize;
        let cols = grid.cols as usize;
        let zone = &mut out[gy0 * stride..gy1 * stride];
        zone.par_chunks_mut(stride * c)
            .enumerate()
            .for_each(|(cy, band)| {
                let (first, rest) = band.split_at_mut(stride);
                let cells = &plane.rgb[cy * cols..(cy + 1) * cols];
                let dst = &mut first[gx0 * bpp..gx1 * bpp];
                if bpp == 1 && c == 1 {
                    for (cell, px) in cells.iter().zip(dst.iter_mut()) {
                        *px = rgb_to_y(cell[0], cell[1], cell[2]);
                    }
                } else if bpp == 1 {
                    for (cell, chunk) in cells.iter().zip(dst.chunks_exact_mut(c)) {
                        chunk.fill(fmt.encode(*cell)[0]);
                    }
                } else if c == 1 {
                    match fmt {
                        PixelFormat::Bgra8 => {
                            for (cell, px) in cells.iter().zip(dst.chunks_exact_mut(4)) {
                                px.copy_from_slice(&[cell[2], cell[1], cell[0], 255]);
                            }
                        }
                        _ => {
                            for (cell, px) in cells.iter().zip(dst.chunks_exact_mut(4)) {
                                px.copy_from_slice(&[cell[0], cell[1], cell[2], 255]);
                            }
                        }
                    }
                } else {
                    for (cell, chunk) in cells.iter().zip(dst.chunks_exact_mut(c * bpp)) {
                        let e = fmt.encode(*cell);
                        for px in chunk.chunks_exact_mut(bpp) {
                            px.copy_from_slice(&e[..bpp]);
                        }
                    }
                }
                for r in rest.chunks_exact_mut(stride) {
                    r[gx0 * bpp..gx1 * bpp].copy_from_slice(&first[gx0 * bpp..gx1 * bpp]);
                }
            });
        let mut fill = |r: Rect, rgb: [u8; 3]| {
            let e = fmt.encode(rgb);
            for y in r.y0..r.y1 {
                let row = &mut out[y as usize * stride..(y as usize + 1) * stride];
                for x in r.x0..r.x1 {
                    let i = x as usize * bpp;
                    row[i..i + bpp].copy_from_slice(&e[..bpp]);
                }
            }
        };
        let m = l.module;
        // Marqueurs ArUco et leur anneau blanc.
        for id in 0..4 {
            fill(l.marker_quiet[id], [255; 3]);
            let r = l.marker[id];
            for j in 0..6u32 {
                for i in 0..6u32 {
                    let white = vq_phy::aruco::marker_cell_white(id, i as usize, j as usize)
                        .unwrap_or(false);
                    let x0 = r.x0 + i * m;
                    let y0 = r.y0 + j * m;
                    fill(
                        Rect::new(x0, y0, x0 + m, y0 + m),
                        if white { [255; 3] } else { [0; 3] },
                    );
                }
            }
        }
        // En-têtes haut et bas.
        let bits = self.header(cond, state).bits();
        for r in l.header {
            for (i, &b) in bits.iter().enumerate() {
                let (col, row) = (i as u32 % HEADER_COLS, i as u32 / HEADER_COLS);
                let x0 = r.x0 + col * m;
                let y0 = r.y0 + row * m;
                fill(
                    Rect::new(x0, y0, x0 + m, y0 + m),
                    if b { [255; 3] } else { [0; 3] },
                );
            }
        }
        // Rampes photométriques.
        let n = p.ramp.len() as u32;
        for band in 0..2 {
            for (j, e) in p.ramp.iter().enumerate() {
                fill(l.ramp_patch(band, n, j as u32), e.rgb);
            }
        }
        // Règles temporelles : gray(position mod 64), bit de poids fort d'abord, chaque bit
        // suivi de son complément.
        let pos = self.schedule.position(cond, state).unwrap_or(0);
        let code = gray((pos % 64) as u32);
        let (s, off) = l.ruler_stripe();
        for r in l.ruler {
            for k in 0..2 * RULER_BITS {
                let bit = (code >> (RULER_BITS - 1 - k / 2)) & 1 == 1;
                let white = if k % 2 == 0 { bit } else { !bit };
                let x0 = r.x0 + off + k * s;
                fill(
                    Rect::new(x0, r.y0, x0 + s, r.y1),
                    if white { [255; 3] } else { [0; 3] },
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn campaign() -> Campaign {
        Campaign::from_json(
            r#"{"format":"vqlab-campaign-1","name":"t","seed":3,"conditions":[
              {"label":"b","modulation":"binary","cell_px":2,"hold":2,"duration_s":0.1},
              {"label":"p","modulation":"pam","levels":4,"cell_px":3,"hold":2,"duration_s":0.1,
               "channels":"rgb"},
              {"label":"f","modulation":"flat","cell_px":4,"hold":2,"duration_s":0.1}
            ]}"#,
        )
        .unwrap()
    }

    #[test]
    fn formats_agree() {
        let r = FrameRenderer::new(&campaign(), &ModulationRegistry::default(), 960, 600, 60.0)
            .unwrap();
        for cond in 0..3u16 {
            let g = r.render_gray(cond, 1).unwrap();
            let mut rgba = vec![0u8; r.frame_len(PixelFormat::Rgba8)];
            r.render(cond, 1, PixelFormat::Rgba8, &mut rgba).unwrap();
            let mut bgra = vec![0u8; r.frame_len(PixelFormat::Bgra8)];
            r.render(cond, 1, PixelFormat::Bgra8, &mut bgra).unwrap();
            for i in (0..g.len()).step_by(97) {
                let (rr, gg, bb) = (rgba[4 * i], rgba[4 * i + 1], rgba[4 * i + 2]);
                assert_eq!(g[i], rgb_to_y(rr, gg, bb));
                assert_eq!(
                    [bgra[4 * i], bgra[4 * i + 1], bgra[4 * i + 2]],
                    [bb, gg, rr]
                );
            }
        }
    }

    #[test]
    fn deterministic_and_state_dependent() {
        let reg = ModulationRegistry::default();
        let a = FrameRenderer::new(&campaign(), &reg, 960, 600, 60.0).unwrap();
        let b = FrameRenderer::new(&campaign(), &reg, 960, 600, 60.0).unwrap();
        assert_eq!(a.render_gray(0, 2).unwrap(), b.render_gray(0, 2).unwrap());
        assert_ne!(a.render_gray(0, 2).unwrap(), a.render_gray(0, 3).unwrap());
    }
}
