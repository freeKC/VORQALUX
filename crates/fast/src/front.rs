//! Front géométrique de réception (`lab/docs/FORMAT.md` §8), porté par copie adaptée de
//! `lab/crates/vq-lab-core/src/frontend.rs` (marqueurs, homographie, bandeaux, règles, recalage,
//! échantillonnage) et du traitement par image de `analyze.rs` (`Analyzer::process`,
//! `process_group`), réduit au binaire dense en luma.
//!
//! Repère continu : le pixel capteur `(i, j)` couvre `[i, i+1) × [j, j+1)` (convention de
//! `vq_phy::sample`) ; idem pour l'écran.
//!
//! Ce module ne reçoit JAMAIS de bits de données : seulement l'image, la géométrie publique de
//! la trame et les niveaux des pilotes (connus par le format, [`crate::labgen`]).

use std::collections::BTreeMap;
use std::time::Instant;

use vq_phy::detect::{Detector, MarkerDetection};
use vq_phy::homography::Homography;
use vq_phy::sample::LumaView;

use crate::equalize::{Equalizer, PilotObs};
pub use crate::ff1::track::TrackingOptions;
use crate::header::{decode_bits, LabHeader, HEADER_BITS, LAB_FRAME_VERSION};
use crate::labgen;
use crate::layout::{CellGrid, FrameLayout, HEADER_COLS, RULER_BITS, RULER_STRIPES};
use crate::schedule::{previous_reference, resolve_code, temporal_order, CycleSchedule};

/// Image capteur (plan Y seul).
#[derive(Clone, Copy)]
pub struct Sensor<'a> {
    luma: &'a [u8],
    w: usize,
    h: usize,
}

impl<'a> Sensor<'a> {
    /// Image `w × h` sans bourrage ; `None` si le tampon est trop court, si une dimension est
    /// inférieure à 2 ou si `w × h` déborde (relecture L1b : la multiplication non vérifiée
    /// paniquait en profil de mise au point et débordait en silence en profil optimisé).
    pub fn new(luma: &'a [u8], w: usize, h: usize) -> Option<Sensor<'a>> {
        let n = w.checked_mul(h)?;
        (luma.len() >= n && w >= 2 && h >= 2).then_some(Sensor { luma, w, h })
    }

    /// Vue `vq_phy`.
    pub fn view(&self) -> LumaView<'a> {
        LumaView::new(self.luma, self.w, self.h, self.w).expect("dimensions vérifiées")
    }

    /// Luma interpolée bilinéairement au point continu `(x, y)`.
    #[inline]
    pub fn y(&self, x: f64, y: f64) -> Option<f32> {
        let (w, h) = (self.w, self.h);
        let fx = x - 0.5;
        let fy = y - 0.5;
        if !(fx > -0.5 && fy > -0.5 && fx < w as f64 - 0.5 && fy < h as f64 - 0.5) {
            return None;
        }
        let x0 = fx.floor();
        let y0 = fy.floor();
        let ax = (fx - x0) as f32;
        let ay = (fy - y0) as f32;
        let xi = (x0 as isize).clamp(0, w as isize - 1) as usize;
        let yi = (y0 as isize).clamp(0, h as isize - 1) as usize;
        let xj = (xi + 1).min(w - 1);
        let yj = (yi + 1).min(h - 1);
        let at = |x: usize, y: usize| f32::from(self.luma[y * w + x]);
        let top = at(xi, yi) + (at(xj, yi) - at(xi, yi)) * ax;
        let bot = at(xi, yj) + (at(xj, yj) - at(xi, yj)) * ax;
        Some(top + (bot - top) * ay)
    }
}

/// Homographie écran → capteur d'une image.
#[derive(Clone, Copy, Debug)]
pub struct FrameGeometry {
    /// Homographie.
    pub h: Homography,
    /// Résidu RMS sur les coins (pixels capteur).
    pub rms_px: f64,
    /// Marqueurs trouvés (bit `id`).
    pub markers: u8,
    /// Pixels capteur par pixel écran au centre de la zone de données.
    pub scale: f64,
}

impl FrameGeometry {
    /// Projette un point écran.
    #[inline]
    pub fn map(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        self.h.apply(x, y)
    }
}

/// Localisation des marqueurs 0..3 et homographie (≥ 3 marqueurs).
#[derive(Default)]
pub struct Locator {
    det: Detector,
    found: Vec<MarkerDetection>,
}

impl Locator {
    /// Localise l'écran.
    pub fn locate(&mut self, sensor: &Sensor<'_>, layout: &FrameLayout) -> Option<FrameGeometry> {
        let best = self.detect(sensor);
        Self::fit(&best, layout)
    }

    /// Détecte les marqueurs 0..3 (détection normale, puis permissive si l'un manque) ; le
    /// meilleur candidat de chaque identifiant (distance de Hamming, puis taille).
    pub fn detect(&mut self, sensor: &Sensor<'_>) -> [Option<MarkerDetection>; 4] {
        let view = sensor.view();
        let decim = if sensor.w >= 2560 { 2 } else { 1 };
        self.found.clear();
        self.det.detect(&view, None, decim, false, &mut self.found);
        let mut best = self.pick();
        if best.iter().filter(|b| b.is_some()).count() < 4 {
            self.det
                .detect_permissive(&view, None, decim, false, &mut self.found);
            best = self.pick();
        }
        best
    }

    /// Toutes les détections du dernier appel à [`Self::detect`] (identifiants quelconques,
    /// doublons compris), pour une sélection plus stricte que celle du labo (FF1).
    pub fn candidates(&self) -> &[MarkerDetection] {
        &self.found
    }

    /// Homographie écran → capteur de la géométrie `layout` sur les marqueurs `best` (au moins
    /// trois).
    pub fn fit(best: &[Option<MarkerDetection>; 4], layout: &FrameLayout) -> Option<FrameGeometry> {
        let mut src = Vec::with_capacity(16);
        let mut dst = Vec::with_capacity(16);
        let mut mask = 0u8;
        for (id, m) in best.iter().enumerate() {
            if let Some(m) = m {
                mask |= 1 << id;
                let sc = layout.marker_corners(id);
                for k in 0..4 {
                    src.push(sc[k]);
                    dst.push(m.corners[k]);
                }
            }
        }
        if mask.count_ones() < 3 {
            return None;
        }
        let fit = Homography::fit(&src, &dst).ok()?;
        let cx = f64::from(layout.data.x0 + layout.data.x1) / 2.0;
        let cy = f64::from(layout.data.y0 + layout.data.y1) / 2.0;
        let j = fit.h.jacobian(cx, cy)?;
        let scale = (j[0][0] * j[1][1] - j[0][1] * j[1][0]).abs().sqrt();
        if !(scale.is_finite() && scale > 0.01) {
            return None;
        }
        Some(FrameGeometry {
            h: fit.h,
            rms_px: fit.rms_px,
            markers: mask,
            scale,
        })
    }

    fn pick(&self) -> [Option<MarkerDetection>; 4] {
        let mut best: [Option<MarkerDetection>; 4] = [None; 4];
        for m in &self.found {
            if m.id >= 4 {
                continue;
            }
            let better = match &best[m.id] {
                None => true,
                Some(b) => (m.hamming, -(m.side_px() as i64)) < (b.hamming, -(b.side_px() as i64)),
            };
            if better {
                best[m.id] = Some(*m);
            }
        }
        best
    }
}

/// Seuil à deux classes (k-moyennes 1D) : (seuil, moyenne basse, moyenne haute).
pub fn two_means(v: &[f32]) -> (f32, f32, f32) {
    let (mut lo, mut hi) = v
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), &x| {
            (a.min(x), b.max(x))
        });
    for _ in 0..16 {
        let t = (lo + hi) / 2.0;
        let (mut s0, mut n0, mut s1, mut n1) = (0f32, 0u32, 0f32, 0u32);
        for &x in v {
            if x < t {
                s0 += x;
                n0 += 1;
            } else {
                s1 += x;
                n1 += 1;
            }
        }
        if n0 == 0 || n1 == 0 {
            break;
        }
        lo = s0 / n0 as f32;
        hi = s1 / n1 as f32;
    }
    ((lo + hi) / 2.0, lo, hi)
}

/// Lit le bandeau `band` (0 = haut, 1 = bas) ; `None` si illisible.
pub fn read_header(
    sensor: &Sensor<'_>,
    geo: &FrameGeometry,
    layout: &FrameLayout,
    band: usize,
) -> Option<LabHeader> {
    decode_bits(&read_header_bits(sensor, geo, layout, band)?)
}

/// Décisions des 256 cellules du bandeau `band` (0 = haut, 1 = bas) de `layout` ; `None` si une
/// cellule est hors de l'image ou si le contraste manque.
pub fn read_header_bits(
    sensor: &Sensor<'_>,
    geo: &FrameGeometry,
    layout: &FrameLayout,
    band: usize,
) -> Option<Vec<bool>> {
    let r = layout.header[band];
    read_band_bits(
        sensor,
        &|x, y| geo.map(x, y),
        f64::from(r.x0),
        f64::from(r.y0),
        f64::from(layout.module),
    )
}

/// Décisions des 64 × 4 cellules d'un bandeau dont le coin haut-gauche est `(x0, y0)` et la
/// cellule de côté `m`, dans le repère que `map` projette sur le capteur (`FORMAT.md` §4.1 :
/// moyenne de 3 × 3 points à ±0,2 M, seuil à deux classes). Sert aussi à l'amorçage FF1, où le
/// repère est en modules (écran encore inconnu).
pub fn read_band_bits(
    sensor: &Sensor<'_>,
    map: &dyn Fn(f64, f64) -> Option<(f64, f64)>,
    x0: f64,
    y0: f64,
    m: f64,
) -> Option<Vec<bool>> {
    let mut vals = Vec::with_capacity(HEADER_BITS);
    for i in 0..HEADER_BITS as u32 {
        let (x, y) = (
            x0 + (f64::from(i % HEADER_COLS) + 0.5) * m,
            y0 + (f64::from(i / HEADER_COLS) + 0.5) * m,
        );
        let mut s = 0f32;
        let mut n = 0u32;
        for dy in [-0.2, 0.0, 0.2] {
            for dx in [-0.2, 0.0, 0.2] {
                if let Some(val) = map(x + dx * m, y + dy * m).and_then(|(u, v)| sensor.y(u, v)) {
                    s += val;
                    n += 1;
                }
            }
        }
        if n == 0 {
            return None;
        }
        vals.push(s / n as f32);
    }
    let (t, lo, hi) = two_means(&vals);
    if hi - lo < 8.0 {
        return None;
    }
    Some(vals.iter().map(|&v| v >= t).collect())
}

/// Échantillon de règle : une rangée d'écran, deux côtés.
#[derive(Clone, Copy, Debug, Default)]
pub struct RulerSample {
    /// Ordonnée écran.
    pub y: f64,
    /// Par côté : (code de Gray lu, pureté).
    pub side: [Option<(u8, f32)>; 2],
}

/// Tolérance de modèle sur un gain de bit de transition emprunté (voir le labo).
pub const BORROWED_GAIN_TOLERANCE: f32 = 0.9;

/// Mémoire des gains relatifs de règle d'une image à l'autre.
#[derive(Clone, Debug, Default)]
pub struct RulerGains {
    ratio: [[[Option<f32>; 9]; RULER_BITS as usize]; 2],
    pool: [[Option<f32>; 9]; 2],
}

fn median_f32(v: &mut [f32]) -> f32 {
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

fn median_f64(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

#[derive(Clone, Copy, Debug)]
struct RowBits {
    d: [f32; RULER_BITS as usize],
    code: u8,
    stable: u8,
    cfg: [u8; RULER_BITS as usize],
}

impl RowBits {
    fn new(d: [f32; RULER_BITS as usize]) -> RowBits {
        let nb = RULER_BITS as usize;
        let mut code = 0u8;
        for (i, &di) in d.iter().enumerate() {
            if di > 0.0 {
                code |= 1 << (nb - 1 - i);
            }
        }
        let n = labgen::gray_inverse(u32::from(code));
        let flips = (u32::from(code) ^ labgen::gray((n + 63) % 64))
            | (u32::from(code) ^ labgen::gray((n + 1) % 64));
        let mut stable = 0u8;
        let bit = |i: usize| (code >> (nb - 1 - i)) & 1 == 1;
        let mut cfg = [0u8; RULER_BITS as usize];
        for (i, c) in cfg.iter_mut().enumerate() {
            if (flips >> (nb - 1 - i)) & 1 == 0 {
                stable |= 1 << i;
            }
            let left = if i == 0 {
                2
            } else {
                u8::from(!bit(i - 1) != bit(i))
            };
            let right = if i + 1 == nb {
                2
            } else {
                u8::from(bit(i + 1) != !bit(i))
            };
            *c = 3 * left.min(right) + left.max(right);
        }
        RowBits {
            d,
            code,
            stable,
            cfg,
        }
    }

    fn purity(&self, g: &[f32], noise: f32) -> f32 {
        let nb = RULER_BITS as usize;
        let mut rel: Vec<f32> = (0..nb)
            .filter(|&i| self.stable >> i & 1 == 1)
            .map(|i| self.d[i].abs() / g[i])
            .collect();
        let scale = if rel.is_empty() {
            1.0
        } else {
            median_f32(&mut rel).max(0.3)
        };
        let sc = noise.max(0.0) / 2.0;
        let mut transitions = 0f32;
        let mut worst_stable = 0f32;
        for i in 0..nb {
            let s = (self.d[i] / (g[i] * scale)).clamp(-1.0, 1.0);
            let c = (1.0 - s.abs()) / 2.0;
            if self.stable >> i & 1 == 1 {
                worst_stable = worst_stable.max(c);
            } else {
                transitions += (c - sc).max(0.0);
            }
        }
        (1.0 - transitions - (worst_stable - 1.6 * sc).max(0.0)).clamp(0.0, 1.0)
    }
}

/// Lit les règles aux ordonnées écran `ys` en tenant à jour `memory` (`FORMAT.md` §4.2).
pub fn read_rulers(
    sensor: &Sensor<'_>,
    geo: &FrameGeometry,
    layout: &FrameLayout,
    ys: &[f64],
    memory: &mut RulerGains,
) -> Vec<RulerSample> {
    let (s, _) = layout.ruler_stripe();
    let half = f64::from(s) / 8.0;
    let raw: Vec<[Option<[f32; RULER_BITS as usize]>; 2]> = crate::par::map_collect(ys, |&y| {
        let mut out = [None; 2];
        for (side, o) in out.iter_mut().enumerate() {
            let mut vals = [0f32; RULER_STRIPES as usize];
            let mut ok = true;
            for (k, v) in vals.iter_mut().enumerate() {
                let x = layout.ruler_stripe_center(side, k as u32);
                let mut acc = 0f32;
                for dx in [-half, 0.0, half] {
                    match geo.map(x + dx, y).and_then(|(u, v)| sensor.y(u, v)) {
                        Some(val) => acc += val,
                        None => ok = false,
                    }
                }
                *v = acc / 3.0;
            }
            if ok {
                let mut d = [0f32; RULER_BITS as usize];
                for (i, di) in d.iter_mut().enumerate() {
                    *di = vals[2 * i] - vals[2 * i + 1];
                }
                *o = Some(d);
            }
        }
        out
    });
    let nb = RULER_BITS as usize;
    let pre: Vec<[Option<(RowBits, f32)>; 2]> = raw
        .iter()
        .map(|r| {
            r.map(|side| {
                side.and_then(|d| {
                    let rb = RowBits::new(d);
                    let mut st: Vec<f32> = (0..nb)
                        .filter(|&i| rb.stable >> i & 1 == 1)
                        .map(|i| d[i].abs())
                        .collect();
                    let a = median_f32(&mut st);
                    (a > 8.0).then_some((rb, a))
                })
            })
        })
        .collect();
    type BitTable = [[f32; 9]; RULER_BITS as usize];
    let mut bit_cfg: [BitTable; 2] = [[[f32::NAN; 9]; RULER_BITS as usize]; 2];
    let mut bit_any = [[f32::NAN; RULER_BITS as usize]; 2];
    let mut cfg_pool = [[f32::NAN; 9]; 2];
    let mut gain_own = [[f32::NAN; RULER_BITS as usize]; 2];
    let med8 = |m: &mut Vec<f32>| {
        if m.len() >= 8 {
            median_f32(m)
        } else {
            f32::NAN
        }
    };
    for side in 0..2 {
        let mut by_bit_cfg: Vec<Vec<Vec<f32>>> = vec![vec![Vec::new(); 9]; nb];
        let mut per_bit: Vec<Vec<f32>> = vec![Vec::new(); nb];
        for (rb, a) in pre.iter().filter_map(|r| r[side].as_ref()) {
            for i in 0..nb {
                let n = rb.d[i].abs() / a;
                per_bit[i].push(n);
                if rb.stable >> i & 1 == 1 {
                    by_bit_cfg[i][usize::from(rb.cfg[i])].push(n);
                }
            }
        }
        for (i, m) in per_bit.iter_mut().enumerate() {
            if !m.is_empty() {
                m.sort_by(|a, b| a.total_cmp(b));
                gain_own[side][i] = median_f32(m);
            }
        }
        for cfg in 0..9 {
            let mut pool: Vec<f32> = by_bit_cfg
                .iter()
                .flat_map(|b| b[cfg].iter())
                .copied()
                .collect();
            let g = med8(&mut pool);
            cfg_pool[side][cfg] = g;
            if g.is_finite() {
                let slot = &mut memory.pool[side][cfg];
                *slot = Some(slot.map_or(g, |old| 0.8 * old + 0.2 * g));
            }
        }
        for i in 0..nb {
            let mut any: Vec<f32> = by_bit_cfg[i].iter().flatten().copied().collect();
            bit_any[side][i] = med8(&mut any);
            for cfg in 0..9 {
                let g = med8(&mut by_bit_cfg[i][cfg]);
                bit_cfg[side][i][cfg] = g;
                if g.is_finite() {
                    let slot = &mut memory.ratio[side][i][cfg];
                    *slot = Some(slot.map_or(g, |old| 0.8 * old + 0.2 * g));
                }
            }
        }
    }
    let first = |c: &[f32]| c.iter().copied().find(|g| g.is_finite());
    let gains: Vec<[Option<[f32; RULER_BITS as usize]>; 2]> = pre
        .iter()
        .map(|r| {
            let mut out = [None; 2];
            for (side, o) in out.iter_mut().enumerate() {
                let Some((rb, a)) = &r[side] else { continue };
                let mut g = [0f32; RULER_BITS as usize];
                for (i, gi) in g.iter_mut().enumerate() {
                    let cfg = usize::from(rb.cfg[i]);
                    let own = gain_own[side][i];
                    let rel = if rb.stable >> i & 1 == 1 {
                        first(&[bit_cfg[side][i][cfg], bit_any[side][i], own]).unwrap_or(1.0)
                    } else {
                        let pure = first(&[
                            bit_cfg[side][i][cfg],
                            memory.ratio[side][i][cfg].unwrap_or(f32::NAN),
                            cfg_pool[side][cfg],
                            memory.pool[side][cfg].unwrap_or(f32::NAN),
                            1.0,
                        ])
                        .unwrap_or(1.0);
                        let b = BORROWED_GAIN_TOLERANCE * pure;
                        if own.is_finite() {
                            b.max(own)
                        } else {
                            b
                        }
                    };
                    *gi = rel * a;
                }
                *o = Some(g);
            }
            out
        })
        .collect();
    let mut noise = [0f32; 2];
    for (side, nz) in noise.iter_mut().enumerate() {
        let mut dev = Vec::new();
        for (r, g) in pre.iter().zip(&gains) {
            let (Some((rb, _)), Some(g)) = (&r[side], &g[side]) else {
                continue;
            };
            let mut rel: Vec<f32> = (0..nb)
                .filter(|&i| rb.stable >> i & 1 == 1)
                .map(|i| rb.d[i].abs() / g[i])
                .collect();
            let m = median_f32(&mut rel);
            dev.extend(rel.iter().map(|x| (x / m - 1.0).abs()));
        }
        if dev.len() >= 16 {
            *nz = 1.4826 * median_f32(&mut dev);
        }
    }
    ys.iter()
        .zip(pre.iter().zip(&gains))
        .map(|(&y, (r, gr))| {
            let mut sample = RulerSample {
                y,
                ..Default::default()
            };
            for side in 0..2 {
                let (Some((rb, _)), Some(g)) = (&r[side], &gr[side]) else {
                    continue;
                };
                sample.side[side] = Some((rb.code, rb.purity(g, noise[side])));
            }
            sample
        })
        .collect()
}

/// Champ de décalages écran (dx, dy) par tuile, interpolé bilinéairement.
#[derive(Clone, Debug)]
pub struct OffsetField {
    x0: f64,
    y0: f64,
    tile: f64,
    /// Colonnes de tuiles.
    pub tcols: usize,
    /// Rangées de tuiles.
    pub trows: usize,
    /// Décalage par tuile (pixels écran).
    pub d: Vec<(f32, f32)>,
    /// Score de corrélation par tuile (NaN si non estimée).
    pub score: Vec<f32>,
}

impl OffsetField {
    /// Champ nul.
    pub fn zero() -> OffsetField {
        OffsetField {
            x0: 0.0,
            y0: 0.0,
            tile: 1e9,
            tcols: 1,
            trows: 1,
            d: vec![(0.0, 0.0)],
            score: vec![f32::NAN],
        }
    }

    /// Décalage au point écran `(x, y)`.
    #[inline]
    pub fn at(&self, x: f64, y: f64) -> (f64, f64) {
        if self.d.len() == 1 {
            let (a, b) = self.d[0];
            return (f64::from(a), f64::from(b));
        }
        let fx = ((x - self.x0) / self.tile - 0.5).clamp(0.0, (self.tcols - 1) as f64);
        let fy = ((y - self.y0) / self.tile - 0.5).clamp(0.0, (self.trows - 1) as f64);
        let (i0, j0) = (fx.floor() as usize, fy.floor() as usize);
        let (i1, j1) = ((i0 + 1).min(self.tcols - 1), (j0 + 1).min(self.trows - 1));
        let (ax, ay) = (fx - i0 as f64, fy - j0 as f64);
        let g = |i: usize, j: usize| self.d[j * self.tcols + i];
        let lerp = |a: f32, b: f32, t: f64| f64::from(a) + (f64::from(b) - f64::from(a)) * t;
        let (p00, p10, p01, p11) = (g(i0, j0), g(i1, j0), g(i0, j1), g(i1, j1));
        let tx = lerp(p00.0, p10.0, ax);
        let bx = lerp(p01.0, p11.0, ax);
        let ty = lerp(p00.1, p10.1, ax);
        let by = lerp(p01.1, p11.1, ax);
        (tx + (bx - tx) * ay, ty + (by - ty) * ay)
    }

    /// Interpolation le long d'un axe (tuile basse, tuile haute, poids) au point écran `v`
    /// d'origine `v0`, sur `n` tuiles : calcul de [`Self::at`].
    #[inline]
    fn axis(&self, v: f64, v0: f64, n: usize) -> (usize, usize, f64) {
        let f = ((v - v0) / self.tile - 0.5).clamp(0.0, (n - 1) as f64);
        let lo = f.floor() as usize;
        ((lo), (lo + 1).min(n - 1), f - lo as f64)
    }

    /// Décalage avec les interpolations par axe déjà calculées ([`Self::axis_x`],
    /// [`Self::axis_y`]) : exactement la valeur de [`Self::at`].
    #[inline]
    fn at_axes(
        &self,
        (i0, i1, ax): (usize, usize, f64),
        (j0, j1, ay): (usize, usize, f64),
    ) -> (f64, f64) {
        if self.d.len() == 1 {
            let (a, b) = self.d[0];
            return (f64::from(a), f64::from(b));
        }
        let g = |i: usize, j: usize| self.d[j * self.tcols + i];
        let lerp = |a: f32, b: f32, t: f64| f64::from(a) + (f64::from(b) - f64::from(a)) * t;
        let (p00, p10, p01, p11) = (g(i0, j0), g(i1, j0), g(i0, j1), g(i1, j1));
        let tx = lerp(p00.0, p10.0, ax);
        let bx = lerp(p01.0, p11.0, ax);
        let ty = lerp(p00.1, p10.1, ax);
        let by = lerp(p01.1, p11.1, ax);
        (tx + (bx - tx) * ay, ty + (by - ty) * ay)
    }

    /// Interpolation en abscisse au point écran `x`.
    #[inline]
    fn axis_x(&self, x: f64) -> (usize, usize, f64) {
        self.axis(x, self.x0, self.tcols)
    }

    /// Interpolation en ordonnée au point écran `y`.
    #[inline]
    fn axis_y(&self, y: f64) -> (usize, usize, f64) {
        self.axis(y, self.y0, self.trows)
    }

    /// Médiane des scores valides.
    pub fn median_score(&self) -> f64 {
        let mut v: Vec<f64> = self
            .score
            .iter()
            .filter(|s| s.is_finite())
            .map(|&s| f64::from(s))
            .collect();
        median_f64(&mut v)
    }

    /// Médiane du module des décalages (pixels écran).
    pub fn median_shift(&self) -> f64 {
        let mut v: Vec<f64> = self
            .d
            .iter()
            .map(|&(a, b)| f64::from(a).hypot(f64::from(b)))
            .collect();
        median_f64(&mut v)
    }
}

/// Référence de recalage : cellule et valeur attendue.
#[derive(Clone, Copy, Debug)]
pub struct AlignRef {
    /// Colonne.
    pub cx: u32,
    /// Rangée.
    pub cy: u32,
    /// Valeur attendue (croissante avec la luminance émise).
    pub expected: f32,
}

/// Corrélation de Pearson (référence de [`PearsonRef`], gardée pour les tests d'équivalence).
#[cfg(test)]
fn pearson(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len() as f32;
    if n < 3.0 {
        return f32::NAN;
    }
    let (ma, mb) = (a.iter().sum::<f32>() / n, b.iter().sum::<f32>() / n);
    let (mut sab, mut saa, mut sbb) = (0f32, 0f32, 0f32);
    for (x, y) in a.iter().zip(b) {
        let (dx, dy) = (x - ma, y - mb);
        sab += dx * dy;
        saa += dx * dx;
        sbb += dy * dy;
    }
    if saa <= 0.0 || sbb <= 0.0 {
        return f32::NAN;
    }
    sab / (saa * sbb).sqrt()
}

/// Projette les points écran `(xs[k] + dx, ys[k] + dy)` par `h` : `us`, `vs` reçoivent les
/// coordonnées capteur et `ws` le dénominateur, exactement comme [`Homography::apply`] (mêmes
/// opérations dans le même ordre) mais sans branche ni contrôle : l'appelant écarte les points
/// dont `w` n'est pas fini ou est quasi nul, ou dont `u`, `v` ne sont pas finis (ceux pour
/// lesquels `apply` rend `None`). Boucle simple sans branche, écrite pour être vectorisable.
#[allow(clippy::too_many_arguments)]
#[inline]
fn project_points(
    h: &Homography,
    xs: &[f64],
    ys: &[f64],
    dx: f64,
    dy: f64,
    us: &mut [f64],
    vs: &mut [f64],
    ws: &mut [f64],
) {
    let m = &h.m;
    let n = xs
        .len()
        .min(ys.len())
        .min(us.len())
        .min(vs.len())
        .min(ws.len());
    let (xs, ys) = (&xs[..n], &ys[..n]);
    let (us, vs, ws) = (&mut us[..n], &mut vs[..n], &mut ws[..n]);
    for k in 0..n {
        let (x, y) = (xs[k] + dx, ys[k] + dy);
        let w = m[2][0] * x + m[2][1] * y + m[2][2];
        ws[k] = w;
        us[k] = (m[0][0] * x + m[0][1] * y + m[0][2]) / w;
        vs[k] = (m[1][0] * x + m[1][1] * y + m[1][2]) / w;
    }
}

/// [`pearson`]`(a, b)` pour un `b` fixe et de nombreux `a` (recherche du recalage) : la moyenne
/// de `b` et la somme des carrés de ses écarts sont calculées une fois ; le reste suit
/// [`pearson`] opération par opération (mêmes valeurs au bit près, vérifié par les tests).
struct PearsonRef<'a> {
    b: &'a [f32],
    mb: f32,
    sbb: f32,
}

impl<'a> PearsonRef<'a> {
    fn new(b: &'a [f32]) -> PearsonRef<'a> {
        let n = b.len() as f32;
        let mb = b.iter().sum::<f32>() / n;
        let mut sbb = 0f32;
        for y in b {
            let dy = y - mb;
            sbb += dy * dy;
        }
        PearsonRef { b, mb, sbb }
    }

    #[inline]
    fn pearson(&self, a: &[f32]) -> f32 {
        let n = a.len() as f32;
        if n < 3.0 {
            return f32::NAN;
        }
        let (ma, mb, sbb) = (a.iter().sum::<f32>() / n, self.mb, self.sbb);
        let (mut sab, mut saa) = (0f32, 0f32);
        for (x, y) in a.iter().zip(self.b) {
            let (dx, dy) = (x - ma, y - mb);
            sab += dx * dy;
            saa += dx * dx;
        }
        if saa <= 0.0 || sbb <= 0.0 {
            return f32::NAN;
        }
        sab / (saa * sbb).sqrt()
    }
}

/// Recalage fin par tuiles de `tile_px` pixels écran sur des références (pilotes) : recherche
/// au pas d'un pixel capteur sur ±3, puis au quart de pixel ; barycentre du plateau.
pub fn register(
    sensor: &Sensor<'_>,
    geo: &FrameGeometry,
    grid: &CellGrid,
    refs: &[AlignRef],
    tile_px: f64,
    max_refs_per_tile: usize,
) -> OffsetField {
    let gx0 = f64::from(grid.x0);
    let gy0 = f64::from(grid.y0);
    let wpx = f64::from(grid.cols * grid.cell_px);
    let hpx = f64::from(grid.rows * grid.cell_px);
    let tcols = ((wpx / tile_px).ceil() as usize).max(1);
    let trows = ((hpx / tile_px).ceil() as usize).max(1);
    let mut buckets: Vec<Vec<AlignRef>> = vec![Vec::new(); tcols * trows];
    for r in refs {
        let (x, y) = grid.cell_center(r.cx, r.cy);
        let i = (((x - gx0) / tile_px) as usize).min(tcols - 1);
        let j = (((y - gy0) / tile_px) as usize).min(trows - 1);
        buckets[j * tcols + i].push(*r);
    }
    let step = 1.0 / geo.scale.max(1e-3);
    let est: Vec<(Option<(f32, f32)>, f32)> = crate::par::map_collect(&buckets, |b| {
        if b.len() < 12 {
            return (None, f32::NAN);
        }
        let stride = (b.len() / max_refs_per_tile.max(1)).max(1);
        let sel: Vec<&AlignRef> = b.iter().step_by(stride).collect();
        let expected: Vec<f32> = sel.iter().map(|r| r.expected).collect();
        // Centres des cellules de référence et termes de `pearson` propres aux valeurs
        // attendues, calculés une fois par tuile (lot L8b) : mêmes opérations dans le même ordre
        // que l'évaluation complète, donc mêmes valeurs au bit près.
        let (xs, ys): (Vec<f64>, Vec<f64>) =
            sel.iter().map(|r| grid.cell_center(r.cx, r.cy)).unzip();
        let pref = PearsonRef::new(&expected);
        let n = sel.len();
        let mut got = vec![0f32; n];
        let (mut us, mut vs, mut ws) = (vec![0f64; n], vec![0f64; n], vec![0f64; n]);
        let mut score_at = |dx: f64, dy: f64| -> f32 {
            // Projection sans branche (vectorisable), puis lecture : mêmes opérations que
            // `FrameGeometry::map` puis `Sensor::y` point par point ; un point invalide rend
            // l'évaluation NaN, comme le contrôle `any(!is_finite)` d'origine.
            project_points(&geo.h, &xs, &ys, dx, dy, &mut us, &mut vs, &mut ws);
            for (((g, &u), &v), &w) in got.iter_mut().zip(&us).zip(&vs).zip(&ws) {
                if !w.is_finite() || w.abs() < 1e-12 || !(u.is_finite() && v.is_finite()) {
                    return f32::NAN;
                }
                match sensor.y(u, v) {
                    Some(val) if val.is_finite() => *g = val,
                    _ => return f32::NAN,
                }
            }
            pref.pearson(&got)
        };
        let mut search = |cx: f64, cy: f64, n: i32, st: f64| -> (f64, f64, f32) {
            let mut pts = Vec::with_capacity(((2 * n + 1) * (2 * n + 1)) as usize);
            for j in -n..=n {
                for i in -n..=n {
                    let (dx, dy) = (cx + f64::from(i) * st, cy + f64::from(j) * st);
                    pts.push((dx, dy, score_at(dx, dy)));
                }
            }
            let max = pts
                .iter()
                .map(|p| p.2)
                .filter(|s| s.is_finite())
                .fold(f32::NEG_INFINITY, f32::max);
            if !max.is_finite() {
                return (cx, cy, f32::NAN);
            }
            let tol = 0.01 + 0.05 * (1.0 - max).max(0.0);
            let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
            for p in pts.iter().filter(|p| p.2 >= max - tol) {
                sx += p.0;
                sy += p.1;
                n += 1.0;
            }
            (sx / n, sy / n, max)
        };
        let (cx, cy, _) = search(0.0, 0.0, 3, step);
        let best = search(cx, cy, 4, step / 4.0);
        if best.2 > 0.25 {
            (Some((best.0 as f32, best.1 as f32)), best.2)
        } else {
            (None, best.2)
        }
    });
    let valid: Vec<(f32, f32)> = est.iter().filter_map(|e| e.0).collect();
    let gmed = |v: &[(f32, f32)]| -> (f32, f32) {
        if v.is_empty() {
            return (0.0, 0.0);
        }
        let mut a: Vec<f64> = v.iter().map(|p| f64::from(p.0)).collect();
        let mut b: Vec<f64> = v.iter().map(|p| f64::from(p.1)).collect();
        (median_f64(&mut a) as f32, median_f64(&mut b) as f32)
    };
    let global = gmed(&valid);
    let mut d = vec![(0f32, 0f32); tcols * trows];
    for j in 0..trows {
        for i in 0..tcols {
            let k = j * tcols + i;
            d[k] = match est[k].0 {
                Some(p) => p,
                None => {
                    let mut nb = Vec::new();
                    for jj in j.saturating_sub(1)..(j + 2).min(trows) {
                        for ii in i.saturating_sub(1)..(i + 2).min(tcols) {
                            if let Some(p) = est[jj * tcols + ii].0 {
                                nb.push(p);
                            }
                        }
                    }
                    if nb.is_empty() {
                        global
                    } else {
                        gmed(&nb)
                    }
                }
            };
        }
    }
    OffsetField {
        x0: gx0,
        y0: gy0,
        tile: tile_px,
        tcols,
        trows,
        d,
        score: est.iter().map(|e| e.1).collect(),
    }
}

/// Moyenne de la rampe (deux bandeaux) sur chacune de ses `n` plages.
pub fn read_ramp(
    sensor: &Sensor<'_>,
    geo: &FrameGeometry,
    layout: &FrameLayout,
    n: usize,
) -> Vec<Option<f32>> {
    (0..n)
        .map(|j| {
            let (mut s, mut k) = (0f64, 0u64);
            for band in 0..2 {
                let r = layout.ramp_patch(band, n as u32, j as u32);
                let (w, h) = (f64::from(r.w()), f64::from(r.h()));
                for fy in [0.3, 0.5, 0.7] {
                    for fx in [0.3, 0.4, 0.5, 0.6, 0.7] {
                        let (x, y) = (f64::from(r.x0) + fx * w, f64::from(r.y0) + fy * h);
                        if let Some(v) = geo.map(x, y).and_then(|(u, v)| sensor.y(u, v)) {
                            s += f64::from(v);
                            k += 1;
                        }
                    }
                }
            }
            (k > 0).then(|| (s / k as f64) as f32)
        })
        .collect()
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

/// Format complet d'une trame lab-frame v2 (géométrie, cycle, générateur des pilotes).
#[derive(Clone, Debug)]
pub struct LabFrameFormat {
    /// Géométrie.
    pub layout: FrameLayout,
    /// Cycle d'émission.
    pub schedule: CycleSchedule,
    /// Graine de la campagne (pilotes).
    pub seed: u64,
    /// Étiquette attendue dans les bandeaux.
    pub campaign_tag: u32,
    /// Conditions.
    pub conds: Vec<CondFormat>,
}

impl LabFrameFormat {
    /// Grille de la condition `cond`.
    pub fn grid(&self, cond: u16) -> Option<CellGrid> {
        let c = self.conds.get(usize::from(cond))?;
        CellGrid::new(self.layout.data, c.cell_px, c.pilot_spacing)
    }

    fn header_ok(&self, h: &LabHeader) -> bool {
        h.version == LAB_FRAME_VERSION
            && h.campaign_tag == self.campaign_tag
            && u32::from(h.screen_w) == self.layout.width
            && u32::from(h.screen_h) == self.layout.height
            && usize::from(h.cond) < self.conds.len()
    }
}

/// Réglages du front.
#[derive(Clone, Copy, Debug)]
pub struct FrontOptions {
    /// Pureté minimale d'une rangée propre.
    pub purity: f32,
    /// Fenêtre d'échantillonnage (fraction de cellule ; 0 = point central).
    pub window: f64,
    /// Références de recalage par tuile au plus.
    pub max_align_refs: usize,
    /// Recalage fin par pilotes (sinon homographie seule).
    pub align: bool,
    /// FF1 (lot L8a) : suivi des marqueurs par région ; désactivé par défaut (détection
    /// complète à chaque image). Sans effet sur le front du labo ([`FrontEnd`]).
    pub tracking: TrackingOptions,
    /// FF1 (ADR 0012 D6, lot L8a) : recalage amorti, champ de décalages recalculé une image
    /// démodulée sur N (1 par défaut : à chaque image). Sans effet sur [`FrontEnd`].
    pub register_every: u32,
}

impl Default for FrontOptions {
    fn default() -> Self {
        FrontOptions {
            purity: 0.95,
            window: 0.0,
            max_align_refs: 256,
            align: true,
            tracking: TrackingOptions::default(),
            register_every: 1,
        }
    }
}

/// Image à traiter.
#[derive(Clone, Copy)]
pub struct FrameInput<'a> {
    /// Rang de l'image.
    pub index: u64,
    /// Horodatage capteur (ns).
    pub ts: Option<i64>,
    /// Images perdues déclarées avant celle-ci.
    pub dropped_before: u64,
    /// Plan Y.
    pub luma: &'a [u8],
    /// Largeur.
    pub width: usize,
    /// Hauteur.
    pub height: usize,
}

/// Durées par étape (ms, horloge murale de ce fil).
#[derive(Clone, Copy, Debug, Default)]
pub struct StageTimes {
    /// Détection des marqueurs et homographie.
    pub locate_ms: f64,
    /// Bandeaux.
    pub header_ms: f64,
    /// Règles et attribution des rangées.
    pub ruler_ms: f64,
    /// Recalage par pilotes.
    pub register_ms: f64,
    /// Échantillonnage des cellules.
    pub sample_ms: f64,
    /// Égalisation et valeurs souples.
    pub equalize_ms: f64,
}

/// Observation d'un état (condition binaire) dans une image.
#[derive(Clone, Debug)]
pub struct StateObservation {
    /// Condition.
    pub cond: u16,
    /// État.
    pub state: u32,
    /// Position sur le cycle.
    pub pos: u64,
    /// Image.
    pub frame: u64,
    /// Horodatage capteur.
    pub ts: Option<i64>,
    /// Grille.
    pub grid: CellGrid,
    /// Pureté par rangée de cellules (NaN : rangée non attribuée à cet état).
    pub row_purity: Vec<f32>,
    /// Rangée propre.
    pub row_clean: Vec<bool>,
    /// Valeur souple par cellule de données (NaN : non observée).
    pub soft: Vec<f32>,
    /// Valeur souple par pilote (NaN : non observé).
    pub pilot_soft: Vec<f32>,
    /// Niveau de chaque pilote (format).
    pub pilot_level: Vec<u8>,
    /// Cellules de données observées.
    pub data_valid: u64,
    /// Score médian du recalage.
    pub align_score: f64,
    /// Décalage médian du recalage (pixels écran).
    pub align_shift: f64,
    /// Champ de recalage (dérive d'une image à l'autre).
    pub offsets: OffsetField,
    /// Type FF1 de l'état (octet \[7\] du bandeau : cellule ‖ code, révision FF1-H § 4.3) ;
    /// 0 hors FF1 (front du labo).
    pub kind: u8,
}

/// État vu dans une image (toutes conditions).
#[derive(Clone, Copy, Debug)]
pub struct GroupSummary {
    /// Condition.
    pub cond: u16,
    /// État.
    pub state: u32,
    /// Position.
    pub pos: u64,
    /// Cellules observées (binaire démodulé) ou estimation `rangées propres × colonnes`.
    pub valid: u64,
    /// Rangées de cellules propres.
    pub rows_clean: u32,
}

/// Bilan d'une image.
#[derive(Clone, Debug, Default)]
pub struct FrameOutput {
    /// Rang.
    pub index: u64,
    /// Verrouillée.
    pub locked: bool,
    /// Marqueurs.
    pub markers: u8,
    /// Résidu (pixels capteur).
    pub rms_px: f64,
    /// Échelle.
    pub scale: f64,
    /// Bandeaux haut et bas : (condition, état).
    pub headers: [Option<(u16, u32)>; 2],
    /// Bandeaux étrangers.
    pub foreign_headers: u8,
    /// Échantillons de règle lus.
    pub ruler_rows: u32,
    /// Fraction d'échantillons propres.
    pub clean_row_fraction: f64,
    /// Identité tirée de l'image précédente.
    pub identified_by_previous: bool,
    /// États vus.
    pub groups: Vec<GroupSummary>,
    /// Observations démodulées.
    pub observations: Vec<StateObservation>,
    /// Durées.
    pub times: StageTimes,
    /// Géométrie (dérive).
    pub geometry: Option<FrameGeometry>,
}

/// Front de réception d'un flux d'images (état d'une image à l'autre : mémoire des gains de
/// règle, dernière identité sûre).
pub struct FrontEnd {
    format: LabFrameFormat,
    opts: FrontOptions,
    locator: Locator,
    gains: RulerGains,
    prev: Option<(u64, u64, Option<i64>)>,
    dropped_since_prev: u64,
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

impl FrontEnd {
    /// Front pour le format `format`.
    pub fn new(format: LabFrameFormat, opts: FrontOptions) -> FrontEnd {
        FrontEnd {
            format,
            opts,
            locator: Locator::default(),
            gains: RulerGains::default(),
            prev: None,
            dropped_since_prev: 0,
        }
    }

    /// Format.
    pub fn format(&self) -> &LabFrameFormat {
        &self.format
    }

    /// Traite une image ; ne démodule que les conditions binaires pour lesquelles `want(cond)`.
    pub fn process(&mut self, input: &FrameInput<'_>, want: &dyn Fn(u16) -> bool) -> FrameOutput {
        let mut out = FrameOutput {
            index: input.index,
            ..Default::default()
        };
        self.dropped_since_prev = self.dropped_since_prev.saturating_add(input.dropped_before);
        let Some(sensor) = Sensor::new(input.luma, input.width, input.height) else {
            return out;
        };
        let layout = self.format.layout.clone();
        let t = Instant::now();
        let geo = self.locator.locate(&sensor, &layout);
        out.times.locate_ms = ms(t);
        let Some(geo) = geo else {
            return out;
        };
        out.locked = true;
        out.markers = geo.markers;
        out.rms_px = geo.rms_px;
        out.scale = geo.scale;
        out.geometry = Some(geo);
        let t = Instant::now();
        let mut hpos: [Option<u64>; 2] = [None, None];
        for band in 0..2 {
            if let Some(h) = read_header(&sensor, &geo, &layout, band) {
                if self.format.header_ok(&h) {
                    out.headers[band] = Some((h.cond, h.state));
                    hpos[band] = self.format.schedule.position(h.cond, h.state);
                } else {
                    out.foreign_headers += 1;
                }
            }
        }
        out.times.header_ms = ms(t);
        let t = Instant::now();
        let sched = &self.format.schedule;
        let mid_y = f64::from(layout.height) / 2.0;
        let prev_ref = self.prev.and_then(|(i, p, ts)| {
            let (c, _) = sched.locate(p);
            let n = sched.states.len();
            let sps = sched
                .states_per_s(c)
                .max(sched.states_per_s(((usize::from(c) + 1) % n) as u16));
            previous_reference(
                p,
                ts,
                input.ts,
                input
                    .index
                    .saturating_sub(i)
                    .saturating_add(self.dropped_since_prev),
                sps,
                sched.total,
            )
        });
        let step = (0.5 / geo.scale).floor().max(1.0);
        let mut ys = Vec::new();
        let mut y = f64::from(layout.data.y0) + 0.5;
        while y < f64::from(layout.data.y1) {
            ys.push(y);
            y += step;
        }
        let samples = read_rulers(&sensor, &geo, &layout, &ys, &mut self.gains);
        let mut used_prev = false;
        let mut row_state: Vec<Option<(u64, bool, f32)>> = Vec::with_capacity(samples.len());
        let (mut ruler_rows, mut clean_rows) = (0u32, 0u32);
        for s in &samples {
            let (a, b) = if s.y < mid_y {
                (hpos[0], hpos[1])
            } else {
                (hpos[1], hpos[0])
            };
            let reference = a.or(b).or_else(|| {
                used_prev |= prev_ref.is_some();
                prev_ref
            });
            let st = resolve_row(s, reference, sched.total, self.opts.purity);
            if s.side.iter().any(|x| x.is_some()) {
                ruler_rows += 1;
            }
            if matches!(st, Some((_, true, _))) {
                clean_rows += 1;
            }
            row_state.push(st);
        }
        if ruler_rows == 0 {
            if let (Some(a), Some(b)) = (hpos[0], hpos[1]) {
                if a == b {
                    row_state.iter_mut().for_each(|x| *x = Some((a, true, 1.0)));
                    clean_rows = row_state.len() as u32;
                }
            }
        }
        out.identified_by_previous = used_prev && hpos.iter().all(|h| h.is_none());
        out.ruler_rows = ruler_rows;
        out.clean_row_fraction = if row_state.is_empty() {
            0.0
        } else {
            f64::from(clean_rows) / row_state.len() as f64
        };
        let mut counts: BTreeMap<u64, usize> = BTreeMap::new();
        for (p, clean, _) in row_state.iter().flatten() {
            if *clean {
                *counts.entry(*p).or_insert(0) += 1;
            }
        }
        out.times.ruler_ms = ms(t);
        let y0 = ys.first().copied().unwrap_or(0.0);
        let lookup = |y: f64| -> Option<(u64, bool, f32)> {
            if row_state.is_empty() {
                return None;
            }
            let k = ((y - y0) / step)
                .round()
                .clamp(0.0, (row_state.len() - 1) as f64) as usize;
            row_state[k]
        };
        let mut dominant: Option<(u64, u64)> = None;
        for pos in temporal_order(counts.keys().copied().collect(), sched.total) {
            let (cond, state) = sched.locate(pos);
            let cf = &self.format.conds[usize::from(cond)];
            let Some(grid) = self.format.grid(cond) else {
                continue;
            };
            let mut row_purity = vec![f32::NAN; grid.rows as usize];
            let mut row_clean = vec![false; grid.rows as usize];
            let mut rows_ok = 0u32;
            for cy in 0..grid.rows as usize {
                let (_, yc) = grid.cell_center(0, cy as u32);
                if let Some((p, clean, pur)) = lookup(yc) {
                    if p == pos {
                        row_purity[cy] = pur;
                        if clean {
                            row_clean[cy] = true;
                            rows_ok += 1;
                        }
                    }
                }
            }
            let mut valid = 0u64;
            if rows_ok > 0 {
                if cf.binary && want(cond) {
                    let obs = self.demodulate(
                        &sensor,
                        &geo,
                        &layout,
                        input,
                        cond,
                        state,
                        pos,
                        grid,
                        row_purity,
                        row_clean,
                        &mut out.times,
                    );
                    valid = obs.1;
                    out.observations.push(obs.0);
                } else {
                    // Condition non démodulée ici : estimation du nombre de cellules
                    // (seulement pour choisir l'état dominant de l'image).
                    valid = u64::from(rows_ok) * u64::from(grid.cols);
                }
            }
            out.groups.push(GroupSummary {
                cond,
                state,
                pos,
                valid,
                rows_clean: rows_ok,
            });
            if valid > 0 && dominant.is_none_or(|(_, v)| valid > v) {
                dominant = Some((pos, valid));
            }
        }
        if let Some((pos, _)) = dominant {
            self.prev = Some((input.index, pos, input.ts));
            self.dropped_since_prev = 0;
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn demodulate(
        &self,
        sensor: &Sensor<'_>,
        geo: &FrameGeometry,
        layout: &FrameLayout,
        input: &FrameInput<'_>,
        cond: u16,
        state: u32,
        pos: u64,
        grid: CellGrid,
        row_purity: Vec<f32>,
        row_clean: Vec<bool>,
        times: &mut StageTimes,
    ) -> (StateObservation, u64) {
        let cf = &self.format.conds[usize::from(cond)];
        let nlev = cf.level_codes.len().max(2);
        let pilot_level = labgen::pilot_levels(
            self.format.seed,
            cond,
            state,
            grid.pilot_count(),
            nlev as u16,
        );
        demodulate_binary(
            sensor,
            geo,
            layout,
            cf,
            &self.opts,
            ObsMeta {
                cond,
                state,
                pos,
                frame: input.index,
                ts: input.ts,
            },
            grid,
            pilot_level,
            row_purity,
            row_clean,
            times,
        )
    }
}

/// Identité d'une observation d'état.
#[derive(Clone, Copy, Debug)]
pub struct ObsMeta {
    /// Condition (0 en FF1).
    pub cond: u16,
    /// État (compteur d'état en FF1).
    pub state: u32,
    /// Position sur le cycle (compteur d'état en FF1).
    pub pos: u64,
    /// Rang de l'image.
    pub frame: u64,
    /// Horodatage capteur.
    pub ts: Option<i64>,
}

/// Démodulation binaire d'un état dans une image (commune à lab-frame v2 et à FF1) : rampe,
/// recalage par pilotes sur les rangées propres, échantillonnage, égalisation locale, valeurs
/// souples. `pilot_level` : niveaux des pilotes de cet état (connus par le format).
#[allow(clippy::too_many_arguments)]
pub fn demodulate_binary(
    sensor: &Sensor<'_>,
    geo: &FrameGeometry,
    layout: &FrameLayout,
    cf: &CondFormat,
    opts: &FrontOptions,
    meta: ObsMeta,
    grid: CellGrid,
    pilot_level: Vec<u8>,
    row_purity: Vec<f32>,
    row_clean: Vec<bool>,
    times: &mut StageTimes,
) -> (StateObservation, u64) {
    demodulate_binary_with(
        sensor,
        geo,
        layout,
        cf,
        opts,
        meta,
        grid,
        pilot_level,
        row_purity,
        row_clean,
        None,
        times,
    )
}

/// [`demodulate_binary`] avec un champ de recalage déjà calculé (`preset`, recalage amorti
/// FF1 : aucun recalage pour cette observation) ; `None` : comportement de
/// [`demodulate_binary`].
#[allow(clippy::too_many_arguments)]
pub fn demodulate_binary_with(
    sensor: &Sensor<'_>,
    geo: &FrameGeometry,
    layout: &FrameLayout,
    cf: &CondFormat,
    opts: &FrontOptions,
    meta: ObsMeta,
    grid: CellGrid,
    pilot_level: Vec<u8>,
    row_purity: Vec<f32>,
    row_clean: Vec<bool>,
    preset: Option<&OffsetField>,
    times: &mut StageTimes,
) -> (StateObservation, u64) {
    let nlev = cf.level_codes.len().max(2);
    let ramp = read_ramp(sensor, geo, layout, cf.ramp.len());
    let mut ramp_cent = vec![f32::NAN; nlev];
    for ((_, lvl), v) in cf.ramp.iter().zip(&ramp) {
        if let (Some(l), Some(v)) = (lvl, v) {
            if usize::from(*l) < nlev {
                ramp_cent[usize::from(*l)] = *v;
            }
        }
    }
    let t = Instant::now();
    let offsets = match preset {
        Some(f) => f.clone(),
        None => observation_offsets(sensor, geo, cf, opts, &grid, &pilot_level, &row_clean),
    };
    times.register_ms += ms(t);
    let t = Instant::now();
    let cols = grid.cols as usize;
    let c = f64::from(grid.cell_px);
    let pts: Vec<(f64, f64)> = if c * geo.scale >= 3.0 && opts.window > 0.0 {
        let h = opts.window * c / 2.0;
        let mut v = Vec::with_capacity(9);
        for dy in [-h, 0.0, h] {
            for dx in [-h, 0.0, h] {
                v.push((dx, dy));
            }
        }
        v
    } else {
        vec![(0.0, 0.0)]
    };
    let mut values = vec![f32::NAN; grid.cells()];
    // Abscisses écran et interpolation du champ par colonne, calculées une fois (mêmes
    // valeurs que `cell_center` et `OffsetField::at` cellule par cellule).
    let xcols: Vec<(f64, (usize, usize, f64))> = (0..grid.cols)
        .map(|cx| {
            let (x, _) = grid.cell_center(cx, 0);
            (x, offsets.axis_x(x))
        })
        .collect();
    crate::par::for_each_chunk_mut(&mut values, cols, |cy, vrow| {
        if !row_clean[cy] {
            return;
        }
        let (_, y) = grid.cell_center(0, cy as u32);
        let ay = offsets.axis_y(y);
        if let [(dx, dy)] = pts[..] {
            // Un seul point par cellule (fenêtre nulle, défaut) : trois passes sur la rangée,
            // mêmes opérations que `FrameGeometry::map` puis `Sensor::y` cellule par cellule
            // (valeurs identiques au bit près), la projection sans branche (vectorisable).
            let n = vrow.len();
            let (mut px, mut py) = (vec![0f64; n], vec![0f64; n]);
            for ((qx, qy), &(x, ax)) in px.iter_mut().zip(py.iter_mut()).zip(&xcols) {
                let (ox, oy) = offsets.at_axes(ax, ay);
                *qx = x + ox + dx;
                *qy = y + oy + dy;
            }
            let m = &geo.h.m;
            let mut pw = vec![0f64; n];
            for ((qx, qy), w) in px.iter_mut().zip(py.iter_mut()).zip(pw.iter_mut()) {
                let (x, y) = (*qx, *qy);
                let ww = m[2][0] * x + m[2][1] * y + m[2][2];
                *w = ww;
                *qx = (m[0][0] * x + m[0][1] * y + m[0][2]) / ww;
                *qy = (m[1][0] * x + m[1][1] * y + m[1][2]) / ww;
            }
            for (((v, &u), &w), &ww) in vrow.iter_mut().zip(&px).zip(&py).zip(&pw) {
                if !ww.is_finite() || ww.abs() < 1e-12 || !(u.is_finite() && w.is_finite()) {
                    continue;
                }
                if let Some(val) = sensor.y(u, w) {
                    let mut acc = 0f32;
                    acc += val;
                    *v = acc / 1f32;
                }
            }
            return;
        }
        for (v, &(x, ax)) in vrow.iter_mut().zip(&xcols) {
            let (ox, oy) = offsets.at_axes(ax, ay);
            let mut acc = 0f32;
            let mut ok = true;
            for &(dx, dy) in &pts {
                match geo
                    .map(x + ox + dx, y + oy + dy)
                    .and_then(|(u, w)| sensor.y(u, w))
                {
                    Some(val) => acc += val,
                    None => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok {
                *v = acc / pts.len() as f32;
            }
        }
    });
    times.sample_ms += ms(t);
    let t = Instant::now();
    let mut pilots = Vec::with_capacity(grid.pilot_count());
    for idx in 0..grid.pilot_count() as u32 {
        let (px, py) = grid.pilot_cell(idx);
        let v = values[py as usize * cols + px as usize];
        if v.is_finite() {
            pilots.push(PilotObs {
                cx: px,
                cy: py,
                level: u16::from(pilot_level[idx as usize]),
                value: v,
            });
        }
    }
    let eq = Equalizer::fit(&grid, nlev, &pilots, &ramp_cent);
    let mut soft = vec![f32::NAN; grid.data_cells()];
    let mut slices: Vec<&mut [f32]> = Vec::with_capacity(grid.rows as usize);
    let mut rest: &mut [f32] = soft.as_mut_slice();
    for cy in 0..grid.rows {
        let (a, b) = rest.split_at_mut(grid.data_row_len(cy));
        slices.push(a);
        rest = b;
    }
    let ctab = eq.column_table(grid.cols);
    let p = grid.pilot_spacing;
    crate::par::for_each_slice(slices, |cy, dst| {
        if !row_clean[cy] {
            return;
        }
        let cy32 = cy as u32;
        // Cellules de pilotes sautées (`CellGrid::pilot_at`) : rangées de pilotes seulement.
        let prow = grid.row_has_pilots(cy32);
        eq.soft_row(
            cy32,
            &values[cy * cols..(cy + 1) * cols],
            &ctab,
            |cx| !(prow && cx % p == p / 2),
            dst,
        );
    });
    let pilot_soft: Vec<f32> = (0..grid.pilot_count() as u32)
        .map(|idx| {
            let (px, py) = grid.pilot_cell(idx);
            let v = values[py as usize * cols + px as usize];
            if v.is_finite() {
                eq.decide(px, py, v).1
            } else {
                f32::NAN
            }
        })
        .collect();
    times.equalize_ms += ms(t);
    let data_valid = soft.iter().filter(|v| v.is_finite()).count() as u64;
    let cells_valid = values.iter().filter(|v| v.is_finite()).count() as u64;
    (
        StateObservation {
            cond: meta.cond,
            state: meta.state,
            pos: meta.pos,
            frame: meta.frame,
            ts: meta.ts,
            grid,
            row_purity,
            row_clean,
            soft,
            pilot_soft,
            pilot_level,
            data_valid,
            align_score: offsets.median_score(),
            align_shift: offsets.median_shift(),
            offsets,
            kind: 0,
        },
        cells_valid,
    )
}

/// Champ de recalage d'une observation (celui que calcule [`demodulate_binary`]) : recalage par
/// pilotes des rangées propres si `opts.align`, champ nul sinon.
pub fn observation_offsets(
    sensor: &Sensor<'_>,
    geo: &FrameGeometry,
    cf: &CondFormat,
    opts: &FrontOptions,
    grid: &CellGrid,
    pilot_level: &[u8],
    row_clean: &[bool],
) -> OffsetField {
    if !opts.align {
        return OffsetField::zero();
    }
    let nlev = cf.level_codes.len().max(2);
    let refs: Vec<AlignRef> = (0..grid.pilot_count() as u32)
        .filter_map(|idx| {
            let (px, py) = grid.pilot_cell(idx);
            row_clean[py as usize].then(|| AlignRef {
                cx: px,
                cy: py,
                expected: f32::from(cf.level_codes[usize::from(pilot_level[idx as usize]) % nlev]),
            })
        })
        .collect();
    let tile = (12 * grid.pilot_spacing.max(1) * grid.cell_px).max(128);
    register(
        sensor,
        geo,
        grid,
        &refs,
        f64::from(tile),
        opts.max_align_refs,
    )
}

/// Position et propreté d'un échantillon de règle : `(position, propre, pureté)`.
pub(crate) fn resolve_row(
    s: &RulerSample,
    reference: Option<u64>,
    total: u64,
    purity: f32,
) -> Option<(u64, bool, f32)> {
    let reference = reference?;
    let mut res: [Option<(u64, f32)>; 2] = [None, None];
    for (side, out) in res.iter_mut().enumerate() {
        if let Some((code, p)) = s.side[side] {
            *out = resolve_code(code, reference, total).map(|pos| (pos, p));
        }
    }
    match res {
        [Some((a, pa)), Some((b, pb))] => {
            if a == b {
                let p = pa.min(pb);
                Some((a, p >= purity, p))
            } else {
                Some((if pa >= pb { a } else { b }, false, 0.0))
            }
        }
        [Some((a, pa)), None] | [None, Some((a, pa))] => Some((a, pa >= purity, pa)),
        [None, None] => None,
    }
}

#[cfg(test)]
mod tests {
    //! Équivalence au bit près des chemins accélérés du lot L8b avec leurs versions d'origine
    //! (recopiées ici telles qu'elles étaient au commit 11b7884), sur un petit format synthétique.
    use super::*;

    /// Générateur pseudo-aléatoire déterministe (xorshift).
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x
        }

        fn unit(&mut self) -> f64 {
            (self.next() >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    /// `Sensor::y` d'origine (avec `f64::floor`).
    fn y_reference(s: &Sensor<'_>, x: f64, y: f64) -> Option<f32> {
        let (w, h) = (s.w, s.h);
        let fx = x - 0.5;
        let fy = y - 0.5;
        if !(fx > -0.5 && fy > -0.5 && fx < w as f64 - 0.5 && fy < h as f64 - 0.5) {
            return None;
        }
        let x0 = fx.floor();
        let y0 = fy.floor();
        let ax = (fx - x0) as f32;
        let ay = (fy - y0) as f32;
        let xi = (x0 as isize).clamp(0, w as isize - 1) as usize;
        let yi = (y0 as isize).clamp(0, h as isize - 1) as usize;
        let xj = (xi + 1).min(w - 1);
        let yj = (yi + 1).min(h - 1);
        let at = |x: usize, y: usize| f32::from(s.luma[y * w + x]);
        let top = at(xi, yi) + (at(xj, yi) - at(xi, yi)) * ax;
        let bot = at(xi, yj) + (at(xj, yj) - at(xi, yj)) * ax;
        Some(top + (bot - top) * ay)
    }

    /// Estimations par tuile du `register` d'origine (centres recalculés et `pearson` complet à
    /// chaque évaluation, `Sensor::y` d'origine) ; tuile non estimée : (NaN, NaN).
    fn register_reference(
        sensor: &Sensor<'_>,
        geo: &FrameGeometry,
        grid: &CellGrid,
        refs: &[AlignRef],
        tile_px: f64,
        max_refs_per_tile: usize,
    ) -> OffsetField {
        let gx0 = f64::from(grid.x0);
        let gy0 = f64::from(grid.y0);
        let wpx = f64::from(grid.cols * grid.cell_px);
        let hpx = f64::from(grid.rows * grid.cell_px);
        let tcols = ((wpx / tile_px).ceil() as usize).max(1);
        let trows = ((hpx / tile_px).ceil() as usize).max(1);
        let mut buckets: Vec<Vec<AlignRef>> = vec![Vec::new(); tcols * trows];
        for r in refs {
            let (x, y) = grid.cell_center(r.cx, r.cy);
            let i = (((x - gx0) / tile_px) as usize).min(tcols - 1);
            let j = (((y - gy0) / tile_px) as usize).min(trows - 1);
            buckets[j * tcols + i].push(*r);
        }
        let step = 1.0 / geo.scale.max(1e-3);
        let est: Vec<(Option<(f32, f32)>, f32)> = buckets
            .iter()
            .map(|b| {
                if b.len() < 12 {
                    return (None, f32::NAN);
                }
                let stride = (b.len() / max_refs_per_tile.max(1)).max(1);
                let sel: Vec<&AlignRef> = b.iter().step_by(stride).collect();
                let expected: Vec<f32> = sel.iter().map(|r| r.expected).collect();
                let mut got = vec![0f32; sel.len()];
                let mut score_at = |dx: f64, dy: f64| -> f32 {
                    for (g, r) in got.iter_mut().zip(&sel) {
                        let (x, y) = grid.cell_center(r.cx, r.cy);
                        *g = geo
                            .map(x + dx, y + dy)
                            .and_then(|(u, v)| y_reference(sensor, u, v))
                            .unwrap_or(f32::NAN);
                    }
                    if got.iter().any(|v| !v.is_finite()) {
                        return f32::NAN;
                    }
                    pearson(&got, &expected)
                };
                let mut search = |cx: f64, cy: f64, n: i32, st: f64| -> (f64, f64, f32) {
                    let mut pts = Vec::with_capacity(((2 * n + 1) * (2 * n + 1)) as usize);
                    for j in -n..=n {
                        for i in -n..=n {
                            let (dx, dy) = (cx + f64::from(i) * st, cy + f64::from(j) * st);
                            pts.push((dx, dy, score_at(dx, dy)));
                        }
                    }
                    let max = pts
                        .iter()
                        .map(|p| p.2)
                        .filter(|s| s.is_finite())
                        .fold(f32::NEG_INFINITY, f32::max);
                    if !max.is_finite() {
                        return (cx, cy, f32::NAN);
                    }
                    let tol = 0.01 + 0.05 * (1.0 - max).max(0.0);
                    let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
                    for p in pts.iter().filter(|p| p.2 >= max - tol) {
                        sx += p.0;
                        sy += p.1;
                        n += 1.0;
                    }
                    (sx / n, sy / n, max)
                };
                let (cx, cy, _) = search(0.0, 0.0, 3, step);
                let best = search(cx, cy, 4, step / 4.0);
                if best.2 > 0.25 {
                    (Some((best.0 as f32, best.1 as f32)), best.2)
                } else {
                    (None, best.2)
                }
            })
            .collect();
        OffsetField {
            x0: gx0,
            y0: gy0,
            tile: tile_px,
            tcols,
            trows,
            d: est
                .iter()
                .map(|e| e.0.unwrap_or((f32::NAN, f32::NAN)))
                .collect(),
            score: est.iter().map(|e| e.1).collect(),
        }
    }

    fn noise_frame(w: usize, h: usize, seed: u64) -> Vec<u8> {
        let mut r = Rng(seed);
        (0..w * h).map(|_| (r.next() >> 56) as u8).collect()
    }

    #[test]
    fn bilinear_sample_matches_the_original_bit_for_bit() {
        let (w, h) = (97, 61);
        let luma = noise_frame(w, h, 7);
        let s = Sensor::new(&luma, w, h).unwrap();
        let mut r = Rng(11);
        let mut pts: Vec<(f64, f64)> = vec![
            (0.0, 0.0),
            (0.5, 0.5),
            (1.0, 1.0),
            (0.000_1, 0.5),
            (w as f64, h as f64),
            (w as f64 - 1e-9, 3.0),
            (-0.1, 2.0),
            (f64::NAN, 1.0),
        ];
        for _ in 0..100_000 {
            pts.push((
                r.unit() * (w as f64 + 2.0) - 1.0,
                r.unit() * (h as f64 + 2.0) - 1.0,
            ));
            // Coordonnées entières et demi-entières (rangées et colonnes exactes).
            let (i, j) = ((r.next() % w as u64) as f64, (r.next() % h as u64) as f64);
            pts.push((i, j));
            pts.push((i + 0.5, j + 0.5));
        }
        for (x, y) in pts {
            let (a, b) = (s.y(x, y), y_reference(&s, x, y));
            assert_eq!(a.map(f32::to_bits), b.map(f32::to_bits), "({x}, {y})");
        }
    }

    #[test]
    fn pearson_with_fixed_reference_matches_pearson_bit_for_bit() {
        let mut r = Rng(5);
        for len in [0usize, 1, 2, 3, 4, 17, 255, 256] {
            let b: Vec<f32> = (0..len).map(|_| (r.next() % 4) as f32 * 85.0).collect();
            let pref = PearsonRef::new(&b);
            for _ in 0..50 {
                let a: Vec<f32> = (0..len).map(|_| r.unit() as f32 * 255.0).collect();
                let (x, y) = (pref.pearson(&a), pearson(&a, &b));
                assert!(x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan()));
            }
            // Référence constante : NaN des deux côtés.
            let c = vec![3.0f32; len];
            let a: Vec<f32> = (0..len).map(|_| r.unit() as f32).collect();
            assert!(PearsonRef::new(&c).pearson(&a).is_nan());
            assert!(pearson(&a, &c).is_nan());
        }
    }

    #[test]
    fn branch_free_projection_matches_homography_apply() {
        let mut r = Rng(3);
        // Homographies ordinaire, à dénominateur nul sur une droite, et dégénérée.
        let hs = [
            [
                [1.2, 0.013, 2.1],
                [-0.009, 1.19, 1.7],
                [1.1e-4, -0.6e-4, 1.0],
            ],
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.01, 0.0, -1.0]],
            [[0.0; 3]; 3],
        ];
        for m in hs {
            let h = Homography { m };
            let n = 2_000;
            let xs: Vec<f64> = (0..n).map(|_| r.unit() * 400.0 - 100.0).collect();
            let mut ys: Vec<f64> = (0..n).map(|_| r.unit() * 300.0 - 50.0).collect();
            ys[7] = f64::NAN;
            let (mut us, mut vs, mut ws) = (vec![0f64; n], vec![0f64; n], vec![0f64; n]);
            for (dx, dy) in [(0.0, 0.0), (-0.75, 0.25), (3.0, -2.5)] {
                project_points(&h, &xs, &ys, dx, dy, &mut us, &mut vs, &mut ws);
                for k in 0..n {
                    let (u, v, w) = (us[k], vs[k], ws[k]);
                    let mine =
                        (w.is_finite() && w.abs() >= 1e-12 && u.is_finite() && v.is_finite())
                            .then_some((u.to_bits(), v.to_bits()));
                    let refv = h
                        .apply(xs[k] + dx, ys[k] + dy)
                        .map(|(u, v)| (u.to_bits(), v.to_bits()));
                    assert_eq!(mine, refv, "point {k}");
                }
            }
        }
    }

    #[test]
    fn registration_matches_the_original_bit_for_bit() {
        // Petit format : grille de 60 × 40 cellules de 2 px, pilotes tous les 4, image capteur
        // 150 × 104 vue par une homographie légèrement projective (échelle ≈ 1,2), bruit.
        let grid = CellGrid {
            cell_px: 2,
            cols: 60,
            rows: 40,
            x0: 4,
            y0: 3,
            pilot_spacing: 4,
        };
        let (w, h) = (150, 104);
        let luma = noise_frame(w, h, 21);
        let s = Sensor::new(&luma, w, h).unwrap();
        let geo = FrameGeometry {
            h: Homography {
                m: [
                    [1.2, 0.013, 2.1],
                    [-0.009, 1.19, 1.7],
                    [1.1e-4, -0.6e-4, 1.0],
                ],
            },
            rms_px: 0.0,
            markers: 0b1111,
            scale: 1.2,
        };
        let mut r = Rng(99);
        let refs: Vec<AlignRef> = (0..grid.pilot_count() as u32)
            .map(|idx| {
                let (cx, cy) = grid.pilot_cell(idx);
                AlignRef {
                    cx,
                    cy,
                    expected: (r.next() % 4) as f32 * 85.0,
                }
            })
            .collect();
        let mut estimated = 0;
        for (tile, max_refs) in [(32.0, 256), (24.0, 7), (200.0, 40)] {
            let a = register(&s, &geo, &grid, &refs, tile, max_refs);
            let b = register_reference(&s, &geo, &grid, &refs, tile, max_refs);
            assert_eq!((a.tcols, a.trows), (b.tcols, b.trows));
            let sb = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
            assert_eq!(sb(&a.score), sb(&b.score), "tuile {tile}");
            for (k, (da, db)) in a.d.iter().zip(&b.d).enumerate() {
                // Tuiles estimées : décalage identique (les autres sont complétées par voisinage,
                // code inchangé).
                if !db.0.is_nan() {
                    estimated += 1;
                    assert_eq!(
                        (da.0.to_bits(), da.1.to_bits()),
                        (db.0.to_bits(), db.1.to_bits()),
                        "tuile {k}"
                    );
                }
            }
        }
        assert!(estimated > 0, "aucune tuile estimée : test sans objet");
    }
}
