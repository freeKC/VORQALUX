//! Lot L8c : égaliseur à voisinage aveugle (`vq_fast::ff1::neighbor`), TEST.
//!
//! - canal synthétique à interférence connue (diaphonie horizontale à gauche, verticale en
//!   haut, aucune ailleurs) : l'égaliseur retrouve les poids des moindres carrés (calculés ici
//!   indépendamment), leur signe et leur zone, et réduit l'erreur dure ;
//! - déterminisme : deux passes identiques au bit près ; résultat indépendant du nombre de fils
//!   (pool `rayon` de 1 et de 8 fils, mode séquentiel de `vq_fast::par`) ;
//! - option coupée : décodeur et récepteur identiques à ceux d'avant le lot (empreintes
//!   relevées sur l'arbre d'avant le lot, écrites en dur) ; réglages invalides : égaliseur
//!   coupé, jamais le décodeur ;
//! - variantes moins chères (apprentissage un état sur N, application en `f32`) et changement
//!   de grille (bordure reposée) ;
//! - pipeline temps réel avec l'option = récepteur hors ligne avec l'option, différent de
//!   l'option coupée ;
//! - vecteur figé (empreintes FNV-1a 64 des sorties, écrites en dur) : identité PC / arm64 ;
//! - chaîne complète sur images synthétiques floues : même décodage que l'option coupée sur
//!   une caméra nette, accord des références meilleur sur une caméra floue.

#[path = "common/ff1sim.rs"]
mod ff1sim;

use std::sync::Arc;

use ff1sim::{capture, input, payloads, Camera};
use vq_fast::assemble::{AssembledState, Combine};
use vq_fast::calib::pilots::KnownCell;
use vq_fast::ff1::decode::l1_pilot_config;
use vq_fast::ff1::neighbor::{self, NeighborEqConfig, NeighborEqualizer, Weights, IDENTITY};
use vq_fast::ff1::{
    Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1Realtime, Ff1Receiver, Ff1ReceiverConfig, Ff1Renderer,
    Ff1StateDecoder, FramePlane, RealtimeConfig, RealtimeEvent, StateDecoded, Submit,
};
use vq_fast::layout::{CellGrid, Rect};

// ------------------------------------------------------------------------------------------
// Canal synthétique.

fn splitmix(s: &mut u64) -> u64 {
    *s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *s;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Bruit de moyenne nulle, d'écart-type ≈ 1 (somme de 4 uniformes), entièrement déterministe.
fn noise(s: &mut u64) -> f64 {
    let mut a = 0.0;
    for _ in 0..4 {
        a += (splitmix(s) >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0);
    }
    (a - 2.0) * 1.732_050_807_568_877_2
}

/// Grille de 240 × 120 cellules (pilotes au pas 8).
fn grid() -> CellGrid {
    CellGrid::new(Rect::new(0, 0, 480, 240), 2, 8).unwrap()
}

/// Diaphonies (horizontale, verticale) de la cellule `(cx, cy)` : horizontale 0,35 dans le quart
/// gauche, verticale 0,35 dans le cinquième du haut, aucune ailleurs.
fn isi_at(g: &CellGrid, cx: u32, cy: u32) -> (f64, f64) {
    let h = if cx < g.cols / 4 { 0.35 } else { 0.0 };
    let v = if cy < g.rows / 5 { 0.35 } else { 0.0 };
    (h, v)
}

/// Un état : bits de toutes les cellules (grille), état assemblé, cellules connues (une cellule
/// de données sur trois, comme un bourrage).
struct Synth {
    bits: Vec<u8>,
    st: AssembledState,
    known: Vec<KnownCell>,
}

fn synth_state(g: CellGrid, counter: u32, seed: u64, sigma: f64, unobserved_rows: u32) -> Synth {
    let (cols, rows) = (g.cols as usize, g.rows as usize);
    let mut s = seed ^ u64::from(counter).wrapping_mul(0xA24B_AED4_963E_E407);
    let bits: Vec<u8> = (0..cols * rows)
        .map(|_| (splitmix(&mut s) & 1) as u8)
        .collect();
    let b = |x: i64, y: i64| -> f64 {
        if x < 0 || y < 0 || x >= cols as i64 || y >= rows as i64 {
            0.5
        } else {
            f64::from(bits[y as usize * cols + x as usize])
        }
    };
    let nd = g.data_cells();
    let np = g.pilot_count();
    let mut st = AssembledState {
        cond: 0,
        state: counter,
        pos: u64::from(counter),
        combine: Combine::Mean,
        frames: vec![u64::from(counter)],
        grid: g,
        soft: vec![f32::NAN; nd],
        nobs: vec![0; nd],
        pilot_soft: vec![f32::NAN; np],
        pilot_nobs: vec![0; np],
        pilot_level: vec![0; np],
    };
    let mut known = Vec::new();
    let mut d = 0usize;
    for cy in 0..g.rows {
        for cx in 0..g.cols {
            let (x, y) = (i64::from(cx), i64::from(cy));
            let (h, v) = isi_at(&g, cx, cy);
            let y_val = 0.1
                + 0.8 * b(x, y)
                + h * (b(x - 1, y) + b(x + 1, y) - 1.0)
                + v * (b(x, y - 1) + b(x, y + 1) - 1.0)
                + sigma * noise(&mut s);
            let observed = cy >= unobserved_rows;
            let bit = bits[cy as usize * cols + cx as usize];
            match g.pilot_at(cx, cy) {
                Some(p) => {
                    let p = p as usize;
                    st.pilot_level[p] = bit;
                    if observed {
                        st.pilot_soft[p] = y_val as f32;
                        st.pilot_nobs[p] = 1;
                    }
                }
                None => {
                    if observed {
                        st.soft[d] = y_val as f32;
                        st.nobs[d] = 1 + (d % 3) as u8;
                    }
                    if d % 3 == 0 {
                        known.push(KnownCell {
                            cell: d as u32,
                            bit,
                        });
                    }
                    d += 1;
                }
            }
        }
    }
    assert_eq!(d, nd);
    Synth { bits, st, known }
}

/// Bits des cellules de données (ordre des données).
fn data_bits(g: &CellGrid, bits: &[u8]) -> Vec<u8> {
    g.data_cell_positions()
        .iter()
        .map(|&(cx, cy)| bits[cy as usize * g.cols as usize + cx as usize])
        .collect()
}

/// Erreur dure (seuil 0,5) des cellules de données observées, par masque de position.
fn hard_error(g: &CellGrid, soft: &[f32], bits: &[u8], keep: impl Fn(u32, u32) -> bool) -> f64 {
    let db = data_bits(g, bits);
    let (mut n, mut e) = (0u64, 0u64);
    for (i, &(cx, cy)) in g.data_cell_positions().iter().enumerate() {
        if !soft[i].is_finite() || !keep(cx, cy) {
            continue;
        }
        n += 1;
        e += u64::from(u8::from(soft[i] >= 0.5) != db[i]);
    }
    e as f64 / n.max(1) as f64
}

/// Moindres carrés de RÉFÉRENCE, écrits indépendamment du module : caractéristiques recalculées
/// depuis les tableaux de l'état (voisine hors grille ou non observée : 0,5), sommes par zone
/// sur la fenêtre, même régularisation (`1e-6·n` sur la diagonale), résolution par
/// élimination de Gauss sans pivot puis remontée.
fn reference_weights(states: &[&Synth], cfg: NeighborEqConfig) -> Vec<Weights> {
    let g = states[0].st.grid;
    let (cols, rows) = (g.cols as usize, g.rows as usize);
    let nz = cfg.zones();
    let mut a = vec![[0f64; 20]; nz];
    for sy in states {
        let st = &sy.st;
        let mut cell = vec![f32::NAN; cols * rows];
        for (i, &(cx, cy)) in g.data_cell_positions().iter().enumerate() {
            if st.nobs[i] > 0 {
                cell[cy as usize * cols + cx as usize] = st.soft[i];
            }
        }
        for p in 0..g.pilot_count() {
            let (cx, cy) = g.pilot_cell(p as u32);
            if st.pilot_nobs[p] > 0 {
                cell[cy as usize * cols + cx as usize] = st.pilot_soft[p];
            }
        }
        let val = |x: i64, y: i64| -> f64 {
            if x < 0 || y < 0 || x >= cols as i64 || y >= rows as i64 {
                return 0.5;
            }
            let v = cell[y as usize * cols + x as usize];
            if v.is_finite() {
                f64::from(v)
            } else {
                0.5
            }
        };
        let mut add = |cx: u32, cy: u32, bit: u8| {
            let (x, y) = (i64::from(cx), i64::from(cy));
            let s = val(x, y);
            let f = [
                1.0,
                s,
                val(x - 1, y) + val(x + 1, y),
                val(x, y - 1) + val(x, y + 1),
            ];
            let zx = (cx * cfg.rx / g.cols).min(cfg.rx - 1);
            let zy = (cy * cfg.ry / g.rows).min(cfg.ry - 1);
            let z = &mut a[(zy * cfg.rx + zx) as usize];
            for p in 0..4 {
                for q in 0..4 {
                    z[p * 4 + q] += f[p] * f[q];
                }
                z[16 + p] += f[p] * f64::from(bit);
            }
        };
        for p in 0..g.pilot_count() {
            if st.pilot_nobs[p] > 0 {
                let (cx, cy) = g.pilot_cell(p as u32);
                add(cx, cy, st.pilot_level[p]);
            }
        }
        let pos = g.data_cell_positions();
        for k in &sy.known {
            let i = k.cell as usize;
            if st.nobs[i] > 0 {
                add(pos[i].0, pos[i].1, k.bit);
            }
        }
    }
    a.iter()
        .map(|z| {
            let mut m = [[0f64; 5]; 4];
            for i in 0..4 {
                for j in 0..4 {
                    m[i][j] = z[i * 4 + j];
                }
                m[i][i] += 1e-6 * z[0];
                m[i][4] = z[16 + i];
            }
            for c in 0..4 {
                for r in c + 1..4 {
                    let f = m[r][c] / m[c][c];
                    for k in c..5 {
                        m[r][k] -= f * m[c][k];
                    }
                }
            }
            let mut w = [0f64; 4];
            for i in (0..4).rev() {
                let mut acc = m[i][4];
                for j in i + 1..4 {
                    acc -= m[i][j] * w[j];
                }
                w[i] = acc / m[i][i];
            }
            w
        })
        .collect()
}

/// Bits des valeurs souples rendues : cellules de données, pilotes.
type SoftBits = (Vec<u32>, Vec<u32>);

fn soft_bits(st: &AssembledState) -> SoftBits {
    (
        st.soft.iter().map(|x| x.to_bits()).collect(),
        st.pilot_soft.iter().map(|x| x.to_bits()).collect(),
    )
}

// ------------------------------------------------------------------------------------------
// (a) Canal synthétique.

#[test]
fn equalizer_learns_the_least_squares_weights_and_reduces_the_error() {
    let g = grid();
    let cfg = NeighborEqConfig::default();
    let pos = g.data_cell_positions();
    let states: Vec<Synth> = (0..10).map(|c| synth_state(g, c, 7, 0.06, 0)).collect();
    let mut eq = NeighborEqualizer::new(cfg).unwrap();
    for (k, sy) in states.iter().enumerate() {
        let (out, rep) = eq.equalize(&sy.st, &sy.known, &pos);
        assert_eq!(rep.window, (k + 1).min(cfg.window));
        assert_eq!(rep.identity_zones, 0, "état {k}");
        let expected_known = g.pilot_count() + sy.known.len();
        assert_eq!(rep.learned_cells, expected_known);
        // Erreur dure : réduite là où il y a diaphonie, pas dégradée ailleurs.
        let left = |cx: u32, cy: u32| cx < g.cols / 4 && cy >= g.rows / 5;
        let top = |cx: u32, cy: u32| cy < g.rows / 5 && cx >= g.cols / 4;
        let clean = |cx: u32, cy: u32| cx >= g.cols / 4 && cy >= g.rows / 5;
        let (b0, b1) = (
            hard_error(&g, &sy.st.soft, &sy.bits, left),
            hard_error(&g, &out.soft, &sy.bits, left),
        );
        let (t0, t1) = (
            hard_error(&g, &sy.st.soft, &sy.bits, top),
            hard_error(&g, &out.soft, &sy.bits, top),
        );
        let (c0, c1) = (
            hard_error(&g, &sy.st.soft, &sy.bits, clean),
            hard_error(&g, &out.soft, &sy.bits, clean),
        );
        assert!(b0 > 0.02 && b1 < 0.25 * b0, "gauche {b0} → {b1}");
        assert!(t0 > 0.02 && t1 < 0.25 * t0, "haut {t0} → {t1}");
        assert!(c1 <= c0 + 0.002, "sans diaphonie {c0} → {c1}");
    }
    // Poids = moindres carrés de référence sur la fenêtre (8 derniers états). Écart d'arrondi
    // seulement : la référence additionne les voisines en f64, le module en f32 comme le
    // prototype (écart relatif ≈ 1e-8 sur les caractéristiques), ordre d'élimination différent.
    let window: Vec<&Synth> = states[states.len() - cfg.window..].iter().collect();
    let refw = reference_weights(&window, cfg);
    for (z, (w, r)) in eq.weights().iter().zip(&refw).enumerate() {
        for k in 0..4 {
            assert!((w[k] - r[k]).abs() < 1e-6, "zone {z} : {w:?} contre {r:?}");
        }
    }
    // Signe et place de la correction : diaphonie horizontale → w2 < 0 (colonnes de zones 0
    // et 1 sur 8, rangées 1 à 4), verticale → w3 < 0 (rangée de zones 0), ailleurs ≈ 0.
    for zy in 0..cfg.ry as usize {
        for zx in 0..cfg.rx as usize {
            let w = eq.weights()[zy * cfg.rx as usize + zx];
            let (h, v) = (zx < 2, zy == 0);
            assert!(w[1] > 0.5, "zone ({zx}, {zy}) : {w:?}");
            if h && v {
                // Coin : diaphonie dans les deux directions.
                assert!(w[2] < -0.03 && w[3] < -0.03, "zone ({zx}, {zy}) : {w:?}");
            } else if h {
                assert!(w[2] < -0.15, "zone ({zx}, {zy}) : {w:?}");
            } else {
                assert!(w[2].abs() < 0.03, "zone ({zx}, {zy}) : {w:?}");
            }
            if h && v {
            } else if v {
                assert!(w[3] < -0.15, "zone ({zx}, {zy}) : {w:?}");
            } else {
                assert!(w[3].abs() < 0.03, "zone ({zx}, {zy}) : {w:?}");
            }
        }
    }
}

#[test]
fn unobserved_cells_stay_unobserved_and_few_known_cells_keep_the_identity() {
    let g = grid();
    let pos = g.data_cell_positions();
    // 30 rangées jamais observées (rangées de zones 0 et 1 en partie).
    let sy = synth_state(g, 3, 9, 0.05, 30);
    let mut eq = NeighborEqualizer::new(NeighborEqConfig::default()).unwrap();
    let (out, _) = eq.equalize(&sy.st, &sy.known, &pos);
    for (i, (&a, &b)) in sy.st.soft.iter().zip(&out.soft).enumerate() {
        assert_eq!(a.is_finite(), b.is_finite(), "cellule {i}");
    }
    for (&a, &b) in sy.st.pilot_soft.iter().zip(&out.pilot_soft) {
        assert_eq!(a.is_finite(), b.is_finite());
    }
    assert_eq!(out.nobs, sy.st.nobs);
    assert_eq!(out.pilot_level, sy.st.pilot_level);
    // Sans cellule connue ni pilote observé : toutes les zones à l'identité, sorties = entrées.
    let mut blind = sy.st.clone();
    blind.pilot_nobs.iter_mut().for_each(|n| *n = 0);
    blind.pilot_soft.iter_mut().for_each(|v| *v = f32::NAN);
    let mut eq = NeighborEqualizer::new(NeighborEqConfig::default()).unwrap();
    let (out, rep) = eq.equalize(&blind, &[], &pos);
    assert_eq!(rep.identity_zones, 40);
    assert_eq!(soft_bits(out), soft_bits(&blind));
    assert!(eq.weights().iter().all(|w| *w == IDENTITY));
}

#[test]
fn discarded_state_leaves_the_window() {
    let g = grid();
    let pos = g.data_cell_positions();
    let a = synth_state(g, 1, 5, 0.05, 0);
    let b = synth_state(g, 2, 5, 0.05, 0);
    let mut e1 = NeighborEqualizer::new(NeighborEqConfig::default()).unwrap();
    let mut e2 = NeighborEqualizer::new(NeighborEqConfig::default()).unwrap();
    e1.equalize(&a.st, &a.known, &pos);
    e1.equalize(&b.st, &b.known, &pos);
    assert!(e1.discard_last());
    assert_eq!(e1.window_len(), 1);
    e2.equalize(&a.st, &a.known, &pos);
    let c = synth_state(g, 3, 5, 0.05, 0);
    let (o1, _) = e1.equalize(&c.st, &c.known, &pos);
    let o1 = soft_bits(o1);
    let (o2, _) = e2.equalize(&c.st, &c.known, &pos);
    assert_eq!(o1, soft_bits(o2));
}

// ------------------------------------------------------------------------------------------
// (b) Déterminisme et (d) vecteur figé.

/// FNV-1a 64 bits.
fn fnv(h: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *h ^= u64::from(b);
        *h = h.wrapping_mul(0x0100_0000_01B3);
    }
}

/// Empreinte de chaque état d'une suite de `n` états synthétiques égalisés (valeurs souples
/// et pilotes rendus, poids), et la suite des sorties.
fn run_sequence(n: u32) -> (Vec<u64>, Vec<SoftBits>) {
    let g = grid();
    let pos = g.data_cell_positions();
    let mut eq = NeighborEqualizer::new(NeighborEqConfig::default()).unwrap();
    let mut prints = Vec::new();
    let mut outs = Vec::new();
    for c in 0..n {
        let sy = synth_state(g, c, 0x5EED, 0.07, (c % 3) * 4);
        let (out, _) = eq.equalize(&sy.st, &sy.known, &pos);
        let bits = soft_bits(out);
        let mut h = 0xCBF2_9CE4_8422_2325u64;
        for v in bits.0.iter().chain(&bits.1) {
            fnv(&mut h, &v.to_le_bytes());
        }
        for w in eq.weights() {
            for x in w {
                fnv(&mut h, &x.to_bits().to_le_bytes());
            }
        }
        prints.push(h);
        outs.push(bits);
    }
    (prints, outs)
}

#[test]
fn two_passes_and_any_thread_count_give_the_same_bits() {
    let (p1, o1) = run_sequence(10);
    let (p2, o2) = run_sequence(10);
    assert_eq!(p1, p2);
    assert_eq!(o1, o2);
    for threads in [1, 8] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        let (p, _) = pool.install(|| run_sequence(10));
        assert_eq!(p, p1, "{threads} fils");
    }
    let (p, _) = vq_fast::par::serial_scope(|| run_sequence(10));
    assert_eq!(p, p1);
}

/// Vecteur figé : empreintes FNV-1a 64 des 6 premiers états de [`run_sequence`], relevées sur
/// PC (x86-64, Windows) au lot L8c. Les mêmes valeurs sont attendues sur arm64 (Android) : toute
/// différence signale une dépendance à la plate-forme.
#[test]
fn frozen_vector() {
    let (p, o) = run_sequence(6);
    let got: Vec<String> = p.iter().map(|h| format!("{h:016x}")).collect();
    // Quelques valeurs rendues en clair (cellule de données 20 000 et pilote 100 de l'état 5).
    let sample = (f32::from_bits(o[5].0[20_000]), f32::from_bits(o[5].1[100]));
    eprintln!("vecteur figé : {got:?} ; échantillon {sample:?}");
    assert_eq!(got, FROZEN, "échantillon {sample:?}");
    assert_eq!((o[5].0[20_000], o[5].1[100]), FROZEN_SAMPLE_BITS);
}

const FROZEN: [&str; 6] = [
    "9d4028108035c4e4",
    "e1f7b84504ee3232",
    "81112f7ecd09b413",
    "95e683864697717f",
    "75c29cc23f9c99b5",
    "4d6a07bf16a23c2c",
];
/// Bits `f32` de l'échantillon (0,083 541 8 et 0,921 342 7).
const FROZEN_SAMPLE_BITS: (u32, u32) = (0x3dab17f7, 0x3f6bdd1d);

// ------------------------------------------------------------------------------------------
// (c) Option coupée et chaîne complète.

const FORMAT: Ff1Format = Ff1Format {
    width: 1280,
    height: 800,
    module: 8,
    cell_px: 2,
    code: 1,
};

/// Images d'une suite de `states` états vus deux fois chacun par la caméra `cam`.
fn frames(cam: &Camera, states: u32, seed: u64) -> Vec<Vec<u8>> {
    let geo = Arc::new(Ff1Geometry::new_in(FORMAT, Ff1CodeSet::Decided).unwrap());
    let mut tx = Ff1Renderer::new(Arc::clone(&geo), 0, *b"L8C-EGAL").unwrap();
    let mut out = Vec::new();
    for i in 0..states {
        let c = 100 + i;
        let pl = payloads(&geo, c, seed);
        let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
        let img = tx.render_state(c, &refs).unwrap().to_vec();
        let f = capture(cam, &geo.layout, &img, None);
        out.push(f.clone());
        out.push(f);
    }
    out
}

type Key = (u32, usize, usize, usize, u64, Vec<(usize, u32, Vec<u8>)>);

fn key(s: &StateDecoded) -> Key {
    (
        s.report.counter,
        s.report.blocks,
        s.report.decoded,
        s.report.reference_agreeing,
        s.report.iterations,
        s.blocks
            .iter()
            .map(|b| (b.index, b.iterations, b.payload.clone()))
            .collect(),
    )
}

fn decode_all(cfg: Ff1ReceiverConfig, cam: &Camera, frames: &[Vec<u8>]) -> Vec<Key> {
    let mut rx = Ff1Receiver::new(cfg);
    let mut out = Vec::new();
    for (k, f) in frames.iter().enumerate() {
        let inp = input(
            f,
            cam.sw,
            cam.sh,
            k as u64,
            Some(1_000_000 + k as i64 * 33_333_333),
        );
        out.extend(rx.push_frame(&inp).states.iter().map(key));
    }
    out.extend(rx.flush().iter().map(key));
    out
}

#[test]
fn option_off_is_the_decoder_of_before() {
    let geo = Arc::new(Ff1Geometry::new_in(FORMAT, Ff1CodeSet::Decided).unwrap());
    let d = Ff1StateDecoder::new(Arc::clone(&geo), 0, *b"L8C-EGAL", l1_pilot_config()).unwrap();
    let d = d.with_neighbor_eq(None).unwrap();
    assert!(d.neighbor_eq().is_none());
    assert!(Ff1ReceiverConfig::default().neighbor_eq.is_none());
    assert!(vq_fast::ff1::RealtimeConfig::default()
        .receiver
        .neighbor_eq
        .is_none());
    // Réglages invalides refusés.
    let bad = NeighborEqConfig {
        window: 0,
        ..NeighborEqConfig::default()
    };
    let d = Ff1StateDecoder::new(Arc::clone(&geo), 0, *b"L8C-EGAL", l1_pilot_config()).unwrap();
    assert!(d.with_neighbor_eq(Some(bad)).is_none());
    // Chaîne complète, caméra dégradée ordinaire : défaut = option explicitement coupée.
    assert!(Ff1ReceiverConfig::default().validate().is_ok());
    assert!(Ff1ReceiverConfig {
        neighbor_eq: Some(bad),
        ..Ff1ReceiverConfig::default()
    }
    .validate()
    .is_err());
    // Chaîne complète, option coupée : empreintes relevées sur l'arbre D'AVANT le lot
    // (`git archive` du commit 76a8b65, mêmes fonctions `frames`, `key`, `decode_all`,
    // `keys_print` ; pièce `work/ff1/L8c/avant_empreintes.txt`), PC x86-64. Caméra dégradée
    // ordinaire, puis caméra floue (3 passes de flou binomial).
    let cam = Camera::degraded(1280, 800, 1.1, 4);
    let a = decode_all(Ff1ReceiverConfig::default(), &cam, &frames(&cam, 6, 4));
    assert_eq!(a.len(), 6);
    assert_eq!(format!("{:016x}", keys_print(&a)), "74572a959b4e0dc7");
    let blur = blurred_camera();
    let b = decode_all(Ff1ReceiverConfig::default(), &blur, &frames(&blur, 8, 8));
    assert_eq!(b.len(), 8);
    assert_eq!(format!("{:016x}", keys_print(&b)), "46d84b8e5cd84f94");
}

/// Empreinte FNV-1a 64 d'une suite de décodages (même définition que la pièce d'avant le lot).
fn keys_print(keys: &[Key]) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325u64;
    for k in keys {
        fnv(&mut h, &k.0.to_le_bytes());
        for v in [k.1 as u64, k.2 as u64, k.3 as u64, k.4] {
            fnv(&mut h, &v.to_le_bytes());
        }
        for (i, it, p) in &k.5 {
            fnv(&mut h, &(*i as u64).to_le_bytes());
            fnv(&mut h, &it.to_le_bytes());
            fnv(&mut h, &(p.len() as u64).to_le_bytes());
            fnv(&mut h, p);
        }
    }
    h
}

/// Caméra floue (3 passes du flou binomial : interférence entre cellules de 2 px).
fn blurred_camera() -> Camera {
    Camera {
        blur_passes: 3,
        ..Camera::degraded(1280, 800, 1.1, 8)
    }
}

/// Réglages invalides passés directement au récepteur : l'égaliseur est COUPÉ (décodage de
/// l'option coupée), le décodeur jamais ; assertion dans les compilations de mise au point.
#[test]
#[cfg_attr(debug_assertions, should_panic(expected = "réglages invalides"))]
fn invalid_settings_cut_the_equalizer_never_the_decoder() {
    let bad = NeighborEqConfig {
        window: 0,
        ..NeighborEqConfig::default()
    };
    let cfg = Ff1ReceiverConfig {
        neighbor_eq: Some(bad),
        ..Ff1ReceiverConfig::default()
    };
    let rx = Ff1Receiver::new(cfg);
    assert!(rx.neighbor_eq().is_none());
    let cam = Camera::degraded(1280, 800, 1.1, 4);
    let fr = frames(&cam, 6, 4);
    assert_eq!(
        decode_all(cfg, &cam, &fr),
        decode_all(Ff1ReceiverConfig::default(), &cam, &fr)
    );
}

#[test]
fn option_on_decodes_a_blurred_camera_better_whatever_the_threads() {
    let cam = blurred_camera();
    let fr = frames(&cam, 8, 8);
    let off = decode_all(Ff1ReceiverConfig::default(), &cam, &fr);
    let on_cfg = Ff1ReceiverConfig {
        neighbor_eq: Some(NeighborEqConfig::default()),
        ..Ff1ReceiverConfig::default()
    };
    let on = decode_all(on_cfg, &cam, &fr);
    assert_eq!(on.len(), off.len());
    let agree = |v: &[Key]| -> usize { v.iter().map(|k| k.3).sum() };
    let decoded = |v: &[Key]| -> usize { v.iter().map(|k| k.2).sum() };
    let iters = |v: &[Key]| -> u64 { v.iter().map(|k| k.4).sum() };
    eprintln!(
        "caméra floue : accord des références {} → {}, blocs décodés {} → {}, itérations {} → {}",
        agree(&off),
        agree(&on),
        decoded(&off),
        decoded(&on),
        iters(&off),
        iters(&on)
    );
    assert!(agree(&on) > agree(&off));
    assert!(decoded(&on) >= decoded(&off));
    // Même résultat sur un fil (mode séquentiel) et dans un pool de 8 fils.
    let serial = vq_fast::par::serial_scope(|| decode_all(on_cfg, &cam, &fr));
    assert_eq!(serial, on);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(8)
        .build()
        .unwrap();
    assert_eq!(pool.install(|| decode_all(on_cfg, &cam, &fr)), on);
    // Charges : celles de l'option coupée pour les blocs décodés des deux côtés.
    for (a, b) in off.iter().zip(&on) {
        assert_eq!(a.0, b.0);
        for (ib, _, p) in &b.5 {
            if let Some((_, _, q)) = a.5.iter().find(|x| x.0 == *ib) {
                assert_eq!(p, q);
            }
        }
    }
}

#[test]
fn neighbor_module_is_reexported() {
    // Chemins publics utilisés par les outils (labo, banc, CLI).
    let w = neighbor::solve(&[0.0; 20]);
    assert_eq!(w, IDENTITY);
    let _: Option<vq_fast::ff1::NeighborEqualizer> =
        vq_fast::ff1::NeighborEqualizer::new(vq_fast::ff1::NeighborEqConfig::default());
}

// ------------------------------------------------------------------------------------------
// Corrections après relecture : changement de grille, variantes moins chères, temps réel.

/// Une grille de même taille bordée mais d'autre forme (98 × 48 puis 48 × 98) : la bordure est
/// reposée à 0,5, le résultat est celui d'un égaliseur neuf.
#[test]
fn a_new_grid_of_the_same_padded_size_resets_the_border() {
    let a = CellGrid::new(Rect::new(0, 0, 196, 96), 2, 8).unwrap();
    let b = CellGrid::new(Rect::new(0, 0, 96, 196), 2, 8).unwrap();
    assert_eq!((a.cols, a.rows, b.cols, b.rows), (98, 48, 48, 98));
    let cfg = NeighborEqConfig {
        rx: 1,
        ry: 1,
        window: 1,
        ..NeighborEqConfig::default()
    };
    // Valeurs fortes sur la première grille : une bordure périmée se verrait.
    let sa = synth_state(a, 1, 3, 0.05, 0);
    let mut high = sa.st.clone();
    high.soft.iter_mut().for_each(|v| *v = 0.95);
    high.pilot_soft.iter_mut().for_each(|v| *v = 0.95);
    let sb = synth_state(b, 2, 3, 0.05, 0);
    let pb = b.data_cell_positions();
    let mut reused = NeighborEqualizer::new(cfg).unwrap();
    reused.equalize(&high, &sa.known, &a.data_cell_positions());
    let (o1, _) = reused.equalize(&sb.st, &sb.known, &pb);
    let o1 = soft_bits(o1);
    let mut fresh = NeighborEqualizer::new(cfg).unwrap();
    let (o2, _) = fresh.equalize(&sb.st, &sb.known, &pb);
    assert_eq!(o1, soft_bits(o2));
    assert_eq!(reused.weights(), fresh.weights());
}

#[test]
fn settings_from_a_spec() {
    assert_eq!(
        NeighborEqConfig::from_spec("").unwrap(),
        NeighborEqConfig::default()
    );
    let c = NeighborEqConfig::from_spec("f32:k2:z1x1:w4").unwrap();
    assert_eq!(
        c,
        NeighborEqConfig {
            rx: 1,
            ry: 1,
            window: 4,
            learn_every: 2,
            apply_f32: true,
        }
    );
    for bad in ["k0", "w0", "z8", "z0x5", "q", "k65", "f64"] {
        assert!(NeighborEqConfig::from_spec(bad).is_err(), "{bad}");
    }
}

/// Apprentissage un état sur 2 : les états intermédiaires sont corrigés avec les poids du
/// dernier état appris et n'entrent pas dans la fenêtre ; un état appris écarté est réappris
/// au passage suivant ; un état non appris écarté ne change rien.
#[test]
fn learning_every_other_state_reuses_the_weights() {
    let g = grid();
    let pos = g.data_cell_positions();
    let cfg = NeighborEqConfig {
        learn_every: 2,
        ..NeighborEqConfig::default()
    };
    let st: Vec<Synth> = (0..6).map(|c| synth_state(g, c, 21, 0.06, 0)).collect();
    let mut eq = NeighborEqualizer::new(cfg).unwrap();
    let mut every = NeighborEqualizer::new(NeighborEqConfig::default()).unwrap();
    let (o, r) = eq.equalize(&st[0].st, &st[0].known, &pos);
    let o0 = soft_bits(o);
    assert!(r.learned_cells > 0);
    let (e0, _) = every.equalize(&st[0].st, &st[0].known, &pos);
    assert_eq!(o0, soft_bits(e0), "premier état appris comme le défaut");
    let w0 = eq.weights().to_vec();
    let (_, r) = eq.equalize(&st[1].st, &st[1].known, &pos);
    assert_eq!((r.learned_cells, r.window), (0, 1));
    assert_eq!(eq.weights(), &w0[..]);
    assert!(!eq.discard_last(), "état non appris : fenêtre inchangée");
    assert_eq!(eq.window_len(), 1);
    let (_, r) = eq.equalize(&st[2].st, &st[2].known, &pos);
    assert!(r.learned_cells > 0);
    assert_eq!(r.window, 2);
    assert!(eq.discard_last());
    assert_eq!(eq.window_len(), 1);
    // Réappris tout de suite (état 3, normalement sauté) ; le rythme reste celui des rangs
    // d'état (4 appris, 5 sauté).
    let (_, r) = eq.equalize(&st[3].st, &st[3].known, &pos);
    assert!(r.learned_cells > 0);
    assert_eq!(r.window, 2);
    let (_, r) = eq.equalize(&st[4].st, &st[4].known, &pos);
    assert!(r.learned_cells > 0);
    assert_eq!(r.window, 3);
    let (_, r) = eq.equalize(&st[5].st, &st[5].known, &pos);
    assert_eq!((r.learned_cells, r.window), (0, 3));
}

/// Application en `f32` : mêmes poids, valeurs proches de l'application en `f64` (écart
/// d'arrondi), erreur dure inchangée à 0,1 % près.
#[test]
fn f32_application_stays_close_to_the_reference() {
    let g = grid();
    let pos = g.data_cell_positions();
    let cfg = NeighborEqConfig {
        apply_f32: true,
        ..NeighborEqConfig::default()
    };
    let mut a = NeighborEqualizer::new(NeighborEqConfig::default()).unwrap();
    let mut b = NeighborEqualizer::new(cfg).unwrap();
    for c in 0..4 {
        let sy = synth_state(g, c, 33, 0.06, 0);
        let (oa, _) = a.equalize(&sy.st, &sy.known, &pos);
        let oa = oa.clone();
        let (ob, _) = b.equalize(&sy.st, &sy.known, &pos);
        let ob = ob.clone();
        assert_eq!(a.weights(), b.weights());
        let mut worst = 0f32;
        for (x, y) in oa.soft.iter().zip(&ob.soft) {
            assert_eq!(x.is_finite(), y.is_finite());
            if x.is_finite() {
                worst = worst.max((x - y).abs());
            }
        }
        assert!(worst < 1e-5, "écart {worst}");
        let all = |_: u32, _: u32| true;
        let (ea, eb) = (
            hard_error(&g, &oa.soft, &sy.bits, all),
            hard_error(&g, &ob.soft, &sy.bits, all),
        );
        assert!((ea - eb).abs() < 1e-3, "{ea} contre {eb}");
    }
}

/// Pipeline temps réel (`Ff1Realtime`, plusieurs répartitions de fils) avec l'option : mêmes
/// états et mêmes blocs que `Ff1Receiver` hors ligne avec l'option, et différents de l'option
/// coupée (l'égaliseur est bien actif dans le fil d'étalonnage).
#[test]
fn pipeline_with_the_option_matches_the_offline_receiver_with_the_option() {
    let cam = blurred_camera();
    let fr = frames(&cam, 8, 8);
    let base = RealtimeConfig::default().receiver;
    let on_rx = Ff1ReceiverConfig {
        neighbor_eq: Some(NeighborEqConfig::default()),
        ..base
    };
    let off = decode_all(base, &cam, &fr);
    let on = decode_all(on_rx, &cam, &fr);
    assert_eq!(on.len(), off.len());
    assert_ne!(
        on, off,
        "l'option doit changer le décodage sur une caméra floue"
    );
    for (f, l, rx, reference) in [(1, 1, on_rx, &on), (3, 2, on_rx, &on), (2, 1, base, &off)] {
        let cfg = RealtimeConfig {
            front_threads: f,
            ldpc_threads: l,
            input_queue: 256,
            degrade: false,
            receiver: rx,
            ..RealtimeConfig::default()
        };
        let mut rt = Ff1Realtime::start(cfg).unwrap();
        for (k, img) in fr.iter().enumerate() {
            let r = rt.submit(FramePlane {
                luma: img,
                width: cam.sw,
                height: cam.sh,
                row_stride: cam.sw,
                index: k as u64,
                ts: Some(1_000_000 + k as i64 * 33_333_333),
                dropped_before: 0,
            });
            assert_eq!(r, Submit::Accepted);
        }
        let stats = rt.finish();
        assert!(!stats.worker_panicked);
        let mut got = Vec::new();
        while let Some(e) = rt.try_recv() {
            if let RealtimeEvent::State(e) = e {
                got.push(key(&e.state));
            }
        }
        assert_eq!(
            &got, reference,
            "F = {f}, L = {l}, option {:?}",
            rx.neighbor_eq
        );
    }
}
