//! Témoin multirésolution non ondelette `binary_mix` dans la chaîne complète du labo, sans canal :
//! rendu → front-end → analyse (métriques par classe, mode codé par classe, décodeurs limités),
//! puis rejeu réduit idéal (mécanisme : classes grossières lisibles, classes fines non). Toute
//! erreur ici est un défaut du labo, pas du canal ; rien de ce fichier n'est une mesure physique.

use std::path::PathBuf;

use vq_lab_core::analyze::{AlignMode, AnalysisReport, AnalyzeOptions, Analyzer};
use vq_lab_core::campaign::Campaign;
use vq_lab_core::capture::{CaptureMeta, CaptureSet, CaptureWriter, FrameRecord, CAPTURE_FORMAT};
use vq_lab_core::modulation::ModulationRegistry;
use vq_lab_core::multires::{sweep, Downscale};
use vq_lab_core::render::{CondKind, FrameRenderer};

fn campaign(w: u32, h: u32, conds: &[String]) -> Campaign {
    let text = format!(
        r#"{{"format":"vqlab-campaign-1","name":"mix","seed":5151,
            "display":{{"width":{w},"height":{h},"refresh_hz":60.0}},
            "conditions":[{}]}}"#,
        conds.join(",")
    );
    Campaign::from_json(&text).unwrap()
}

fn analyze_with(
    c: &Campaign,
    frames: &[Vec<u8>],
    w: u32,
    h: u32,
    align: AlignMode,
    decoders: Vec<(String, String)>,
) -> AnalysisReport {
    let opts = AnalyzeOptions {
        align,
        decoders,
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

fn mix(label: &str, cell_px: u32, cells: &str, shares: &str, extra: &str) -> String {
    format!(
        r#"{{"label":"{label}","modulation":"binary_mix","cell_px":{cell_px},"hold":1,
            "duration_s":0.05,"params":{{"cells":{cells},"shares":{shares}}}{extra}}}"#
    )
}

#[test]
fn every_class_is_error_free_through_the_full_chain() {
    let conds = vec![
        mix("mix248", 1, "[2,4,8]", "[0.3,0.3,0.4]", ""),
        mix(
            "mix1248",
            1,
            "[1,2,4,8]",
            "[0.2308,0.2308,0.2308,0.3076]",
            "",
        ),
        mix("mix124-c2", 2, "[1,2,4]", "[0.0476,0.1905,0.7619]", ""),
        mix("mix13-c3", 3, "[1,3]", "[0.5,0.5]", r#","pilot_spacing":6"#),
    ];
    let camp = campaign(960, 600, &conds);
    let r = FrameRenderer::new(&camp, &ModulationRegistry::default(), 960, 600, 60.0).unwrap();
    let frames: Vec<Vec<u8>> = (0..camp.conditions.len() as u16)
        .map(|ci| r.render_gray(ci, 0).unwrap())
        .collect();
    for align in [AlignMode::None, AlignMode::Pilots] {
        let rep = analyze_with(&camp, &frames, 960, 600, align, Vec::new());
        for c in &rep.conditions {
            let n = match &r.plans[usize::from(c.index)].kind {
                CondKind::Data { layout, .. } => layout.count as u64,
                CondKind::Calib(_) => unreachable!(),
            };
            assert_eq!(c.symbols_observed, n, "{align:?} {}", c.label);
            assert_eq!(c.symbol_errors, 0, "{align:?} {}", c.label);
            assert!(c.stages.len() >= 2, "{}", c.label);
            let mut total = 0;
            let mut prev_px = u32::MAX;
            for s in &c.stages {
                assert_eq!(s.symbol_errors, 0, "{align:?} {} {}", c.label, s.name);
                assert_eq!(s.symbols_observed, s.symbols_per_state);
                assert!(
                    s.feature_px < prev_px,
                    "classes de la plus grosse à la plus fine"
                );
                prev_px = s.feature_px;
                assert_eq!(s.name, format!("{}px", s.feature_px));
                assert!(
                    s.mi_bits > 0.98,
                    "{} {} : I = {}",
                    c.label,
                    s.name,
                    s.mi_bits
                );
                assert!(
                    (s.gain - 1.0).abs() < 0.05,
                    "{} {} : gain {}",
                    c.label,
                    s.name,
                    s.gain
                );
                total += s.symbols_per_state;
            }
            assert_eq!(total, n);
        }
    }
}

#[test]
fn coded_blocks_are_per_class_and_coarse_decoders_keep_coarse_blocks() {
    let rs = r#","coding":{"mode":"coded","rs_n":255,"rs_k":191}"#;
    let conds = vec![mix("mix248-rs", 1, "[2,4,8]", "[0.3,0.3,0.4]", rs)];
    let camp = campaign(1600, 1000, &conds);
    let r = FrameRenderer::new(&camp, &ModulationRegistry::default(), 1600, 1000, 60.0).unwrap();
    let CondKind::Data {
        coded: Some(plan),
        modulation,
        ..
    } = &r.plans[0].kind
    else {
        panic!("condition codée attendue");
    };
    // Une plage codée par classe, alignée sur les classes, chacune avec au moins un bloc.
    let classes = modulation.symbol_classes(&r.mod_context(0));
    assert_eq!(plan.segments.len(), 3);
    for (s, c) in plan.segments.iter().zip(&classes) {
        assert_eq!((s.start, s.end), (c.start, c.end));
        assert!(s.blocks >= 1, "{} : {} blocs", c.name, s.blocks);
    }
    let frames: Vec<Vec<u8>> = [0u32, 0, 1]
        .iter()
        .map(|&s| r.render_gray(0, s).unwrap())
        .collect();
    let full = analyze_with(&camp, &frames, 1600, 1000, AlignMode::Pilots, Vec::new());
    let cd = full.conditions[0].coded.as_ref().unwrap();
    assert_eq!(cd.blocks_per_state, plan.blocks);
    assert_eq!(cd.unique_verified, 2 * plan.blocks as u64);
    assert_eq!(cd.verified, 3 * plan.blocks as u64);
    assert_eq!(cd.false_positive, 0);
    // Récepteur « classes grossières » : exactement les blocs des classes gardées.
    for k in 0..2usize {
        let dec = vec![("mix248-rs".to_string(), format!("binary_mix_s{k}"))];
        let rep = analyze_with(&camp, &frames, 1600, 1000, AlignMode::Pilots, dec);
        let c = &rep.conditions[0];
        let kept: usize = plan.segments[..=k].iter().map(|s| s.blocks).sum();
        let cd = c.coded.as_ref().unwrap();
        assert_eq!(cd.unique_verified, 2 * kept as u64, "binary_mix_s{k}");
        assert_eq!(cd.false_positive, 0);
        for (i, s) in c.stages.iter().enumerate() {
            if i <= k {
                assert_eq!(s.symbols_observed, 3 * s.symbols_per_state, "3 images");
                assert_eq!(s.symbol_errors, 0);
            } else {
                assert_eq!(s.symbols_observed, 0, "classe {} non décodée", s.name);
            }
        }
    }
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("vqlab-mix-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// Même émission, récepteurs idéaux de résolutions différentes (intégration surfacique, sans
/// bruit) : la classe de 8 px du témoin reste exacte à ÷2 et ÷4 alors que sa classe de 1 px est
/// perdue : le même mécanisme que les étages grossiers de Haar, sans ondelette. Ce test vérifie
/// le MÉCANISME, pas une performance.
#[test]
fn multiresolution_replay_keeps_coarse_classes() {
    let (w, h) = (1600u32, 1000u32);
    let conds = vec![mix(
        "mix1248",
        1,
        "[1,2,4,8]",
        "[0.2308,0.2308,0.2308,0.3076]",
        "",
    )];
    let camp = campaign(w, h, &conds);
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
    for s in 0..2u32 {
        let rec = FrameRecord {
            sensor_timestamp_ns: Some(i64::from(s) * 33_333_333),
            ..Default::default()
        };
        wr.push(rec, &r.render_gray(0, 0).unwrap(), None).unwrap();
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
    let stage = |p: usize, name: &str| {
        pts[p].report.conditions[0]
            .stages
            .iter()
            .find(|s| s.name == name)
            .unwrap()
            .clone()
    };
    for pt in &pts {
        for s in &pt.report.conditions[0].stages {
            println!(
                "÷{} témoin {} : SER {:.4} gain {:.3} I {:.3}",
                pt.spec.factor, s.name, s.ser, s.gain, s.mi_bits
            );
        }
    }
    assert_eq!(pts[0].report.conditions[0].symbol_errors, 0);
    for p in [1, 2] {
        assert!(pts[p].report.frames_identified >= 1, "÷{}", specs[p].factor);
        assert_eq!(stage(p, "8px").symbol_errors, 0, "÷{}", specs[p].factor);
        assert!(
            stage(p, "1px").ser > 0.2,
            "÷{} 1px {}",
            specs[p].factor,
            stage(p, "1px").ser
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Reste non codé par classe (MODULATIONS.md §6.1, « Placement des blocs ») : publié pour chaque
/// témoin codé et chaque écran des campagnes de la séance 1, à côté de P1 (`p1d2-c2-rs`, plage
/// unique : blocs entiers dans B). Calcul exact sur le plan de rendu, sans canal ni mesure.
#[test]
fn seance1_uncoded_remainder_per_class() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/seance1");
    let mut rows = Vec::new();
    for screen in ["A", "B"] {
        let path = root.join(format!("modulations_ecran{screen}.json"));
        let camp = Campaign::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let d = camp.display.clone().expect("écran de la campagne");
        let (w, h, f) = (d.width, d.height, d.refresh_hz);
        let r = FrameRenderer::new(&camp, &ModulationRegistry::default(), w, h, f).unwrap();
        for (i, c) in camp.conditions.iter().enumerate() {
            let CondKind::Data {
                coded: Some(plan),
                modulation,
                ..
            } = &r.plans[i].kind
            else {
                continue;
            };
            if !(c.modulation == "binary_mix" || c.label == "p1d2-c2-rs") {
                continue;
            }
            let classes = modulation.symbol_classes(&r.mod_context(i as u16));
            let bpb = plan.codec.n() * 8; // bits par bloc (1 bit par symbole)
            for cl in &classes {
                let bits = cl.end - cl.start;
                // Blocs entièrement dans la classe (plage par classe, ou plage unique de P1).
                let whole: usize = plan
                    .segments
                    .iter()
                    .map(|s| {
                        (0..s.blocks)
                            .filter(|&b| {
                                let (a, z) = (s.start + b * bpb, s.start + (b + 1) * bpb);
                                a >= cl.start && z <= cl.end
                            })
                            .count()
                    })
                    .sum();
                let rest = bits - whole * bpb;
                println!(
                    "écran {screen} {:<18} classe {:>4} : {:>7} bits, {:>4} blocs entiers, reste {:>5} bits ({:.1} %)",
                    c.label,
                    cl.name,
                    bits,
                    whole,
                    rest,
                    100.0 * rest as f64 / bits as f64
                );
                rows.push((screen, c.label.clone(), cl.name.clone(), bits, whole, rest));
            }
        }
    }
    let get = |s: &str, l: &str, n: &str| {
        rows.iter()
            .find(|r| r.0 == s && r.1 == l && r.2 == n)
            .map(|r| (r.3, r.4, r.5))
            .unwrap()
    };
    // Relecture : classe de 8 px de `mix1248-prop-rs` sur B, 7 161 bits, 3 blocs, ≈ 14,5 %
    // perdus ; couche B de `p1d2-c2-rs` sur B, 11 blocs entiers.
    assert_eq!(get("B", "mix1248-prop-rs", "8px"), (7161, 3, 1041));
    assert_eq!(get("A", "mix248-prop-rs", "8px").2, 1038);
    // Le témoin à l'excursion de B a exactement la carte de `mix248-prop-rs`.
    for s in ["A", "B"] {
        for n in ["8px", "4px", "2px"] {
            assert_eq!(get(s, "mix248-prop-rs", n), get(s, "mix248-prop-b-rs", n));
        }
    }
}
