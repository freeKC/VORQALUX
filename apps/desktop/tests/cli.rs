//! Tests de commande du binaire `vorqalux` (sous-système Windows : la sortie doit rester
//! lisible par un processus parent via les tubes hérités).
//!
//! Les tests qui ouvrent une diffusion plein écran réelle sont marqués `#[ignore]` (ils
//! occupent les écrans quelques secondes) : `cargo test -p vorqalux-desktop -- --ignored` (paquet
//! de l'application, nommé `vorqalux-tx` avant MIG-1b ; ce nom désigne désormais la façade).
//!
//! Hors de Windows, ceux qui demandent un serveur d'affichage sans rien y ouvrir sont ignorés avec
//! leur raison (une machine de construction n'en a pas) ; `tools/ci.sh` les joue si `DISPLAY` est
//! posée, sinon les porte au bilan en NOT RUN.

use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_vorqalux"))
}

fn work_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("vq-tx-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Répertoire de travail des tests du profil rapide : sous CARGO_TARGET_TMPDIR (disque du
/// répertoire cible, pas le répertoire temporaire système), supprimé par le garde même si le test
/// échoue (relecture adverse : un test en échec laissait ses fichiers).
struct FastDir(PathBuf);

impl FastDir {
    fn new(name: &str) -> FastDir {
        let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("vq-tx-fast-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        FastDir(d)
    }
}

impl std::ops::Deref for FastDir {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for FastDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn sample(dir: &Path, len: usize) -> PathBuf {
    let p = dir.join("sample.bin");
    let mut x = 0x2545_f491_4f6c_dd1du64;
    let data: Vec<u8> = (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 32) as u8
        })
        .collect();
    std::fs::write(&p, data).unwrap();
    p
}

/// Sous macOS, le Finder ajoute parfois `-psn_…` : l'application démarre quand même. Ailleurs, c'est
/// une option inconnue, comme avant.
#[test]
fn finder_process_serial_does_not_stop_the_application_on_macos() {
    let out = bin().args(["-psn_0_12345", "--version"]).output().unwrap();
    if cfg!(target_os = "macos") {
        assert!(out.status.success(), "{out:?}");
        assert!(String::from_utf8_lossy(&out.stdout).starts_with("vorqalux "));
    } else {
        assert_eq!(out.status.code(), Some(2), "{out:?}");
    }
}

#[test]
fn help_lists_subcommands() {
    let out = bin().arg("--help").output().unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    for cmd in ["send", "displays", "selftest", "gui"] {
        assert!(s.contains(cmd), "{cmd} absent de l'aide : {s}");
    }
}

#[test]
#[cfg_attr(not(windows), ignore = "NOT RUN : exige un serveur d'affichage")]
fn displays_json_lists_physical_modes() {
    let out = bin().args(["displays", "--json"]).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON");
    let list = v.as_array().expect("tableau");
    assert!(!list.is_empty());
    for d in list {
        assert!(d["width"].as_u64().unwrap() >= 416);
        assert!(d["height"].as_u64().unwrap() >= 224);
        assert!(d["max_scale"].as_u64().unwrap() >= 1);
        let name = d["gdi_name"].as_str().unwrap();
        if cfg!(windows) {
            assert!(name.starts_with("\\\\.\\"));
        } else {
            assert!(!name.is_empty());
        }
    }
    // Lisible aussi en texte.
    let out = bin().arg("displays").output().unwrap();
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("px physiques"), "{s}");
}

#[test]
fn send_missing_file_fails_cleanly() {
    let out = bin()
        .args(["send", "Z:/n_existe/pas.bin", "--seconds", "1"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("erreur"));
}

/// Linux sans serveur d'affichage (machine distante, session sans bureau) ou avec un serveur qui ne
/// répond pas : toute commande qui en veut un s'arrête en erreur lisible, code 1, sans panique ; ce
/// qui n'en a pas besoin fonctionne (essais hors écran de ce fichier).
#[cfg(target_os = "linux")]
#[test]
fn without_a_display_server_commands_fail_cleanly() {
    let dir = work_dir("sans_ecran");
    let f = sample(&dir, 10_000);
    let fs = f.to_str().unwrap();
    let cases: [&[&str]; 6] = [
        &[],
        &["gui"],
        &["displays"],
        &["displays", "--json"],
        &["send", fs, "--seconds", "1"],
        &["send", fs, "--profile", "fast", "--duration", "1"],
    ];
    for server in [None, Some(":49152")] {
        for args in cases {
            let mut cmd = bin();
            for v in ["DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET"] {
                cmd.env_remove(v);
            }
            // Le bureau du poste n'est pas interrogé : aucun outil dans ce `PATH`.
            cmd.env("PATH", "/n_existe/pas");
            if let Some(s) = server {
                cmd.env("DISPLAY", s);
            }
            let out = cmd.args(args).output().unwrap();
            let err = String::from_utf8_lossy(&out.stderr);
            assert_eq!(out.status.code(), Some(1), "{server:?} {args:?} : {err}");
            assert!(
                err.contains("erreur : boucle d'événements"),
                "{server:?} {args:?} : {err}"
            );
            // En français, sans chemin de construction ; un serveur qui ne répond pas est distingué.
            let why = match server {
                None => "aucun serveur d'affichage",
                Some(_) => "le serveur d'affichage ne répond pas",
            };
            assert!(err.contains(why), "{server:?} {args:?} : {err}");
            for bad in ["panicked", ".rs", " is ", "os error"] {
                assert!(!err.contains(bad), "{server:?} {args:?} : {bad} : {err}");
            }
            // Émission en ligne de commande : l'écran peut s'éteindre, et c'est dit (IND-I2-44).
            assert_eq!(
                err.contains("L'écran peut s'éteindre pendant l'émission"),
                args.first() == Some(&"send"),
                "{server:?} {args:?} : {err}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Bibliothèque du clavier absente (`libxkbcommon-x11`, chargée à l'exécution) : winit paniquerait ;
/// l'application la nomme et s'arrête en erreur. Absence imitée par des fichiers vides de même nom,
/// placés devant dans le chemin de recherche : le chargeur les refuse et s'arrête là.
#[cfg(target_os = "linux")]
#[test]
fn a_missing_keyboard_library_is_named_without_a_panic() {
    let dir = work_dir("sans_clavier");
    for f in ["libxkbcommon-x11.so.0", "libxkbcommon-x11.so"] {
        std::fs::write(dir.join(f), b"").unwrap();
    }
    let out = bin()
        .arg("displays")
        .env("LD_LIBRARY_PATH", &dir)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(
        err.contains("bibliothèque libxkbcommon-x11 introuvable") && !err.contains("panicked"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(not(windows), ignore = "NOT RUN : exige un serveur d'affichage")]
fn send_unknown_display_fails_before_fullscreen() {
    let dir = work_dir("display");
    let f = sample(&dir, 10_000);
    let out = bin()
        .args([
            "send",
            f.to_str().unwrap(),
            "--display",
            "99",
            "--seconds",
            "1",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("écran 99 introuvable"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let out = bin()
        .args([
            "send",
            f.to_str().unwrap(),
            "--scale",
            "50",
            "--seconds",
            "1",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("échelle 50"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bad_arguments_are_usage_errors() {
    let out = bin().args(["send"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    let out = bin().args(["send", "x", "--lanes", "q"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

/// `--txlog` est proposé par `send` et `selftest`, exige une valeur, et un journal impossible à
/// créer est refusé AVANT la préparation et le plein écran (code 1).
#[test]
fn txlog_option_is_parsed_and_checked_before_fullscreen() {
    for cmd in ["send", "selftest"] {
        let out = bin().args([cmd, "--help"]).output().unwrap();
        let s = String::from_utf8_lossy(&out.stdout);
        assert!(s.contains("--txlog"), "{cmd} : {s}");
        let out = bin().args([cmd, "x.bin", "--txlog"]).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{cmd} --txlog sans valeur");
    }
    let dir = work_dir("txlog");
    let f = sample(&dir, 10_000);
    let out = bin()
        .args([
            "send",
            f.to_str().unwrap(),
            "--seconds",
            "1",
            "--txlog",
            "Z:/n_existe/pas/journal.jsonl",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("journal"), "{err}");
    // Refusé avant la préparation du fichier.
    assert!(!err.contains("préparation de"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `--txlog` ou `--report` désignant le fichier à diffuser (ou l'un l'autre) : refus (code 1)
/// AVANT toute écriture, le fichier de l'utilisateur reste intact (avant correction, le journal
/// tronquait le fichier diffusé, et `--report` l'écrasait en fin de simulation).
#[test]
fn outputs_aliasing_the_input_file_are_refused_before_any_write() {
    let dir = work_dir("alias");
    let f = sample(&dir, 200_000);
    let original = std::fs::read(&f).unwrap();
    let fs = f.to_str().unwrap();
    // Même fichier écrit autrement (chemin relatif au répertoire de travail, `.` intercalé).
    let dotted = dir.join(".").join("sample.bin");
    let ds = dotted.to_str().unwrap();
    let other = dir.join("j.jsonl");
    let os = other.to_str().unwrap();
    let cases: Vec<Vec<&str>> = vec![
        vec!["simulate", fs, "--seconds", "1", "--txlog", fs],
        vec!["simulate", fs, "--seconds", "1", "--txlog", ds],
        vec!["simulate", fs, "--seconds", "1", "--report", fs],
        vec![
            "simulate",
            fs,
            "--seconds",
            "1",
            "--report",
            os,
            "--txlog",
            os,
        ],
        // `--display 99` : même si le contrôle manquait, aucun plein écran ne s'ouvrirait.
        vec![
            "send",
            fs,
            "--display",
            "99",
            "--seconds",
            "1",
            "--txlog",
            ds,
        ],
        vec![
            "send",
            fs,
            "--display",
            "99",
            "--seconds",
            "1",
            "--report",
            fs,
        ],
        vec!["selftest", fs, "--display", "99", "--txlog", fs],
    ];
    for args in cases {
        let out = bin().args(&args).output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{args:?} : {err}");
        assert!(err.contains("même fichier"), "{args:?} : {err}");
        assert!(!err.contains("préparation de"), "{args:?} : {err}");
        assert_eq!(
            std::fs::read(&f).unwrap(),
            original,
            "{args:?} : fichier modifié"
        );
        assert!(!other.exists(), "{args:?} : journal créé malgré le refus");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Simulation sans écran (sous-commande cachée) : bilan `emission` et journal réels, sans
/// fenêtre ni GPU.
#[test]
fn simulate_offscreen_writes_emission_report_and_journal() {
    let out = bin().arg("--help").output().unwrap();
    assert!(!String::from_utf8_lossy(&out.stdout).contains("simulate"));
    let dir = work_dir("simulate");
    let f = sample(&dir, 300_000);
    let report = dir.join("r.json");
    let journal = dir.join("j.jsonl");
    let out = bin()
        .args([
            "simulate",
            f.to_str().unwrap(),
            "--seconds",
            "1",
            "--hz",
            "60",
            "--underflow-every",
            "30",
            "--report",
            report.to_str().unwrap(),
            "--txlog",
            journal.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("simulation, sans écran"), "{stdout}");
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&report).unwrap()).unwrap();
    let e = &v["emission"];
    assert_eq!(e["emission_version"], 1);
    assert_eq!(e["presentations"], 60);
    assert_eq!(e["pipeline_underflows"], 2);
    assert_eq!(e["geometry"]["codeword_bytes"], 96);
    assert_eq!(e["lanes"].as_array().unwrap().len(), 4);
    let packets = e["totals"]["packets"].as_u64().unwrap();
    assert_eq!(
        e["totals"]["codeword_bytes"].as_u64().unwrap(),
        packets * 96
    );
    let lines = std::fs::read_to_string(&journal).unwrap();
    let n = lines.lines().count();
    assert_eq!(n, 62, "start + 60 present + end");
    for l in lines.lines() {
        let j: serde_json::Value = serde_json::from_str(l).unwrap();
        assert!(j["event"].is_string());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `--txlog-max-mb` borne le journal : 30 s simulées à 120 Hz sur quatre voies (≈ 1,3 Mo sans
/// borne) avec une borne de 1 Mo ; les lignes `present` en trop sont comptées dans
/// `journal_truncated` (bilan et ligne `end`), la ligne `end` est écrite, toutes les lignes sont
/// des JSON complets.
#[test]
fn simulate_journal_respects_size_limit() {
    let dir = work_dir("txlog-max");
    let f = sample(&dir, 300_000);
    let report = dir.join("r.json");
    let journal = dir.join("j.jsonl");
    let out = bin()
        .args([
            "simulate",
            f.to_str().unwrap(),
            "--seconds",
            "30",
            "--hz",
            "120",
            "--report",
            report.to_str().unwrap(),
            "--txlog",
            journal.to_str().unwrap(),
            "--txlog-max-mb",
            "1",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&report).unwrap()).unwrap();
    let e = &v["emission"];
    assert_eq!(e["presentations"], 3_600);
    let text = std::fs::read_to_string(&journal).unwrap();
    let lines: Vec<serde_json::Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).expect("ligne JSON complète"))
        .collect();
    let presents = lines.iter().filter(|l| l["event"] == "present").count() as u64;
    assert!(presents > 0 && presents < 3_600, "{presents}");
    let truncated = 3_600 - presents;
    assert_eq!(e["journal_truncated"], truncated);
    assert_eq!(v["txlog"]["journal_truncated"], truncated);
    assert_eq!(v["txlog"]["max_bytes"], 1_000_000);
    let end = lines.last().unwrap();
    assert_eq!(end["event"], "end");
    assert_eq!(end["emission"]["journal_truncated"], truncated);
    let end_len = text.lines().last().unwrap().len() + 1;
    assert!(text.len() - end_len <= 1_000_000, "{}", text.len());
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------------------------
// Profil rapide FF1 (ADR 0012, lot L5). Aucun de ces tests n'ouvre de fenêtre : chaque cas
// valide passe par `--offscreen`, et chaque cas sans `--offscreen` est refusé AVANT la boucle
// d'événements (code 2).
// ---------------------------------------------------------------------------------------------

fn run_ok(args: &[&str]) -> (String, String) {
    let out = bin().args(args).output().unwrap();
    let (so, se) = (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    );
    assert!(out.status.success(), "{args:?}\n{so}\n{se}");
    (so, se)
}

fn json(p: &Path) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap()
}

fn shas(index: &Path) -> Vec<String> {
    std::fs::read_to_string(index)
        .unwrap()
        .lines()
        .map(|l| {
            let v: serde_json::Value = serde_json::from_str(l).unwrap();
            v["sha256"].as_str().unwrap().to_string()
        })
        .collect()
}

/// L'aide de `send` présente `--profile` et les options du profil rapide ; sans `--profile
/// fast`, ces options sont refusées (code 2) avant toute préparation et toute fenêtre.
#[test]
fn fast_options_are_refused_without_the_fast_profile() {
    let out = bin().args(["send", "--help"]).output().unwrap();
    let help = String::from_utf8_lossy(&out.stdout);
    for opt in [
        "--profile",
        "--code",
        "--experimental-codes",
        "--hold",
        "--offscreen",
        "--loop",
        "--single-pass",
        "--states",
        "--duration",
        // Options P0 toujours présentes.
        "--lanes",
        "--schedule",
        "--scale",
        "--txlog",
    ] {
        assert!(help.contains(opt), "{opt} absent de l'aide de send");
    }
    assert!(help.contains("EXPÉRIMENTAL"), "{help}");
    let dir = FastDir::new("p0");
    let f = sample(&dir, 10_000);
    let fs = f.to_str().unwrap();
    for extra in [
        vec!["--code", "3"],
        vec!["--hold", "8"],
        vec!["--loop"],
        vec!["--single-pass"],
        vec!["--offscreen", "o"],
        vec!["--experimental-codes"],
    ] {
        let mut args = vec!["send", fs, "--display", "99", "--seconds", "1"];
        args.extend(extra.iter().copied());
        let out = bin().args(&args).output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{args:?} : {err}");
        assert!(err.contains("--profile fast"), "{err}");
        assert!(!err.contains("préparation de"), "{err}");
    }
    drop(dir);
}

/// Combinaisons invalides du profil rapide : refusées (code 2) avant la préparation du fichier
/// et sans fenêtre (code expérimental sans l'option, code inconnu, tenue invalide, option P0,
/// option hors écran sans `--offscreen`, écran simulé trop petit pour le format, images brutes
/// sans borne).
#[test]
fn fast_invalid_combinations_are_refused_before_preparation() {
    let dir = FastDir::new("bad");
    let f = sample(&dir, 10_000);
    let fs = f.to_str().unwrap();
    let o = dir.join("o");
    let os = o.to_str().unwrap();
    let cases: Vec<(Vec<&str>, &str)> = vec![
        (vec!["--code", "4"], "EXPÉRIMENTAL"),
        (
            vec!["--code", "6", "--offscreen", os],
            "--experimental-codes",
        ),
        (vec!["--code", "7", "--experimental-codes"], "inconnu"),
        (vec!["--hold", "7"], "tenue 7"),
        (vec!["--hold", "1", "--offscreen", os], "tenue"),
        (vec!["--epsilon", "2"], "ε"),
        (vec!["--scale", "3"], "--scale"),
        (vec!["--lanes", "b"], "--lanes"),
        (vec!["--slow"], "--slow"),
        (vec!["--paced"], "hors écran"),
        (vec!["--screen", "1920x1080"], "hors écran"),
        (
            vec!["--offscreen", os, "--states", "5", "--screen", "1000x500"],
            "trop petit",
        ),
        (
            vec![
                "--offscreen",
                os,
                "--states",
                "5",
                "--screen",
                "3200x2000",
                "--module",
                "64",
            ],
            "trop petit",
        ),
        (vec!["--offscreen", os, "--store", "raw"], "--states"),
        (vec!["--offscreen", os, "--loop"], "--states"),
        // Carrousel continu par défaut : hors écran, une borne est exigée.
        (vec!["--offscreen", os], "--states"),
        (vec!["--loop", "--single-pass"], "--single-pass"),
        (
            vec!["--offscreen", os, "--states", "5", "--display", "0"],
            "--display",
        ),
        (vec!["--duration", "5", "--seconds", "5"], "synonymes"),
    ];
    for (extra, want) in cases {
        let mut args = vec!["send", fs, "--profile", "fast"];
        args.extend(extra.iter().copied());
        let out = bin().args(&args).output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{args:?} : {err}");
        assert!(err.contains(want), "{args:?} : {err}");
        assert!(!err.contains("préparation de"), "{args:?} : {err}");
    }
    assert!(!o.exists(), "dossier hors écran créé malgré un refus");
    drop(dir);
}

/// Chemin hors écran : même fichier et même compteur initial → mêmes empreintes d'états ;
/// autre compteur → autres empreintes ; images brutes identiques octet pour octet au rendu de
/// référence direct de la bibliothèque (`--verify`) ; journal `vorqalux-ff1-txlog-1` avec une
/// ligne `state` par état présenté (compteur du bandeau = compteur initial + rang, tenue 8).
#[test]
fn fast_offscreen_is_deterministic_and_matches_the_reference_render() {
    let dir = FastDir::new("det");
    let f = sample(&dir, 600_000);
    let fs = f.to_str().unwrap();
    let mut runs = Vec::new();
    for (name, counter, raw) in [("a", "42", true), ("b", "42", false), ("c", "43", false)] {
        let o = dir.join(name);
        let j = dir.join(format!("{name}.jsonl"));
        let r = dir.join(format!("{name}.json"));
        let mut args = vec![
            "send",
            fs,
            "--profile",
            "fast",
            "--code",
            "3",
            "--offscreen",
            o.to_str().unwrap(),
            "--screen",
            "1920x1080",
            "--states",
            "10",
            "--loop",
            "--initial-counter",
            counter,
            "--txlog",
            j.to_str().unwrap(),
            "--report",
            r.to_str().unwrap(),
        ];
        if raw {
            args.extend(["--store", "raw", "--verify"]);
        }
        let (so, _) = run_ok(&args);
        assert!(so.contains("simulation, sans écran"), "{so}");
        let summary = json(&o.join("summary.json"));
        assert_eq!(
            json(&r)["offscreen"]["stream_sha256"],
            summary["stream_sha256"]
        );
        assert_eq!(summary["states_indexed"], 10);
        assert_eq!(summary["presents"]["states_presented"], 10);
        assert_eq!(summary["presents"]["presents"], 80);
        assert_eq!(summary["emission"]["format"]["code"], 3);
        assert_eq!(summary["emission"]["format"]["width"], 1920);
        if raw {
            let v = &summary["verify"];
            assert_eq!(v["states"], 10);
            assert_eq!(v["bytes_compared"], 10 * 1920 * 1080);
            assert_eq!(v["bytes_differing"], 0);
            assert_eq!(v["sha256_mismatches"], 0);
            assert_eq!(v["one_shot_states"], 2);
            assert_eq!(v["one_shot_differing"], 0);
            assert_eq!(
                std::fs::metadata(o.join("states.raw")).unwrap().len(),
                10 * 1920 * 1080
            );
        }
        let lines: Vec<serde_json::Value> = std::fs::read_to_string(&j)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines[0]["type"], "start");
        assert_eq!(lines[0]["format"], "vorqalux-ff1-txlog-1");
        assert_eq!(lines[1]["type"], "first_present");
        let states: Vec<&serde_json::Value> =
            lines.iter().filter(|l| l["type"] == "state").collect();
        assert_eq!(states.len(), 10);
        let c0: u64 = counter.parse().unwrap();
        for (i, s) in states.iter().enumerate() {
            assert_eq!(s["seq"], i as u64);
            assert_eq!(s["counter"], c0 + i as u64);
            assert_eq!(
                (s["hold"].as_u64(), s["presents"].as_u64()),
                (Some(8), Some(8))
            );
            assert_eq!(s["prolonged"], false);
            assert!(s["prep_ms"].as_f64().unwrap() > 0.0);
            assert!(s["sha256"].is_string());
        }
        assert_eq!(lines.last().unwrap()["type"], "end");
        runs.push((
            shas(&o.join("states.jsonl")),
            summary["stream_sha256"].clone(),
        ));
    }
    assert_eq!(runs[0], runs[1], "même compteur : mêmes empreintes");
    assert_ne!(runs[0].1, runs[2].1, "autre compteur : autres empreintes");
    assert!(runs[0].0.iter().zip(&runs[2].0).all(|(a, b)| a != b));
    drop(dir);
}

/// `--single-pass` : un seul tour puis arrêt de lui-même (émission bornée) ; tenue 6 et code
/// expérimental admis avec avertissement ; cadencé en temps réel sur l'horloge monotone.
#[test]
fn fast_offscreen_single_pass_hold_6_and_experimental_code() {
    let dir = FastDir::new("pass");
    let f = sample(&dir, 300_000);
    let fs = f.to_str().unwrap();
    let o = dir.join("o");
    let (so, se) = run_ok(&[
        "send",
        fs,
        "--profile",
        "fast",
        "--offscreen",
        o.to_str().unwrap(),
        "--screen",
        "1920x1080",
        "--hold",
        "6",
        "--code",
        "4",
        "--experimental-codes",
        "--paced",
        "--single-pass",
    ]);
    assert!(
        se.contains("EXPÉRIMENTAL") && se.contains("tenue 6") && se.contains("--single-pass"),
        "{se}"
    );
    assert!(so.contains("un seul tour"), "{so}");
    let s = json(&o.join("summary.json"));
    assert_eq!(s["end_reason"], "SinglePassDone");
    assert_eq!(s["hold"], 6);
    assert_eq!(s["paced"], true);
    assert_eq!(s["emission"]["format"]["experimental_code"], true);
    assert_eq!(s["emission"]["single_pass"], true);
    // 2 chunks : chaque chunk reçoit son quota en un tour ; quelques états suffisent.
    let n = s["presents"]["states_presented"].as_u64().unwrap();
    let blocks = s["emission"]["capacity"]["blocks"].as_u64().unwrap();
    let m = s["emission"]["capacity"]["symbols_per_block"]
        .as_u64()
        .unwrap();
    let quota = s["emission"]["quota_symbols_per_chunk_pass"]
        .as_u64()
        .unwrap();
    let chunks = s["emission"]["chunk_count"].as_u64().unwrap();
    assert!(n >= (chunks * quota).div_ceil(blocks * m) && n < 50, "{n}");
    // Cadencé : un état non prêt à temps est re-présenté (prolongé), jamais sauté.
    let underflows = s["presents"]["underflow_presents"].as_u64().unwrap();
    assert_eq!(
        s["presents"]["presents"].as_u64().unwrap(),
        6 * n + underflows
    );
    assert_eq!(s["presents"]["states_truncated"], 0);
    // Horloge injectée (MIG-8b) : l'avance minimale d'un état (instant de présentation moins
    // fin de préparation, deux lectures de la même horloge) est présente et plausible ; une
    // base d'horloge fausse donnerait un écart de l'ordre du temps de fonctionnement.
    let lead = s["presents"]["lead_ms_min"].as_f64().unwrap();
    assert!((-1_000.0..=10_000.0).contains(&lead), "{lead}");
    // Crochet de fil de l'application : priorité du fil de pré-calcul relevée sous Windows.
    if cfg!(windows) {
        assert_eq!(s["precalc_priority_raised"], true);
    }
    drop(dir);
}

// ---------------------------------------------------------------------------------------------
// Sessions à types mêlés (ADR 0012, révision FF1-H § 3 ; lot A5). Aucune fenêtre : chemin hors
// écran ou refus avant la boucle d'événements.
// ---------------------------------------------------------------------------------------------

/// `--program` refusé (code 2) avant la préparation du fichier : avec `--single-pass` (test (8)
/// du § 7), `--code` ou `--cell`, programme mal formé ou hors bornes, type sans bloc sur l'écran
/// simulé (c8 sur 1920 × 1080 à M = 20, CALC § 9), et sans `--profile fast`.
#[test]
fn fast_program_refusals_before_preparation() {
    let dir = FastDir::new("progbad");
    let f = sample(&dir, 10_000);
    let fs = f.to_str().unwrap();
    let o = dir.join("o");
    let os = o.to_str().unwrap();
    let gc = "c2:3x4,c2:2x3,c4:3x4,c8:0x5";
    let cases: Vec<(Vec<&str>, &str)> = vec![
        (vec!["--program", gc, "--single-pass"], "--single-pass"),
        (
            vec!["--program", gc, "--single-pass", "--offscreen", os],
            "--single-pass",
        ),
        (vec!["--program", gc, "--code", "3"], "--code"),
        (vec!["--program", gc, "--cell", "2"], "--cell"),
        (vec!["--program", "c2:3x10,c2:0x5"], "période 15"),
        (vec!["--program", "c2:3x10;c2:0x6"], "mal formée"),
        (vec!["--program", "c2:3x8,c2:3x8"], "répété"),
        (vec!["--program", "c7:3x16"], "cellule"),
        (vec!["--program", "c2:4x8,c2:3x8"], "--experimental-codes"),
        (
            vec![
                "--program",
                gc,
                "--offscreen",
                os,
                "--states",
                "5",
                "--screen",
                "1920x1080",
            ],
            "c8:0",
        ),
    ];
    for (extra, want) in cases {
        let mut args = vec!["send", fs, "--profile", "fast"];
        args.extend(extra.iter().copied());
        let out = bin().args(&args).output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{args:?} : {err}");
        assert!(err.contains(want), "{args:?} : {err}");
        assert!(!err.contains("préparation de"), "{args:?} : {err}");
    }
    let out = bin()
        .args(["send", fs, "--display", "99", "--program", gc])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--profile fast"));
    assert!(!o.exists(), "dossier hors écran créé malgré un refus");
    drop(dir);
}

/// Bandeau du haut d'une image `L × H` (lu au centre des cellules de module).
fn read_banner(img: &[u8], f: vq_fast::ff1::Ff1Format) -> vq_fast::ff1::Ff1Header {
    let l = f.layout().unwrap();
    let (w, m) = (l.width as usize, l.module);
    let r = l.header[0];
    let cols = vq_fast::layout::HEADER_COLS;
    let mut bits = Vec::new();
    for row in 0..4u32 {
        for col in 0..cols {
            let (x, y) = (r.x0 + col * m + m / 2, r.y0 + row * m + m / 2);
            bits.push(img[y as usize * w + x as usize] > 128);
        }
    }
    vq_fast::ff1::Ff1Header::decode_bits(&bits).unwrap()
}

/// Chemin hors écran d'une session mêlée (trois types, deux cellules, compteur initial qui
/// reboucle sur 32 bits) : chaque état a le type `T[compteur mod p]` dans `states.jsonl`, dans
/// le journal et dans le BANDEAU relu sur l'image (sa cellule, son code, drapeaux de session
/// mêlée) ; programme publié au bilan et dans la ligne `start` ; images identiques au rendu de
/// référence (`--verify`). Un programme à un seul type donne exactement l'émission de `--code`.
#[test]
fn fast_offscreen_mixed_program_follows_the_table() {
    let dir = FastDir::new("prog");
    let f = sample(&dir, 400_000);
    let fs = f.to_str().unwrap();
    let o = dir.join("mixed");
    let j = dir.join("mixed.jsonl");
    let n = 24u64;
    let c0 = u32::MAX - 9;
    let c0s = c0.to_string();
    let ns = n.to_string();
    let (_, se) = run_ok(&[
        "send",
        fs,
        "--profile",
        "fast",
        "--program",
        "c2:3x8, c3:0x4, c2:0x4",
        "--module",
        "8",
        "--offscreen",
        o.to_str().unwrap(),
        "--screen",
        "1280x800",
        "--states",
        &ns,
        "--initial-counter",
        &c0s,
        "--store",
        "raw",
        "--verify",
        "--txlog",
        j.to_str().unwrap(),
    ]);
    assert!(se.contains("programme c2:3x8,c3:0x4,c2:0x4"), "{se}");
    assert!(
        se.contains("table T (compteur mod 16)") && se.contains("NET D5"),
        "{se}"
    );
    let s = json(&o.join("summary.json"));
    let p = &s["emission"]["program"];
    assert_eq!(p["text"], "c2:3x8,c3:0x4,c2:0x4");
    assert_eq!((p["p"].as_u64(), p["flags"].as_u64()), (Some(16), Some(2)));
    let slots: Vec<u64> = p["slots"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_u64().unwrap())
        .collect();
    assert_eq!(slots.len(), 16);
    let types = p["types"].as_array().unwrap();
    assert_eq!(types.len(), 3);
    for (t, k) in [8u64, 4, 4].iter().enumerate() {
        assert_eq!(types[t]["count"], *k);
        assert_eq!(slots.iter().filter(|&&x| x == t as u64).count() as u64, *k);
    }
    let v = &s["verify"];
    assert_eq!(v["states"], n);
    assert_eq!(v["bytes_compared"], n * 1280 * 800);
    assert_eq!(
        (
            &v["bytes_differing"],
            &v["sha256_mismatches"],
            &v["one_shot_differing"]
        ),
        (
            &serde_json::json!(0),
            &serde_json::json!(0),
            &serde_json::json!(0)
        )
    );
    assert_eq!(v["one_shot_states"], 2);
    // Type de chaque état : index, journal, bandeau relu.
    let raw = std::fs::read(o.join("states.raw")).unwrap();
    let index: Vec<serde_json::Value> = std::fs::read_to_string(o.join("states.jsonl"))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(index.len() as u64, n);
    let mut seen = [0u32; 3];
    for (i, line) in index.iter().enumerate() {
        let counter = c0.wrapping_add(i as u32);
        assert_eq!(line["counter"], counter);
        let t = slots[counter as usize % 16];
        assert_eq!(line["type_index"], t);
        seen[t as usize] += 1;
        let (cell, code) = (&types[t as usize]["cell"], &types[t as usize]["code"]);
        assert_eq!((&line["cell"], &line["code"]), (cell, code));
        let img = &raw[i * 1280 * 800..(i + 1) * 1280 * 800];
        let fmt = vq_fast::ff1::Ff1Format {
            width: 1280,
            height: 800,
            module: 8,
            cell_px: cell.as_u64().unwrap() as u8,
            code: code.as_u64().unwrap() as u8,
        };
        let h = read_banner(img, fmt);
        assert_eq!(
            (h.format, h.flags, h.counter),
            (fmt, 0x02, counter),
            "état {i}"
        );
    }
    assert!(seen.iter().all(|&k| k > 0), "{seen:?}");
    let lines: Vec<serde_json::Value> = std::fs::read_to_string(&j)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines[0]["emission"]["program"]["slots"], p["slots"]);
    let states: Vec<&serde_json::Value> = lines.iter().filter(|l| l["type"] == "state").collect();
    assert_eq!(states.len() as u64, n);
    for (s, line) in states.iter().zip(&index) {
        for k in ["counter", "type_index", "cell", "code"] {
            assert_eq!(s[k], line[k], "{k}");
        }
    }
    // Programme à un seul type : FF1 à un type, octet pour octet celui de `--code 3`.
    let mut sums = Vec::new();
    for (name, extra) in [
        ("one", vec!["--program", "c2:3x16"]),
        ("code", vec!["--code", "3"]),
    ] {
        let od = dir.join(name);
        let mut args = vec![
            "send",
            fs,
            "--profile",
            "fast",
            "--module",
            "8",
            "--offscreen",
            od.to_str().unwrap(),
            "--screen",
            "1280x800",
            "--states",
            "6",
            "--initial-counter",
            "77",
        ];
        args.extend(extra);
        let (_, se) = run_ok(&args);
        if name == "one" {
            assert!(se.contains("un type"), "{se}");
        }
        let s = json(&od.join("summary.json"));
        assert!(s["emission"].get("program").is_none());
        let text = std::fs::read_to_string(od.join("states.jsonl")).unwrap();
        assert!(!text.contains("type_index"), "{text}");
        sums.push((shas(&od.join("states.jsonl")), s["stream_sha256"].clone()));
    }
    assert_eq!(sums[0], sums[1]);
    drop(dir);
}

/// Sources : `unsafe` uniquement dans `win32.rs` et, compté, dans `macos.rs` ; aucun usage de
/// `std::net`. Le reste, sockets locaux compris : `t06_sources_never_use_std_net` (`apps/cli`).
#[test]
fn unsafe_isolated_and_no_network_api() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for e in std::fs::read_dir(&src).unwrap() {
        let p = e.unwrap().path();
        let text = std::fs::read_to_string(&p).unwrap();
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        let code: String = text
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        if name == "macos.rs" {
            // La seule fin de l'activité « écran allumé » : son autorisation et son bloc.
            assert_eq!(code.matches("unsafe").count(), 2, "`unsafe` dans {name}");
        } else if name != "win32.rs" {
            assert!(!code.contains("unsafe"), "`unsafe` dans {name}");
        }
        // rfd emploierait alors un cadre absent de macOS 10.15 (build.rs).
        assert!(!code.contains("save_file"), "enregistrement dans {name}");
        assert!(!code.contains("std::net"), "std::net dans {name}");
        assert!(
            !code.contains("TcpStream") && !code.contains("UdpSocket"),
            "socket dans {name}"
        );
    }
}

/// Diffusion réelle courte sur chaque écran puis auto-test pixel par pixel + démodulation.
#[test]
#[ignore = "ouvre une diffusion plein écran réelle sur chaque écran"]
fn hardware_selftest_every_display() {
    let out = bin().args(["displays", "--json"]).output().unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let dir = work_dir("hw");
    let f = sample(&dir, 1 << 20);
    for d in v.as_array().unwrap() {
        let idx = d["index"].as_u64().unwrap().to_string();
        for lanes in ["bhvd", "b"] {
            let out = bin()
                .args([
                    "selftest",
                    f.to_str().unwrap(),
                    "--display",
                    &idx,
                    "--lanes",
                    lanes,
                    "--captures",
                    "2",
                ])
                .output()
                .unwrap();
            let s = String::from_utf8_lossy(&out.stdout);
            eprintln!("{s}");
            assert!(out.status.success(), "écran {idx} voies {lanes} : {s}");
            assert!(s.contains("RÉSULTAT : RÉUSSI"));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
