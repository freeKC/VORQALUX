//! T07 (DOSSIER §12) : reprise après arrêt brutal du PROCESSUS récepteur à ~15/60/95 %.
//!
//! Le binaire `vorqalux-lab logical` est lancé en sous-processus avec `--kill-at P` : il appelle
//! `std::process::abort()` dès que P % des chunks sont vérifiés (aucun destructeur, aucune
//! fermeture propre du magasin). Un second cas tue le processus de l'extérieur
//! (`Child::kill`, TerminateProcess sous Windows) au milieu du transfert. La relance, avec un
//! autre offset de départ et une autre graine de pertes (l'émetteur a continué sa diffusion),
//! doit retrouver tous les chunks vérifiés avant l'arrêt et produire un fichier final de
//! SHA-256 identique à la source.
//!
//! Résultats de simulation logique (aucun canal optique).

mod common;

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};

use common::{bin, random_file, run, run_json, s, temp_dir};

/// 20 chunks : la granularité 5 % permet de viser 15/60/95 %.
const LEN: u64 = 20 * 262_144 - 1234;

/// Lance jusqu'à l'arrêt brutal ; rend le nombre de chunks vérifiés annoncé avant l'abort.
fn run_until_abort(file: &Path, store: &Path, pct: u32, loss: &str) -> u32 {
    let out = run(&[
        "logical",
        &s(file),
        "--store",
        &s(store),
        "--loss",
        loss,
        "--kill-at",
        &pct.to_string(),
        "--seed",
        "11",
        "--progress",
        "0",
    ]);
    assert!(
        !out.status.success(),
        "le processus devait s'arrêter brutalement ; stdout : {}",
        String::from_utf8_lossy(&out.stdout)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let line = stdout
        .lines()
        .find(|l| l.contains("--kill-at atteint"))
        .unwrap_or_else(|| panic!("pas de ligne d'arrêt : {stdout}"));
    // « … atteint : V/C chunks vérifiés … »
    let frac = line
        .split(" : ")
        .nth(1)
        .and_then(|t| t.split_whitespace().next())
        .expect("fraction");
    frac.split('/').next().unwrap().parse().expect("nombre")
}

fn resume(file: &Path, store: &Path, loss: &str, offset: &str) -> serde_json::Value {
    run_json(
        &[
            "logical",
            &s(file),
            "--store",
            &s(store),
            "--loss",
            loss,
            "--start-offset",
            offset,
            "--seed",
            "29",
            "--progress",
            "0",
            "--json",
        ],
        0,
    )
}

fn case(pct: u32, loss: &str) {
    let dir = temp_dir(&format!("t07-{pct}"));
    let file = dir.join("reprise.bin");
    let sha = random_file(&file, LEN, 0x7007 + u64::from(pct));
    let store = dir.join("store");
    let before = run_until_abort(&file, &store, pct, loss);
    let target = (f64::from(pct) / 100.0 * 20.0).ceil() as u32;
    assert!(before >= target, "{before} < {target}");
    assert!(before < 20, "arrêt avant la fin");
    // Aucun fichier final ne doit exister après l'arrêt.
    let sessions = store.join("sessions");
    for e in std::fs::read_dir(&sessions).unwrap() {
        assert!(!e.unwrap().path().join("final").exists());
    }
    let r = resume(&file, &store, loss, "70001");
    println!(
        "[simulation logique] T07 arrêt à {pct} % : {before}/20 chunks vérifiés avant abort, {} conservés à la relance, {} slots/voie après relance, statut {}",
        r["verified_at_resume"], r["slots_per_lane"], r["status"]
    );
    assert_eq!(r["resumed"], true);
    let kept = r["verified_at_resume"].as_u64().unwrap() as u32;
    assert!(
        kept >= before,
        "chunks vérifiés perdus : {before} avant l'arrêt, {kept} après"
    );
    assert_eq!(r["status"], "PASS");
    assert_eq!(r["final_file"]["sha256"], sha.as_str());
    assert_eq!(r["source_sha256"], sha.as_str());
    check_resumed_rate(&r);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Le débit logique d'une relance ne compte que les octets vérifiés par la relance : les
/// chunks conservés de la reprise n'ont pas été transportés.
fn check_resumed_rate(r: &serde_json::Value) {
    let size = r["file_size"].as_f64().unwrap();
    let kept = r["verified_bytes_at_resume"]
        .as_f64()
        .expect("octets conservés");
    assert!(kept > 0.0, "{r}");
    let secs = r["transfer_seconds"].as_f64().unwrap();
    let rate = r["logical_bytes_per_s"].as_f64().expect("débit mesuré");
    assert!(
        rate <= (size - kept) / secs * 1.01,
        "débit {rate} > ({size} - {kept}) / {secs} : chunks conservés comptés comme transportés"
    );
    assert!(rate > 0.0);
}

#[test]
fn t07_abort_at_15_percent() {
    case(15, "0");
}

#[test]
fn t07_abort_at_60_percent() {
    case(60, "0");
}

#[test]
fn t07_abort_at_95_percent() {
    case(95, "0");
}

/// Arrêt externe (TerminateProcess) pendant le transfert, repéré par la progression publiée.
#[test]
fn t07_external_kill_mid_transfer() {
    let dir = temp_dir("t07-kill");
    let file = dir.join("reprise.bin");
    let sha = random_file(&file, LEN, 0x7077);
    let store = dir.join("store");
    let mut child = Command::new(bin())
        .args([
            "logical",
            &s(&file),
            "--store",
            &s(&store),
            "--progress",
            "0.05",
            "--seed",
            "3",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("lancement");
    let stdout = child.stdout.take().unwrap();
    let mut seen = 0u32;
    for line in BufReader::new(stdout).lines() {
        let line = line.unwrap();
        // « … slot N/voie : V/C chunks vérifiés … »
        if let Some(v) = line
            .split(" : ")
            .nth(1)
            .and_then(|t| t.split('/').next())
            .and_then(|v| v.trim().parse::<u32>().ok())
        {
            seen = v;
            if v >= 8 {
                child.kill().expect("kill");
                break;
            }
        }
    }
    let status = child.wait().unwrap();
    if status.success() {
        // Transfert terminé avant la première ligne de progression exploitable : le cas
        // d'arrêt brutal est couvert par --kill-at ci-dessus ; on le signale.
        println!(
            "[simulation logique] transfert terminé avant l'arrêt externe ({seen} chunks vus)"
        );
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    let r = resume(&file, &store, "0.0", "123");
    println!(
        "[simulation logique] T07 arrêt externe après {seen}/20 chunks annoncés : {} conservés, statut {}",
        r["verified_at_resume"], r["status"]
    );
    assert!(r["verified_at_resume"].as_u64().unwrap() as u32 >= seen);
    assert_eq!(r["status"], "PASS");
    assert_eq!(r["final_file"]["sha256"], sha.as_str());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Même scénario avec 10 % de pertes de paquets (décodage RaptorQ réel à chaque bloc) ; lent en
/// profil de test à cause des assertions de débogage de la crate raptorq :
/// `cargo test -p vorqalux-lab --release --test t07_resume -- --ignored --nocapture`
#[test]
#[ignore = "lent hors release : cargo test -p vorqalux-lab --release --test t07_resume -- --ignored --nocapture"]
fn t07_with_10_percent_loss() {
    for pct in [15, 60, 95] {
        case(pct, "0.1");
    }
}
