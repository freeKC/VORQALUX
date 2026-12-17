//! Haar discret à moyenne préservée (DOSSIER §4.2) et deuxième étage P1 (§4.5).
//!
//! Le deuxième étage P1 ([`A2_MILLI`], [`P1_RANGE_MILLI`], [`p1_children`]) n'est compilé
//! qu'avec la feature `experimental` (active par défaut ; règle DEP-6, étape MIG-9e).
//!
//! Tous les calculs normatifs se font en **millièmes entiers** de luminance linéaire : les
//! niveaux (300, 700, ±55, ±25) y sont exactement représentables, ce qui rend la synthèse,
//! l'analyse et la conservation de la moyenne exactes, sans arrondi flottant. Le canvas `f32`
//! n'est qu'une projection `m / 1000` de ces entiers.
//!
//! Ordre des quatre sous-cellules : `[p00, p01, p10, p11]` = haut-gauche, haut-droit,
//! bas-gauche, bas-droit (premier indice = ligne). `h` = gauche − droite, `v` = haut − bas.

/// Niveau B pour un bit 0.
pub const B_ZERO_MILLI: i32 = 300;
/// Niveau B pour un bit 1.
pub const B_ONE_MILLI: i32 = 700;
/// Niveau B d'une voie B inactive : gris neutre, équidistant des deux décisions.
pub const B_NEUTRAL_MILLI: i32 = 500;
/// Amplitude des détails du premier étage (a = 0,055).
pub const A1_MILLI: i32 = 55;
/// Amplitude des détails du deuxième étage P1 (a2 = 0,025).
#[cfg(feature = "experimental")]
pub const A2_MILLI: i32 = 25;
/// Bornes P0 garanties sous toute combinaison du premier étage.
pub const P0_RANGE_MILLI: (i32, i32) = (135, 865);
/// Bornes P1 garanties sous toute combinaison des deux étages.
#[cfg(feature = "experimental")]
pub const P1_RANGE_MILLI: (i32, i32) = (60, 940);

/// Coefficients d'un groupe 2 × 2, en millièmes : moyenne `b` et détails `h`, `v`, `d`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Coeffs {
    /// Moyenne du groupe.
    pub b: i32,
    /// Détail horizontal.
    pub h: i32,
    /// Détail vertical.
    pub v: i32,
    /// Détail diagonal.
    pub d: i32,
}

/// Synthèse : `[p00, p01, p10, p11]` à partir des coefficients.
pub const fn synth(c: Coeffs) -> [i32; 4] {
    [
        c.b + c.h + c.v + c.d,
        c.b - c.h + c.v - c.d,
        c.b + c.h - c.v - c.d,
        c.b - c.h - c.v + c.d,
    ]
}

/// Analyse multipliée par 4 (toujours exacte en entiers) : `[4b, 4h, 4v, 4d]`.
pub const fn analyze_x4(p: [i32; 4]) -> [i32; 4] {
    [
        p[0] + p[1] + p[2] + p[3],
        p[0] - p[1] + p[2] - p[3],
        p[0] + p[1] - p[2] - p[3],
        p[0] - p[1] - p[2] + p[3],
    ]
}

/// Analyse exacte ; `None` si les sous-cellules ne proviennent pas d'une synthèse entière
/// (une des sommes n'est pas divisible par 4).
pub const fn analyze(p: [i32; 4]) -> Option<Coeffs> {
    let q = analyze_x4(p);
    if q[0] % 4 != 0 || q[1] % 4 != 0 || q[2] % 4 != 0 || q[3] % 4 != 0 {
        return None;
    }
    Some(Coeffs {
        b: q[0] / 4,
        h: q[1] / 4,
        v: q[2] / 4,
        d: q[3] / 4,
    })
}

/// Analyse en flottant, pour un récepteur qui lit des luminances linéaires estimées.
pub fn analyze_f32(p: [f32; 4]) -> [f32; 4] {
    [
        (p[0] + p[1] + p[2] + p[3]) * 0.25,
        (p[0] - p[1] + p[2] - p[3]) * 0.25,
        (p[0] + p[1] - p[2] - p[3]) * 0.25,
        (p[0] - p[1] - p[2] + p[3]) * 0.25,
    ]
}

/// Niveau B d'un bit, `None` = voie B inactive → gris neutre 0,5.
pub const fn level_b(bit: Option<bool>) -> i32 {
    match bit {
        Some(true) => B_ONE_MILLI,
        Some(false) => B_ZERO_MILLI,
        None => B_NEUTRAL_MILLI,
    }
}

/// Coefficient de détail `a*(2b−1)` ; `None` = voie inactive → coefficient nul.
pub const fn detail(bit: Option<bool>, amplitude: i32) -> i32 {
    match bit {
        Some(true) => amplitude,
        Some(false) => -amplitude,
        None => 0,
    }
}

/// Sous-cellules P0 d'une macro-cellule à partir des bits `[B, H, V, D]`
/// (`None` = voie inactive).
pub const fn p0_cell(bits: [Option<bool>; 4]) -> [i32; 4] {
    synth(Coeffs {
        b: level_b(bits[0]),
        h: detail(bits[1], A1_MILLI),
        v: detail(bits[2], A1_MILLI),
        d: detail(bits[3], A1_MILLI),
    })
}

/// Deuxième étage P1 : quatre enfants d'une sous-cellule P0 de valeur `parent`, avec les bits
/// `[H2, V2, D2]` (`None` = voie fine inactive → coefficient nul). La moyenne des enfants est
/// exactement `parent`.
#[cfg(feature = "experimental")]
pub const fn p1_children(parent: i32, bits: [Option<bool>; 3]) -> [i32; 4] {
    synth(Coeffs {
        b: parent,
        h: detail(bits[0], A2_MILLI),
        v: detail(bits[1], A2_MILLI),
        d: detail(bits[2], A2_MILLI),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bit(c: u8) -> bool {
        c == b'1'
    }

    /// Les 16 états de `docs/spec/fixtures/v1.json` (oracle `reference_vectors.py`).
    #[test]
    fn sixteen_states_match_v1_fixture() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/spec/fixtures/v1.json"
        );
        let text = std::fs::read_to_string(path).expect("docs/spec/fixtures/v1.json");
        let json: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        let states = json["haar"].as_array().expect("haar");
        assert_eq!(states.len(), 16);
        for s in states {
            let b = s["bits"].as_str().unwrap().as_bytes();
            let bits = [
                Some(bit(b[0])),
                Some(bit(b[1])),
                Some(bit(b[2])),
                Some(bit(b[3])),
            ];
            let p = p0_cell(bits);
            let expect_p: Vec<i64> = s["linear_milli"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_i64().unwrap())
                .collect();
            let expect_c: Vec<i64> = s["coeff_milli"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_i64().unwrap())
                .collect();
            assert_eq!(
                p.iter().map(|&x| i64::from(x)).collect::<Vec<_>>(),
                expect_p
            );
            let c = analyze(p).unwrap();
            assert_eq!(
                vec![c.b, c.h, c.v, c.d]
                    .into_iter()
                    .map(i64::from)
                    .collect::<Vec<_>>(),
                expect_c
            );
            assert!(p
                .iter()
                .all(|&x| (P0_RANGE_MILLI.0..=P0_RANGE_MILLI.1).contains(&x)));
        }
    }

    /// 2^16 combinaisons de signes (B, 3 détails du 1er étage, 4 × 3 détails du 2e étage) :
    /// moyenne des parents exacte, bornes 60..940, aucun écrêtage (research_vectors.py).
    #[cfg(feature = "experimental")]
    #[test]
    fn recursive_65536_states() {
        let (mut lo, mut hi) = (i32::MAX, i32::MIN);
        for state in 0u32..65536 {
            let s = |i: u32| Some((state >> i) & 1 == 1);
            let parents = p0_cell([s(0), s(1), s(2), s(3)]);
            let b = level_b(s(0));
            assert_eq!(parents.iter().sum::<i32>(), 4 * b);
            let mut total = 0;
            for (q, &p) in parents.iter().enumerate() {
                let base = 4 + 3 * q as u32;
                let children = p1_children(p, [s(base), s(base + 1), s(base + 2)]);
                // Moyenne du parent exacte et coefficients retrouvés.
                assert_eq!(children.iter().sum::<i32>(), 4 * p);
                let c = analyze(children).unwrap();
                assert_eq!(c.b, p);
                assert_eq!(
                    [c.h, c.v, c.d],
                    [
                        detail(s(base), 25),
                        detail(s(base + 1), 25),
                        detail(s(base + 2), 25)
                    ]
                );
                for &x in &children {
                    // Aucun écrêtage : la valeur synthétisée est déjà dans [0, 1000].
                    assert!((0..=1000).contains(&x));
                    lo = lo.min(x);
                    hi = hi.max(x);
                }
                total += children.iter().sum::<i32>();
            }
            assert_eq!(total, 16 * b);
        }
        assert_eq!((lo, hi), P1_RANGE_MILLI);
    }

    #[test]
    fn inactive_lanes_are_neutral() {
        assert_eq!(p0_cell([None; 4]), [500; 4]);
        let p = p0_cell([Some(true), None, Some(false), None]);
        assert_eq!(
            analyze(p),
            Some(Coeffs {
                b: 700,
                h: 0,
                v: -55,
                d: 0
            })
        );
        #[cfg(feature = "experimental")]
        assert_eq!(p1_children(613, [None; 3]), [613; 4]);
        // Bornes avec B neutre et détails actifs.
        for s in 0..8u8 {
            let p = p0_cell([None, Some(s & 1 == 1), Some(s & 2 == 2), Some(s & 4 == 4)]);
            assert!(p.iter().all(|&x| (335..=665).contains(&x)));
        }
    }

    #[test]
    fn analyze_rejects_non_synthesized() {
        assert_eq!(analyze([1, 0, 0, 0]), None);
        assert_eq!(analyze_x4([1, 0, 0, 0]), [1, 1, 1, 1]);
        let f = analyze_f32([0.355, 0.135, 0.355, 0.355]);
        assert!((f[0] - 0.3).abs() < 1e-6 && (f[1] - 0.055).abs() < 1e-6);
    }
}
