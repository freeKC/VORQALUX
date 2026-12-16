//! Aller-retour croisé (TEST sur PC, caméra identité : SIMULATION de la chaîne logicielle) : le
//! programme C d'exemple d'ÉMISSION (`crates/capi/examples/vqtx_emettre.c`), lié à la bibliothèque
//! construite `vorqalux_tx`, émet un fichier en images « vqframes » ;
//! 1. ces états sont ceux du même moteur appelé en Rust (mêmes réglages, même compteur initial :
//!    SHA-256 de chaque image identiques) ;
//! 2. le récepteur Rust (façade `vorqalux-rx` : récepteur FF1 hors ligne, ingestion, récepteur
//!    persistant) les relit et reconstruit le fichier, SHA-256 égal à la source ;
//! 3. le programme C de RÉCEPTION (bibliothèque `vorqalux_rx`, construite par l'essai) les relit
//!    aussi et publie le même fichier.

#[path = "../../testsupport/ccomp.rs"]
mod ccomp;

use std::path::{Path, PathBuf};
use std::time::Duration;

use facade::runtime::host::engine::{PixelFormat, Stage, TxEngine, Vsync};
use facade::runtime::TxPlatform;
use sha2::{Digest, Sha256};
use vorqalux_rx::ff1::{
    ff1_limits, Ff1CodeSet, Ff1Ingest, Ff1Receiver, Ff1ReceiverConfig, FrameInput,
};
use vorqalux_rx::{Receiver, RxState};

const W: u32 = 1280;
const H: u32 = 800;
const SIZE: usize = 120_000;
const STATES: usize = 160;
const SETTINGS: &str = r#"{"program":null,"code":1,"cell":2,"module":8,"render_threads":1,"initial_counter":4294967000}"#;

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn source() -> Vec<u8> {
    let mut s = 0xC0FF_EE11_u64;
    (0..SIZE)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 24) as u8
        })
        .collect()
}

fn link_libs(dll: &Path, implib: Option<PathBuf>) -> Vec<PathBuf> {
    match implib {
        Some(i) => vec![i],
        None => vec![dll.to_path_buf()],
    }
}

/// États montrés par le moteur appelé en Rust, mêmes réglages et même boucle que l'exemple C.
fn rust_states(data: &[u8]) -> Vec<String> {
    let e = TxEngine::new(TxPlatform::PORTABLE);
    e.prepare_bytes("source.bin", data.to_vec()).unwrap();
    let screen = format!(r#"{{"width":{W},"height":{H},"refresh_hz":120.0}}"#);
    e.start(SETTINGS, &screen, None).unwrap();
    let mut pending = vec![0u8; (W * H) as usize];
    let mut out = Vec::new();
    let mut staged = false;
    let mut t = 1_000_000_000u64;
    while out.len() < STATES {
        if !staged {
            match e
                .stage(
                    &mut pending,
                    PixelFormat::Luma8,
                    Some(Duration::from_secs(60)),
                )
                .unwrap()
            {
                Stage::Staged(_) => staged = e.commit().unwrap(),
                s => panic!("{s:?}"),
            }
        }
        if e.on_vsync(t).unwrap() == Vsync::Show {
            staged = false;
            out.push(hex(&Sha256::digest(&pending)));
        }
        t += (1e9 / 120.0) as u64;
    }
    e.finish("fin").unwrap();
    out
}

/// Relit les images par le récepteur Rust ; rend le SHA-256 du fichier publié.
fn receive_in_rust(frames: &[Vec<u8>], dir: &Path) -> String {
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let store = Receiver::open(dir, ff1_limits(facade::ff1::MAX_FAST_WINDOW)).unwrap();
    let mut ing = Ff1Ingest::new(store, Ff1CodeSet::Decided);
    for (i, f) in frames.iter().enumerate() {
        let step = rx.push_frame(&FrameInput {
            index: i as u64 + 1,
            ts: Some(i as i64 * 8_333_333),
            dropped_before: 0,
            luma: f,
            width: W as usize,
            height: H as usize,
        });
        for st in &step.states {
            ing.ingest_state(st);
        }
        let r = ing.receiver_mut();
        r.set_time(i as u64 + 1);
        if let Some(m) = r.pending_manifest() {
            r.confirm(m.manifest_id).unwrap();
        }
        r.run_until_idle().unwrap();
    }
    let r = ing.receiver_mut();
    r.run_until_idle().unwrap();
    assert_eq!(r.state(), RxState::FinalVerify, "fichier incomplet");
    let published = r.finalize().unwrap();
    hex(&Sha256::digest(std::fs::read(&published.path).unwrap()))
}

#[test]
fn c_sender_states_are_received_by_rust_and_by_c() {
    if ccomp::skip_without_compiler("programme C d'exemple") {
        return;
    }
    let (dll, implib) = ccomp::build_library("vorqalux-capi-tx");
    let dir = tempfile::Builder::new()
        .prefix("vqtx-aller-retour-c-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap();
    let d = dir.path();
    let data = source();
    let want = hex(&Sha256::digest(&data));
    let file = d.join("source.bin");
    std::fs::write(&file, &data).unwrap();

    let exe = ccomp::compile(
        &[ccomp::capi_dir().join("examples/vqtx_emettre.c")],
        d,
        "vqtx_emettre",
        &link_libs(&dll, implib),
    )
    .unwrap();
    ccomp::place_library(&dll, d);
    let frames = d.join("images.vqframes");
    let journal = d.join("txlog.jsonl");
    let out = std::process::Command::new(&exe)
        .arg(&file)
        .arg(&frames)
        .args([
            "--zone",
            &format!("{W}x{H}"),
            "--hz",
            "120",
            "--etats",
            &STATES.to_string(),
        ])
        .arg("--reglages")
        .arg(SETTINGS)
        .arg("--journal")
        .arg(&journal)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    eprintln!("{stdout}{}", String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "programme C : {}", out.status);
    assert!(stdout.contains(&format!("PREPARE taille={SIZE} morceaux=1")));
    assert!(stdout.contains("TRAME 1280x800 origine=0,0 tenue=6 module=8"));
    assert!(stdout.contains(&format!("ETATS {STATES}")));
    // Ancre posée par le programme avant la première émission : le bilan le dit (R10).
    assert!(
        stdout.contains("HORLOGE \"hôte"),
        "base de l'horloge dans le bilan"
    );
    // Journal d'émission : identité de la bibliothèque C, une ligne par état montré.
    let log = std::fs::read_to_string(&journal).unwrap();
    let lines: Vec<serde_json::Value> = log
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines[0]["type"], "start");
    assert_eq!(lines.last().unwrap()["type"], "end");
    assert!(log.contains("vorqalux-capi-tx"));
    assert_eq!(
        lines.iter().filter(|l| l["type"] == "state").count(),
        STATES
    );

    // 1. Mêmes états que le moteur appelé en Rust.
    let (w, h, images) = ccomp::read_vqframes(&frames);
    assert_eq!((w, h, images.len()), (W, H, STATES));
    let c_states: Vec<String> = images.iter().map(|i| hex(&Sha256::digest(i))).collect();
    assert_eq!(
        c_states,
        rust_states(&data),
        "SHA-256 des états émis par le C et par Rust"
    );

    // 2. Réception par Rust.
    assert_eq!(receive_in_rust(&images, &d.join("rx-rust")), want);

    // 3. Réception par le programme C de réception (bibliothèque vorqalux_rx).
    let (rx_dll, rx_imp) = ccomp::build_library("vorqalux-capi-rx");
    let rx_exe = ccomp::compile(
        &[ccomp::capi_dir().join("examples/vqrx_recevoir.c")],
        d,
        "vqrx_recevoir",
        &link_libs(&rx_dll, rx_imp),
    )
    .unwrap();
    ccomp::place_library(&rx_dll, d);
    let out = std::process::Command::new(&rx_exe)
        .arg(&frames)
        .arg(d.join("rx-c"))
        .arg("--sha256")
        .arg(&want)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    eprintln!("{stdout}{}", String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "réception C : {}", out.status);
    assert!(stdout.contains(&format!("RESULTAT statut=1 taille={SIZE} sha256={want}")));
}
