//! Tests de `ff1-labreplay ff1-run` (diagnostic référencé d'une rafale FF1), SIMULATION en petit
//! format (écran 1280 × 800, M = 8) : les rafales sont fabriquées par le VRAI émetteur hors
//! écran (`vorqalux send --profile fast --offscreen … --store raw`, aucune fenêtre) puis
//! filmées soit par une caméra IDENTITÉ (les images de l'émetteur elles-mêmes, deux images par
//! état à 30 i/s), soit par la caméra synthétique du produit (`vorqalux-lab fast-synth --emitted`).
//! Aucune trame n'est filmée par un téléphone.
//!
//! Binaires du produit exigés (`cargo build --release --offline -p vorqalux-desktop -p
//! vorqalux-lab` dans le workspace principal ; binaires `vorqalux` et `vorqalux-lab`) : dossier
//! `VQ_MAIN_BIN`, sinon
//! `<répertoire cible voisin>/main/release` (convention du dépôt : `.target/main` à côté de
//! `.target/ff1-labreplay`). Absents : le test ÉCHOUE avec un message (il ne passe jamais
//! sans avoir tourné). Les jeux sont écrits sous `CARGO_TARGET_TMPDIR` et supprimés à la fin
//! de chaque test, même en échec.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

/// Un test à la fois (disque et processeur).
static LOCK: Mutex<()> = Mutex::new(());

const COUNTER: u32 = 4_294_967_270;

fn main_bin(name: &str) -> PathBuf {
    let dir = std::env::var_os("VQ_MAIN_BIN").map_or_else(
        || {
            Path::new(env!("CARGO_TARGET_TMPDIR"))
                .ancestors()
                .nth(2)
                .expect("répertoire cible")
                .join("main")
                .join("release")
        },
        PathBuf::from,
    );
    let p = dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    assert!(
        p.exists(),
        "binaire du produit absent : {} (construire vorqalux et vorqalux-lab en release, ou VQ_MAIN_BIN)",
        p.display()
    );
    p
}

/// Dossier de travail supprimé à la fin (même en échec).
struct Work(PathBuf);

impl Work {
    fn new(name: &str) -> Work {
        let p = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("ff1run_{name}"));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Work(p)
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Fichier pseudo-aléatoire déterministe.
fn source(dir: &Path, name: &str, size: usize, seed: u64) -> PathBuf {
    let mut x = seed ^ 0x9E37_79B9_7F4A_7C15;
    let data: Vec<u8> = (0..size)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect();
    let p = dir.join(name);
    std::fs::write(&p, data).unwrap();
    p
}

/// Émetteur réel hors écran : `tx/` (states.jsonl, states.raw) et `tx_txlog.jsonl`.
fn emit(dir: &Path, file: &Path, code: u8, states: u32) {
    emit_at(dir, file, code, states, COUNTER);
}

/// Comme [`emit`], compteur initial `counter`.
fn emit_at(dir: &Path, file: &Path, code: u8, states: u32, counter: u32) {
    let raw_mb = (states as usize * 1280 * 800) / 1_000_000 + 2;
    let mut cmd = Command::new(main_bin("vorqalux"));
    cmd.current_dir(dir).args([
        "send",
        file.to_str().unwrap(),
        "--profile",
        "fast",
        "--code",
        &code.to_string(),
        "--module",
        "8",
        "--offscreen",
        "tx",
        "--screen",
        "1280x800",
        "--store",
        "raw",
        "--states",
        &states.to_string(),
        "--max-raw-mb",
        &raw_mb.to_string(),
        "--txlog",
        "tx_txlog.jsonl",
        "--initial-counter",
        &counter.to_string(),
    ]);
    if code >= 4 {
        cmd.arg("--experimental-codes");
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "émetteur : {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Caméra identité : chaque état de l'émetteur filmé deux fois (30 i/s, tenue 8 à 120 Hz).
fn identity_capture(dir: &Path) -> PathBuf {
    let raw = std::fs::read(dir.join("tx/states.raw")).unwrap();
    let images: Vec<&[u8]> = raw.chunks(1280 * 800).collect();
    capture_of(&dir.join("cap_id"), &images, |_| false)
}

/// Jeu `vqlab-capture-1` de caméra identité (petit format) : chaque image de `images` filmée
/// deux fois ; `mask(k)` vrai : les deux bandeaux de l'image filmée `k` sont recouverts d'un gris
/// uniforme (bandeau illisible, le reste de l'image intact).
fn capture_of(cap: &Path, images: &[&[u8]], mask: impl Fn(u64) -> bool) -> PathBuf {
    let (w, h) = (1280usize, 800usize);
    let layout = vq_fast::FrameLayout::with_module(
        w as u32,
        h as u32,
        8,
        vq_fast::HeaderPlacement::Anchored,
    )
    .expect("géométrie du petit format");
    std::fs::create_dir_all(cap).unwrap();
    let mut luma = Vec::with_capacity(2 * images.len() * w * h);
    let mut frames = String::new();
    let mut k = 0u64;
    for img in images {
        assert_eq!(img.len(), w * h);
        for _ in 0..2 {
            let start = luma.len();
            luma.extend_from_slice(img);
            if mask(k) {
                for r in &layout.header {
                    for y in r.y0..r.y1 {
                        let row = start + y as usize * w;
                        luma[row + r.x0 as usize..row + r.x1 as usize].fill(128);
                    }
                }
            }
            frames.push_str(&format!(
                "{{\"index\":{k},\"sensor_timestamp_ns\":{},\"luma_offset\":{},\"dropped_before\":0}}\n",
                k * 33_333_333,
                k * (w * h) as u64
            ));
            k += 1;
        }
    }
    std::fs::write(cap.join("luma.raw"), luma).unwrap();
    std::fs::write(cap.join("frames.jsonl"), frames).unwrap();
    std::fs::write(
        cap.join("meta.json"),
        format!(
            "{{\"format\":\"vqlab-capture-1\",\"width\":{w},\"height\":{h},\"frame_count\":{k},\"fps_target\":30.0}}"
        ),
    )
    .unwrap();
    cap.to_path_buf()
}

/// Caméra synthétique du produit sur les images de l'émetteur.
fn synth_capture(dir: &Path, seed: u64, extra: &[&str]) -> PathBuf {
    let out = Command::new(main_bin("vorqalux-lab"))
        .current_dir(dir)
        .args([
            "fast-synth",
            "--capture",
            "cap",
            "--emitted",
            "tx",
            "--emitted-txlog",
            "tx_txlog.jsonl",
            "--sensor",
            "1408x880",
            "--yaw",
            "2",
            "--pitch",
            "-1.5",
            "--seed",
            &seed.to_string(),
            "--json",
        ])
        .args(extra)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "fast-synth : {}",
        String::from_utf8_lossy(&out.stderr)
    );
    dir.join("cap")
}

fn fast_decode(dir: &Path, cap: &Path, exp: bool) -> PathBuf {
    let mut cmd = Command::new(main_bin("vorqalux-lab"));
    cmd.current_dir(dir).args([
        "fast-decode",
        "--capture",
        cap.to_str().unwrap(),
        "--out",
        "dec",
        "--progress-every",
        "0",
    ]);
    if exp {
        cmd.arg("--experimental-codes");
    }
    let out = cmd.output().unwrap();
    assert!(
        matches!(out.status.code(), Some(0 | 2)),
        "fast-decode : {:?} {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    dir.join("dec").join("rapport")
}

/// `ff1-run` ; rend (code de retour, verdict.json).
fn ff1_run(
    dir: &Path,
    out: &str,
    cap: &Path,
    file: &Path,
    extra: &[&str],
) -> (i32, serde_json::Value) {
    ff1_run_log(dir, out, cap, file, Path::new("tx_txlog.jsonl"), extra)
}

/// Comme [`ff1_run`], journal de l'émetteur `txlog`.
fn ff1_run_log(
    dir: &Path,
    out: &str,
    cap: &Path,
    file: &Path,
    txlog: &Path,
    extra: &[&str],
) -> (i32, serde_json::Value) {
    let o = Command::new(env!("CARGO_BIN_EXE_ff1-labreplay"))
        .current_dir(dir)
        .args([
            "ff1-run",
            "--capture",
            cap.to_str().unwrap(),
            "--file",
            file.to_str().unwrap(),
            "--txlog",
            txlog.to_str().unwrap(),
            "--out",
            out,
        ])
        .args(extra)
        .output()
        .unwrap();
    let code = o.status.code().unwrap_or(-1);
    let v = std::fs::read_to_string(dir.join(out).join("verdict.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| {
            panic!(
                "ff1-run sans verdict ({code}) : {}",
                String::from_utf8_lossy(&o.stderr)
            )
        });
    (code, v)
}

/// Lignes d'un CSV en dictionnaires (sans guillemets imbriqués autres que `"LDPC(n,k)"`).
fn csv(path: &Path) -> Vec<std::collections::BTreeMap<String, String>> {
    let text = std::fs::read_to_string(path).unwrap();
    let split = |l: &str| -> Vec<String> {
        let (mut out, mut cur, mut q) = (Vec::new(), String::new(), false);
        for ch in l.chars() {
            match ch {
                '"' => q = !q,
                ',' if !q => out.push(std::mem::take(&mut cur)),
                c => cur.push(c),
            }
        }
        out.push(cur);
        out
    };
    let mut lines = text.lines();
    let head = split(lines.next().unwrap());
    lines
        .filter(|l| !l.is_empty())
        .map(|l| head.iter().cloned().zip(split(l)).collect())
        .collect()
}

/// (i) caméra identité : 0 erreur dure, tous les codes (FF1 0 à 6, LDPC(16128, ·)) décodent tous
/// leurs blocs, produit = rejeu réel = rejeu coset ; puis contrôles négatifs sur le même jeu :
/// (iii) mauvais compteur initial et mauvais fichier → « référence incohérente », jamais un
/// résultat écrit.
#[test]
fn identity_camera_then_wrong_references() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let w = Work::new("identite");
    let file = source(&w.0, "source.bin", 150_000, 1);
    emit(&w.0, &file, 1, 24);
    let cap = identity_capture(&w.0);
    let (code, v) = ff1_run(
        &w.0,
        "diag",
        &cap,
        &file,
        &["--tx-states", "tx/states.jsonl", "--chain-coset"],
    );
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["verdict"], "RÉFÉRENCE COHÉRENTE");
    assert_eq!(v["ber_hard"], 0.0);
    assert!(v["states_evaluated"].as_u64().unwrap() >= 20, "{v}");
    assert_eq!(v["sha_mismatch"], 0);
    assert!(v["sha_checked"].as_u64().unwrap() >= 20);
    assert_eq!(v["agreement"]["states_disagree"], 0);
    let rows = csv(&w.0.join("diag/blocks.csv"));
    assert_eq!(rows.len(), 12, "7 codes FF1 + 5 LDPC(16128, ·)");
    for r in &rows {
        assert_eq!(r["blocks_ok"], r["blocks_displayed"], "{r:?}");
        assert_eq!(r["undetected"], "0");
    }
    for r in csv(&w.0.join("diag/ff1_blocks.csv")) {
        assert_eq!(r["blocks_ok"], r["blocks_evaluated"], "{r:?}");
    }
    // Mauvais compteur initial (option contraire au journal).
    let wrong = (COUNTER.wrapping_add(5)).to_string();
    let (code, v) = ff1_run(
        &w.0,
        "diag_cpt",
        &cap,
        &file,
        &["--initial-counter", &wrong],
    );
    assert_eq!(code, 3, "{v}");
    let verdict = v["verdict"].as_str().unwrap();
    assert!(
        verdict.starts_with("RÉFÉRENCE INCOHÉRENTE (données"),
        "{verdict}"
    );
    assert!(!w.0.join("diag_cpt/blocks.csv").exists());
    let st = csv(&w.0.join("diag_cpt/states.csv"));
    assert!(!st.is_empty());
    for r in &st {
        let ber: f64 = r["ber_dur"].parse().unwrap();
        assert!((0.4..0.6).contains(&ber), "{r:?}");
        let pil: f64 = r["ber_pilotes"].parse().unwrap();
        assert!(pil < 0.01, "pilotes lus : {r:?}");
    }
    // Mauvais fichier : refus d'emblée (identité contre le journal).
    let other = source(&w.0, "source.bin.autre", 150_000, 2);
    let (code, v) = ff1_run(&w.0, "diag_fic", &cap, &other, &[]);
    assert_eq!(code, 3, "{v}");
    assert_eq!(
        v["verdict"],
        "RÉFÉRENCE INCOHÉRENTE (identité de l'émission)"
    );
    // … et forcé : les états du jeu portent une autre étiquette, mesurés contre cette référence.
    let (code, v) = ff1_run(&w.0, "diag_fic2", &cap, &other, &["--force-reference"]);
    assert_eq!(code, 3, "{v}");
    let verdict = v["verdict"].as_str().unwrap();
    assert!(
        verdict.starts_with("RÉFÉRENCE INCOHÉRENTE (données"),
        "{verdict}"
    );
    assert!(!w.0.join("diag_fic2/blocks.csv").exists());
}

/// (ii) caméra synthétique dégradée (flou 1,3 px : ≈ 14 % d'erreur dure, quelques blocs perdus
/// au code 1) : le rejeu du code affiché concorde bloc à bloc avec le décodage du produit (dans
/// l'outil) et avec `vorqalux-lab fast-decode` (etats.csv), pertes comprises.
#[test]
fn degraded_camera_matches_the_product_block_by_block() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let w = Work::new("degrade");
    let file = source(&w.0, "source.bin", 150_000, 3);
    emit(&w.0, &file, 1, 40);
    let cap = synth_capture(&w.0, 1, &["--blur", "1.3"]);
    let rapport = fast_decode(&w.0, &cap, false);
    let (code, v) = ff1_run(
        &w.0,
        "diag",
        &cap,
        &file,
        &["--fast-decode", rapport.to_str().unwrap(), "--codes", "ff1"],
    );
    assert_eq!(code, 0, "{v}");
    let ber = v["ber_hard"].as_f64().unwrap();
    assert!(ber > 0.0, "canal dégradé attendu : {v}");
    assert!(v["agreement"]["states"].as_u64().unwrap() >= 20, "{v}");
    assert_eq!(v["agreement"]["states_disagree"], 0, "{v}");
    let fd = &v["fast_decode"];
    assert!(fd["compared"].as_u64().unwrap() >= 20, "{v}");
    assert_eq!(fd["compared"], fd["identical"], "{v}");
    // Des pertes au code affiché : la concordance porte aussi sur des blocs perdus.
    let rows = csv(&w.0.join("diag/blocks.csv"));
    let r = rows
        .iter()
        .find(|r| r["code"] == "LDPC(16576,8288)")
        .expect("code affiché");
    let (ok, disp): (u64, u64) = (
        r["blocks_ok"].parse().unwrap(),
        r["blocks_displayed"].parse().unwrap(),
    );
    assert!(ok > 0 && ok < disp, "pertes partielles attendues : {r:?}");
}

fn loss(
    rows: &[std::collections::BTreeMap<String, String>],
    key: &str,
    code: &str,
    n: &str,
    ok: &str,
) -> f64 {
    let r = rows.iter().find(|r| r[key] == code).expect("code");
    let (n, ok): (f64, f64) = (r[n].parse().unwrap(), r[ok].parse().unwrap());
    1.0 - ok / n
}

/// (iv) « Qu'aurait donné un rendement plus élevé ? » : sur le même canal synthétique (flou
/// 1,15 px, même graine de caméra), les pertes du code 3 PRÉDITES par le rejeu en coset d'une
/// rafale émise au code 1 sont comparées à celles MESURÉES par `fast-decode` sur une vraie
/// rafale émise au code 3 (petit format : ≈ 85 à 89 % de blocs perdus des deux côtés lors de la
/// mise au point) ; le code 2, loin du seuil sur ce canal, perd moins de 2 % au rejeu de la
/// rafale du code 3. Tolérance : 10 points (tirage différent des bits, mêmes images de caméra).
#[test]
fn higher_rate_replay_agrees_with_a_real_burst() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let w = Work::new("rendement");
    let (a, b) = (w.0.join("c1"), w.0.join("c3"));
    for (d, code) in [(&a, 1u8), (&b, 3u8)] {
        std::fs::create_dir_all(d).unwrap();
        let file = source(d, "source.bin", 150_000, 5);
        emit(d, &file, code, 40);
        synth_capture(d, 1, &["--blur", "1.15"]);
    }
    let rapport = fast_decode(&b, &b.join("cap"), false);
    let real3 = loss(
        &csv(&rapport.join("codes.csv")),
        "code",
        "3",
        "blocs",
        "decodes",
    );
    let (c1, v1) = ff1_run(
        &a,
        "diag",
        &a.join("cap"),
        &a.join("source.bin"),
        &["--codes", "ff1"],
    );
    assert_eq!(c1, 0, "{v1}");
    let rows1 = csv(&a.join("diag/blocks.csv"));
    let pred3 = loss(
        &rows1,
        "code",
        "LDPC(18576,12384)",
        "blocks_displayed",
        "blocks_ok",
    );
    assert!(
        (pred3 - real3).abs() < 0.10,
        "code 3 : prédit {pred3:.4} (rafale code 1), mesuré {real3:.4} (rafale code 3)"
    );
    assert!(
        real3 > 0.2 && real3 < 1.0,
        "canal choisi pour des pertes partielles : {real3}"
    );
    let (c3, v3) = ff1_run(
        &b,
        "diag",
        &b.join("cap"),
        &b.join("source.bin"),
        &["--codes", "ff1"],
    );
    assert_eq!(c3, 0, "{v3}");
    let rows3 = csv(&b.join("diag/blocks.csv"));
    // Code 2 (4/7) : loin du seuil sur ce canal (0 perte prédite par la rafale du code 1 à la
    // mise au point) ; au plus quelques blocs isolés au rejeu de la rafale du code 3 (1 sur 360
    // au premier passage de ce test).
    let pred2 = loss(
        &rows3,
        "code",
        "LDPC(18088,10336)",
        "blocks_displayed",
        "blocks_ok",
    );
    assert!(pred2 < 0.02, "code 2 : {pred2}");
    // Le rejeu du code affiché vaut la mesure du produit.
    let disp3 = loss(
        &rows3,
        "code",
        "LDPC(18576,12384)",
        "blocks_displayed",
        "blocks_ok",
    );
    assert_eq!(disp3, real3);
}

/// Journal « à l'écran » : le journal hors écran sans les empreintes par état (`sha256`), seule
/// différence de contenu entre les deux chemins de l'émetteur pour le diagnostic.
fn screen_journal(from: &Path, to: &Path) {
    let text = std::fs::read_to_string(from).unwrap();
    let mut out = String::new();
    for l in text.lines().filter(|l| !l.is_empty()) {
        let mut v: serde_json::Value = serde_json::from_str(l).unwrap();
        if v["type"] == "state" {
            v.as_object_mut().unwrap().remove("sha256");
        }
        out.push_str(&serde_json::to_string(&v).unwrap());
        out.push('\n');
    }
    std::fs::write(to, out).unwrap();
}

/// (iii bis) Référence PARTIELLEMENT fausse, constat de la relecture du lot : capture identité
/// de 60 états dont les 40 premiers viennent de l'émission A (compteur initial `COUNTER`) et les
/// 20 suivants d'une émission C du MÊME fichier (même étiquette, compteur initial `COUNTER − 20`)
/// aux compteurs `COUNTER + 40 … + 59` ; journal de A.
/// - journal à l'écran (sans empreinte) : jamais « cohérente » ni code 0 ; verdict PARTIELLEMENT
///   INCOHÉRENTE, code 6, les 20 états listés et exclus des tableaux (colonne `statut`) ;
/// - journal hors écran (empreintes) : même verdict, code 6 (les empreintes ne contrôlent que la
///   régénération contre le journal, pas ce que la caméra a filmé) ;
/// - journal d'une émission Z du même fichier sans recouvrement des compteurs : code 3
///   (compteurs filmés hors de l'émission journalisée), et non plus « aucun état évalué » (5).
#[test]
fn partial_or_foreign_reference_is_never_coherent() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let w = Work::new("partielle");
    let (a, c, z) = (w.0.join("a"), w.0.join("c"), w.0.join("z"));
    for d in [&a, &c, &z] {
        std::fs::create_dir_all(d).unwrap();
    }
    let file = source(&a, "source.bin", 150_000, 7);
    for d in [&c, &z] {
        std::fs::copy(&file, d.join("source.bin")).unwrap();
    }
    emit_at(&a, &file, 1, 60, COUNTER);
    emit_at(&c, &c.join("source.bin"), 1, 80, COUNTER.wrapping_sub(20));
    emit_at(&z, &z.join("source.bin"), 1, 20, COUNTER.wrapping_add(1000));
    let ra = std::fs::read(a.join("tx/states.raw")).unwrap();
    let rc = std::fs::read(c.join("tx/states.raw")).unwrap();
    let ia: Vec<&[u8]> = ra.chunks(1280 * 800).collect();
    let ic: Vec<&[u8]> = rc.chunks(1280 * 800).collect();
    let images: Vec<&[u8]> = ia[..40].iter().chain(&ic[60..80]).copied().collect();
    let cap = capture_of(&w.0.join("cap_mix"), &images, |_| false);
    screen_journal(&a.join("tx_txlog.jsonl"), &w.0.join("a_ecran.jsonl"));
    // Journal à l'écran de A.
    let (code, v) = ff1_run_log(
        &w.0,
        "diag_ecran",
        &cap,
        &file,
        Path::new("a_ecran.jsonl"),
        &["--codes", "ff1"],
    );
    assert_eq!(code, 6, "{v}");
    let verdict = v["verdict"].as_str().unwrap();
    assert!(
        verdict.starts_with("RÉFÉRENCE PARTIELLEMENT INCOHÉRENTE"),
        "{verdict}"
    );
    assert_eq!(v["states_incoherent"], 20, "{v}");
    assert_eq!(v["states_evaluated"], 40, "{v}");
    assert_eq!(v["sha_checked"], 0, "journal à l'écran : {v}");
    let first_c = COUNTER.wrapping_add(40);
    assert_eq!(v["incoherent_counters"][0], first_c, "{v}");
    let pr = csv(&w.0.join("diag_ecran/produit_rejeu.csv"));
    let excluded = pr
        .iter()
        .filter(|r| r["statut"] == "non_evalue_reference_incoherente")
        .count();
    assert_eq!(excluded, 20, "produit_rejeu.csv");
    // Tableaux écrits SANS les états incohérents : 40 états, aucune perte (caméra identité).
    let rows = csv(&w.0.join("diag_ecran/blocks.csv"));
    assert_eq!(rows.len(), 7, "codes FF1");
    for r in &rows {
        assert_eq!(r["states"], "40", "{r:?}");
        assert_eq!(r["blocks_ok"], r["blocks_displayed"], "{r:?}");
    }
    let summary = std::fs::read_to_string(w.0.join("diag_ecran/summary.txt")).unwrap();
    assert!(summary.contains("EXCLUS"), "{summary}");
    // Journal hors écran (empreintes par état) : les empreintes ne contrôlent que la
    // RÉGÉNÉRATION contre l'émission journalisée (A), pas la capture : toutes conformes ; seule
    // la cohérence données / pilotes démasque les 20 états de C (même verdict, code 6).
    let (code, v) = ff1_run_log(
        &w.0,
        "diag_hors",
        &cap,
        &file,
        &a.join("tx_txlog.jsonl"),
        &["--codes", "ff1"],
    );
    assert_eq!(code, 6, "{v}");
    assert_eq!(v["sha_checked"], 60, "{v}");
    assert_eq!(v["sha_mismatch"], 0, "{v}");
    assert_eq!(v["states_incoherent"], 20, "{v}");
    // Journal d'une autre émission du même fichier, compteurs sans recouvrement.
    let (code, v) = ff1_run_log(
        &w.0,
        "diag_z",
        &cap,
        &file,
        &z.join("tx_txlog.jsonl"),
        &["--codes", "affiche"],
    );
    assert_eq!(code, 3, "{v}");
    let verdict = v["verdict"].as_str().unwrap();
    assert!(
        verdict.contains("compteurs filmés hors de l'émission journalisée"),
        "{verdict}"
    );
    assert_eq!(v["states_evaluated"], 0, "{v}");
    assert!(!w.0.join("diag_z/blocks.csv").exists());
}

/// Images dont le bandeau est illisible (recouvert de gris) : l'identité vient alors de la
/// prédiction du front et des règles (`identifiee_par_precedente`). Le chemin est exercé (images
/// sans bandeau avec observation > 0) ; l'oracle d'identité ne doit rien signaler sur une caméra
/// identité (la prédiction est juste), et le rejeu reste sans erreur. Ce test N'établit PAS que
/// l'oracle se déclenche sur une identité fausse (aucun cas construit ne trompe le front).
#[test]
fn masked_banners_go_through_the_front_prediction() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let w = Work::new("bandeau");
    let file = source(&w.0, "source.bin", 150_000, 9);
    emit(&w.0, &file, 1, 24);
    let raw = std::fs::read(w.0.join("tx/states.raw")).unwrap();
    let images: Vec<&[u8]> = raw.chunks(1280 * 800).collect();
    // Seconde image filmée d'un état sur deux, à partir du quatrième état.
    let cap = capture_of(&w.0.join("cap_masque"), &images, |k| k >= 6 && k % 4 == 1);
    let (code, v) = ff1_run(
        &w.0,
        "diag",
        &cap,
        &file,
        &["--tx-states", "tx/states.jsonl", "--codes", "affiche"],
    );
    assert_eq!(code, 0, "{v}");
    let nob = v["frames_without_banner_with_obs"].as_u64().unwrap();
    assert!(nob >= 5, "images sans bandeau avec observation : {v}");
    assert_eq!(v["ber_hard"], 0.0, "{v}");
    assert_eq!(v["obs_closer_to_neighbour"], 0, "{v}");
    assert_eq!(v["obs_doubtful_identity"], 0, "{v}");
    assert_eq!(v["agreement"]["states_disagree"], 0, "{v}");
}

/// Émetteur réel hors écran d'une session à types mêlés (`--program`, révision FF1-H).
fn emit_program(dir: &Path, file: &Path, program: &str, states: u32) {
    let raw_mb = (states as usize * 1280 * 800) / 1_000_000 + 2;
    let out = Command::new(main_bin("vorqalux"))
        .current_dir(dir)
        .args([
            "send",
            file.to_str().unwrap(),
            "--profile",
            "fast",
            "--program",
            program,
            "--module",
            "8",
            "--offscreen",
            "tx",
            "--screen",
            "1280x800",
            "--store",
            "raw",
            "--states",
            &states.to_string(),
            "--max-raw-mb",
            &raw_mb.to_string(),
            "--txlog",
            "tx_txlog.jsonl",
            "--initial-counter",
            &COUNTER.to_string(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "émetteur : {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Session à types mêlés (lot A5, révision FF1-H § 5) : programme à deux cellules et trois
/// codes, compteur qui reboucle. Caméra identité : chaque état est rejoué à SA cellule et à SON
/// code (type lu dans la référence, recoupé avec le journal), 0 erreur, produit = rejeu réel =
/// rejeu coset, colonne `type` dans les CSV, `types_rejeu.csv` et `suite_blocs.csv` cohérents.
/// Caméra synthétique dégradée : concordance bloc à bloc avec le produit (étalonnage figé commun
/// à la cellule, comme le produit) et avec `fast-decode`, pertes comprises.
#[test]
fn mixed_session_is_replayed_type_by_type() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let w = Work::new("meles");
    let file = source(&w.0, "source.bin", 150_000, 11);
    let program = "c2:1x8,c2:3x4,c4:0x4";
    emit_program(&w.0, &file, program, 40);
    let cap = identity_capture(&w.0);
    let (code, v) = ff1_run(
        &w.0,
        "diag",
        &cap,
        &file,
        &[
            "--tx-states",
            "tx/states.jsonl",
            "--codes",
            "ff1",
            "--pose",
            "3",
        ],
    );
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["verdict"], "RÉFÉRENCE COHÉRENTE");
    assert_eq!(v["program"], program);
    assert_eq!(v["ber_hard"], 0.0, "{v}");
    assert_eq!(v["sha_mismatch"], 0, "{v}");
    assert_eq!(v["counts_mismatch"], 0, "{v}");
    assert_eq!(v["states_type_mismatch"], 0, "{v}");
    assert_eq!(v["agreement"]["states_disagree"], 0, "{v}");
    let types = csv(&w.0.join("diag/types_rejeu.csv"));
    let labels: Vec<&str> = types.iter().map(|r| r["type"].as_str()).collect();
    assert_eq!(labels, ["c2:1", "c2:3", "c4:0"]);
    let mut states = 0u64;
    for r in &types {
        let n: u64 = r["etats_evalues"].parse().unwrap();
        assert!(n >= 4, "{r:?}");
        states += n;
        assert_eq!(r["blocs_affiches"], r["produit_decodes"], "{r:?}");
        assert_eq!(r["blocs_affiches"], r["coset_corrects"], "{r:?}");
        assert_eq!(r["blocs_affiches"], r["reel_corrects"], "{r:?}");
        let gmi: f64 = r["gmi_bits"].parse().unwrap();
        assert!(gmi > 0.99, "{r:?}");
    }
    assert_eq!(states, v["states_evaluated"].as_u64().unwrap());
    // Colonne type : celle du journal de l'émetteur, état par état.
    let journal = std::fs::read_to_string(w.0.join("tx_txlog.jsonl")).unwrap();
    let mut kind = std::collections::BTreeMap::new();
    for l in journal.lines() {
        let j: serde_json::Value = serde_json::from_str(l).unwrap();
        if j["type"] == "state" {
            kind.insert(
                j["counter"].as_u64().unwrap().to_string(),
                format!("c{}:{}", j["cell"], j["code"]),
            );
        }
    }
    let st = csv(&w.0.join("diag/states.csv"));
    assert_eq!(st.len() as u64, states);
    for r in &st {
        assert_eq!(Some(&r["type"]), kind.get(&r["compteur"]), "{r:?}");
    }
    for r in csv(&w.0.join("diag/produit_rejeu.csv")) {
        assert_eq!(Some(&r["type"]), kind.get(&r["compteur"]), "{r:?}");
    }
    // Rejeu coset par cellule : les codes FF1 de chaque cellule, aucun autre.
    let blocks = csv(&w.0.join("diag/blocks.csv"));
    assert!(blocks.iter().any(|r| r["type"] == "c2:3"));
    assert!(blocks.iter().any(|r| r["type"] == "c4:0"));
    for r in &blocks {
        assert!(
            r["type"].starts_with("c2:") || r["type"].starts_with("c4:"),
            "{r:?}"
        );
    }
    let seq = csv(&w.0.join("diag/suite_blocs.csv"));
    assert_eq!(seq.len() as u64, states);
    for r in &seq {
        assert_eq!(r["pose"], "3");
        assert_eq!(Some(&r["couche"]), kind.get(&r["etat"]), "{r:?}");
        assert_eq!(r["blocs_emis"], r["blocs_decodes"], "{r:?}");
    }
    // Caméra synthétique dégradée : concordance avec le produit et avec fast-decode.
    let cap = synth_capture(&w.0, 2, &["--blur", "1.2"]);
    let rapport = fast_decode(&w.0, &cap, false);
    let (code, v) = ff1_run(
        &w.0,
        "diag_degrade",
        &cap,
        &file,
        &[
            "--fast-decode",
            rapport.to_str().unwrap(),
            "--codes",
            "affiche",
        ],
    );
    assert!(matches!(code, 0 | 6), "{v}");
    assert!(
        v["ber_hard"].as_f64().unwrap() > 0.0,
        "canal dégradé attendu : {v}"
    );
    assert!(v["agreement"]["states"].as_u64().unwrap() >= 20, "{v}");
    assert_eq!(v["agreement"]["states_disagree"], 0, "{v}");
    assert_eq!(v["states_type_mismatch"], 0, "{v}");
    let fd = &v["fast_decode"];
    assert!(fd["compared"].as_u64().unwrap() >= 20, "{v}");
    assert_eq!(fd["compared"], fd["identical"], "{v}");
}

/// `fast-decode` avec l'égaliseur à voisinage du produit (`--neighbor-eq`).
fn fast_decode_eq(dir: &Path, cap: &Path, out: &str) -> PathBuf {
    let o = Command::new(main_bin("vorqalux-lab"))
        .current_dir(dir)
        .args([
            "fast-decode",
            "--capture",
            cap.to_str().unwrap(),
            "--out",
            out,
            "--progress-every",
            "0",
            "--neighbor-eq",
        ])
        .output()
        .unwrap();
    assert!(
        matches!(o.status.code(), Some(0 | 2)),
        "fast-decode --neighbor-eq : {:?} {}",
        o.status.code(),
        String::from_utf8_lossy(&o.stderr)
    );
    dir.join(out).join("rapport")
}

/// Première ligne (en-tête) d'un CSV.
fn header(path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .to_string()
}

/// `--neighbor-eq` (décision D1 du registre de G), SIMULATION à types mêlés avec flou (caméra
/// synthétique, flou 1,2 px) :
/// - (i) sans l'option, aucune colonne ni champ `egaliseur` (sorties d'avant l'option) ;
/// - (ii) avec l'option, le rejeu (égaliseur du produit avant l'étalonnage) concorde bloc à bloc
///   avec le récepteur du produit configuré comme `fast-decode --neighbor-eq` (dans l'outil et
///   contre `fast-decode --neighbor-eq` lui-même) : le décodage reste exact ; la GMI ne baisse
///   pas pour les types denses (cellule de 2 px) ; la GMI sans égaliseur publiée à côté est
///   exactement celle d'un passage sans l'option ; les mêmes états sont évalués.
#[test]
fn neighbor_eq_replays_the_equalized_chain_of_a_mixed_session() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let w = Work::new("egaliseur");
    let file = source(&w.0, "source.bin", 150_000, 13);
    emit_program(&w.0, &file, "c2:1x8,c2:3x4,c4:0x4", 40);
    let cap = synth_capture(&w.0, 2, &["--blur", "1.2"]);
    // Sans l'option.
    let (code, v0) = ff1_run(&w.0, "diag_brut", &cap, &file, &["--codes", "affiche"]);
    assert!(matches!(code, 0 | 6), "{v0}");
    assert!(v0.get("egaliseur").is_none(), "{v0}");
    assert!(v0.get("neighbor_eq").is_none(), "{v0}");
    for f in ["types_rejeu.csv", "gmi.csv", "blocks.csv", "states.csv"] {
        let h = header(&w.0.join("diag_brut").join(f));
        assert!(!h.contains("egaliseur"), "{f} : {h}");
    }
    // Avec l'option, comparée à fast-decode --neighbor-eq.
    let rapport = fast_decode_eq(&w.0, &cap, "dec_eq");
    let (code, v) = ff1_run(
        &w.0,
        "diag_eq",
        &cap,
        &file,
        &[
            "--codes",
            "affiche",
            "--neighbor-eq",
            "--fast-decode",
            rapport.to_str().unwrap(),
        ],
    );
    assert!(matches!(code, 0 | 6), "{v}");
    assert_eq!(v["egaliseur"], "oui", "{v}");
    assert!(
        v["neighbor_eq"]["states_equalized"].as_u64().unwrap() >= 20,
        "{v}"
    );
    assert!(v["agreement"]["states"].as_u64().unwrap() >= 20, "{v}");
    assert_eq!(v["agreement"]["states_disagree"], 0, "{v}");
    assert_eq!(v["agreement"]["product_wrong_payload"], 0, "{v}");
    let fd = &v["fast_decode"];
    assert_eq!(fd["neighbor_eq"], true, "{v}");
    assert!(fd["compared"].as_u64().unwrap() >= 20, "{v}");
    assert_eq!(fd["compared"], fd["identical"], "{v}");
    assert_eq!(v["states_evaluated"], v0["states_evaluated"], "{v} / {v0}");
    // Colonne egaliseur partout où la chaîne compte.
    for f in [
        "types_rejeu.csv",
        "gmi.csv",
        "blocks.csv",
        "ff1_blocks.csv",
        "states.csv",
        "produit_rejeu.csv",
        "state_codes.csv",
        "state_obs.csv",
        "zones.csv",
        "zones_etats.csv",
    ] {
        let h = header(&w.0.join("diag_eq").join(f));
        assert!(h.ends_with(",egaliseur"), "{f} : {h}");
        for r in csv(&w.0.join("diag_eq").join(f)) {
            assert_eq!(r["egaliseur"], "oui", "{f} : {r:?}");
        }
    }
    let brut = csv(&w.0.join("diag_brut/types_rejeu.csv"));
    let eq = csv(&w.0.join("diag_eq/types_rejeu.csv"));
    assert_eq!(brut.len(), 3);
    assert_eq!(eq.len(), 3);
    let mut gain = false;
    for (b, e) in brut.iter().zip(&eq) {
        assert_eq!(b["type"], e["type"]);
        assert_eq!(b["etats_evalues"], e["etats_evalues"], "{e:?}");
        assert_eq!(b["cellules_gmi"], e["cellules_gmi"], "{e:?}");
        // GMI sans égaliseur = celle du passage sans l'option, au chiffre près.
        assert_eq!(b["gmi_bits"], e["gmi_sans_egaliseur_bits"], "{b:?} / {e:?}");
        // Décodage exact : produit = rejeu réel = rejeu coset.
        assert_eq!(e["produit_decodes"], e["reel_corrects"], "{e:?}");
        assert_eq!(e["produit_decodes"], e["coset_corrects"], "{e:?}");
        let (gb, ge): (f64, f64) = (
            b["gmi_bits"].parse().unwrap(),
            e["gmi_bits"].parse().unwrap(),
        );
        if e["type"].starts_with("c2:") {
            assert!(
                ge >= gb,
                "type dense {} : GMI {ge} avec égaliseur < {gb} sans",
                e["type"]
            );
            gain |= ge > gb;
        }
    }
    assert!(
        gain,
        "flou 1,2 px : gain de GMI attendu sur un type dense au moins"
    );
    let summary = std::fs::read_to_string(w.0.join("diag_eq/summary.txt")).unwrap();
    assert!(
        summary.contains("égaliseur à voisinage : ACTIVÉ"),
        "{summary}"
    );
}

/// Dossier hors écran `to` (format de `vorqalux --offscreen`, relu par `fast-synth
/// --emitted`) qui MONTRE les images de `from` dans l'ordre `order` : `(rang source, masqué)` ;
/// masqué : les deux bandeaux de l'image recouverts d'un gris uniforme (bandeau illisible).
/// Index réécrit (rang, décalage, SHA-256 de l'image montrée) ; compteur, type et composition
/// gardés de l'état source.
fn reorder_offscreen(from: &Path, to: &Path, order: &[(usize, bool)]) {
    let (w, h) = (1280usize, 800usize);
    let layout = vq_fast::FrameLayout::with_module(
        w as u32,
        h as u32,
        8,
        vq_fast::HeaderPlacement::Anchored,
    )
    .expect("géométrie du petit format");
    let raw = std::fs::read(from.join("states.raw")).unwrap();
    let index: Vec<serde_json::Value> = std::fs::read_to_string(from.join("states.jsonl"))
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    std::fs::create_dir_all(to).unwrap();
    std::fs::copy(from.join("summary.json"), to.join("summary.json")).unwrap();
    let (mut out_raw, mut out_index) = (Vec::new(), String::new());
    for (i, &(src, masked)) in order.iter().enumerate() {
        let e = &index[src];
        let off = e["offset"].as_u64().unwrap() as usize;
        let mut img = raw[off..off + w * h].to_vec();
        if masked {
            for r in &layout.header {
                for y in r.y0..r.y1 {
                    let row = y as usize * w;
                    img[row + r.x0 as usize..row + r.x1 as usize].fill(128);
                }
            }
        }
        let mut v = e.clone();
        v["seq"] = serde_json::json!(i);
        v["offset"] = serde_json::json!(out_raw.len());
        v["sha256"] = serde_json::json!(vq_content::sha256(&img)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>());
        out_raw.extend_from_slice(&img);
        out_index.push_str(&serde_json::to_string(&v).unwrap());
        out_index.push('\n');
    }
    std::fs::write(to.join("states.raw"), out_raw).unwrap();
    std::fs::write(to.join("states.jsonl"), out_index).unwrap();
}

/// `--neighbor-eq`, branches de la fenêtre de l'égaliseur (relecture du lot G0-bis, constat 2),
/// SIMULATION à types mêlés (caméra synthétique du produit, flou 1,2 px) sur un dossier hors
/// écran réordonné :
/// - DEUX ÉPOQUES : rangs 0 à 39 de l'émission, puis de nouveau 0 à 23 (le compteur recule de
///   plus de 16 : nouvelle époque, décodeur neuf du produit ; le rejeu remet son égaliseur à
///   zéro) ;
/// - états lus sous une MAUVAISE IDENTITÉ : à deux rangs `p` de la cellule de 2 px, l'image
///   montrée est celle de `p + 64` (même type, période 16 ; même règle temporelle, modulo 64)
///   aux bandeaux masqués ; le front prédit `p`, l'accord des références tombe sous 75 % : le
///   produit retire l'état de la fenêtre de son égaliseur, le rejeu aussi.
///
/// Le rejeu doit rester l'image exacte du produit (0 désaccord, `fast-decode --neighbor-eq`
/// identique état par état) avec au moins un état retiré de la fenêtre et au moins deux
/// époques ; sans le retrait ou sans la remise à zéro dans le rejeu, des états divergent.
#[test]
fn neighbor_eq_window_discard_and_epoch_reset_match_the_product() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let w = Work::new("egaliseur_fenetre");
    let file = source(&w.0, "source.bin", 150_000, 17);
    emit_program(&w.0, &file, "c2:1x8,c2:3x4,c4:0x4", 112);
    let index: Vec<serde_json::Value> = std::fs::read_to_string(w.0.join("tx/states.jsonl"))
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(index.len(), 112);
    // Deux rangs non voisins de la cellule de 2 px, de même type que leur rang + 64, APRÈS la
    // première période (sinon la table des types du front ne connaît pas encore leur type et
    // l'état n'est pas démodulé).
    let mut bad: Vec<usize> = Vec::new();
    for p in 20..36usize {
        let same =
            index[p]["cell"] == index[p + 64]["cell"] && index[p]["code"] == index[p + 64]["code"];
        if index[p]["cell"] == 2 && same && bad.last().is_none_or(|&b| p > b + 1) {
            bad.push(p);
        }
        if bad.len() == 2 {
            break;
        }
    }
    assert_eq!(bad.len(), 2, "rangs de 2 px : {bad:?}");
    let mut order: Vec<(usize, bool)> = (0..40)
        .map(|s| {
            if bad.contains(&s) {
                (s + 64, true)
            } else {
                (s, false)
            }
        })
        .collect();
    order.extend((0..24).map(|s| (s, false)));
    reorder_offscreen(&w.0.join("tx"), &w.0.join("tx2"), &order);
    let o = Command::new(main_bin("vorqalux-lab"))
        .current_dir(&w.0)
        .args([
            "fast-synth",
            "--capture",
            "cap",
            "--emitted",
            "tx2",
            "--sensor",
            "1408x880",
            "--yaw",
            "2",
            "--pitch",
            "-1.5",
            "--seed",
            "3",
            "--json",
            "--blur",
            "1.2",
        ])
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "fast-synth : {}",
        String::from_utf8_lossy(&o.stderr)
    );
    let cap = w.0.join("cap");
    let rapport = fast_decode_eq(&w.0, &cap, "dec_eq");
    let (code, v) = ff1_run(
        &w.0,
        "diag_eq",
        &cap,
        &file,
        &[
            "--codes",
            "affiche",
            "--neighbor-eq",
            "--fast-decode",
            rapport.to_str().unwrap(),
        ],
    );
    assert!(matches!(code, 0 | 6), "{v}");
    assert_eq!(v["agreement"]["states_disagree"], 0, "{v}");
    assert_eq!(v["agreement"]["calib_diff"], 0, "{v}");
    let fd = &v["fast_decode"];
    assert_eq!(fd["neighbor_eq"], true, "{v}");
    // Comparaison par compteur : les 24 états de la seconde époque reprennent des compteurs de la
    // première.
    assert!(fd["compared"].as_u64().unwrap() >= 30, "{v}");
    assert_eq!(fd["compared"], fd["identical"], "{v}");
    assert!(
        v["neighbor_eq"]["states_discarded_from_window"]
            .as_u64()
            .unwrap()
            >= 1,
        "aucun état retiré de la fenêtre de l'égaliseur : {v}"
    );
    // Deux époques au moins parmi les états comparés.
    let epochs: std::collections::BTreeSet<String> = csv(&w.0.join("diag_eq/produit_rejeu.csv"))
        .into_iter()
        .filter(|r| r["compare"] == "1")
        .map(|r| r["epoque"].clone())
        .collect();
    assert!(epochs.len() >= 2, "époques comparées : {epochs:?}");
    // GMI sur les cellules codées publiée avec l'option (clause (a), registre de G).
    for r in csv(&w.0.join("diag_eq/types_rejeu.csv")) {
        let g: f64 = r["gmi_cellules_codees_bits"].parse().unwrap();
        let n: u64 = r["cellules_codees_gmi"].parse().unwrap();
        let ng: u64 = r["cellules_gmi"].parse().unwrap();
        assert!(g.is_finite() && n > 0 && n < ng, "{r:?}");
        assert_eq!(r["egaliseur"], "oui", "{r:?}");
    }
}

/// `--neighbor-eq` là où l'égaliseur ne s'applique pas, de façon documentée : refusée par
/// `ff1-edge` (qui mesure l'égaliseur du produit par sa variante `isi-produit+produit`) et par
/// les autres sous-commandes (option inconnue) ; les étalonnages oracle restent refusés avec
/// l'option. Sur une caméra identité (signal parfait), l'option est sans effet sur le décodage :
/// tous les blocs décodés, produit = rejeu, GMI ≈ 1.
#[test]
fn neighbor_eq_is_refused_or_without_effect_where_it_does_not_apply() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let w = Work::new("egaliseur_hors");
    let file = source(&w.0, "source.bin", 150_000, 15);
    emit(&w.0, &file, 1, 24);
    let cap = identity_capture(&w.0);
    let refused = |args: &[&str]| -> String {
        let o = Command::new(env!("CARGO_BIN_EXE_ff1-labreplay"))
            .current_dir(&w.0)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(o.status.code(), Some(1), "{args:?}");
        String::from_utf8_lossy(&o.stderr).into_owned()
    };
    let base = [
        "--capture",
        cap.to_str().unwrap(),
        "--file",
        file.to_str().unwrap(),
        "--txlog",
        "tx_txlog.jsonl",
        "--out",
        "refus",
    ];
    let edge: Vec<&str> = ["ff1-edge"]
        .iter()
        .chain(&base)
        .chain(&["--neighbor-eq"])
        .copied()
        .collect();
    let e = refused(&edge);
    assert!(e.contains("option de ff1-run seulement"), "{e}");
    assert!(e.contains("isi-produit+produit"), "{e}");
    let e = refused(&["run", "--neighbor-eq"]);
    assert!(e.contains("option inconnue --neighbor-eq"), "{e}");
    let oracle: Vec<&str> = ["ff1-run"]
        .iter()
        .chain(&base)
        .chain(&["--neighbor-eq", "--calibs", "o-hist"])
        .copied()
        .collect();
    let e = refused(&oracle);
    assert!(e.contains("oracle"), "{e}");
    assert!(!w.0.join("refus/verdict.json").exists());
    // Caméra identité : sans effet sur le décodage.
    let (code, v) = ff1_run(
        &w.0,
        "diag",
        &cap,
        &file,
        &[
            "--tx-states",
            "tx/states.jsonl",
            "--codes",
            "affiche",
            "--neighbor-eq",
        ],
    );
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["egaliseur"], "oui", "{v}");
    assert_eq!(v["agreement"]["states_disagree"], 0, "{v}");
    for r in csv(&w.0.join("diag/types_rejeu.csv")) {
        assert_eq!(r["blocs_affiches"], r["produit_decodes"], "{r:?}");
        assert_eq!(r["blocs_affiches"], r["coset_corrects"], "{r:?}");
        let g: f64 = r["gmi_bits"].parse().unwrap();
        let g0: f64 = r["gmi_sans_egaliseur_bits"].parse().unwrap();
        assert!(g > 0.99 && g0 > 0.99, "{r:?}");
    }
}
