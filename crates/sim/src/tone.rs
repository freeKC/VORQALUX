//! Courbes de transfert (gamma écran, réponse caméra) et quantification 8 bits exacte.

use serde::{Deserialize, Serialize};

use crate::error::{check_range, SimError};

/// Courbe de transfert monotone sur `[0, 1]`.
///
/// `encode` va de la lumière vers le code normalisé (OETF : réponse caméra, encodage TX) ;
/// `decode` va du code vers la lumière (EOTF : panneau d'écran).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TransferCurve {
    /// Identité.
    Linear,
    /// Loi de puissance : `encode(v) = v^(1/gamma)`, `decode(c) = c^gamma`.
    Gamma { gamma: f64 },
    /// sRGB (IEC 61966-2-1), segment linéaire compris.
    Srgb,
    /// Courbe tabulée affine par morceaux `[lumière, code]`, du point (0, c0) au point (1, c1),
    /// abscisses strictement croissantes, ordonnées non décroissantes dans `[0, 1]`.
    /// Permet une « tone curve » d'ISP (épaule, pied) quelconque mais monotone.
    Points { points: Vec<[f64; 2]> },
}

impl TransferCurve {
    pub fn validate(&self) -> Result<(), SimError> {
        match self {
            TransferCurve::Linear | TransferCurve::Srgb => Ok(()),
            TransferCurve::Gamma { gamma } => check_range("gamma", *gamma, 0.1, 10.0),
            TransferCurve::Points { points } => {
                if points.len() < 2 || points.len() > 4096 {
                    return Err(SimError::InvalidParam(
                        "courbe tabulée : 2 à 4096 points".into(),
                    ));
                }
                for p in points {
                    check_range("courbe.x", p[0], 0.0, 1.0)?;
                    check_range("courbe.y", p[1], 0.0, 1.0)?;
                }
                let first = points[0];
                let last = points[points.len() - 1];
                if first[0] != 0.0 || last[0] != 1.0 {
                    return Err(SimError::InvalidParam(
                        "courbe tabulée : abscisses de 0 à 1".into(),
                    ));
                }
                for w in points.windows(2) {
                    if w[1][0] <= w[0][0] || w[1][1] < w[0][1] {
                        return Err(SimError::InvalidParam("courbe tabulée non monotone".into()));
                    }
                }
                Ok(())
            }
        }
    }

    /// Lumière -> code normalisé (entrée bornée à `[0, 1]`).
    pub fn encode(&self, v: f64) -> f64 {
        let v = if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
        match self {
            TransferCurve::Linear => v,
            TransferCurve::Gamma { gamma } => v.powf(1.0 / gamma),
            TransferCurve::Srgb => {
                if v <= 0.003_130_8 {
                    12.92 * v
                } else {
                    1.055 * v.powf(1.0 / 2.4) - 0.055
                }
            }
            TransferCurve::Points { points } => interp(points, v, false),
        }
    }

    /// Code normalisé -> lumière (entrée bornée à `[0, 1]`).
    pub fn decode(&self, c: f64) -> f64 {
        let c = if c.is_nan() { 0.0 } else { c.clamp(0.0, 1.0) };
        match self {
            TransferCurve::Linear => c,
            TransferCurve::Gamma { gamma } => c.powf(*gamma),
            TransferCurve::Srgb => {
                if c <= 0.040_45 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            }
            TransferCurve::Points { points } => interp(points, c, true),
        }
    }
}

/// Interpolation affine par morceaux ; `inverse` échange les axes (première abscisse atteinte
/// si la courbe a un palier, ce qui garde un inverse monotone).
fn interp(points: &[[f64; 2]], v: f64, inverse: bool) -> f64 {
    let (xi, yi) = if inverse { (1, 0) } else { (0, 1) };
    let Some(first) = points.first() else {
        return v;
    };
    if v <= first[xi] {
        return first[yi];
    }
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        if v <= b[xi] {
            let dx = b[xi] - a[xi];
            if dx <= 0.0 {
                return a[yi];
            }
            return a[yi] + (v - a[xi]) / dx * (b[yi] - a[yi]);
        }
    }
    points.last().map_or(v, |p| p[yi])
}

/// Quantificateur 8 bits exact d'une fonction monotone `f : [0, 1] -> [0, 1]` :
/// `code(v) = round(255 * f(clamp(v)))`, calculé par recherche dichotomique dans 255 seuils
/// précalculés. Évite un `powf` par pixel tout en restant exact (à l'arrondi f32 des seuils près).
#[derive(Clone, Debug)]
pub struct Quantizer {
    /// `thresholds[c-1]` = plus petite valeur v telle que `255 f(v) >= c - 0.5`.
    thresholds: [f32; 255],
    /// Code exact au bord inférieur de chaque intervalle `[i/BUCKETS, (i+1)/BUCKETS)` :
    /// point de départ d'une courte recherche linéaire (0 à 1 pas en général).
    bucket_code: Box<[u8; BUCKETS]>,
}

/// Nombre d'intervalles de la table d'accélération (puissance de 2 : `v * BUCKETS` est exact).
const BUCKETS: usize = 4096;

impl Quantizer {
    pub fn new(f: impl Fn(f64) -> f64) -> Quantizer {
        let mut thresholds = [f32::INFINITY; 255];
        for (i, t) in thresholds.iter_mut().enumerate() {
            let target = (i as f64 + 0.5) / 255.0;
            if f(0.0) >= target {
                *t = f32::NEG_INFINITY;
                continue;
            }
            if f(1.0) < target {
                *t = f32::INFINITY;
                continue;
            }
            let (mut lo, mut hi) = (0.0f64, 1.0f64);
            for _ in 0..64 {
                let mid = 0.5 * (lo + hi);
                if f(mid) >= target {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            *t = hi as f32;
        }
        let mut bucket_code = Box::new([0u8; BUCKETS]);
        for (i, b) in bucket_code.iter_mut().enumerate() {
            let lower = i as f32 / BUCKETS as f32;
            *b = thresholds.partition_point(|&t| t <= lower) as u8;
        }
        Quantizer {
            thresholds,
            bucket_code,
        }
    }

    /// Quantificateur d'une courbe d'encodage.
    pub fn for_curve(curve: &TransferCurve) -> Quantizer {
        Quantizer::new(|v| curve.encode(v))
    }

    /// Code 8 bits ; NaN donne 0. Les valeurs hors `[0, 1]` saturent naturellement.
    #[inline]
    pub fn code(&self, v: f32) -> u8 {
        if v.is_nan() {
            return 0;
        }
        // Le bord inférieur du seau est <= v (multiplication par une puissance de 2 exacte),
        // et les seuils sont triés : on avance jusqu'au nombre exact de seuils <= v, soit le
        // même résultat qu'une recherche dichotomique complète.
        let idx = ((v * BUCKETS as f32) as usize).min(BUCKETS - 1);
        let mut c = self.bucket_code[idx] as usize;
        while c < 255 && self.thresholds[c] <= v {
            c += 1;
        }
        c as u8
    }

    /// Code par recherche dichotomique complète (référence des tests).
    #[cfg(test)]
    fn code_reference(&self, v: f32) -> u8 {
        if v.is_nan() {
            return 0;
        }
        self.thresholds.partition_point(|&t| t <= v) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_are_inverse_pairs() {
        for c in [
            TransferCurve::Linear,
            TransferCurve::Gamma { gamma: 2.2 },
            TransferCurve::Srgb,
            TransferCurve::Points {
                points: vec![[0.0, 0.0], [0.2, 0.5], [1.0, 1.0]],
            },
        ] {
            c.validate().unwrap();
            for i in 0..=100 {
                let v = i as f64 / 100.0;
                assert!((c.decode(c.encode(v)) - v).abs() < 1e-9, "{c:?} {v}");
            }
        }
        assert!(TransferCurve::Points {
            points: vec![[0.0, 0.5], [1.0, 0.2]]
        }
        .validate()
        .is_err());
    }

    #[test]
    fn quantizer_matches_direct_rounding() {
        for c in [
            TransferCurve::Linear,
            TransferCurve::Gamma { gamma: 2.2 },
            TransferCurve::Srgb,
        ] {
            let q = Quantizer::for_curve(&c);
            for i in 0..=20_000 {
                let v = i as f64 / 20_000.0;
                let direct = (255.0 * c.encode(v)).round();
                let got = q.code(v as f32) as f64;
                // Seuls des points à moins d'un ulp f32 d'un seuil peuvent différer.
                assert!((direct - got).abs() <= 1.0, "{c:?} v={v} {direct} {got}");
            }
            assert_eq!(q.code(-1.0), 0);
            assert_eq!(q.code(2.0), 255);
            assert_eq!(q.code(f32::NAN), 0);
        }
        // Table d'accélération identique à la recherche dichotomique, y compris aux seuils.
        let steep = TransferCurve::Points {
            points: vec![[0.0, 0.0], [0.001, 0.6], [1.0, 1.0]],
        };
        for c in [
            TransferCurve::Gamma { gamma: 2.2 },
            TransferCurve::Srgb,
            steep,
        ] {
            let q = Quantizer::for_curve(&c);
            for i in 0..200_000 {
                let v = i as f32 / 180_000.0 - 0.05;
                assert_eq!(q.code(v), q.code_reference(v), "{c:?} {v}");
            }
            for &t in q.thresholds.iter().filter(|t| t.is_finite()) {
                for v in [
                    t,
                    f32::from_bits(t.to_bits().saturating_sub(1)),
                    f32::from_bits(t.to_bits() + 1),
                ] {
                    assert_eq!(q.code(v), q.code_reference(v));
                }
            }
            assert_eq!(q.code(f32::INFINITY), q.code_reference(f32::INFINITY));
            assert_eq!(q.code(f32::NEG_INFINITY), 0);
        }
        let q = Quantizer::for_curve(&TransferCurve::Linear);
        for k in 0..=255u32 {
            assert_eq!(q.code(k as f32 / 255.0), k as u8);
        }
    }
}
