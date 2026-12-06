//! Détecteur des marqueurs ArUco `DICT_4X4_50` (IDs 0..3 de P0), en Rust pur.
//!
//! # Chaîne
//!
//! 1. **Image de travail** : la luminance pleine résolution, ou sa réduction 2 × 2 (4K) ; on
//!    peut restreindre la recherche à une région (suivi d'image en image).
//! 2. **Seuillage local** par blocs de 8 × 8 : moyenne des blocs, lissée sur une fenêtre de
//!    l'ordre de 1/24 de la largeur. Un pixel est « sombre » s'il est nettement sous la moyenne
//!    locale (rapport et écart minimal) : le noir des marqueurs est la seule zone vraiment noire
//!    de l'écran, les données restent dans [0,135 ; 0,865] et l'anneau blanc isole le marqueur.
//! 3. **Composantes connexes** (8-connexité) par plages horizontales et union-find : on ne
//!    parcourt les pixels qu'une fois ; l'enveloppe convexe d'une composante se calcule ensuite
//!    à partir des seules extrémités de ses plages.
//! 4. **Quadrilatère** : quatre sommets extrêmes de l'enveloppe (diagonale la plus longue puis
//!    points les plus éloignés de part et d'autre), rejet si l'enveloppe n'est pas un
//!    quadrilatère convexe plein. Au-delà de `max_candidates` quadrilatères, on garde les
//!    plus grands, où qu'ils soient dans l'image (jamais une coupe dans l'ordre de balayage).
//! 5. **Pré-lecture** de chaque candidat sur ses coins bruts (un point par cellule, quatre
//!    échelles autour du centre) : une tache sombre dont la grille est loin de tout marqueur
//!    est rejetée avant le raffinement, qui est l'étape coûteuse.
//! 6. **Lecture 6 × 6** sur la pleine résolution (centres de cellules, fenêtre réduite),
//!    bordure noire et anneau blanc vérifiés, identification parmi les IDs 0..3 sous les quatre
//!    rotations avec distance de Hamming bornée et minimum unique.
//! 7. **Raffinement sous-pixel** : chaque côté est mesuré par des profils perpendiculaires
//!    (passage au niveau médian entre la bordure noire et l'anneau blanc), droites ajustées aux
//!    moindres carrés avec rejet des points aberrants, coins = intersections. Avec une LUT
//!    capteur → lumière, le niveau médian est pris en lumière linéaire, ce qui supprime le biais
//!    du gamma caméra sur un bord flou.
//!
//! Les coins sont rendus dans l'ordre OpenCV (0 haut-gauche, 1 haut-droit, 2 bas-droit,
//! 3 bas-gauche dans le repère du marqueur), en coordonnées continues de l'image (centre du
//! pixel `i` en `i + 0,5`, voir [`crate::sample`]).

use crate::aruco::MARKER_BITS;
use crate::homography::Homography;
use crate::linalg;
use crate::sample::{downsample2, LumaView};

/// Paramètres du détecteur.
#[derive(Clone, Debug, PartialEq)]
pub struct DetectorConfig {
    /// Côté des blocs de seuillage (pixels de l'image de travail).
    pub block: usize,
    /// Largeur de la fenêtre de moyenne locale, en fraction de la largeur de l'image de travail.
    pub window_frac: f64,
    /// Seuillage à hystérésis. Graine : pixel sous `dark_ratio × moyenne locale` …
    pub dark_ratio: f32,
    /// … et au moins `min_dark_delta` codes sous cette moyenne ;
    pub min_dark_delta: f32,
    /// croissance : pixel sous `grow_ratio × moyenne locale`. Seules les composantes de
    /// croissance contenant une graine sont retenues : la bordure noire d'un marqueur flou,
    /// relevée entre deux bits blancs, reste ainsi d'un seul tenant, alors que les cellules
    /// sombres des données (jamais noires) sont écartées d'emblée.
    pub grow_ratio: f32,
    /// Seuil de croissance de la seconde passe ([`Detector::detect_permissive`]) : petits
    /// marqueurs très flous dont la bordure noire n'est plus qu'un gris moyen.
    pub permissive_grow_ratio: f32,
    /// Seuil de graine de la seconde passe.
    pub permissive_dark_ratio: f32,
    /// Côté minimal d'un marqueur, en pixels pleine résolution.
    pub min_marker_px: f64,
    /// Côté maximal d'un marqueur, en fraction de la plus petite dimension de l'image.
    pub max_marker_frac: f64,
    /// Distance de Hamming maximale acceptée sur les 16 bits intérieurs.
    pub max_hamming: u32,
    /// Écart minimal blanc − noir (codes) mesuré sur le marqueur.
    pub min_contrast: f32,
    /// Nombre maximal de plages sombres traitées (borne le temps sur une image très texturée).
    pub max_runs: usize,
    /// Nombre maximal de quadrilatères candidats lus par passe ; au-delà, les plus grands sont
    /// retenus, où qu'ils soient dans l'image.
    pub max_candidates: usize,
}

impl Default for DetectorConfig {
    fn default() -> Self {
        DetectorConfig {
            block: 8,
            window_frac: 1.0 / 24.0,
            dark_ratio: 0.72,
            min_dark_delta: 14.0,
            grow_ratio: 0.86,
            permissive_grow_ratio: 0.93,
            permissive_dark_ratio: 0.72,
            min_marker_px: 10.0,
            max_marker_frac: 0.3,
            max_hamming: 1,
            min_contrast: 25.0,
            max_runs: 1 << 20,
            max_candidates: 2048,
        }
    }
}

/// Marqueur identifié.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkerDetection {
    /// ID ArUco (0..3 pour P0).
    pub id: usize,
    /// Coins dans l'ordre OpenCV, coordonnées continues de la vue (centre de pixel en `i+0,5`).
    pub corners: [(f64, f64); 4],
    /// Distance de Hamming de la lecture au motif attendu.
    pub hamming: u32,
    /// Niveau médian de la bordure noire (codes).
    pub black: f32,
    /// Niveau médian de l'anneau blanc (codes).
    pub white: f32,
    /// Vrai si les coins ont été raffinés au sous-pixel.
    pub refined: bool,
}

impl MarkerDetection {
    /// Côté moyen du marqueur (pixels).
    pub fn side_px(&self) -> f64 {
        let c = &self.corners;
        (0..4)
            .map(|k| {
                let (a, b) = (c[k], c[(k + 1) % 4]);
                (a.0 - b.0).hypot(a.1 - b.1)
            })
            .sum::<f64>()
            / 4.0
    }

    /// Centre (moyenne des coins).
    pub fn center(&self) -> (f64, f64) {
        let c = &self.corners;
        (
            (c[0].0 + c[1].0 + c[2].0 + c[3].0) / 4.0,
            (c[0].1 + c[1].1 + c[2].1 + c[3].1) / 4.0,
        )
    }
}

/// Coordonnée comparable à `cv2.aruco` (centre du pixel `i` en `i`).
pub fn to_opencv(p: (f64, f64)) -> (f64, f64) {
    (p.0 - 0.5, p.1 - 0.5)
}

/// Région rectangulaire `[x0, x1) × [y0, y1)` en pixels pleine résolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    /// Abscisse de début.
    pub x0: usize,
    /// Ordonnée de début.
    pub y0: usize,
    /// Abscisse de fin (exclue).
    pub x1: usize,
    /// Ordonnée de fin (exclue).
    pub y1: usize,
}

#[derive(Clone, Copy, Debug)]
struct Run {
    y: u32,
    x0: u32,
    x1: u32,
    /// La plage contient au moins un pixel franchement noir (graine).
    seed: bool,
}

#[derive(Clone, Copy, Debug)]
struct CompStats {
    seeded: bool,
    area: u32,
    min_x: u32,
    max_x: u32,
    min_y: u32,
    max_y: u32,
}

/// Compteurs du dernier appel à [`Detector::detect`] (diagnostic, réglage des seuils).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DetectStats {
    /// Plages sombres.
    pub runs: usize,
    /// Composantes retenues par les filtres de taille.
    pub components: usize,
    /// Quadrilatères convexes pleins.
    pub quads: usize,
    /// Raffinements sous-pixel tentés sur des candidats (étape coûteuse).
    pub refined: usize,
    /// Lectures de grille refusées (contraste, bordure, anneau blanc).
    pub read_rejected: usize,
    /// Grilles lues ne correspondant à aucun ID.
    pub id_rejected: usize,
    /// Marqueurs acceptés.
    pub accepted: usize,
}

/// Détecteur réutilisable : tous les tampons sont conservés d'un appel à l'autre.
pub struct Detector {
    cfg: DetectorConfig,
    stats_last: DetectStats,
    small: Vec<u8>,
    block_mean: Vec<f32>,
    integral: Vec<f64>,
    thr: Vec<[u8; 2]>,
    runs: Vec<Run>,
    parent: Vec<u32>,
    stats: Vec<CompStats>,
    cand_index: Vec<u32>,
    cand_rows: Vec<(u32, u32)>,
    candidates: Vec<(u32, usize)>,
    hull_pts: Vec<(f64, f64)>,
    hull: Vec<(f64, f64)>,
    edge_pts: Vec<(f64, f64)>,
    profile: Vec<f32>,
    row_acc: Vec<u32>,
    cand_meta: Vec<(u32, usize, u32)>,
    pts: Vec<(f64, f64)>,
}

impl Default for Detector {
    fn default() -> Self {
        Self::new(DetectorConfig::default())
    }
}

impl Detector {
    /// Détecteur avec les paramètres donnés.
    pub fn new(cfg: DetectorConfig) -> Detector {
        Detector {
            cfg,
            stats_last: DetectStats::default(),
            small: Vec::new(),
            block_mean: Vec::new(),
            integral: Vec::new(),
            thr: Vec::new(),
            runs: Vec::new(),
            parent: Vec::new(),
            stats: Vec::new(),
            cand_index: Vec::new(),
            cand_rows: Vec::new(),
            candidates: Vec::new(),
            hull_pts: Vec::new(),
            hull: Vec::new(),
            edge_pts: Vec::new(),
            profile: Vec::new(),
            row_acc: Vec::new(),
            cand_meta: Vec::new(),
            pts: Vec::new(),
        }
    }

    /// Paramètres courants.
    pub fn config(&self) -> &DetectorConfig {
        &self.cfg
    }

    /// Compteurs du dernier appel à [`Detector::detect`].
    pub fn last_stats(&self) -> DetectStats {
        self.stats_last
    }

    /// Comme [`Detector::detect`] avec le seuil de croissance permissif : plus de pixels gris
    /// rattachés aux graines noires, donc des bordures de marqueurs minuscules ou très floues
    /// d'un seul tenant, au prix d'un temps de calcul plus élevé (données partiellement
    /// « sombres »). À n'employer que si la passe normale n'a pas tout trouvé.
    pub fn detect_permissive(
        &mut self,
        view: &LumaView<'_>,
        region: Option<Region>,
        decimation: usize,
        mirror: bool,
        out: &mut Vec<MarkerDetection>,
    ) {
        let normal = (self.cfg.grow_ratio, self.cfg.dark_ratio);
        self.cfg.grow_ratio = self.cfg.permissive_grow_ratio.max(normal.0);
        self.cfg.dark_ratio = self.cfg.permissive_dark_ratio.max(normal.1);
        self.detect(view, region, decimation, mirror, out);
        (self.cfg.grow_ratio, self.cfg.dark_ratio) = normal;
    }

    /// Détecte les marqueurs dans `region` (toute l'image si `None`) ; `decimation` ∈ {1, 2}
    /// fixe l'image de travail ; `mirror` indique une image miroir (l'ordre des coins d'un
    /// marqueur y est inversé). Les détections sont ajoutées à `out`, sans dédoublonnage.
    pub fn detect(
        &mut self,
        view: &LumaView<'_>,
        region: Option<Region>,
        decimation: usize,
        mirror: bool,
        out: &mut Vec<MarkerDetection>,
    ) {
        self.stats_last = DetectStats::default();
        let full = Region {
            x0: 0,
            y0: 0,
            x1: view.width(),
            y1: view.height(),
        };
        let mut reg = region.unwrap_or(full);
        reg.x1 = reg.x1.min(view.width());
        reg.y1 = reg.y1.min(view.height());
        if reg.x0 + 16 > reg.x1 || reg.y0 + 16 > reg.y1 {
            return;
        }
        let d = if decimation >= 2 { 2 } else { 1 };
        let min_dim = view.width().min(view.height()) as f64;
        let max_side_full = self.cfg.max_marker_frac * min_dim;
        let window_full = (self.cfg.window_frac * view.width() as f64).max(24.0);
        if d == 1 {
            self.detect_work(view, reg, (0.0, 0.0), 1.0, window_full, max_side_full);
        } else {
            // Réduction de la seule région, alignée sur une grille paire.
            let x0 = reg.x0 & !1;
            let y0 = reg.y0 & !1;
            let w = (reg.x1 - x0) & !1;
            let h = (reg.y1 - y0) & !1;
            let mut small = std::mem::take(&mut self.small);
            let Some(sub) = view.sub_view(x0, y0, w, h) else {
                self.small = small;
                return;
            };
            let (sw, sh) = downsample2(&sub, &mut small);
            if let Some(sv) = LumaView::new(&small, sw, sh, sw) {
                let r = Region {
                    x0: 0,
                    y0: 0,
                    x1: sw,
                    y1: sh,
                };
                self.detect_work(
                    &sv,
                    r,
                    (x0 as f64, y0 as f64),
                    2.0,
                    window_full / 2.0,
                    max_side_full,
                );
            }
            self.small = small;
        }
        // Les candidats sont lus et raffinés en pleine résolution.
        let cands = std::mem::take(&mut self.candidates);
        let hull_store = std::mem::take(&mut self.hull_pts);
        for &(_, start) in &cands {
            let quad = [
                hull_store[start],
                hull_store[start + 1],
                hull_store[start + 2],
                hull_store[start + 3],
            ];
            if let Some(det) = self.identify(view, quad, mirror) {
                self.stats_last.accepted += 1;
                out.push(det);
            }
        }
        self.candidates = cands;
        self.hull_pts = hull_store;
    }

    /// Seuillage, composantes et quadrilatères sur l'image de travail ; les quadrilatères
    /// (en coordonnées pleine résolution) sont stockés dans `hull_pts` (4 points par candidat).
    fn detect_work(
        &mut self,
        work: &LumaView<'_>,
        reg: Region,
        offset: (f64, f64),
        scale: f64,
        window_px: f64,
        max_side_full: f64,
    ) {
        self.candidates.clear();
        self.hull_pts.clear();
        let b = self.cfg.block.max(2);
        let rw = reg.x1 - reg.x0;
        let rh = reg.y1 - reg.y0;
        let bw = rw.div_ceil(b);
        let bh = rh.div_ceil(b);
        // 1. Moyennes de blocs.
        self.block_mean.clear();
        self.block_mean.resize(bw * bh, 0.0);
        let mut row_acc = std::mem::take(&mut self.row_acc);
        row_acc.clear();
        row_acc.resize(bw, 0);
        for by in 0..bh {
            row_acc.iter_mut().for_each(|v| *v = 0);
            let ys = reg.y0 + by * b;
            let ye = (ys + b).min(reg.y1);
            for y in ys..ye {
                let row = &work.row(y)[reg.x0..reg.x1];
                for (bx, chunk) in row.chunks(b).enumerate() {
                    row_acc[bx] += chunk.iter().map(|&v| u32::from(v)).sum::<u32>();
                }
            }
            for bx in 0..bw {
                let cw = (b.min(rw - bx * b)) as f32;
                let ch = (ye - ys) as f32;
                self.block_mean[by * bw + bx] = row_acc[bx] as f32 / (cw * ch);
            }
        }
        self.row_acc = row_acc;
        // 2. Moyenne locale sur (2r+1)² blocs via une image intégrale, puis seuils.
        let r = ((window_px / b as f64 - 1.0) / 2.0).round().max(1.0) as usize;
        let iw = bw + 1;
        self.integral.clear();
        self.integral.resize(iw * (bh + 1), 0.0);
        for by in 0..bh {
            let mut acc = 0.0f64;
            for bx in 0..bw {
                acc += f64::from(self.block_mean[by * bw + bx]);
                self.integral[(by + 1) * iw + bx + 1] = self.integral[by * iw + bx + 1] + acc;
            }
        }
        self.thr.clear();
        self.thr.resize(bw * bh, [0, 0]);
        for by in 0..bh {
            let ya = by.saturating_sub(r);
            let yb = (by + r + 1).min(bh);
            for bx in 0..bw {
                let xa = bx.saturating_sub(r);
                let xb = (bx + r + 1).min(bw);
                let s = self.integral[yb * iw + xb]
                    - self.integral[ya * iw + xb]
                    - self.integral[yb * iw + xa]
                    + self.integral[ya * iw + xa];
                let mean = (s / ((yb - ya) * (xb - xa)) as f64) as f32;
                let lo = (mean * self.cfg.dark_ratio).min(mean - self.cfg.min_dark_delta);
                let hi = (mean * self.cfg.grow_ratio)
                    .min(mean - 0.5 * self.cfg.min_dark_delta)
                    .max(lo);
                self.thr[by * bw + bx] = [
                    lo.clamp(0.0, 255.0).ceil() as u8,
                    hi.clamp(0.0, 255.0).ceil() as u8,
                ];
            }
        }
        // 3. Plages sombres (seuil de croissance) et union-find (8-connexité).
        self.runs.clear();
        self.parent.clear();
        let mut prev = (0usize, 0usize);
        for y in reg.y0..reg.y1 {
            let row = &work.row(y)[reg.x0..reg.x1];
            let thr_row = &self.thr[((y - reg.y0) / b) * bw..((y - reg.y0) / b + 1) * bw];
            let cur_start = self.runs.len();
            let mut start: Option<usize> = None;
            let mut seed = false;
            for (bx, chunk) in row.chunks(b).enumerate() {
                let [t_lo, t_hi] = thr_row[bx];
                for (i, &v) in chunk.iter().enumerate() {
                    let x = bx * b + i;
                    if v < t_hi {
                        if start.is_none() {
                            start = Some(x);
                            seed = false;
                        }
                        seed |= v < t_lo;
                    } else if let Some(s) = start.take() {
                        self.runs.push(Run {
                            y: y as u32,
                            x0: (reg.x0 + s) as u32,
                            x1: (reg.x0 + x) as u32,
                            seed,
                        });
                    }
                }
            }
            if let Some(s) = start {
                self.runs.push(Run {
                    y: y as u32,
                    x0: (reg.x0 + s) as u32,
                    x1: reg.x1 as u32,
                    seed,
                });
            }
            if self.runs.len() > self.cfg.max_runs {
                // Image trop texturée pour ce budget : abandon propre, aucun candidat.
                self.runs.clear();
                self.parent.clear();
                return;
            }
            for i in cur_start..self.runs.len() {
                self.parent.push(i as u32);
            }
            let mut j = prev.0;
            for i in cur_start..self.runs.len() {
                let cur = self.runs[i];
                while j < prev.1 && self.runs[j].x1 < cur.x0 {
                    j += 1;
                }
                let mut k = j;
                while k < prev.1 && self.runs[k].x0 <= cur.x1 {
                    union(&mut self.parent, i as u32, k as u32);
                    k += 1;
                }
            }
            prev = (cur_start, self.runs.len());
        }
        let n = self.runs.len();
        self.stats_last.runs += n;
        if n == 0 {
            return;
        }
        // 4. Statistiques par composante (indexées par la racine).
        for i in 0..n {
            let root = find(&mut self.parent, i as u32);
            self.parent[i] = root;
        }
        self.stats.clear();
        self.stats.resize(
            n,
            CompStats {
                seeded: false,
                area: 0,
                min_x: u32::MAX,
                max_x: 0,
                min_y: u32::MAX,
                max_y: 0,
            },
        );
        for (i, run) in self.runs.iter().enumerate() {
            let s = &mut self.stats[self.parent[i] as usize];
            s.seeded |= run.seed;
            s.area += run.x1 - run.x0;
            s.min_x = s.min_x.min(run.x0);
            s.max_x = s.max_x.max(run.x1);
            s.min_y = s.min_y.min(run.y);
            s.max_y = s.max_y.max(run.y + 1);
        }
        let min_side = self.cfg.min_marker_px / scale;
        let max_side = max_side_full / scale;
        self.cand_index.clear();
        self.cand_index.resize(n, u32::MAX);
        self.cand_rows.clear();
        let mut cand_meta = std::mem::take(&mut self.cand_meta); // (racine, début lignes, min_y)
        cand_meta.clear();
        for i in 0..n {
            if self.parent[i] as usize != i {
                continue;
            }
            let s = self.stats[i];
            let w = f64::from(s.max_x - s.min_x);
            let h = f64::from(s.max_y - s.min_y);
            let touches = s.min_x as usize <= reg.x0
                || s.min_y as usize <= reg.y0
                || s.max_x as usize >= reg.x1
                || s.max_y as usize >= reg.y1;
            if touches
                || !s.seeded
                || w.min(h) < min_side * 0.7
                || w.max(h) > max_side * 1.5
                || w.max(h) > 4.0 * w.min(h)
                || f64::from(s.area) < 0.2 * w * h
                || f64::from(s.area) < 0.2 * min_side * min_side
            {
                continue;
            }
            // Pas de plafond ici : couper au fil du balayage jetterait toutes les composantes
            // situées plus bas dans l'image (marqueurs compris) sans aucun critère. Le nombre
            // de composantes est déjà borné par `max_runs` ; le plafond `max_candidates`
            // s'applique après le test de quadrilatère, sur un critère de taille.
            self.cand_index[i] = cand_meta.len() as u32;
            cand_meta.push((i as u32, self.cand_rows.len(), s.min_y));
            let rows = (s.max_y - s.min_y) as usize;
            self.cand_rows
                .extend(std::iter::repeat_n((u32::MAX, 0u32), rows));
        }
        self.stats_last.components += cand_meta.len();
        if cand_meta.is_empty() {
            self.cand_meta = cand_meta;
            return;
        }
        for (i, run) in self.runs.iter().enumerate() {
            let k = self.cand_index[self.parent[i] as usize];
            if k == u32::MAX {
                continue;
            }
            let (_, start, min_y) = cand_meta[k as usize];
            let slot = &mut self.cand_rows[start + (run.y - min_y) as usize];
            slot.0 = slot.0.min(run.x0);
            slot.1 = slot.1.max(run.x1);
        }
        // 5. Enveloppe convexe et quadrilatère de chaque candidat.
        let mut pts = std::mem::take(&mut self.pts);
        for (ci, &(root, start, min_y)) in cand_meta.iter().enumerate() {
            let s = self.stats[root as usize];
            let rows = (s.max_y - s.min_y) as usize;
            pts.clear();
            // Niveau t (ordonnée continue) : extrémités des lignes t−1 (bord bas) et t (bord haut).
            for t in 0..=rows {
                let mut lo = u32::MAX;
                let mut hi = 0u32;
                if t > 0 {
                    let (l, r) = self.cand_rows[start + t - 1];
                    lo = lo.min(l);
                    hi = hi.max(r);
                }
                if t < rows {
                    let (l, r) = self.cand_rows[start + t];
                    lo = lo.min(l);
                    hi = hi.max(r);
                }
                if lo == u32::MAX {
                    continue;
                }
                let yy = f64::from(min_y) + t as f64;
                pts.push((f64::from(lo), yy));
                if hi > lo {
                    pts.push((f64::from(hi), yy));
                }
            }
            convex_hull_sorted(&pts, &mut self.hull);
            let Some(quad) = quad_from_hull(&self.hull, min_side * 0.5) else {
                continue;
            };
            let _ = ci;
            self.stats_last.quads += 1;
            let start_q = self.hull_pts.len();
            for p in quad {
                self.hull_pts
                    .push((offset.0 + p.0 * scale, offset.1 + p.1 * scale));
            }
            self.candidates.push((root, start_q));
        }
        self.cand_meta = cand_meta;
        self.pts = pts;
        self.cap_candidates();
    }

    /// Plafond `max_candidates` appliqué aux quadrilatères : au-delà, on garde les plus grands
    /// (aire du quadrilatère), puis on rétablit l'ordre de balayage (résultat déterministe).
    /// Les petites taches (texte, cellules de données d'un écran proche) sont les plus
    /// nombreuses ; un marqueur lisible occupe au moins `min_marker_px²` et passe avant elles,
    /// où qu'il soit dans l'image.
    fn cap_candidates(&mut self) {
        let cap = self.cfg.max_candidates;
        if self.candidates.len() <= cap {
            return;
        }
        let hull = &self.hull_pts;
        let area = |start: usize| -> f64 {
            polygon_area(&[
                hull[start],
                hull[start + 1],
                hull[start + 2],
                hull[start + 3],
            ])
            .abs()
        };
        if cap == 0 {
            self.candidates.clear();
            return;
        }
        // Les plus grands d'abord ; à aire égale, le premier dans l'ordre de balayage.
        self.candidates.select_nth_unstable_by(cap - 1, |a, b| {
            area(b.1).total_cmp(&area(a.1)).then(a.1.cmp(&b.1))
        });
        self.candidates.truncate(cap);
        self.candidates.sort_unstable_by_key(|c| c.1);
    }

    /// Raffinement sous-pixel, lecture de la grille et identification.
    ///
    /// Le quadrilatère brut vient de la zone sombre seuillée, plus petite que le marqueur sous
    /// le flou (le seuil est sous le niveau médian) : on raffine les bords **avant** de lire la
    /// grille, sinon les cellules de bordure seraient lues à moitié sur les bits intérieurs.
    fn identify(
        &mut self,
        view: &LumaView<'_>,
        quad: [(f64, f64); 4],
        mirror: bool,
    ) -> Option<MarkerDetection> {
        let quad = orient(quad, mirror);
        let min_contrast = self.cfg.min_contrast;
        // Pré-lecture brute, peu coûteuse (≈ 64 points), avant le raffinement (jusqu'à
        // 48 profils de 96 échantillons par côté) : une scène encombrée (texte, clavier,
        // carrelage) ne doit pas coûter un raffinement par tache sombre.
        let screened = match prescreen(view, &quad, min_contrast, self.cfg.max_hamming) {
            Prescreen::Plausible(q) => q,
            Prescreen::NotMarker => {
                self.stats_last.id_rejected += 1;
                return None;
            }
            Prescreen::Unreadable => {
                self.stats_last.read_rejected += 1;
                return None;
            }
        };
        self.stats_last.refined += 1;
        let refined = self.refine_corners(view, quad, None, min_contrast);
        // Lecture sur les coins raffinés ; à défaut (raffinement impossible ou lecture
        // refusée), sur les coins bruts, puis sur le quadrilatère retenu par la pré-lecture.
        let read = [
            (refined, true),
            (Some(quad), false),
            (Some(screened), false),
        ]
        .into_iter()
        .find_map(|(q, ok)| {
            let q = q?;
            read_marker(view, &q, min_contrast).map(|r| (q, r, ok))
        });
        let Some((q, r, ok)) = read else {
            self.stats_last.read_rejected += 1;
            return None;
        };
        let Some((id, rot, ham)) = match_marker(&r.bits, self.cfg.max_hamming) else {
            self.stats_last.id_rejected += 1;
            return None;
        };
        Some(MarkerDetection {
            id,
            corners: rotate_corners(&q, rot),
            hamming: ham,
            black: r.black,
            white: r.white,
            refined: ok,
        })
    }

    /// Raffinement sous-pixel des quatre coins (ordre OpenCV). Avec `lut`, les profils sont
    /// convertis en lumière linéaire et `min_contrast` s'exprime dans cette unité. `None` si
    /// un côté est illisible ou si un coin bouge de plus d'une demi-cellule.
    pub fn refine_corners(
        &mut self,
        view: &LumaView<'_>,
        corners: [(f64, f64); 4],
        lut: Option<&[f32; 256]>,
        min_contrast: f32,
    ) -> Option<[(f64, f64); 4]> {
        let side = (0..4)
            .map(|k| {
                let (a, b) = (corners[k], corners[(k + 1) % 4]);
                (a.0 - b.0).hypot(a.1 - b.1)
            })
            .sum::<f64>()
            / 4.0;
        let cell = side / 6.0;
        if cell < 1.2 {
            return None;
        }
        let center = (
            corners.iter().map(|c| c.0).sum::<f64>() / 4.0,
            corners.iter().map(|c| c.1).sum::<f64>() / 4.0,
        );
        let mut lines = [((0.0, 0.0), (0.0, 0.0)); 4];
        for (k, line) in lines.iter_mut().enumerate() {
            let a = corners[k];
            let b = corners[(k + 1) % 4];
            let len = (b.0 - a.0).hypot(b.1 - a.1);
            if len < 4.0 {
                return None;
            }
            let dir = ((b.0 - a.0) / len, (b.1 - a.1) / len);
            let mut nrm = (dir.1, -dir.0);
            let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            if nrm.0 * (mid.0 - center.0) + nrm.1 * (mid.1 - center.1) < 0.0 {
                nrm = (-nrm.0, -nrm.1);
            }
            let n_samples = (len / 1.2).round().clamp(5.0, 48.0) as usize;
            let reach = 0.85 * cell;
            let step = (cell / 10.0).clamp(0.1, 0.35);
            let n_prof = ((2.0 * reach / step).ceil() as usize + 1).min(96);
            self.edge_pts.clear();
            for s in 0..n_samples {
                let t = 0.12 + 0.76 * (s as f64 + 0.5) / n_samples as f64;
                let base = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                self.profile.clear();
                let mut ok = true;
                for i in 0..n_prof {
                    let o = -reach + i as f64 * step;
                    match view.bilinear_lut(base.0 + o * nrm.0, base.1 + o * nrm.1, lut) {
                        Some(v) => self.profile.push(v),
                        None => {
                            ok = false;
                            break;
                        }
                    }
                }
                if !ok {
                    continue;
                }
                let at = |o: f64| -> f32 {
                    let f = ((o + reach) / step).clamp(0.0, (n_prof - 1) as f64);
                    let i = (f.floor() as usize).min(n_prof - 2);
                    let fr = (f - i as f64) as f32;
                    self.profile[i] + (self.profile[i + 1] - self.profile[i]) * fr
                };
                let black = at(-0.5 * cell);
                let white = at(0.5 * cell);
                if white - black < min_contrast {
                    continue;
                }
                let mid = 0.5 * (black + white);
                // Passage le plus proche du bord présumé.
                let mut best: Option<f64> = None;
                for i in 0..n_prof - 1 {
                    let (p, q) = (self.profile[i] - mid, self.profile[i + 1] - mid);
                    if (p < 0.0 && q >= 0.0) || (p >= 0.0 && q < 0.0) {
                        let fr = f64::from(p / (p - q));
                        let o = -reach + (i as f64 + fr) * step;
                        if best.is_none_or(|bo: f64| o.abs() < bo.abs()) {
                            best = Some(o);
                        }
                    }
                }
                if let Some(o) = best {
                    self.edge_pts.push((base.0 + o * nrm.0, base.1 + o * nrm.1));
                }
            }
            if self.edge_pts.len() < 4 {
                return None;
            }
            let mut l = linalg::fit_line(&self.edge_pts)?;
            // Rejet des points aberrants (reflets, bits blancs adjacents), puis réajustement.
            let dist = |p: &(f64, f64), l: &((f64, f64), (f64, f64))| {
                let ((px, py), (dx, dy)) = *l;
                ((p.0 - px) * dy - (p.1 - py) * dx).abs()
            };
            let mut ds: Vec<f64> = self.edge_pts.iter().map(|p| dist(p, &l)).collect();
            ds.sort_by(f64::total_cmp);
            let med = ds[ds.len() / 2];
            let tol = (3.0 * med).max(0.25);
            let before = self.edge_pts.len();
            self.edge_pts.retain(|p| dist(p, &l) <= tol);
            if self.edge_pts.len() < 4 {
                return None;
            }
            if self.edge_pts.len() < before {
                l = linalg::fit_line(&self.edge_pts)?;
            }
            *line = l;
        }
        let mut out = [(0.0, 0.0); 4];
        for k in 0..4 {
            // Coin k = intersection du côté (k−1 → k) et du côté (k → k+1).
            let p = linalg::intersect_lines(lines[(k + 3) % 4], lines[k])?;
            if (p.0 - corners[k].0).hypot(p.1 - corners[k].1) > 0.6 * cell {
                return None;
            }
            out[k] = p;
        }
        Some(out)
    }
}

fn find(parent: &mut [u32], mut i: u32) -> u32 {
    while parent[i as usize] != i {
        let p = parent[i as usize];
        parent[i as usize] = parent[p as usize];
        i = p;
    }
    i
}

fn union(parent: &mut [u32], a: u32, b: u32) {
    let ra = find(parent, a);
    let rb = find(parent, b);
    if ra != rb {
        let (lo, hi) = if ra < rb { (ra, rb) } else { (rb, ra) };
        parent[hi as usize] = lo;
    }
}

fn cross(o: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
}

/// Enveloppe convexe (algorithme d'Andrew) de points déjà triés par `(y, x)`.
fn convex_hull_sorted(pts: &[(f64, f64)], hull: &mut Vec<(f64, f64)>) {
    hull.clear();
    if pts.len() < 3 {
        hull.extend_from_slice(pts);
        return;
    }
    for &p in pts {
        while hull.len() >= 2 && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0 {
            hull.pop();
        }
        hull.push(p);
    }
    let lower = hull.len() + 1;
    for &p in pts.iter().rev().skip(1) {
        while hull.len() >= lower && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0 {
            hull.pop();
        }
        hull.push(p);
    }
    hull.pop();
}

fn polygon_area(p: &[(f64, f64)]) -> f64 {
    let n = p.len();
    let mut s = 0.0;
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        s += a.0 * b.1 - b.0 * a.1;
    }
    0.5 * s
}

/// Quatre sommets extrêmes d'une enveloppe convexe ; `None` si ce n'est pas un quadrilatère
/// plein (aire du quadrilatère < 85 % de celle de l'enveloppe) ou si un côté est trop court.
fn quad_from_hull(hull: &[(f64, f64)], min_side: f64) -> Option<[(f64, f64); 4]> {
    if hull.len() < 4 {
        return None;
    }
    let n = hull.len() as f64;
    let g = (
        hull.iter().map(|p| p.0).sum::<f64>() / n,
        hull.iter().map(|p| p.1).sum::<f64>() / n,
    );
    let far = |from: (f64, f64)| {
        hull.iter()
            .copied()
            .max_by(|a, b| {
                let da = (a.0 - from.0).hypot(a.1 - from.1);
                let db = (b.0 - from.0).hypot(b.1 - from.1);
                da.total_cmp(&db)
            })
            .unwrap_or(from)
    };
    let a = far(g);
    let c = far(a);
    let (mut bp, mut bd) = (a, 0.0f64);
    let (mut dp, mut dd) = (a, 0.0f64);
    for &p in hull {
        let s = cross(a, c, p);
        if s > bd {
            bd = s;
            bp = p;
        }
        if -s > dd {
            dd = -s;
            dp = p;
        }
    }
    let ac = (c.0 - a.0).hypot(c.1 - a.1);
    if ac < 1e-9 || bd / ac < min_side * 0.35 || dd / ac < min_side * 0.35 {
        return None;
    }
    let quad = [a, bp, c, dp];
    let qa = polygon_area(&quad).abs();
    let ha = polygon_area(hull).abs();
    if ha <= 0.0 || qa < 0.85 * ha {
        return None;
    }
    for k in 0..4 {
        let (p, q) = (quad[k], quad[(k + 1) % 4]);
        if (p.0 - q.0).hypot(p.1 - q.1) < min_side {
            return None;
        }
    }
    Some(quad)
}

/// Ordonne le quadrilatère : aire signée positive (sens horaire à l'écran, y vers le bas),
/// négative pour une image miroir.
fn orient(q: [(f64, f64); 4], mirror: bool) -> [(f64, f64); 4] {
    let area = polygon_area(&q);
    if (area > 0.0) != mirror {
        q
    } else {
        [q[0], q[3], q[2], q[1]]
    }
}

/// Homographie du carré unité vers le quadrilatère `q` ((0,0)→q0, (1,0)→q1, (1,1)→q2,
/// (0,1)→q3), forme close de Heckbert.
pub(crate) fn square_to_quad(q: &[(f64, f64); 4]) -> Option<Homography> {
    let [(x0, y0), (x1, y1), (x2, y2), (x3, y3)] = *q;
    let sx = x0 - x1 + x2 - x3;
    let sy = y0 - y1 + y2 - y3;
    let (g, h) = if sx.abs() < 1e-12 && sy.abs() < 1e-12 {
        (0.0, 0.0)
    } else {
        let dx1 = x1 - x2;
        let dx2 = x3 - x2;
        let dy1 = y1 - y2;
        let dy2 = y3 - y2;
        let den = dx1 * dy2 - dx2 * dy1;
        if den.abs() < 1e-12 {
            return None;
        }
        ((sx * dy2 - dx2 * sy) / den, (dx1 * sy - sx * dy1) / den)
    };
    let m = [
        [x1 - x0 + g * x1, x3 - x0 + h * x3, x0],
        [y1 - y0 + g * y1, y3 - y0 + h * y3, y0],
        [g, h, 1.0],
    ];
    m.iter()
        .flatten()
        .all(|v| v.is_finite())
        .then_some(Homography { m })
}

struct MarkerRead {
    bits: [[u8; 4]; 4],
    black: f32,
    white: f32,
}

/// Lit la grille 6 × 6 (et l'anneau blanc) dans le quadrilatère orienté `q`.
fn read_marker(view: &LumaView<'_>, q: &[(f64, f64); 4], min_contrast: f32) -> Option<MarkerRead> {
    read_marker_with(view, q, min_contrast, true)
}

/// Comme [`read_marker`] ; `window = false` lit un seul point au centre de chaque cellule
/// (pré-lecture : quatre fois moins d'échantillons).
fn read_marker_with(
    view: &LumaView<'_>,
    q: &[(f64, f64); 4],
    min_contrast: f32,
    window: bool,
) -> Option<MarkerRead> {
    let h = square_to_quad(q)?;
    let side = (0..4)
        .map(|k| (q[k].0 - q[(k + 1) % 4].0).hypot(q[k].1 - q[(k + 1) % 4].1))
        .sum::<f64>()
        / 4.0;
    let cell_px = side / 6.0;
    // Fenêtre réduite au centre des cellules (±0,2 cellule) quand elles sont assez grandes.
    let offs: &[f64] = if window && cell_px >= 3.0 {
        &[-0.2, 0.2]
    } else {
        &[0.0]
    };
    let sample = |i: f64, j: f64| -> Option<f32> {
        let mut s = 0.0f32;
        let mut n = 0.0f32;
        for &dy in offs {
            for &dx in offs {
                let (u, v) = ((i + 0.5 + dx) / 6.0, (j + 0.5 + dy) / 6.0);
                let (x, y) = h.apply(u, v)?;
                s += view.bilinear(x, y)?;
                n += 1.0;
            }
        }
        Some(s / n)
    };
    let mut cells = [[0f32; 6]; 6];
    for (j, row) in cells.iter_mut().enumerate() {
        for (i, c) in row.iter_mut().enumerate() {
            *c = sample(i as f64, j as f64)?;
        }
    }
    let mut border = [0f32; 20];
    let mut nb = 0;
    for (j, row) in cells.iter().enumerate() {
        for (i, &v) in row.iter().enumerate() {
            if i == 0 || j == 0 || i == 5 || j == 5 {
                border[nb] = v;
                nb += 1;
            }
        }
    }
    let mut quiet = [0f32; 28];
    let mut nq = 0;
    // Anneau blanc : 8 cellules en haut et en bas (coins compris), 6 à gauche et à droite.
    let ring = (-1i32..=6)
        .flat_map(|k| [(k, -1i32), (k, 6)])
        .chain((0i32..=5).flat_map(|k| [(-1i32, k), (6, k)]));
    for (i, j) in ring {
        if let Some(v) = sample(f64::from(i), f64::from(j)) {
            quiet[nq] = v;
            nq += 1;
        }
    }
    if nq < 8 {
        return None;
    }
    let black = median(&mut border[..nb]);
    let white = median(&mut quiet[..nq]);
    if white - black < min_contrast {
        return None;
    }
    let t = 0.5 * (black + white);
    let border_err = border[..nb].iter().filter(|&&v| v >= t).count();
    let quiet_err = quiet[..nq].iter().filter(|&&v| v < t).count();
    // Tolérance proche d'OpenCV (35 % des bits de bordure) mais plus stricte : sous un flou
    // fort, une cellule de bordure entre deux bits blancs remonte vers le seuil.
    if border_err > 4 || quiet_err > nq / 5 {
        return None;
    }
    let mut bits = [[0u8; 4]; 4];
    for (j, row) in bits.iter_mut().enumerate() {
        for (i, b) in row.iter_mut().enumerate() {
            *b = u8::from(cells[j + 1][i + 1] >= t);
        }
    }
    Some(MarkerRead { bits, black, white })
}

/// Bits d'écart tolérés par la pré-lecture au-delà de `max_hamming` : la grille lue sur les
/// coins bruts (quadrilatère seuillé, coins arrondis par le flou) peut décaler une ou deux
/// cellules intérieures que le raffinement remettra en place.
const PRESCREEN_SLACK: u32 = 2;

/// Facteurs d'échelle (autour du centre) essayés par la pré-lecture : le quadrilatère seuillé
/// est un peu plus petit que le marqueur sous le flou (seuil sous le niveau médian, coins
/// arrondis), un peu plus grand avec le seuil permissif.
const PRESCREEN_SCALES: [f64; 4] = [1.0, 1.1, 1.2, 0.9];

/// Verdict de la pré-lecture d'un candidat.
enum Prescreen {
    /// Bordure et anneau lus, grille proche d'un marqueur : raffinement justifié. Porte le
    /// quadrilatère (éventuellement mis à l'échelle) qui a permis la lecture.
    Plausible([(f64, f64); 4]),
    /// Bordure et anneau lus, mais grille loin de tout marqueur : rejet sans raffinement.
    NotMarker,
    /// Aucune lecture possible (contraste, bordure ou anneau), à aucune échelle.
    Unreadable,
}

/// Pré-lecture sur les coins bruts, puis sur le quadrilatère agrandi ou réduit autour de son
/// centre. Le raffinement ne déplace un coin que d'au plus 0,6 cellule ; l'écart entre coins
/// bruts et coins vrais est surtout une homothétie (seuil, coins arrondis). Audit sur canal
/// simulé (tests de la crate, `demod_eval all`, préréglage `harsh`, 4K, flou jusqu'à 3 px) :
/// sur environ 1 500 acceptations de marqueurs par l'ancien chemin (raffinement
/// systématique), aucune n'est écartée par cette pré-lecture ; 26 ne passent qu'après mise à
/// l'échelle.
fn prescreen(
    view: &LumaView<'_>,
    quad: &[(f64, f64); 4],
    min_contrast: f32,
    max_hamming: u32,
) -> Prescreen {
    let c = (
        quad.iter().map(|p| p.0).sum::<f64>() / 4.0,
        quad.iter().map(|p| p.1).sum::<f64>() / 4.0,
    );
    let near = |bits: &[[u8; 4]; 4]| nearest_marker_distance(bits) <= max_hamming + PRESCREEN_SLACK;
    let scaled = |s: f64| quad.map(|p| (c.0 + s * (p.0 - c.0), c.1 + s * (p.1 - c.1)));
    if let Some(r) = read_marker_with(view, quad, min_contrast, false) {
        if near(&r.bits) {
            return Prescreen::Plausible(*quad);
        }
        // Bordure et anneau validés : leurs niveaux restent valables aux autres échelles, seules
        // les 16 cellules intérieures sont relues (16 points au lieu de 64).
        let t = 0.5 * (r.black + r.white);
        for s in &PRESCREEN_SCALES[1..] {
            let q = scaled(*s);
            if read_inner_bits(view, &q, t).is_some_and(|b| near(&b)) {
                return Prescreen::Plausible(q);
            }
        }
        return Prescreen::NotMarker;
    }
    let mut readable = false;
    for s in &PRESCREEN_SCALES[1..] {
        let q = scaled(*s);
        let Some(r) = read_marker_with(view, &q, min_contrast, false) else {
            continue;
        };
        readable = true;
        if near(&r.bits) {
            return Prescreen::Plausible(q);
        }
    }
    if readable {
        Prescreen::NotMarker
    } else {
        Prescreen::Unreadable
    }
}

/// Les 16 bits intérieurs lus au centre des cellules de `q`, seuillés à `t`.
fn read_inner_bits(view: &LumaView<'_>, q: &[(f64, f64); 4], t: f32) -> Option<[[u8; 4]; 4]> {
    let h = square_to_quad(q)?;
    let mut bits = [[0u8; 4]; 4];
    for (j, row) in bits.iter_mut().enumerate() {
        for (i, b) in row.iter_mut().enumerate() {
            let (x, y) = h.apply((i as f64 + 1.5) / 6.0, (j as f64 + 1.5) / 6.0)?;
            *b = u8::from(view.bilinear(x, y)? >= t);
        }
    }
    Some(bits)
}

/// Plus petite distance de Hamming entre la lecture et un motif (toutes rotations).
fn nearest_marker_distance(bits: &[[u8; 4]; 4]) -> u32 {
    let pack = |m: &[[u8; 4]; 4]| {
        m.iter()
            .flatten()
            .fold(0u16, |acc, &b| (acc << 1) | u16::from(b != 0))
    };
    let mut best = u32::MAX;
    let mut m = *bits;
    for _ in 0..4 {
        let pm = pack(&m);
        for pat in MARKER_BITS.iter() {
            best = best.min((pm ^ pack(pat)).count_ones());
        }
        m = rot4(&m);
    }
    best
}

fn median(v: &mut [f32]) -> f32 {
    v.sort_by(f32::total_cmp);
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

/// Rotation d'un quart de tour de la lecture : lecture obtenue en partant du coin suivant.
fn rot4(m: &[[u8; 4]; 4]) -> [[u8; 4]; 4] {
    let mut r = [[0u8; 4]; 4];
    for (j, row) in r.iter_mut().enumerate() {
        for (i, v) in row.iter_mut().enumerate() {
            *v = m[i][3 - j];
        }
    }
    r
}

/// `(id, rotation, hamming)` du meilleur motif ; `None` si au-delà de `max_hamming` ou si deux
/// hypothèses distinctes sont à égalité.
fn match_marker(bits: &[[u8; 4]; 4], max_hamming: u32) -> Option<(usize, usize, u32)> {
    let mut best = (u32::MAX, 0usize, 0usize);
    let mut second = u32::MAX;
    let mut m = *bits;
    for rot in 0..4 {
        for (id, pat) in MARKER_BITS.iter().enumerate() {
            let d: u32 = m
                .iter()
                .flatten()
                .zip(pat.iter().flatten())
                .map(|(a, b)| u32::from(a != b))
                .sum();
            if d < best.0 {
                second = best.0;
                best = (d, id, rot);
            } else if d < second {
                second = d;
            }
        }
        m = rot4(&m);
    }
    (best.0 <= max_hamming && second > best.0).then_some((best.1, best.2, best.0))
}

/// Coins canoniques quand la lecture correspond au motif après `rot` quarts de tour.
fn rotate_corners(q: &[(f64, f64); 4], rot: usize) -> [(f64, f64); 4] {
    [
        q[rot % 4],
        q[(rot + 1) % 4],
        q[(rot + 2) % 4],
        q[(rot + 3) % 4],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotations_are_unambiguous() {
        for (id, pat) in MARKER_BITS.iter().enumerate() {
            let mut m = *pat;
            for rot in 0..4 {
                // m = rot4⁻ʳᵒᵗ(motif) : il faut `rot` quarts de tour pour retrouver le motif.
                let got = match_marker(&m, 1).unwrap();
                assert_eq!(got.0, id);
                assert_eq!(got.1, rot, "id {id} rot {rot}");
                // Trois rot4 = rotation inverse d'un cran.
                m = rot4(&rot4(&rot4(&m)));
            }
        }
        // Distance minimale entre motifs (toutes rotations) : la correction d'un bit est sûre.
        let mut min_d = u32::MAX;
        for (a, pat_a) in MARKER_BITS.iter().enumerate() {
            let mut m = *pat_a;
            for rot in 0..4 {
                for (b, pat_b) in MARKER_BITS.iter().enumerate() {
                    if a == b && rot == 0 {
                        continue;
                    }
                    let d: u32 = m
                        .iter()
                        .flatten()
                        .zip(pat_b.iter().flatten())
                        .map(|(x, y)| u32::from(x != y))
                        .sum();
                    min_d = min_d.min(d);
                }
                m = rot4(&m);
            }
        }
        assert!(min_d >= 3, "distance minimale {min_d}");
    }

    #[test]
    fn square_to_quad_maps_corners() {
        let q = [(10.0, 12.0), (50.0, 8.0), (55.0, 60.0), (8.0, 52.0)];
        let h = square_to_quad(&q).unwrap();
        for (k, (u, v)) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
            .into_iter()
            .enumerate()
        {
            let p = h.apply(u, v).unwrap();
            assert!((p.0 - q[k].0).abs() < 1e-9 && (p.1 - q[k].1).abs() < 1e-9);
        }
    }

    #[test]
    fn hull_and_quad() {
        // Carré 10 × 10 tourné de 30° échantillonné en lignes.
        let mut pts = Vec::new();
        let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
        let corners: Vec<(f64, f64)> = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]
            .iter()
            .map(|&(x, y)| (20.0 + c * x - s * y, 5.0 + s * x + c * y))
            .collect();
        let mut ys: Vec<f64> = corners.iter().map(|p| p.1).collect();
        ys.sort_by(f64::total_cmp);
        let mut y = ys[0];
        while y <= ys[3] {
            let mut xs = Vec::new();
            for k in 0..4 {
                let (a, b) = (corners[k], corners[(k + 1) % 4]);
                if (a.1 - y) * (b.1 - y) <= 0.0 && a.1 != b.1 {
                    xs.push(a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1));
                }
            }
            xs.sort_by(f64::total_cmp);
            if let (Some(&lo), Some(&hi)) = (xs.first(), xs.last()) {
                pts.push((lo, y));
                if hi > lo {
                    pts.push((hi, y));
                }
            }
            y += 0.25;
        }
        let mut hull = Vec::new();
        convex_hull_sorted(&pts, &mut hull);
        let q = quad_from_hull(&hull, 4.0).unwrap();
        for p in q {
            let d = corners
                .iter()
                .map(|c| (c.0 - p.0).hypot(c.1 - p.1))
                .fold(f64::MAX, f64::min);
            assert!(d < 0.6, "{p:?}");
        }
        // Un triangle n'est pas un quadrilatère plein.
        let tri: [(f64, f64); 3] = [(0.0, 0.0), (10.0, 0.0), (5.0, 9.0)];
        let mut h2 = Vec::new();
        let mut sorted = tri.to_vec();
        sorted.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
        convex_hull_sorted(&sorted, &mut h2);
        assert!(quad_from_hull(&h2, 2.0).is_none());
    }
}
