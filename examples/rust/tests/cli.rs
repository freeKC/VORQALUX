//! Exemple de ligne de commande lancé comme un utilisateur le ferait : `send` vers un
//! dossier d'images, puis `receive` vers un fichier, avec et sans dossier de réception
//! persistant. TEST logiciel sans écran ni caméra.

use std::process::Command;

mod common;

fn run(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_vorqalux-sdk-example"))
        .args(args)
        .output()
        .expect("lancement de l'exemple");
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "{args:?} : code {:?}\n{stdout}\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    stdout
}

#[test]
fn cli_send_then_receive() {
    let dir = common::tempdir("cli");
    let data = common::data(70_000, 0x5EED_0032);
    let file = dir.path().join("photo.jpg");
    std::fs::write(&file, &data).unwrap();
    let sha = common::hex(&common::sha256_of_tx(&file));
    let p = |name: &str| dir.path().join(name).to_string_lossy().into_owned();

    let sent = run(&["send", &p("photo.jpg"), &p("images")]);
    assert!(sent.contains(&sha), "{sent}");

    // Réception en mémoire, consentement donné par --yes.
    let got = run(&["receive", &p("images"), &p("copy.jpg"), "--yes"]);
    assert!(got.contains(&sha), "{got}");
    assert!(std::fs::read(p("copy.jpg")).unwrap() == data);

    // Alias français et dossier de réception persistant.
    let got = run(&[
        "recevoir",
        &p("images"),
        &p("copy2.jpg"),
        "--store",
        &p("store"),
        "--yes",
    ]);
    assert!(got.contains(&sha), "{got}");
    assert!(std::fs::read(p("copy2.jpg")).unwrap() == data);

    // Jamais d'écrasement d'un fichier existant.
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_vorqalux-sdk-example"))
        .args(["receive", &p("images"), &p("copy.jpg"), "--yes"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(std::fs::read(p("copy.jpg")).unwrap() == data);
}

#[test]
fn cli_refuses_without_consent() {
    let dir = common::tempdir("cli-refus");
    let file = dir.path().join("a.bin");
    std::fs::write(&file, common::data(5_000, 3)).unwrap();
    let p = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
    run(&["send", &p("a.bin"), &p("images")]);
    // Réponse « n » sur l'entrée standard : refus, aucun fichier écrit.
    let mut child = Command::new(env!("CARGO_BIN_EXE_vorqalux-sdk-example"))
        .args(["receive", &p("images"), &p("b.bin")])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    child.stdin.take().unwrap().write_all(b"n\n").unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("refused"));
    assert!(!dir.path().join("b.bin").exists());
}

/// Lancement qui doit échouer : rend (stdout, stderr).
fn run_fail(args: &[&str]) -> (String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_vorqalux-sdk-example"))
        .args(args)
        .output()
        .expect("lancement de l'exemple");
    assert!(!out.status.success(), "{args:?} aurait dû échouer");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// Second `receive --store` sur un transfert déjà publié : copie du fichier, code 0.
#[test]
fn cli_second_receive_on_a_finished_store_copies_the_file() {
    let dir = common::tempdir("cli-store");
    let data = common::data(30_000, 0x5EED_0041);
    std::fs::write(dir.path().join("doc.bin"), &data).unwrap();
    let p = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
    run(&["send", &p("doc.bin"), &p("images")]);
    run(&[
        "receive",
        &p("images"),
        &p("a.bin"),
        "--store",
        &p("store"),
        "--yes",
    ]);
    let second = run(&[
        "receive",
        &p("images"),
        &p("b.bin"),
        "--store",
        &p("store"),
        "--yes",
    ]);
    assert!(second.contains("already received"), "{second}");
    assert!(std::fs::read(p("b.bin")).unwrap() == data);
}

/// Dossier d'images non vide : refus avant toute écriture, dossier intact.
#[test]
fn cli_send_refuses_a_folder_that_is_not_empty() {
    let dir = common::tempdir("cli-plein");
    std::fs::write(dir.path().join("x.bin"), common::data(5_000, 5)).unwrap();
    let images = dir.path().join("images");
    std::fs::create_dir(&images).unwrap();
    std::fs::write(images.join("state_000000.pgm"), b"old").unwrap();
    let p = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
    let (_, err) = run_fail(&["send", &p("x.bin"), &p("images")]);
    assert!(err.contains("not empty"), "{err}");
    assert_eq!(std::fs::read_dir(&images).unwrap().count(), 1);
    assert_eq!(
        std::fs::read(images.join("state_000000.pgm")).unwrap(),
        b"old"
    );
}

/// Sortie existante : refus immédiat, avec le chemin, avant tout décodage.
#[test]
fn cli_receive_refuses_an_existing_output_before_decoding() {
    let dir = common::tempdir("cli-sortie");
    std::fs::write(dir.path().join("x.bin"), common::data(5_000, 6)).unwrap();
    std::fs::write(dir.path().join("out.bin"), b"keep").unwrap();
    let p = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
    run(&["send", &p("x.bin"), &p("images")]);
    let (out, err) = run_fail(&["receive", &p("images"), &p("out.bin"), "--yes"]);
    assert!(
        err.contains("out.bin") && err.contains("already exists"),
        "{err}"
    );
    assert!(!out.contains("incoming file"), "décodage commencé : {out}");
    assert_eq!(std::fs::read(p("out.bin")).unwrap(), b"keep");
}

/// Deux fichiers à la suite dans un même dossier : le premier complet est publié, la commande
/// s'arrête avant d'accepter le second (qui fermerait la session du premier).
#[test]
fn cli_receive_keeps_the_first_complete_file() {
    let dir = common::tempdir("cli-deux");
    let small = common::data(20_000, 7);
    std::fs::write(dir.path().join("small.bin"), &small).unwrap();
    std::fs::write(dir.path().join("big.bin"), common::data(200_000, 8)).unwrap();
    let p = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
    run(&["send", &p("small.bin"), &p("i1")]);
    run(&["send", &p("big.bin"), &p("i2")]);
    let mixed = dir.path().join("mixed");
    std::fs::create_dir(&mixed).unwrap();
    for (prefix, sub) in [("a", "i1"), ("b", "i2")] {
        for e in std::fs::read_dir(dir.path().join(sub)).unwrap() {
            let e = e.unwrap();
            let name = format!("{prefix}_{}", e.file_name().to_string_lossy());
            std::fs::rename(e.path(), mixed.join(name)).unwrap();
        }
    }
    let got = run(&["receive", &p("mixed"), &p("out.bin"), "--yes"]);
    assert!(got.contains("small.bin"), "{got}");
    assert!(std::fs::read(p("out.bin")).unwrap() == small);
}
