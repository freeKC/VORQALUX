//! ABI 3.1 : `vqrx_classify_delivered` appelée par un programme C (`testsupport/c/classer_rx.c`)
//! compilé avec `vorqalux.h`, en C et en C++, et lié à la bibliothèque construite. Il rejoue les
//! mêmes cas que l'essai Rust de la règle du contenu livré (ADR 0019 : vecteurs écrits à la main
//! et corpus engendré, `crates/rx/tests/contenu_livre/`) : chaque réponse est, à l'octet, le JSON
//! de la fonction Rust du cœur (`classify_delivered(…).to_json()`) et le sens attendu par le cas.
//! TEST sur PC.

#[path = "../../testsupport/ccomp.rs"]
mod ccomp;
#[path = "../../testsupport/contenu_livre.rs"]
mod contenu_livre;

use std::io::Write;
use std::path::PathBuf;

#[test]
fn a_c_program_replays_the_rust_cases_of_the_delivered_content_rule() {
    if ccomp::skip_without_compiler("cas du contenu livré rejoués en C") {
        return;
    }
    let cases = contenu_livre::all_cases();
    assert!(cases.len() >= 124 + 400, "{} cas", cases.len());
    let (dll, implib) = ccomp::build_library("vorqalux-capi-rx");
    let libs: Vec<PathBuf> = match implib {
        Some(i) => vec![i],
        None => vec![dll.clone()],
    };
    let dir = tempfile::Builder::new()
        .prefix("vqrx-contenu-livre-c-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap();
    let d = dir.path();
    ccomp::place_library(&dll, d);
    let input = d.join("cas.bin");
    {
        let mut f = std::io::BufWriter::new(std::fs::File::create(&input).unwrap());
        for c in &cases {
            f.write_all(&(c.name.len() as u32).to_le_bytes()).unwrap();
            f.write_all(c.name.as_bytes()).unwrap();
            f.write_all(&(c.bytes.len() as u32).to_le_bytes()).unwrap();
            f.write_all(&c.bytes).unwrap();
        }
        f.flush().unwrap();
    }
    let src = ccomp::capi_dir().join("testsupport/c/classer_rx.c");
    for cpp in [false, true] {
        let name = if cpp { "classer_cpp" } else { "classer_c" };
        let exe = ccomp::compile_as(std::slice::from_ref(&src), d, name, &libs, cpp)
            .unwrap_or_else(|e| panic!("{e}"));
        let output = d.join(format!("{name}.txt"));
        let out = std::process::Command::new(&exe)
            .arg(&input)
            .arg(&output)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success() && stdout.contains(&format!("CAS {}", cases.len())),
            "{name} : {}\n{stdout}{}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8(std::fs::read(&output).unwrap()).unwrap();
        let lines: Vec<&str> = text.split_terminator('\n').collect();
        assert_eq!(lines.len(), cases.len(), "{name} : une ligne par cas");
        let mut bad = Vec::new();
        for (c, got) in cases.iter().zip(&lines) {
            let rust = vorqalux_rx_facade(&c.name, &c.bytes);
            if *got != rust {
                bad.push(format!("{} ({name}) : C {got} ; Rust {rust}", c.id));
            }
            bad.extend(contenu_livre::mismatch(c, got));
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
        eprintln!("{name} : {} cas identiques à la fonction Rust", lines.len());
    }
}

/// Réponse de la fonction Rust du cœur, par la façade (même règle, sans seconde implémentation).
fn vorqalux_rx_facade(name: &str, bytes: &[u8]) -> String {
    facade::delivered::classify_delivered(name, bytes).to_json()
}
