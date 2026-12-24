//! Le programme va à son terme quand sa sortie est fermée en route : finalisation, bilan et code de
//! sortie. Tube dont le lecteur part, sur tout système (rejeu d'un jeu enregistré, aucune caméra) ; le
//! terminal fermé, propre à Unix, est éprouvé dans `src/linux.rs`.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn dossier(nom: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("vq-webcam-rx-test-{}-{nom}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Jeu `vqlab-capture-1` de `n` images unies de 64 × 48, à 30 images par seconde.
fn jeu(d: &Path, n: usize) {
    std::fs::create_dir_all(d).unwrap();
    let lignes: String = (0..n)
        .map(|k| {
            let t = 1_000_000_000 + 33_333_333 * k as i64;
            format!("{{\"index\":{k},\"sensor_timestamp_ns\":{t},\"dropped_before\":0}}\n")
        })
        .collect();
    std::fs::write(d.join("frames.jsonl"), lignes).unwrap();
    std::fs::write(d.join("luma.raw"), vec![90u8; 64 * 48 * n]).unwrap();
    std::fs::write(
        d.join("meta.json"),
        r#"{"format":"vqlab-capture-1","width":64,"height":48,"fps_target":30}"#,
    )
    .unwrap();
}

fn lance(d: &Path, args: &[&str]) -> Child {
    Command::new(env!("CARGO_BIN_EXE_vq-webcam-rx"))
        .current_dir(d)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// Code de sortie, attendu au plus 60 s.
fn code(mut p: Child) -> Option<i32> {
    let fin = Instant::now() + Duration::from_secs(60);
    loop {
        if let Some(s) = p.try_wait().unwrap() {
            return s.code();
        }
        if Instant::now() > fin {
            let _ = p.kill();
            panic!("le programme ne se termine pas");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn une_reception_finit_et_ecrit_son_bilan_quand_sa_sortie_est_fermee() {
    let d = dossier("sortie-fermee");
    jeu(&d.join("jeu"), 60);
    let mut p = lance(&d, &["--sim", "jeu", "--store", "m", "--out", "r"]);
    let mut lu = String::new();
    BufReader::new(p.stdout.take().unwrap())
        .read_line(&mut lu)
        .unwrap();
    assert!(lu.starts_with("source : "), "{lu}");
    drop(p.stderr.take());
    // Les deux lecteurs sont partis ; la réception dure encore deux secondes.
    assert_eq!(code(p), Some(3), "arrêt sans fichier complet");
    let bilan = std::fs::read_to_string(d.join("r/bilan-vq-webcam-rx.json")).unwrap();
    let j: serde_json::Value = serde_json::from_str(&bilan).unwrap();
    assert_eq!(j["capture"]["images_recues"], 60);
    assert!(j["session_finale"]["status"].is_string(), "{bilan}");
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn les_autres_commandes_gardent_leur_code_quand_la_sortie_est_fermee() {
    let d = dossier("sortie-fermee-commandes");
    jeu(&d.join("jeu"), 30);
    for (args, attendu) in [
        (&["--probe", "--sim", "jeu", "--seconds", "0.5"][..], 0),
        (&["--probe", "--sim", "absent"], 1),
        (&["--option-inconnue"], 2),
        (&["--help"], 2),
    ] {
        let mut p = lance(&d, args);
        drop((p.stdout.take(), p.stderr.take()));
        assert_eq!(code(p), Some(attendu), "{args:?}");
    }
    std::fs::remove_dir_all(&d).unwrap();
}
