//! Front-end géométrique commun à toutes les modulations (FORMAT.md §8).
//!
//! 1. détection des quatre marqueurs ArUco (`vq_phy::detect`, Rust pur) et homographie
//!    écran → capteur ajustée sur leurs 16 coins (`vq_phy::homography`, DLT + Gauss-Newton) ;
//! 2. lecture des bandeaux d'en-tête (seuil à deux classes, RS(32,24) + CRC32C) ;
//! 3. lecture des règles temporelles gauche et droite, rangée d'écran par rangée d'écran :
//!    code de Gray de la position et pureté (fraction de pose dans l'état majoritaire) ;
//! 4. recalage fin par tuiles : décalage (dx, dy) maximisant la corrélation entre valeurs
//!    échantillonnées et valeurs attendues, soit sur les seuls pilotes (aveugle), soit sur toutes
//!    les cellules d'après la vérité terrain (borne haute du canal, étiquetée « truth ») ;
//! 5. échantillonnage des cellules (moyenne de points au centre, jamais les bords).
//!
//! Repère continu : le pixel capteur `(i, j)` couvre `[i, i+1) × [j, j+1)` (convention de
//! `vq_phy::sample`) ; idem pour l'écran.

use rayon::prelude::*;
use vq_phy::detect::{Detector, MarkerDetection};
use vq_phy::homography::Homography;
use vq_phy::sample::LumaView;

use crate::header::{decode_bits, HeaderDecode, HEADER_BITS};
use crate::layout::{CellGrid, LabLayout, HEADER_COLS, RULER_BITS, RULER_STRIPES};
use crate::levels::yuv_to_rgb;

/// Image capteur : plan Y et plan UV 4:2:0 entrelacé facultatif.
#[derive(Clone, Copy)]
pub struct Sensor<'a> {
    luma: &'a [u8],
    w: usize,
    h: usize,
    chroma: Option<&'a [u8]>,
}

#[inline]
fn bilinear_plane(
    data: &[u8],
    w: usize,
    h: usize,
    step: usize,
    off: usize,
    x: f64,
    y: f64,
) -> Option<f32> {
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
    let at = |x: usize, y: usize| f32::from(data[(y * w + x) * step + off]);
    let top = at(xi, yi) + (at(xj, yi) - at(xi, yi)) * ax;
    let bot = at(xi, yj) + (at(xj, yj) - at(xi, yj)) * ax;
    Some(top + (bot - top) * ay)
}

impl<'a> Sensor<'a> {
    /// Image `w × h` ; `chroma` = plan UV entrelacé `(w/2) × (h/2) × 2`.
    pub fn new(luma: &'a [u8], w: usize, h: usize, chroma: Option<&'a [u8]>) -> Option<Sensor<'a>> {
        if luma.len() < w * h || w < 2 || h < 2 {
            return None;
        }
        let chroma = chroma.filter(|c| c.len() >= (w / 2) * (h / 2) * 2);
        Some(Sensor { luma, w, h, chroma })
    }

    /// Largeur.
    pub fn width(&self) -> usize {
        self.w
    }

    /// Hauteur.
    pub fn height(&self) -> usize {
        self.h
    }

    /// Vrai si la chroma est disponible.
    pub fn has_chroma(&self) -> bool {
        self.chroma.is_some()
    }

    /// Vue `vq_phy` du plan Y.
    pub fn view(&self) -> LumaView<'a> {
        LumaView::new(self.luma, self.w, self.h, self.w).expect("dimensions vérifiées")
    }

    /// Luma interpolée au point continu `(x, y)`.
    #[inline]
    pub fn y(&self, x: f64, y: f64) -> Option<f32> {
        bilinear_plane(self.luma, self.w, self.h, 1, 0, x, y)
    }

    /// RVB (BT.601 pleine échelle) au point `(x, y)` ; `None` sans chroma.
    #[inline]
    pub fn rgb(&self, x: f64, y: f64) -> Option<[f32; 3]> {
        let c = self.chroma?;
        let yy = self.y(x, y)?;
        let (w2, h2) = (self.w / 2, self.h / 2);
        let u = bilinear_plane(c, w2, h2, 2, 0, x / 2.0, y / 2.0)?;
        let v = bilinear_plane(c, w2, h2, 2, 1, x / 2.0, y / 2.0)?;
        Some(yuv_to_rgb(yy, u, v))
    }
}

/// Géométrie d'une image : homographie écran → capteur.
#[derive(Clone, Copy, Debug)]
pub struct FrameGeometry {
    /// Homographie écran → capteur.
    pub h: Homography,
    /// Résidu RMS de l'ajustement sur les coins (pixels capteur).
    pub rms_px: f64,
    /// Masque des marqueurs trouvés (bit `id`).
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

/// Résidu maximal (RMS, en pixels ÉCRAN : `rms_px / scale`) de l'homographie sur les coins des
/// marqueurs retenus. Au-delà, le recalage est incohérent : un « marqueur » détecté n'est pas à
/// sa place (motif de données pris pour un marqueur par la détection permissive quand un vrai
/// marqueur sort du champ, relecture « 4080 × 3060 à 95 % »). Ordres de grandeur : vraies
/// captures de la séance 1 (≈ 2 000 images verrouillées) ≤ 6,7 px écran ; faux recalages vus
/// (séance 1 et simulation) ≥ 70 px écran.
pub const MAX_FIT_RMS_SCREEN_PX: f64 = 12.0;

/// Issue de la localisation d'une image.
#[derive(Clone, Copy, Debug)]
pub enum Located {
    /// Recalage cohérent. `dropped` : marqueur écarté (faux marqueur) pour l'obtenir.
    Ok {
        /// Géométrie retenue.
        geo: FrameGeometry,
        /// Marqueur détecté puis écarté, et résidu (px écran) avant de l'écarter.
        dropped: Option<(usize, f64)>,
    },
    /// Moins de 3 marqueurs, ou homographie dégénérée.
    NotFound,
    /// Recalage incohérent même en écartant un marqueur : image écartée.
    Rejected {
        /// Meilleure géométrie essayée (pour le diagnostic seulement).
        geo: FrameGeometry,
    },
}

impl FrameGeometry {
    /// Résidu RMS de l'ajustement en pixels écran.
    pub fn rms_screen_px(&self) -> f64 {
        self.rms_px / self.scale
    }
}

/// Localisation des marqueurs et homographie.
#[derive(Default)]
pub struct Locator {
    det: Detector,
    found: Vec<MarkerDetection>,
}

impl Locator {
    /// Localise l'écran ; exige au moins 3 des 4 marqueurs et un recalage cohérent
    /// ([`MAX_FIT_RMS_SCREEN_PX`]). Voir [`Locator::locate_checked`].
    pub fn locate(&mut self, sensor: &Sensor<'_>, layout: &LabLayout) -> Option<FrameGeometry> {
        match self.locate_checked(sensor, layout) {
            Located::Ok { geo, .. } => Some(geo),
            _ => None,
        }
    }

    /// Localise l'écran et contrôle le résidu de l'homographie. Si les 4 marqueurs donnent un
    /// résidu excessif, chacun est écarté tour à tour et le meilleur ajustement sur 3 marqueurs
    /// est retenu s'il est cohérent ; sinon l'image est rejetée ([`Located::Rejected`]).
    pub fn locate_checked(&mut self, sensor: &Sensor<'_>, layout: &LabLayout) -> Located {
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
        let Some(all) = fit_markers(&best, layout) else {
            return Located::NotFound;
        };
        if all.rms_screen_px() <= MAX_FIT_RMS_SCREEN_PX {
            return Located::Ok {
                geo: all,
                dropped: None,
            };
        }
        let mut cand: Option<(usize, FrameGeometry)> = None;
        if all.markers.count_ones() == 4 {
            for id in 0..4 {
                let mut sub = best;
                sub[id] = None;
                if let Some(g) = fit_markers(&sub, layout) {
                    if cand.is_none_or(|(_, c)| g.rms_screen_px() < c.rms_screen_px()) {
                        cand = Some((id, g));
                    }
                }
            }
        }
        match cand {
            Some((id, g)) if g.rms_screen_px() <= MAX_FIT_RMS_SCREEN_PX => Located::Ok {
                geo: g,
                dropped: Some((id, all.rms_screen_px())),
            },
            _ => Located::Rejected { geo: all },
        }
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

/// Homographie écran → capteur ajustée sur les coins des marqueurs présents (au moins 3).
fn fit_markers(best: &[Option<MarkerDetection>; 4], layout: &LabLayout) -> Option<FrameGeometry> {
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

/// Lecture d'un bandeau d'en-tête.
#[derive(Clone, Copy, Debug)]
pub struct HeaderRead {
    /// En-tête décodé (RS + CRC valides).
    pub decoded: Option<HeaderDecode>,
    /// Écart blanc − noir mesuré (codes).
    pub contrast: f32,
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

/// Lit le bandeau `band` (0 = haut, 1 = bas).
pub fn read_header(
    sensor: &Sensor<'_>,
    geo: &FrameGeometry,
    layout: &LabLayout,
    band: usize,
) -> HeaderRead {
    let m = f64::from(layout.module);
    let mut vals = Vec::with_capacity(HEADER_BITS);
    for i in 0..HEADER_BITS as u32 {
        let (x, y) = layout.header_cell_center(band, i % HEADER_COLS, i / HEADER_COLS);
        let mut s = 0f32;
        let mut n = 0u32;
        for dy in [-0.2, 0.0, 0.2] {
            for dx in [-0.2, 0.0, 0.2] {
                if let Some((u, v)) = geo.map(x + dx * m, y + dy * m) {
                    if let Some(val) = sensor.y(u, v) {
                        s += val;
                        n += 1;
                    }
                }
            }
        }
        if n == 0 {
            return HeaderRead {
                decoded: None,
                contrast: 0.0,
            };
        }
        vals.push(s / n as f32);
    }
    let (t, lo, hi) = two_means(&vals);
    let contrast = hi - lo;
    if contrast < 8.0 {
        return HeaderRead {
            decoded: None,
            contrast,
        };
    }
    let bits: Vec<bool> = vals.iter().map(|&v| v >= t).collect();
    HeaderRead {
        decoded: decode_bits(&bits, &[]),
        contrast,
    }
}

/// Échantillon de règle : une rangée d'écran, deux côtés.
#[derive(Clone, Copy, Debug, Default)]
pub struct RulerSample {
    /// Ordonnée écran (continue).
    pub y: f64,
    /// Par côté (0 = gauche, 1 = droite) : (code de Gray lu, pureté), `None` hors image.
    pub side: [Option<(u8, f32)>; 2],
    /// Ligne capteur du centre de la règle, par côté.
    pub sensor_row: [f32; 2],
}

/// Tolérance de modèle sur un gain de bit de transition estimé sur des données pures (flou et
/// repliement à moins de 2 pixels capteur par bande) : le gain retenu vaut au moins 90 % de
/// l'estimation. Une rangée dont la pureté vraie est inférieure à 0,90 reste rejetée au seuil
/// 0,95 (contamination ≥ (1 − 0,8 / 0,9) / 2 > 0,05), même si la médiane de l'image est
/// sous-estimée.
pub const BORROWED_GAIN_TOLERANCE: f32 = 0.9;

/// Mémoire des gains relatifs de règle d'une image à l'autre (par côté, bit et configuration
/// des bandes voisines, puis par configuration tous bits confondus), alimentée par les seuls
/// bits stables (purs).
#[derive(Clone, Debug, Default)]
pub struct RulerGains {
    ratio: [[[Option<f32>; 9]; RULER_BITS as usize]; 2],
    pool: [[Option<f32>; 9]; 2],
}

/// Lit les règles temporelles aux ordonnées écran `ys` (sans mémoire entre images).
pub fn read_rulers(
    sensor: &Sensor<'_>,
    geo: &FrameGeometry,
    layout: &LabLayout,
    ys: &[f64],
) -> Vec<RulerSample> {
    read_rulers_with(sensor, geo, layout, ys, &mut RulerGains::default())
}

/// Lit les règles temporelles aux ordonnées écran `ys`, en tenant à jour `memory`.
pub fn read_rulers_with(
    sensor: &Sensor<'_>,
    geo: &FrameGeometry,
    layout: &LabLayout,
    ys: &[f64],
    memory: &mut RulerGains,
) -> Vec<RulerSample> {
    let (s, _) = layout.ruler_stripe();
    let half = f64::from(s) / 8.0;
    // Différences bit − complément.
    let raw: Vec<[Option<[f32; RULER_BITS as usize]>; 2]> = ys
        .par_iter()
        .map(|&y| {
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
        })
        .collect();
    // Amplitude de référence de chaque bit (FORMAT.md §4.2). Deux états voisins ne diffèrent
    // que d'un bit de Gray : pour un code lu `k`, seuls les bits qui changent vers `k − 1` et
    // `k + 1` (« de transition ») peuvent être contaminés tant que la pose couvre au plus trois
    // états ; les quatre autres (« stables ») sont purs quelle que soit la fraction de rangées
    // mélangées. Le 75e centile de |d_i| sur la hauteur de l'image (ancienne référence) est
    // sous-estimé dès que la plupart des rangées sont mélangées sur le même bit (pose > durée
    // d'un état, image dominée par une seule transition) : une rangée mélangée paraissait pure.
    //
    // Chaque rangée est d'abord normalisée par l'amplitude médiane de ses bits stables `A` (le
    // vignettage le long de la règle s'annule), puis le gain RELATIF de chaque bit est :
    // - bit stable : médiane des |d_i| / A de ce bit, stable, même configuration de bandes
    //   voisines (le flou en dépend), sinon ce bit stable toutes configurations, sinon médiane
    //   de ce bit ;
    // - bit de transition : MAXIMUM de la médiane de ce bit sur l'image et de 90 % (tolérance,
    //   [`BORROWED_GAIN_TOLERANCE`]) d'une estimation tirée de données pures : ce bit stable de
    //   même configuration dans l'image, sinon en mémoire (images précédentes), sinon les bits
    //   stables de même configuration dans l'image puis en mémoire (configuration symétrisée,
    //   la règle étant symétrique : le bit de poids faible, toujours en transition, emprunte le
    //   gain du bit de poids fort, presque toujours stable), sinon 1 (gain médian des bits
    //   stables). Le maximum ne peut que rejeter davantage : une pureté surestimée ferait
    //   compter en erreur de modulation un défaut de synchronisation. Limite : sous ~1,5 pixel
    //   capteur par bande, le repliement fait varier le gain d'un bit à l'autre de plus de 10 %
    //   et des rangées pures sont rejetées (jamais l'inverse).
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
    // Bruit de lecture de la règle, par côté : écart relatif robuste (MAD) des bits stables à
    // l'échelle de leur rangée. Il sert à retirer le biais de bruit de la contamination (une
    // rangée pure bruitée a `|s_i| < 1` en moyenne).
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
                let x = layout.ruler_stripe_center(side, RULER_STRIPES / 2);
                sample.sensor_row[side] = geo.map(x, y).map_or(f32::NAN, |(_, v)| v as f32);
                let (Some((rb, _)), Some(g)) = (&r[side], &gr[side]) else {
                    continue;
                };
                sample.side[side] = Some((rb.code, rb.purity(g, noise[side])));
            }
            sample
        })
        .collect()
}

/// Médiane (tri en place).
fn median_f32(v: &mut [f32]) -> f32 {
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// Lecture d'une rangée de règle, d'un côté : différences `d_i`, code, bits stables.
#[derive(Clone, Copy, Debug)]
struct RowBits {
    d: [f32; RULER_BITS as usize],
    code: u8,
    /// Bits (indice `i`, poids fort d'abord) qui ne changent ni vers `code − 1` ni vers
    /// `code + 1` (Gray cyclique modulo 64).
    stable: u8,
    /// Configuration des bandes voisines du bit `i` : `3 × min + max` des relations gauche et
    /// droite, chacune 0 (bande voisine égale), 1 (opposée) ou 2 (bord de règle).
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
        let n = crate::prng::gray_inverse(u32::from(code));
        let flips = (u32::from(code) ^ crate::prng::gray((n + 63) % 64))
            | (u32::from(code) ^ crate::prng::gray((n + 1) % 64));
        let mut stable = 0u8;
        let bit = |i: usize| (code >> (nb - 1 - i)) & 1 == 1;
        let mut cfg = [0u8; RULER_BITS as usize];
        for (i, c) in cfg.iter_mut().enumerate() {
            if (flips >> (nb - 1 - i)) & 1 == 0 {
                stable |= 1 << i;
            }
            // Bande 2i = bit i, 2i+1 = !bit i ; voisine gauche 2i−1 = !bit(i−1), droite 2i+2 =
            // bit(i+1).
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
            // Symétrie miroir de la règle : (gauche, droite) ≡ (droite, gauche).
            *c = 3 * left.min(right) + left.max(right);
        }
        RowBits {
            d,
            code,
            stable,
            cfg,
        }
    }

    /// Pureté (fraction de pose dans l'état majoritaire) : `1 − Σ contaminations`, la
    /// contamination d'un bit valant `(1 − |s_i|) / 2`. Sont sommés les deux bits de transition
    /// (états `k − 1` et `k + 1` : une pose à cheval sur trois états donne `1 − a − c`, pas
    /// `1 − max(a, c)`) et le plus contaminé des bits stables (pose couvrant plus de trois états,
    /// bouclage de campagne). `s_i = d_i / (g_i × échelle)`, l'échelle de la rangée (vignettage
    /// le long de la règle) étant la médiane des rapports `|d_i| / g_i` des seuls bits stables.
    /// Biais de bruit retiré : `σ_c = noise / 2` par bit de transition et `1,6 σ_c` (espérance du
    /// maximum de quatre |N(0, 1)|, ≈ 1,6) pour le pire bit stable ; sans bruit (`noise = 0`),
    /// aucune correction.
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

/// Champ de décalages écran (dx, dy) par tuile, interpolé bilinéairement.
#[derive(Clone, Debug)]
pub struct OffsetField {
    x0: f64,
    y0: f64,
    tile: f64,
    tcols: usize,
    trows: usize,
    d: Vec<(f32, f32)>,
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

    /// Médiane des scores valides.
    pub fn median_score(&self) -> f64 {
        let mut v: Vec<f64> = self
            .score
            .iter()
            .filter(|s| s.is_finite())
            .map(|&s| f64::from(s))
            .collect();
        crate::metrics::median(&mut v)
    }

    /// Médiane du module des décalages (pixels écran).
    pub fn median_shift(&self) -> f64 {
        let mut v: Vec<f64> = self
            .d
            .iter()
            .map(|&(a, b)| f64::from(a).hypot(f64::from(b)))
            .collect();
        crate::metrics::median(&mut v)
    }
}

/// Référence de recalage : cellule et valeur attendue (toute grandeur croissante avec la
/// luminance émise ; la corrélation de Pearson est invariante par transformation affine).
#[derive(Clone, Copy, Debug)]
pub struct AlignRef {
    /// Colonne.
    pub cx: u32,
    /// Rangée.
    pub cy: u32,
    /// Valeur attendue.
    pub expected: f32,
}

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

/// Recalage fin par tuiles carrées de `tile_px` pixels écran. Recherche grossière au pas d'un
/// pixel capteur sur ±3 pixels capteur, puis fine au quart de pixel capteur autour du meilleur.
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
    let est: Vec<(Option<(f32, f32)>, f32)> = buckets
        .par_iter()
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
                        .and_then(|(u, v)| sensor.y(u, v))
                        .unwrap_or(f32::NAN);
                }
                if got.iter().any(|v| !v.is_finite()) {
                    return f32::NAN;
                }
                pearson(&got, &expected)
            };
            // Une cellule plus grande que l'échantillonnage donne un plateau de corrélation : on
            // retient le barycentre des positions quasi maximales, pas le premier maximum (qui
            // serait au bord du plateau, donc au bord des cellules).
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
    // Tuiles non estimées : médiane des voisines valides, sinon médiane globale.
    let valid: Vec<(f32, f32)> = est.iter().filter_map(|e| e.0).collect();
    let gmed = |v: &[(f32, f32)]| -> (f32, f32) {
        if v.is_empty() {
            return (0.0, 0.0);
        }
        let mut a: Vec<f64> = v.iter().map(|p| f64::from(p.0)).collect();
        let mut b: Vec<f64> = v.iter().map(|p| f64::from(p.1)).collect();
        (
            crate::metrics::median(&mut a) as f32,
            crate::metrics::median(&mut b) as f32,
        )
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

/// Canaux observés d'une condition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObsMode {
    /// Luma Y.
    Luma,
    /// Un canal RVB (0..3), lu sur la conversion YUV → RVB si la chroma existe, sinon sur Y.
    One(usize),
    /// Trois canaux RVB (chroma exigée).
    Rgb,
}

impl ObsMode {
    /// Valeurs par cellule.
    pub fn channels(self) -> usize {
        if self == ObsMode::Rgb {
            3
        } else {
            1
        }
    }
}

/// Échantillonneur de cellules.
pub struct CellSampler<'a> {
    /// Image.
    pub sensor: &'a Sensor<'a>,
    /// Géométrie.
    pub geo: &'a FrameGeometry,
    /// Grille.
    pub grid: &'a CellGrid,
    /// Décalages de recalage.
    pub offsets: &'a OffsetField,
    /// Canaux observés.
    pub mode: ObsMode,
    /// Points relatifs (pixels écran) moyennés autour du centre.
    pub pts: Vec<(f64, f64)>,
}

impl<'a> CellSampler<'a> {
    /// `window` = fraction de la cellule couverte par les points (0,5 = ±¼ de cellule). Un seul
    /// point central si la cellule fait moins de 3 pixels capteur.
    pub fn new(
        sensor: &'a Sensor<'a>,
        geo: &'a FrameGeometry,
        grid: &'a CellGrid,
        offsets: &'a OffsetField,
        mode: ObsMode,
        window: f64,
    ) -> CellSampler<'a> {
        let c = f64::from(grid.cell_px);
        let pts = if c * geo.scale >= 3.0 && window > 0.0 {
            let h = window * c / 2.0;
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
        CellSampler {
            sensor,
            geo,
            grid,
            offsets,
            mode,
            pts,
        }
    }

    /// Échantillonne la cellule `(cx, cy)` dans `out` (1 ou 3 valeurs) ; faux hors image.
    #[inline]
    pub fn sample(&self, cx: u32, cy: u32, out: &mut [f32]) -> bool {
        let (x, y) = self.grid.cell_center(cx, cy);
        let (ox, oy) = self.offsets.at(x, y);
        let mut acc = [0f32; 3];
        let n = self.pts.len() as f32;
        for &(dx, dy) in &self.pts {
            let Some((u, v)) = self.geo.map(x + ox + dx, y + oy + dy) else {
                return false;
            };
            match self.mode {
                ObsMode::Luma => match self.sensor.y(u, v) {
                    Some(val) => acc[0] += val,
                    None => return false,
                },
                ObsMode::One(ch) => {
                    let val = if self.sensor.has_chroma() {
                        self.sensor.rgb(u, v).map(|c| c[ch])
                    } else {
                        self.sensor.y(u, v)
                    };
                    match val {
                        Some(val) => acc[0] += val,
                        None => return false,
                    }
                }
                ObsMode::Rgb => match self.sensor.rgb(u, v) {
                    Some(c) => {
                        for k in 0..3 {
                            acc[k] += c[k];
                        }
                    }
                    None => return false,
                },
            }
        }
        for (o, a) in out.iter_mut().zip(acc) {
            *o = a / n;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::Campaign;
    use crate::layout::Rect;
    use crate::modulation::ModulationRegistry;
    use crate::render::FrameRenderer;

    const SW: usize = 1100;
    const SH: usize = 720;
    const OX: usize = 60;
    const OY: usize = 50;

    /// Image capteur synthétique : l'écran 960 × 600 rendu, posé tel quel (échelle 1) sur un
    /// fond gris, puis les marqueurs `(id, dx, dy)` de `moved` déplacés (leur zone d'origine est
    /// effacée) : un « marqueur » détecté hors de sa place, comme la détection permissive en
    /// trouve dans les données quand le vrai sort du champ.
    fn sensor_with_moved_markers(moved: &[(usize, i64, i64)]) -> (Vec<u8>, LabLayout) {
        let c = Campaign::from_json(
            r#"{"format":"vqlab-campaign-1","name":"loc","seed":5,"conditions":[
              {"label":"b","modulation":"binary","cell_px":4,"hold":2,"duration_s":0.1}]}"#,
        )
        .unwrap();
        let r = FrameRenderer::new(&c, &ModulationRegistry::default(), 960, 600, 60.0).unwrap();
        let screen = r.render_gray(0, 0).unwrap();
        let layout = LabLayout::new(960, 600).unwrap();
        let mut img = vec![128u8; SW * SH];
        for y in 0..600 {
            img[(y + OY) * SW + OX..(y + OY) * SW + OX + 960]
                .copy_from_slice(&screen[y * 960..(y + 1) * 960]);
        }
        let px = |x: u32, y: u32| (y as usize + OY) * SW + x as usize + OX;
        for &(id, dx, dy) in moved {
            let q: Rect = layout.marker_quiet[id];
            let mut patch = Vec::new();
            for y in q.y0..q.y1 {
                for x in q.x0..q.x1 {
                    patch.push(img[px(x, y)]);
                    img[px(x, y)] = 128;
                }
            }
            let mut k = 0;
            for y in q.y0..q.y1 {
                for x in q.x0..q.x1 {
                    let (tx, ty) = ((i64::from(x) + dx) as u32, (i64::from(y) + dy) as u32);
                    img[px(tx, ty)] = patch[k];
                    k += 1;
                }
            }
        }
        (img, layout)
    }

    #[test]
    fn clean_frame_locks_on_four_markers() {
        let (img, layout) = sensor_with_moved_markers(&[]);
        let s = Sensor::new(&img, SW, SH, None).unwrap();
        match Locator::default().locate_checked(&s, &layout) {
            Located::Ok { geo, dropped } => {
                assert_eq!(geo.markers, 0b1111);
                assert!(dropped.is_none());
                assert!(geo.rms_screen_px() < 1.0, "{geo:?}");
                assert!((geo.scale - 1.0).abs() < 0.01, "{geo:?}");
            }
            other => panic!("{other:?}"),
        }
    }

    /// Non-régression (relecture « 4080 × 3060 à 95 % ») : un faux marqueur (le n° 2 déplacé dans
    /// la zone de données) faisait accepter une homographie au résidu de dizaines de pixels.
    /// Il doit être écarté et l'image recalée sur les 3 vrais marqueurs.
    #[test]
    fn one_misplaced_marker_is_dropped() {
        let (img, layout) = sensor_with_moved_markers(&[(2, -300, -200)]);
        let s = Sensor::new(&img, SW, SH, None).unwrap();
        match Locator::default().locate_checked(&s, &layout) {
            Located::Ok { geo, dropped } => {
                assert_eq!(geo.markers, 0b1011, "{geo:?}");
                let (id, before) = dropped.expect("faux marqueur écarté");
                assert_eq!(id, 2);
                assert!(before > MAX_FIT_RMS_SCREEN_PX, "{before}");
                assert!(geo.rms_screen_px() < 1.0, "{geo:?}");
                assert!((geo.scale - 1.0).abs() < 0.01, "{geo:?}");
            }
            other => panic!("{other:?}"),
        }
        // `locate` (compatibilité) rend la même géométrie.
        let g = Locator::default().locate(&s, &layout).unwrap();
        assert_eq!(g.markers, 0b1011);
    }

    /// Deux faux marqueurs : aucun sous-ensemble de 3 n'est cohérent, l'image est rejetée.
    #[test]
    fn two_misplaced_markers_reject_the_frame() {
        let (img, layout) = sensor_with_moved_markers(&[(2, -300, -200), (3, 300, -150)]);
        let s = Sensor::new(&img, SW, SH, None).unwrap();
        let mut loc = Locator::default();
        match loc.locate_checked(&s, &layout) {
            Located::Rejected { geo } => {
                assert!(geo.rms_screen_px() > MAX_FIT_RMS_SCREEN_PX, "{geo:?}")
            }
            other => panic!("{other:?}"),
        }
        assert!(loc.locate(&s, &layout).is_none());
    }
}
