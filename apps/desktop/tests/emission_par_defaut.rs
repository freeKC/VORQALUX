//! Émission PAR DÉFAUT de l'application de bureau : même signal que les téléphones et le Web
//! (décision du propriétaire du 2026-12-28), relu par le récepteur réel.
//!
//! Le binaire `vorqalux` est lancé sans aucune option de trame (`send FICHIER --profile fast`),
//! par son chemin hors écran ; ses états sont comparés, empreinte par empreinte :
//!
//! 1. à `crates/web-tx/attendu.txt`, les images RGBA de l'émission native du téléphone, que le
//!    module du Web doit rendre lui aussi (`crates/web-tx/tests/natif.rs`, `tools/web_tx.mjs`) ;
//! 2. au moteur d'émission commun à Android et à l'iPhone (`vorqalux_tx::runtime::host`), à ses
//!    réglages par défaut, sur des écrans d'ordinateur et à plusieurs fréquences.
//!
//! L'ancien signal reste émis quand on le demande (3), et l'émission par défaut est lue par la
//! session de réception des applications (4).
//!
//! Ces émetteurs laissent 8 pixels noirs sur chaque bord de l'écran ; l'émission par défaut du
//! bureau aussi, et ses images hors écran sont celles de la trame, sans cette marge.
//!
//! SIMULATION : ni fenêtre, ni écran, ni caméra. Pour (4), l'image de la caméra est l'image de
//! l'écran pixel pour pixel (marge comprise), prise 30 fois par seconde de temps simulé ; aucun canal optique n'est
//! validé ici.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::Value;
use sha2::{Digest, Sha256};
use vorqalux_rx::runtime::fast::{FastFrame, FastSession, FastSnapshot, FastSubmit};
use vorqalux_tx::runtime::host::engine::{PixelFormat, Stage, TxEngine, Vsync};
use vorqalux_tx::runtime::TxPlatform;

/// Images attendues de l'émetteur Web et de l'émission native du téléphone.
const ATTENDU: &str = include_str!("../../../crates/web-tx/attendu.txt");
/// Fichier, compteur initial et nombre d'états de ces images (`crates/web-tx/tests/natif.rs`).
const NOM: &str = "essai-web.bin";
const TAILLE: usize = 300_000;
const COMPTEUR: u32 = 0x2468_ACE0;
const ETATS: usize = 16;
/// Marge noire de chaque bord (pixels).
const MARGE: u32 = 8;

/// Répertoire de travail sous CARGO_TARGET_TMPDIR, supprimé même si l'essai échoue.
struct Travail(PathBuf);

impl Travail {
    fn nouveau(nom: &str) -> Travail {
        let p = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("vq-defaut-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("répertoire de travail");
        Travail(p)
    }
}

impl Drop for Travail {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Même générateur que `crates/web-tx/tests/natif.rs` (xorshift32 de graine 0x5EB0_C0DE).
fn octets(taille: usize) -> Vec<u8> {
    let mut x: u32 = 0x5EB0_C0DE;
    (0..taille)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect()
}

/// Émission hors écran du binaire : seules la surface, la fréquence et les bornes de l'essai sont
/// données, plus `options`. Rend le bilan et les lignes de l'index des états.
fn emettre(
    fichier: &Path,
    sortie: &Path,
    (l, h): (u32, u32),
    hz: u32,
    etats: usize,
    options: &[&str],
) -> (Value, Vec<Value>) {
    let out = Command::new(env!("CARGO_BIN_EXE_vorqalux"))
        .arg("send")
        .arg(fichier)
        .args(["--profile", "fast", "--offscreen"])
        .arg(sortie)
        .args(["--screen", &format!("{l}x{h}"), "--hz", &hz.to_string()])
        .args(["--states", &etats.to_string()])
        .args(["--initial-counter", &COMPTEUR.to_string()])
        .args(options)
        .output()
        .expect("lancement");
    assert!(
        out.status.success(),
        "{l}x{h} à {hz} Hz {options:?} : {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bilan = serde_json::from_slice(&std::fs::read(sortie.join("summary.json")).unwrap());
    let index = std::fs::read_to_string(sortie.join("states.jsonl")).unwrap();
    let index: Vec<Value> = index
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(index.len(), etats);
    (bilan.unwrap(), index)
}

/// Programme émis, ou type unique (`c2:1`).
fn programme(bilan: &Value) -> String {
    let e = &bilan["emission"];
    match e["program"]["text"].as_str() {
        Some(p) => p.to_string(),
        None => format!("c{}:{}", e["format"]["cell_px"], e["format"]["code"]),
    }
}

/// États identiques au bit près à ceux du Web et de l'émission native du téléphone, dans les mêmes
/// zones : trame, module, programme, compteur, type et image RGBA de chaque état.
#[test]
fn memes_etats_que_le_web_et_le_telephone() {
    let w = Travail::nouveau("web");
    let f = w.0.join(NOM);
    std::fs::write(&f, octets(TAILLE)).unwrap();
    let lignes: Vec<&str> = ATTENDU.lines().map(str::trim_end).collect();
    for (l, h) in [
        (1264, 704),
        (1904, 1064),
        (2544, 1424),
        (704, 1264),
        (518, 291),
    ] {
        // Première section de cette zone : vitesse « Standard », celle par défaut.
        let debut = lignes
            .iter()
            .position(|s| s.starts_with(&format!("trame {l}x{h} : ")))
            .expect("zone attendue");
        let attendu = &lignes[debut..=debut + ETATS];
        let o = w.0.join(format!("{l}x{h}"));
        let ecran = (l + 2 * MARGE, h + 2 * MARGE);
        let (bilan, index) = emettre(&f, &o, ecran, 60, ETATS, &["--store", "raw"]);
        let format = &bilan["emission"]["format"];
        let mut lu = vec![format!(
            "trame {l}x{h} : {}x{} origine 0,0 M {} programme {}",
            format["width"],
            format["height"],
            format["module"],
            programme(&bilan)
        )];
        let mut brut = File::open(o.join("states.raw")).unwrap();
        let mut luma = vec![0u8; (l * h) as usize];
        for (i, e) in index.iter().enumerate() {
            brut.read_exact(&mut luma).unwrap();
            let rgba: Vec<u8> = luma.iter().flat_map(|&v| [v, v, v, 255]).collect();
            lu.push(format!(
                "etat {l}x{h} {i} compteur {:08x} type {} sha256 {}",
                e["counter"].as_u64().unwrap(),
                e["type_index"]
                    .as_u64()
                    .map_or("-".into(), |t| t.to_string()),
                hex(&Sha256::digest(&rgba))
            ));
        }
        assert_eq!(lu, attendu, "zone {l}x{h}");
        assert_eq!(bilan["hold"], 3, "50 ms à 60 Hz");
        println!("{l}x{h} : {ETATS} états identiques à attendu.txt");
        let _ = std::fs::remove_dir_all(&o);
    }
}

/// États (empreintes des images de luminance), trame et tenue identiques à ceux du moteur commun à
/// Android et à l'iPhone, à ses réglages par défaut, sur des écrans d'ordinateur.
#[test]
fn memes_etats_que_le_moteur_des_telephones() {
    let w = Travail::nouveau("telephone");
    let f = w.0.join(NOM);
    std::fs::write(&f, octets(TAILLE)).unwrap();
    for ((l, h), hz, tenue) in [
        ((1280, 720), 60, 3),
        ((1920, 1080), 60, 3),
        ((1920, 1080), 144, 8),
        ((3200, 2000), 120, 6),
    ] {
        let o = w.0.join(format!("{l}x{h}-{hz}"));
        let (bilan, index) = emettre(&f, &o, (l, h), hz, ETATS, &[]);
        let (zl, zh) = (l - 2 * MARGE, h - 2 * MARGE);
        let e = TxEngine::new(TxPlatform::PORTABLE);
        e.prepare_bytes(NOM, octets(TAILLE)).expect("préparation");
        let info = e
            .start(
                &format!(r#"{{"initial_counter":{COMPTEUR}}}"#),
                &format!(r#"{{"width":{zl},"height":{zh},"refresh_hz":{hz}}}"#),
                None,
            )
            .expect("démarrage");
        assert_eq!((info.frame_width, info.frame_height), (zl, zh));
        assert_eq!(bilan["emission"]["format"]["module"], info.module);
        assert_eq!(programme(&bilan), info.fit.program);
        assert_eq!(
            bilan["emission"]["format"]["width"].as_u64(),
            Some(u64::from(zl))
        );
        assert_eq!(bilan["emission"]["manifest_id"], info.emission.manifest_id);
        assert_eq!(
            (bilan["hold"].as_u64(), info.hold),
            (Some(tenue), tenue as u32)
        );
        let mut luma = vec![0u8; (zl * zh) as usize];
        let (periode, mut t) = (1_000_000_000 / u64::from(hz), 0);
        for (i, etat) in index.iter().enumerate() {
            let attente = Some(Duration::from_secs(60));
            let Stage::Staged(s) = e.stage(&mut luma, PixelFormat::Luma8, attente).unwrap() else {
                panic!("état {i} attendu du moteur des téléphones");
            };
            assert!(e.commit().unwrap());
            while e
                .on_vsync({
                    t += periode;
                    t
                })
                .unwrap()
                != Vsync::Show
            {}
            assert_eq!(etat["counter"], s.counter);
            assert_eq!(
                etat["sha256"].as_str().unwrap(),
                hex(&Sha256::digest(&luma)),
                "{l}x{h} à {hz} Hz, état {i}"
            );
        }
        e.finish("fin de l'essai").unwrap();
        println!(
            "{l}x{h} à {hz} Hz : {ETATS} états identiques, M {}, programme {}, tenue {tenue}",
            info.module, info.fit.program
        );
    }
}

/// L'ancien signal reste émis, au bit près, quand ses réglages sont donnés : empreintes du flux
/// d'états relevées sur le binaire 0.3.4 (`180144c1`), avec les mêmes options.
#[test]
fn les_reglages_d_avant_donnent_le_signal_d_avant() {
    let w = Travail::nouveau("avant");
    let f = w.0.join(NOM);
    std::fs::write(&f, octets(TAILLE)).unwrap();
    let seances = "c2:3x4,c2:2x3,c4:3x4,c8:0x5";
    let cas: [(&[&str], u64, &str); 3] = [
        (
            &["--program", seances, "--hold", "6", "--module", "20"],
            6,
            "33c02814f93f427307fd12a000fb3146ed569dd5f0826006c89a38cacd248e7f",
        ),
        (
            &["--program", seances],
            8,
            "33c02814f93f427307fd12a000fb3146ed569dd5f0826006c89a38cacd248e7f",
        ),
        (
            &["--code", "1"],
            8,
            "ae2b23186fd7dd42cb47dc1f6e1f99f5f78a24be644f2866d811029443441a52",
        ),
    ];
    for (i, (options, tenue, empreinte)) in cas.into_iter().enumerate() {
        let o = w.0.join(i.to_string());
        let (bilan, _) = emettre(&f, &o, (3200, 2000), 120, ETATS, options);
        assert_eq!(bilan["stream_sha256"], empreinte, "{options:?}");
        assert_eq!(bilan["hold"], tenue, "{options:?}");
        assert_eq!(bilan["presents"]["presents"], tenue * ETATS as u64);
    }
}

fn attendre(s: &FastSession, images: u64) -> FastSnapshot {
    let debut = Instant::now();
    loop {
        let v = s.snapshot().expect("instantané");
        if v.frames.processed >= images || debut.elapsed() > Duration::from_secs(120) {
            return v;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Émet un fichier de `taille` octets aux réglages par défaut sur un écran `l × h` à `hz`, puis le
/// fait lire par la session de réception des applications ; le fichier reconstruit doit être celui
/// émis (SHA-256).
fn aller_retour(taille: usize, (l, h): (u32, u32), hz: u32, etats: usize) {
    let w = Travail::nouveau(&format!("lu-{taille}-{l}x{h}-{hz}"));
    let f = w.0.join("lu.bin");
    let source = octets(taille);
    std::fs::write(&f, &source).unwrap();
    let o = w.0.join("tx");
    let (bilan, index) = emettre(&f, &o, (l, h), hz, etats, &["--store", "raw"]);
    let etat_s = bilan["hold"].as_f64().unwrap() / f64::from(hz);
    assert!((etat_s - 0.05).abs() < 1e-9, "{etat_s} s par état");
    let recu = w.0.join("rx");
    std::fs::create_dir_all(&recu).unwrap();
    // Accord automatique, chaque image attendue : seuls réglages de l'essai.
    let config = r#"{"accept":"first","input_queue":4096,"degrade":false}"#;
    let s = FastSession::create(&recu, config).expect("session de réception");
    let mut brut = File::open(o.join("states.raw")).unwrap();
    // Image de l'écran : trame au centre, marge noire.
    let cote = |k: &str| bilan["emission"]["format"][k].as_u64().unwrap() as usize;
    let (tl, th) = (cote("width"), cote("height"));
    let mut trame = vec![0u8; tl * th];
    let (el, eh) = (l as usize, h as usize);
    let mut image = vec![0u8; el * eh];
    let (x0, y0) = ((el - tl) / 2, (eh - th) / 2);
    assert_eq!((x0, y0), (MARGE as usize, MARGE as usize));
    let mut lues = 0u64;
    let complet = loop {
        // État affiché à l'instant de l'image, d'après la tenue du bilan.
        let t = lues as f64 / 30.0;
        let Some(etat) = index.get((t / etat_s + 1e-6) as usize) else {
            break false;
        };
        brut.seek(SeekFrom::Start(etat["offset"].as_u64().unwrap()))
            .unwrap();
        brut.read_exact(&mut trame).unwrap();
        for (y, ligne) in trame.chunks_exact(tl).enumerate() {
            image[(y0 + y) * el + x0..][..tl].copy_from_slice(ligne);
        }
        let r = s.submit(&FastFrame {
            luma: &image,
            width: l,
            height: h,
            row_stride: l,
            pixel_stride: 1,
            timestamp_ns: Some((t * 1e9) as i64),
            frame_number: Some(lues),
            dropped_before: Some(0),
        });
        assert_eq!(r, FastSubmit::Accepted);
        lues += 1;
        if attendre(&s, lues).final_file.is_some() {
            break true;
        }
    };
    assert!(complet, "fichier incomplet après {lues} images");
    let fichier = s.finalize().expect("finalisation").final_file.unwrap();
    let relu = std::fs::read(&fichier.path).unwrap();
    assert_eq!(
        hex(&Sha256::digest(&relu)),
        hex(&Sha256::digest(&source)),
        "SHA-256"
    );
    println!(
        "SIMULATION {l}x{h} à {hz} Hz, tenue {}, programme {}, M {} : {taille} octets ({} chunks) \
         reçus en {lues} images à 30 i/s, SHA-256 identique",
        bilan["hold"],
        programme(&bilan),
        bilan["emission"]["format"]["module"],
        bilan["emission"]["chunk_count"]
    );
}

/// L'émission par défaut est lue par le récepteur des applications : petit fichier et fichier de
/// deux chunks, à 60 Hz et à 120 Hz, puis petit écran (programme réduit par la règle).
#[test]
fn l_emission_par_defaut_est_recue() {
    for hz in [60, 120] {
        aller_retour(20_000, (1920, 1080), hz, 40);
        aller_retour(300_000, (1920, 1080), hz, 90);
    }
    aller_retour(300_000, (1280, 720), 60, 150);
}
