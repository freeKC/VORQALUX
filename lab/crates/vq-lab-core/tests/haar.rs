//! Modulations Haar dans la chaîne complète du labo, sans canal : rendu → front-end → analyse.
//! Toute erreur ici est un défaut du labo ou du décodeur, pas du canal. Puis rejeu
//! multirésolution (images réduites par intégration surfacique) : ce test vérifie le MÉCANISME
//! (étages grossiers lisibles, étages fins non) sur des images idéales, pas une performance
//! physique.

use std::path::PathBuf;

use vq_lab_core::analyze::{AlignMode, AnalysisReport, AnalyzeOptions, Analyzer};
use vq_lab_core::campaign::Campaign;
use vq_lab_core::capture::{CaptureMeta, CaptureSet, CaptureWriter, FrameRecord, CAPTURE_FORMAT};
use vq_lab_core::modulation::ModulationRegistry;
use vq_lab_core::multires::{sweep, write_multires, Downscale};
use vq_lab_core::render::FrameRenderer;

fn campaign(w: u32, h: u32, conds: &[&str]) -> Campaign {
    let text = format!(
        r#"{{"format":"vqlab-campaign-1","name":"haar","seed":4242,
            "display":{{"width":{w},"height":{h},"refresh_hz":60.0}},
            "conditions":[{}]}}"#,
        conds.join(",")
    );
    Campaign::from_json(&text).unwrap()
}

fn analyze(c: &Campaign, frames: &[Vec<u8>], w: u32, h: u32, align: AlignMode) -> AnalysisReport {
    let opts = AnalyzeOptions {
        align,
        ..Default::default()
    };
    let mut a = Analyzer::new(c, &ModulationRegistry::default(), opts).unwrap();
    for (i, y) in frames.iter().enumerate() {
        let rec = FrameRecord {
            index: i as u64,
            sensor_timestamp_ns: Some(i as i64 * 33_333_333),
            ..Default::default()
        };
        a.process(&rec, y, w as usize, h as usize, None).unwrap();
    }
    a.finish()
}

const P: &str = r#""levels":8,"level_space":"linear","hold":1"#;

#[test]
fn every_haar_variant_is_error_free_at_every_stage() {
    let conds = [
        format!(r#"{{"label":"p0-c1","modulation":"haar_p0","cell_px":1,{P},"duration_s":0.02}}"#),
        format!(r#"{{"label":"p0-c3","modulation":"haar_p0","cell_px":3,{P},"duration_s":0.02}}"#),
        format!(
            r#"{{"label":"p1d2-c1","modulation":"haar_p1","cell_px":1,{P},"duration_s":0.02}}"#
        ),
        format!(
            r#"{{"label":"p1d2-c2","modulation":"haar_p1","cell_px":2,{P},"duration_s":0.02}}"#
        ),
        format!(
            r#"{{"label":"p1d3-c1","modulation":"haar_p1","cell_px":1,{P},"duration_s":0.02,"params":{{"depth":3}}}}"#
        ),
        format!(
            r#"{{"label":"p1d3-c2-amp","modulation":"haar_p1","cell_px":2,{P},"duration_s":0.02,
               "params":{{"depth":3,"b_levels":[0.35,0.65],"amplitudes":[0.03,0.02,0.015]}}}}"#
        ),
        format!(
            r#"{{"label":"p1d4-c1","modulation":"haar_p1","cell_px":1,{P},"duration_s":0.02,"params":{{"depth":4}},"pilot_spacing":4}}"#
        ),
    ];
    let refs: Vec<&str> = conds.iter().map(String::as_str).collect();
    let camp = campaign(960, 600, &refs);
    let r = FrameRenderer::new(&camp, &ModulationRegistry::default(), 960, 600, 60.0).unwrap();
    let frames: Vec<Vec<u8>> = (0..camp.conditions.len() as u16)
        .map(|ci| r.render_gray(ci, 0).unwrap())
        .collect();
    for align in [AlignMode::None, AlignMode::Pilots] {
        let rep = analyze(&camp, &frames, 960, 600, align);
        for c in &rep.conditions {
            let n = r.plans[usize::from(c.index)].grid.data_cells() as u64;
            assert_eq!(c.symbols_observed, n, "{align:?} {}", c.label);
            assert_eq!(c.symbol_errors, 0, "{align:?} {}", c.label);
            assert!(!c.stages.is_empty(), "{}", c.label);
            let mut total = 0;
            for s in &c.stages {
                assert_eq!(s.symbol_errors, 0, "{align:?} {} {}", c.label, s.name);
                assert_eq!(s.symbols_observed, s.symbols_per_state);
                // Sans bruit, chaque étage transporte 1 bit par symbole.
                assert!(
                    s.mi_bits > 0.98,
                    "{} {} : I = {}",
                    c.label,
                    s.name,
                    s.mi_bits
                );
                // Amplitude reçue = amplitude émise à la quantification 8 bits près.
                assert!(
                    (s.gain - 1.0).abs() < 0.2,
                    "{} {} : gain {}",
                    c.label,
                    s.name,
                    s.gain
                );
                total += s.symbols_per_state;
            }
            assert_eq!(total, n);
            assert!((c.mi_bits - 1.0).abs() < 0.02);
            assert!(
                (c.throughput.information_bit_s - c.throughput.brut_affiche_bit_s).abs()
                    < 0.02 * c.throughput.brut_affiche_bit_s
            );
        }
    }
}

#[test]
fn coded_haar_reconstructs_unique_verified_bytes() {
    let conds = [format!(
        r#"{{"label":"p1d3-rs","modulation":"haar_p1","cell_px":1,{P},"duration_s":0.1,"params":{{"depth":3}},
           "coding":{{"mode":"coded","rs_n":255,"rs_k":223}}}}"#
    )];
    let camp = campaign(960, 600, &[conds[0].as_str()]);
    let r = FrameRenderer::new(&camp, &ModulationRegistry::default(), 960, 600, 60.0).unwrap();
    let frames: Vec<Vec<u8>> = [0u32, 0, 1]
        .iter()
        .map(|&s| r.render_gray(0, s).unwrap())
        .collect();
    let rep = analyze(&camp, &frames, 960, 600, AlignMode::Pilots);
    let c = &rep.conditions[0];
    let cd = c.coded.as_ref().unwrap();
    assert!(cd.blocks_per_state >= 10);
    assert_eq!(cd.unique_verified, 2 * cd.blocks_per_state as u64);
    assert_eq!(cd.verified, 3 * cd.blocks_per_state as u64);
    assert_eq!(cd.false_positive, 0);
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("vqlab-haar-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// Même émission, récepteurs de résolutions différentes : les étages grossiers de Haar restent
/// lisibles là où le binaire dense de même cellule s'effondre ; le binaire à grosse cellule
/// survit aussi (avec 16 à 64 fois moins de bits). Images idéales réduites, pas de canal.
#[test]
fn multiresolution_replay_keeps_coarse_stages() {
    // 1600 × 1000 : à ÷4, une bande de règle (6 px écran) fait encore 1,5 pixel capteur. En
    // 1280 × 800 (5 px écran), elle tombe à 1,25 pixel et le repliement fausse la pureté lue sur
    // certains codes : la règle ne certifie plus la pureté (limite documentée, FORMAT.md §4.2).
    let (w, h) = (1600u32, 1000u32);
    let conds = [
        format!(
            r#"{{"label":"p1d3-c1","modulation":"haar_p1","cell_px":1,{P},"duration_s":0.02,"params":{{"depth":3}}}}"#
        ),
        r#"{"label":"bin-c1","modulation":"binary","cell_px":1,"hold":1,"duration_s":0.02}"#.into(),
        r#"{"label":"bin-c8","modulation":"binary","cell_px":8,"hold":1,"duration_s":0.02}"#.into(),
    ];
    let refs: Vec<&str> = conds.iter().map(String::as_str).collect();
    let camp = campaign(w, h, &refs);
    let r = FrameRenderer::new(&camp, &ModulationRegistry::default(), w, h, 60.0).unwrap();
    let dir = tmp("multires");
    let meta = CaptureMeta {
        format: CAPTURE_FORMAT.into(),
        device: Some("rendu idéal (test)".into()),
        camera_id: None,
        width: w,
        height: h,
        chroma: false,
        fps_target: None,
        exposure_ns_requested: None,
        iso_requested: None,
        focus_mode: None,
        notes: None,
        frame_count: 0,
    };
    let mut wr = CaptureWriter::create(&dir, meta).unwrap();
    for ci in 0..3u16 {
        let rec = FrameRecord {
            sensor_timestamp_ns: Some(i64::from(ci) * 33_333_333),
            ..Default::default()
        };
        wr.push(rec, &r.render_gray(ci, 0).unwrap(), None).unwrap();
    }
    wr.finish().unwrap();
    let mut set = CaptureSet::open(&dir).unwrap();
    let specs = [
        Downscale::new(1.0, 0.0),
        Downscale::new(2.0, 0.0),
        Downscale::new(4.0, 0.0),
    ];
    let pts = sweep(
        &mut set,
        &camp,
        &ModulationRegistry::default(),
        &AnalyzeOptions::default(),
        &specs,
        |_, _| {},
    )
    .unwrap();
    write_multires(&pts, &dir.join("res")).unwrap();
    assert!(dir.join("res").join("multires.csv").exists());
    let stage = |p: usize, name: &str| {
        pts[p].report.conditions[0]
            .stages
            .iter()
            .find(|s| s.name == name)
            .unwrap()
            .clone()
    };
    for (p, pt) in pts.iter().enumerate() {
        let rep = &pt.report;
        assert_eq!(rep.frames_identified, 3, "÷{}", pt.spec.factor);
        for s in &rep.conditions[0].stages {
            println!(
                "÷{} haar {} ({} px) : SER {:.4} gain {:.3} I {:.3}",
                pt.spec.factor, s.name, s.feature_px, s.ser, s.gain, s.mi_bits
            );
        }
        for c in &rep.conditions[1..] {
            println!(
                "÷{} {} : SER {:.4} I {:.3}",
                pt.spec.factor, c.label, c.ser, c.mi_bits
            );
        }
        let _ = p;
    }
    // Pleine résolution : tout est exact.
    for c in &pts[0].report.conditions {
        assert_eq!(c.symbol_errors, 0, "{}", c.label);
    }
    // ÷2 : B et l'étage 1 (blocs de 4 px = 2 pixels capteur) restent exacts ; ÷4 : B exact,
    // étage 1 (1 pixel capteur) dégradé mais porteur d'information. L'étage 3 (1 px) est perdu
    // dans les deux cas, comme le binaire de 1 px ; le binaire de 8 px survit.
    assert!(stage(1, "E1").ser < 1e-3, "÷2 E1 {}", stage(1, "E1").ser);
    assert!(stage(2, "E1").ser < 0.2 && stage(2, "E1").mi_bits > 0.3);
    for p in [1, 2] {
        assert_eq!(stage(p, "B").symbol_errors, 0, "÷{}", specs[p].factor);
        assert!(
            stage(p, "E3").ser > 0.2,
            "÷{} E3 {}",
            specs[p].factor,
            stage(p, "E3").ser
        );
        let bin1 = &pts[p].report.conditions[1];
        assert!(
            bin1.ser > 0.2,
            "÷{} binaire 1 px : {}",
            specs[p].factor,
            bin1.ser
        );
        let bin8 = &pts[p].report.conditions[2];
        assert!(
            bin8.ser < 1e-3,
            "÷{} binaire 8 px : {}",
            specs[p].factor,
            bin8.ser
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
