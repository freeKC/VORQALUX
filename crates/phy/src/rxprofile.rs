//! Géométrie d'un profil vue par le récepteur, séparée des algorithmes.
//!
//! Le démodulateur ne lit jamais directement les constantes de [`crate::profile`] : il ne
//! connaît qu'un [`RxProfile`], construit ici pour P0 par [`RxProfile::p0`]. Un futur profil
//! (P0-S, P1-Turbo, profils denses) fournira son propre `RxProfile` — canvas, marqueurs,
//! étalons, tuiles, anneau, positions intérieures, pilotes, niveaux — sans toucher à la
//! détection, à l'homographie, à la calibration ni à la décision.
//!
//! Toutes les coordonnées continues sont en **sous-cellules du canvas** (repère de
//! [`crate::profile::marker_corners`]).

use crate::aruco;
use crate::haar;
use crate::homography::RingGeometry;
use crate::profile::{self, Lane, PositionRole};

/// Marqueur attendu : ID et coins (ordre OpenCV) dans le canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkerSpec {
    /// ID ArUco.
    pub id: usize,
    /// Coins 0..3 (haut-gauche, haut-droit, bas-droit, bas-gauche) en sous-cellules.
    pub corners: [(f64, f64); 4],
}

/// Étalon de luminance : rectangle du canvas et niveau linéaire émis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PatchSpec {
    /// Abscisse du coin haut-gauche.
    pub x: f64,
    /// Ordonnée du coin haut-gauche.
    pub y: f64,
    /// Largeur.
    pub w: f64,
    /// Hauteur.
    pub h: f64,
    /// Niveau linéaire (0..1).
    pub level: f32,
}

/// Tuile de données.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileSpec {
    /// Indice de tuile.
    pub index: usize,
    /// Coin haut-gauche dans le canvas.
    pub origin: (f64, f64),
}

/// Description complète d'un profil pour la réception.
#[derive(Clone, Debug, PartialEq)]
pub struct RxProfile {
    /// Nom lisible.
    pub name: &'static str,
    /// Largeur du canvas.
    pub canvas_w: f64,
    /// Hauteur du canvas.
    pub canvas_h: f64,
    /// Marqueurs de localisation.
    pub markers: Vec<MarkerSpec>,
    /// Étalons de la rangée haute (ordre croissant de niveau).
    pub calib_top: Vec<PatchSpec>,
    /// Étalons de la rangée basse.
    pub calib_bottom: Vec<PatchSpec>,
    /// Tuiles de données.
    pub tiles: Vec<TileSpec>,
    /// Côté d'une tuile (sous-cellules).
    pub tile_side: f64,
    /// Anneau en damier servant au raffinement local.
    pub ring: RingGeometry,
    /// Coordonnées locales (macro-cellules) de chaque position intérieure, ligne-major.
    pub positions: Vec<(u8, u8)>,
    /// Nombre de positions portant des bits de données (les suivantes sont des pilotes).
    pub data_bits: usize,
    /// Octets par mot de code et par voie.
    pub word_bytes: usize,
    /// Bits `[B, H, V, D]` de chaque pilote, dans l'ordre des positions qui suivent les données.
    pub pilot_bits: Vec<[bool; 4]>,
    /// Niveaux de B pour les bits 0 et 1 (lumière linéaire).
    pub b_levels: (f32, f32),
    /// Amplitude des coefficients de détail.
    pub detail_amp: f32,
    /// Côté de la grille des valeurs B normalisées autour de l'intérieur (anneau interne
    /// compris), en macro-cellules : 30 pour P0 (coordonnées locales 1..=30).
    pub bmap_side: usize,
    /// Valeurs B normalisées connues de l'anneau interne (`NaN` à l'intérieur), indexées
    /// `(ly − 1)·bmap_side + (lx − 1)`.
    pub bmap_ring: Vec<f32>,
    /// Niveau de l'anneau externe et du fond (pour la photométrie locale).
    pub outer_level: f32,
    /// Niveaux du damier (pair, impair).
    pub checker_levels: (f32, f32),
}

impl RxProfile {
    /// Profil P0 version 1 (DOSSIER §4.1).
    pub fn p0() -> RxProfile {
        let sub = f64::from(profile::SUB);
        let markers = (0..4)
            .filter_map(|id| profile::marker_corners(id).map(|corners| MarkerSpec { id, corners }))
            .collect();
        let patches = |top: bool| -> Vec<PatchSpec> {
            (0..profile::CALIBRATION_MILLI.len())
                .filter_map(|i| {
                    let r = profile::calibration_rect(i, top)?.to_subcells();
                    Some(PatchSpec {
                        x: f64::from(r.x),
                        y: f64::from(r.y),
                        w: f64::from(r.w),
                        h: f64::from(r.h),
                        level: f32::from(profile::CALIBRATION_MILLI[i]) / 1000.0,
                    })
                })
                .collect()
        };
        let tiles = (0..profile::TILE_COUNT)
            .filter_map(|index| {
                let o = profile::tile_origin(index)?;
                Some(TileSpec {
                    index,
                    origin: (f64::from(o.x) * sub, f64::from(o.y) * sub),
                })
            })
            .collect();
        let positions = (0..profile::POSITIONS)
            .filter_map(|k| profile::position_local(k).map(|(x, y)| (x as u8, y as u8)))
            .collect();
        let pilot_bits = (0..profile::PILOT_COUNT)
            .map(|j| {
                let mut b = [false; 4];
                for lane in Lane::ALL {
                    b[lane.index()] = profile::pilot_bit(j, lane).unwrap_or(false);
                }
                b
            })
            .collect();
        debug_assert!(matches!(
            profile::position_role(profile::DATA_BITS),
            Some(PositionRole::Pilot { j: 0 })
        ));
        let b0 = haar::B_ZERO_MILLI as f32 / 1000.0;
        let b1 = haar::B_ONE_MILLI as f32 / 1000.0;
        let mid = 0.5 * (b0 + b1);
        let half = 0.5 * (b1 - b0);
        let side = (profile::TILE_SIZE - 2) as usize; // anneau interne compris : 1..=30
        let even = f32::from(profile::CHECKER_EVEN_MILLI) / 1000.0;
        let odd = f32::from(profile::CHECKER_ODD_MILLI) / 1000.0;
        let mut bmap_ring = vec![f32::NAN; side * side];
        for ly in 1..=side {
            for lx in 1..=side {
                if lx == 1 || ly == 1 || lx == side || ly == side {
                    // Parité locale = parité globale (origines de tuile paires).
                    let level = if (lx + ly) % 2 == 1 { odd } else { even };
                    bmap_ring[(ly - 1) * side + (lx - 1)] = (level - mid) / half;
                }
            }
        }
        let tile_side = f64::from(profile::TILE_SIZE) * sub;
        RxProfile {
            name: "P0",
            canvas_w: f64::from(profile::CANVAS_W),
            canvas_h: f64::from(profile::CANVAS_H),
            markers,
            calib_top: patches(true),
            calib_bottom: patches(false),
            tiles,
            tile_side,
            ring: RingGeometry {
                tile_side,
                ring_near: 1.5 * sub,
                ring_far: (f64::from(profile::TILE_SIZE) - 1.5) * sub,
                span: (2.0 * sub, (f64::from(profile::TILE_SIZE) - 2.0) * sub),
                period: 2.0 * sub,
                // Cellule locale (2, 1) : parité impaire → 0,75, claire.
                phase_sign: 1.0,
            },
            positions,
            data_bits: profile::DATA_BITS,
            word_bytes: profile::WORD_BYTES,
            pilot_bits,
            b_levels: (b0, b1),
            detail_amp: haar::A1_MILLI as f32 / 1000.0,
            bmap_side: side,
            bmap_ring,
            outer_level: f32::from(profile::TILE_OUTER_MILLI) / 1000.0,
            checker_levels: (even, odd),
        }
    }

    /// Vérifie la cohérence interne d'un profil construit à la main : le démodulateur refuse
    /// de travailler (sans paniquer) avec un profil incohérent.
    pub fn validate(&self) -> Result<(), String> {
        if self.word_bytes != 96 || self.data_bits != self.word_bytes * 8 {
            return Err("mot de code autre que RS(96,60)/768 bits non pris en charge".into());
        }
        if self.pilot_bits.len() != 16 {
            return Err("16 pilotes (plan factoriel 2⁴) attendus".into());
        }
        if self.positions.len() != self.data_bits + self.pilot_bits.len() {
            return Err("positions ≠ bits de données + pilotes".into());
        }
        let side = self.bmap_side;
        if side < 3 || self.bmap_ring.len() != side * side {
            return Err("carte de voisinage incohérente".into());
        }
        for &(lx, ly) in &self.positions {
            let (lx, ly) = (usize::from(lx), usize::from(ly));
            // Une position doit avoir ses quatre voisines (et diagonales) dans la carte.
            if lx < 2 || ly < 2 || lx > side - 1 || ly > side - 1 {
                return Err(format!(
                    "position ({lx}, {ly}) hors de la carte de voisinage"
                ));
            }
        }
        let max_local = 2.0 * (side as f64 + 1.0);
        if self.tile_side.is_nan() || self.tile_side < max_local {
            return Err("tuile plus petite que sa carte de voisinage".into());
        }
        if self.tiles.is_empty() || self.tiles.len() > 64 {
            return Err("1 à 64 tuiles attendues".into());
        }
        if self.markers.len() < 3 || self.markers.iter().any(|m| m.id >= 4) {
            return Err("au moins 3 marqueurs d'ID 0..3 attendus".into());
        }
        if self.calib_top.len() > 7 || self.calib_bottom.len() > 7 {
            return Err("7 étalons par rangée au plus".into());
        }
        let r = &self.ring;
        let ok = r.period > 0.0
            && r.span.1 > r.span.0
            && r.ring_far > r.ring_near
            && ((r.span.1 - r.span.0) / 2.0 / r.period).fract().abs() < 1e-9;
        if !ok {
            return Err(
                "anneau : chaque demi-côté doit couvrir un nombre entier de périodes".into(),
            );
        }
        if self.canvas_w.is_nan()
            || self.canvas_h.is_nan()
            || self.canvas_w <= 0.0
            || self.canvas_h <= 0.0
        {
            return Err("canvas vide".into());
        }
        Ok(())
    }

    /// Nombre de positions intérieures.
    pub fn positions_len(&self) -> usize {
        self.positions.len()
    }

    /// Nombre de pilotes.
    pub fn pilot_count(&self) -> usize {
        self.pilot_bits.len()
    }

    /// Coins du canvas (0,0), (W,0), (W,H), (0,H).
    pub fn canvas_corners(&self) -> [(f64, f64); 4] {
        [
            (0.0, 0.0),
            (self.canvas_w, 0.0),
            (self.canvas_w, self.canvas_h),
            (0.0, self.canvas_h),
        ]
    }

    /// Ordonnée du centre de la rangée d'étalons haute / basse (pour l'interpolation verticale
    /// de la LUT).
    pub fn calib_rows_y(&self) -> (f64, f64) {
        let c = |v: &[PatchSpec]| v.first().map(|p| p.y + p.h / 2.0).unwrap_or(0.0);
        (c(&self.calib_top), c(&self.calib_bottom))
    }

    /// Motif attendu du marqueur `id` (pour diagnostic).
    pub fn marker_bits(&self, id: usize) -> Option<[[u8; 4]; 4]> {
        aruco::MARKER_BITS.get(id).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p0_profile_is_consistent() {
        let p = RxProfile::p0();
        assert_eq!(p.markers.len(), 4);
        assert_eq!(p.tiles.len(), 18);
        assert_eq!(p.positions.len(), 784);
        assert_eq!(p.pilot_bits.len(), 16);
        assert_eq!(p.positions[0], (2, 2));
        assert_eq!(p.tiles[0].origin, (16.0, 16.0));
        assert_eq!(p.calib_top.len(), 7);
        assert_eq!(p.ring.span, (4.0, 60.0));
        assert_eq!((p.ring.ring_near, p.ring.ring_far), (3.0, 61.0));
        // Anneau : (lx=2, ly=1) impair → 0,75 → +1,25 en unités B normalisées.
        assert!((p.bmap_ring[1] - 1.25).abs() < 1e-6);
        assert!((p.bmap_ring[0] + 1.25).abs() < 1e-6);
        assert!(p.bmap_ring[31].is_nan());
        assert_eq!(p.calib_rows_y(), (8.0, 216.0));
        // Le pilote j porte B = j & 1.
        assert_eq!(p.pilot_bits[3], [true, true, false, false]);
        assert_eq!(p.validate(), Ok(()));
        let mut bad = p.clone();
        bad.positions[0] = (1, 2);
        assert!(bad.validate().is_err());
        let mut bad = p.clone();
        bad.ring.span = (4.0, 59.0);
        assert!(bad.validate().is_err());
        let mut bad = p;
        bad.word_bytes = 95;
        assert!(bad.validate().is_err());
    }
}
