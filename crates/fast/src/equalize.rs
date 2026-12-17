//! Égalisation locale par pilotes (`research/lab/docs/FORMAT.md` §5.3), portée de
//! `research/lab/crates/vq-lab-core/src/equalize.rs` (mode `local`, luma seule).
//!
//! Valeur observée d'une cellule émise au niveau `l` : `a(x, y) + b(x, y) · μ_l`, `μ_l` =
//! moyenne des pilotes de niveau `l` dans l'observation, `(a, b)` ajustés par moindres carrés
//! sur les pilotes des 3 × 3 tuiles voisines (tuiles de 6 × 6 pilotes), interpolés
//! bilinéairement. Valeur souple = indice de niveau continu (interpolation linéaire par morceaux
//! entre centroïdes locaux) : pour le binaire, ≈ 0 pour un noir, ≈ 1 pour un blanc.

use crate::layout::CellGrid;

/// Observation d'un pilote (valeur de niveau connue par le format).
#[derive(Clone, Copy, Debug)]
pub struct PilotObs {
    /// Colonne.
    pub cx: u32,
    /// Rangée.
    pub cy: u32,
    /// Niveau émis.
    pub level: u16,
    /// Valeur observée (codes caméra).
    pub value: f32,
}

/// Égaliseur ajusté pour une observation (un état dans une image).
#[derive(Clone, Debug)]
pub struct Equalizer {
    levels: usize,
    global: Vec<f32>,
    tile_cells: u32,
    tcols: u32,
    trows: u32,
    ab: Vec<[f32; 2]>,
    /// Pilotes utilisés.
    pub pilots_used: usize,
}

impl Equalizer {
    /// Ajuste l'égaliseur ; `ramp` = centroïdes lus sur la rampe (repli des niveaux sans pilote).
    pub fn fit(grid: &CellGrid, levels: usize, pilots: &[PilotObs], ramp: &[f32]) -> Equalizer {
        let mut sum = vec![0f64; levels];
        let mut cnt = vec![0u32; levels];
        for p in pilots {
            let l = usize::from(p.level);
            if l < levels && p.value.is_finite() {
                sum[l] += f64::from(p.value);
                cnt[l] += 1;
            }
        }
        let mut global = vec![f32::NAN; levels];
        for l in 0..levels {
            if cnt[l] > 0 {
                global[l] = (sum[l] / f64::from(cnt[l])) as f32;
            } else if let Some(v) = ramp.get(l) {
                global[l] = *v;
            }
        }
        fill_missing(&mut global);
        let tile_cells = (grid.pilot_spacing.max(1) * 6).max(8);
        let tcols = grid.cols.div_ceil(tile_cells).max(1);
        let trows = grid.rows.div_ceil(tile_cells).max(1);
        let mut ab = vec![[0f32, 1f32]; (tcols * trows) as usize];
        let mut used = 0usize;
        if !pilots.is_empty() {
            let mut acc = vec![[0f64; 5]; (tcols * trows) as usize];
            for p in pilots {
                let l = usize::from(p.level);
                if l >= levels || !p.value.is_finite() {
                    continue;
                }
                let x = f64::from(global[l]);
                if !x.is_finite() {
                    continue;
                }
                let t = ((p.cy / tile_cells).min(trows - 1) * tcols
                    + (p.cx / tile_cells).min(tcols - 1)) as usize;
                let a = &mut acc[t];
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
                    let mut s = [0f64; 5];
                    for ny in ty.saturating_sub(1)..(ty + 2).min(trows) {
                        for nx in tx.saturating_sub(1)..(tx + 2).min(tcols) {
                            let a = &acc[(ny * tcols + nx) as usize];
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
                            ab[(ty * tcols + tx) as usize] = [a as f32, b as f32];
                        }
                    }
                }
            }
        }
        Equalizer {
            levels,
            global,
            tile_cells,
            tcols,
            trows,
            ab,
            pilots_used: pilots.len().max(used),
        }
    }

    fn local_ab(&self, cx: u32, cy: u32) -> (f32, f32) {
        let t = self.tile_cells as f32;
        let fx = ((cx as f32 + 0.5) / t - 0.5).clamp(0.0, (self.tcols - 1) as f32);
        let fy = ((cy as f32 + 0.5) / t - 0.5).clamp(0.0, (self.trows - 1) as f32);
        let (x0, y0) = (fx.floor() as u32, fy.floor() as u32);
        let (x1, y1) = ((x0 + 1).min(self.tcols - 1), (y0 + 1).min(self.trows - 1));
        let (ax, ay) = (fx - x0 as f32, fy - y0 as f32);
        let g = |x: u32, y: u32| self.ab[(y * self.tcols + x) as usize];
        let (p00, p10, p01, p11) = (g(x0, y0), g(x1, y0), g(x0, y1), g(x1, y1));
        let lerp = |k: usize| {
            let top = p00[k] + (p10[k] - p00[k]) * ax;
            let bot = p01[k] + (p11[k] - p01[k]) * ax;
            top + (bot - top) * ay
        };
        (lerp(0), lerp(1))
    }

    /// Interpolation des coefficients le long d'un axe : (tuile basse, tuile haute, poids),
    /// calculée exactement comme dans [`Self::local_ab`].
    fn axis(&self, c: u32, n: u32) -> (u32, u32, f32) {
        let t = self.tile_cells as f32;
        let f = ((c as f32 + 0.5) / t - 0.5).clamp(0.0, (n - 1) as f32);
        let lo = f.floor() as u32;
        (lo, (lo + 1).min(n - 1), f - lo as f32)
    }

    /// Valeurs souples d'une rangée `cy` de cellules, exactement celles de
    /// [`Self::decide`]`(cx, cy, y).1` (mêmes opérations dans le même ordre ; tables par
    /// colonne et par rangée au lieu d'un recalcul par cellule) : `dst[k]` reçoit la valeur de
    /// la k-ième cellule de `values` (valeurs observées de la rangée, NaN : non observée) dont
    /// `keep(cx)` est vrai ; une cellule non observée laisse `dst[k]` inchangé. `cols` = table de
    /// [`Self::column_table`].
    pub fn soft_row(
        &self,
        cy: u32,
        values: &[f32],
        cols: &[(u32, u32, f32)],
        keep: impl Fn(u32) -> bool,
        dst: &mut [f32],
    ) {
        let (y0, y1, ay) = self.axis(cy, self.trows);
        let mut k = 0usize;
        for (cx, (&v, &(x0, x1, ax))) in values.iter().zip(cols).enumerate() {
            let cx = cx as u32;
            if !keep(cx) {
                continue;
            }
            if v.is_finite() {
                let g = |x: u32, y: u32| self.ab[(y * self.tcols + x) as usize];
                let (p00, p10, p01, p11) = (g(x0, y0), g(x1, y0), g(x0, y1), g(x1, y1));
                let lerp = |i: usize| {
                    let top = p00[i] + (p10[i] - p00[i]) * ax;
                    let bot = p01[i] + (p11[i] - p01[i]) * ax;
                    top + (bot - top) * ay
                };
                let (a, b) = (lerp(0), lerp(1));
                dst[k] = if self.levels == 2 {
                    let (c0, c1) = (a + b * self.global[0], a + b * self.global[1]);
                    if c1 > c0 {
                        // `decide_with` à deux niveaux croissants : segment 0 quel que soit `y`.
                        0.0 + (v - c0) / (c1 - c0)
                    } else {
                        decide_with(&[c0, c1], v).1
                    }
                } else {
                    let mut cbuf = [0f32; 256];
                    let cent = &mut cbuf[..self.levels.min(256)];
                    for (o, &m) in cent.iter_mut().zip(&self.global) {
                        *o = a + b * m;
                    }
                    decide_with(cent, v).1
                };
            }
            k += 1;
        }
    }

    /// Table par colonne `cx < cols` de [`Self::soft_row`].
    pub fn column_table(&self, cols: u32) -> Vec<(u32, u32, f32)> {
        (0..cols).map(|cx| self.axis(cx, self.tcols)).collect()
    }

    /// Niveau décidé et valeur souple de la valeur `y` observée en `(cx, cy)`.
    pub fn decide(&self, cx: u32, cy: u32, y: f32) -> (u16, f32) {
        let (a, b) = self.local_ab(cx, cy);
        // Binaire (FF1) et petites constellations : tampon court (le tampon de 256 cases mis à
        // zéro à chaque cellule coûtait ≈ 1 Kio écrit par cellule ; mêmes valeurs).
        if self.levels <= 8 {
            let mut cbuf = [0f32; 8];
            let cent = &mut cbuf[..self.levels];
            for (o, &m) in cent.iter_mut().zip(&self.global) {
                *o = a + b * m;
            }
            return decide_with(cent, y);
        }
        let mut cbuf = [0f32; 256];
        let cent = &mut cbuf[..self.levels.min(256)];
        for (o, &m) in cent.iter_mut().zip(&self.global) {
            *o = a + b * m;
        }
        decide_with(cent, y)
    }
}

/// Décision au centroïde le plus proche et valeur souple (indice continu).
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
    if n < 2 || !cent.windows(2).all(|w| w[1] > w[0]) {
        return (best as u16, best as f32);
    }
    let seg = match cent.iter().position(|&c| c > y) {
        Some(0) => 0,
        Some(i) => i - 1,
        None => n - 2,
    };
    let (c0, c1) = (cent[seg], cent[seg + 1]);
    (best as u16, seg as f32 + (y - c0) / (c1 - c0))
}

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
    use crate::layout::Rect;

    #[test]
    fn soft_values_and_vignetting() {
        let c = [10.0, 50.0, 90.0, 200.0];
        assert_eq!(decide_with(&c, 150.0).0, 3);
        assert!((decide_with(&c, 70.0).1 - 1.5).abs() < 1e-6);
        assert!((decide_with(&c, 0.0).1 + 0.25).abs() < 1e-6);
        let grid = CellGrid::new(Rect::new(0, 0, 800, 400), 2, 4).unwrap();
        let ideal = [20.0f32, 230.0];
        let gain = |cx: u32| 0.6 + 0.4 * cx as f32 / grid.cols as f32;
        let pilots: Vec<PilotObs> = (0..grid.pilot_count() as u32)
            .map(|i| {
                let (cx, cy) = grid.pilot_cell(i);
                let level = (i % 2) as u16;
                PilotObs {
                    cx,
                    cy,
                    level,
                    value: ideal[level as usize] * gain(cx),
                }
            })
            .collect();
        let eq = Equalizer::fit(&grid, 2, &pilots, &[]);
        for cx in (0..grid.cols).step_by(7) {
            for l in 0..2u16 {
                let (d, s) = eq.decide(cx, 10, ideal[l as usize] * gain(cx));
                assert_eq!(d, l);
                assert!((s - f32::from(l)).abs() < 0.05, "{cx} {l} {s}");
            }
        }
    }
}
