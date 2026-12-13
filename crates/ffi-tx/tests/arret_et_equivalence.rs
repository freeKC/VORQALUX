//! Arrêt immédiat et équivalence avec l'émetteur de bureau (TEST, sans écran).
//!
//! 1. Arrêt : après `stop`, plus aucun état n'est écrit dans un tampon de l'hôte ni montré, y
//!    compris pendant une attente d'amorçage ; `finish` attend la fin du pré-calcul et rend un
//!    bilan qui le dit ; la poignée JNI détruite libère le moteur.
//! 2. Équivalence : pour les mêmes réglages (programme par défaut du téléphone, écran
//!    1920 × 1080, M = 8, 120 Hz, tenue 6, compteur initial fixé), les états écrits par le cœur Android ont les
//!    mêmes empreintes SHA-256, dans le même ordre, que ceux du chemin HORS ÉCRAN de l'émetteur
//!    de bureau (`vorqalux_tx::runtime::fast_offscreen::run`, `states.jsonl`) ; les lignes
//!    `state` des deux journaux ont la même identité et les mêmes comptes de présentation, et
//!    l'objet `emission` de leur ligne `start` est identique.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use vorqalux_tx::runtime::fast_offscreen;
use vorqalux_tx::runtime::fast_settings::{OffscreenSettings, Store};
use vorqalux_tx::runtime::txlog::TxLogTarget;
use vorqalux_tx::runtime::TxPlatform;
use vq_ffi_tx::fit_zone;
use vq_ffi_tx::settings::EmitSettings;
use vq_ffi_tx::{registry, PixelFormat, Stage, TxEngine, Vsync};

const W: u32 = 1920;
const H: u32 = 1080;
const STATES: u64 = 12;

fn tempdir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("vq-ffi-tx-arret-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .expect("dossier temporaire")
}

fn source(dir: &Path) -> std::path::PathBuf {
    let mut s = 0x1234_5678_9abc_def0u64;
    let data: Vec<u8> = (0..400_000)
        .map(|_| {
            s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (s >> 33) as u8
        })
        .collect();
    let p = dir.join("source.bin");
    std::fs::write(&p, data).unwrap();
    p
}

const SCREEN: &str = r#"{"width":1920,"height":1080,"refresh_hz":120.0}"#;

#[test]
fn stop_is_immediate_and_nothing_is_rendered_after_it() {
    let dir = tempdir();
    let src = source(dir.path());
    let e = TxEngine::new(TxPlatform::PORTABLE);
    e.prepare_file(&src).unwrap();
    e.start(r#"{"module":8,"render_threads":2}"#, SCREEN, None)
        .unwrap();
    let mut buf = vec![0u8; (W * H) as usize];
    let wait = Some(Duration::from_secs(60));
    assert!(matches!(
        e.stage(&mut buf, PixelFormat::Luma8, wait).unwrap(),
        Stage::Staged(_)
    ));
    // Réservé mais pas validé par l'hôte : rien à montrer, second retrait refusé.
    assert_eq!(e.on_vsync(5).unwrap(), Vsync::NotStarted);
    assert_eq!(
        e.stage(&mut buf, PixelFormat::Luma8, None).unwrap(),
        Stage::Busy
    );
    assert!(e.commit().unwrap());
    assert!(!e.commit().unwrap(), "rien de plus à valider");
    assert_eq!(e.on_vsync(10).unwrap(), Vsync::Show);
    assert!(matches!(
        e.stage(&mut buf, PixelFormat::Luma8, wait).unwrap(),
        Stage::Staged(_)
    ));
    assert_eq!(e.on_vsync(20).unwrap(), Vsync::Keep);

    // Arrêt (sans verrou) : plus rien n'est écrit ni montré, même l'état déjà en attente.
    e.stop();
    buf.fill(0xA5);
    for _ in 0..3 {
        assert_eq!(
            e.stage(&mut buf, PixelFormat::Luma8, wait).unwrap(),
            Stage::Stopped
        );
        assert_eq!(e.on_vsync(30).unwrap(), Vsync::Stopped);
    }
    assert!(
        buf.iter().all(|&b| b == 0xA5),
        "tampon touché après l'arrêt"
    );
    // L'état écrit avant l'arrêt ne devient jamais montrable.
    assert!(!e.commit().unwrap());
    assert_eq!(e.on_vsync(40).unwrap(), Vsync::Stopped);
    let t = Instant::now();
    let r = e.finish("appui sur l'écran").unwrap();
    assert!(t.elapsed() < Duration::from_secs(30));
    assert_eq!(r.stopped_by, "appui sur l'écran");
    assert_eq!((r.states_staged, r.states_shown), (2, 1));
    assert_eq!(r.presents.presents, 2);
    assert!(r.end_reason.is_none());
    // Idempotent ; toujours rien après la fin.
    assert_eq!(e.finish("autre").unwrap().stopped_by, "appui sur l'écran");
    assert_eq!(
        e.stage(&mut buf, PixelFormat::Luma8, None).unwrap(),
        Stage::Stopped
    );
    assert!(buf.iter().all(|&b| b == 0xA5));
}

/// Arrêt depuis un autre fil pendant l'attente d'amorçage : l'attente s'interrompt (relue toutes
/// les 20 ms) et rien n'est écrit après l'arrêt.
#[test]
fn stop_from_another_thread_interrupts_the_wait() {
    let dir = tempdir();
    let src = source(dir.path());
    let e = Arc::new(TxEngine::new(TxPlatform::PORTABLE));
    e.prepare_file(&src).unwrap();
    // Écran plus grand : le premier état prend plus de temps à rendre.
    e.start(
        r#"{"module":20,"render_threads":1}"#,
        r#"{"width":3200,"height":2000,"refresh_hz":60.0}"#,
        None,
    )
    .unwrap();
    let e2 = e.clone();
    let stopper = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(5));
        e2.stop();
    });
    let mut buf = vec![0u8; 3200 * 2000];
    let first = e
        .stage(&mut buf, PixelFormat::Luma8, Some(Duration::from_secs(60)))
        .unwrap();
    stopper.join().unwrap();
    // Selon l'instant de l'arrêt, le premier état a pu être écrit AVANT lui ; après, plus rien.
    assert!(
        matches!(first, Stage::Staged(_) | Stage::Stopped),
        "{first:?}"
    );
    buf.fill(0x5A);
    assert_eq!(
        e.stage(&mut buf, PixelFormat::Luma8, Some(Duration::from_secs(5)))
            .unwrap(),
        Stage::Stopped
    );
    assert_eq!(e.on_vsync(1).unwrap(), Vsync::Stopped);
    assert!(!e.commit().unwrap(), "rien n'est validé après l'arrêt");
    assert!(buf.iter().all(|&b| b == 0x5A));
    let r = e.finish("arrière-plan").unwrap();
    assert_eq!(r.states_shown, 0);
    assert_eq!(r.presents.presents, 0);
}

/// Poignée JNI (table des poignées, sans JNI) : destruction pendant l'émission = arrêt et
/// libération ; la poignée n'est plus résolue.
#[test]
fn destroying_the_handle_stops_and_releases() {
    let dir = tempdir();
    let src = source(dir.path());
    let h = registry::insert(TxEngine::new(TxPlatform::PORTABLE));
    let e = registry::get(h).unwrap();
    e.prepare_file(&src).unwrap();
    e.start(r#"{"module":8,"render_threads":2}"#, SCREEN, None)
        .unwrap();
    let mut buf = vec![0u8; (W * H) as usize];
    assert!(matches!(
        e.stage(&mut buf, PixelFormat::Luma8, Some(Duration::from_secs(60)))
            .unwrap(),
        Stage::Staged(_)
    ));
    assert!(registry::destroy(h));
    assert!(e.control().stopped());
    assert_eq!(e.on_vsync(1).unwrap(), Vsync::Stopped);
    assert!(registry::get(h).is_err());
    assert_eq!(e.finish("x").unwrap().stopped_by, "fermeture de la poignée");
}

fn jsonl(p: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(p)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

/// Clés comparées des lignes `state` (identité et comptes, sans les instants ni les durées).
const STATE_KEYS: [&str; 18] = [
    "seq",
    "counter",
    "tour",
    "window",
    "type_index",
    "cell",
    "code",
    "hold",
    "presents",
    "underflow_presents",
    "prolonged",
    "truncated",
    "first_present",
    "last_present",
    "manifest_blocks",
    "data_blocks",
    "padding_blocks",
    "data_symbols",
];

#[test]
fn states_equal_the_desktop_offscreen_path() {
    let dir = tempdir();
    let src = source(dir.path());
    let emit = EmitSettings {
        module: Some(8),
        initial_counter: Some(0x00C0_FFEE),
        render_threads: 2,
        max_states: Some(STATES),
        ..EmitSettings::default()
    };

    // Chemin hors écran de l'émetteur de bureau, mêmes réglages résolus pour la même zone (règle
    // partagée : la zone entière, réglages demandés gardés).
    let zone = fit_zone(&emit, &serde_json::from_str(SCREEN).unwrap()).unwrap();
    assert!(zone.fit.as_requested());
    assert_eq!(zone.fit.frame, (W as u16, H as u16));
    let mut fs = zone.fit.settings.clone();
    assert_eq!(fs.hold, 6);
    fs.offscreen = Some(OffscreenSettings {
        dir: dir.path().join("bureau"),
        width: W as u16,
        height: H as u16,
        hz: 120.0,
        store: Store::Hashes,
        max_raw_bytes: 0,
        paced: false,
        verify: false,
    });
    let desk_log = dir.path().join("bureau.jsonl");
    let target = TxLogTarget::new(desk_log.clone(), 64);
    let out = fast_offscreen::run(&src, &fs, Some(&target), TxPlatform::PORTABLE).unwrap();
    assert_eq!(out.states_indexed, STATES);
    let desk: Vec<String> = jsonl(&dir.path().join("bureau").join("states.jsonl"))
        .iter()
        .map(|l| l["sha256"].as_str().unwrap().to_string())
        .collect();

    // Cœur Android : mêmes appels que la liaison JNI.
    let e = TxEngine::new(TxPlatform::PORTABLE);
    e.prepare_file(&src).unwrap();
    let android_log = dir.path().join("android.jsonl");
    e.start(
        &serde_json::to_string(&emit).unwrap(),
        SCREEN,
        Some(android_log.clone()),
    )
    .unwrap();
    let mut buf = vec![0u8; (W * H) as usize];
    let mut shas = Vec::new();
    let mut t = 0u64;
    let mut staged = false;
    let mut ended = false;
    loop {
        if !staged && !ended {
            match e
                .stage(&mut buf, PixelFormat::Luma8, Some(Duration::from_secs(60)))
                .unwrap()
            {
                Stage::Staged(_) => {
                    shas.push(
                        Sha256::digest(&buf)
                            .iter()
                            .map(|b| format!("{b:02x}"))
                            .collect::<String>(),
                    );
                    assert!(e.commit().unwrap());
                    staged = true;
                }
                Stage::Ended => ended = true,
                s => panic!("{s:?}"),
            }
        }
        match e.on_vsync(t).unwrap() {
            Vsync::Show => staged = false,
            Vsync::Keep => {}
            Vsync::Finished => break,
            v => panic!("{v:?}"),
        }
        t += 8_333_333;
    }
    let report = e.finish("fin de la production").unwrap();
    assert_eq!(shas.len() as u64, STATES);
    assert_eq!(
        shas, desk,
        "empreintes des états : Android ≠ bureau hors écran"
    );
    assert_eq!(report.presents.presents, STATES * 6);
    assert_eq!(report.presents.states_complete, STATES);
    assert_eq!(
        serde_json::to_value(report.end_reason).unwrap(),
        serde_json::to_value(out.end_reason).unwrap()
    );

    let a = jsonl(&android_log);
    let d = jsonl(&desk_log);
    assert_eq!(
        a[0]["emission"], d[0]["emission"],
        "objet emission de la ligne start"
    );
    assert_eq!(
        (a[0]["hold"].clone(), a[0]["refresh_hz"].clone()),
        (d[0]["hold"].clone(), d[0]["refresh_hz"].clone())
    );
    let pick = |v: &[serde_json::Value]| -> Vec<Vec<serde_json::Value>> {
        v.iter()
            .filter(|l| l["type"] == "state")
            .map(|l| STATE_KEYS.iter().map(|k| l[*k].clone()).collect())
            .collect()
    };
    let (sa, sd) = (pick(&a), pick(&d));
    assert_eq!(sa.len() as u64, STATES);
    assert_eq!(sa, sd, "lignes state : Android ≠ bureau hors écran");
}
