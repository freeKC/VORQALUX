//! Marqueurs ArUco OpenCV `DICT_4X4_50`, IDs 0..3 (DOSSIER §4.1).
//!
//! Les motifs ci-dessous ne sont pas recopiés à la main : ils ont été produits par
//! `tools/sim/aruco_extract.py` à partir de `cv2.aruco.generateImageMarker` (OpenCV 5.0.0,
//! `borderBits=1`) et figés dans `tools/sim/fixtures/aruco_4x4_50.json`, que les tests relisent.
//!
//! # Convention
//!
//! `MARKER_BITS[id][ligne][colonne]` : 1 = cellule blanche, 0 = noire ; ligne-major depuis le
//! coin haut-gauche des 4 × 4 bits intérieurs, dans l'orientation canonique du marqueur (celle
//! dans laquelle le TX l'affiche : P0 ne fait jamais tourner les marqueurs).
//!
//! Avec `borderBits=1`, le marqueur complet fait 6 × 6 cellules : une bordure noire d'une
//! cellule entoure les 4 × 4 bits. P0 l'entoure en plus d'un anneau blanc d'une macro-cellule
//! (voir [`crate::profile::marker_quiet_rect`]).
//!
//! # Ordre des coins OpenCV
//!
//! `ArucoDetector::detectMarkers` renvoie pour chaque marqueur 4 coins **dans le repère du
//! marqueur** : 0 haut-gauche, 1 haut-droit, 2 bas-droit, 3 bas-gauche (sens horaire à l'écran,
//! axe y vers le bas). Ce sont les coins extérieurs de la bordure noire. Sans raffinement
//! sous-pixel, OpenCV 5.0.0 renvoie des coordonnées entières proches du centre des pixels noirs
//! extrêmes, soit à ±0,5 pixel du bord continu (constaté par `tools/sim/p0_reference.py`).
//! [`crate::profile::marker_corners`] donne ces coins dans le repère du canvas.

/// Côté de la matrice de bits intérieure du dictionnaire 4 × 4.
pub const MARKER_BITS_SIDE: usize = 4;
/// Nombre de cellules de bordure (`borderBits`) de chaque côté.
pub const BORDER_BITS: usize = 1;
/// Côté total du marqueur rendu, en cellules (4 + 2 × 1).
pub const MARKER_CELLS: usize = MARKER_BITS_SIDE + 2 * BORDER_BITS;

/// Bits intérieurs des IDs 0..3 de `DICT_4X4_50` (sortie de `tools/sim/aruco_extract.py --rust`).
pub const MARKER_BITS: [[[u8; 4]; 4]; 4] = [
    // ID 0
    [[1, 0, 1, 1], [0, 1, 0, 1], [0, 0, 1, 1], [0, 0, 1, 0]],
    // ID 1
    [[0, 0, 0, 0], [1, 1, 1, 1], [1, 0, 0, 1], [1, 0, 1, 0]],
    // ID 2
    [[0, 0, 1, 1], [0, 0, 1, 1], [0, 0, 1, 0], [1, 1, 0, 1]],
    // ID 3
    [[1, 0, 0, 1], [1, 0, 0, 1], [0, 1, 0, 0], [0, 1, 1, 0]],
];

/// Couleur de la cellule `(i, j)` (colonne, ligne ; 0..6) du marqueur `id` rendu avec
/// `borderBits=1` : vrai = blanc. `None` si l'ID ou la cellule sont hors bornes.
pub const fn marker_cell_white(id: usize, i: usize, j: usize) -> Option<bool> {
    if id >= MARKER_BITS.len() || i >= MARKER_CELLS || j >= MARKER_CELLS {
        return None;
    }
    if i < BORDER_BITS
        || j < BORDER_BITS
        || i >= MARKER_CELLS - BORDER_BITS
        || j >= MARKER_CELLS - BORDER_BITS
    {
        return Some(false);
    }
    Some(MARKER_BITS[id][j - BORDER_BITS][i - BORDER_BITS] == 1)
}

/// Rendu du marqueur `id` en image 6 × 6 ligne-major (`true` = blanc), comme
/// `generateImageMarker(dict, id, 6, borderBits=1)`.
pub fn render_marker(id: usize) -> Option<[[bool; MARKER_CELLS]; MARKER_CELLS]> {
    let mut out = [[false; MARKER_CELLS]; MARKER_CELLS];
    for (j, row) in out.iter_mut().enumerate() {
        for (i, cell) in row.iter_mut().enumerate() {
            *cell = marker_cell_white(id, i, j)?;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_opencv_fixture() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tools/sim/fixtures/aruco_4x4_50.json"
        );
        let text = std::fs::read_to_string(path).expect("fixture aruco_4x4_50.json");
        let json: serde_json::Value = serde_json::from_str(&text).expect("JSON valide");
        assert_eq!(json["dictionary"], "DICT_4X4_50");
        assert_eq!(json["border_bits"], 1);
        let markers = json["markers"].as_array().expect("tableau markers");
        assert_eq!(markers.len(), 4);
        for (id, m) in markers.iter().enumerate() {
            assert_eq!(m["id"].as_u64(), Some(id as u64));
            for (j, row) in m["bits_white_is_1"].as_array().unwrap().iter().enumerate() {
                for (i, b) in row.as_array().unwrap().iter().enumerate() {
                    assert_eq!(
                        b.as_u64(),
                        Some(u64::from(MARKER_BITS[id][j][i])),
                        "ID {id} ({i},{j})"
                    );
                }
            }
        }
    }

    #[test]
    fn rendered_marker_has_black_border() {
        for (id, bits) in MARKER_BITS.iter().enumerate() {
            let img = render_marker(id).unwrap();
            for k in 0..MARKER_CELLS {
                assert!(!img[0][k] && !img[5][k] && !img[k][0] && !img[k][5]);
            }
            for j in 0..4 {
                for i in 0..4 {
                    assert_eq!(img[j + 1][i + 1], bits[j][i] == 1);
                }
            }
        }
        assert!(render_marker(4).is_none());
        assert_eq!(marker_cell_white(0, 6, 0), None);
    }

    #[test]
    fn markers_are_distinct_under_rotation() {
        // Pourquoi : l'orientation de l'écran se déduit des IDs ; aucun ID ne doit être la
        // rotation d'un autre.
        fn rot(m: [[u8; 4]; 4]) -> [[u8; 4]; 4] {
            let mut r = [[0; 4]; 4];
            for (j, row) in m.iter().enumerate() {
                for (i, &v) in row.iter().enumerate() {
                    r[i][3 - j] = v;
                }
            }
            r
        }
        for (a, bits) in MARKER_BITS.iter().enumerate() {
            let mut m = *bits;
            for _ in 0..4 {
                for (b, other) in MARKER_BITS.iter().enumerate() {
                    if b != a {
                        assert_ne!(&m, other);
                    }
                }
                m = rot(m);
            }
        }
    }
}
