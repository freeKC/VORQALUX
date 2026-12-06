//! Égalisation par pilotes, partagée par toutes les modulations de données.
//!
//! Modèle (FORMAT.md §5.3, METRIQUES.md §3) : pour le canal `ch`, la valeur observée d'une
//! cellule émise au niveau `l` vaut `a(x, y) + b(x, y) · μ_l`, où `μ_l` est le centroïde global
//! du niveau `l` (moyenne des pilotes de ce niveau sur l'image : courbe de transfert non linéaire
//! écran → caméra) et `(a, b)` une correction affine locale (vignettage, reflets, gain) ajustée
//! par moindres carrés sur les pilotes des 3 × 3 tuiles voisines, puis interpolée bilinéairement
//! entre centres de tuiles. Les décisions sont prises au centroïde local le plus proche ; la
//! valeur souple est l'indice de niveau continu obtenu par interpolation linéaire par morceaux
//! entre centroïdes locaux.

use crate::layout::CellGrid;

/// Variante d'égalisation (sélectionnable au rejeu).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EqMode {
    /// Centroïdes globaux + correction affine locale (défaut, « système classique sérieux »).
    Local,
    /// Centroïdes globaux seulement.
    Global,
    /// Centroïdes lus sur la rampe photométrique de l'image, sans pilotes.
    Ramp,
}

impl EqMode {
    /// Nom stable (CLI, CSV).
    pub fn name(self) -> &'static str {
        match self {
            EqMode::Local => "local",
            EqMode::Global => "global",
            EqMode::Ramp => "ramp",
        }
    }

    /// Analyse d'un nom.
    pub fn parse(s: &str) -> Option<EqMode> {
        match s {
            "local" => Some(EqMode::Local),
            "global" => Some(EqMode::Global),
            "ramp" => Some(EqMode::Ramp),
            _ => None,
        }
    }
}

/// Observation d'un pilote.
#[derive(Clone, Copy, Debug)]
pub struct PilotObs {
    /// Cellule (colonne).
    pub cx: u32,
    /// Cellule (rangée).
    pub cy: u32,
    /// Canal (0..nch).
    pub ch: u8,
    /// Niveau émis.
    pub level: u16,
    /// Valeur observée (unités caméra).
    pub value: f32,
}

/// Égaliseur ajusté pour un groupe de cellules (un état dans une image).
#[derive(Clone, Debug)]
pub struct Equalizer {
    mode: EqMode,
    nch: usize,
    levels: usize,
    /// Centroïdes globaux `[ch][l]`.
    global: Vec<Vec<f32>>,
    /// Écart-type des pilotes par niveau `[ch][l]` (NaN si inconnu).
    global_std: Vec<Vec<f32>>,
    tile_cells: u32,
    tcols: u32,
    trows: u32,
    /// `(a, b)` par tuile et par canal : `[(t * nch + ch)]`.
    ab: Vec<[f32; 2]>,
    /// Nombre de pilotes utilisés.
    pub pilots_used: usize,
}

impl Equalizer {
    /// Ajuste un égaliseur. `ramp` = centroïdes lus sur la rampe `[ch][l]` (mode `Ramp`, et
    /// repli des niveaux sans pilote).
    pub fn fit(
        grid: &CellGrid,
        nch: usize,
        levels: usize,
        pilots: &[PilotObs],
        ramp: Option<&[Vec<f32>]>,
        mode: EqMode,
    ) -> Equalizer {
        let mut sum = vec![vec![0f64; levels]; nch];
        let mut sum2 = vec![vec![0f64; levels]; nch];
        let mut cnt = vec![vec![0u32; levels]; nch];
        for p in pilots {
            let (c, l) = (usize::from(p.ch), usize::from(p.level));
            if c < nch && l < levels && p.value.is_finite() {
                sum[c][l] += f64::from(p.value);
                sum2[c][l] += f64::from(p.value).powi(2);
                cnt[c][l] += 1;
            }
        }
        let mut global = vec![vec![f32::NAN; levels]; nch];
        let mut global_std = vec![vec![f32::NAN; levels]; nch];
        for c in 0..nch {
            for l in 0..levels {
                if mode != EqMode::Ramp && cnt[c][l] > 0 {
                    let n = f64::from(cnt[c][l]);
                    let m = sum[c][l] / n;
                    global[c][l] = m as f32;
                    global_std[c][l] = ((sum2[c][l] / n - m * m).max(0.0)).sqrt() as f32;
                } else if let Some(r) = ramp {
                    if let Some(v) = r.get(c).and_then(|row| row.get(l)) {
                        global[c][l] = *v;
                    }
                }
            }
            fill_missing(&mut global[c]);
        }
        // Tuiles d'environ 6 × 6 pilotes.
        let tile_cells = (grid.pilot_spacing.max(1) * grid.granule * 6).max(8);
        let tcols = grid.cols.div_ceil(tile_cells).max(1);
        let trows = grid.rows.div_ceil(tile_cells).max(1);
        let mut ab = vec![[0f32, 1f32]; (tcols * trows) as usize * nch];
        let mut used = 0usize;
        if mode == EqMode::Local && !pilots.is_empty() {
            // Accumulateurs de régression par tuile : n, Σx, Σy, Σxx, Σxy.
            let mut acc = vec![[0f64; 5]; (tcols * trows) as usize * nch];
            for p in pilots {
                let c = usize::from(p.ch);
                let l = usize::from(p.level);
                if c >= nch || l >= levels || !p.value.is_finite() {
                    continue;
                }
                let x = f64::from(global[c][l]);
                if !x.is_finite() {
                    continue;
                }
                let t = ((p.cy / tile_cells).min(trows - 1) * tcols
                    + (p.cx / tile_cells).min(tcols - 1)) as usize;
                let a = &mut acc[t * nch + c];
                let y = f64::from(p.value);
                a[0] += 1.0;
                a[1] += x;
                a[2] += y;
                a[3] += x * x;
                a[4] += x * y;
                used += 1;
            }
            for ty in 0..trows {
                for tx in 0..tcols {
                    for c in 0..nch {
                        let mut s = [0f64; 5];
                        for ny in ty.saturating_sub(1)..(ty + 2).min(trows) {
                            for nx in tx.saturating_sub(1)..(tx + 2).min(tcols) {
                                let a = &acc[(ny * tcols + nx) as usize * nch + c];
                                for k in 0..5 {
                                    s[k] += a[k];
                                }
                            }
                        }
                        let n = s[0];
                        let var_x = s[3] - s[1] * s[1] / n.max(1.0);
                        if n >= 6.0 && var_x > 1e-6 * n {
                            let b = (s[4] - s[1] * s[2] / n) / var_x;
                            let a = (s[2] - b * s[1]) / n;
                            if b.is_finite() && b > 0.05 && b < 20.0 {
                                ab[(ty * tcols + tx) as usize * nch + c] = [a as f32, b as f32];
                            }
                        }
                    }
                }
            }
        }
        Equalizer {
            mode,
            nch,
            levels,
            global,
            global_std,
            tile_cells,
            tcols,
            trows,
            ab,
            pilots_used: if mode == EqMode::Ramp {
                0
            } else {
                pilots.len().max(used)
            },
        }
    }

    /// Variante utilisée.
    pub fn mode(&self) -> EqMode {
        self.mode
    }

    /// Centroïdes globaux du canal `ch`.
    pub fn global_centroids(&self, ch: usize) -> &[f32] {
        &self.global[ch]
    }

    /// Écart-type des pilotes par niveau du canal `ch`.
    pub fn global_std(&self, ch: usize) -> &[f32] {
        &self.global_std[ch]
    }

    fn local_ab(&self, ch: usize, cx: u32, cy: u32) -> (f32, f32) {
        if self.mode != EqMode::Local {
            return (0.0, 1.0);
        }
        let t = self.tile_cells as f32;
        let fx = ((cx as f32 + 0.5) / t - 0.5).clamp(0.0, (self.tcols - 1) as f32);
        let fy = ((cy as f32 + 0.5) / t - 0.5).clamp(0.0, (self.trows - 1) as f32);
        let (x0, y0) = (fx.floor() as u32, fy.floor() as u32);
        let (x1, y1) = ((x0 + 1).min(self.tcols - 1), (y0 + 1).min(self.trows - 1));
        let (ax, ay) = (fx - x0 as f32, fy - y0 as f32);
        let g = |x: u32, y: u32| self.ab[(y * self.tcols + x) as usize * self.nch + ch];
        let (p00, p10, p01, p11) = (g(x0, y0), g(x1, y0), g(x0, y1), g(x1, y1));
        let lerp = |k: usize| {
            let top = p00[k] + (p10[k] - p00[k]) * ax;
            let bot = p01[k] + (p11[k] - p01[k]) * ax;
            top + (bot - top) * ay
        };
        (lerp(0), lerp(1))
    }

    /// Centroïdes locaux du canal `ch` à la cellule `(cx, cy)`.
    pub fn centroids(&self, ch: usize, cx: u32, cy: u32, out: &mut [f32]) {
        let (a, b) = self.local_ab(ch, cx, cy);
        for (o, &m) in out.iter_mut().zip(&self.global[ch]) {
            *o = a + b * m;
        }
    }

    /// Décision (niveau au centroïde local le plus proche) et indice de niveau continu.
    pub fn decide(&self, ch: usize, cx: u32, cy: u32, y: f32) -> (u16, f32) {
        let mut cbuf = [0f32; 256];
        let cent = &mut cbuf[..self.levels.min(256)];
        self.centroids(ch, cx, cy, cent);
        decide_with(cent, y)
    }

    /// Nombre de niveaux.
    pub fn levels(&self) -> usize {
        self.levels
    }

    /// Nombre de canaux.
    pub fn channels(&self) -> usize {
        self.nch
    }
}

/// Décision au centroïde le plus proche parmi `cent`, et valeur souple (indice continu).
pub fn decide_with(cent: &[f32], y: f32) -> (u16, f32) {
    let mut best = 0usize;
    let mut bd = f32::INFINITY;
    for (l, &c) in cent.iter().enumerate() {
        let d = (y - c).abs();
        if d < bd {
            bd = d;
            best = l;
        }
    }
    let n = cent.len();
    if n < 2 {
        return (best as u16, best as f32);
    }
    let monotone = cent.windows(2).all(|w| w[1] > w[0]);
    if !monotone {
        return (best as u16, best as f32);
    }
    // Segment contenant y (extrapolation aux extrémités).
    let seg = match cent.iter().position(|&c| c > y) {
        Some(0) => 0,
        Some(i) => i - 1,
        None => n - 2,
    };
    let (c0, c1) = (cent[seg], cent[seg + 1]);
    let soft = seg as f32 + (y - c0) / (c1 - c0);
    (best as u16, soft)
}

/// Complète les centroïdes manquants (NaN) par interpolation linéaire entre voisins connus,
/// puis extrapolation constante aux bords.
fn fill_missing(v: &mut [f32]) {
    let known: Vec<usize> = (0..v.len()).filter(|&i| v[i].is_finite()).collect();
    if known.is_empty() {
        let n = v.len().max(2) as f32;
        for (i, x) in v.iter_mut().enumerate() {
            *x = 255.0 * i as f32 / (n - 1.0);
        }
        return;
    }
    for i in 0..v.len() {
        if v[i].is_finite() {
            continue;
        }
        let lo = known.iter().rev().find(|&&k| k < i).copied();
        let hi = known.iter().find(|&&k| k > i).copied();
        v[i] = match (lo, hi) {
            (Some(a), Some(b)) => v[a] + (v[b] - v[a]) * (i - a) as f32 / (b - a) as f32,
            (Some(a), None) => v[a],
            (None, Some(b)) => v[b],
            (None, None) => 0.0,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{CellGrid, Rect};

    #[test]
    fn soft_values_and_decisions() {
        let c = [10.0, 50.0, 90.0, 200.0];
        assert_eq!(decide_with(&c, 12.0).0, 0);
        assert_eq!(decide_with(&c, 140.0).0, 2);
        assert_eq!(decide_with(&c, 150.0).0, 3);
        assert!((decide_with(&c, 70.0).1 - 1.5).abs() < 1e-6);
        assert!((decide_with(&c, 0.0).1 + 0.25).abs() < 1e-6);
        assert!((decide_with(&c, 255.0).1 - 3.5).abs() < 1e-6);
    }

    #[test]
    fn local_affine_tracks_vignetting() {
        let grid = CellGrid::new(Rect::new(0, 0, 800, 400), 2, 1, 4).unwrap();
        let ideal = [20.0f32, 90.0, 160.0, 230.0];
        let gain = |cx: u32| 0.6 + 0.4 * cx as f32 / grid.cols as f32;
        let mut pilots = Vec::new();
        for i in 0..grid.pilot_count() as u32 {
            let (cx, cy) = grid.pilot_origin(i);
            let level = (i % 4) as u16;
            pilots.push(PilotObs {
                cx,
                cy,
                ch: 0,
                level,
                value: ideal[level as usize] * gain(cx),
            });
        }
        let eq = Equalizer::fit(&grid, 1, 4, &pilots, None, EqMode::Local);
        let glob = Equalizer::fit(&grid, 1, 4, &pilots, None, EqMode::Global);
        let mut errs = (0, 0);
        for cx in (0..grid.cols).step_by(7) {
            for l in 0..4u16 {
                let y = ideal[l as usize] * gain(cx);
                errs.0 += u32::from(eq.decide(0, cx, 10, y).0 != l);
                errs.1 += u32::from(glob.decide(0, cx, 10, y).0 != l);
            }
        }
        assert_eq!(errs.0, 0, "égalisation locale");
        assert!(
            errs.1 > 0,
            "le global seul doit échouer sous fort vignettage"
        );
    }
}
