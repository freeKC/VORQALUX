//! Tests de la ligne de commande, SANS fenêtre plein écran : `displays` (inventaire seul),
//! `verify` (rendu GPU hors écran) et refus des arguments invalides. `play` et `selftest`
//! ouvrent une fenêtre et ne sont pas lancés ici.

use std::process::Command;

fn exe() -> Command {
    Command::new(env!("CARGO_BIN_EXE_lab-tx"))
}

fn campaign_dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("lab-tx-cli-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn displays_json_lists_at_least_one_screen() {
    let out = exe().args(["displays", "--json"]).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let list = v.as_array().unwrap();
    assert!(!list.is_empty());
    for d in list {
        assert!(d["width"].as_u64().unwrap() > 0);
        assert!(d["gdi_name"].as_str().unwrap().starts_with("\\\\.\\"));
    }
}

#[test]
fn verify_small_campaign_is_exact() {
    let dir = campaign_dir("verify");
    let path = dir.join("c.json");
    std::fs::write(
        &path,
        r#"{"format":"vqlab-campaign-1","name":"cli","seed":5,"conditions":[
          {"label":"b1","modulation":"binary","cell_px":1,"hold":1,"duration_s":0.02},
          {"label":"rgb2","modulation":"pam","levels":4,"channels":"rgb","cell_px":2,"hold":1,"duration_s":0.02},
          {"label":"damier","modulation":"checker","cell_px":3,"hold":1,"duration_s":0.02}
        ]}"#,
    )
    .unwrap();
    let report = dir.join("verify.json");
    let out = exe()
        .args(["verify"])
        .arg(&path)
        .args([
            "--screen",
            "1280x720",
            "--states",
            "2",
            "--adapter",
            "0",
            "--report",
        ])
        .arg(&report)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("identique octet pour octet"), "{stdout}");
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&report).unwrap()).unwrap();
    let runs = v["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 2); // Bgra8Unorm et Rgba8Unorm
    for r in runs {
        assert_eq!(r["mismatches"], 0);
        assert_eq!(r["conditions"].as_array().unwrap().len(), 3);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn invalid_arguments_are_refused() {
    let out = exe().args(["verify", "absent.json"]).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("absent.json"));
    let out = exe().args(["play"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2)); // argument manquant (clap)
    let dir = campaign_dir("invalid");
    let path = dir.join("bad.json");
    std::fs::write(
        &path,
        r#"{"format":"vqlab-campaign-1","name":"x","seed":1,"conditions":[
          {"label":"a","modulation":"binary","cell_px":1,"hold":1,"duration_s":0.1}]}"#,
    )
    .unwrap();
    let out = exe()
        .arg("verify")
        .arg(&path)
        .args(["--conditions", "inconnue"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("inconnue"));
    let _ = std::fs::remove_dir_all(&dir);
}
