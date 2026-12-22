//! T09 (DOSSIER §12) : gros fichier LOGIQUE de bout en bout, sans lecture intégrale en RAM.
//!
//! Source pseudo-aléatoire (SplitMix64 seedé) générée en flux dans `VQ_WORK_DIR`, sinon
//! `VQ_TEST_TMP`, sinon le dossier de construction (`CARGO_TARGET_TMPDIR`), jamais le dossier
//! temporaire du système (souvent en mémoire hors Windows) ; vide = absente, relative = échec
//! (`crates/testsupport/dossier_essais.rs`) ; `D:/dev/VORQALUX/work` sur le poste avec
//! `tools/env.sh`. Transmise par `vorqalux-lab logical` (binaire en sous-processus) avec 10 %
//! de pertes de paquets indépendantes, puis supprimée. Le test vérifie le SHA-256 final (relu
//! par la CLI) contre celui calculé pendant la génération, relève le pic de RSS mesuré par le
//! binaire et le débit, et écrit `research/reports/T09_logical_<N>GiB.md`.
//!
//! Commande exacte (1 Gio) :
//! `cargo test -p vorqalux-lab --release --test t09_volume -- --ignored --nocapture`
//! 10 Gio : `VQ_T09_GIB=10 cargo test -p vorqalux-lab --release --test t09_volume -- --ignored --nocapture`

mod common;
#[path = "../../../crates/testsupport/dossier_essais.rs"]
mod dossier_essais;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Instant;

use common::{random_file, repo_root, run_json, s};

fn work_dir() -> PathBuf {
    dossier_essais::dossier_de_volume("VQ_WORK_DIR", Path::new(env!("CARGO_TARGET_TMPDIR")))
        .join(format!("t09-{}", std::process::id()))
}

#[test]
#[ignore = "volume (≥ 1 Gio sur disque, plusieurs minutes) : cargo test -p vorqalux-lab --release --test t09_volume -- --ignored --nocapture"]
fn t09_logical_volume_with_10_percent_loss() {
    let gib: u64 = std::env::var("VQ_T09_GIB")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    let size = gib << 30;
    let work = work_dir();
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).expect("répertoire de travail");
    let file = work.join(format!("source_{gib}GiB.bin"));
    let store = work.join("store");
    let trace = work.join("trace.jsonl");

    let t = Instant::now();
    let sha = random_file(&file, size, 0x7009_0000 + gib);
    let gen_s = t.elapsed().as_secs_f64();
    println!("[simulation logique] source de {size} octets générée en {gen_s:.1} s, SHA-256 {sha}");

    let t = Instant::now();
    let r = run_json(
        &[
            "logical",
            &s(&file),
            "--store",
            &s(&store),
            "--loss",
            "0.1",
            "--lanes",
            "b",
            "--seed",
            "9",
            "--workers",
            "0",
            "--measure-rss",
            "--trace",
            &s(&trace),
            "--progress",
            "30",
            "--json",
        ],
        0,
    );
    let wall = t.elapsed().as_secs_f64();
    let trace_lines = std::fs::read_to_string(&trace)
        .map(|t| t.lines().count())
        .unwrap_or(0);
    // Nettoyage avant les assertions : ne jamais laisser des dizaines de Go sur le disque.
    let _ = std::fs::remove_dir_all(&work);

    assert_eq!(r["status"], "PASS", "{r}");
    assert_eq!(r["sha_match"], true);
    assert_eq!(r["final_file"]["sha256"], sha.as_str());
    assert_eq!(r["source_sha256"], sha.as_str());
    assert_eq!(r["file_size"].as_u64(), Some(size));

    let rss = r["peak_rss_bytes"].as_u64();
    let rss_txt = rss.map_or("non mesuré".to_string(), |v| {
        format!("{v} octets ({:.1} Mio)", v as f64 / 1_048_576.0)
    });
    let rate = r["logical_bytes_per_s"].as_f64().unwrap_or(0.0);
    let mut md = String::new();
    let _ = writeln!(md, "# T09 - {gib} Gio logique de bout en bout\n");
    let _ = writeln!(
        md,
        "**Résultat de SIMULATION LOGIQUE** (`vorqalux-lab logical`, aucun canal optique, aucun matériel). \
         La source est un flux pseudo-aléatoire seedé, généré sur disque puis supprimé.\n"
    );
    let _ = writeln!(md, "Commande exacte :\n\n```\n{}cargo test -p vorqalux-lab --release --test t09_volume -- --ignored --nocapture\n```\n",
        if gib == 1 { String::new() } else { format!("VQ_T09_GIB={gib} ") });
    let _ = writeln!(
        md,
        "Commande CLI lancée par le test : `vorqalux-lab logical source_{gib}GiB.bin --store store --loss 0.1 \
         --lanes b --seed 9 --workers 0 --measure-rss --trace trace.jsonl --progress 30 --json`\n"
    );
    let _ = writeln!(md, "| Mesure | Valeur |\n|---|---|");
    let _ = writeln!(md, "| Taille | {size} octets ({gib} Gio) |");
    let _ = writeln!(
        md,
        "| C / K / R | {} / {} / {} |",
        r["chunk_count"], r["k"], r["r"]
    );
    let _ = writeln!(md, "| Pertes | 10 % indépendantes par paquet (graine 9) |");
    let _ = writeln!(md, "| Voie | B seule |");
    let _ = writeln!(md, "| SHA-256 attendu (généré en flux) | `{sha}` |");
    let _ = writeln!(
        md,
        "| SHA-256 du fichier final relu | `{}` |",
        r["final_file"]["sha256"].as_str().unwrap_or("?")
    );
    let _ = writeln!(md, "| Statut | {} |", r["status"].as_str().unwrap_or("?"));
    let _ = writeln!(
        md,
        "| Slots de B jusqu'à la fin | {} ({:.2} cycles de {} slots) |",
        r["slots_per_lane"],
        r["slots_per_lane"].as_f64().unwrap_or(0.0) / r["cycle_slots"].as_f64().unwrap_or(1.0),
        r["cycle_slots"]
    );
    let _ = writeln!(
        md,
        "| Paquets émis / perdus | {} / {} |",
        r["packets_sent"], r["packets_lost"]
    );
    let _ = writeln!(
        md,
        "| Symboles uniques / doublons (RX) | {} / {} |",
        r["rx"]["symbols_unique"], r["rx"]["symbols_duplicate"]
    );
    let _ = writeln!(
        md,
        "| Décodages réussis / échecs FEC / échecs Merkle | {} / {} / {} |",
        r["rx"]["decode_successes"], r["rx"]["decode_fec_failures"], r["rx"]["merkle_failures"]
    );
    let _ = writeln!(md, "| Génération de la source | {gen_s:.1} s |");
    let _ = writeln!(
        md,
        "| Préparation TX (SHA-256 + Merkle) | {:.1} s |",
        r["prepare_seconds"].as_f64().unwrap_or(0.0)
    );
    let _ = writeln!(
        md,
        "| Transport logique (TX → pertes → RX → finalisation) | {:.1} s |",
        r["transfer_seconds"].as_f64().unwrap_or(0.0)
    );
    let _ = writeln!(
        md,
        "| Débit de la simulation logique | {:.1} Mio/s ({rate:.0} octets/s) |",
        rate / 1_048_576.0
    );
    let _ = writeln!(md, "| Durée murale du processus | {wall:.1} s |");
    let _ = writeln!(md, "| Pic de RSS du processus | {rss_txt} |");
    let _ = writeln!(
        md,
        "| Méthode RSS | {} |",
        r["rss_method"].as_str().unwrap_or("?")
    );
    let _ = writeln!(md, "| Lignes de trace JSONL | {trace_lines} |");
    let _ = writeln!(
        md,
        "\nLe débit est celui de la simulation logique sur la machine de développement (émission, \
         récepteur, fsync), pas un débit optique. Le pic de RSS couvre tout le processus \
         (émetteur et récepteur dans le même processus), lu en fin d'exécution : l'émetteur garde \
         l'arbre Merkle (64 octets par chunk), le récepteur 12 octets d'état par chunk et des \
         structures LRU bornées ; aucun des deux ne charge le fichier en RAM.\n"
    );
    let path = repo_root()
        .join("research")
        .join("reports")
        .join(format!("T09_logical_{gib}GiB.md"));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, md).expect("rapport");
    println!(
        "[simulation logique] {gib} Gio : PASS, {wall:.1} s, RSS {rss_txt}, rapport {}",
        path.display()
    );
    if let Some(v) = rss {
        // Borne large : l'objectif est l'absence de croissance avec la taille du fichier.
        assert!(v < 1 << 30, "RSS {v} octets");
    }
}
