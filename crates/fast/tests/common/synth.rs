//! Trame lab-frame v2 réduite et caméra synthétique, PARTAGÉES par les tests de `vq-fast` et par
//! `ff1-labreplay vectors` (qui inclut ce fichier par `#[path]` et fait tourner le FRONT DU LABO
//! sur les mêmes images pour produire les valeurs attendues de `tests/vectors/`).
//!
//! Tout est déterministe et n'emploie que `+ − × ÷`, `floor`, `round` et des entiers (aucune
//! fonction transcendante : pas de `exp`, `sin`, `ln`) : la même image sur toute machine.
//!
//! La caméra modélise ce que l'image parfaite du premier test ne modélisait pas (relecture L1b) :
//! flou (passes du noyau binomial [1 2 1]/4, σ = √(passes/2) px écran), bruit (Irwin-Hall à
//! quatre uniformes, σ en niveaux de luma), vignetage, champ de déformation LOCAL dans la zone de
//! données (que l'homographie des marqueurs ne voit pas et que le recalage par pilotes doit
//! retrouver), mélange de deux états par rangée de capteur (obturateur déroulant), marqueurs
//! effacés.

#![allow(dead_code)]

use vq_fast::front::{CondFormat, LabFrameFormat};
use vq_fast::header::LabHeader;
use vq_fast::layout::{FrameLayout, Rect, HEADER_COLS, RULER_BITS};
use vq_fast::{labgen, CycleSchedule};
use vq_phy::homography::Homography;

/// Écran de la trame réduite.
pub const W: u32 = 1280;
/// Hauteur.
pub const H: u32 = 800;
/// Fond de la trame (`FORMAT.md`).
pub const BACKGROUND: u8 = 188;
/// Flux des symboles de données du générateur du labo (VÉRITÉ TERRAIN : tests et rejeu
/// seulement, jamais dans la crate produit).
pub const STREAM_DATA: u32 = 1;

/// Format de la campagne des vecteurs (2 conditions binaires : 2 px et 3 px, 3 états chacune).
pub fn format(seed: u64, tag: u32) -> LabFrameFormat {
    let cond = |cell_px| CondFormat {
        binary: true,
        cell_px,
        pilot_spacing: 8,
        level_codes: vec![0, 255],
        ramp: vec![(0, None), (0, Some(0)), (255, Some(1)), (255, None)],
    };
    LabFrameFormat {
        layout: FrameLayout::lab_v2(W, H).unwrap(),
        schedule: CycleSchedule::from_durations(&[(0.1, 2), (0.1, 2)], 60.0),
        seed,
        campaign_tag: tag,
        conds: vec![cond(2), cond(3)],
    }
}

/// Bits de données affichés (conditions non codées) : flux 1 du générateur.
pub fn data_bits(seed: u64, cond: u16, state: u32, n: usize) -> Vec<u8> {
    let key = labgen::stream_key(seed, cond, state, STREAM_DATA);
    (0..n as u64)
        .map(|j| labgen::symbol(key, j, 1) as u8)
        .collect()
}

/// Rendu en niveaux de gris d'une trame binaire (copie de `FrameRenderer::compose` du labo ;
/// les empreintes CRC32C sont contrôlées contre le rendu du labo par `lab_frame.rs`).
pub fn render(fmt: &LabFrameFormat, cond: u16, state: u32) -> Vec<u8> {
    let l = &fmt.layout;
    let (w, h) = (l.width as usize, l.height as usize);
    let mut img = vec![BACKGROUND; w * h];
    let grid = fmt.grid(cond).unwrap();
    let cf = &fmt.conds[usize::from(cond)];
    let bits = data_bits(fmt.seed, cond, state, grid.data_cells());
    let plevels = labgen::pilot_levels(fmt.seed, cond, state, grid.pilot_count(), 2);
    let mut k = 0usize;
    for cy in 0..grid.rows {
        for cx in 0..grid.cols {
            let code = match grid.pilot_at(cx, cy) {
                Some(p) => cf.level_codes[usize::from(plevels[p as usize])],
                None => {
                    k += 1;
                    cf.level_codes[usize::from(bits[k - 1])]
                }
            };
            let c = grid.cell_px;
            for y in grid.y0 + cy * c..grid.y0 + (cy + 1) * c {
                for x in grid.x0 + cx * c..grid.x0 + (cx + 1) * c {
                    img[y as usize * w + x as usize] = code;
                }
            }
        }
    }
    let mut fill = |x0: u32, y0: u32, x1: u32, y1: u32, v: u8| {
        for y in y0..y1 {
            for x in x0..x1 {
                img[y as usize * w + x as usize] = v;
            }
        }
    };
    let m = l.module;
    for id in 0..4 {
        let q = l.marker_quiet[id];
        fill(q.x0, q.y0, q.x1, q.y1, 255);
        let r = l.marker[id];
        for j in 0..6u32 {
            for i in 0..6u32 {
                let white = vq_phy::aruco::marker_cell_white(id, i as usize, j as usize).unwrap();
                let (x0, y0) = (r.x0 + i * m, r.y0 + j * m);
                fill(x0, y0, x0 + m, y0 + m, if white { 255 } else { 0 });
            }
        }
    }
    let hdr = LabHeader {
        version: 2,
        coded: false,
        color: false,
        campaign_tag: fmt.campaign_tag,
        cond,
        state,
        screen_w: W as u16,
        screen_h: H as u16,
        refresh_centi_hz: 6000,
        hold: 2,
    }
    .bits();
    for r in l.header {
        for (i, &b) in hdr.iter().enumerate() {
            let (col, row) = (i as u32 % HEADER_COLS, i as u32 / HEADER_COLS);
            let (x0, y0) = (r.x0 + col * m, r.y0 + row * m);
            fill(x0, y0, x0 + m, y0 + m, if b { 255 } else { 0 });
        }
    }
    let n = cf.ramp.len() as u32;
    for band in 0..2 {
        for (j, e) in cf.ramp.iter().enumerate() {
            let r = l.ramp_patch(band, n, j as u32);
            fill(r.x0, r.y0, r.x1, r.y1, e.0);
        }
    }
    let pos = fmt.schedule.position(cond, state).unwrap();
    let code = labgen::gray((pos % 64) as u32);
    let (s, off) = l.ruler_stripe();
    for r in l.ruler {
        for k in 0..2 * RULER_BITS {
            let bit = (code >> (RULER_BITS - 1 - k / 2)) & 1 == 1;
            let white = if k % 2 == 0 { bit } else { !bit };
            let x0 = r.x0 + off + k * s;
            fill(x0, r.y0, x0 + s, r.y1, if white { 255 } else { 0 });
        }
    }
    img
}

/// Efface le marqueur `id` (anneau compris) : fond uni.
pub fn erase_marker(img: &mut [u8], layout: &FrameLayout, id: usize) {
    let q = layout.marker_quiet[id];
    for y in q.y0..q.y1 {
        for x in q.x0..q.x1 {
            img[(y * layout.width + x) as usize] = BACKGROUND;
        }
    }
}

/// Homographie écran → capteur des tests : échelle ≈ 1,55 px capteur par px écran, rotation
/// ≈ 0,02 rad, légère perspective (constantes littérales, pas de trigonométrie).
pub fn test_homography() -> Homography {
    let (c, s) = (1.549_690_010_333, 0.030_997_933_374);
    Homography {
        m: [[c, -s, 70.0], [s, c, 30.0], [2e-6, 1e-6, 1.0]],
    }
}

/// Champ de déformation LOCAL (pixels écran) au point écran `(x, y)` de la zone de données
/// `d`, d'amplitude `amp` : bilinéaire en (u, v) ∈ [0, 1]², donc reproduit exactement par une
/// interpolation bilinéaire entre centres de tuiles. Le contenu affiché en `q` apparaît en
/// `q + w(q)` (au second ordre près) : c'est le décalage que le recalage doit retrouver.
pub fn warp_at(d: &Rect, amp: f64, x: f64, y: f64) -> (f64, f64) {
    let u = (x - f64::from(d.x0)) / f64::from(d.w());
    let v = (y - f64::from(d.y0)) / f64::from(d.h());
    (
        amp * (2.0 * u - 1.0) * (0.6 + 0.4 * v),
        amp * 0.8 * (1.0 - 2.0 * v) * (0.7 + 0.3 * u),
    )
}

/// Réglages de la caméra synthétique.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    /// Homographie écran → capteur.
    pub hm: Homography,
    /// Largeur du capteur.
    pub sw: usize,
    /// Hauteur du capteur.
    pub sh: usize,
    /// Passes du flou binomial [1 2 1]/4 sur l'écran (σ = √(passes/2) px écran).
    pub blur_passes: u32,
    /// Écart-type du bruit (niveaux de luma, 0 : aucun).
    pub noise: f64,
    /// Baisse relative de luminance aux coins du capteur (vignetage, 0 : aucun).
    pub vignette: f64,
    /// Amplitude du champ de déformation local (px écran, 0 : aucun) dans la zone de données.
    pub warp: f64,
    /// Graine du bruit.
    pub seed: u64,
}

impl Camera {
    /// Caméra des tests : capteur 2100 × 1360, sans défaut.
    pub fn ideal() -> Camera {
        Camera {
            hm: test_homography(),
            sw: 2100,
            sh: 1360,
            blur_passes: 0,
            noise: 0.0,
            vignette: 0.0,
            warp: 0.0,
            seed: 0,
        }
    }

    /// Caméra dégradée des tests de robustesse et des vecteurs du labo.
    pub fn degraded(seed: u64) -> Camera {
        Camera {
            blur_passes: 1,
            noise: 3.0,
            vignette: 0.25,
            warp: 1.0,
            seed,
            ..Camera::ideal()
        }
    }
}

/// Écran flouté (`f64`).
fn blurred(img: &[u8], passes: u32) -> Vec<f64> {
    let (w, h) = (W as usize, H as usize);
    let mut a: Vec<f64> = img.iter().map(|&v| f64::from(v)).collect();
    let mut b = vec![0f64; w * h];
    for _ in 0..passes {
        for y in 0..h {
            for x in 0..w {
                let l = a[y * w + x.saturating_sub(1)];
                let r = a[y * w + (x + 1).min(w - 1)];
                b[y * w + x] = 0.25 * l + 0.5 * a[y * w + x] + 0.25 * r;
            }
        }
        for y in 0..h {
            for x in 0..w {
                let u = b[y.saturating_sub(1) * w + x];
                let d = b[(y + 1).min(h - 1) * w + x];
                a[y * w + x] = 0.25 * u + 0.5 * b[y * w + x] + 0.25 * d;
            }
        }
    }
    a
}

/// SplitMix64.
fn splitmix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Bruit centré d'écart-type 1 (somme de quatre uniformes, Irwin-Hall).
fn noise_unit(state: &mut u64) -> f64 {
    let mut s = 0.0;
    for _ in 0..4 {
        s += (splitmix(state) >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0);
    }
    (s - 2.0) * 1.732_050_807_568_877_2
}

/// Image capteur des écrans `top` puis `bottom` : les rangées de capteur `< band.0` voient
/// `top`, celles `> band.1` voient `bottom`, mélange linéaire entre les deux (obturateur
/// déroulant pendant un changement d'état). `bottom = None` : une seule trame.
pub fn capture(
    cam: &Camera,
    layout: &FrameLayout,
    top: &[u8],
    bottom: Option<(&[u8], (f64, f64))>,
) -> Vec<u8> {
    let inv = cam.hm.inverse().unwrap();
    let a = blurred(top, cam.blur_passes);
    let b = bottom.map(|(img, band)| (blurred(img, cam.blur_passes), band));
    let d = layout.data;
    let inside = |x: f64, y: f64| {
        x >= f64::from(d.x0) && x < f64::from(d.x1) && y >= f64::from(d.y0) && y < f64::from(d.y1)
    };
    let at = |img: &[f64], x: f64, y: f64| -> f64 {
        let fx = (x - 0.5).clamp(0.0, f64::from(W) - 1.001);
        let fy = (y - 0.5).clamp(0.0, f64::from(H) - 1.001);
        let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
        let (ax, ay) = (fx - x0 as f64, fy - y0 as f64);
        let p = |x: usize, y: usize| img[y * W as usize + x];
        let t = p(x0, y0) * (1.0 - ax) + p(x0 + 1, y0) * ax;
        let bt = p(x0, y0 + 1) * (1.0 - ax) + p(x0 + 1, y0 + 1) * ax;
        t * (1.0 - ay) + bt * ay
    };
    let mut rng = cam.seed ^ 0x5652_5141_4C55_5846;
    let (hw, hh) = (cam.sw as f64 / 2.0, cam.sh as f64 / 2.0);
    let mut out = vec![0u8; cam.sw * cam.sh];
    for v in 0..cam.sh {
        let t = match &b {
            Some((_, (b0, b1))) => ((v as f64 - b0) / (b1 - b0)).clamp(0.0, 1.0),
            None => 0.0,
        };
        for u in 0..cam.sw {
            let mut acc = 0.0;
            for (du, dv) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let (mut x, mut y) = inv.apply(u as f64 + du, v as f64 + dv).unwrap();
                if cam.warp != 0.0 && inside(x, y) {
                    let (wx, wy) = warp_at(&d, cam.warp, x, y);
                    x -= wx;
                    y -= wy;
                }
                let va = if t < 1.0 { at(&a, x, y) } else { 0.0 };
                let vb = match &b {
                    Some((img, _)) if t > 0.0 => at(img, x, y),
                    _ => 0.0,
                };
                acc += (1.0 - t) * va + t * vb;
            }
            let (ru, rv) = ((u as f64 + 0.5 - hw) / hw, (v as f64 + 0.5 - hh) / hh);
            let gain = 1.0 - cam.vignette * 0.5 * (ru * ru + rv * rv);
            // Contraste réduit (écran 15..240) : la caméra ne voit jamais un blanc parfait.
            let mut val = 15.0 + acc / 4.0 * 225.0 / 255.0 * gain;
            if cam.noise > 0.0 {
                val += cam.noise * noise_unit(&mut rng);
            }
            out[v * cam.sw + u] = val.round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// Valeur souple canonique (NaN → motif unique) pour les empreintes.
pub fn soft_bits(v: f32) -> u32 {
    if v.is_finite() {
        v.to_bits()
    } else {
        0x7FC0_0000
    }
}

/// Indices échantillonnés d'un vecteur de `n` valeurs (256 au plus, pas régulier).
pub fn sample_indices(n: usize) -> Vec<usize> {
    let k = n.min(256);
    (0..k).map(|i| i * n / k.max(1)).collect()
}

/// Rangées de capteur du mélange de deux états (obturateur déroulant) : de la première
/// (tout l'état du haut) à la seconde (tout l'état du bas).
pub const SHUTTER_BAND: (f64, f64) = (560.0, 800.0);

/// Bruit du scénario « bruit-fort » (niveaux de luma).
pub const NOISY: f64 = 14.0;

/// Scénarios des vecteurs du labo : (nom, images). Les mêmes captures sont produites ici pour
/// `ff1-labreplay vectors` (front du labo) et pour `front_robustness.rs` (front produit).
pub const SCENARIOS: [(&str, u64); 5] = [
    ("degrade-c2", 2),
    ("degrade-c3", 1),
    ("obturateur", 1),
    ("trois-marqueurs", 1),
    ("bruit-fort", 2),
];

/// Capture `frame` du scénario `name` : (caméra, image capteur, condition démodulée).
pub fn scenario(fmt: &LabFrameFormat, name: &str, frame: u64) -> (Camera, Vec<u8>, u16) {
    let l = &fmt.layout;
    match name {
        "degrade-c2" => {
            let cam = Camera::degraded(100 + frame);
            (cam, capture(&cam, l, &render(fmt, 0, 1), None), 0)
        }
        "degrade-c3" => {
            let cam = Camera::degraded(200 + frame);
            (cam, capture(&cam, l, &render(fmt, 1, 2), None), 1)
        }
        "obturateur" => {
            let cam = Camera::degraded(300 + frame);
            let (a, b) = (render(fmt, 0, 1), render(fmt, 0, 2));
            (cam, capture(&cam, l, &a, Some((&b, SHUTTER_BAND))), 0)
        }
        "trois-marqueurs" => {
            let cam = Camera::degraded(400 + frame);
            let mut img = render(fmt, 0, 0);
            erase_marker(&mut img, l, 3);
            (cam, capture(&cam, l, &img, None), 0)
        }
        "bruit-fort" => {
            // Bruit fort et flou plus large : la pureté des règles doit tenir compte du bruit
            // estimé (sinon des rangées pures sont écartées).
            let cam = Camera {
                blur_passes: 2,
                noise: NOISY,
                ..Camera::degraded(500 + frame)
            };
            let (a, b) = (render(fmt, 0, 1), render(fmt, 0, 2));
            (cam, capture(&cam, l, &a, Some((&b, SHUTTER_BAND))), 0)
        }
        _ => panic!("scénario {name}"),
    }
}
