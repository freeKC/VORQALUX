//! Allers-retours sans canal : image rendue → analyseur (géométrie identité). Toute erreur
//! symbole ici est un défaut du labo, pas du canal.

use vq_lab_core::analyze::{wilson95, AlignMode, AnalysisReport, AnalyzeOptions, Analyzer};
use vq_lab_core::campaign::Campaign;
use vq_lab_core::capture::FrameRecord;
use vq_lab_core::levels::{code_to_linear, linear_to_code, rgb_to_yuv};
use vq_lab_core::modulation::ModulationRegistry;
use vq_lab_core::render::{FrameRenderer, PixelFormat};

const W: u32 = 960;
const H: u32 = 600;

fn campaign(conds: &[String]) -> Campaign {
    let text = format!(
        r#"{{"format":"vqlab-campaign-1","name":"aller-retour","seed":20261202,
            "display":{{"width":{W},"height":{H},"refresh_hz":60.0}},
            "conditions":[{}]}}"#,
        conds.join(",")
    );
    Campaign::from_json(&text).unwrap()
}

fn analyze(
    c: &Campaign,
    frames: &[(Vec<u8>, Option<Vec<u8>>)],
    align: AlignMode,
) -> AnalysisReport {
    let reg = ModulationRegistry::default();
    let opts = AnalyzeOptions {
        align,
        ..Default::default()
    };
    let mut a = Analyzer::new(c, &reg, opts).unwrap();
    for (i, (y, uv)) in frames.iter().enumerate() {
        let rec = FrameRecord {
            index: i as u64,
            sensor_timestamp_ns: Some(i as i64 * 33_333_333),
            ..Default::default()
        };
        a.process(&rec, y, W as usize, H as usize, uv.as_deref())
            .unwrap();
    }
    a.finish()
}

/// Plans Y et UV 4:2:0 (moyenne 2 × 2) d'une image RVBA, comme un convertisseur BT.601 JFIF.
fn yuv420(rgba: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let (w, h) = (W as usize, H as usize);
    let mut y = vec![0u8; w * h];
    let mut uv = vec![0u8; (w / 2) * (h / 2) * 2];
    for j in 0..h {
        for i in 0..w {
            let p = &rgba[(j * w + i) * 4..];
            let (yy, _, _) = rgb_to_yuv(f32::from(p[0]), f32::from(p[1]), f32::from(p[2]));
            y[j * w + i] = (yy + 0.5).clamp(0.0, 255.0) as u8;
        }
    }
    for j in 0..h / 2 {
        for i in 0..w / 2 {
            let (mut su, mut sv) = (0f32, 0f32);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let p = &rgba[((2 * j + dy) * w + 2 * i + dx) * 4..];
                let (_, u, v) = rgb_to_yuv(f32::from(p[0]), f32::from(p[1]), f32::from(p[2]));
                su += u;
                sv += v;
            }
            let k = (j * (w / 2) + i) * 2;
            uv[k] = (su / 4.0 + 0.5).clamp(0.0, 255.0) as u8;
            uv[k + 1] = (sv / 4.0 + 0.5).clamp(0.0, 255.0) as u8;
        }
    }
    (y, uv)
}

#[test]
fn every_luma_modulation_and_cell_size_is_error_free() {
    let mut conds = Vec::new();
    for (m, l) in [("binary", 2), ("pam", 4), ("pam", 8), ("pam", 16)] {
        for c in 1..=16 {
            conds.push(format!(
                r#"{{"label":"{m}{l}-c{c}","modulation":"{m}","levels":{l},"cell_px":{c},"hold":1,"duration_s":0.02}}"#
            ));
        }
    }
    let camp = campaign(&conds);
    let reg = ModulationRegistry::default();
    let r = FrameRenderer::new(&camp, &reg, W, H, 60.0).unwrap();
    let frames: Vec<(Vec<u8>, Option<Vec<u8>>)> = (0..camp.conditions.len() as u16)
        .map(|ci| (r.render_gray(ci, 0).unwrap(), None))
        .collect();
    let rep = analyze(&camp, &frames, AlignMode::None);
    assert_eq!(rep.frames_locked, frames.len() as u64);
    for c in &rep.conditions {
        let expected = r.plans[usize::from(c.index)].grid.data_cells() as u64;
        assert_eq!(
            c.symbols_observed, expected,
            "{} : symboles observés",
            c.label
        );
        assert_eq!(c.symbol_errors, 0, "{} : erreurs", c.label);
        assert_eq!(c.states_clean, 1, "{}", c.label);
        // Sans bruit : I = log2(L) (à la quantification de l'histogramme près).
        let lb = (c.levels as f64).log2();
        assert!(
            (c.mi_bits - lb).abs() < 0.02,
            "{} : I = {}",
            c.label,
            c.mi_bits
        );
    }
}

#[test]
fn rgb_and_single_channel_roundtrip() {
    let conds: Vec<String> = [
        (r#""rgb""#, 4, 4),
        (r#""rgb""#, 2, 8),
        (r#""r""#, 4, 4),
        (r#""g""#, 8, 2),
    ]
    .iter()
    .map(|(ch, l, c)| {
        format!(
            r#"{{"label":"{}-L{l}-c{c}","modulation":"pam","levels":{l},"cell_px":{c},"channels":{ch},"hold":1,"duration_s":0.02}}"#,
            ch.trim_matches('"')
        )
    })
    .collect();
    let camp = campaign(&conds);
    let reg = ModulationRegistry::default();
    let r = FrameRenderer::new(&camp, &reg, W, H, 60.0).unwrap();
    let mut frames = Vec::new();
    for ci in 0..camp.conditions.len() as u16 {
        let mut rgba = vec![0u8; r.frame_len(PixelFormat::Rgba8)];
        r.render(ci, 0, PixelFormat::Rgba8, &mut rgba).unwrap();
        let (y, uv) = yuv420(&rgba);
        frames.push((y, Some(uv)));
    }
    let rep = analyze(&camp, &frames, AlignMode::None);
    for c in &rep.conditions {
        assert!(c.symbols_observed > 0, "{}", c.label);
        assert_eq!(
            c.symbol_errors, 0,
            "{} : {} erreurs",
            c.label, c.symbol_errors
        );
    }
}

#[test]
fn blind_and_truth_alignment_keep_zero_errors() {
    let conds: Vec<String> = [("binary", 2, 1), ("pam", 4, 2), ("pam", 16, 5)]
        .iter()
        .map(|(m, l, c)| {
            format!(r#"{{"label":"{m}{l}c{c}","modulation":"{m}","levels":{l},"cell_px":{c},"hold":1,"duration_s":0.02}}"#)
        })
        .collect();
    let camp = campaign(&conds);
    let r = FrameRenderer::new(&camp, &ModulationRegistry::default(), W, H, 60.0).unwrap();
    let frames: Vec<_> = (0..3u16)
        .map(|ci| (r.render_gray(ci, 0).unwrap(), None))
        .collect();
    for align in [AlignMode::Pilots, AlignMode::Truth] {
        let rep = analyze(&camp, &frames, align);
        for c in &rep.conditions {
            assert_eq!(c.symbol_errors, 0, "{:?} {}", align, c.label);
            assert!(
                c.align_shift_px < 0.3,
                "{:?} {} : décalage {}",
                align,
                c.label,
                c.align_shift_px
            );
        }
    }
}

#[test]
fn coded_mode_measures_unique_verified_bytes() {
    let conds = vec![
        r#"{"label":"bin-c2-rs","modulation":"binary","cell_px":2,"hold":2,"duration_s":0.1,
            "coding":{"mode":"coded","rs_n":255,"rs_k":223}}"#
            .to_string(),
        r#"{"label":"pam4-c3-rs-int","modulation":"pam","levels":4,"cell_px":3,"hold":2,"duration_s":0.1,
            "coding":{"mode":"coded","rs_n":128,"rs_k":96,"interleave":true}}"#
            .to_string(),
    ];
    let camp = campaign(&conds);
    let r = FrameRenderer::new(&camp, &ModulationRegistry::default(), W, H, 60.0).unwrap();
    // États 0, 0 (doublon), 1 de chaque condition.
    let mut frames = Vec::new();
    for ci in 0..2u16 {
        for s in [0u32, 0, 1] {
            frames.push((r.render_gray(ci, s).unwrap(), None));
        }
    }
    let rep = analyze(&camp, &frames, AlignMode::Pilots);
    for c in &rep.conditions {
        let cd = c.coded.as_ref().unwrap();
        assert!(cd.blocks_per_state >= 4, "{}", c.label);
        assert_eq!(
            cd.unique_verified,
            2 * cd.blocks_per_state as u64,
            "{}",
            c.label
        );
        assert_eq!(cd.verified, 3 * cd.blocks_per_state as u64, "{}", c.label);
        assert_eq!(cd.false_positive, 0);
        assert_eq!(c.throughput.nouveaux, 2 * cd.blocks_per_state as u64);
        assert_eq!(c.throughput.doublons, cd.blocks_per_state as u64);
        // Base de temps : 2 états affichés (0 et 1).
        assert_eq!(c.states_displayed, 2, "{}", c.label);
        let expected = (2 * cd.blocks_per_state * cd.payload_per_block) as f64 / c.duration_s;
        assert!((c.throughput.utile_final_octet_s.unwrap() - expected).abs() < 1e-6);
        // Grappes publiées (amendement 3 de MODULATIONS.md §6.1) : un état distinct par grappe,
        // intervalle conservateur = Wilson sur 2 états entiers, jamais celui de 2 × blocs.
        let b = cd.blocks_per_state as u64;
        assert_eq!(cd.state_blocks, vec![(0, b, b), (1, b, b)], "{}", c.label);
        assert_eq!(cd.state_clusters, 2);
        assert_eq!(cd.m_eff, 2.0);
        assert_eq!(cd.verified_fraction_states_ci95, wilson95(2, 2));
        assert!(cd.verified_fraction_states_ci95.0 < cd.verified_fraction_cluster_ci95.0);
    }
}

#[test]
fn state_identification_under_rolling_shutter_mixing() {
    // Haut de l'image : état 4 ; bas : état 5 ; bande intermédiaire : mélange linéaire progressif
    // (pose à cheval sur la transition). Les rangées mélangées doivent être rejetées, les autres
    // attribuées au bon état, sans aucune erreur.
    let conds = vec![
        r#"{"label":"pam4","modulation":"pam","levels":4,"cell_px":3,"hold":1,"duration_s":0.2}"#
            .to_string(),
    ];
    let camp = campaign(&conds);
    let r = FrameRenderer::new(&camp, &ModulationRegistry::default(), W, H, 60.0).unwrap();
    let a = r.render_gray(0, 4).unwrap();
    let b = r.render_gray(0, 5).unwrap();
    let (y1, y2) = (250usize, 330usize);
    let mut mix = a.clone();
    for y in y1..H as usize {
        let alpha = if y >= y2 {
            1.0
        } else {
            (y - y1) as f64 / (y2 - y1) as f64
        };
        for x in 0..W as usize {
            let i = y * W as usize + x;
            let la = f64::from(code_to_linear(a[i]));
            let lb = f64::from(code_to_linear(b[i]));
            mix[i] = linear_to_code((1.0 - alpha) * la + alpha * lb);
        }
    }
    let rep = analyze(&camp, &[(mix, None)], AlignMode::None);
    let f = &rep.frames[0];
    let states: Vec<u32> = f.groups.iter().map(|g| g.1).collect();
    assert!(states.contains(&4) && states.contains(&5), "{:?}", f.groups);
    let c = &rep.conditions[0];
    assert_eq!(c.symbol_errors, 0, "erreurs dans les rangées acceptées");
    // La bande mélangée (80 lignes sur 600) est rejetée, pas davantage que nécessaire.
    assert!(
        f.clean_row_fraction < 0.95 && f.clean_row_fraction > 0.75,
        "{}",
        f.clean_row_fraction
    );
}

#[test]
fn calibration_conditions_noiseless() {
    let conds = vec![
        r#"{"label":"aplats","modulation":"flat","levels":5,"cell_px":4,"hold":1,"duration_s":0.1}"#.to_string(),
        r#"{"label":"damier-c2","modulation":"checker","cell_px":2,"hold":1,"duration_s":0.05}"#.to_string(),
        r#"{"label":"mire","modulation":"spatial_freq","cell_px":1,"hold":1,"duration_s":0.05}"#.to_string(),
        r#"{"label":"echelon","modulation":"temporal_step","cell_px":8,"hold":1,"duration_s":0.05}"#.to_string(),
    ];
    let camp = campaign(&conds);
    let r = FrameRenderer::new(&camp, &ModulationRegistry::default(), W, H, 60.0).unwrap();
    let mut frames = Vec::new();
    for ci in 0..4u16 {
        for s in 0..2 {
            frames.push((r.render_gray(ci, s).unwrap(), None));
        }
    }
    let rep = analyze(&camp, &frames, AlignMode::None);
    println!("{}", vq_lab_core::output::summary(&rep));
    let cal = |i: usize| rep.conditions[i].calibration.clone().unwrap();
    let flat = cal(0);
    assert_eq!(flat["levels"][1]["noise_std"].as_f64().unwrap(), 0.0);
    assert!(
        (flat["levels"][1]["uniformity_min_over_max"]
            .as_f64()
            .unwrap()
            - 1.0)
            .abs()
            < 1e-9
    );
    let chk = cal(1);
    assert!(
        (chk["contrast_mean"].as_f64().unwrap() - 1.0).abs() < 0.01,
        "{chk}"
    );
    assert_eq!(chk["threshold_error_rate_oracle"].as_f64().unwrap(), 0.0);
    assert_eq!(chk["threshold_error_rate_blind"].as_f64().unwrap(), 0.0);
    let mire = cal(2);
    for b in mire["bands"].as_array().unwrap() {
        assert!(
            (b["contrast_mean"].as_f64().unwrap() - 1.0).abs() < 0.01,
            "{b}"
        );
    }
    let step = cal(3);
    assert_eq!(step["mixed_row_fraction"].as_f64().unwrap(), 0.0, "{step}");
    assert!(
        step["mean_abs_measured_minus_predicted"].as_f64().unwrap() < 0.01,
        "{step}"
    );
}

/// Non-régression (relecture « visites surcomptées ») : une image à cheval sur deux conditions,
/// dont la SUIVANTE occupe la plus grande part, ne doit ouvrir ni une visite parasite de la
/// précédente ni une seconde visite de la suivante. Images : A dernier état, (A dernier état en
/// haut | B état 0 en bas, majoritaire), B état 0, B état 1.
#[test]
fn boundary_frame_does_not_open_spurious_visits() {
    let conds = vec![
        r#"{"label":"A","modulation":"pam","levels":4,"cell_px":3,"hold":1,"duration_s":0.05}"#
            .to_string(),
        r#"{"label":"B","modulation":"binary","cell_px":3,"hold":1,"duration_s":0.05}"#.to_string(),
    ];
    let camp = campaign(&conds);
    let r = FrameRenderer::new(&camp, &ModulationRegistry::default(), W, H, 60.0).unwrap();
    let last_a = r.schedule.states[0] - 1;
    let a = r.render_gray(0, last_a).unwrap();
    let b0 = r.render_gray(1, 0).unwrap();
    let split = 180 * W as usize;
    let mut mixed = b0.clone();
    mixed[..split].copy_from_slice(&a[..split]);
    let frames = vec![
        (a, None),
        (mixed, None),
        (b0, None),
        (r.render_gray(1, 1).unwrap(), None),
    ];
    let rep = analyze(&camp, &frames, AlignMode::None);
    let f = &rep.frames[1];
    assert_eq!(f.groups.len(), 2, "{:?}", f.groups);
    let (ca, cb) = (&rep.conditions[0], &rep.conditions[1]);
    assert_eq!(ca.symbol_errors + cb.symbol_errors, 0);
    assert_eq!(ca.tours, 1, "A : visites");
    assert_eq!(ca.states_displayed, 1, "A : états affichés");
    assert_eq!(cb.tours, 1, "B : visites");
    assert_eq!(cb.states_displayed, 2, "B : états affichés");
    assert!(ca.states_displayed <= u64::from(ca.states_in_schedule));
}

/// Décodeurs à seuils adaptés aux données (`binary_dd`, `pam_dd`, relecture « asymétries de
/// décodeur ») : sans canal, aucune erreur, mêmes symboles observés que les décodeurs nominaux.
#[test]
fn data_driven_decoders_are_error_free_without_channel() {
    let conds: Vec<String> = [("binary", 2, 2), ("pam", 4, 3), ("pam", 8, 4)]
        .iter()
        .map(|(m, l, c)| {
            format!(r#"{{"label":"{m}{l}","modulation":"{m}","levels":{l},"cell_px":{c},"hold":1,"duration_s":0.02}}"#)
        })
        .collect();
    let camp = campaign(&conds);
    let reg = ModulationRegistry::default();
    let r = FrameRenderer::new(&camp, &reg, W, H, 60.0).unwrap();
    let opts = AnalyzeOptions {
        align: AlignMode::None,
        decoders: vec![
            ("binary2".into(), "binary_dd".into()),
            ("pam4".into(), "pam_dd".into()),
            ("pam8".into(), "pam_dd".into()),
        ],
        ..Default::default()
    };
    let mut a = Analyzer::new(&camp, &reg, opts).unwrap();
    for ci in 0..3u16 {
        let rec = FrameRecord {
            index: u64::from(ci),
            ..Default::default()
        };
        a.process(
            &rec,
            &r.render_gray(ci, 0).unwrap(),
            W as usize,
            H as usize,
            None,
        )
        .unwrap();
    }
    let rep = a.finish();
    for c in &rep.conditions {
        assert!(c.decoder.ends_with("_dd"), "{}", c.decoder);
        assert!(c.symbols_observed > 0, "{}", c.label);
        assert_eq!(c.symbol_errors, 0, "{}", c.label);
    }
}
