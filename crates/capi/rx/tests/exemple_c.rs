//! Programme C d'exemple de RÉCEPTION (`crates/capi/examples/vqrx_recevoir.c`) compilé avec
//! `vorqalux.h` et lié à la bibliothèque construite (`vorqalux_rx`), puis lancé sur des images
//! d'émission : même fichier reconstruit, même SHA-256 et mêmes empreintes de décodage que la même
//! réception appelée en Rust (`FastSession` de la façade). TEST sur PC.
//!
//! Images : états FF1 rendus par le moteur d'émission de la façade `vorqalux-tx` (mêmes appels que
//! les liaisons : préparation, `stage`, `commit`, `on_vsync`), une image par état montré (caméra
//! identité : SIMULATION, valide la chaîne logicielle, pas le canal optique). Le même programme
//! rejoue les images en YUYV (`--yuyv`, ABI 3.1) : mêmes empreintes, même SHA-256.

#[path = "../../testsupport/ccomp.rs"]
mod ccomp;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use facade::ff1::{ff1_limits, Ff1CodeSet, Ff1Ingest, Ff1Receiver, Ff1ReceiverConfig, FrameInput};
use facade::runtime::fast::{FastFinal, FastFrame, FastSession, FastSubmit};
use facade::Receiver;
use sha2::{Digest, Sha256};
use vorqalux_tx::runtime::host::engine::{PixelFormat, Stage, TxEngine, Vsync};
use vorqalux_tx::runtime::TxPlatform;

const W: u32 = 1280;
const H: u32 = 800;
const HZ: f64 = 120.0;
const SIZE: usize = 100_000;
/// Configuration commune aux deux réceptions (celle que le programme C passe par `vqrx_config` :
/// consentement manuel, budget de 1 Gio, réglages avancés).
const CONFIG: &str = r#"{"input_queue": 4096, "degrade": false, "fingerprint": true,
    "accept": "manual", "disk_budget_bytes": 1073741824}"#;

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn source() -> Vec<u8> {
    let mut s = 0x5EED_C0DE_u64;
    (0..SIZE)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 24) as u8
        })
        .collect()
}

/// Émet `data` et écrit les états montrés dans `out` (format vqframes) : jusqu'au fichier complet
/// pour le récepteur hors ligne (n états), puis 2·n de plus (l'accord manuel arrive après le
/// début). Rend le nombre total d'images.
fn emit_frames(data: &[u8], out: &Path, rx_dir: &Path) -> u64 {
    let engine = TxEngine::new(TxPlatform::PORTABLE);
    let info = engine.prepare_bytes("source.bin", data.to_vec()).unwrap();
    let settings = r#"{"program":null,"code":1,"cell":2,"module":8,"render_threads":1,
        "initial_counter":4294967200}"#;
    let screen = format!(r#"{{"width":{W},"height":{H},"refresh_hz":{HZ}}}"#);
    let start = engine.start(settings, &screen, None).unwrap();
    assert_eq!((start.frame_width, start.frame_height), (W, H));
    let mut f = std::io::BufWriter::new(std::fs::File::create(out).unwrap());
    ccomp::vqframes_header(&mut f, W, H).unwrap();
    let frame = (W * H) as usize;
    let mut pending = vec![0u8; frame];
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let store = Receiver::open(rx_dir, ff1_limits(start.emission.window)).unwrap();
    let mut ing = Ff1Ingest::new(store, Ff1CodeSet::Decided);
    let (mut shown, mut complete_at, mut staged) = (0u64, None::<u64>, false);
    let mut t = 1_000_000_000u64;
    while complete_at.is_none_or(|n| shown < 3 * n) {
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
                s => panic!("état attendu : {s:?}"),
            }
        }
        match engine.on_vsync(t).unwrap() {
            Vsync::Show => {
                staged = false;
                shown += 1;
                f.write_all(&pending).unwrap();
                if complete_at.is_none() {
                    let step = rx.push_frame(&FrameInput {
                        index: shown,
                        ts: Some(t as i64),
                        dropped_before: 0,
                        luma: &pending,
                        width: W as usize,
                        height: H as usize,
                    });
                    for st in &step.states {
                        ing.ingest_state(st);
                    }
                    let r = ing.receiver_mut();
                    r.set_time(shown);
                    if let Some(m) = r.pending_manifest() {
                        r.confirm(m.manifest_id).unwrap();
                    }
                    r.run_until_idle().unwrap();
                    if r.chunk_counts().verified == info.chunk_count {
                        complete_at = Some(shown);
                    }
                }
            }
            Vsync::Keep => {}
            v => panic!("rafraîchissement inattendu : {v:?}"),
        }
        t += (1e9 / HZ) as u64;
        assert!(shown < 5_000, "fichier jamais complet");
    }
    engine.finish("fin des images").unwrap();
    f.flush().unwrap();
    shown
}

/// Même réception en Rust : mêmes images, même cadence (attente du traitement après chaque image),
/// accord à la première offre vue.
fn receive_in_rust(frames: &Path, store: &Path) -> FastFinal {
    let (w, h, images) = ccomp::read_vqframes(frames);
    let s = FastSession::create(store, CONFIG).unwrap();
    let mut agreed = false;
    for (i, img) in images.iter().enumerate() {
        let r = s.submit(&FastFrame {
            luma: img,
            width: w,
            height: h,
            row_stride: w,
            pixel_stride: 1,
            timestamp_ns: Some(i as i64 * 8_333_333),
            frame_number: Some(i as u64),
            dropped_before: None,
        });
        assert_eq!(r, FastSubmit::Accepted);
        let t0 = Instant::now();
        loop {
            let v = s.snapshot().unwrap();
            if v.frames.processed >= v.frames.accepted || t0.elapsed() > Duration::from_secs(60) {
                if !agreed {
                    if let Some(m) = v.pending_manifest {
                        s.confirm(&m.manifest_id).unwrap();
                        agreed = true;
                    }
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    assert!(agreed, "aucune offre vue");
    s.finalize().unwrap()
}

/// Bibliothèques à passer à l'éditeur de liens : bibliothèque d'importation sous Windows, la
/// bibliothèque dynamique ailleurs.
fn link_libs(dll: &Path, implib: Option<PathBuf>) -> Vec<PathBuf> {
    match implib {
        Some(i) => vec![i],
        None => vec![dll.to_path_buf()],
    }
}

fn tempdir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("vqrx-exemple-c-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap()
}

#[test]
fn c_example_rebuilds_the_file_like_rust() {
    if ccomp::skip_without_compiler("programme C d'exemple") {
        return;
    }
    let (dll, implib) = ccomp::build_library("vorqalux-capi-rx");
    let dir = tempdir();
    let d = dir.path();
    let data = source();
    let want = hex(&Sha256::digest(&data));
    let frames = d.join("images.vqframes");
    let n = emit_frames(&data, &frames, &d.join("rx-hors-ligne"));
    eprintln!("{n} images émises");

    // Réception en Rust (référence).
    let rust = receive_in_rust(&frames, &d.join("magasin-rust"));
    assert_eq!(rust.status, "PASS", "{}", rust.reason);
    let rf = rust.final_file.as_ref().unwrap();
    assert_eq!(rf.sha256, want);

    // Programme C.
    let exe = ccomp::compile(
        &[ccomp::capi_dir().join("examples/vqrx_recevoir.c")],
        d,
        "vqrx_recevoir",
        &link_libs(&dll, implib),
    )
    .unwrap();
    ccomp::place_library(&dll, d);
    let bilan = d.join("bilan_c.json");
    let out = std::process::Command::new(&exe)
        .arg(&frames)
        .arg(d.join("magasin-c"))
        .arg("--oui")
        .arg("--json")
        .arg(&bilan)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    eprintln!("{stdout}{}", String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "programme C : {}", out.status);
    assert!(stdout.contains("OFFRE nom=source.bin taille=100000"));
    assert!(stdout.contains(&format!("RESULTAT statut=1 taille=100000 sha256={want}")));
    let c: serde_json::Value = serde_json::from_slice(&std::fs::read(&bilan).unwrap()).unwrap();
    assert_eq!(c["status"], "PASS");
    let path = c["final_file"]["path"].as_str().unwrap();
    assert!(stdout.contains(&format!("FICHIER {path}")));
    assert_eq!(hex(&Sha256::digest(std::fs::read(path).unwrap())), want);
    // Mêmes empreintes de décodage qu'en Rust (mêmes états, mêmes blocs, mêmes charges).
    let fr = rust.snapshot.fingerprint.as_ref().unwrap();
    let fc = &c["snapshot"]["fingerprint"];
    assert_eq!(fc["states"], fr.states);
    assert_eq!(fc["decode_sha256"], fr.decode_sha256.as_str());
    assert_eq!(fc["states_sha256"], fr.states_sha256.as_str());
    assert_eq!(c["snapshot"]["frames"]["accepted"], n);

    // ABI 3.1 (IND-I1-35) : les mêmes images données en YUYV (luminance entrelacée avec des
    // octets de couleur, VQ_PIXEL_YUYV) par le même programme C : mêmes états décodés (mêmes
    // empreintes) et même fichier, de même SHA-256.
    let bilan_yuyv = d.join("bilan_c_yuyv.json");
    let out = std::process::Command::new(&exe)
        .arg(&frames)
        .arg(d.join("magasin-c-yuyv"))
        .arg("--oui")
        .arg("--yuyv")
        .arg("--json")
        .arg(&bilan_yuyv)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    eprintln!("{stdout}{}", String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "programme C --yuyv : {}", out.status);
    assert!(stdout.contains(&format!("RESULTAT statut=1 taille=100000 sha256={want}")));
    let y: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&bilan_yuyv).unwrap()).unwrap();
    assert_eq!(y["status"], "PASS");
    let path = y["final_file"]["path"].as_str().unwrap();
    assert_eq!(hex(&Sha256::digest(std::fs::read(path).unwrap())), want);
    let fy = &y["snapshot"]["fingerprint"];
    for k in ["states", "decode_sha256", "states_sha256"] {
        assert_eq!(fy[k], fc[k], "empreinte {k} : YUYV contre Y8");
    }
    assert_eq!(y["snapshot"]["frames"]["accepted"], n);
}

/// Consentement donné d'avance par le SHA-256 attendu : reçu sans --oui ; un autre SHA-256 n'est
/// jamais accepté (rien n'est publié).
#[test]
fn c_example_with_expected_sha256_only_accepts_that_file() {
    if ccomp::skip_without_compiler("programme C d'exemple") {
        return;
    }
    let (dll, implib) = ccomp::build_library("vorqalux-capi-rx");
    let dir = tempdir();
    let d = dir.path();
    let data = source();
    let want = hex(&Sha256::digest(&data));
    let frames = d.join("images.vqframes");
    emit_frames(&data, &frames, &d.join("rx-hors-ligne"));
    let exe = ccomp::compile(
        &[ccomp::capi_dir().join("examples/vqrx_recevoir.c")],
        d,
        "vqrx_recevoir",
        &link_libs(&dll, implib),
    )
    .unwrap();
    ccomp::place_library(&dll, d);
    let run = |sha: &str, store: &str| {
        std::process::Command::new(&exe)
            .arg(&frames)
            .arg(d.join(store))
            .arg("--sha256")
            .arg(sha)
            .output()
            .unwrap()
    };
    let ok = run(&want, "magasin-attendu");
    let text = String::from_utf8_lossy(&ok.stdout);
    assert!(ok.status.success(), "{text}");
    assert!(
        !text.contains("OFFRE"),
        "aucune offre à montrer : accord donné d'avance"
    );
    let other = run(&"ab".repeat(32), "magasin-autre");
    let text = String::from_utf8_lossy(&other.stdout);
    assert_eq!(other.status.code(), Some(1), "{text}");
    assert!(!text.contains("FICHIER"));
    assert!(!d
        .join("magasin-autre")
        .join("sessions")
        .read_dir()
        .is_ok_and(|mut r| r.next().is_some()));
}

/// Contenu d'un magasin : chemins relatifs et tailles de tous ses fichiers.
fn store_listing(root: &Path) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else {
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
                out.push((rel, std::fs::metadata(&p).unwrap().len()));
            }
        }
    }
    out.sort();
    out
}

/// Relecture MIG-10, C5 : une session acceptée puis interrompue ne reprend PAS d'elle-même à la
/// réouverture du magasin. Sans accord, elle est seulement offerte (marquée reprise) et rien
/// n'est écrit ; sous un autre SHA-256 attendu, rien n'est écrit ; avec le SHA-256 attendu (ou
/// --oui), elle reprend et le fichier est publié.
#[test]
fn a_persisted_session_resumes_only_with_consent() {
    if ccomp::skip_without_compiler("programme C d'exemple") {
        return;
    }
    let (dll, implib) = ccomp::build_library("vorqalux-capi-rx");
    let dir = tempdir();
    let d = dir.path();
    let data = source();
    let want = hex(&Sha256::digest(&data));
    let frames = d.join("images.vqframes");
    let n = emit_frames(&data, &frames, &d.join("rx-hors-ligne"));
    let exe = ccomp::compile(
        &[ccomp::capi_dir().join("examples/vqrx_recevoir.c")],
        d,
        "vqrx_recevoir",
        &link_libs(&dll, implib),
    )
    .unwrap();
    ccomp::place_library(&dll, d);
    let store = d.join("magasin");
    let run = |args: &[&str]| {
        let out = std::process::Command::new(&exe)
            .arg(&frames)
            .arg(&store)
            .args(args)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        eprintln!("{args:?} -> {:?}\n{text}", out.status.code());
        (out.status.code(), text)
    };
    // 1. Accord puis arrêt au premier tiers (fichier incomplet).
    let k = (n / 9).max(4).to_string();
    let (code, text) = run(&["--oui", "--interrompre", &k]);
    assert_eq!(code, Some(3));
    assert!(
        text.contains("ACCORD"),
        "l'offre doit être acceptée avant l'arrêt"
    );
    let before = store_listing(&store);
    assert!(before.iter().any(|(p, _)| p.starts_with("sessions")));
    // 2. Réouverture sans accord : offerte, marquée reprise, rien n'est écrit.
    let (code, text) = run(&[]);
    assert_eq!(code, Some(1));
    assert!(text.contains("reprise=1"), "offre marquée reprise");
    assert!(!text.contains("ACCORD"));
    assert_eq!(store_listing(&store), before, "aucune écriture sans accord");
    // 3. Autre SHA-256 attendu : rien n'est écrit.
    let (code, _) = run(&["--sha256", &"cd".repeat(32)]);
    assert_eq!(code, Some(1));
    assert_eq!(
        store_listing(&store),
        before,
        "aucune écriture pour un autre SHA-256"
    );
    // 4. SHA-256 attendu : la session reprend et le fichier est publié.
    let (code, text) = run(&["--sha256", &want]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains(&format!("RESULTAT statut=1 taille=100000 sha256={want}")));
}
