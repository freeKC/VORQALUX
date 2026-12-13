//! Zone d'émission sous l'habillage d'une application Android (TEST, sans écran ni optique).
//!
//! L'hôte donne la ZONE dont il dispose (pixels physiques, barre d'application, barres du système,
//! encoche, coins et marges déjà déduits) ; la trame émise est décidée par la règle PARTAGÉE de la
//! façade (`vorqalux_tx::runtime::surface::fit_surface`), la même que pour la fenêtre de
//! l'application Windows. Vérifié ici pour des zones typiques d'un téléphone :
//!
//! 1. la prévisualisation et le démarrage rendent exactement la trame de la règle (dimensions,
//!    origine, module, programme, replis), et une zone trop petite est refusée avec un motif ;
//! 2. aller-retour complet : chaque état montré est relu par le récepteur FF1 hors ligne
//!    (`Ff1Receiver`, caméra identité, une image par état), puis ingéré dans le récepteur
//!    persistant ; le fichier reconstruit a le SHA-256 de la source (paysage ET portrait) ;
//! 3. les états écrits pour une zone où la règle réduit le module (2340 × 900), puis le module ET
//!    le programme (1280 × 720), ont les mêmes empreintes, dans le même ordre, que ceux du chemin
//!    HORS ÉCRAN de l'émetteur de bureau pour la même trame et les mêmes réglages (programme de
//!    référence G-C, qui provoque ces replis : son type c8:0 n'a aucun bloc à M = 20 dans ces
//!    zones) ;
//! 4. l'arrêt reste immédiat dans une trame ajustée ;
//! 5. le programme émis par défaut par le téléphone garde tous ses types, au module 20, dans la
//!    zone sous l'habillage de l'appareil d'essai (blocs et symboles par état figés).
//!
//! SIMULATION : valide la chaîne logicielle, pas le canal optique ni l'écran d'un téléphone.

use std::path::Path;
use std::time::Duration;

use sha2::{Digest, Sha256};
use vorqalux_rx::ff1::{
    ff1_limits, Ff1CodeSet, Ff1Ingest, Ff1Receiver, Ff1ReceiverConfig, FrameInput,
};
use vorqalux_rx::{Receiver, RxState};
use vorqalux_tx::runtime::fast_offscreen;
use vorqalux_tx::runtime::fast_settings::{OffscreenSettings, Store};
use vorqalux_tx::runtime::surface::fit_surface;
use vorqalux_tx::runtime::TxPlatform;
use vq_ffi_tx::settings::{resolve, EmitSettings, DEFAULT_PROGRAM, REFERENCE_PROGRAM};
use vq_ffi_tx::{fit_zone, preview, PixelFormat, ScreenSpec, Stage, TxEngine, Vsync};

const HZ: f64 = 120.0;

fn tempdir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("vq-ffi-tx-zone-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .expect("dossier temporaire")
}

fn zone(w: u32, h: u32) -> String {
    format!(r#"{{"width":{w},"height":{h},"refresh_hz":{HZ},"mode_hz":120.0,"label":"zone"}}"#)
}

fn spec(w: u32, h: u32) -> ScreenSpec {
    serde_json::from_str(&zone(w, h)).unwrap()
}

fn data(seed: u64, size: usize) -> Vec<u8> {
    let mut s = seed;
    (0..size)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 24) as u8
        })
        .collect()
}

/// Pièce JSON réelle pour les tests JVM de l'application, écrite à la demande seulement
/// (variable `VQ_FFI_TX_FIXTURES` : dossier de sortie).
fn fixture<T: serde::Serialize>(name: &str, value: &T) {
    if let Some(dir) = std::env::var_os("VQ_FFI_TX_FIXTURES") {
        let text = serde_json::to_string_pretty(value).unwrap();
        std::fs::write(Path::new(&dir).join(name), text + "\n").unwrap();
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Réglages JSON de l'application avec le programme de référence G-C (le reste aux défauts) :
/// pour les essais qui ont besoin des replis qu'il provoque dans une zone étroite.
fn reference_json(rest: &str) -> String {
    let sep = if rest.is_empty() { "" } else { "," };
    format!(r#"{{"program":"{REFERENCE_PROGRAM}"{sep}{rest}}}"#)
}

/// Zones de téléphone : (largeur, hauteur, description). Les trois premières sont celles du
/// lot ; les suivantes sont les zones CALCULÉES pour l'écran du S24+ (3120 × 1440 en WQHD+,
/// 2340 × 1080 en FHD+) par `TxZone.layout` de l'application sous des HYPOTHÈSES de marges
/// (densité 3,75 en WQHD+ et 2,8125 en FHD+, poinçon de 110 px, coins de 100 px, barre de
/// navigation par gestes de 24 dp ou à trois boutons de 48 dp, rail de 72 dp, barre du haut de
/// 56 dp en portrait, marge de 8 px ; test JVM `TxZoneTest`), données pour la table de CALCUL.
const ZONES: [(u32, u32, &str); 12] = [
    (
        2528,
        1344,
        "S24+ paysage sous l'habillage, zone de l'appareil d'essai",
    ),
    (
        2938,
        1344,
        "S24+ plein écran sans habillage, trame de la séance du 2026-12-13",
    ),
    (2800, 1200, "zone typique paysage"),
    (2340, 900, "zone typique paysage étroite"),
    (1440, 2400, "zone typique PORTRAIT"),
    (
        2694,
        1304,
        "S24+ WQHD+ paysage, rail, navigation par gestes (CALCUL)",
    ),
    (
        2544,
        1364,
        "S24+ WQHD+ paysage, rail, navigation à trois boutons (CALCUL)",
    ),
    (2964, 1364, "S24+ WQHD+ plein écran sans habillage (CALCUL)"),
    (
        2016,
        974,
        "S24+ FHD+ paysage, rail, navigation par gestes (CALCUL)",
    ),
    (
        1364,
        2694,
        "S24+ WQHD+ portrait, barre en haut, gestes (CALCUL)",
    ),
    (3120, 1440, "écran entier WQHD+, sans marge"),
    (1280, 720, "petite zone 16:9"),
];

/// Point 1 : la prévisualisation et le démarrage rendent la trame de la règle partagée ; table de
/// CALCUL pour le rendu (`cargo test … -- --nocapture`).
#[test]
fn phone_zones_get_the_shared_rule_frame() {
    let settings = EmitSettings::default();
    for (w, h, what) in ZONES {
        // Règle partagée appelée directement sur les réglages résolus.
        let requested = resolve(&settings, HZ).unwrap();
        let direct = fit_surface(w, h, HZ, &requested).unwrap();
        // Prévisualisation (chemin JNI, sans poignée).
        let p = preview("", &zone(w, h));
        assert!(p.ok, "{what} : {:?}", p.error);
        let f = p.fit.unwrap();
        assert_eq!((f.frame_width, f.frame_height), direct.frame, "{what}");
        assert_eq!((f.origin_x, f.origin_y), direct.origin, "{what}");
        assert_eq!(f.module, direct.module, "{what}");
        assert_eq!(f.program, direct.program_text(), "{what}");
        assert_eq!(f.fallbacks, direct.warnings, "{what}");
        assert_eq!(f.module_requested, 20);
        assert_eq!(f.hold, 6);
        assert!((f.states_per_s - 20.0).abs() < 1e-9);
        assert!((f.raw_kio_s - direct.raw_kio_s).abs() < 1e-9);
        // Trame dans la zone, jamais plus grande.
        assert!(u32::from(f.frame_width) + f.origin_x <= w);
        assert!(u32::from(f.frame_height) + f.origin_y <= h);
        let types: Vec<String> = f
            .types
            .iter()
            .map(|t| format!("{} B = {} S = {}", t.kind, t.blocks, t.data_symbols))
            .collect();
        eprintln!(
            "CALCUL {w} × {h} ({what}) : {} ; palier {} ; types [{}] ; replis : {}",
            f.summary,
            f.level,
            types.join(" ; "),
            if f.fallbacks.is_empty() {
                "aucun".to_string()
            } else {
                f.fallbacks.join(" | ")
            }
        );
    }
    // Pièce des tests JVM : prévisualisation AVEC replis (programme de référence dans une zone
    // étroite : module réduit de 20 à 9 pour que c8:0 y ait un bloc).
    let p = preview(&reference_json(""), &zone(2340, 900));
    assert!(p.ok, "{:?}", p.error);
    fixture("apercu_2340x900.json", &p);
    let f = p.fit.unwrap();
    assert_eq!((f.module, f.level, f.fallbacks.len()), (9, "requested", 1));
    assert_eq!(f.program, REFERENCE_PROGRAM);
    // Zone trop petite : refus motivé, ni exception ni trame.
    let p = preview("", &zone(500, 280));
    fixture("apercu_refus.json", &p);
    assert!(!p.ok);
    assert!(p.fit.is_none());
    let why = p.error.unwrap();
    assert!(why.contains("trop petite"), "{why}");
    assert!(!why.starts_with('['), "motif sans code : {why}");
    eprintln!("CALCUL 500 × 280 : REFUS : {why}");
    // Réglages refusés et JSON illisible : refus motivés.
    let p = preview(r#"{"program":"c2:4x2,c8:0x2"}"#, &zone(2800, 1200));
    assert!(!p.ok && p.error.unwrap().contains("EXPÉRIMENTAL"));
    let p = preview("", r#"{"width":2800}"#);
    assert!(!p.ok && p.error.unwrap().contains("zone JSON"));
}

/// Démarrage : la réponse et le bilan portent la trame de la règle, son origine dans la zone et
/// les replis (programme de référence, qui en provoque dans 2340 × 900) ; une zone trop petite
/// est refusée SANS consommer la préparation (nouvel essai possible avec une zone plus grande).
#[test]
fn start_reports_the_fitted_frame_and_a_too_small_zone_keeps_the_session() {
    let e = TxEngine::new(TxPlatform::PORTABLE);
    e.prepare_bytes("s.bin", data(7, 100_000)).unwrap();
    let err = e.start("", &zone(400, 200), None).unwrap_err();
    assert!(err.to_string().contains("trop petite"), "{err}");
    let settings = reference_json(r#""render_threads":1,"max_states":2"#);
    let s = e.start(&settings, &zone(2340, 900), None).unwrap();
    fixture("demarrage_2340x900.json", &s);
    let z = fit_zone(&serde_json::from_str(&settings).unwrap(), &spec(2340, 900)).unwrap();
    assert_eq!((s.zone_width, s.zone_height), (2340, 900));
    assert_eq!(
        (s.frame_width, s.frame_height),
        (u32::from(z.fit.frame.0), u32::from(z.fit.frame.1))
    );
    assert_eq!((s.origin_x, s.origin_y), z.fit.origin);
    assert_eq!(s.module, z.fit.module);
    assert_eq!(s.fit, z.info);
    assert!(!z.fit.as_requested(), "2340 × 900 : replis attendus");
    // Les replis de la règle sont en tête des avertissements (journal et bilan).
    assert_eq!(&s.warnings[..z.fit.warnings.len()], &z.fit.warnings[..]);
    assert_eq!(
        s.emission.program.as_ref().map(|p| p.text.clone()),
        z.fit.settings.program.as_ref().map(|p| p.to_string())
    );
    let r = e.finish("fin").unwrap();
    fixture("bilan_2340x900.json", &r);
    assert_eq!(r.zone, (2340, 900));
    assert_eq!(r.frame, (s.frame_width, s.frame_height));
    assert_eq!(r.origin, (s.origin_x, s.origin_y));
    assert_eq!(r.fit, s.fit);
}

/// Émet un fichier de synthèse dans la zone `w × h` (réglages par défaut : programme du
/// téléphone, module demandé 20, ajustés par la règle) et relit chaque état montré ; rend le
/// nombre d'états montrés jusqu'au fichier complet.
fn round_trip(dir: &Path, w: u32, h: u32, seed: u64) -> u64 {
    const SIZE: usize = 300_000;
    let source = data(seed, SIZE);
    let want = hex(&Sha256::digest(&source));
    let engine = TxEngine::new(TxPlatform::PORTABLE);
    let info = engine.prepare_bytes("source.bin", source).unwrap();
    assert_eq!(info.file_sha256, want);
    let start = engine
        .start(
            r#"{"initial_counter":4294967200,"render_threads":2}"#,
            &zone(w, h),
            Some(dir.join("txlog.jsonl")),
        )
        .expect("démarrage");
    let (fw, fh) = (start.frame_width as usize, start.frame_height as usize);
    eprintln!("zone {w} × {h} : {}", start.fit.summary);
    let frame = fw * fh;
    let mut pending = vec![0u8; frame];
    let mut shown = vec![0u8; frame];
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let store = Receiver::open(&dir.join("rx"), ff1_limits(start.emission.window)).unwrap();
    let mut ing = Ff1Ingest::new(store, Ff1CodeSet::Decided);
    let mut states_shown = 0u64;
    let mut t = 1_000_000_000u64;
    let mut staged = false;
    let mut done = false;
    for _vsync in 0..200_000u64 {
        if !staged {
            match engine
                .stage(
                    &mut pending,
                    PixelFormat::Luma8,
                    Some(Duration::from_secs(60)),
                )
                .unwrap()
            {
                Stage::Staged(_) => {
                    assert!(engine.commit().unwrap());
                    staged = true;
                }
                s => panic!("état attendu, reçu {s:?}"),
            }
        }
        match engine.on_vsync(t).unwrap() {
            Vsync::Show => {
                std::mem::swap(&mut pending, &mut shown);
                staged = false;
                states_shown += 1;
                let step = rx.push_frame(&FrameInput {
                    index: states_shown,
                    ts: Some(t as i64),
                    dropped_before: 0,
                    luma: &shown,
                    width: fw,
                    height: fh,
                });
                for st in &step.states {
                    ing.ingest_state(st);
                }
                let r = ing.receiver_mut();
                r.set_time(states_shown);
                if let Some(m) = r.pending_manifest() {
                    r.confirm(m.manifest_id).unwrap();
                }
                r.run_until_idle().unwrap();
                if r.chunk_counts().verified == info.chunk_count {
                    done = true;
                    break;
                }
            }
            Vsync::Keep => {}
            v => panic!("rafraîchissement inattendu : {v:?}"),
        }
        t += (1e9 / HZ) as u64;
    }
    assert!(
        done,
        "zone {w} × {h} : fichier incomplet après {states_shown} états montrés"
    );
    let report = engine.finish("fin du test").unwrap();
    assert_eq!(report.states_shown, states_shown);
    assert_eq!(report.zone, (w, h));
    let r = ing.receiver_mut();
    r.run_until_idle().unwrap();
    assert_eq!(r.state(), RxState::FinalVerify);
    let published = r.finalize().unwrap();
    let got = std::fs::read(&published.path).unwrap();
    assert_eq!(
        hex(&Sha256::digest(&got)),
        want,
        "SHA-256 du fichier reconstruit"
    );
    eprintln!(
        "zone {w} × {h} : fichier complet après {states_shown} états montrés, SHA-256 conforme"
    );
    states_shown
}

/// Point 2 : aller-retour en paysage : 2800 × 1200.
#[test]
fn round_trip_in_a_2800_by_1200_zone() {
    let dir = tempdir();
    assert!(round_trip(dir.path(), 2800, 1200, 0x5EED_0011) > 0);
}

/// Point 2 : aller-retour en paysage étroit : 2340 × 900 (programme par défaut : M = 20 gardé, un
/// seul bloc c6:0 par état ; le module réduit est couvert par le portrait, M = 14).
#[test]
fn round_trip_in_a_2340_by_900_zone() {
    let dir = tempdir();
    assert!(round_trip(dir.path(), 2340, 900, 0x5EED_0012) > 0);
}

/// Point 2 : aller-retour en PORTRAIT (trame plus haute que large) : 1440 × 2400. Le format l'admet
/// (bornes `84·M ≤ L`, `30·M ≤ H`) ; ce test vérifie que le récepteur du dépôt la relit.
#[test]
fn round_trip_in_a_portrait_1440_by_2400_zone() {
    let dir = tempdir();
    let z = fit_zone(&EmitSettings::default(), &spec(1440, 2400)).unwrap();
    assert!(z.fit.frame.1 > z.fit.frame.0, "trame portrait");
    assert!(round_trip(dir.path(), 1440, 2400, 0x5EED_0013) > 0);
}

/// Point 3 : mêmes états que le chemin hors écran de l'émetteur de bureau pour la même trame, dans une
/// zone où la règle réduit le module (2340 × 900, M = 9, programme de référence gardé).
#[test]
fn reduced_module_states_equal_the_desktop_offscreen_path() {
    let z = same_states_as_the_desktop(2340, 900);
    assert_eq!(z.module, 9);
    assert_eq!(z.level, "requested");
}

/// Point 3 : idem dans une zone où la règle réduit le module ET retire un type (1280 × 720 : M = 7,
/// c8:0 retiré, ses états passent à c4:3).
#[test]
fn reduced_program_states_equal_the_desktop_offscreen_path() {
    let z = same_states_as_the_desktop(1280, 720);
    assert_eq!(z.module, 7);
    assert_eq!(z.level, "reduced");
    assert_eq!(z.program, "c2:3x4,c2:2x3,c4:3x9");
}

/// Compare les empreintes des 12 premiers états du cœur Android (zone `w × h`, programme de
/// référence) à celles du chemin hors écran du bureau (trame et réglages de la règle) ; rend la
/// trame de la règle.
fn same_states_as_the_desktop(w: u32, h: u32) -> vq_ffi_tx::FitInfo {
    const STATES: u64 = 12;
    let dir = tempdir();
    let src = dir.path().join("source.bin");
    std::fs::write(&src, data(0x5EED_0014, 400_000)).unwrap();
    let emit = EmitSettings {
        program: Some(REFERENCE_PROGRAM.into()),
        initial_counter: Some(0x00C0_FFEE),
        render_threads: 2,
        max_states: Some(STATES),
        ..EmitSettings::default()
    };
    let z = fit_zone(&emit, &spec(w, h)).unwrap();
    assert!(z.fit.module < 20, "module réduit attendu");
    let (fw, fh) = z.fit.frame;

    // Bureau, hors écran, réglages et trame de la règle.
    let mut fs = z.fit.settings.clone();
    fs.offscreen = Some(OffscreenSettings {
        dir: dir.path().join("bureau"),
        width: fw,
        height: fh,
        hz: HZ,
        store: Store::Hashes,
        max_raw_bytes: 0,
        paced: false,
        verify: false,
    });
    let out = fast_offscreen::run(&src, &fs, None, TxPlatform::PORTABLE).unwrap();
    assert_eq!(out.states_indexed, STATES);
    let desk: Vec<String> = std::fs::read_to_string(dir.path().join("bureau").join("states.jsonl"))
        .unwrap()
        .lines()
        .map(|l| {
            serde_json::from_str::<serde_json::Value>(l).unwrap()["sha256"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();

    // Cœur Android, zone donnée.
    let e = TxEngine::new(TxPlatform::PORTABLE);
    e.prepare_file(&src).unwrap();
    let s = e
        .start(&serde_json::to_string(&emit).unwrap(), &zone(w, h), None)
        .unwrap();
    assert_eq!(
        (s.frame_width, s.frame_height),
        (u32::from(fw), u32::from(fh))
    );
    assert_eq!(s.fit, z.info);
    let mut buf = vec![0u8; usize::from(fw) * usize::from(fh)];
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
                    shas.push(hex(&Sha256::digest(&buf)));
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
    e.finish("fin de la production").unwrap();
    assert_eq!(shas.len() as u64, STATES);
    assert_eq!(
        shas, desk,
        "zone {w} × {h} : empreintes des états : Android ≠ bureau hors écran"
    );
    z.info
}

/// Point 4 : arrêt immédiat dans une trame ajustée (programme de référence, module réduit à 9) :
/// après `stop`, plus rien n'est écrit ni montré.
#[test]
fn stop_stays_immediate_in_a_fitted_frame() {
    let e = TxEngine::new(TxPlatform::PORTABLE);
    e.prepare_bytes("s.bin", data(9, 200_000)).unwrap();
    let s = e
        .start(
            &reference_json(r#""render_threads":2"#),
            &zone(2340, 900),
            None,
        )
        .unwrap();
    assert_eq!(s.module, 9);
    let mut buf = vec![0u8; (s.frame_width * s.frame_height) as usize];
    let wait = Some(Duration::from_secs(60));
    assert!(matches!(
        e.stage(&mut buf, PixelFormat::Luma8, wait).unwrap(),
        Stage::Staged(_)
    ));
    assert!(e.commit().unwrap());
    assert_eq!(e.on_vsync(1).unwrap(), Vsync::Show);
    assert!(matches!(
        e.stage(&mut buf, PixelFormat::Luma8, wait).unwrap(),
        Stage::Staged(_)
    ));
    e.stop();
    buf.fill(0xA5);
    assert_eq!(
        e.stage(&mut buf, PixelFormat::Luma8, wait).unwrap(),
        Stage::Stopped
    );
    assert!(!e.commit().unwrap());
    assert_eq!(e.on_vsync(2).unwrap(), Vsync::Stopped);
    assert!(
        buf.iter().all(|&b| b == 0xA5),
        "tampon touché après l'arrêt"
    );
    let r = e.finish("bouton Arrêter de la barre").unwrap();
    assert_eq!(r.states_shown, 1);
    assert_eq!(r.stopped_by, "bouton Arrêter de la barre");
}

/// Blocs et symboles de données par état de chaque type, dans l'ordre du programme émis.
fn blocks_and_symbols(f: &vq_ffi_tx::FitInfo) -> Vec<(String, usize, usize)> {
    f.types
        .iter()
        .map(|t| (t.kind.clone(), t.blocks, t.data_symbols))
        .collect()
}

/// Point 5 : programme émis par défaut par le téléphone (c6:0 à la place de c8:0, décision du
/// 2026-12-13) dans les zones de l'appareil d'essai à 120 Hz, module demandé 20 : la règle garde
/// les réglages demandés et le type robuste c6:0 a au moins un bloc. Valeurs CALCULÉES, figées
/// pour la zone sous l'habillage (2528 × 1344) ; en plein écran (2938 × 1344), c6:0 a les 3 blocs
/// et 8 symboles par état relevés par l'émetteur pendant la séance du 2026-12-13. Table avec le
/// programme de référence pour comparaison (`-- --nocapture`).
#[test]
fn default_program_keeps_its_robust_type_in_the_test_phone_zones() {
    let ours = EmitSettings::default();
    assert_eq!(ours.program.as_deref(), Some(DEFAULT_PROGRAM));
    let reference = EmitSettings {
        program: Some(REFERENCE_PROGRAM.into()),
        ..EmitSettings::default()
    };
    for (w, h) in [(2528u32, 1344u32), (2938, 1344)] {
        for (name, s) in [("défaut", &ours), ("référence", &reference)] {
            let f = fit_zone(s, &spec(w, h)).unwrap().info;
            let types: Vec<String> = f
                .types
                .iter()
                .map(|t| {
                    format!(
                        "{} x{} : B = {}, S = {}, {:.2} états/s, brut {:.1} Kio/s, net {:.1} Kio/s",
                        t.kind,
                        t.count,
                        t.blocks,
                        t.data_symbols,
                        t.states_per_s,
                        t.raw_kio_s,
                        t.net_kio_s
                    )
                })
                .collect();
            eprintln!(
                "CALCUL {w} × {h}, {name} : {} ; palier {} ; [{}]",
                f.summary,
                f.level,
                types.join(" ; ")
            );
        }
    }
    // Sous l'habillage : réglages demandés gardés, quatre types, c6:0 à 2 blocs (5 symboles).
    let dressed = fit_zone(&ours, &spec(2528, 1344)).unwrap();
    assert!(dressed.fit.as_requested(), "{:?}", dressed.fit.warnings);
    let f = &dressed.info;
    assert_eq!((f.frame_width, f.frame_height, f.module), (2528, 1344, 20));
    assert_eq!((f.origin_x, f.origin_y), (0, 0));
    assert_eq!(f.program, DEFAULT_PROGRAM);
    assert!(f.fallbacks.is_empty());
    assert_eq!(
        blocks_and_symbols(f),
        [
            ("c2:3".to_string(), 26, 155),
            ("c2:2".to_string(), 27, 134),
            ("c4:3".to_string(), 6, 35),
            ("c6:0".to_string(), 2, 5),
        ]
    );
    // Plein écran : la trame de la séance, c6:0 à 3 blocs (8 symboles).
    let full = fit_zone(&ours, &spec(2938, 1344)).unwrap();
    assert!(full.fit.as_requested(), "{:?}", full.fit.warnings);
    assert_eq!(
        blocks_and_symbols(&full.info),
        [
            ("c2:3".to_string(), 31, 185),
            ("c2:2".to_string(), 32, 159),
            ("c4:3".to_string(), 7, 41),
            ("c6:0".to_string(), 3, 8),
        ]
    );
    // Référence dans la même trame : c8:0 à 1 bloc (2 symboles), comme relevé pendant la séance.
    let r = fit_zone(&reference, &spec(2938, 1344)).unwrap().info;
    assert_eq!(blocks_and_symbols(&r)[3], ("c8:0".to_string(), 1, 2));
}
