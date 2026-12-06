//! Optique : intégration surfacique de l'écran (table de sommes cumulées) et PSF gaussienne.

use rayon::prelude::*;

/// Approximation de erf (Abramowitz & Stegun 7.1.26, erreur absolue < 1.5e-7), suffisante
/// puisque le noyau est renormalisé ensuite.
fn erf(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * x);
    let y = 1.0
        - (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736) * t
            + 0.254_829_592)
            * t
            * (-x * x).exp();
    sign * y
}

/// Noyau gaussien 1D intégré sur chaque pixel (et non échantillonné en son centre : pour un
/// sigma inférieur au pixel, l'échantillonnage ponctuel sous-estimerait fortement l'étalement),
/// de rayon `ceil(3.5 sigma)`, normalisé à une somme exacte de 1. Sigma <= 1e-3 donne `[1.0]`.
pub fn gaussian_kernel(sigma: f64) -> Vec<f32> {
    if sigma.is_nan() || sigma <= 1e-3 {
        return vec![1.0];
    }
    let r = (3.5 * sigma).ceil().max(1.0) as i64;
    let s = sigma * std::f64::consts::SQRT_2;
    let w: Vec<f64> = (-r..=r)
        .map(|i| 0.5 * (erf((i as f64 + 0.5) / s) - erf((i as f64 - 0.5) / s)))
        .collect();
    let total: f64 = w.iter().sum();
    w.iter().map(|v| (v / total) as f32).collect()
}

/// Repli symétrique demi-échantillon (…, 1, 0 | 0, 1, …) : avec un noyau symétrique, la matrice
/// de convolution obtenue est symétrique et stochastique, donc la somme totale de l'image (et sa
/// moyenne) est conservée exactement, bords compris.
#[inline]
fn fold(i: isize, n: usize) -> usize {
    let n = n as isize;
    let m = i.rem_euclid(2 * n);
    (if m < n { m } else { 2 * n - 1 - m }) as usize
}

/// Flou gaussien séparable en place sur une image `w x h` en lumière linéaire.
pub(crate) fn blur_separable(data: &mut [f32], w: usize, h: usize, kernel: &[f32]) {
    if kernel.len() <= 1 || w == 0 || h == 0 {
        return;
    }
    let r = kernel.len() / 2;
    let mut tmp = vec![0f32; data.len()];
    tmp.par_chunks_mut(w).zip(data.par_chunks(w)).for_each_init(
        || Vec::with_capacity(w + 2 * r),
        |pad, (out, row)| {
            pad.clear();
            pad.extend((0..w + 2 * r).map(|i| row[fold(i as isize - r as isize, w)]));
            for (x, o) in out.iter_mut().enumerate() {
                let win = &pad[x..x + kernel.len()];
                *o = win.iter().zip(kernel).map(|(a, b)| a * b).sum();
            }
        },
    );
    data.par_chunks_mut(w).enumerate().for_each(|(y, out)| {
        out.fill(0.0);
        for (i, &kv) in kernel.iter().enumerate() {
            let sy = fold(y as isize + i as isize - r as isize, h);
            let src = &tmp[sy * w..(sy + 1) * w];
            for (o, s) in out.iter_mut().zip(src) {
                *o += kv * s;
            }
        }
    });
}

/// Côté maximal (en pixels écran) d'une empreinte intégrée par sommation directe.
pub(crate) const DIRECT_MAX: usize = 4;

/// Présentation prête à être échantillonnée : lumière émise (f32) et, si la géométrie l'exige
/// (forte réduction : empreintes de plus de `DIRECT_MAX` pixels écran de côté), table des
/// sommes cumulées (f64).
///
/// L'écran est une mosaïque de pixels émissifs constants par morceaux : l'intégrale de la
/// lumière sur un rectangle à bornes fractionnaires est la somme des pixels recouverts pondérés
/// par leur surface de recouvrement. Pour une petite empreinte on fait cette somme directement ;
/// pour une grande, on utilise `F(x, y)` = intégrale sur `[0, x] x [0, y]`, bilinéaire dans
/// chaque cellule et égale à la table aux coins : son interpolation bilinéaire est EXACTE.
/// Les deux chemins calculent donc la même intégrale, aux arrondis près.
pub(crate) struct PreparedFrame {
    w: usize,
    h: usize,
    light: Vec<f32>,
    sat: Option<Vec<f64>>,
}

impl PreparedFrame {
    pub(crate) fn new(light: Vec<f32>, w: usize, h: usize, with_sat: bool) -> PreparedFrame {
        let sat = with_sat.then(|| Self::build_sat(&light, w, h));
        PreparedFrame { w, h, light, sat }
    }

    fn build_sat(light: &[f32], w: usize, h: usize) -> Vec<f64> {
        let w1 = w + 1;
        let mut sat = vec![0f64; w1 * (h + 1)];
        // Sommes de lignes en parallèle, puis cumul vertical (séquentiel, vectorisable).
        sat[w1..]
            .par_chunks_mut(w1)
            .zip(light.par_chunks(w))
            .for_each(|(dst, row)| {
                let mut acc = 0f64;
                dst[0] = 0.0;
                for (d, &v) in dst[1..].iter_mut().zip(row) {
                    acc += v as f64;
                    *d = acc;
                }
            });
        for j in 1..h {
            let (prev, cur) = sat.split_at_mut((j + 1) * w1);
            let prev = &prev[j * w1..];
            for (c, p) in cur[..w1].iter_mut().zip(prev) {
                *c += p;
            }
        }
        sat
    }

    pub(crate) fn has_sat(&self) -> bool {
        self.sat.is_some()
    }

    pub(crate) fn mem_bytes(&self) -> usize {
        self.light.len() * std::mem::size_of::<f32>()
            + self
                .sat
                .as_ref()
                .map_or(0, |s| s.len() * std::mem::size_of::<f64>())
    }

    /// Intégrale de la lumière émise sur une empreinte résolue par [`Footprint::new`].
    #[inline]
    pub(crate) fn integral(&self, fp: &Footprint) -> f64 {
        match fp {
            Footprint::Small { base, nrow, wx, wy } => {
                // Largeur fixe de DIRECT_MAX colonnes (poids nuls au-delà de l'empreinte) :
                // produit scalaire sans branche, vectorisable.
                let mut acc = 0f32;
                for (r, ky) in wy.iter().enumerate().take(*nrow) {
                    let start = base + r * self.w;
                    if let Some(row) = self.light.get(start..start + DIRECT_MAX) {
                        let mut s = 0f32;
                        for c in 0..DIRECT_MAX {
                            s += row[c] * wx[c];
                        }
                        acc += ky * s;
                    }
                }
                acc as f64
            }
            Footprint::Large { x0, y0, x1, y1 } => match &self.sat {
                Some(sat) => {
                    let (cx0, cx1) = (Self::cell(*x0, self.w), Self::cell(*x1, self.w));
                    let (cy0, cy1) = (Self::cell(*y0, self.h), Self::cell(*y1, self.h));
                    let c = |a, b| Self::corner(sat, self.w, a, b);
                    c(cx1, cy1) - c(cx0, cy1) - c(cx1, cy0) + c(cx0, cy0)
                }
                None => self.integral_generic(*x0, *y0, *x1, *y1),
            },
        }
    }

    /// Somme directe pondérée sur un rectangle quelconque (repli sans table cumulée).
    fn integral_generic(&self, x0: f64, y0: f64, x1: f64, y1: f64) -> f64 {
        let (i0, i1) = (x0 as usize, (ceil_pos(x1).max(0) as usize).min(self.w));
        let (j0, j1) = (y0 as usize, (ceil_pos(y1).max(0) as usize).min(self.h));
        let mut acc = 0f64;
        for j in j0..j1 {
            let wy = y1.min(j as f64 + 1.0) - y0.max(j as f64);
            let row = &self.light[j * self.w..(j + 1) * self.w];
            let mut s = 0f64;
            for (i, &v) in row.iter().enumerate().take(i1).skip(i0) {
                s += (x1.min(i as f64 + 1.0) - x0.max(i as f64)) * v as f64;
            }
            acc += wy * s;
        }
        acc
    }

    /// Indice de cellule et fraction pour une coordonnée bornée à `[0, n]`.
    #[inline]
    fn cell(v: f64, n: usize) -> (usize, f64) {
        let v = v.clamp(0.0, n as f64);
        let i = (v as usize).min(n - 1);
        (i, v - i as f64)
    }

    #[inline]
    fn corner(sat: &[f64], w: usize, (ix, fx): (usize, f64), (iy, fy): (usize, f64)) -> f64 {
        let w1 = w + 1;
        let base = iy * w1 + ix;
        let s00 = sat[base];
        let s10 = sat[base + 1];
        let s01 = sat[base + w1];
        let s11 = sat[base + w1 + 1];
        s00 + fx * (s10 - s00) + fy * (s01 - s00) + fx * fy * (s11 - s10 - s01 + s00)
    }

    /// Intégrale sur `[x0, x1] x [y0, y1]` (zéro hors de l'écran : cadre noir).
    #[cfg(test)]
    pub(crate) fn box_integral(&self, x0: f64, y0: f64, x1: f64, y1: f64) -> f64 {
        match Footprint::new(self.w, self.h, x0, y0, x1, y1) {
            Some(fp) => self.integral(&fp),
            None => 0.0,
        }
    }
}

// Minimum/maximum sans la sémantique NaN de `f32::min` (qui coûte plusieurs instructions par
// appel) : une comparaison simple se compile en une seule instruction minss/maxsd. Les NaN
// sont écartés en amont (test `x1 > x0 && y1 > y0`).
#[inline(always)]
fn min32(a: f32, b: f32) -> f32 {
    if a < b {
        a
    } else {
        b
    }
}
#[inline(always)]
fn max32(a: f32, b: f32) -> f32 {
    if a > b {
        a
    } else {
        b
    }
}
#[inline(always)]
fn min64(a: f64, b: f64) -> f64 {
    if a < b {
        a
    } else {
        b
    }
}
#[inline(always)]
fn max64(a: f64, b: f64) -> f64 {
    if a > b {
        a
    } else {
        b
    }
}

/// Partie entière supérieure d'un réel positif borné, par troncature : `f64::ceil` est un
/// appel de bibliothèque sur la cible x86-64 de base (sans SSE4.1), trop coûteux par pixel.
#[inline]
fn ceil_pos(v: f64) -> i64 {
    let t = v as i64;
    if (t as f64) < v {
        t + 1
    } else {
        t
    }
}

/// Empreinte d'un pixel capteur sur l'écran, découpée une fois et réutilisée pour toutes les
/// présentations (de même taille) mélangées sur ce pixel.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Footprint {
    /// Au plus `DIRECT_MAX x DIRECT_MAX` pixels : indice du coin haut-gauche de la fenêtre de
    /// `DIRECT_MAX` colonnes (toujours entièrement dans l'écran), poids de recouvrement par
    /// colonne (nuls hors empreinte) et par ligne.
    Small {
        base: usize,
        nrow: usize,
        wx: [f32; DIRECT_MAX],
        wy: [f32; DIRECT_MAX],
    },
    /// Grande empreinte, bornée à l'écran.
    Large { x0: f64, y0: f64, x1: f64, y1: f64 },
}

impl Footprint {
    /// Rectangle `[x0, x1] x [y0, y1]` en coordonnées écran ; `None` s'il ne recouvre pas
    /// l'écran `w x h` (contribution nulle : le cadre est noir).
    ///
    /// Chemin chaud (un appel par pixel capteur) : conversions signées uniquement (une
    /// instruction sur x86-64, contre une séquence pour `usize <-> f64`) et poids calculés en
    /// coordonnées locales f32 sur des tableaux de taille fixe (vectorisables).
    #[inline]
    pub(crate) fn new(w: usize, h: usize, x0: f64, y0: f64, x1: f64, y1: f64) -> Option<Footprint> {
        // Les dimensions sont bornées par MAX_DIM : la conversion en i64 est exacte.
        let (wi, hi) = (w as i64, h as i64);
        let (x0, x1) = (max64(x0, 0.0), min64(x1, wi as f64));
        let (y0, y1) = (max64(y0, 0.0), min64(y1, hi as f64));
        // Comparaisons écrites pour rejeter aussi les NaN.
        if !(x1 > x0 && y1 > y0) {
            return None;
        }
        let i0 = (x0 as i64).min(wi - 1);
        let j0 = (y0 as i64).min(hi - 1);
        let ncol = (ceil_pos(x1).min(wi) - i0).max(1);
        let nrow = (ceil_pos(y1).min(hi) - j0).max(1);
        const N: i64 = DIRECT_MAX as i64;
        if ncol > N || nrow > N || wi < N {
            return Some(Footprint::Large { x0, y0, x1, y1 });
        }
        // Fenêtre de DIRECT_MAX colonnes recalée à gauche si elle déborderait de l'écran.
        let wi0 = i0.min(wi - N);
        let (ax, bx) = ((x0 - wi0 as f64) as f32, (x1 - wi0 as f64) as f32);
        let (ay, by) = ((y0 - j0 as f64) as f32, (y1 - j0 as f64) as f32);
        let mut wx = [0f32; DIRECT_MAX];
        let mut wy = [0f32; DIRECT_MAX];
        for c in 0..DIRECT_MAX {
            let lo = c as f32;
            wx[c] = max32(min32(bx, lo + 1.0) - max32(ax, lo), 0.0);
            wy[c] = max32(min32(by, lo + 1.0) - max32(ay, lo), 0.0);
        }
        Some(Footprint::Small {
            base: (j0 * wi + wi0) as usize,
            nrow: nrow as usize,
            wx,
            wy,
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Échantillonnage physique : PSF appliquée AVANT l'échantillonnage par les photosites.
//
// Le chemin par défaut intègre chaque pixel capteur sur son empreinte (préfiltre boîte), puis
// floute l'image échantillonnée. Ce n'est équivalent à la physique que si l'écran ne contient
// aucune structure plus fine que le pixel capteur. Avec une structure de sous-pixels, le flou
// optique doit atténuer cette structure AVANT le repliement, faute de quoi un battement de basse
// fréquence (moiré) traverserait un flou appliqué après coup.
//
// Pour un photosite centré en `c` (coordonnées écran), d'ouverture rectangulaire de demi-côté `a`
// et de PSF gaussienne d'écart-type `s`, le noyau d'échantillonnage le long d'un axe est
// `K = boîte(a) ⊗ N(0, s)` (normalisé). Sa primitive est, avec `psi(t) = t Phi(t) + phi(t)` :
// `G(u) = s / (2a) * (psi((u + a)/s) - psi((u - a)/s))`. Le poids d'une bande émissive `[p, q]`
// vaut exactement `G(q - c) - G(p - c)`. Le noyau étant séparable, l'intégrale sur un écran
// constant par pixel, masqué par une structure séparable, est une double somme pondérée exacte.
// ---------------------------------------------------------------------------------------------

/// Fonction d'erreur complémentaire en double précision (x >= 0) : série de Taylor de erf pour
/// x < 2,5 (termes alternés de module < 30, perte inférieure à 2 chiffres), fraction continue de
/// Laplace évaluée à rebours au-delà. Sert uniquement à construire les tables.
fn erfc_precise(x: f64) -> f64 {
    debug_assert!(x >= 0.0);
    if x < 2.5 {
        let (x2, mut term, mut sum) = (x * x, x, x);
        for n in 1..200 {
            term *= -x2 / n as f64;
            let t = term / (2 * n + 1) as f64;
            sum += t;
            if t.abs() < 1e-17 * sum.abs() {
                break;
            }
        }
        1.0 - sum * std::f64::consts::FRAC_2_SQRT_PI
    } else {
        // erfc(x) = exp(-x²)/sqrt(pi) * 1/(x + (1/2)/(x + 1/(x + (3/2)/(x + ...)))).
        let mut f = x;
        for n in (1..=120).rev() {
            f = x + (n as f64 / 2.0) / f;
        }
        (-x * x).exp() / (std::f64::consts::PI.sqrt() * f)
    }
}

/// Pas des tables de la loi normale (puissance de 2 : indices exacts).
const NORMAL_STEP: f64 = 1.0 / 512.0;
/// Borne inférieure des tables : `Phi(-9) ~ 1e-19`, `psi(-9) ~ 1e-21`.
const NORMAL_TMIN: f64 = -9.0;

/// Tables de `Phi` (fonction de répartition), `phi` (densité) et `psi` sur `[NORMAL_TMIN, 0]`,
/// interpolées par Hermite cubique (erreur d'interpolation < 1e-14 au pas 1/512).
struct NormalTables {
    cdf: Vec<f64>,
    pdf: Vec<f64>,
    psi: Vec<f64>,
}

fn normal_tables() -> &'static NormalTables {
    static T: std::sync::OnceLock<NormalTables> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let n = (-NORMAL_TMIN / NORMAL_STEP).round() as usize + 1;
        let mut t = NormalTables {
            cdf: Vec::with_capacity(n),
            pdf: Vec::with_capacity(n),
            psi: Vec::with_capacity(n),
        };
        let inv_sqrt_2pi = 1.0 / (2.0 * std::f64::consts::PI).sqrt();
        for k in 0..n {
            let x = NORMAL_TMIN + k as f64 * NORMAL_STEP;
            let cdf = 0.5 * erfc_precise(-x * std::f64::consts::FRAC_1_SQRT_2);
            let pdf = inv_sqrt_2pi * (-0.5 * x * x).exp();
            t.cdf.push(cdf);
            t.pdf.push(pdf);
            t.psi.push((x * cdf + pdf).max(0.0));
        }
        t
    })
}

/// Interpolation de Hermite cubique de `f` (dérivée `d`) au point `t` de `[NORMAL_TMIN, 0]`.
#[inline]
fn hermite(f: &[f64], d: &[f64], t: f64) -> f64 {
    let u = (t - NORMAL_TMIN) / NORMAL_STEP;
    let k = (u as usize).min(f.len() - 2);
    let x = u - k as f64;
    let (x2, x3) = (x * x, x * x * x);
    let h00 = 2.0 * x3 - 3.0 * x2 + 1.0;
    let h10 = x3 - 2.0 * x2 + x;
    let h01 = -2.0 * x3 + 3.0 * x2;
    let h11 = x3 - x2;
    h00 * f[k] + h10 * NORMAL_STEP * d[k] + h01 * f[k + 1] + h11 * NORMAL_STEP * d[k + 1]
}

/// Fonction de répartition de la loi normale centrée réduite.
pub(crate) fn normal_cdf(t: f64) -> f64 {
    let tb = normal_tables();
    let neg = |t: f64| {
        if t <= NORMAL_TMIN {
            0.0
        } else {
            hermite(&tb.cdf, &tb.pdf, t)
        }
    };
    if t > 0.0 {
        1.0 - neg(-t)
    } else {
        neg(t)
    }
}

/// `psi(t) = t Phi(t) + phi(t)`, primitive de `Phi` ; `psi(t) = t + psi(-t)` pour t > 0
/// (évite la soustraction de deux grands nombres).
pub(crate) fn normal_psi(t: f64) -> f64 {
    let tb = normal_tables();
    let neg = |t: f64| {
        if t <= NORMAL_TMIN {
            0.0
        } else {
            hermite(&tb.psi, &tb.cdf, t)
        }
    };
    if t > 0.0 {
        t + neg(-t)
    } else {
        neg(t)
    }
}

/// Noyau d'échantillonnage le long d'un axe : ouverture boîte de demi-côté `a` convoluée par une
/// gaussienne d'écart-type `s` (unités : pixels écran).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Aperture1D {
    /// Flou négligeable devant l'ouverture : boîte pure.
    Box {
        a: f64,
    },
    /// Ouverture négligeable devant le flou : gaussienne pure (échantillonnage ponctuel flouté).
    Gauss {
        s: f64,
    },
    BoxGauss {
        a: f64,
        s: f64,
    },
}

impl Aperture1D {
    pub(crate) fn new(a: f64, s: f64) -> Aperture1D {
        let a = a.max(1e-9);
        if s <= 1e-4 * a {
            Aperture1D::Box { a }
        } else if a <= 1e-3 * s {
            Aperture1D::Gauss { s }
        } else {
            Aperture1D::BoxGauss { a, s }
        }
    }

    /// Demi-largeur au-delà de laquelle la primitive vaut 0 ou 1 (à 1e-12 près).
    pub(crate) fn support(&self) -> f64 {
        match *self {
            Aperture1D::Box { a } => a,
            Aperture1D::Gauss { s } => 7.5 * s,
            Aperture1D::BoxGauss { a, s } => a + 7.5 * s,
        }
    }

    /// Primitive normalisée du noyau : 0 en -inf, 1 en +inf.
    #[inline]
    pub(crate) fn cum(&self, u: f64) -> f64 {
        match *self {
            Aperture1D::Box { a } => ((u + a) / (2.0 * a)).clamp(0.0, 1.0),
            Aperture1D::Gauss { s } => normal_cdf(u / s),
            Aperture1D::BoxGauss { a, s } => {
                let (p, q) = ((u + a) / s, (u - a) / s);
                // Pour p, q > 0 : psi(p) - psi(q) = (p - q) + psi(-p) - psi(-q), et p - q = 2a/s.
                let d = if q > 0.0 {
                    2.0 * a / s + normal_psi(-p) - normal_psi(-q)
                } else {
                    normal_psi(p) - normal_psi(q)
                };
                (s / (2.0 * a) * d).clamp(0.0, 1.0)
            }
        }
    }
}

/// Bande émissive d'une cellule unité le long d'un axe : `[start, end]` (fraction de pixel) et
/// densité relative (poids de couleur divisé par la fraction émissive).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Band {
    pub start: f64,
    pub end: f64,
    pub density: f64,
}

/// Poids par pixel écran le long d'un axe pour un photosite centré en `center` : écrit dans `out`
/// les poids des indices `first..first + out.len()` et renvoie `first` (aucun poids si le noyau
/// tombe hors de `[0, n)`).
pub(crate) fn axis_weights(
    center: f64,
    ap: &Aperture1D,
    n: usize,
    bands: &[Band],
    out: &mut Vec<f32>,
) -> usize {
    out.clear();
    let sup = ap.support();
    let lo = (center - sup).floor().max(0.0);
    let hi = (center + sup).floor().min(n as f64 - 1.0);
    // Comparaison écrite pour rejeter aussi un centre NaN.
    if hi
        .partial_cmp(&lo)
        .is_none_or(|o| o == std::cmp::Ordering::Less)
    {
        return 0;
    }
    let (first, last) = (lo as usize, hi as usize);
    // Bandes jointives couvrant le pixel entier (pixels pleins) : bornes partagées.
    if let [Band {
        start,
        end,
        density,
    }] = bands
    {
        if *start == 0.0 && *end == 1.0 {
            let mut prev = ap.cum(first as f64 - center);
            for i in first..=last {
                let next = ap.cum(i as f64 + 1.0 - center);
                out.push((density * (next - prev)) as f32);
                prev = next;
            }
            return first;
        }
    }
    for i in first..=last {
        let base = i as f64 - center;
        let w: f64 = bands
            .iter()
            .map(|b| b.density * (ap.cum(base + b.end) - ap.cum(base + b.start)))
            .sum();
        out.push(w as f32);
    }
    first
}

impl PreparedFrame {
    /// Somme `sum_j wy_j sum_i wx_i L(i, j)` sur les fenêtres de poids données.
    #[inline]
    pub(crate) fn weighted_sum(&self, x0: usize, wx: &[f32], y0: usize, wy: &[f32]) -> f64 {
        let mut acc = 0f64;
        for (r, &ky) in wy.iter().enumerate() {
            if ky == 0.0 {
                continue;
            }
            let start = (y0 + r) * self.w + x0;
            if let Some(row) = self.light.get(start..start + wx.len()) {
                let s: f32 = row.iter().zip(wx).map(|(a, b)| a * b).sum();
                acc += (ky * s) as f64;
            }
        }
        acc
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn erfc_and_normal_tables_are_precise() {
        // Valeurs de référence (erfc tabulée, 16 chiffres).
        for (x, v) in [
            (0.0, 1.0),
            (0.5, 0.479_500_122_186_953_5),
            (1.0, 0.157_299_207_050_285_1),
            (2.0, 4.677_734_981_047_266e-3),
            (2.5, 4.069_520_174_449_59e-4),
            (3.0, 2.209_049_699_858_544e-5),
            (5.0, 1.537_459_794_428_035e-12),
        ] {
            let e = erfc_precise(x);
            assert!((e - v).abs() <= 1e-15 + 1e-12 * v, "erfc({x}) = {e} vs {v}");
        }
        // Phi et psi interpolés, y compris entre deux nœuds de la table.
        for (t, v) in [
            (-1.0, 0.158_655_253_931_457_05),
            (0.3, 0.617_911_422_188_953_1),
        ] {
            assert!((normal_cdf(t) - v).abs() < 1e-12, "Phi({t})");
        }
        // Entre deux nœuds : contre le calcul direct.
        for t in [-2.345_678, -0.001_23, -7.777] {
            let direct = 0.5 * erfc_precise(-t * std::f64::consts::FRAC_1_SQRT_2);
            assert!((normal_cdf(t) - direct).abs() < 1e-13, "Phi({t})");
        }
        // psi' = Phi (différences centrées) et psi(t) - psi(-t) = t.
        for t in [-6.0, -2.1, -0.37, 0.0, 0.81, 3.3] {
            let h = 1e-5;
            let d = (normal_psi(t + h) - normal_psi(t - h)) / (2.0 * h);
            assert!((d - normal_cdf(t)).abs() < 1e-8, "psi'({t}) {d}");
            assert!((normal_psi(t) - normal_psi(-t) - t).abs() < 1e-12);
        }
        assert!((normal_psi(0.0) - 1.0 / (2.0 * std::f64::consts::PI).sqrt()).abs() < 1e-14);
    }

    #[test]
    fn aperture_primitive_matches_numerical_integration() {
        for (a, s) in [
            (0.5, 0.3),
            (0.93, 0.0),
            (0.01, 0.8),
            (0.4, 2.0),
            (1e-6, 0.5),
        ] {
            let ap = Aperture1D::new(a, s);
            assert!(ap.cum(-ap.support() - 1.0) < 1e-12);
            assert!((ap.cum(ap.support() + 1.0) - 1.0).abs() < 1e-12);
            // Intégrale numérique du noyau boîte ⊗ gauss sur [p, q].
            let (p, q) = (-0.37, 0.61);
            let kernel = |u: f64| {
                if s == 0.0 {
                    if u.abs() < a {
                        1.0 / (2.0 * a)
                    } else {
                        0.0
                    }
                } else {
                    (normal_cdf((u + a) / s) - normal_cdf((u - a) / s)) / (2.0 * a.max(1e-9))
                }
            };
            let n = 20_000;
            let num: f64 = (0..n)
                .map(|k| kernel(p + (k as f64 + 0.5) * (q - p) / n as f64) * (q - p) / n as f64)
                .sum();
            let exact = ap.cum(q) - ap.cum(p);
            assert!((num - exact).abs() < 2e-4, "a={a} s={s} : {num} vs {exact}");
        }
    }

    #[test]
    fn axis_weights_partition_unity_and_structure() {
        // Pixels pleins : la somme des poids d'un photosite intérieur vaut 1.
        let ap = Aperture1D::new(0.9, 0.4);
        let mut w = Vec::new();
        let full = [Band {
            start: 0.0,
            end: 1.0,
            density: 1.0,
        }];
        let first = axis_weights(50.3, &ap, 100, &full, &mut w);
        let s: f64 = w.iter().map(|&v| v as f64).sum();
        assert!((s - 1.0).abs() < 1e-6 && first > 0);
        // Bande unique de largeur 1/3 et densité 3 : même somme pour un noyau large, mais
        // dépendance à la phase pour un noyau étroit (c'est l'origine du moiré).
        let band = [Band {
            start: 0.1,
            end: 0.1 + 1.0 / 3.0,
            density: 3.0,
        }];
        let wide = Aperture1D::new(3.0, 1.5);
        let sum = |c: f64, ap: &Aperture1D, w: &mut Vec<f32>| {
            axis_weights(c, ap, 100, &band, w);
            w.iter().map(|&v| v as f64).sum::<f64>()
        };
        assert!((sum(50.0, &wide, &mut w) - 1.0).abs() < 1e-5);
        assert!((sum(50.37, &wide, &mut w) - 1.0).abs() < 1e-5);
        let narrow = Aperture1D::new(0.05, 0.0);
        assert!((sum(50.25, &narrow, &mut w) - 3.0).abs() < 1e-5);
        assert!(sum(50.8, &narrow, &mut w).abs() < 1e-9);
        // Hors écran : aucun poids.
        assert_eq!(axis_weights(-20.0, &ap, 100, &full, &mut w), 0);
        assert!(w.is_empty());
    }

    #[test]
    fn kernel_normalized_and_symmetric() {
        for s in [0.3, 1.0, 2.5, 3.0] {
            let k = gaussian_kernel(s);
            let sum: f64 = k.iter().map(|&v| v as f64).sum();
            assert!((sum - 1.0).abs() < 1e-6);
            for i in 0..k.len() / 2 {
                assert_eq!(k[i], k[k.len() - 1 - i]);
            }
            // Variance discrète proche de sigma^2 + 1/12 (correction de Sheppard, valable
            // dès que sigma dépasse le pixel).
            if s < 1.0 {
                continue;
            }
            let r = (k.len() / 2) as f64;
            let var: f64 = k
                .iter()
                .enumerate()
                .map(|(i, &v)| v as f64 * (i as f64 - r).powi(2))
                .sum();
            assert!(
                (var - (s * s + 1.0 / 12.0)).abs() < 0.02 * s * s + 0.01,
                "{s} {var}"
            );
        }
        assert_eq!(gaussian_kernel(0.0), vec![1.0]);
    }

    #[test]
    fn box_integral_exact_on_piecewise_constant() {
        let (w, h) = (5usize, 4usize);
        let light: Vec<f32> = (0..w * h).map(|i| (i % 7) as f32 * 0.1).collect();
        let pf = PreparedFrame::new(light.clone(), w, h, true);
        let direct = PreparedFrame::new(light.clone(), w, h, false);
        // Pixel entier.
        for j in 0..h {
            for i in 0..w {
                let v = pf.box_integral(i as f64, j as f64, i as f64 + 1.0, j as f64 + 1.0);
                assert!((v - light[j * w + i] as f64).abs() < 1e-12);
            }
        }
        // Rectangle fractionnaire contre intégration brute par surfaces de recouvrement.
        let (x0, y0, x1, y1): (f64, f64, f64, f64) = (0.3, 0.6, 3.7, 2.2);
        let mut expect = 0.0;
        for j in 0..h {
            for i in 0..w {
                let ox = (x1.min(i as f64 + 1.0) - x0.max(i as f64)).max(0.0);
                let oy = (y1.min(j as f64 + 1.0) - y0.max(j as f64)).max(0.0);
                expect += ox * oy * light[j * w + i] as f64;
            }
        }
        // Petite empreinte : somme directe en f32.
        assert!((pf.box_integral(x0, y0, x1, y1) - expect).abs() < 1e-5);
        // Repli par somme directe (sans table) et petite empreinte : même intégrale.
        assert!((direct.box_integral(x0, y0, x1, y1) - expect).abs() < 1e-5);
        let (a, b, c, d) = (1.25, 0.5, 3.75, 2.9);
        assert!((pf.box_integral(a, b, c, d) - direct.box_integral(a, b, c, d)).abs() < 1e-5);
        assert!(pf.has_sat() && !direct.has_sat());
        // Grande empreinte : table cumulée (f64) et repli générique sans table, contre brute.
        let (w, h) = (23usize, 19usize);
        let light: Vec<f32> = (0..w * h).map(|i| ((i * 31) % 17) as f32 / 16.0).collect();
        let with = PreparedFrame::new(light.clone(), w, h, true);
        let without = PreparedFrame::new(light.clone(), w, h, false);
        let (x0, y0, x1, y1): (f64, f64, f64, f64) = (-2.3, 0.6, 13.7, 25.2);
        let mut expect = 0.0;
        for j in 0..h {
            for i in 0..w {
                let ox = (x1.min(i as f64 + 1.0) - x0.max(i as f64)).max(0.0);
                let oy = (y1.min(j as f64 + 1.0) - y0.max(j as f64)).max(0.0);
                expect += ox * oy * light[j * w + i] as f64;
            }
        }
        assert!((with.box_integral(x0, y0, x1, y1) - expect).abs() < 1e-9);
        assert!((without.box_integral(x0, y0, x1, y1) - expect).abs() < 1e-9);
        // Hors écran : contribution nulle.
        assert!((pf.box_integral(-3.0, -3.0, -1.0, -1.0)).abs() < 1e-12);
    }

    #[test]
    fn blur_preserves_sum_with_symmetric_borders() {
        let (w, h) = (37usize, 23usize);
        let mut d: Vec<f32> = (0..w * h)
            .map(|i| ((i * 7919) % 101) as f32 / 100.0)
            .collect();
        let before: f64 = d.iter().map(|&v| v as f64).sum();
        blur_separable(&mut d, w, h, &gaussian_kernel(2.5));
        let after: f64 = d.iter().map(|&v| v as f64).sum();
        assert!((before - after).abs() < 1e-3 * before / (w * h) as f64 * 10.0);
    }
}
