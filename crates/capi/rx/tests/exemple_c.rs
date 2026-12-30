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

#[path = "../../testsupport/corpus_n3.rs"]
mod corpus_n3;

use std::path::{Path, PathBuf};

use corpus_n3::{hex, receive_in_rust};
use sha2::{Digest, Sha256};

const SIZE: usize = 100_000;

fn source() -> Vec<u8> {
    corpus_n3::source(SIZE)
}

/// Images de l'essai : jusqu'au fichier complet pour le récepteur hors ligne (n états), puis 2·n
/// de plus (l'accord manuel arrive après le début). Rend le nombre total d'images.
fn emit_frames(data: &[u8], out: &Path, rx_dir: &Path) -> u64 {
    corpus_n3::emit_frames("source.bin", data, out, rx_dir, |n| 3 * n, |_, _| true)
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
/// --oui), elle reprend et le fichier est publié. ABI 3.5 : avec --reprise-auto, elle reprend sans
/// accord dans un NOUVEAU processus ; un magasin qui n'a rien accepté est seulement interrogé.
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
    let run_in = |store: &Path, args: &[&str]| {
        let out = std::process::Command::new(&exe)
            .arg(&frames)
            .arg(store)
            .args(args)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        eprintln!("{args:?} -> {:?}\n{text}", out.status.code());
        (out.status.code(), text)
    };
    let run = |args: &[&str]| run_in(&store, args);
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
    // 4. Reprise automatique : même magasin, autre processus, ni offre ni accord ; ailleurs, offre.
    let copy = d.join("magasin-auto");
    for (p, _) in &before {
        let to = copy.join(p);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(store.join(p), to).unwrap();
    }
    let (code, text) = run_in(&copy, &["--reprise-auto"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(
        !text.contains("OFFRE") && !text.contains("ACCORD"),
        "{text}"
    );
    assert!(text.contains(&format!("RESULTAT statut=1 taille=100000 sha256={want}")));
    let (code, text) = run_in(&d.join("magasin-neuf"), &["--reprise-auto"]);
    assert_eq!(code, Some(1));
    assert!(
        text.contains("reprise=0") && !text.contains("ACCORD"),
        "{text}"
    );
    // 5. SHA-256 attendu : la session reprend et le fichier est publié.
    let (code, text) = run(&["--sha256", &want]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains(&format!("RESULTAT statut=1 taille=100000 sha256={want}")));
}
