//! Croisement des liaisons (N3), côtés Rust et C : le corpus commun est joué par la session Rust
//! de la façade et par le programme C d'exemple lié à `vorqalux_rx` ; chacun compare ses
//! empreintes de décodage à la référence figée `crates/capi/testsupport/corpus_n3.txt`. Les mêmes
//! images et la même référence servent au SDK Kotlin (`CorpusN3Test.kt`) et au module WebAssembly
//! (`tools/web_rx.mjs corpus`). TEST sur PC.

#[path = "../../testsupport/ccomp.rs"]
mod ccomp;
#[path = "../../testsupport/corpus_n3.rs"]
mod corpus_n3;

use corpus_n3::{fingerprint_lines, generate, hex, play_in_rust, reference_of, source, CASES};
use sha2::{Digest, Sha256};

fn tempdir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("vqrx-corpus-n3-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap()
}

#[test]
fn rust_matches_the_reference() {
    let dir = tempdir();
    for case in &CASES {
        generate(case, dir.path());
        assert_eq!(
            play_in_rust(case, dir.path()),
            reference_of(case),
            "{} : Rust (à gauche) contre la référence",
            case.id
        );
    }
}

#[test]
fn c_matches_the_reference() {
    if ccomp::skip_without_compiler("corpus commun par le programme C") {
        return;
    }
    let (dll, implib) = ccomp::build_library("vorqalux-capi-rx");
    let dir = tempdir();
    let d = dir.path();
    let exe = ccomp::compile(
        &[ccomp::capi_dir().join("examples/vqrx_recevoir.c")],
        d,
        "vqrx_recevoir",
        &[implib.unwrap_or_else(|| dll.clone())],
    )
    .unwrap();
    ccomp::place_library(&dll, d);
    for case in &CASES {
        let id = case.id;
        let frames = generate(case, d);
        let bilan = d.join(format!("{id}.json"));
        let out = std::process::Command::new(&exe)
            .arg(&frames)
            .arg(d.join(format!("magasin-{id}")))
            .arg("--oui")
            .arg("--json")
            .arg(&bilan)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        eprintln!("{stdout}{}", String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success(), "{id} : programme C : {}", out.status);
        let result: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&bilan).unwrap()).unwrap();
        assert_eq!(result["status"], "PASS");
        let received = std::fs::read(result["final_file"]["path"].as_str().unwrap()).unwrap();
        assert!(received == source(case.size), "{id} : fichier reçu");
        // Mêmes lignes que la référence, sauf `cumul_par_image` (décodage image par image, que le
        // programme C ne relève pas).
        let images = std::fs::read(&frames).unwrap();
        let n = &result["snapshot"]["frames"]["accepted"];
        let found = format!(
            "images {n}\nimages_sha256 {}\nnom {}\ntaille {}\nsha256 {}\n{}",
            hex(&Sha256::digest(&images)),
            result["final_file"]["safe_name"].as_str().unwrap(),
            received.len(),
            hex(&Sha256::digest(&received)),
            fingerprint_lines(&result),
        );
        let want: String = reference_of(case)
            .lines()
            .filter_map(|l| l.strip_prefix(&format!("{id}.")))
            .filter(|l| !l.starts_with("cumul_par_image "))
            .map(|l| format!("{l}\n"))
            .collect();
        assert_eq!(found, want, "{id} : C (à gauche) contre la référence");
    }
}
