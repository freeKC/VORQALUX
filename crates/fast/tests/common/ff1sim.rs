//! Outils des tests FF1 (lot L3) : charges utiles de blocs réalistes (bloc 0 = manifeste et
//! données, puis données) et caméra synthétique GÉNÉRIQUE (taille d'écran quelconque), même
//! modèle que `synth.rs` (flou binomial, bruit Irwin-Hall, vignetage, déformation locale dans la
//! zone de données, obturateur déroulant, marqueur effacé), sans fonction transcendante.

#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::Arc;

use vq_fast::ff1::packet::{build_payload, BlockHeader, BlockKind, SYMBOL_LEN};
use vq_fast::ff1::{
    Ff1CodeSet, Ff1Geometry, Ff1GeometryCache, Ff1Program, Ff1Renderer, StateDecoded, MAX_TYPES,
};
use vq_fast::front::FrameInput;
use vq_fast::layout::{FrameLayout, Rect};
use vq_phy::homography::Homography;
use vq_softfec::prng::SplitMix;

/// Charges des `B` blocs de l'état `counter` : bloc 0 de type 1 (manifeste en case 0), les
/// autres de type 0 ; chunk `(counter + j) mod 64`, ESI consécutifs ; contenu pseudo-aléatoire
/// de graine `(seed, counter)`.
pub fn payloads(geo: &Ff1Geometry, counter: u32, seed: u64) -> Vec<Vec<u8>> {
    let cap = geo.capacity;
    let m = cap.symbols_per_block;
    let mut rng = SplitMix::new(seed ^ (u64::from(counter) << 20) ^ 0x5EED);
    let mut sym = || {
        let mut s = [0u8; SYMBOL_LEN];
        for c in s.chunks_mut(8) {
            c.copy_from_slice(&rng.next_u64().to_le_bytes());
        }
        s
    };
    (0..cap.blocks)
        .map(|j| {
            let kind = if j == 0 {
                BlockKind::ManifestAndData
            } else {
                BlockKind::Data
            };
            let h = BlockHeader {
                kind,
                first_esi: ((u64::from(counter) * cap.blocks as u64 + j as u64) * m as u64
                    % (1 << 23)) as u32,
                chunk: counter.wrapping_add(j as u32) % 64,
            };
            let manifest = (j == 0).then(&mut sym);
            let syms: Vec<[u8; SYMBOL_LEN]> = (0..h.data_symbols(m)).map(|_| sym()).collect();
            let mut out = vec![0u8; geo.payload_len()];
            build_payload(&h, manifest.as_ref(), &syms, m, &mut out).expect("charge valide");
            out
        })
        .collect()
}

/// Charges émises, par (étiquette, compteur, bloc).
pub type Sent = HashMap<([u8; 8], u32, usize), Vec<u8>>;

/// Émetteur de test d'une session (à types mêlés, révision FF1-H, ou à un type pour un
/// programme d'un seul type) : programme, une géométrie par type (π partagée par cellule),
/// rendu ; garde les charges émises.
pub struct MixedTx {
    /// Programme.
    pub program: Ff1Program,
    /// Géométrie de chaque type (ordre du programme).
    pub geos: Vec<Arc<Ff1Geometry>>,
    /// Rendu.
    pub r: Ff1Renderer,
    /// Étiquette.
    pub tag: [u8; 8],
    /// Graine des charges.
    pub seed: u64,
}

impl MixedTx {
    /// Session du programme `text` (codes décidés) sur l'écran `(L, H, M)`.
    pub fn new(text: &str, screen: (u16, u16, u8), tag: [u8; 8], seed: u64) -> MixedTx {
        let program = Ff1Program::parse(text, Ff1CodeSet::Decided).expect("programme");
        let mut cache = Ff1GeometryCache::new(Ff1CodeSet::Decided, MAX_TYPES);
        let geos: Vec<Arc<Ff1Geometry>> = program
            .formats(screen.0, screen.1, screen.2)
            .into_iter()
            .map(|f| cache.get(f).expect("format du type"))
            .collect();
        let r = Ff1Renderer::new_typed(geos.clone(), program.flags(), tag).expect("rendu");
        MixedTx {
            program,
            geos,
            r,
            tag,
            seed,
        }
    }

    /// Indice du type de l'état `counter`.
    pub fn kind_of(&self, counter: u32) -> usize {
        if self.program.is_mixed() {
            self.program.type_index_at(counter)
        } else {
            0
        }
    }

    /// Géométrie de l'état `counter`.
    pub fn geo_at(&self, counter: u32) -> &Arc<Ff1Geometry> {
        &self.geos[self.kind_of(counter)]
    }

    /// Image de l'état `counter` (charges gardées dans `sent`).
    pub fn render(&mut self, counter: u32, sent: &mut Sent) -> Vec<u8> {
        let t = self.kind_of(counter);
        let geo = Arc::clone(&self.geos[t]);
        let pl = payloads(&geo, counter, self.seed);
        let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
        let img = self
            .r
            .render_typed(t, counter, &refs)
            .expect("état")
            .to_vec();
        for (j, p) in pl.into_iter().enumerate() {
            sent.insert((self.tag, counter, j), p);
        }
        img
    }

    /// Taille de l'écran (pixels).
    pub fn size(&self) -> (usize, usize) {
        let f = self.geos[0].format;
        (usize::from(f.width), usize::from(f.height))
    }
}

/// Chaque charge rendue est celle émise sous l'étiquette et au compteur que L'ÉTAT porte
/// (`StateDecoded::session`) ; rend le nombre de blocs justes.
pub fn check_sent(sent: &Sent, states: &[StateDecoded]) -> usize {
    let mut ok = 0;
    for s in states {
        assert_eq!(s.session.counter, s.report.counter);
        for b in &s.blocks {
            assert_eq!(
                sent.get(&(s.session.tag, s.report.counter, b.index)),
                Some(&b.payload),
                "charge fausse ou mal attribuée (état {}, bloc {})",
                s.report.counter,
                b.index
            );
            ok += 1;
        }
    }
    ok
}

/// Entrée d'image.
pub fn input(luma: &[u8], w: usize, h: usize, index: u64, ts: Option<i64>) -> FrameInput<'_> {
    FrameInput {
        index,
        ts,
        dropped_before: 0,
        luma,
        width: w,
        height: h,
    }
}

/// Efface le marqueur `id` (anneau compris) : fond uni.
pub fn erase_marker(img: &mut [u8], layout: &FrameLayout, id: usize) {
    let q = layout.marker_quiet[id];
    for y in q.y0..q.y1 {
        for x in q.x0..q.x1 {
            img[(y * layout.width + x) as usize] = 188;
        }
    }
}

/// Champ de déformation local (pixels écran), voir `synth.rs`.
pub fn warp_at(d: &Rect, amp: f64, x: f64, y: f64) -> (f64, f64) {
    let u = (x - f64::from(d.x0)) / f64::from(d.w());
    let v = (y - f64::from(d.y0)) / f64::from(d.h());
    (
        amp * (2.0 * u - 1.0) * (0.6 + 0.4 * v),
        amp * 0.8 * (1.0 - 2.0 * v) * (0.7 + 0.3 * u),
    )
}

/// Caméra synthétique.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    /// Homographie écran → capteur.
    pub hm: Homography,
    /// Largeur du capteur.
    pub sw: usize,
    /// Hauteur du capteur.
    pub sh: usize,
    /// Passes du flou binomial [1 2 1]/4 (σ = √(passes/2) px écran).
    pub blur_passes: u32,
    /// Bruit (niveaux de luma).
    pub noise: f64,
    /// Vignetage.
    pub vignette: f64,
    /// Déformation locale (px écran).
    pub warp: f64,
    /// Points d'échantillonnage par axe et par pixel capteur (1 ou 2).
    pub supersample: u32,
    /// Graine du bruit.
    pub seed: u64,
}

impl Camera {
    /// Caméra sans défaut d'échelle `scale` (px capteur par px écran), rotation ≈ 0,02 rad et
    /// légère perspective, pour un écran `w × h`.
    pub fn ideal(w: u32, h: u32, scale: f64) -> Camera {
        let (c, s) = (scale * 0.999_800_007, scale * 0.019_998_667);
        let hm = Homography {
            m: [
                [c, -s, 40.0 + 0.02 * f64::from(h) * scale],
                [s, c, 30.0],
                [1.2e-6 / scale.max(0.1), 0.6e-6 / scale.max(0.1), 1.0],
            ],
        };
        Camera {
            hm,
            sw: (f64::from(w) * scale * 1.03) as usize + 100,
            sh: (f64::from(h) * scale * 1.06) as usize + 80,
            blur_passes: 0,
            noise: 0.0,
            vignette: 0.0,
            warp: 0.0,
            supersample: 2,
            seed: 0,
        }
    }

    /// Caméra dégradée (mêmes défauts que `synth.rs`).
    pub fn degraded(w: u32, h: u32, scale: f64, seed: u64) -> Camera {
        Camera {
            blur_passes: 1,
            noise: 3.0,
            vignette: 0.25,
            warp: 1.0,
            seed,
            ..Camera::ideal(w, h, scale)
        }
    }
}

fn blurred(img: &[u8], w: usize, h: usize, passes: u32) -> Vec<f32> {
    let mut a: Vec<f32> = img.iter().map(|&v| f32::from(v)).collect();
    let mut b = vec![0f32; w * h];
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

fn splitmix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn noise_unit(state: &mut u64) -> f64 {
    let mut s = 0.0;
    for _ in 0..4 {
        s += (splitmix(state) >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0);
    }
    (s - 2.0) * 1.732_050_807_568_877_2
}

/// Image capteur de l'écran `top` (puis `bottom` sous obturateur déroulant entre les rangées
/// capteur `band.0` et `band.1`).
pub fn capture(
    cam: &Camera,
    layout: &FrameLayout,
    top: &[u8],
    bottom: Option<(&[u8], (f64, f64))>,
) -> Vec<u8> {
    let (w, h) = (layout.width as usize, layout.height as usize);
    let inv = cam.hm.inverse().expect("homographie inversible");
    let a = blurred(top, w, h, cam.blur_passes);
    let b = bottom.map(|(img, band)| (blurred(img, w, h, cam.blur_passes), band));
    let d = layout.data;
    let inside = |x: f64, y: f64| {
        x >= f64::from(d.x0) && x < f64::from(d.x1) && y >= f64::from(d.y0) && y < f64::from(d.y1)
    };
    let at = |img: &[f32], x: f64, y: f64| -> f64 {
        let fx = (x - 0.5).clamp(0.0, w as f64 - 1.001);
        let fy = (y - 0.5).clamp(0.0, h as f64 - 1.001);
        let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
        let (ax, ay) = (fx - x0 as f64, fy - y0 as f64);
        let p = |x: usize, y: usize| f64::from(img[y * w + x]);
        let t = p(x0, y0) * (1.0 - ax) + p(x0 + 1, y0) * ax;
        let bt = p(x0, y0 + 1) * (1.0 - ax) + p(x0 + 1, y0 + 1) * ax;
        t * (1.0 - ay) + bt * ay
    };
    let ss = cam.supersample.clamp(1, 2);
    let offs: Vec<(f64, f64)> = if ss == 2 {
        vec![(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)]
    } else {
        vec![(0.5, 0.5)]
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
            for &(du, dv) in &offs {
                let Some((mut x, mut y)) = inv.apply(u as f64 + du, v as f64 + dv) else {
                    continue;
                };
                if cam.warp != 0.0 && inside(x, y) {
                    let (wx, wy) = warp_at(&d, cam.warp, x, y);
                    x -= wx;
                    y -= wy;
                }
                let outside = x < 0.0 || y < 0.0 || x >= w as f64 || y >= h as f64;
                let va = if outside {
                    30.0
                } else if t < 1.0 {
                    at(&a, x, y)
                } else {
                    0.0
                };
                let vb = match &b {
                    Some((img, _)) if t > 0.0 && !outside => at(img, x, y),
                    _ => 30.0,
                };
                acc += (1.0 - t) * va + t * vb;
            }
            let (ru, rv) = ((u as f64 + 0.5 - hw) / hw, (v as f64 + 0.5 - hh) / hh);
            let gain = 1.0 - cam.vignette * 0.5 * (ru * ru + rv * rv);
            let mut val = 15.0 + acc / offs.len() as f64 * 225.0 / 255.0 * gain;
            if cam.noise > 0.0 {
                val += cam.noise * noise_unit(&mut rng);
            }
            out[v * cam.sw + u] = val.round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}
