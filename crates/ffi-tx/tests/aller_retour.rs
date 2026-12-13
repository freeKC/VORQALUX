//! Aller-retour sur PC, sans écran ni optique (TEST) : un fichier de synthèse est émis par le cœur
//! d'émission Android (`TxEngine`, mêmes appels que la liaison JNI : préparation, démarrage,
//! `stage` dans un tampon de l'hôte puis `commit`, `on_vsync` à chaque rafraîchissement
//! simulé, `finish`) ;
//! chaque état MONTRÉ est relu par le récepteur FF1 hors ligne (`Ff1Receiver`, caméra identité,
//! une image par état), puis les états décodés passent par l'ingestion FF1 dans le récepteur
//! persistant (`Receiver`, magasin sur disque) ; le fichier publié doit avoir le SHA-256 de la
//! source. Réception par la façade `vorqalux-rx` (dépendance de développement, règle DEP-5).
//!
//! SIMULATION : valide la chaîne logicielle (producteur, rendu, tampon de l'hôte, décision
//! d'affichage), pas le canal optique ni l'écran d'un téléphone.

use std::path::Path;

use sha2::{Digest, Sha256};
use vorqalux_rx::ff1::{
    ff1_limits, Ff1CodeSet, Ff1Ingest, Ff1Receiver, Ff1ReceiverConfig, FrameInput,
};
use vorqalux_rx::{Receiver, RxState};
use vorqalux_tx::runtime::TxPlatform;
use vq_ffi_tx::settings::REFERENCE_PROGRAM;
use vq_ffi_tx::{PixelFormat, Stage, TxEngine, Vsync};

/// Écran réduit des tests : 1920 × 1080, M = 8 (en 1280 × 800, le type c8:0 du programme de
/// référence n'a aucun bloc).
const W: u32 = 1920;
const H: u32 = 1080;
const HZ: f64 = 120.0;
/// Taille du fichier : deux chunks de 256 Kio, le second incomplet.
const SIZE: usize = 300_000;

fn data(seed: u64) -> Vec<u8> {
    let mut s = seed;
    (0..SIZE)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 24) as u8
        })
        .collect()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn tempdir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("vq-ffi-tx-aller-retour-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .expect("dossier temporaire")
}

fn screen() -> String {
    format!(r#"{{"width":{W},"height":{H},"refresh_hz":{HZ},"mode_hz":120.0,"label":"test"}}"#)
}

/// Émet `source` (programme `program`, module 8) et relit chaque état montré ; rend le nombre
/// d'états montrés jusqu'au fichier complet et vérifie le fichier publié.
fn emit_and_receive(dir: &Path, program: Option<&str>, from_file: bool, seed: u64) -> u64 {
    let source = data(seed);
    let want = hex(&Sha256::digest(&source));
    let engine = TxEngine::new(TxPlatform::PORTABLE);
    let info = if from_file {
        let p = dir.join("source.bin");
        std::fs::write(&p, &source).unwrap();
        engine.prepare_file(&p).expect("préparation du fichier")
    } else {
        engine
            .prepare_bytes("source.bin", source.clone())
            .expect("préparation des octets")
    };
    assert_eq!(info.file_sha256, want);
    assert_eq!(info.file_size, SIZE as u64);
    let settings = match program {
        Some(p) => format!(
            r#"{{"program":"{p}","module":8,"initial_counter":4294967200,"render_threads":2}}"#
        ),
        None => r#"{"program":null,"code":1,"cell":2,"module":8,"render_threads":1}"#.into(),
    };
    let start = engine
        .start(&settings, &screen(), Some(dir.join("txlog.jsonl")))
        .expect("démarrage");
    assert_eq!(start.hold, 6, "50 ms à 120 Hz");
    assert_eq!((start.frame_width, start.frame_height), (W, H));
    let window = start.emission.window;

    let frame = (W * H) as usize;
    let mut pending = vec![0u8; frame];
    let mut shown = vec![0u8; frame];
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let store = Receiver::open(&dir.join("rx"), ff1_limits(window)).expect("récepteur");
    let mut ing = Ff1Ingest::new(store, Ff1CodeSet::Decided);
    let chunks = info.chunk_count;
    let mut states_shown = 0u64;
    let mut t = 1_000_000_000u64;
    let mut staged = false;
    let mut done = false;
    for _vsync in 0..200_000u64 {
        // Image en attente libre : état suivant (attente bornée, comme l'amorçage de l'hôte).
        if !staged {
            match engine
                .stage(
                    &mut pending,
                    PixelFormat::Luma8,
                    Some(std::time::Duration::from_secs(60)),
                )
                .expect("stage")
            {
                Stage::Staged(_) => {
                    // L'hôte a copié l'image : elle devient montrable.
                    assert!(engine.commit().expect("commit"));
                    staged = true;
                }
                s => panic!("état attendu, reçu {s:?}"),
            }
        }
        match engine.on_vsync(t).expect("vsync") {
            Vsync::Show => {
                std::mem::swap(&mut pending, &mut shown);
                staged = false;
                states_shown += 1;
                // Caméra identité : une image par état montré.
                let step = rx.push_frame(&FrameInput {
                    index: states_shown,
                    ts: Some(t as i64),
                    dropped_before: 0,
                    luma: &shown,
                    width: W as usize,
                    height: H as usize,
                });
                for st in &step.states {
                    ing.ingest_state(st);
                }
                let r = ing.receiver_mut();
                r.set_time(states_shown);
                if let Some(m) = r.pending_manifest() {
                    assert_eq!(m.file_size, SIZE as u64);
                    r.confirm(m.manifest_id).expect("accord");
                }
                r.run_until_idle().expect("décodage");
                if r.chunk_counts().verified == chunks {
                    done = true;
                    break;
                }
            }
            Vsync::Keep => {}
            v => panic!("rafraîchissement inattendu : {v:?}"),
        }
        t += (1e9 / HZ) as u64;
    }
    assert!(done, "fichier incomplet après {states_shown} états montrés");
    let report = engine.finish("fin du test").expect("bilan");
    // Bilan réel pour les tests JVM de l'application (fixture), à la demande seulement.
    if let Some(out) = std::env::var_os("VQ_FFI_TX_BILAN") {
        std::fs::write(out, serde_json::to_string_pretty(&report).unwrap()).unwrap();
    }
    assert_eq!(report.states_shown, states_shown);
    assert_eq!(report.presents.states_prolonged, 0, "{:?}", report.presents);
    assert_eq!(report.presents.underflow_presents, 0);
    assert!(report.txlog.as_ref().is_some_and(|l| l.error.is_none()));
    eprintln!("états montrés jusqu'au fichier complet : {states_shown}");
    let r = ing.receiver_mut();
    r.run_until_idle().expect("décodage final");
    assert_eq!(r.state(), RxState::FinalVerify);
    let published = r.finalize().expect("finalisation");
    let got = std::fs::read(&published.path).expect("lecture du fichier publié");
    assert_eq!(
        hex(&Sha256::digest(&got)),
        want,
        "SHA-256 du fichier reconstruit"
    );
    states_shown
}

/// Programme de référence (session mêlée FF1-H, quatre types), source préparée depuis un
/// fichier.
#[test]
fn reference_program_round_trip_from_a_file() {
    let dir = tempdir();
    let n = emit_and_receive(dir.path(), Some(REFERENCE_PROGRAM), true, 0x5EED_0001);
    assert!(n > 0);
    // Journal : ligne start, first_present, lignes state, ligne end.
    let log = std::fs::read_to_string(dir.path().join("txlog.jsonl")).unwrap();
    let lines: Vec<serde_json::Value> = log
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines[0]["type"], "start");
    assert_eq!(lines[0]["format"], "vorqalux-ff1-txlog-1");
    assert_eq!(lines[0]["hold"], 6);
    assert_eq!(lines[0]["emission"]["program"]["text"], REFERENCE_PROGRAM);
    assert_eq!(lines[1]["type"], "first_present");
    assert_eq!(lines.last().unwrap()["type"], "end");
    let states = lines.iter().filter(|l| l["type"] == "state").count() as u64;
    assert_eq!(states, n, "une ligne state par état montré");
}

/// Session à un type (code 1, cellule 2), source en mémoire (`MemorySource`).
#[test]
fn single_type_round_trip_from_memory() {
    let dir = tempdir();
    emit_and_receive(dir.path(), None, false, 0x5EED_0002);
}

/// Tampon RGBA (celui d'un `Bitmap` Android) : R = V = B = luminance de l'état, A = 255, mêmes
/// états que le tampon de luminance pour les mêmes réglages.
#[test]
fn rgba_buffer_carries_the_same_states_as_luma() {
    let source = data(0x5EED_0003);
    let settings =
        r#"{"module":8,"initial_counter":77,"render_threads":1,"max_states":4}"#.to_string();
    let run = |fmt: PixelFormat| -> Vec<Vec<u8>> {
        let e = TxEngine::new(TxPlatform::PORTABLE);
        e.prepare_bytes("s.bin", source.clone()).unwrap();
        e.start(&settings, &screen(), None).unwrap();
        let mut out = Vec::new();
        let mut buf = vec![0u8; (W * H) as usize * fmt.bytes_per_pixel()];
        loop {
            match e
                .stage(&mut buf, fmt, Some(std::time::Duration::from_secs(60)))
                .unwrap()
            {
                Stage::Staged(_) => {
                    out.push(buf.clone());
                    assert!(e.commit().unwrap());
                }
                Stage::Ended => break,
                s => panic!("{s:?}"),
            }
            // Montrer l'état pour libérer l'image en attente.
            assert_eq!(e.on_vsync(1).unwrap(), Vsync::Show);
            for _ in 1..6 {
                e.on_vsync(1).unwrap();
            }
        }
        e.finish("fin").unwrap();
        out
    };
    let luma = run(PixelFormat::Luma8);
    let rgba = run(PixelFormat::Rgba8888);
    assert_eq!(luma.len(), 4);
    assert_eq!(rgba.len(), 4);
    for (l, c) in luma.iter().zip(&rgba) {
        assert!(c.chunks_exact(4).zip(l).all(|(p, &y)| p == [y, y, y, 255]));
    }
}
