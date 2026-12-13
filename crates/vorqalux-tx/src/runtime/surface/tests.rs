use super::*;
use crate::runtime::cadence::TxPlatform;
use crate::runtime::fast_offscreen::{open_session, source_for};
use crate::runtime::fast_settings::{DEFAULT_EPSILON, DEFAULT_RENDER_THREADS};

/// Programme des séances G-C et I (profil par défaut de l'écran Envoyer).
const SESSION_PROGRAM: &str = "c2:3x4,c2:2x3,c4:3x4,c8:0x5";

/// Réglages résolus comme par `fast_args::resolve` (application de bureau) : programme ou type
/// unique, module, tenue ; le reste aux défauts de l'ADR 0012.
fn settings(program: Option<&str>, code: u8, cell: u8, module: u8, hold: u32) -> FastSettings {
    let program = program.map(|t| Ff1Program::parse(t, Ff1CodeSet::Decided).unwrap());
    let (code, cell) = match &program {
        Some(p) => (p.entries()[0].kind.code, p.entries()[0].kind.cell_px),
        None => (code, cell),
    };
    FastSettings {
        code,
        codes: Ff1CodeSet::Decided,
        hold,
        epsilon: DEFAULT_EPSILON,
        rho: 0.0,
        window: None,
        module,
        cell,
        program,
        single_type_program: None,
        max_states: None,
        max_seconds: None,
        looped: true,
        initial_counter: None,
        render_threads: DEFAULT_RENDER_THREADS,
        offscreen: None,
    }
}

/// Profil par défaut de l'écran Envoyer (séances G à I).
fn session() -> FastSettings {
    settings(Some(SESSION_PROGRAM), 0, 0, 20, 6)
}

/// Défaut de l'ADR 0012 : type unique c2:1, M = 20, tenue 8.
fn adr_default() -> FastSettings {
    settings(None, 1, 2, 20, 8)
}

/// Surfaces de la table (de 3200 × 2000 au refus).
const TABLE: [(u32, u32); 23] = [
    (3200, 2000),
    (2560, 1600),
    (1920, 1200),
    (1920, 1080),
    (1680, 1050),
    (1600, 900),
    (1366, 768),
    (1280, 800),
    (1280, 720),
    (1024, 768),
    (960, 540),
    (800, 600),
    (800, 450),
    (640, 480),
    (640, 360),
    (608, 342),
    (560, 315),
    (518, 291),
    (517, 290),
    (512, 288),
    (480, 270),
    (6016, 3384),
    (7680, 4320),
];

#[test]
fn requested_settings_are_kept_when_they_fit() {
    for (s, w, h) in [
        (session(), 3200, 2000),
        (session(), 2560, 1600),
        (adr_default(), 3200, 2000),
        (adr_default(), 1680, 600),
    ] {
        let f = fit_surface(w, h, 120.0, &s).unwrap();
        assert!(f.as_requested(), "{w}×{h} : {:?}", f.fallbacks);
        assert_eq!(f.settings, s, "réglages changés sur {w}×{h}");
        assert_eq!(f.frame, (w as u16, h as u16));
        assert_eq!(f.origin, (0, 0));
        assert_eq!(f.level, FitLevel::Requested);
        assert!(f.warnings.is_empty());
        // Même trame que le runtime sur la même surface (aucune autre décision).
        assert_eq!(f.framing, framing_for(w, h, &s).unwrap());
    }
    // Séance I : 3200 × 2000 à 120 Hz, tenue 6 = 20 états/s.
    let f = fit_surface(3200, 2000, 120.0, &session()).unwrap();
    assert_eq!(f.states_per_s, 20.0);
    assert_eq!(f.period, 16);
    assert_eq!(f.types.len(), 4);
}

#[test]
fn screen_1280x720_is_no_longer_refused() {
    let s = session();
    // Le runtime seul la refuse (constat du lot précédent)…
    assert!(framing_for(1280, 720, &s).is_err());
    // … la règle émet la trame qui tient.
    let f = fit_surface(1280, 720, 60.0, &s).unwrap();
    assert_eq!(f.frame, (1280, 720));
    assert!(f.module < 20 && f.module >= MODULE_FLOOR);
    assert!(!f.warnings.is_empty());
    assert!(matches!(
        f.fallbacks[0],
        Fallback::ModuleReduced { from: 20, .. }
    ));
    assert_eq!(f.states_per_s, 10.0);
    assert!(f.raw_kio_s > 0.0);
    // La période ne change pas quand des types sont retirés.
    assert_eq!(f.period, 16);
    assert_eq!(f.types.iter().map(|t| t.count).sum::<u32>(), 16);
}

#[test]
fn centered_frame_and_origin() {
    // Surface plus grande que MAX_FRAME en cellules de 2 px : trame ramenée et centrée.
    let f = fit_surface(7680, 4320, 60.0, &adr_default()).unwrap();
    assert_eq!(f.frame, MAX_FRAME);
    assert_eq!(f.origin, ((7680 - 5120) / 2, (4320 - 2880) / 2));
    assert!(matches!(f.fallbacks[0], Fallback::FrameCapped { .. }));
    // 6K (6016 × 3384) tient encore entière à M = 20 (le format l'admet) : pas de repli.
    let f = fit_surface(6016, 3384, 60.0, &adr_default()).unwrap();
    assert!(f.as_requested());
}

#[test]
fn invalid_requests_are_refused_as_such() {
    let mut s = adr_default();
    s.module = 5;
    let e = fit_surface(3200, 2000, 60.0, &s).unwrap_err();
    assert!(e.contains("module"), "{e}");
    let mut s = adr_default();
    s.cell = 5;
    assert!(fit_surface(3200, 2000, 60.0, &s).is_err());
    for hz in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(fit_surface(3200, 2000, hz, &adr_default()).is_err());
    }
    assert!(fit_surface(0, 2000, 60.0, &adr_default()).is_err());
}

/// Plus petite surface 16:9 admise (largeur au pixel près, hauteur = ⌊9L/16⌋) : celle que cite
/// le refus.
#[test]
fn smallest_accepted_surface_is_stated() {
    let s = session();
    let first = (400..=1000u32)
        .map(|w| (w, w * 9 / 16))
        .find(|&(w, h)| fit_surface(w, h, 60.0, &s).is_ok())
        .unwrap();
    assert_eq!(first, MIN_SURFACE_EXAMPLE);
    let (w, h) = first;
    let e = fit_surface(w - 1, (w - 1) * 9 / 16, 60.0, &s).unwrap_err();
    assert!(e.contains("trop petite"), "{e}");
    // Même seuil pour le défaut de l'ADR (même type de repli c2:1 au plancher).
    assert!(fit_surface(w, h, 60.0, &adr_default()).is_ok());
}

/// Rang de préférence d'une trame : palier, types gardés, module, blocs par type.
fn not_worse(a: &SurfaceFit, b: &SurfaceFit) -> Result<(), String> {
    let ka: Vec<Ff1Type> = a.types.iter().map(|t| t.kind).collect();
    let kb: Vec<Ff1Type> = b.types.iter().map(|t| t.kind).collect();
    if b.level < a.level {
        return Err(format!("palier {:?} puis {:?}", a.level, b.level));
    }
    if b.level > a.level {
        return Ok(());
    }
    match a.level {
        FitLevel::Requested => {}
        FitLevel::Reduced => {
            if !ka.iter().all(|k| kb.contains(k)) {
                return Err(format!("types {ka:?} puis {kb:?}"));
            }
            if ka.len() < kb.len() {
                return Ok(());
            }
        }
        FitLevel::Fallback => {
            let ia = FALLBACK_TYPES.iter().position(|k| *k == ka[0]).unwrap();
            let ib = FALLBACK_TYPES.iter().position(|k| *k == kb[0]).unwrap();
            if ib > ia {
                return Err(format!("repli {ka:?} puis {kb:?}"));
            }
            if ib < ia {
                return Ok(());
            }
        }
    }
    if b.module < a.module {
        return Err(format!("module {} puis {}", a.module, b.module));
    }
    if b.module > a.module {
        return Ok(());
    }
    for (x, y) in a.types.iter().zip(&b.types) {
        if y.blocks < x.blocks {
            return Err(format!("{} : {} blocs puis {}", x.kind, x.blocks, y.blocks));
        }
    }
    Ok(())
}

fn check_step(s: &FastSettings, a: (u32, u32), b: (u32, u32), worst: &mut (f64, String)) {
    let fa = fit_surface(a.0, a.1, 60.0, s);
    let fb = fit_surface(b.0, b.1, 60.0, s);
    match (&fa, &fb) {
        (Ok(x), Ok(y)) => {
            if let Err(e) = not_worse(x, y) {
                panic!("{a:?} -> {b:?} : {e}");
            }
            let drop = 1.0 - y.raw_kio_s / x.raw_kio_s;
            if drop > worst.0 {
                *worst = (
                    drop,
                    format!("{a:?} {} -> {b:?} {}", x.summary(), y.summary()),
                );
            }
        }
        (Ok(_), Err(e)) => panic!("{a:?} admise, {b:?} refusée : {e}"),
        _ => {}
    }
}

/// Monotonie : une surface plus grande (largeur ou hauteur augmentée) n'est jamais moins bien
/// servie (palier, types, module, blocs par type) ; balayage au pas de 8 px de 480 × 270 à
/// 3200 × 2000, puis au pixel près sur trois lignes. Le pire recul du DÉBIT BRUT (voulu, voir
/// l'énoncé) est affiché.
#[test]
fn larger_surface_is_never_served_worse() {
    for s in [session(), adr_default()] {
        let mut worst = (0.0, String::new());
        for w in (480..=3200u32).step_by(8) {
            for h in (270..=2000u32).step_by(8) {
                if w + 8 <= 3200 {
                    check_step(&s, (w, h), (w + 8, h), &mut worst);
                }
                if h + 8 <= 2000 {
                    check_step(&s, (w, h), (w, h + 8), &mut worst);
                }
            }
        }
        for w in 500..2400u32 {
            check_step(&s, (w, 720), (w + 1, 720), &mut worst);
            check_step(&s, (w, 1080), (w + 1, 1080), &mut worst);
        }
        for h in 180..1400u32 {
            check_step(&s, (1280, h), (1280, h + 1), &mut worst);
        }
        eprintln!(
            "pire recul du débit brut ({}) : {:.2} % ; {}",
            s.program.as_ref().map_or("c2:1".into(), |p| p.to_string()),
            100.0 * worst.0,
            worst.1
        );
    }
}

/// Le module plus petit donne au moins autant de blocs à chaque type (hypothèse des paliers).
#[test]
fn smaller_module_never_loses_blocks() {
    for (w, h) in [(1280u16, 720u16), (3200, 2000), (960, 540), (2000, 700)] {
        for kind in session().program.unwrap().types() {
            let mut last = 0usize;
            for m in (MODULE_FLOOR..=20).rev() {
                let b = kind.format(w, h, m).capacity().map_or(0, |c| c.blocks);
                assert!(b >= last, "{kind} {w}×{h} M = {m} : {b} < {last}");
                last = b;
            }
        }
    }
}

/// Table de tailles (affichée avec `--nocapture`) et chaque sortie acceptée par le runtime :
/// `fast_offscreen::source_for` construit producteur et rendu sur la trame, et le premier état
/// rendu a exactement `L × H` pixels.
#[test]
fn table_of_sizes_and_runtime_acceptance() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("source.bin");
    std::fs::write(
        &file,
        (0..300_000u32)
            .map(|i| (i * 7 % 251) as u8)
            .collect::<Vec<_>>(),
    )
    .unwrap();
    for (name, s, hz) in [
        ("profil des séances (G-C, tenue 6)", session(), 60.0),
        ("défaut de l'ADR 0012 (c2:1, tenue 8)", adr_default(), 60.0),
    ] {
        eprintln!("== {name}, {hz} Hz");
        for (w, h) in TABLE {
            match fit_surface(w, h, hz, &s) {
                Ok(f) => {
                    eprintln!("{w} × {h} : {}", f.summary());
                    for t in &f.types {
                        eprintln!(
                            "    {} x{} : B = {}, S = {}, {:.3} états/s, brut {:.1} Kio/s",
                            t.kind, t.count, t.blocks, t.data_symbols, t.states_per_s, t.raw_kio_s
                        );
                    }
                    for x in &f.warnings {
                        eprintln!("    ! {x}");
                    }
                    let mut settings = f.settings.clone();
                    settings.render_threads = 1;
                    settings.initial_counter = Some(7);
                    let (mut src, framing, _) = source_for(
                        open_session(&file).unwrap(),
                        u32::from(f.frame.0),
                        u32::from(f.frame.1),
                        &settings,
                        TxPlatform::PORTABLE,
                    )
                    .unwrap_or_else(|e| panic!("{w}×{h} refusée par le runtime : {e}"));
                    assert_eq!(framing, f.framing);
                    let st = src.next_into(0, Vec::new()).unwrap().unwrap();
                    assert_eq!(
                        st.luma.len(),
                        usize::from(f.frame.0) * usize::from(f.frame.1)
                    );
                }
                Err(e) => eprintln!("{w} × {h} : REFUS : {e}"),
            }
        }
    }
    // Attendus de la table (profil des séances).
    let s = session();
    assert!(fit_surface(640, 360, 60.0, &s).is_ok());
    assert!(fit_surface(518, 291, 60.0, &s).is_ok());
    assert!(fit_surface(517, 290, 60.0, &s).is_err());
    assert!(fit_surface(512, 288, 60.0, &s).is_err());
    // 1920 × 1080 : types demandés au complet, module proportionnel (c8:0 n'y a aucun bloc à
    // M = 20).
    let f = fit_surface(1920, 1080, 60.0, &s).unwrap();
    assert_eq!((f.level, f.module), (FitLevel::Requested, 10));
}

/// La règle ne lit ni horloge, ni fil, ni fichier (elle devra compiler pour wasm32) : contrôle
/// du texte du module, hors commentaires.
#[test]
fn rule_uses_no_clock_thread_or_file() {
    let code: String = include_str!("../surface.rs")
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    for token in [
        "std::time",
        "Instant",
        "SystemTime",
        "std::thread",
        "spawn",
        "std::sync",
        "std::fs",
        "std::io",
        "File",
        "rayon",
        "random_counter",
        "std::env",
    ] {
        assert!(!code.contains(token), "la règle emploie {token}");
    }
}
