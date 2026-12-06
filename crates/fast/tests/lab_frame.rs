//! Conformité au labo et chaîne complète sur image synthétique parfaite, sans fichier hors dépôt.
//!
//! 1. `tests/vectors/lab_frame_vectors.txt` est PRODUIT PAR LE CODE DU LABO
//!    (`ff1-labreplay vectors`, voir la documentation de la crate) : le rendu des tests
//!    (`tests/common/synth.rs`) doit donner les mêmes empreintes CRC32C d'images, les mêmes
//!    grilles, les mêmes niveaux de pilotes et la même permutation « etat » ; la géométrie portée
//!    est donc celle que le labo affiche.
//! 2. L'image rendue, vue par une caméra synthétique SANS DÉFAUT (homographie avec perspective,
//!    échelle 1,55 px capteur par px écran, suréchantillonnage 2 × 2), traverse le front produit :
//!    verrouillage, bandeaux, règles, recalage, égalisation, assemblage et étalonnage aveugle sur
//!    pilotes doivent retrouver tous les bits. Les défauts réels (flou, bruit, déformation locale,
//!    obturateur déroulant, marqueurs manquants) sont dans `front_robustness.rs`.

#[path = "common/synth.rs"]
mod synth;

use synth::{capture, data_bits, render, Camera};
use vq_fast::assemble::{combine, Combine};
use vq_fast::calib::pilots::{PilotCalibrator, PilotConfig, PilotModel};
use vq_fast::front::{FrameInput, FrontEnd, FrontOptions, LabFrameFormat};
use vq_fast::{interleave, labgen};

struct Vectors {
    tag: u32,
    seed: u64,
    grids: Vec<Vec<u64>>,
    renders: Vec<(u16, u32, u32)>,
    pilots: Vec<(u16, u32, Vec<u8>)>,
    perms: Vec<(usize, u64, Vec<u32>)>,
}

fn vectors() -> Vectors {
    let text = include_str!("vectors/lab_frame_vectors.txt");
    let mut v = Vectors {
        tag: 0,
        seed: 0,
        grids: Vec::new(),
        renders: Vec::new(),
        pilots: Vec::new(),
        perms: Vec::new(),
    };
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split_whitespace().collect();
        match f.first().copied() {
            Some("campaign_tag") => v.tag = u32::from_str_radix(f[1], 16).unwrap(),
            Some("seed") => v.seed = f[1].parse().unwrap(),
            Some("grid") => v
                .grids
                .push(f[2..].iter().map(|x| x.parse().unwrap()).collect()),
            Some("render") => v.renders.push((
                f[1].parse().unwrap(),
                f[2].parse().unwrap(),
                u32::from_str_radix(f[3], 16).unwrap(),
            )),
            Some("pilots") => v.pilots.push((
                f[1].parse().unwrap(),
                f[2].parse().unwrap(),
                f[3].split(',').map(|x| x.parse().unwrap()).collect(),
            )),
            Some("perm_etat") => v.perms.push((
                f[1].parse().unwrap(),
                u64::from_str_radix(f[2], 16).unwrap(),
                f[3].split(',').map(|x| x.parse().unwrap()).collect(),
            )),
            _ => {}
        }
    }
    v
}

fn format(v: &Vectors) -> LabFrameFormat {
    synth::format(v.seed, v.tag)
}

#[test]
fn rendering_matches_the_lab_vectors() {
    let v = vectors();
    let fmt = format(&v);
    assert_eq!(fmt.schedule.total, 6);
    for (cond, g) in v.grids.iter().enumerate() {
        let grid = fmt.grid(cond as u16).unwrap();
        let mine = [
            u64::from(grid.cols),
            u64::from(grid.rows),
            u64::from(grid.x0),
            u64::from(grid.y0),
            grid.pilot_count() as u64,
            grid.data_cells() as u64,
        ];
        assert_eq!(&mine[..], &g[..], "grille {cond}");
    }
    assert_eq!(v.renders.len(), 6);
    for &(cond, state, crc) in &v.renders {
        let img = render(&fmt, cond, state);
        assert_eq!(vq_wire::crc32c(&img), crc, "rendu {cond} {state}");
    }
    for (cond, state, lv) in &v.pilots {
        let mine = labgen::pilot_levels(v.seed, *cond, *state, lv.len(), 2);
        assert_eq!(&mine, lv, "pilotes {cond} {state}");
    }
    assert_eq!(v.perms.len(), 3);
    for (n, hash, head) in &v.perms {
        let p = interleave::lab_state(*n);
        assert_eq!(&p[..head.len()], &head[..], "permutation {n}");
        let mut h = 0u64;
        for &x in &p {
            h = vq_softfec::prng::mix64(h ^ u64::from(x));
        }
        assert_eq!(h, *hash, "empreinte de la permutation {n}");
    }
}

#[test]
fn synthetic_capture_through_the_whole_front() {
    let v = vectors();
    let fmt = format(&v);
    let (cond, state) = (0u16, 1u32);
    let img = render(&fmt, cond, state);
    let cam = Camera::ideal();
    let shot = capture(&cam, &fmt.layout, &img, None);
    let mut fe = FrontEnd::new(fmt.clone(), FrontOptions::default());
    let mut obs = Vec::new();
    for index in 0..2u64 {
        let out = fe.process(
            &FrameInput {
                index,
                ts: Some(index as i64 * 33_333_333),
                dropped_before: 0,
                luma: &shot,
                width: cam.sw,
                height: cam.sh,
            },
            &|c| c == 0,
        );
        assert!(out.locked, "verrouillage");
        assert_eq!(out.markers, 15);
        assert!(out.rms_px < 0.5, "résidu {}", out.rms_px);
        assert_eq!(out.headers, [Some((cond, state)), Some((cond, state))]);
        assert!(out.clean_row_fraction > 0.99, "{}", out.clean_row_fraction);
        assert_eq!(out.observations.len(), 1);
        obs.extend(out.observations);
    }
    let grid = fmt.grid(cond).unwrap();
    let bits = data_bits(fmt.seed, cond, state, grid.data_cells());
    let o = &obs[0];
    assert_eq!(o.data_valid as usize, grid.data_cells());
    let errors = o
        .soft
        .iter()
        .zip(&bits)
        .filter(|(&y, &b)| u8::from(y >= 0.5) != b)
        .count();
    assert_eq!(errors, 0, "décisions dures");
    let refs: Vec<_> = obs.iter().collect();
    let mean = combine(&refs, Combine::Mean).unwrap();
    assert!(mean.nobs.iter().all(|&n| n == 2));
    let union = combine(&refs, Combine::Union).unwrap();
    assert_eq!(union.observed(), grid.data_cells());
    for st in [&mean, &union] {
        let mut cal = PilotCalibrator::new(PilotConfig {
            model: PilotModel::Hist { bins: 64 },
            rx: 1,
            ry: 1,
            window: 1,
        })
        .unwrap();
        let (llr, rep) = cal.calibrate(st);
        assert_eq!(rep.erased_cells, 0);
        let wrong = llr
            .iter()
            .zip(&bits)
            .filter(|(&l, &b)| l == 0 || (l < 0) != (b == 1))
            .count();
        assert_eq!(wrong, 0, "signes des LLR aveugles");
    }
}
