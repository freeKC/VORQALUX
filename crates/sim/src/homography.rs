//! Homographies planes 3x3 (f64).
//!
//! Convention de coordonnées continues : le pixel `(i, j)` couvre `[i, i+1) x [j, j+1)`,
//! son centre est donc `(i + 0.5, j + 0.5)`. Ainsi l'identité entre deux grilles de même taille
//! fait coïncider exactement les pixels, sans demi-pixel de décalage.

use serde::{Deserialize, Serialize};

use crate::error::{check_range, SimError};

/// Homographie `p' ~ M p` en coordonnées homogènes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Homography {
    pub m: [[f64; 3]; 3],
}

/// Pose d'un écran vu par une caméra sténopé (constructeur « écran vu par une caméra »).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenView {
    /// Échelle d'occupation : 1.0 = l'écran, vu de face, remplit exactement le capteur dans sa
    /// dimension limitante (rapport d'aspect conservé).
    pub occupancy: f64,
    /// Rotation dans le plan image (roulis), en degrés.
    pub rotation_deg: f64,
    /// Inclinaison autour de l'axe vertical de l'écran, en degrés.
    pub yaw_deg: f64,
    /// Inclinaison autour de l'axe horizontal de l'écran, en degrés.
    pub pitch_deg: f64,
    /// Décalage du centre de l'écran dans l'image, en pixels capteur.
    pub offset_x_px: f64,
    pub offset_y_px: f64,
    /// Champ horizontal de la caméra (fixe la force de la perspective pour un même cadrage).
    pub hfov_deg: f64,
}

impl Default for ScreenView {
    fn default() -> Self {
        ScreenView {
            occupancy: 1.0,
            rotation_deg: 0.0,
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            offset_x_px: 0.0,
            offset_y_px: 0.0,
            hfov_deg: 70.0,
        }
    }
}

impl ScreenView {
    /// Vérifie les domaines (inclinaisons < 80° : au-delà l'écran est vu par la tranche).
    pub fn validate(&self) -> Result<(), SimError> {
        check_range("view.occupancy", self.occupancy, 1e-3, 16.0)?;
        check_range("view.rotation_deg", self.rotation_deg, -360.0, 360.0)?;
        check_range("view.yaw_deg", self.yaw_deg, -80.0, 80.0)?;
        check_range("view.pitch_deg", self.pitch_deg, -80.0, 80.0)?;
        check_range("view.offset_x_px", self.offset_x_px, -1e6, 1e6)?;
        check_range("view.offset_y_px", self.offset_y_px, -1e6, 1e6)?;
        check_range("view.hfov_deg", self.hfov_deg, 1.0, 170.0)?;
        Ok(())
    }
}

fn mat_mul(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut r = [[0.0; 3]; 3];
    for (i, row) in r.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    r
}

impl Homography {
    pub const IDENTITY: Homography = Homography {
        m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    };

    /// Construit depuis une matrice ; refuse les coefficients non finis et les matrices singulières.
    pub fn from_matrix(m: [[f64; 3]; 3]) -> Result<Self, SimError> {
        if m.iter().flatten().any(|v| !v.is_finite()) {
            return Err(SimError::DegenerateHomography(
                "coefficient non fini".into(),
            ));
        }
        let h = Homography { m };
        let det = h.determinant();
        let scale = m.iter().flatten().fold(0.0f64, |a, v| a.max(v.abs()));
        if scale == 0.0 || det.abs() <= 1e-14 * scale.powi(3) {
            return Err(SimError::DegenerateHomography("matrice singulière".into()));
        }
        Ok(h)
    }

    /// Translation pure.
    pub fn translation(dx: f64, dy: f64) -> Self {
        Homography {
            m: [[1.0, 0.0, dx], [0.0, 1.0, dy], [0.0, 0.0, 1.0]],
        }
    }

    /// Mise à l'échelle autour de l'origine.
    pub fn scaling(sx: f64, sy: f64) -> Self {
        Homography {
            m: [[sx, 0.0, 0.0], [0.0, sy, 0.0], [0.0, 0.0, 1.0]],
        }
    }

    pub fn determinant(&self) -> f64 {
        let m = &self.m;
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    }

    /// Produit matriciel `self * rhs` : applique d'abord `rhs`, puis `self`.
    pub fn compose(&self, rhs: &Homography) -> Homography {
        Homography {
            m: mat_mul(&self.m, &rhs.m),
        }
    }

    /// Enchaînement lisible : applique `self`, puis `next`.
    pub fn then(&self, next: &Homography) -> Homography {
        next.compose(self)
    }

    /// Inverse par la comatrice ; `None` si singulière.
    pub fn inverse(&self) -> Option<Homography> {
        let m = &self.m;
        let det = self.determinant();
        if !det.is_finite() || det == 0.0 {
            return None;
        }
        let inv_det = 1.0 / det;
        let c = [
            [
                m[1][1] * m[2][2] - m[1][2] * m[2][1],
                m[0][2] * m[2][1] - m[0][1] * m[2][2],
                m[0][1] * m[1][2] - m[0][2] * m[1][1],
            ],
            [
                m[1][2] * m[2][0] - m[1][0] * m[2][2],
                m[0][0] * m[2][2] - m[0][2] * m[2][0],
                m[0][2] * m[1][0] - m[0][0] * m[1][2],
            ],
            [
                m[1][0] * m[2][1] - m[1][1] * m[2][0],
                m[0][1] * m[2][0] - m[0][0] * m[2][1],
                m[0][0] * m[1][1] - m[0][1] * m[1][0],
            ],
        ];
        let mut r = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                r[i][j] = c[i][j] * inv_det;
            }
        }
        if r.iter().flatten().any(|v| !v.is_finite()) {
            return None;
        }
        Some(Homography { m: r })
    }

    /// Coordonnées homogènes `M (x, y, 1)`.
    #[inline]
    pub fn apply_homogeneous(&self, x: f64, y: f64) -> [f64; 3] {
        let m = &self.m;
        [
            m[0][0] * x + m[0][1] * y + m[0][2],
            m[1][0] * x + m[1][1] * y + m[1][2],
            m[2][0] * x + m[2][1] * y + m[2][2],
        ]
    }

    /// Image d'un point ; `None` si le point part à l'infini (w ~ 0).
    pub fn apply(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        let [u, v, w] = self.apply_homogeneous(x, y);
        if !w.is_finite() || w.abs() < 1e-12 {
            return None;
        }
        let (px, py) = (u / w, v / w);
        (px.is_finite() && py.is_finite()).then_some((px, py))
    }

    /// Renormalise pour que `m[2][2] = 1` lorsque c'est possible (comparaisons lisibles).
    pub fn normalized(&self) -> Homography {
        let s = self.m[2][2];
        if s.abs() < 1e-300 || !s.is_finite() {
            return *self;
        }
        let mut r = self.m;
        for v in r.iter_mut().flatten() {
            *v /= s;
        }
        Homography { m: r }
    }

    /// Retourne l'homographie (même transformation projective) mise à l'échelle pour que la
    /// coordonnée homogène w soit positive au point `(x, y)`. Sert à distinguer, après
    /// inversion, les rayons qui touchent le plan de l'écran devant la caméra (w > 0) de ceux
    /// qui le coupent derrière elle (au-delà de l'horizon).
    pub fn oriented_positive_at(&self, x: f64, y: f64) -> Homography {
        let w = self.apply_homogeneous(x, y)[2];
        if w < 0.0 {
            let mut r = self.m;
            for v in r.iter_mut().flatten() {
                *v = -*v;
            }
            Homography { m: r }
        } else {
            *self
        }
    }

    /// Homographie envoyant exactement les 4 points `src` sur les 4 points `dst` (DLT avec
    /// normalisation de Hartley pour le conditionnement).
    pub fn from_correspondences(
        src: &[(f64, f64); 4],
        dst: &[(f64, f64); 4],
    ) -> Result<Homography, SimError> {
        if src
            .iter()
            .chain(dst.iter())
            .any(|(x, y)| !x.is_finite() || !y.is_finite())
        {
            return Err(SimError::DegenerateHomography("point non fini".into()));
        }
        for pts in [src, dst] {
            for i in 0..4 {
                for j in (i + 1)..4 {
                    for k in (j + 1)..4 {
                        let (a, b, c) = (pts[i], pts[j], pts[k]);
                        let cross = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
                        let scale = ((b.0 - a.0).hypot(b.1 - a.1)) * ((c.0 - a.0).hypot(c.1 - a.1));
                        if cross.abs() <= 1e-12 * scale.max(1e-300) {
                            return Err(SimError::DegenerateHomography(
                                "trois points alignés".into(),
                            ));
                        }
                    }
                }
            }
        }
        let ts = normalizing_transform(src);
        let td = normalizing_transform(dst);
        let mut a = [[0.0f64; 9]; 8];
        for i in 0..4 {
            let (x, y) = ts.apply(src[i].0, src[i].1).unwrap_or((0.0, 0.0));
            let (u, v) = td.apply(dst[i].0, dst[i].1).unwrap_or((0.0, 0.0));
            a[2 * i] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
            a[2 * i + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
        }
        let h =
            solve8(a).ok_or_else(|| SimError::DegenerateHomography("système singulier".into()))?;
        let hn = Homography {
            m: [[h[0], h[1], h[2]], [h[3], h[4], h[5]], [h[6], h[7], 1.0]],
        };
        let td_inv = td
            .inverse()
            .ok_or_else(|| SimError::DegenerateHomography("normalisation".into()))?;
        let full = td_inv.compose(&hn).compose(&ts).normalized();
        Homography::from_matrix(full.m)
    }

    /// Homographie écran -> capteur d'un écran plan de `screen_w x screen_h` pixels observé par
    /// une caméra sténopé de `sensor_w x sensor_h` pixels.
    ///
    /// L'écran est centré sur l'axe optique à une distance telle que, vu de face, un pixel écran
    /// mesure `s = occupancy * min(W/sw, H/sh)` pixels capteur ; on l'incline ensuite (yaw puis
    /// pitch) autour de son centre, puis on tourne l'image (roulis) et on la décale.
    pub fn screen_view(
        screen_w: u32,
        screen_h: u32,
        sensor_w: u32,
        sensor_h: u32,
        view: &ScreenView,
    ) -> Result<Homography, SimError> {
        view.validate()?;
        if screen_w == 0 || screen_h == 0 || sensor_w == 0 || sensor_h == 0 {
            return Err(SimError::InvalidParam("dimensions nulles".into()));
        }
        let (sw, sh) = (screen_w as f64, screen_h as f64);
        let (w, h) = (sensor_w as f64, sensor_h as f64);
        let f = (w / 2.0) / (view.hfov_deg.to_radians() / 2.0).tan();
        let s = view.occupancy * (w / sw).min(h / sh);
        let d = f / s;
        let (yaw, pitch, roll) = (
            view.yaw_deg.to_radians(),
            view.pitch_deg.to_radians(),
            view.rotation_deg.to_radians(),
        );
        let ry = [
            [yaw.cos(), 0.0, yaw.sin()],
            [0.0, 1.0, 0.0],
            [-yaw.sin(), 0.0, yaw.cos()],
        ];
        let rx = [
            [1.0, 0.0, 0.0],
            [0.0, pitch.cos(), -pitch.sin()],
            [0.0, pitch.sin(), pitch.cos()],
        ];
        let rz = [
            [roll.cos(), -roll.sin(), 0.0],
            [roll.sin(), roll.cos(), 0.0],
            [0.0, 0.0, 1.0],
        ];
        let r = mat_mul(&rz, &mat_mul(&rx, &ry));
        // [r1 r2 t] : le plan de l'écran est z = 0 dans son repère, translaté de d sur l'axe optique.
        let rt = [
            [r[0][0], r[0][1], 0.0],
            [r[1][0], r[1][1], 0.0],
            [r[2][0], r[2][1], d],
        ];
        let k = [
            [f, 0.0, w / 2.0 + view.offset_x_px],
            [0.0, f, h / 2.0 + view.offset_y_px],
            [0.0, 0.0, 1.0],
        ];
        let center = [
            [1.0, 0.0, -sw / 2.0],
            [0.0, 1.0, -sh / 2.0],
            [0.0, 0.0, 1.0],
        ];
        let mut m = mat_mul(&k, &mat_mul(&rt, &center));
        // w vaut d au centre de l'écran : diviser par d garde w > 0 pour tout point devant la caméra.
        for v in m.iter_mut().flatten() {
            *v /= d;
        }
        Homography::from_matrix(m)
    }

    /// Jacobienne `[[dX/dx, dX/dy], [dY/dx, dY/dy]]` au point `(x, y)` ; `None` si w ~ 0.
    pub fn jacobian(&self, x: f64, y: f64) -> Option<[[f64; 2]; 2]> {
        let [u, v, w] = self.apply_homogeneous(x, y);
        if !w.is_finite() || w.abs() < 1e-12 {
            return None;
        }
        let (px, py) = (u / w, v / w);
        let m = &self.m;
        Some([
            [(m[0][0] - px * m[2][0]) / w, (m[0][1] - px * m[2][1]) / w],
            [(m[1][0] - py * m[2][0]) / w, (m[1][1] - py * m[2][1]) / w],
        ])
    }
}

/// Transformation de Hartley : centre de gravité à l'origine, distance moyenne sqrt(2).
fn normalizing_transform(pts: &[(f64, f64); 4]) -> Homography {
    let cx = pts.iter().map(|p| p.0).sum::<f64>() / 4.0;
    let cy = pts.iter().map(|p| p.1).sum::<f64>() / 4.0;
    let mean_d = pts.iter().map(|p| (p.0 - cx).hypot(p.1 - cy)).sum::<f64>() / 4.0;
    let s = if mean_d > 0.0 {
        std::f64::consts::SQRT_2 / mean_d
    } else {
        1.0
    };
    Homography {
        m: [[s, 0.0, -s * cx], [0.0, s, -s * cy], [0.0, 0.0, 1.0]],
    }
}

/// Résout le système 8x8 `A[:, :8] h = A[:, 8]` par élimination de Gauss à pivot partiel.
fn solve8(mut a: [[f64; 9]; 8]) -> Option<[f64; 8]> {
    for col in 0..8 {
        let mut piv = col;
        for r in (col + 1)..8 {
            if a[r][col].abs() > a[piv][col].abs() {
                piv = r;
            }
        }
        if a[piv][col].abs() < 1e-12 {
            return None;
        }
        a.swap(col, piv);
        let p = a[col][col];
        for r in 0..8 {
            if r != col {
                let f = a[r][col] / p;
                if f != 0.0 {
                    for c in col..9 {
                        a[r][c] -= f * a[col][c];
                    }
                }
            }
        }
    }
    let mut h = [0.0; 8];
    for i in 0..8 {
        h[i] = a[i][8] / a[i][i];
        if !h[i].is_finite() {
            return None;
        }
    }
    Some(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_points_reprojection_below_1e6() {
        let src = [(0.0, 0.0), (1919.0, 0.0), (1919.0, 1079.0), (0.0, 1079.0)];
        let dst = [
            (212.3, 97.1),
            (1703.9, 151.4),
            (1650.2, 1001.7),
            (250.8, 960.6),
        ];
        let h = Homography::from_correspondences(&src, &dst).unwrap();
        for (s, d) in src.iter().zip(dst.iter()) {
            let (x, y) = h.apply(s.0, s.1).unwrap();
            assert!(
                (x - d.0).abs() < 1e-6 && (y - d.1).abs() < 1e-6,
                "{x},{y} vs {d:?}"
            );
        }
        // L'inverse renvoie les points d'arrivée sur les points de départ.
        let inv = h.inverse().unwrap();
        for (s, d) in src.iter().zip(dst.iter()) {
            let (x, y) = inv.apply(d.0, d.1).unwrap();
            assert!((x - s.0).abs() < 1e-6 && (y - s.1).abs() < 1e-6);
        }
    }

    #[test]
    fn four_points_recover_known_matrix() {
        let truth =
            Homography::from_matrix([[0.9, 0.05, 30.0], [-0.03, 1.1, -12.0], [1e-4, -5e-5, 1.0]])
                .unwrap();
        let src = [(10.0, 20.0), (400.0, 15.0), (390.0, 300.0), (5.0, 310.0)];
        let mut dst = [(0.0, 0.0); 4];
        for i in 0..4 {
            dst[i] = truth.apply(src[i].0, src[i].1).unwrap();
        }
        let h = Homography::from_correspondences(&src, &dst).unwrap();
        for i in 0..3 {
            for j in 0..3 {
                assert!((h.m[i][j] - truth.m[i][j]).abs() < 1e-9 * truth.m[i][j].abs().max(1.0));
            }
        }
    }

    #[test]
    fn collinear_points_rejected() {
        let src = [(0.0, 0.0), (1.0, 1.0), (2.0, 2.0), (0.0, 5.0)];
        let dst = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        assert!(Homography::from_correspondences(&src, &dst).is_err());
    }

    #[test]
    fn compose_and_inverse() {
        let a = Homography::from_matrix([[1.2, 0.1, 5.0], [0.0, 0.8, -3.0], [1e-4, 2e-4, 1.0]])
            .unwrap();
        let b = Homography::translation(7.0, -2.0);
        let ab = a.compose(&b);
        let p = (13.0, 42.0);
        let (bx, by) = b.apply(p.0, p.1).unwrap();
        let expected = a.apply(bx, by).unwrap();
        let got = ab.apply(p.0, p.1).unwrap();
        assert!((got.0 - expected.0).abs() < 1e-9 && (got.1 - expected.1).abs() < 1e-9);
        let id = ab.compose(&ab.inverse().unwrap()).normalized();
        for (i, row) in id.m.iter().enumerate() {
            for (j, v) in row.iter().enumerate() {
                let e = if i == j { 1.0 } else { 0.0 };
                assert!((v - e).abs() < 1e-12);
            }
        }
        assert!(
            Homography::from_matrix([[1.0, 2.0, 3.0], [2.0, 4.0, 6.0], [0.0, 0.0, 1.0]]).is_err()
        );
    }

    #[test]
    fn screen_view_identity_and_scale() {
        let v = ScreenView::default();
        let h = Homography::screen_view(640, 480, 640, 480, &v).unwrap();
        for (x, y) in [(0.0, 0.0), (320.0, 240.0), (639.5, 12.25)] {
            let (u, w) = h.apply(x, y).unwrap();
            assert!((u - x).abs() < 1e-9 && (w - y).abs() < 1e-9);
        }
        // Occupation 0.5 sur un capteur deux fois plus grand : échelle 1, centre conservé.
        let v = ScreenView {
            occupancy: 0.5,
            offset_x_px: 10.0,
            ..ScreenView::default()
        };
        let h = Homography::screen_view(400, 300, 800, 600, &v).unwrap();
        let (cx, cy) = h.apply(200.0, 150.0).unwrap();
        assert!((cx - 410.0).abs() < 1e-9 && (cy - 300.0).abs() < 1e-9);
        let (x0, _) = h.apply(0.0, 150.0).unwrap();
        assert!((x0 - 210.0).abs() < 1e-9);
    }

    #[test]
    fn screen_view_tilt_is_projective_and_in_front() {
        let v = ScreenView {
            occupancy: 0.8,
            rotation_deg: 5.0,
            yaw_deg: 15.0,
            pitch_deg: -10.0,
            ..ScreenView::default()
        };
        let h = Homography::screen_view(1920, 1080, 1920, 1080, &v).unwrap();
        assert!(h.m[2][0].abs() > 1e-7 || h.m[2][1].abs() > 1e-7);
        for (x, y) in [(0.0, 0.0), (1920.0, 0.0), (1920.0, 1080.0), (0.0, 1080.0)] {
            assert!(h.apply_homogeneous(x, y)[2] > 0.0);
            let (u, w) = h.apply(x, y).unwrap();
            assert!((-200.0..2120.0).contains(&u) && (-200.0..1280.0).contains(&w));
        }
        let bad = ScreenView {
            yaw_deg: 85.0,
            ..ScreenView::default()
        };
        assert!(Homography::screen_view(10, 10, 10, 10, &bad).is_err());
    }

    #[test]
    fn jacobian_matches_finite_difference() {
        let h = Homography::from_matrix([[1.2, 0.1, 5.0], [0.05, 0.8, -3.0], [1e-4, 2e-4, 1.0]])
            .unwrap();
        let j = h.jacobian(100.0, 50.0).unwrap();
        let e = 1e-5;
        let (a, b) = h.apply(100.0, 50.0).unwrap();
        let (ax, bx) = h.apply(100.0 + e, 50.0).unwrap();
        let (ay, by) = h.apply(100.0, 50.0 + e).unwrap();
        assert!((j[0][0] - (ax - a) / e).abs() < 1e-5);
        assert!((j[1][0] - (bx - b) / e).abs() < 1e-5);
        assert!((j[0][1] - (ay - a) / e).abs() < 1e-5);
        assert!((j[1][1] - (by - b) / e).abs() < 1e-5);
    }
}
