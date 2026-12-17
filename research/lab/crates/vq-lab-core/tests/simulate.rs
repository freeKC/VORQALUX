//! Chaîne complète en SIMULATION : campagne → canal `vq-sim` → jeu de captures au format du
//! contrat → rejeu. Les seuils vérifiés ici portent sur le labo (identification, absence de faux
//! positifs, rejeu), pas sur une performance physique.

use std::path::PathBuf;
use std::sync::Arc;

use vq_lab_core::analyze::{analyze_capture, AlignMode, AnalyzeOptions, TxCondStats, TxLogStats};
use vq_lab_core::campaign::{Campaign, Condition};
use vq_lab_core::capture::CaptureSet;
use vq_lab_core::equalize::Equalizer;
use vq_lab_core::modulation::{
    CellObs, CellPlane, DataModulation, Decision, ModContext, ModulationRegistry, Pam, SymbolLayout,
};
use vq_lab_core::simulate::{channel_preset, simulate, SimOptions};
use vq_lab_core::LabResult;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("vqlab-sim-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn campaign() -> Campaign {
    Campaign::from_json(
        r#"{"format":"vqlab-campaign-1","name":"sim","seed":77,
            "display":{"width":960,"height":600,"refresh_hz":60.0},
            "conditions":[
              {"label":"bin-c4","modulation":"binary","cell_px":4,"hold":4,"duration_s":0.5},
              {"label":"pam4-c4-rs","modulation":"pam","levels":4,"cell_px":4,"hold":4,"duration_s":0.5,
               "coding":{"mode":"coded","rs_n":255,"rs_k":191}}
            ]}"#,
    )
    .unwrap()
}

fn run(channel: &str, frames: usize, name: &str) -> (PathBuf, Campaign) {
    let c = campaign();
    let mut p = channel_preset(channel).unwrap();
    p.sensor.width = 1280;
    p.sensor.height = 720;
    p.clock.fps = 30.0;
    let out = tmp(name);
    let opts = SimOptions {
        screen: (960, 600),
        refresh_hz: 60.0,
        channel: p,
        frames,
        start_refresh: 0,
    };
    simulate(&c, &ModulationRegistry::default(), &opts, &out, |_, _| {}).unwrap();
    (out, c)
}

#[test]
fn ideal_channel_is_error_free_and_fully_identified() {
    let (dir, c) = run("ideal", 30, "ideal");
    let mut set = CaptureSet::open(&dir).unwrap();
    assert_eq!(set.meta.frame_count, 30);
    let rep = analyze_capture(
        &mut set,
        &c,
        &ModulationRegistry::default(),
        AnalyzeOptions::default(),
        |_, _| {},
    )
    .unwrap();
    assert_eq!(rep.frames_identified, 30);
    for cond in &rep.conditions {
        assert!(cond.symbols_observed > 0, "{}", cond.label);
        assert_eq!(cond.symbol_errors, 0, "{}", cond.label);
    }
    let coded = rep.conditions[1].coded.as_ref().unwrap();
    assert!(coded.unique_verified > 0);
    assert_eq!(coded.false_positive, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Démodulateur de démonstration pour le rejeu : PAM dont la décision est volontairement
/// faussée (symbole complémenté) ; il prouve que `--decoder` remplace bien le démodulateur
/// sans toucher au rendu ni au front-end.
struct Inverted(Pam);

impl DataModulation for Inverted {
    fn name(&self) -> &str {
        "pam-inverse"
    }
    fn check(&self, cond: &Condition) -> LabResult<()> {
        self.0.check(cond)
    }
    fn symbol_layout(&self, ctx: &ModContext<'_>) -> SymbolLayout {
        self.0.symbol_layout(ctx)
    }
    fn render(&self, ctx: &ModContext<'_>, symbols: &[u16], out: &mut CellPlane) {
        self.0.render(ctx, symbols, out)
    }
    fn symbol_cells(&self, ctx: &ModContext<'_>) -> Vec<u32> {
        self.0.symbol_cells(ctx)
    }
    fn soft_range(&self, ctx: &ModContext<'_>) -> (f32, f32) {
        self.0.soft_range(ctx)
    }
    fn demodulate(
        &self,
        ctx: &ModContext<'_>,
        obs: &CellObs<'_>,
        eq: &Equalizer,
        out: &mut Vec<Decision>,
    ) {
        self.0.demodulate(ctx, obs, eq, out);
        let mask = (1u16 << self.0.symbol_layout(ctx).bits) - 1;
        for d in out.iter_mut() {
            d.symbol ^= mask;
        }
    }
}

#[test]
fn typical_channel_replay_with_several_decoders_and_parameters() {
    let (dir, c) = run("typical", 45, "typical");
    let mut reg = ModulationRegistry::default();
    reg.register(Arc::new(Inverted(Pam::binary())));
    let mut results = Vec::new();
    for (align, decoder) in [
        (AlignMode::Pilots, None),
        (AlignMode::Truth, None),
        (AlignMode::None, None),
        (AlignMode::Pilots, Some("pam-inverse")),
    ] {
        let mut set = CaptureSet::open(&dir).unwrap();
        let opts = AnalyzeOptions {
            align,
            decoders: decoder
                .map(|d| vec![("bin-c4".to_string(), d.to_string())])
                .unwrap_or_default(),
            ..Default::default()
        };
        let rep = analyze_capture(&mut set, &c, &reg, opts, |_, _| {}).unwrap();
        assert!(
            rep.frames_identified >= 40,
            "{align:?} : {} identifiées",
            rep.frames_identified
        );
        let coded = rep.conditions[1].coded.as_ref().unwrap();
        assert_eq!(coded.false_positive, 0);
        results.push((
            rep.conditions[0].symbols_observed,
            rep.conditions[0].ser,
            rep.conditions[0].decoder.clone(),
        ));
    }
    // Mêmes images, mêmes cellules observées, décodeurs différents : SER complémentaires.
    assert_eq!(results[0].0, results[3].0);
    assert!(
        (results[0].1 + results[3].1 - 1.0).abs() < 1e-9,
        "{results:?}"
    );
    assert_eq!(results[3].2, "pam-inverse");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Jeu simulé générique (écran 960 × 600) : `(cadence écran, pose, lecture, fps, images)`.
#[allow(clippy::too_many_arguments)]
fn run_with(
    c: &Campaign,
    channel: &str,
    refresh_hz: f64,
    exposure_s: f64,
    readout_s: f64,
    fps: f64,
    frames: usize,
    name: &str,
) -> PathBuf {
    let mut p = channel_preset(channel).unwrap();
    p.sensor.width = 1280;
    p.sensor.height = 720;
    p.sensor.exposure_s = exposure_s;
    p.sensor.readout_s = readout_s;
    p.clock.fps = fps;
    let out = tmp(name);
    let opts = SimOptions {
        screen: (960, 600),
        refresh_hz,
        channel: p,
        frames,
        start_refresh: 0,
    };
    simulate(c, &ModulationRegistry::default(), &opts, &out, |_, _| {}).unwrap();
    out
}

fn mixing_campaign() -> Campaign {
    Campaign::from_json(
        r#"{"format":"vqlab-campaign-1","name":"melange","seed":778,
            "conditions":[
              {"label":"pam4-h2","modulation":"pam","levels":4,"cell_px":4,"hold":2,"duration_s":0.5},
              {"label":"bin-h2-rs","modulation":"binary","cell_px":4,"hold":2,"duration_s":0.5,
               "coding":{"mode":"coded","rs_n":255,"rs_k":223}},
              {"label":"echelon-h2","modulation":"temporal_step","cell_px":16,"hold":2,"duration_s":0.5}
            ]}"#,
    )
    .unwrap()
}

/// Non-régression (relecture « pureté surestimée ») : canal idéal, tenue 2 à 120 Hz (16,7 ms par
/// état) et pose de 20 ms. Aucune rangée ne peut être pure (pureté vraie ≤ 0,833) : aucune ne
/// doit être déclarée propre, aucun symbole ne doit être démodulé (donc aucun compté en erreur).
/// Témoin : même canal, pose de 0,5 ms, tout est propre et juste.
#[test]
fn exposure_longer_than_a_state_yields_no_clean_row() {
    let c = mixing_campaign();
    let dir = run_with(&c, "ideal", 120.0, 0.020, 0.020, 30.0, 40, "melange20");
    let mut set = CaptureSet::open(&dir).unwrap();
    let opts = AnalyzeOptions {
        screen: Some((960, 600)),
        refresh_hz: Some(120.0),
        ..Default::default()
    };
    let rep = analyze_capture(
        &mut set,
        &c,
        &ModulationRegistry::default(),
        opts.clone(),
        |_, _| {},
    )
    .unwrap();
    assert!(
        rep.frames_locked >= 38,
        "{} verrouillées",
        rep.frames_locked
    );
    let worst = rep
        .frames
        .iter()
        .map(|f| f.clean_row_fraction)
        .fold(0.0, f64::max);
    assert_eq!(worst, 0.0, "rangées déclarées propres sous pose > état");
    for cond in &rep.conditions {
        assert_eq!(cond.symbols_observed, 0, "{}", cond.label);
        assert_eq!(cond.symbol_errors, 0, "{}", cond.label);
    }
    let _ = std::fs::remove_dir_all(&dir);

    let dir = run_with(&c, "ideal", 120.0, 0.0005, 0.020, 30.0, 40, "melange05");
    let mut set = CaptureSet::open(&dir).unwrap();
    let rep = analyze_capture(
        &mut set,
        &c,
        &ModulationRegistry::default(),
        opts,
        |_, _| {},
    )
    .unwrap();
    for cond in rep.conditions.iter().take(2) {
        assert!(cond.symbols_observed > 0, "{}", cond.label);
        assert_eq!(cond.symbol_errors, 0, "{}", cond.label);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

fn two_condition_campaign() -> Campaign {
    Campaign::from_json(
        r#"{"format":"vqlab-campaign-1","name":"tours","seed":31,
            "conditions":[
              {"label":"bin-c4","modulation":"binary","cell_px":4,"hold":4,"duration_s":0.4},
              {"label":"bin-c4-rs","modulation":"binary","cell_px":4,"hold":4,"duration_s":0.4,
               "coding":{"mode":"coded","rs_n":255,"rs_k":223}}
            ]}"#,
    )
    .unwrap()
}

/// Séance A, rafales R1/R2 (ADR 0012) : capteur 4080 × 3060 (4:3, champ actif complet du Galaxy
/// S24+) devant l'écran A 16:10 3200 × 2000 cadré en LARGEUR, binaire 2 px aux tenues 8 et 6 à
/// 120 Hz, canal typique (rotation 2°, lacet 6°) sans perte d'image, 12 images = un tour
/// (0,4 s) depuis le rafraîchissement 0. Rend le rapport et l'échelle médiane.
/// SIMULATION : rien d'optique.
fn run_4080(occupancy: f64, name: &str) -> (vq_lab_core::analyze::AnalysisReport, f64) {
    let c = Campaign::from_json(
        r#"{"format":"vqlab-campaign-1","name":"r2-4080","seed":4080,
            "display":{"width":3200,"height":2000,"refresh_hz":120.0},
            "conditions":[
              {"label":"bin-c2-h8","modulation":"binary","cell_px":2,"hold":8,"duration_s":0.2},
              {"label":"bin-c2-h6","modulation":"binary","cell_px":2,"hold":6,"duration_s":0.2}
            ]}"#,
    )
    .unwrap();
    let mut p = channel_preset("typical").unwrap();
    p.sensor.width = 4080;
    p.sensor.height = 3060;
    p.sensor.exposure_s = 0.008;
    p.sensor.readout_s = 0.00927;
    p.clock.fps = 30.0;
    p.clock.loss.loss_good = 0.0;
    p.clock.loss.loss_bad = 0.0;
    p.clock.duplicate_prob = 0.0;
    if let vq_sim::Geometry::ScreenView(v) = &mut p.geometry {
        v.occupancy = occupancy;
    } else {
        panic!("géométrie du canal typique : ScreenView attendue");
    }
    let dir = tmp(name);
    let opts = SimOptions {
        screen: (3200, 2000),
        refresh_hz: 120.0,
        channel: p,
        frames: 12,
        start_refresh: 0,
    };
    let reg = ModulationRegistry::default();
    simulate(&c, &reg, &opts, &dir, |_, _| {}).unwrap();
    let mut set = CaptureSet::open(&dir).unwrap();
    assert_eq!((set.meta.width, set.meta.height), (4080, 3060));
    let rep = analyze_capture(&mut set, &c, &reg, AnalyzeOptions::default(), |_, _| {}).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let mut scales: Vec<f64> = rep
        .frames
        .iter()
        .filter(|f| f.locked)
        .map(|f| f.scale)
        .collect();
    scales.sort_by(f64::total_cmp);
    let med = scales.get(scales.len() / 2).copied().unwrap_or(0.0);
    (rep, med)
}

/// Comptes EXACTS d'un tour : ⌈0,2 × 120 / 8⌉ = 3 et ⌈0,2 × 120 / 6⌉ = 4 états, tous vus, une
/// seule visite par condition, aucune durée suspecte.
fn assert_one_exact_tour(rep: &vq_lab_core::analyze::AnalysisReport) {
    for (cond, w) in rep.conditions.iter().zip([3u64, 4]) {
        assert_eq!(cond.states_displayed, w, "{} : états affichés", cond.label);
        assert_eq!(cond.states_seen, w, "{} : états vus", cond.label);
        assert_eq!(cond.tours, 1, "{} : tours", cond.label);
        assert!(cond.symbols_observed > 0, "{}", cond.label);
        assert!(
            !cond.duration_suspect,
            "{} : {:?}",
            cond.label, cond.duration_obs_s
        );
    }
}

/// 4080 × 3060 cadré à 93 % de la largeur : les 4 marqueurs sont dans le champ ; verrouillage,
/// identification, échelle (≈ 1,18 pixel capteur par pixel d'écran) et nombre d'états exact aux
/// deux tenues.
#[test]
fn sensor_4080x3060_frames_a_16_10_screen_by_its_width_at_holds_8_and_6() {
    let (rep, med) = run_4080(0.93, "4080x3060");
    assert_eq!(rep.frames_locked, 12);
    assert_eq!(rep.frames_identified, 12);
    assert!(rep.frames.iter().all(|f| f.markers == 0b1111));
    // Cadrage en largeur : 0,93 × 4080 / 3200 = 1,186 (rotation et perspective du canal en plus).
    assert!((1.12..1.25).contains(&med), "échelle médiane {med}");
    assert_one_exact_tour(&rep);
}

/// Non-régression (relecture « 4080 × 3060 à 95 % ») : à 95 % de la largeur, borne haute du
/// cadrage de l'ADR, le marqueur bas-droit sort du capteur 4:3 (rotation et lacet du canal) ; la
/// détection permissive peut alors prendre un motif de données pour lui et l'analyse acceptait
/// ce faux recalage (résidu de 65 à 185 px), dont les rangées lues au hasard ajoutaient des états,
/// des visites et des tours fictifs. Exigé : aucune image verrouillée au résidu incohérent, et les
/// mêmes comptes exacts qu'à 93 %.
#[test]
fn sensor_4080x3060_at_95_percent_width_keeps_exact_state_counts() {
    let (rep, med) = run_4080(0.95, "4080x3060-095");
    assert!(
        rep.frames.iter().any(|f| f.locked && f.markers != 0b1111),
        "le canal à 95 % devait faire sortir un marqueur du champ"
    );
    for f in rep.frames.iter().filter(|f| f.locked) {
        assert!(
            f.rms_px / f.scale <= vq_lab_core::frontend::MAX_FIT_RMS_SCREEN_PX,
            "image {} verrouillée au résidu {} px",
            f.index,
            f.rms_px
        );
    }
    assert!((1.15..1.28).contains(&med), "échelle médiane {med}");
    assert_one_exact_tour(&rep);

    // Cas de la relecture, reproduit tel quel : vraie campagne de R2, canal typique de graine 7
    // à 95 %, 6 images depuis le rafraîchissement 200 (bin-c2-h8, états 10 à 13). Sans le
    // contrôle du résidu, 3 de ces 6 images verrouillaient sur un faux marqueur (résidu 65 et
    // 177 px, échelle 0,91 et 0,94 au lieu de 1,206).
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../campaigns/seance1/profil_rapide_ecranA_4080.json");
    let c = Campaign::from_json(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut p = channel_preset("typical").unwrap();
    p.seed = 7;
    p.sensor.width = 4080;
    p.sensor.height = 3060;
    p.sensor.exposure_s = 0.008;
    p.sensor.readout_s = 0.00927;
    p.clock.fps = 30.0;
    p.clock.loss.loss_good = 0.0;
    p.clock.loss.loss_bad = 0.0;
    p.clock.duplicate_prob = 0.0;
    if let vq_sim::Geometry::ScreenView(v) = &mut p.geometry {
        v.occupancy = 0.95;
    }
    let dir = tmp("4080x3060-095-r2");
    let opts = SimOptions {
        screen: (3200, 2000),
        refresh_hz: 120.0,
        channel: p,
        frames: 6,
        start_refresh: 200,
    };
    let reg = ModulationRegistry::default();
    simulate(&c, &reg, &opts, &dir, |_, _| {}).unwrap();
    let mut set = CaptureSet::open(&dir).unwrap();
    let ao = AnalyzeOptions {
        screen: Some((3200, 2000)),
        refresh_hz: Some(120.0),
        ..Default::default()
    };
    let rep = analyze_capture(&mut set, &c, &reg, ao, |_, _| {}).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let dropped = rep
        .frames
        .iter()
        .filter(|f| {
            f.note
                .starts_with(vq_lab_core::analyze::NOTE_MARKER_DROPPED)
        })
        .count();
    assert!(
        dropped > 0,
        "le faux marqueur de la relecture n'est plus reproduit"
    );
    assert_eq!(
        rep.frames_locked, 6,
        "images recalées sur les 3 vrais marqueurs"
    );
    for f in &rep.frames {
        assert!(
            f.rms_px / f.scale <= 2.0,
            "image {} : résidu {}",
            f.index,
            f.rms_px
        );
        assert!(
            (1.18..1.23).contains(&f.scale),
            "image {} : échelle {}",
            f.index,
            f.scale
        );
    }
    let aplats = &rep.conditions[0];
    let bin = &rep.conditions[1];
    assert_eq!(aplats.observations, 0, "aplats-9 n'est pas filmé");
    assert_eq!(bin.tours, 1);
    assert_eq!(bin.states_seen, bin.states_displayed);
    assert!(
        (3..=4).contains(&bin.states_displayed),
        "{} états affichés",
        bin.states_displayed
    );
    assert!(rep.warnings.iter().any(|w| w.contains("faux marqueur")));
}

/// Non-régression (relecture « débits divisés par le nombre de tours ») : sur canal idéal, les
/// débits soutenus et la fraction d'états propres ne dépendent pas du nombre de tours filmés.
/// Un tour = 0,8 s = 24 images à 30 i/s ; on compare 1 tour et 3 tours du même jeu.
#[test]
fn one_tour_equals_three_tours_on_ideal_channel() {
    let c = two_condition_campaign();
    let dir = run_with(&c, "ideal", 60.0, 0.0, 0.0, 30.0, 72, "tours");
    let reg = ModulationRegistry::default();
    let analyze_n = |n: usize| {
        let mut set = CaptureSet::open(&dir).unwrap();
        let opts = AnalyzeOptions {
            screen: Some((960, 600)),
            refresh_hz: Some(60.0),
            max_frames: Some(n),
            ..Default::default()
        };
        analyze_capture(&mut set, &c, &reg, opts, |_, _| {}).unwrap()
    };
    let one = analyze_n(24);
    let three = analyze_n(72);
    for (a, b) in one.conditions.iter().zip(&three.conditions) {
        assert_eq!(a.symbol_errors + b.symbol_errors, 0, "{}", a.label);
        assert!(b.tours >= 3, "{} : {} tours", b.label, b.tours);
        assert!(
            b.states_displayed <= 3 * u64::from(b.states_in_schedule),
            "{} : {} états affichés",
            b.label,
            b.states_displayed
        );
        let close = |x: f64, y: f64, what: &str| {
            assert!(
                (x - y).abs() <= 0.05 * x.max(y),
                "{} {what} : 1 tour {x}, 3 tours {y}",
                a.label
            );
        };
        close(
            a.throughput.brut_recu_correct_bit_s,
            b.throughput.brut_recu_correct_bit_s,
            "brut_recu_correct",
        );
        close(
            a.throughput.information_bit_s,
            b.throughput.information_bit_s,
            "information",
        );
        close(
            a.fraction_states_clean,
            b.fraction_states_clean,
            "états propres",
        );
        assert!(b.fraction_states_clean > 0.9, "{}", b.fraction_states_clean);
        if let (Some(u1), Some(u3)) = (
            a.throughput.utile_final_octet_s,
            b.throughput.utile_final_octet_s,
        ) {
            close(u1, u3, "utile_final");
            // Hiérarchie : brut_affiche ≥ brut_recu_correct ≥ corrige ≥ utile_final.
            let t = &b.throughput;
            let corr = t.corrige_octet_s.unwrap();
            assert!(t.brut_affiche_bit_s >= t.brut_recu_correct_bit_s - 1e-6);
            assert!(t.brut_recu_correct_bit_s / 8.0 >= corr, "{corr}");
            assert!(corr >= u3 - 1e-9);
            assert!(t.corrige_avec_doublons_octet_s.unwrap() >= corr);
        }
        // Base de temps observée cohérente avec la nominale (pas de prolongation simulée).
        assert!(!b.duration_suspect, "{} : {:?}", b.label, b.duration_obs_s);
    }
    // Journal de l'émetteur : la condition 0 a été prolongée de 50 % → durée × 1,5.
    let mut tx = TxLogStats::default();
    tx.per_cond.insert(
        0,
        TxCondStats {
            states: 2,
            prolonged: 1,
            hold_refreshes: 8,
            refreshes_est: 12,
        },
    );
    let mut set = CaptureSet::open(&dir).unwrap();
    let opts = AnalyzeOptions {
        screen: Some((960, 600)),
        refresh_hz: Some(60.0),
        tx_log: Some(tx),
        ..Default::default()
    };
    let corr = analyze_capture(&mut set, &c, &reg, opts, |_, _| {}).unwrap();
    let (a, b) = (&three.conditions[0], &corr.conditions[0]);
    assert!((b.duration_s - 1.5 * a.duration_s).abs() < 1e-9);
    assert!(
        (b.throughput.brut_recu_correct_bit_s * 1.5 - a.throughput.brut_recu_correct_bit_s).abs()
            < 1e-6
    );
    assert!(
        corr.warnings.iter().any(|w| w.contains("prolongé")),
        "{:?}",
        corr.warnings
    );
    assert_eq!(
        corr.conditions[1].duration_s,
        three.conditions[1].duration_s
    );
    let _ = std::fs::remove_dir_all(&dir);
}
