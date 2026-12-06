//! Algèbre linéaire dense minimale (tailles fixes ≤ 9) pour le démodulateur.
//!
//! Les systèmes à résoudre sont minuscules (homographie 8 × 8, mélange des voies 4 × 4, DLT
//! 9 × 9) : une élimination de Gauss à pivot partiel et la méthode de Jacobi suffisent, sans
//! dépendance externe. Tout est en `f64` sur la pile ; aucune allocation.

// Boucles indexées : en algèbre linéaire dense et sur des grilles, `m[i][j]` reste plus lisible
// et plus sûr à relire que des chaînes d'itérateurs zippés.
#![allow(clippy::needless_range_loop)]

/// Résout `a · x = b` par élimination de Gauss à pivot partiel ; `None` si `a` est singulière
/// (pivot relatif inférieur à 1e-12) ou si le résultat n'est pas fini.
pub(crate) fn solve<const N: usize>(mut a: [[f64; N]; N], mut b: [f64; N]) -> Option<[f64; N]> {
    let scale = a
        .iter()
        .flatten()
        .fold(0.0f64, |m, v| m.max(v.abs()))
        .max(f64::MIN_POSITIVE);
    for col in 0..N {
        let mut piv = col;
        for row in col + 1..N {
            if a[row][col].abs() > a[piv][col].abs() {
                piv = row;
            }
        }
        if a[piv][col].abs() <= 1e-12 * scale || !a[piv][col].is_finite() {
            return None;
        }
        a.swap(col, piv);
        b.swap(col, piv);
        let inv = 1.0 / a[col][col];
        for row in col + 1..N {
            let f = a[row][col] * inv;
            if f == 0.0 {
                continue;
            }
            for k in col..N {
                a[row][k] -= f * a[col][k];
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = [0.0; N];
    for row in (0..N).rev() {
        let mut s = b[row];
        for k in row + 1..N {
            s -= a[row][k] * x[k];
        }
        x[row] = s / a[row][row];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

/// Inverse d'une matrice `N × N` ; `None` si singulière.
pub(crate) fn invert<const N: usize>(a: [[f64; N]; N]) -> Option<[[f64; N]; N]> {
    let mut inv = [[0.0; N]; N];
    for col in 0..N {
        let mut e = [0.0; N];
        e[col] = 1.0;
        let x = solve(a, e)?;
        for row in 0..N {
            inv[row][col] = x[row];
        }
    }
    Some(inv)
}

/// Valeurs et vecteurs propres d'une matrice symétrique par rotations de Jacobi cycliques.
/// Retourne `(valeurs, vecteurs)` avec `vecteurs[i][k]` = composante `i` du vecteur `k`,
/// non triés.
pub(crate) fn jacobi_eigen<const N: usize>(mut a: [[f64; N]; N]) -> ([f64; N], [[f64; N]; N]) {
    let mut v = [[0.0; N]; N];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for _sweep in 0..64 {
        let mut off = 0.0;
        let mut diag = 0.0;
        for i in 0..N {
            diag += a[i][i] * a[i][i];
            for j in i + 1..N {
                off += a[i][j] * a[i][j];
            }
        }
        if off <= 1e-30 * diag.max(f64::MIN_POSITIVE) || !off.is_finite() {
            break;
        }
        for p in 0..N {
            for q in p + 1..N {
                let apq = a[p][q];
                if apq.abs() < 1e-300 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * apq);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..N {
                    let akp = a[k][p];
                    let akq = a[k][q];
                    a[k][p] = c * akp - s * akq;
                    a[k][q] = s * akp + c * akq;
                }
                for k in 0..N {
                    let apk = a[p][k];
                    let aqk = a[q][k];
                    a[p][k] = c * apk - s * aqk;
                    a[q][k] = s * apk + c * aqk;
                }
                for row in v.iter_mut() {
                    let vkp = row[p];
                    let vkq = row[q];
                    row[p] = c * vkp - s * vkq;
                    row[q] = s * vkp + c * vkq;
                }
            }
        }
    }
    let mut w = [0.0; N];
    for (i, wi) in w.iter_mut().enumerate() {
        *wi = a[i][i];
    }
    (w, v)
}

/// Ajustement d'une droite par moindres carrés totaux : `(point, direction unitaire)`.
/// `None` si moins de deux points ou nuage dégénéré.
pub(crate) fn fit_line(points: &[(f64, f64)]) -> Option<((f64, f64), (f64, f64))> {
    if points.len() < 2 {
        return None;
    }
    let n = points.len() as f64;
    let (mut mx, mut my) = (0.0, 0.0);
    for &(x, y) in points {
        mx += x;
        my += y;
    }
    mx /= n;
    my /= n;
    let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
    for &(x, y) in points {
        let (dx, dy) = (x - mx, y - my);
        sxx += dx * dx;
        sxy += dx * dy;
        syy += dy * dy;
    }
    // Direction principale de la matrice de covariance 2 × 2 (forme close).
    let angle = 0.5 * (2.0 * sxy).atan2(sxx - syy);
    let dir = (angle.cos(), angle.sin());
    if sxx + syy <= 0.0 || !angle.is_finite() {
        return None;
    }
    Some(((mx, my), dir))
}

/// Intersection de deux droites `(point, direction)` ; `None` si quasi parallèles.
pub(crate) fn intersect_lines(
    a: ((f64, f64), (f64, f64)),
    b: ((f64, f64), (f64, f64)),
) -> Option<(f64, f64)> {
    let ((px, py), (dx, dy)) = a;
    let ((qx, qy), (ex, ey)) = b;
    let den = dx * ey - dy * ex;
    if den.abs() < 1e-9 {
        return None;
    }
    let t = ((qx - px) * ey - (qy - py) * ex) / den;
    let p = (px + t * dx, py + t * dy);
    (p.0.is_finite() && p.1.is_finite()).then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solve_and_invert() {
        let a = [[4.0, 1.0, 2.0], [1.0, 5.0, 3.0], [2.0, 3.0, 6.0]];
        let x = solve(a, [1.0, 2.0, 3.0]).unwrap();
        for (row, &bi) in a.iter().zip(&[1.0, 2.0, 3.0]) {
            let s: f64 = row.iter().zip(&x).map(|(p, q)| p * q).sum();
            assert!((s - bi).abs() < 1e-12);
        }
        let inv = invert(a).unwrap();
        for i in 0..3 {
            for j in 0..3 {
                let s: f64 = (0..3).map(|k| a[i][k] * inv[k][j]).sum();
                assert!((s - if i == j { 1.0 } else { 0.0 }).abs() < 1e-12);
            }
        }
        assert!(solve([[1.0, 2.0], [2.0, 4.0]], [1.0, 1.0]).is_none());
    }

    #[test]
    fn jacobi_matches_known_spectrum() {
        let a = [[2.0, 1.0, 0.0], [1.0, 2.0, 0.0], [0.0, 0.0, 5.0]];
        let (w, v) = jacobi_eigen(a);
        let mut ws = w;
        ws.sort_by(f64::total_cmp);
        assert!((ws[0] - 1.0).abs() < 1e-12 && (ws[1] - 3.0).abs() < 1e-12);
        assert!((ws[2] - 5.0).abs() < 1e-12);
        for k in 0..3 {
            for i in 0..3 {
                let av: f64 = (0..3).map(|j| a[i][j] * v[j][k]).sum();
                assert!((av - w[k] * v[i][k]).abs() < 1e-10);
            }
        }
    }

    #[test]
    fn line_fit_and_intersection() {
        let pts: Vec<(f64, f64)> = (0..10).map(|i| (i as f64, 2.0 * i as f64 + 1.0)).collect();
        let l = fit_line(&pts).unwrap();
        let v = fit_line(&[(3.0, -5.0), (3.0, 5.0)]).unwrap();
        let p = intersect_lines(l, v).unwrap();
        assert!((p.0 - 3.0).abs() < 1e-9 && (p.1 - 7.0).abs() < 1e-9);
        assert!(fit_line(&[(1.0, 1.0)]).is_none());
    }
}
