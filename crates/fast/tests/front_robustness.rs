//! Robustesse du front sur captures synthétiques DÉGRADÉES (relecture L1b : l'image parfaite de
//! `lab_frame.rs` ne gardait ni le verrouillage, ni le recalage, ni l'échantillonnage, ni la
//! pureté des règles). Aucun fichier hors dépôt ; images produites par `tests/common/synth.rs`.
//!
//! 1. Flou, bruit, vignetage et champ de déformation LOCAL de ±1 px écran : le recalage par
//!    pilotes doit retrouver ce champ, et sans recalage les décisions doivent se dégrader.
//! 2. Obturateur déroulant : deux états mélangés par rangée de capteur ; rangées pures propres
//!    et attribuées au bon état, rangées mélangées écartées.
//! 3. Marqueurs : un effacé → verrouillage sur trois (masque), deux effacés → pas de verrouillage.
//! 4. Entrées hostiles : pas de panique.
//! 5. Valeurs souples, validité et pureté identiques au FRONT DU LABO sur ces mêmes captures et
//!    sur une capture à bruit fort (σ = 14 niveaux, où la pureté doit tenir compte du bruit
//!    estimé) : `tests/vectors/lab_front_vectors.txt`, produit par `ff1-labreplay vectors`.
//!    L'empreinte CRC32C exacte est seulement signalée ; font foi le nombre de cellules valides,
//!    la fraction de rangées propres (10⁻⁶), 256 valeurs souples (10⁻⁴) et leur somme (10⁻⁶ relatif).
//!
//! Garde mesurée par mutations (lot L1b, `work/ff1/L1b/mutations/`) : les treize mutations du
//! front, de l'égaliseur et de l'assemblage essayées font échouer au moins un test.

#[path = "common/synth.rs"]
mod synth;

use synth::{capture, data_bits, erase_marker, render, warp_at, Camera};
use vq_fast::front::{FrameInput, FrameOutput, FrontEnd, FrontOptions, LabFrameFormat, Sensor};

const SEED: u64 = 2_026_120_399;

fn format() -> LabFrameFormat {
    let text = include_str!("vectors/lab_frame_vectors.txt");
    let tag = text
        .lines()
        .find_map(|l| l.strip_prefix("campaign_tag "))
        .map(|t| u32::from_str_radix(t.trim(), 16).unwrap())
        .unwrap();
    synth::format(SEED, tag)
}

fn run(fe: &mut FrontEnd, cam: &Camera, shot: &[u8], index: u64, want: u16) -> FrameOutput {
    fe.process(
        &FrameInput {
            index,
            ts: Some(index as i64 * 33_333_333),
            dropped_before: 0,
            luma: shot,
            width: cam.sw,
            height: cam.sh,
        },
        &|c| c == want,
    )
}

/// Taux d'erreur dur des cellules observées et nombre de cellules observées.
fn ber(soft: &[f32], bits: &[u8]) -> (f64, usize) {
    let (mut n, mut e) = (0usize, 0usize);
    for (&y, &b) in soft.iter().zip(bits) {
        if y.is_finite() {
            n += 1;
            e += usize::from(u8::from(y >= 0.5) != b);
        }
    }
    (e as f64 / n.max(1) as f64, n)
}

#[test]
fn registration_recovers_a_local_deformation_field() {
    let fmt = format();
    for (cond, state) in [(0u16, 1u32), (1, 2)] {
        let img = render(&fmt, cond, state);
        let cam = Camera::degraded(11 + u64::from(cond));
        let shot = capture(&cam, &fmt.layout, &img, None);
        let grid = fmt.grid(cond).unwrap();
        let bits = data_bits(fmt.seed, cond, state, grid.data_cells());
        let mut fe = FrontEnd::new(fmt.clone(), FrontOptions::default());
        let out = run(&mut fe, &cam, &shot, 0, cond);
        assert!(out.locked);
        assert_eq!(out.markers, 15);
        assert_eq!(out.headers, [Some((cond, state)), Some((cond, state))]);
        assert_eq!(out.observations.len(), 1, "{cond}");
        let o = &out.observations[0];
        // Champ retrouvé : comparé au champ imposé aux centres d'une grille de points intérieurs
        // (marge d'une demi-tuile au bord).
        let d = fmt.layout.data;
        let tile = f64::from(12 * 8 * grid.cell_px);
        let mut errs = Vec::new();
        let mut y = f64::from(d.y0) + tile / 2.0;
        while y <= f64::from(d.y1) - tile / 2.0 {
            let mut x = f64::from(d.x0) + tile / 2.0;
            while x <= f64::from(d.x1) - tile / 2.0 {
                let (ox, oy) = o.offsets.at(x, y);
                let (wx, wy) = warp_at(&d, cam.warp, x, y);
                errs.push((ox - wx).hypot(oy - wy));
                x += tile / 2.0;
            }
            y += tile / 2.0;
        }
        errs.sort_by(|a, b| a.total_cmp(b));
        let med = errs[errs.len() / 2];
        let max = errs[errs.len() - 1];
        let (b_on, n_on) = ber(&o.soft, &bits);
        // Sans recalage : la déformation de ±1 px écran déplace les cellules.
        let mut fe0 = FrontEnd::new(
            fmt.clone(),
            FrontOptions {
                align: false,
                ..FrontOptions::default()
            },
        );
        let out0 = run(&mut fe0, &cam, &shot, 0, cond);
        let (b_off, _) = ber(&out0.observations[0].soft, &bits);
        eprintln!(
            "cond {cond} : champ |écart| médian {med:.4} max {max:.4} px écran sur {} points ; \
             BER avec recalage {b_on:.2e} ({n_on} cellules), sans {b_off:.2e}",
            errs.len()
        );
        assert!(n_on * 100 >= grid.data_cells() * 99, "{n_on}");
        assert!(med < 0.1, "écart médian du champ {med}");
        assert!(max < 0.2, "écart max du champ {max}");
        assert!(b_on < 1e-3, "BER avec recalage {b_on}");
        if cond == 0 {
            // En 2 px, ±1 px écran vaut ±½ cellule : sans recalage, des cellules sont lues à
            // cheval (en 3 px, le tiers de cellule passe encore : seul le champ est contrôlé).
            assert!(b_off > 1e-2, "BER sans recalage {b_off}");
        }
    }
}

#[test]
fn rolling_shutter_mixed_rows_are_rejected() {
    let fmt = format();
    let (cond, sa, sb) = (0u16, 1u32, 2u32);
    let (a, b) = (render(&fmt, cond, sa), render(&fmt, cond, sb));
    let cam = Camera::degraded(21);
    let band = synth::SHUTTER_BAND;
    let shot = capture(&cam, &fmt.layout, &a, Some((&b, band)));
    let mut fe = FrontEnd::new(fmt.clone(), FrontOptions::default());
    let out = run(&mut fe, &cam, &shot, 0, cond);
    assert!(out.locked);
    assert_eq!(out.headers, [Some((cond, sa)), Some((cond, sb))]);
    assert_eq!(out.observations.len(), 2, "deux états vus");
    let grid = fmt.grid(cond).unwrap();
    // Mélange `t` vu par chacune des deux règles à la hauteur de la rangée de cellules `cy`
    // (la rotation de la caméra fait différer les deux côtés de quelques rangées de capteur).
    let t_sides = |cy: u32| {
        let (_, y) = grid.cell_center(0, cy);
        [0usize, 1].map(|side| {
            let x = fmt.layout.ruler_stripe_center(side, 6);
            let (_, v) = cam.hm.apply(x, y).unwrap();
            ((v - band.0) / (band.1 - band.0)).clamp(0.0, 1.0)
        })
    };
    for o in &out.observations {
        let bits = data_bits(fmt.seed, cond, o.state, grid.data_cells());
        let mine = |t: f64| if o.state == sa { t } else { 1.0 - t };
        let (mut pure, mut pure_clean, mut mixed, mut mixed_clean) = (0, 0, 0, 0);
        for cy in 0..grid.rows {
            let t = t_sides(cy).map(mine);
            let clean = o.row_clean[cy as usize];
            if t.iter().all(|&x| x == 0.0) {
                pure += 1;
                pure_clean += usize::from(clean);
            } else if t.iter().all(|x| (0.3..=0.7).contains(x)) {
                mixed += 1;
                mixed_clean += usize::from(clean);
            }
            // Une rangée propre de cet état n'est jamais à majorité de l'autre état.
            if clean {
                assert!(
                    t.iter().all(|&x| x < 0.5),
                    "état {} rangée {cy} propre avec t = {t:?}",
                    o.state
                );
            }
        }
        let (e, n) = ber(&o.soft, &bits);
        eprintln!(
            "état {} : rangées pures {pure} dont propres {pure_clean} ; mélangées (0,3..0,7) \
             {mixed} dont propres {mixed_clean} ; BER {e:.2e} sur {n} cellules",
            o.state
        );
        assert!(
            pure > 50 && pure_clean * 100 >= pure * 98,
            "{pure_clean}/{pure}"
        );
        assert!(mixed > 5 && mixed_clean == 0, "{mixed_clean}/{mixed}");
        assert!(e < 1e-3, "BER {e}");
    }
}

#[test]
fn three_markers_lock_two_do_not() {
    let fmt = format();
    let cam = Camera::degraded(31);
    let mut img = render(&fmt, 0, 1);
    erase_marker(&mut img, &fmt.layout, 2);
    let shot = capture(&cam, &fmt.layout, &img, None);
    let out = run(
        &mut FrontEnd::new(fmt.clone(), FrontOptions::default()),
        &cam,
        &shot,
        0,
        0,
    );
    assert!(out.locked, "trois marqueurs");
    assert_eq!(out.markers, 0b1011);
    assert!(out.rms_px < 0.5, "{}", out.rms_px);
    assert_eq!(out.observations.len(), 1);
    erase_marker(&mut img, &fmt.layout, 1);
    let shot = capture(&cam, &fmt.layout, &img, None);
    let out = run(
        &mut FrontEnd::new(fmt.clone(), FrontOptions::default()),
        &cam,
        &shot,
        0,
        0,
    );
    assert!(!out.locked, "deux marqueurs : {:04b}", out.markers);
    assert!(out.observations.is_empty());
}

#[test]
fn hostile_inputs_do_not_panic() {
    let fmt = format();
    assert!(
        Sensor::new(&[0u8; 16], usize::MAX, 3).is_none(),
        "débordement"
    );
    assert!(Sensor::new(&[0u8; 16], 4, 5).is_none(), "tampon court");
    assert!(Sensor::new(&[0u8; 16], 1, 16).is_none(), "largeur 1");
    let mut fe = FrontEnd::new(fmt, FrontOptions::default());
    let black = vec![0u8; 640 * 400];
    let white = vec![255u8; 640 * 400];
    let mut rng = 7u64;
    let noise: Vec<u8> = (0..640 * 400)
        .map(|_| {
            rng = rng
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (rng >> 56) as u8
        })
        .collect();
    let cases: [(&[u8], usize, usize); 7] = [
        (&black, 640, 400),
        (&white, 640, 400),
        (&noise, 640, 400),
        (&black[..100], 640, 400),
        (&black, 0, 400),
        (&black, 1, 1),
        (&black, usize::MAX / 2, 3),
    ];
    for (i, (luma, w, h)) in cases.into_iter().enumerate() {
        let out = fe.process(
            &FrameInput {
                index: i as u64,
                ts: None,
                dropped_before: 0,
                luma,
                width: w,
                height: h,
            },
            &|_| true,
        );
        assert!(!out.locked, "cas {i}");
        assert!(out.observations.is_empty(), "cas {i}");
    }
}

/// Valeurs attendues du front du labo (`lab_front_vectors.txt`).
#[derive(Default)]
struct LabFrame {
    locked: bool,
    markers: u8,
    headers: [Option<(u16, u32)>; 2],
    clean: f64,
    obs: Vec<LabObs>,
}

struct LabObs {
    cond: u16,
    state: u32,
    valid: u64,
    crc: u32,
    sum: f64,
    samples: Vec<(usize, f32)>,
}

fn parse_hdr(s: &str) -> Option<(u16, u32)> {
    let (c, st) = s.split_once(':')?;
    Some((c.parse().ok()?, st.parse().ok()?))
}

fn lab_vectors() -> Vec<(String, u64, LabFrame)> {
    let text = include_str!("vectors/lab_front_vectors.txt");
    let mut out: Vec<(String, u64, LabFrame)> = Vec::new();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split_whitespace().collect();
        match f.first().copied() {
            Some("frame") => out.push((
                f[1].to_string(),
                f[2].parse().unwrap(),
                LabFrame {
                    locked: f[3] == "1",
                    markers: f[4].parse().unwrap(),
                    headers: [parse_hdr(f[5]), parse_hdr(f[6])],
                    clean: f[7].parse().unwrap(),
                    obs: Vec::new(),
                },
            )),
            Some("obs") => {
                let fr = &mut out.last_mut().unwrap().2;
                fr.obs.push(LabObs {
                    cond: f[1].parse().unwrap(),
                    state: f[2].parse().unwrap(),
                    valid: f[3].parse().unwrap(),
                    crc: u32::from_str_radix(f[4], 16).unwrap(),
                    sum: f[5].parse().unwrap(),
                    samples: Vec::new(),
                });
            }
            Some("samples") => {
                let o = out.last_mut().unwrap().2.obs.last_mut().unwrap();
                o.samples = f[1..]
                    .iter()
                    .map(|p| {
                        let (i, v) = p.split_once('=').unwrap();
                        (
                            i.parse().unwrap(),
                            if v == "nan" {
                                f32::NAN
                            } else {
                                v.parse().unwrap()
                            },
                        )
                    })
                    .collect();
            }
            _ => {}
        }
    }
    out
}

#[test]
fn front_matches_the_lab_on_degraded_captures() {
    let fmt = format();
    let lab = lab_vectors();
    assert!(lab.len() >= 5, "vecteurs du labo");
    let mut fe: Option<(String, FrontEnd)> = None;
    for (name, frame, want) in &lab {
        if fe.as_ref().is_none_or(|(n, _)| n != name) {
            fe = Some((
                name.clone(),
                FrontEnd::new(fmt.clone(), FrontOptions::default()),
            ));
        }
        let (cam, shot, cond) = synth::scenario(&fmt, name, *frame);
        let out = run(&mut fe.as_mut().unwrap().1, &cam, &shot, *frame, cond);
        let ctx = format!("{name} image {frame}");
        assert_eq!(out.locked, want.locked, "{ctx}");
        assert_eq!(out.markers, want.markers, "{ctx}");
        assert_eq!(out.headers, want.headers, "{ctx}");
        assert!(
            (out.clean_row_fraction - want.clean).abs() < 1e-6,
            "{ctx} : rangées propres {} contre {} (labo)",
            out.clean_row_fraction,
            want.clean
        );
        let mut observations = out.observations;
        observations.sort_by_key(|o| (o.cond, o.state));
        assert_eq!(observations.len(), want.obs.len(), "{ctx}");
        for (o, w) in observations.iter().zip(&want.obs) {
            assert_eq!((o.cond, o.state), (w.cond, w.state), "{ctx}");
            assert_eq!(o.data_valid, w.valid, "{ctx} : cellules valides");
            for &(i, v) in &w.samples {
                let mine = o.soft[i];
                assert!(
                    mine.is_nan() == v.is_nan() && (v.is_nan() || (mine - v).abs() < 1e-4),
                    "{ctx} : cellule {i} : {mine} contre {v} (labo)"
                );
            }
            let sum: f64 = o
                .soft
                .iter()
                .filter(|v| v.is_finite())
                .map(|&v| f64::from(v))
                .sum();
            assert!(
                (sum - w.sum).abs() <= 1e-6 * w.sum.abs().max(1.0),
                "{ctx} : somme {sum} contre {} (labo)",
                w.sum
            );
            let mut crc_in = Vec::with_capacity(o.soft.len() * 4);
            for &v in &o.soft {
                crc_in.extend_from_slice(&synth::soft_bits(v).to_le_bytes());
            }
            let crc = vq_wire::crc32c(&crc_in);
            if crc != w.crc {
                // Empreinte exacte (même machine que le labo) : seulement signalée, les
                // contrôles à tolérance ci-dessus font foi sur une autre plateforme.
                eprintln!("{ctx} : empreinte {crc:08X} contre {:08X} (labo)", w.crc);
            }
        }
    }
}
