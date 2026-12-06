//! Calibration photométrique et estimation du canal par voie.
//!
//! # LUT capteur → lumière linéaire
//!
//! Les étalons 0,05..0,95 (rangées haute et basse) donnent, chacun, un couple (code moyen
//! observé, niveau émis). On en tire une LUT monotone par interpolation affine par morceaux
//! (régression isotone si le bruit inverse deux étalons voisins, extrapolation par les pentes
//! extrêmes) ; la LUT d'une tuile interpole linéairement entre la rangée haute et la rangée
//! basse selon la position verticale de la tuile. Si une rangée est inexploitable (hors champ,
//! reflet, saturation), l'autre sert pour tout l'écran ; si aucune ne l'est, repli sur une
//! courbe sRGB normalisée par le noir et le blanc des marqueurs (réponse typique d'un ISP).
//!
//! # Mélange des voies
//!
//! Après le canal (flou, LUT imparfaite, rééchantillonnage), les coefficients Haar mesurés
//! `y = [B, h, v, d]` ne sont plus orthogonaux. Modèle linéaire par tuile :
//!
//! `y = M·x + c + K·z + bruit`
//!
//! où `x` ∈ {±1}⁴ sont les bits émis normalisés (0 pour une voie inactive), `c` le décalage,
//! `z` les bits décidés des macro-cellules voisines (4 voies des voisines gauche, droite, haut,
//! bas ; B des 4 diagonales ; valeurs connues sur l'anneau en damier) : le flou fait fuir les
//! sous-cellules de bord des voisines dans les nôtres. La fuite de leur moyenne B, sept fois
//! plus forte que les détails, domine dès que le flou approche la demi-sous-cellule ; mesuré
//! sur canal simulé sans bruit, c'est elle et non le bruit capteur qui limite les détails.
//!
//! Les 16 pilotes forment un plan factoriel complet 2⁴ : leur régression (sans `K`) est
//! orthogonale et non biaisée ; elle décide quelles voies sont actives et sert d'a priori. Le
//! modèle complet est ensuite réestimé sur les 784 positions par régression ridge dirigée par
//! les décisions (les pilotes avec leurs bits connus, les données avec les bits décidés),
//! puis inversé par moindres carrés pondérés. Une voie dont le SNR estimé est insuffisant ou
//! dont la colonne rend le système mal conditionné est désactivée localement.

// Boucles indexées : en algèbre linéaire dense et sur des grilles, `m[i][j]` reste plus lisible
// et plus sûr à relire que des chaînes d'itérateurs zippés.
#![allow(clippy::needless_range_loop)]

use crate::homography::Homography;
use crate::linalg;
use crate::rxprofile::{PatchSpec, RxProfile};
use crate::sample::LumaView;

/// Nombre de régresseurs d'interférence : les 4 voies des 4 voisines directes (gauche,
/// droite, haut, bas) et la voie B des 4 voisines diagonales.
pub const NEIGHBORS: usize = 20;
/// Nombre de régresseurs du modèle complet : 4 voies propres, constante, interférences.
pub const REGRESSORS: usize = 5 + NEIGHBORS;

/// Lecture des étalons : code moyen par niveau (`None` si hors image ou incohérent).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EtalonReading {
    /// Rangée haute.
    pub top: [Option<f32>; 7],
    /// Rangée basse.
    pub bottom: [Option<f32>; 7],
}

/// Échantillonne le centre de chaque étalon à travers l'homographie globale.
pub fn read_etalons(view: &LumaView<'_>, h: &Homography, profile: &RxProfile) -> EtalonReading {
    let mut r = EtalonReading::default();
    let read = |p: &PatchSpec| -> Option<f32> {
        // Zone centrale : marge de 3 sous-cellules en x, 2 en y, loin des bords flous.
        let (mx, my) = (3.0f64.min(p.w / 4.0), 2.0f64.min(p.h / 4.0));
        let mut vals = [0f32; 24];
        let mut n = 0;
        for j in 0..4 {
            for i in 0..6 {
                let x = p.x + mx + (p.w - 2.0 * mx) * (i as f64 + 0.5) / 6.0;
                let y = p.y + my + (p.h - 2.0 * my) * (j as f64 + 0.5) / 4.0;
                let (u, v) = h.apply(x, y)?;
                vals[n] = view.bilinear(u, v)?;
                n += 1;
            }
        }
        // Moyenne tronquée (un quart de chaque côté) : robuste à un reflet ponctuel.
        let s = &mut vals[..n];
        s.sort_by(f32::total_cmp);
        let q = n / 4;
        let core = &s[q..n - q];
        Some(core.iter().sum::<f32>() / core.len() as f32)
    };
    for (i, p) in profile.calib_top.iter().enumerate().take(7) {
        r.top[i] = read(p);
    }
    for (i, p) in profile.calib_bottom.iter().enumerate().take(7) {
        r.bottom[i] = read(p);
    }
    r
}

/// LUT monotone code → niveau linéaire à partir de couples `(code, niveau)`. `None` si moins
/// de 4 points exploitables, si l'ordre est grossièrement violé (occultation, reflet) ou si la
/// plage couverte est trop étroite.
pub fn lut_from_points(points: &[(f32, f32)]) -> Option<[f32; 256]> {
    let mut pts: Vec<(f32, f32)> = points
        .iter()
        .copied()
        .filter(|(c, l)| c.is_finite() && l.is_finite())
        .collect();
    if pts.len() < 4 {
        return None;
    }
    pts.sort_by(|a, b| a.1.total_cmp(&b.1));
    // Une inversion de plus de 6 codes entre niveaux croissants n'est pas du bruit.
    for w in pts.windows(2) {
        if w[1].0 < w[0].0 - 6.0 {
            return None;
        }
    }
    // Régression isotone (PAV) des codes en fonction du niveau.
    let mut blocks: Vec<(f32, f32, f32)> = Vec::new(); // (somme codes, somme niveaux, n)
    for &(c, l) in &pts {
        blocks.push((c, l, 1.0));
        while blocks.len() >= 2 {
            let n = blocks.len();
            let (a, b) = (blocks[n - 2], blocks[n - 1]);
            if a.0 / a.2 >= b.0 / b.2 {
                blocks[n - 2] = (a.0 + b.0, a.1 + b.1, a.2 + b.2);
                blocks.pop();
            } else {
                break;
            }
        }
    }
    // Points saturés (code extrême) : seul le premier d'entre eux renseigne la courbe.
    let mut knots: Vec<(f32, f32)> = blocks.iter().map(|b| (b.0 / b.2, b.1 / b.2)).collect();
    knots.retain(|k| k.0 > 0.5 && k.0 < 254.5);
    if knots.len() < 3 {
        return None;
    }
    let span = knots[knots.len() - 1].1 - knots[0].1;
    if span < 0.3 || knots[knots.len() - 1].0 - knots[0].0 < 20.0 {
        return None;
    }
    let mut lut = [0f32; 256];
    let slope = |a: (f32, f32), b: (f32, f32)| ((b.1 - a.1) / (b.0 - a.0).max(1e-3)).max(1e-5);
    let s_lo = slope(knots[0], knots[1]);
    let s_hi = slope(knots[knots.len() - 2], knots[knots.len() - 1]);
    for (code, out) in lut.iter_mut().enumerate() {
        let c = code as f32;
        let v = if c <= knots[0].0 {
            knots[0].1 + (c - knots[0].0) * s_lo
        } else if c >= knots[knots.len() - 1].0 {
            let k = knots[knots.len() - 1];
            k.1 + (c - k.0) * s_hi
        } else {
            let i = knots.windows(2).position(|w| c <= w[1].0).unwrap_or(0);
            let (a, b) = (knots[i], knots[i + 1]);
            a.1 + (c - a.0) * slope(a, b)
        };
        *out = v.clamp(-0.5, 1.5);
    }
    Some(lut)
}

/// Décodage sRGB normalisé (0..1).
fn srgb_decode(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// LUT de repli : courbe sRGB recalée pour que `black` → 0 et `white` → 1.
pub fn fallback_lut(black: f32, white: f32) -> [f32; 256] {
    let b = srgb_decode(black / 255.0);
    let w = srgb_decode(white / 255.0);
    let span = (w - b).max(1e-3);
    let mut lut = [0f32; 256];
    for (code, out) in lut.iter_mut().enumerate() {
        *out = ((srgb_decode(code as f32 / 255.0) - b) / span).clamp(-0.5, 1.5);
    }
    lut
}

/// Origine de la réponse retenue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LutSource {
    /// Les deux rangées d'étalons.
    BothRows,
    /// Une seule rangée exploitable (appliquée à tout l'écran).
    OneRow,
    /// Repli sRGB normalisé par les marqueurs.
    Fallback,
}

/// Réponse capteur → lumière : LUT des rangées haute et basse.
#[derive(Clone, Debug, PartialEq)]
pub struct ResponseModel {
    /// LUT au niveau de la rangée haute.
    pub top: Box<[f32; 256]>,
    /// LUT au niveau de la rangée basse.
    pub bottom: Box<[f32; 256]>,
    /// Ordonnées canvas des deux rangées.
    pub rows_y: (f64, f64),
    /// Origine.
    pub source: LutSource,
}

impl ResponseModel {
    /// Construit la réponse à partir des étalons, avec repli (`black`/`white` : niveaux des
    /// marqueurs en codes).
    pub fn build(
        reading: &EtalonReading,
        profile: &RxProfile,
        black: f32,
        white: f32,
    ) -> ResponseModel {
        let pts = |codes: &[Option<f32>; 7], patches: &[PatchSpec]| -> Vec<(f32, f32)> {
            codes
                .iter()
                .zip(patches)
                .filter_map(|(c, p)| c.map(|c| (c, p.level)))
                .collect()
        };
        let top = lut_from_points(&pts(&reading.top, &profile.calib_top));
        let bottom = lut_from_points(&pts(&reading.bottom, &profile.calib_bottom));
        let rows_y = profile.calib_rows_y();
        let (top, bottom, source) = match (top, bottom) {
            (Some(t), Some(b)) => (t, b, LutSource::BothRows),
            (Some(t), None) => (t, t, LutSource::OneRow),
            (None, Some(b)) => (b, b, LutSource::OneRow),
            (None, None) => {
                let f = fallback_lut(black, white);
                (f, f, LutSource::Fallback)
            }
        };
        ResponseModel {
            top: Box::new(top),
            bottom: Box::new(bottom),
            rows_y,
            source,
        }
    }

    /// LUT interpolée à l'ordonnée canvas `y`.
    pub fn lut_at(&self, y: f64, out: &mut [f32; 256]) {
        let span = self.rows_y.1 - self.rows_y.0;
        let t = if span.abs() > 1e-9 {
            ((y - self.rows_y.0) / span).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        for (o, (a, b)) in out.iter_mut().zip(self.top.iter().zip(self.bottom.iter())) {
            *o = a + (b - a) * t;
        }
    }
}

/// Accumulateur des équations normales du modèle `y = θ·φ` (4 sorties, 8 régresseurs).
#[derive(Clone, Copy, Debug, Default)]
pub struct NormalAccumulator {
    ata: [[f64; REGRESSORS]; REGRESSORS],
    aty: [[f64; REGRESSORS]; 4],
    yty: [f64; 4],
    n: usize,
}

impl NormalAccumulator {
    /// Remise à zéro.
    pub fn clear(&mut self) {
        *self = NormalAccumulator::default();
    }

    /// Ajoute une observation.
    #[inline]
    pub fn add(&mut self, phi: &[f64; REGRESSORS], y: &[f64; 4]) {
        for i in 0..REGRESSORS {
            if phi[i] == 0.0 {
                continue;
            }
            for j in i..REGRESSORS {
                self.ata[i][j] += phi[i] * phi[j];
            }
            for (r, yr) in y.iter().enumerate() {
                self.aty[r][i] += phi[i] * yr;
            }
        }
        for (r, yr) in y.iter().enumerate() {
            self.yty[r] += yr * yr;
        }
        self.n += 1;
    }

    /// Nombre d'observations.
    pub fn len(&self) -> usize {
        self.n
    }

    /// Vrai si vide.
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    /// Solution ridge `(AᵀA + Λ)θ = Aᵀy + Λθ₀` pour chaque sortie, et variance résiduelle par
    /// sortie (degrés de liberté = n − nombre de régresseurs libres).
    pub fn solve(
        &self,
        lambda: &[f64; REGRESSORS],
        prior: &[[f64; REGRESSORS]; 4],
    ) -> Option<([[f64; REGRESSORS]; 4], [f64; 4])> {
        let mut a = self.ata;
        for i in 0..REGRESSORS {
            for j in 0..i {
                a[i][j] = a[j][i];
            }
        }
        let mut a_reg = a;
        for i in 0..REGRESSORS {
            a_reg[i][i] += lambda[i];
        }
        let free = lambda.iter().filter(|&&l| l < 1e5).count();
        let dof = (self.n as f64 - free as f64).max(1.0);
        let mut theta = [[0.0; REGRESSORS]; 4];
        let mut var = [0.0; 4];
        for r in 0..4 {
            let mut b = self.aty[r];
            for i in 0..REGRESSORS {
                b[i] += lambda[i] * prior[r][i];
            }
            let t = linalg::solve(a_reg, b)?;
            // RSS = yᵀy − 2θᵀAᵀy + θᵀAᵀAθ.
            let mut rss = self.yty[r];
            for i in 0..REGRESSORS {
                rss -= 2.0 * t[i] * self.aty[r][i];
                for j in 0..REGRESSORS {
                    rss += t[i] * a[i][j] * t[j];
                }
            }
            theta[r] = t;
            var[r] = (rss.max(0.0)) / dof;
        }
        Some((theta, var))
    }
}

/// Modèle de canal d'une tuile et opérateur de décision.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaneModel {
    /// Matrice de mélange `M[sortie][voie]`.
    pub m: [[f64; 4]; 4],
    /// Décalage par sortie.
    pub c: [f64; 4],
    /// Coefficients d'interférence `K[sortie][régresseur]`.
    pub k: [[f64; NEIGHBORS]; 4],
    /// Écart-type du bruit de mesure par sortie (lumière linéaire).
    pub sigma: [f64; 4],
    /// Voies incluses dans l'inversion.
    pub active: [bool; 4],
    /// Opérateur `x̂ = G·(y − c − K·z)` (lignes des voies inactives nulles).
    pub g: [[f64; 4]; 4],
    /// Écart-type de `x̂` par voie (unités normalisées : 1 = amplitude nominale).
    pub x_sigma: [f64; 4],
}

impl Default for LaneModel {
    fn default() -> Self {
        LaneModel {
            m: [[0.0; 4]; 4],
            c: [0.0; 4],
            k: [[0.0; NEIGHBORS]; 4],
            sigma: [1.0; 4],
            active: [false; 4],
            g: [[0.0; 4]; 4],
            x_sigma: [f64::INFINITY; 4],
        }
    }
}

impl LaneModel {
    /// Construit le modèle à partir de paramètres estimés ; calcule l'opérateur de décision
    /// par moindres carrés pondérés et retire les voies mal conditionnées (SNR < `min_keep`).
    pub fn from_params(
        theta: &[[f64; REGRESSORS]; 4],
        var: &[f64; 4],
        active: [bool; 4],
        min_keep_snr: f64,
        sigma_floor: f64,
    ) -> LaneModel {
        let mut lm = LaneModel::default();
        for r in 0..4 {
            for l in 0..4 {
                lm.m[r][l] = theta[r][l];
            }
            lm.c[r] = theta[r][4];
            lm.k[r].copy_from_slice(&theta[r][5..REGRESSORS]);
            lm.sigma[r] = var[r].sqrt().max(sigma_floor);
        }
        lm.active = active;
        lm.recompute(min_keep_snr);
        lm
    }

    /// Recalcule `G` et `x_sigma` ; retire itérativement la voie la plus faible tant qu'une
    /// voie active a un SNR (= 1/σ_x̂) sous `min_keep_snr` ou que le système est singulier.
    pub fn recompute(&mut self, min_keep_snr: f64) {
        loop {
            self.g = [[0.0; 4]; 4];
            self.x_sigma = [f64::INFINITY; 4];
            if !self.active.iter().any(|&a| a) {
                return;
            }
            // Information de Fisher F = Mᵀ W M restreinte aux voies actives (identité ailleurs).
            let mut f = [[0.0; 4]; 4];
            for i in 0..4 {
                for j in 0..4 {
                    if self.active[i] && self.active[j] {
                        f[i][j] = (0..4)
                            .map(|r| self.m[r][i] * self.m[r][j] / (self.sigma[r] * self.sigma[r]))
                            .sum();
                    } else if i == j {
                        f[i][j] = 1.0;
                    }
                }
            }
            let Some(cov) = linalg::invert(f) else {
                if !self.drop_weakest() {
                    return;
                }
                continue;
            };
            let mut worst: Option<(usize, f64)> = None;
            for l in 0..4 {
                if !self.active[l] {
                    continue;
                }
                let s = cov[l][l].max(0.0).sqrt();
                self.x_sigma[l] = s;
                let snr = if s > 0.0 { 1.0 / s } else { f64::INFINITY };
                if snr < min_keep_snr && worst.is_none_or(|(_, w)| snr < w) {
                    worst = Some((l, snr));
                }
            }
            if let Some((l, _)) = worst {
                self.active[l] = false;
                continue;
            }
            for l in 0..4 {
                if !self.active[l] {
                    continue;
                }
                for r in 0..4 {
                    let mut s = 0.0;
                    for j in 0..4 {
                        if self.active[j] {
                            s += cov[l][j] * self.m[r][j];
                        }
                    }
                    self.g[l][r] = s / (self.sigma[r] * self.sigma[r]);
                }
            }
            return;
        }
    }

    fn drop_weakest(&mut self) -> bool {
        let mut best: Option<(usize, f64)> = None;
        for l in 0..4 {
            if self.active[l] {
                let gain = self.m[l][l].abs() / self.sigma[l];
                if best.is_none_or(|(_, g)| gain < g) {
                    best = Some((l, gain));
                }
            }
        }
        match best {
            Some((l, _)) => {
                self.active[l] = false;
                true
            }
            None => false,
        }
    }

    /// Estimation normalisée `x̂` d'une position, à partir de la mesure `y` et des
    /// interférences `z`.
    #[inline]
    pub fn estimate(&self, y: &[f32; 4], z: &[f32; NEIGHBORS]) -> [f32; 4] {
        let mut e = [0.0f64; 4];
        for r in 0..4 {
            let mut v = f64::from(y[r]) - self.c[r];
            for (k, zq) in self.k[r].iter().zip(z) {
                v -= k * f64::from(*zq);
            }
            e[r] = v;
        }
        let mut x = [0f32; 4];
        for l in 0..4 {
            if self.active[l] {
                x[l] = (0..4).map(|r| self.g[l][r] * e[r]).sum::<f64>() as f32;
            }
        }
        x
    }
}

/// Régression orthogonale des 16 pilotes (plan factoriel ±1) : `M[r][l] = moyenne(y_r·x_l)`,
/// `c_r = moyenne(y_r)`. Retourne aussi la variance résiduelle par sortie.
pub fn fit_pilots(y: &[[f32; 4]], x: &[[f32; 4]]) -> ([[f64; 4]; 4], [f64; 4], [f64; 4]) {
    let n = y.len().min(x.len());
    let mut m = [[0.0; 4]; 4];
    let mut c = [0.0; 4];
    let mut var = [0.0; 4];
    if n == 0 {
        return (m, c, [f64::INFINITY; 4]);
    }
    let nf = n as f64;
    for k in 0..n {
        for r in 0..4 {
            let yr = f64::from(y[k][r]);
            c[r] += yr / nf;
            for l in 0..4 {
                m[r][l] += yr * f64::from(x[k][l]) / nf;
            }
        }
    }
    for k in 0..n {
        for r in 0..4 {
            let mut pred = c[r];
            for l in 0..4 {
                pred += m[r][l] * f64::from(x[k][l]);
            }
            var[r] += (f64::from(y[k][r]) - pred).powi(2);
        }
    }
    // 5 paramètres par sortie au plus.
    let dof = (nf - 5.0).max(1.0);
    for v in &mut var {
        *v /= dof;
    }
    (m, c, var)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lut_from_srgb_like_points_is_monotone_and_accurate() {
        let levels = [0.05f32, 0.2, 0.35, 0.5, 0.65, 0.8, 0.95];
        let enc = |l: f32| 255.0 * (1.055 * l.powf(1.0 / 2.4) - 0.055);
        let pts: Vec<(f32, f32)> = levels.iter().map(|&l| (enc(l), l)).collect();
        let lut = lut_from_points(&pts).unwrap();
        for w in lut.windows(2) {
            assert!(w[1] >= w[0]);
        }
        // Erreur d'interpolation modeste entre étalons.
        for &l in &[0.3f32, 0.7] {
            let c = enc(l).round() as usize;
            assert!((lut[c] - l).abs() < 0.02, "{} vs {l}", lut[c]);
        }
        // Grosse inversion : refus ; inversion légère : corrigée.
        let mut bad = pts.clone();
        bad[3].0 = 10.0;
        assert!(lut_from_points(&bad).is_none());
        let mut noisy = pts.clone();
        noisy[3].0 = noisy[2].0 - 2.0;
        assert!(lut_from_points(&noisy).is_some());
        assert!(lut_from_points(&pts[..3]).is_none());
    }

    #[test]
    fn fallback_maps_marker_levels() {
        let f = fallback_lut(20.0, 240.0);
        assert!(f[20].abs() < 0.01 && (f[240] - 1.0).abs() < 0.01);
    }

    #[test]
    fn pilot_fit_recovers_mixing() {
        let m_true = [
            [0.2, 0.0, 0.01, 0.0],
            [0.02, 0.04, 0.0, 0.0],
            [0.0, 0.0, 0.035, 0.005],
            [0.0, 0.0, 0.0, 0.03],
        ];
        let c_true = [0.5, 0.001, -0.002, 0.0];
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        for j in 0..16usize {
            let x: [f32; 4] = std::array::from_fn(|l| if (j >> l) & 1 == 1 { 1.0 } else { -1.0 });
            let y: [f32; 4] = std::array::from_fn(|r| {
                (c_true[r] + (0..4).map(|l| m_true[r][l] * f64::from(x[l])).sum::<f64>()) as f32
            });
            xs.push(x);
            ys.push(y);
        }
        let (m, c, var) = fit_pilots(&ys, &xs);
        for r in 0..4 {
            assert!((c[r] - c_true[r]).abs() < 1e-6);
            assert!(var[r] < 1e-10);
            for l in 0..4 {
                assert!((m[r][l] - m_true[r][l]).abs() < 1e-6);
            }
        }
        let mut theta = [[0.0; REGRESSORS]; 4];
        for r in 0..4 {
            theta[r][..4].copy_from_slice(&m[r]);
            theta[r][4] = c[r];
        }
        let lm = LaneModel::from_params(&theta, &[1e-6; 4], [true; 4], 0.5, 1e-4);
        assert!(lm.active.iter().all(|&a| a));
        for k in 0..16 {
            let x = lm.estimate(&ys[k], &[0.0; NEIGHBORS]);
            for l in 0..4 {
                assert!((x[l] - xs[k][l]).abs() < 1e-3, "{x:?} {:?}", xs[k]);
            }
        }
        // Une voie sans gain est retirée.
        let mut t2 = theta;
        for row in t2.iter_mut() {
            row[3] = 0.0;
        }
        let lm2 = LaneModel::from_params(&t2, &[1e-4; 4], [true; 4], 1.0, 1e-4);
        assert!(!lm2.active[3] && lm2.active[0]);
    }

    #[test]
    fn ridge_accumulator_solves_and_reports_variance() {
        let mut acc = NormalAccumulator::default();
        let mut s = 1u64;
        for i in 0..400 {
            let mut phi = [0.0; REGRESSORS];
            phi[0] = if i % 2 == 0 { 1.0 } else { -1.0 };
            phi[4] = 1.0;
            s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            phi[5] = ((s >> 33) % 5) as f64 - 2.0;
            let y = [0.2 * phi[0] + 0.5 + 0.03 * phi[5], 0.0, 0.0, 0.0];
            acc.add(&phi, &y);
        }
        let mut lambda = [1e9; REGRESSORS];
        for l in [0, 4, 5] {
            lambda[l] = 1e-9;
        }
        let (theta, var) = acc.solve(&lambda, &[[0.0; REGRESSORS]; 4]).unwrap();
        assert!((theta[0][0] - 0.2).abs() < 1e-6);
        assert!((theta[0][4] - 0.5).abs() < 1e-6);
        assert!((theta[0][5] - 0.03).abs() < 1e-6);
        assert!(var[0] < 1e-9);
    }
}
