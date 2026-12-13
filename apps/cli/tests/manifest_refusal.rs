//! Manifeste refusé par le récepteur (taille au-delà de la limite) : `vorqalux-lab logical` doit
//! s'arrêter avec un statut et un code explicites au lieu de faire tourner le carrousel sans
//! fin. Chaque lancement est surveillé par un délai de garde : un dépassement est un échec.
//!
//! Résultats de simulation logique (aucun canal optique).

mod common;

use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use common::{bin, random_file, s, temp_dir};

/// Lance `vorqalux-lab args…` ; tue le processus et échoue s'il dépasse `limit`.
fn run_with_watchdog(args: &[&str], limit: Duration) -> Output {
    let mut child = Command::new(bin())
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("lancement du binaire vorqalux-lab");
    let t = Instant::now();
    loop {
        if child.try_wait().expect("attente").is_some() {
            return child.wait_with_output().expect("sortie");
        }
        if t.elapsed() > limit {
            let _ = child.kill();
            let out = child.wait_with_output().expect("sortie");
            panic!(
                "vorqalux-lab {args:?} toujours en cours après {limit:?} : le run ne s'arrête pas\n\
                 --- stderr ---\n{}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn check_refused(out: &Output, trace: &std::path::Path) -> serde_json::Value {
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(4),
        "code de sortie\n--- stdout ---\n{stdout}\n--- stderr ---\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let r: serde_json::Value = serde_json::from_str(&stdout).expect("rapport JSON");
    assert_eq!(r["status"], "REFUSED", "{r}");
    assert!(r["final_file"].is_null());
    assert_eq!(r["verified_chunks"], 0);
    assert!(r["rx"]["manifests_too_large"].as_u64().unwrap() >= 1);
    let reason = r["blocked_reason"].as_str().expect("motif du refus");
    assert!(reason.contains("manifeste refusé"), "{reason}");
    assert!(reason.contains("limite"), "{reason}");
    // La trace se termine par un événement `fail` portant le même motif, pas un budget épuisé.
    let text = std::fs::read_to_string(trace).expect("trace");
    let last: serde_json::Value =
        serde_json::from_str(text.lines().last().expect("trace vide")).expect("ligne JSON");
    assert_eq!(last["event"], "fail");
    let traced = last["reason"].as_str().unwrap();
    assert!(traced.contains("manifeste refusé"), "{traced}");
    assert!(!traced.contains("budget"), "{traced}");
    r
}

/// Fichier de 300 000 octets, limite du récepteur abaissée à 100 000 octets, sans
/// `--max-slots` : le refus du manifeste doit terminer le run.
#[test]
fn logical_stops_when_manifest_is_too_large() {
    let dir = temp_dir("refus-taille");
    let file = dir.join("src.bin");
    random_file(&file, 300_000, 41);
    let store = dir.join("store");
    let trace = dir.join("t.jsonl");
    let out = run_with_watchdog(
        &[
            "logical",
            &s(&file),
            "--store",
            &s(&store),
            "--max-file-size",
            "100000",
            "--trace",
            &s(&trace),
            "--progress",
            "0",
            "--json",
        ],
        Duration::from_secs(120),
    );
    let r = check_refused(&out, &trace);
    assert_eq!(r["rx"]["sessions_created"], 0);
    // Le refus est constaté au premier manifeste complet : bien avant un cycle.
    assert!(r["slots_per_lane"].as_u64().unwrap() < r["cycle_slots"].as_u64().unwrap());
    assert_eq!(r["logical_bytes_per_s"], 0.0, "aucun octet vérifié : {r}");
    // Aucun répertoire de session créé.
    let sessions = std::fs::read_dir(store.join("sessions"))
        .map(|d| d.count())
        .unwrap_or(0);
    assert_eq!(sessions, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Cas réel signalé : fichier creux de 100 Gio + 1 octet (C = 409 601), limite par défaut.
/// La préparation lit 100 Gio de zéros (environ 1 min en release) ; aucun bloc n'est alloué
/// sur le disque grâce à l'attribut « creux » de NTFS.
/// `cargo test -p vorqalux-lab --release --test manifest_refusal -- --ignored --nocapture`
#[test]
#[ignore = "lit 100 Gio : cargo test -p vorqalux-lab --release --test manifest_refusal -- --ignored --nocapture"]
fn logical_stops_on_sparse_100_gib_plus_one() {
    let dir = temp_dir("refus-100g");
    let file = dir.join("big.bin");
    std::fs::File::create(&file).expect("création");
    if cfg!(windows) {
        let st = Command::new("fsutil")
            .args(["sparse", "setflag", &s(&file)])
            .status()
            .expect("fsutil");
        assert!(st.success(), "fsutil sparse setflag a échoué");
    }
    let f = std::fs::OpenOptions::new()
        .write(true)
        .open(&file)
        .expect("ouverture");
    f.set_len(100 * (1u64 << 30) + 1).expect("set_len");
    drop(f);
    let trace = dir.join("t.jsonl");
    let t = Instant::now();
    let out = run_with_watchdog(
        &[
            "logical",
            &s(&file),
            "--store",
            &s(&dir.join("store")),
            "--trace",
            &s(&trace),
            "--progress",
            "0",
            "--json",
        ],
        Duration::from_secs(900),
    );
    let r = check_refused(&out, &trace);
    println!(
        "[simulation logique] 100 Gio + 1 : statut {}, motif « {} », {} slots/voie, préparation {:.1} s, durée totale {:.1} s",
        r["status"],
        r["blocked_reason"].as_str().unwrap_or("?"),
        r["slots_per_lane"],
        r["prepare_seconds"].as_f64().unwrap_or(f64::NAN),
        t.elapsed().as_secs_f64()
    );
    assert_eq!(r["chunk_count"], 409_601);
    let _ = std::fs::remove_dir_all(&dir);
}
