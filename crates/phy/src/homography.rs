//! Géométrie canvas → capteur : homographie globale et raffinement local par tuile.
//!
//! # Homographie globale
//!
//! [`Homography::fit`] estime la transformation projective qui envoie les coins des marqueurs
//! (repère continu des sous-cellules du canvas, voir [`crate::profile`]) sur leurs positions
//! mesurées dans l'image (centre de pixel en `i + 0,5`). DLT normalisée de Hartley (valeur
//! propre minimale de `AᵀA`), puis quelques itérations de Gauss-Newton amorties sur l'erreur de
//! reprojection en pixels : la DLT seule minimise une erreur algébrique, biaisée dès que les
//! points sont bruités et répartis en quatre amas (les marqueurs).
//!
//! # Raffinement local par tuile
//!
//! Une homographie unique ne décrit ni la distorsion de l'objectif ni le biais résiduel des
//! coins (flou + gamma). Chaque tuile P0 porte un anneau en damier 0,25/0,75 (période deux
//! macro-cellules) : sa phase le long de chaque côté, mesurée par corrélation avec la
//! fondamentale, donne le décalage réel du motif dans la direction du côté. Les côtés haut et
//! bas donnent la correction en x, les côtés gauche et droit la correction en y, chacun en deux
//! segments. Le champ de correction de la tuile est l'interpolation bilinéaire de ces mesures
//! ([`TileWarp`]). La fondamentale d'un créneau symétrique garde sa phase sous un flou
//! symétrique et sous une non-linéarité monotone de la caméra : la mesure ne dépend ni de la LUT
//! ni du contraste.

// Boucles indexées : en algèbre linéaire dense et sur des grilles, `m[i][j]` reste plus lisible
// et plus sûr à relire que des chaînes d'itérateurs zippés.
#![allow(clippy::needless_range_loop)]

use crate::linalg;
use crate::sample::LumaView;

/// Homographie plane `p' ~ M p`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Homography {
    /// Matrice 3 × 3 ligne-major.
    pub m: [[f64; 3]; 3],
}

/// Résultat d'un ajustement : homographie et résidus de reprojection (pixels).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HomographyFit {
    /// Homographie canvas → image.
    pub h: Homography,
    /// Résidu quadratique moyen.
    pub rms_px: f64,
    /// Résidu maximal.
    pub max_px: f64,
}

/// Échec d'un ajustement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HomographyError {
    /// Moins de 4 correspondances ou tailles différentes.
    TooFewPoints,
    /// Coordonnées non finies ou configuration dégénérée.
    Degenerate,
}

impl Homography {
    /// Identité.
    pub const IDENTITY: Homography = Homography {
        m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    };

    /// Image d'un point ; `None` si le point part à l'infini.
    #[inline]
    pub fn apply(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        let m = &self.m;
        let w = m[2][0] * x + m[2][1] * y + m[2][2];
        if !w.is_finite() || w.abs() < 1e-12 {
            return None;
        }
        let u = (m[0][0] * x + m[0][1] * y + m[0][2]) / w;
        let v = (m[1][0] * x + m[1][1] * y + m[1][2]) / w;
        (u.is_finite() && v.is_finite()).then_some((u, v))
    }

    /// Jacobienne `∂(u, v)/∂(x, y)` au point `(x, y)` : `[[du/dx, du/dy], [dv/dx, dv/dy]]`.
    pub fn jacobian(&self, x: f64, y: f64) -> Option<[[f64; 2]; 2]> {
        let m = &self.m;
        let w = m[2][0] * x + m[2][1] * y + m[2][2];
        if !w.is_finite() || w.abs() < 1e-12 {
            return None;
        }
        let (u, v) = self.apply(x, y)?;
        Some([
            [(m[0][0] - u * m[2][0]) / w, (m[0][1] - u * m[2][1]) / w],
            [(m[1][0] - v * m[2][0]) / w, (m[1][1] - v * m[2][1]) / w],
        ])
    }

    /// Inverse ; `None` si singulière.
    pub fn inverse(&self) -> Option<Homography> {
        linalg::invert(self.m).map(|m| Homography { m })
    }

    /// Composition : applique d'abord `first`, puis `self`.
    pub fn after(&self, first: &Homography) -> Homography {
        let mut r = [[0.0; 3]; 3];
        for (i, row) in r.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v = (0..3).map(|k| self.m[i][k] * first.m[k][j]).sum();
            }
        }
        Homography { m: r }
    }

    /// Même transformation avec `m[2][2] = 1` quand c'est possible.
    pub fn normalized(&self) -> Homography {
        let s = self.m[2][2];
        if !s.is_finite() || s.abs() < 1e-300 {
            return *self;
        }
        let mut m = self.m;
        for v in m.iter_mut().flatten() {
            *v /= s;
        }
        Homography { m }
    }

    /// Ajustement aux moindres carrés `src[i] → dst[i]` (au moins 4 points).
    pub fn fit(src: &[(f64, f64)], dst: &[(f64, f64)]) -> Result<HomographyFit, HomographyError> {
        if src.len() != dst.len() || src.len() < 4 {
            return Err(HomographyError::TooFewPoints);
        }
        if src
            .iter()
            .chain(dst)
            .any(|(x, y)| !x.is_finite() || !y.is_finite())
        {
            return Err(HomographyError::Degenerate);
        }
        let ts = normalizing(src).ok_or(HomographyError::Degenerate)?;
        let td = normalizing(dst).ok_or(HomographyError::Degenerate)?;
        // DLT : vecteur propre de la plus petite valeur propre de AᵀA (9 × 9).
        let mut ata = [[0.0f64; 9]; 9];
        for (s, d) in src.iter().zip(dst) {
            let (x, y) = (ts.0 * (s.0 - ts.1), ts.0 * (s.1 - ts.2));
            let (u, v) = (td.0 * (d.0 - td.1), td.0 * (d.1 - td.2));
            let r1 = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, -u];
            let r2 = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, -v];
            for r in [r1, r2] {
                for i in 0..9 {
                    if r[i] == 0.0 {
                        continue;
                    }
                    for j in 0..9 {
                        ata[i][j] += r[i] * r[j];
                    }
                }
            }
        }
        let (w, v) = linalg::jacobi_eigen(ata);
        let mut k = 0;
        for i in 1..9 {
            if w[i] < w[k] {
                k = i;
            }
        }
        let mut hn = [[0.0; 3]; 3];
        for i in 0..9 {
            hn[i / 3][i % 3] = v[i][k];
        }
        let mut h = Homography { m: hn }.normalized();
        if h.m[2][2].abs() < 1e-12 {
            return Err(HomographyError::Degenerate);
        }
        // Gauss-Newton amorti (Levenberg-Marquardt) en coordonnées normalisées : les deux
        // normalisations sont des similitudes, minimiser ici revient à minimiser en pixels.
        let pts: Vec<Pair> = src
            .iter()
            .zip(dst)
            .map(|(s, d)| {
                (
                    (ts.0 * (s.0 - ts.1), ts.0 * (s.1 - ts.2)),
                    (td.0 * (d.0 - td.1), td.0 * (d.1 - td.2)),
                )
            })
            .collect();
        let mut lambda = 1e-6;
        let mut cost = reproj_cost(&h, &pts).ok_or(HomographyError::Degenerate)?;
        for _ in 0..12 {
            let Some((jtj, jtr)) = normal_equations(&h, &pts) else {
                break;
            };
            let mut improved = false;
            for _ in 0..6 {
                let mut a = jtj;
                for (i, row) in a.iter_mut().enumerate() {
                    row[i] += lambda * (1.0 + jtj[i][i]);
                }
                let Some(step) = linalg::solve(a, jtr) else {
                    lambda *= 10.0;
                    continue;
                };
                let mut cand = h;
                for (i, s) in step.iter().enumerate() {
                    cand.m[i / 3][i % 3] += s;
                }
                match reproj_cost(&cand, &pts) {
                    Some(c) if c < cost => {
                        h = cand;
                        let rel = (cost - c) / cost.max(1e-300);
                        cost = c;
                        lambda = (lambda * 0.1).max(1e-12);
                        improved = rel > 1e-10;
                        break;
                    }
                    _ => lambda *= 10.0,
                }
            }
            if !improved {
                break;
            }
        }
        // Dénormalisation : H = Td⁻¹ · Hn · Ts.
        let ts_m = Homography {
            m: [
                [ts.0, 0.0, -ts.0 * ts.1],
                [0.0, ts.0, -ts.0 * ts.2],
                [0.0, 0.0, 1.0],
            ],
        };
        let td_inv = Homography {
            m: [
                [1.0 / td.0, 0.0, td.1],
                [0.0, 1.0 / td.0, td.2],
                [0.0, 0.0, 1.0],
            ],
        };
        let full = td_inv.after(&h.after(&ts_m)).normalized();
        if full.m.iter().flatten().any(|v| !v.is_finite()) {
            return Err(HomographyError::Degenerate);
        }
        let (mut sum, mut max) = (0.0f64, 0.0f64);
        for (s, d) in src.iter().zip(dst) {
            let (u, v) = full.apply(s.0, s.1).ok_or(HomographyError::Degenerate)?;
            let e = (u - d.0).hypot(v - d.1);
            sum += e * e;
            max = max.max(e);
        }
        Ok(HomographyFit {
            h: full,
            rms_px: (sum / src.len() as f64).sqrt(),
            max_px: max,
        })
    }
}

/// Normalisation de Hartley : `(échelle, cx, cy)` telle que les points centrés aient une
/// distance moyenne √2 à l'origine.
fn normalizing(pts: &[(f64, f64)]) -> Option<(f64, f64, f64)> {
    let n = pts.len() as f64;
    let cx = pts.iter().map(|p| p.0).sum::<f64>() / n;
    let cy = pts.iter().map(|p| p.1).sum::<f64>() / n;
    let d = pts.iter().map(|p| (p.0 - cx).hypot(p.1 - cy)).sum::<f64>() / n;
    if d.is_nan() || d <= 1e-12 || !d.is_finite() {
        return None;
    }
    Some((std::f64::consts::SQRT_2 / d, cx, cy))
}

/// Correspondance (point source, point image).
type Pair = ((f64, f64), (f64, f64));

fn reproj_cost(h: &Homography, pts: &[Pair]) -> Option<f64> {
    let mut c = 0.0;
    for &((x, y), (u, v)) in pts {
        let (pu, pv) = h.apply(x, y)?;
        c += (pu - u).powi(2) + (pv - v).powi(2);
    }
    c.is_finite().then_some(c)
}

/// Équations normales `JᵀJ`, `Jᵀr` des 8 paramètres libres (`m[2][2]` fixé à 1 : on n'utilise
/// que les 8 premiers coefficients, le 9e reste à 1).
fn normal_equations(h: &Homography, pts: &[Pair]) -> Option<([[f64; 8]; 8], [f64; 8])> {
    let mut jtj = [[0.0; 8]; 8];
    let mut jtr = [0.0; 8];
    let m = &h.m;
    for &((x, y), (u, v)) in pts {
        let w = m[2][0] * x + m[2][1] * y + m[2][2];
        if w.abs() < 1e-12 {
            return None;
        }
        let pu = (m[0][0] * x + m[0][1] * y + m[0][2]) / w;
        let pv = (m[1][0] * x + m[1][1] * y + m[1][2]) / w;
        let ju = [
            x / w,
            y / w,
            1.0 / w,
            0.0,
            0.0,
            0.0,
            -pu * x / w,
            -pu * y / w,
        ];
        let jv = [
            0.0,
            0.0,
            0.0,
            x / w,
            y / w,
            1.0 / w,
            -pv * x / w,
            -pv * y / w,
        ];
        let (ru, rv) = (u - pu, v - pv);
        for i in 0..8 {
            jtr[i] += ju[i] * ru + jv[i] * rv;
            for j in 0..8 {
                jtj[i][j] += ju[i] * ju[j] + jv[i] * jv[j];
            }
        }
    }
    Some((jtj, jtr))
}

/// Mesures de phase d'une tuile, en sous-cellules du canvas. Indices `[0]` / `[1]` = premier /
/// second segment de chaque côté (gauche → droite, haut → bas).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RingCorrection {
    /// Décalage en x mesuré sur l'anneau haut.
    pub dx_top: [f64; 2],
    /// Décalage en x mesuré sur l'anneau bas.
    pub dx_bottom: [f64; 2],
    /// Décalage en y mesuré sur l'anneau gauche.
    pub dy_left: [f64; 2],
    /// Décalage en y mesuré sur l'anneau droit.
    pub dy_right: [f64; 2],
}

/// Géométrie de l'anneau en damier d'une tuile, en sous-cellules locales à la tuile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingGeometry {
    /// Côté de la tuile (64 pour P0).
    pub tile_side: f64,
    /// Coordonnée du centre de l'anneau interne côté haut/gauche (3 pour P0 : macro-cellule 1).
    pub ring_near: f64,
    /// Coordonnée du centre de l'anneau interne côté bas/droit (61 pour P0 : macro-cellule 30).
    pub ring_far: f64,
    /// Début et fin de la zone de mesure le long d'un côté (4 et 60 pour P0).
    pub span: (f64, f64),
    /// Période du damier le long d'un côté (4 sous-cellules).
    pub period: f64,
    /// Signe du créneau : `+1` si la cellule commençant en `span.0` sur l'anneau haut est claire
    /// et que le même motif se retrouve sur l'anneau gauche ; les anneaux bas et droit sont
    /// alors inversés (parité de `x + y`).
    pub phase_sign: f64,
}

/// Transformation locale d'une tuile : `image = H(p + s(p))` où `p` est un point du canvas
/// (sous-cellules) et `s` le champ de correction interpolé des mesures d'anneau.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileWarp {
    /// Homographie globale canvas → image.
    pub h: Homography,
    /// Origine de la tuile dans le canvas (sous-cellules).
    pub origin: (f64, f64),
    /// Géométrie de l'anneau.
    pub ring: RingGeometry,
    /// Corrections mesurées.
    pub corr: RingCorrection,
    /// Qualité de la dernière mesure : amplitude relative minimale de la fondamentale sur les
    /// huit segments (0 = rien mesuré, ~1 = damier net).
    pub quality: f64,
}

impl TileWarp {
    /// Transformation sans correction.
    pub fn new(h: Homography, origin: (f64, f64), ring: RingGeometry) -> TileWarp {
        TileWarp {
            h,
            origin,
            ring,
            corr: RingCorrection::default(),
            quality: 0.0,
        }
    }

    /// Correction `s(p)` au point local `(lx, ly)` (sous-cellules locales).
    #[inline]
    pub fn correction(&self, lx: f64, ly: f64) -> (f64, f64) {
        let r = &self.ring;
        let len = r.span.1 - r.span.0;
        let c0 = r.span.0 + len * 0.25;
        let c1 = r.span.0 + len * 0.75;
        let tx = (lx - c0) / (c1 - c0);
        let ty = (ly - c0) / (c1 - c0);
        let lerp = |a: [f64; 2], t: f64| a[0] + (a[1] - a[0]) * t;
        let v = ((ly - r.ring_near) / (r.ring_far - r.ring_near)).clamp(-0.1, 1.1);
        let u = ((lx - r.ring_near) / (r.ring_far - r.ring_near)).clamp(-0.1, 1.1);
        let c = &self.corr;
        let sx = (1.0 - v) * lerp(c.dx_top, tx) + v * lerp(c.dx_bottom, tx);
        let sy = (1.0 - u) * lerp(c.dy_left, ty) + u * lerp(c.dy_right, ty);
        (sx, sy)
    }

    /// Image du point local `(lx, ly)` de la tuile.
    #[inline]
    pub fn map_local(&self, lx: f64, ly: f64) -> Option<(f64, f64)> {
        let (sx, sy) = self.correction(lx, ly);
        self.h
            .apply(self.origin.0 + lx + sx, self.origin.1 + ly + sy)
    }

    /// Mesure (ou remesure) les corrections sur l'anneau en damier, `iterations` fois : chaque
    /// passe rééchantillonne l'anneau avec la correction précédente, ce qui élimine le biais
    /// de la composante perpendiculaire. Retourne la qualité de la dernière passe.
    pub fn refine(&mut self, view: &LumaView<'_>, iterations: usize) -> f64 {
        for _ in 0..iterations {
            let Some((meas, q)) = self.measure(view) else {
                self.quality = 0.0;
                return 0.0;
            };
            self.quality = q;
            // Un segment illisible (occultation, reflet) garde la valeur interpolée courante.
            let c = self.corr;
            let mut flat = [
                c.dx_top[0],
                c.dx_top[1],
                c.dx_bottom[0],
                c.dx_bottom[1],
                c.dy_left[0],
                c.dy_left[1],
                c.dy_right[0],
                c.dy_right[1],
            ];
            for (v, m) in flat.iter_mut().zip(meas) {
                if let Some(delta) = m {
                    *v += delta;
                }
            }
            self.corr = RingCorrection {
                dx_top: [flat[0], flat[1]],
                dx_bottom: [flat[2], flat[3]],
                dy_left: [flat[4], flat[5]],
                dy_right: [flat[6], flat[7]],
            };
        }
        self.quality
    }

    /// Une passe de mesure : pour chacun des 8 segments, décalage résiduel (sous-cellules) et
    /// amplitude relative. `None` si l'anneau sort de l'image.
    fn measure(&self, view: &LumaView<'_>) -> Option<([Option<f64>; 8], f64)> {
        let r = self.ring;
        let len = r.span.1 - r.span.0;
        let half = len / 2.0;
        // Lignes d'échantillonnage réparties dans l'épaisseur de l'anneau (une macro-cellule).
        const ACROSS: [f64; 3] = [-0.45, 0.0, 0.45];
        // Pas d'un quart de sous-cellule : 16 échantillons par période, assez pour que la
        // corrélation discrète soit exacte sur la fondamentale.
        let step = r.period / 16.0;
        let n_along = (half / step).round() as usize;
        let mut out = [None; 8];
        let mut min_q = f64::INFINITY;
        let omega = 2.0 * std::f64::consts::PI / r.period;
        for (side, slot_pair) in [(0usize, 0usize), (1, 2), (2, 4), (3, 6)] {
            // side 0 = haut, 1 = bas, 2 = gauche, 3 = droite.
            let (fixed, along_x, sign) = match side {
                0 => (r.ring_near, true, r.phase_sign),
                1 => (r.ring_far, true, -r.phase_sign),
                2 => (r.ring_near, false, r.phase_sign),
                _ => (r.ring_far, false, -r.phase_sign),
            };
            for seg in 0..2 {
                let start = r.span.0 + seg as f64 * half;
                let (mut re, mut im, mut sum, mut sum2, mut n) = (0.0, 0.0, 0.0, 0.0, 0usize);
                for a in ACROSS {
                    for i in 0..n_along {
                        let t = start + (i as f64 + 0.5) * step;
                        let (lx, ly) = if along_x {
                            (t, fixed + a)
                        } else {
                            (fixed + a, t)
                        };
                        let (px, py) = self.map_local(lx, ly)?;
                        let val = f64::from(view.bilinear(px, py)?);
                        // Phase relative au début de la zone, qui commence par une cellule
                        // « claire » quand sign > 0.
                        let ph = omega * (t - r.span.0);
                        re += val * ph.cos();
                        im += val * ph.sin();
                        sum += val;
                        sum2 += val * val;
                        n += 1;
                    }
                }
                let nf = n as f64;
                let mean = sum / nf;
                let var = (sum2 / nf - mean * mean).max(0.0);
                // Observé : v(τ) = a + b·s(τ − δ), s = +1 sur [0, P/2), dont la fondamentale
                // vaut (4b/π)·sin(ω(τ − δ)). Avec Z = Σ v·e^{iωτ}, le terme en e^{2iωτ} s'annule
                // sur un nombre entier de périodes et il reste Z ≈ N·(2b/π)·e^{i(ωδ + π/2)} :
                // δ = (arg Z − π/2)/ω. Un anneau inversé (b < 0) se ramène au cas b > 0 par
                // `sign`.
                let z_re = re * sign;
                let z_im = im * sign;
                let amp = z_re.hypot(z_im) / nf;
                // Rapport à l'amplitude attendue d'un créneau pur de même variance (2b/π avec
                // b = √var) : ≈ 1 pour un damier net (1,11 s'il est arrondi en sinusoïde par le
                // flou), proche de 0 si l'anneau est occulté ou noyé dans le bruit.
                let q = if var > 1e-9 {
                    amp / ((2.0 / std::f64::consts::PI) * var.sqrt())
                } else {
                    0.0
                };
                min_q = min_q.min(q);
                let phase = z_im.atan2(z_re);
                let mut delta = (phase - std::f64::consts::FRAC_PI_2) / omega;
                let p = r.period;
                delta = (delta + p / 2.0).rem_euclid(p) - p / 2.0;
                if q > 0.25 && delta.is_finite() {
                    out[slot_pair + seg] = Some(delta);
                }
            }
        }
        Some((out, if min_q.is_finite() { min_q } else { 0.0 }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_recovers_exact_homography() {
        let truth = Homography {
            m: [[3.1, 0.2, 120.0], [-0.15, 2.9, 80.0], [1e-4, -2e-4, 1.0]],
        };
        let src: Vec<(f64, f64)> = [
            (2.0, 2.0),
            (14.0, 2.0),
            (14.0, 14.0),
            (2.0, 14.0),
            (402.0, 2.0),
            (414.0, 14.0),
            (402.0, 210.0),
            (2.0, 222.0),
            (14.0, 210.0),
        ]
        .to_vec();
        let dst: Vec<(f64, f64)> = src.iter().map(|p| truth.apply(p.0, p.1).unwrap()).collect();
        let fit = Homography::fit(&src, &dst).unwrap();
        assert!(fit.rms_px < 1e-6, "{fit:?}");
        for p in &src {
            let a = fit.h.apply(p.0, p.1).unwrap();
            let b = truth.apply(p.0, p.1).unwrap();
            assert!((a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6);
        }
        assert_eq!(
            Homography::fit(&src[..3], &dst[..3]),
            Err(HomographyError::TooFewPoints)
        );
        let inv = fit.h.inverse().unwrap();
        let (x, y) = inv.apply(dst[2].0, dst[2].1).unwrap();
        assert!((x - 14.0).abs() < 1e-6 && (y - 14.0).abs() < 1e-6);
    }

    #[test]
    fn fit_least_squares_with_noise() {
        let truth = Homography {
            m: [[4.0, 0.0, 10.0], [0.0, 4.0, 20.0], [0.0, 0.0, 1.0]],
        };
        let mut src = Vec::new();
        let mut dst = Vec::new();
        let mut k = 0u32;
        for &(x, y) in &[(0.0, 0.0), (400.0, 0.0), (400.0, 200.0), (0.0, 200.0)] {
            for d in 0..4 {
                let p = (x + (d % 2) as f64 * 12.0, y + (d / 2) as f64 * 12.0);
                let q = truth.apply(p.0, p.1).unwrap();
                k = k.wrapping_mul(1_103_515_245).wrapping_add(12345);
                let n = ((k >> 16) % 100) as f64 / 100.0 - 0.5;
                src.push(p);
                dst.push((q.0 + 0.2 * n, q.1 - 0.2 * n));
            }
        }
        let fit = Homography::fit(&src, &dst).unwrap();
        assert!(fit.rms_px < 0.2 && fit.max_px < 0.3, "{fit:?}");
    }

    #[test]
    fn jacobian_matches_finite_differences() {
        let h = Homography {
            m: [[2.0, 0.3, 5.0], [0.1, 1.8, 7.0], [1e-3, 2e-3, 1.0]],
        };
        let j = h.jacobian(10.0, 20.0).unwrap();
        let e = 1e-6;
        let a = h.apply(10.0 + e, 20.0).unwrap();
        let b = h.apply(10.0 - e, 20.0).unwrap();
        assert!(((a.0 - b.0) / (2.0 * e) - j[0][0]).abs() < 1e-6);
        assert!(((a.1 - b.1) / (2.0 * e) - j[1][0]).abs() < 1e-6);
    }
}
