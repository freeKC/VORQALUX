//! Exécute les exemples minimaux des façades tels quels, inclus comme modules :
//! `crates/vorqalux-tx/examples/send_states.rs` écrit les états d'un fichier en images PGM,
//! `crates/vorqalux-rx/examples/receive_states.rs` les relit et publie le fichier. TEST logiciel
//! sans écran ni caméra ; dossiers temporaires sous CARGO_TARGET_TMPDIR (quelques Mio).

#[path = "../../../crates/vorqalux-tx/examples/send_states.rs"]
mod send_states;

#[path = "../../../crates/vorqalux-rx/examples/receive_states.rs"]
mod receive_states;

mod common;

#[test]
fn minimal_send_then_receive() {
    let dir = common::tempdir("minimal");
    let data = common::data(40_000, 0x5EED_0013);
    let file = dir.path().join("report.bin");
    std::fs::write(&file, &data).unwrap();

    let images = dir.path().join("images");
    let states = send_states::send(&file, &images).expect("émission");
    assert!(states > 0);
    assert_eq!(std::fs::read_dir(&images).unwrap().count() as u64, states);

    let mut frames: Vec<_> = std::fs::read_dir(&images)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    frames.sort();
    let done = receive_states::receive(&frames, &dir.path().join("rx")).expect("réception");
    assert_eq!(done.size, data.len() as u64);
    assert_eq!(done.safe_name, "report.bin");
    assert_eq!(done.sha256, common::sha256_of_tx(&file));
    assert!(
        std::fs::read(&done.path).unwrap() == data,
        "fichier publié différent"
    );
    eprintln!(
        "exemples minimaux : {states} états pour {} octets",
        data.len()
    );
}

fn args(v: &[&std::path::Path]) -> Vec<String> {
    v.iter().map(|p| p.to_string_lossy().into_owned()).collect()
}

/// Les `main` des deux exemples, par leur fonction `run` : lecture des arguments, dossier lu et
/// trié, fichiers étrangers ignorés, dossier d'images non vide refusé.
#[test]
fn minimal_examples_from_their_command_line() {
    let dir = common::tempdir("minimal-run");
    let data = common::data(25_000, 0x5EED_0014);
    let file = dir.path().join("note.txt");
    std::fs::write(&file, &data).unwrap();
    let images = dir.path().join("images");

    let message = send_states::run(&args(&[&file, &images])).expect("émission");
    assert!(message.contains("states written"), "{message}");
    // Fichiers que Windows et macOS déposent dans un dossier : ignorés par la réception.
    std::fs::write(images.join("Thumbs.db"), b"\x00\x01").unwrap();
    std::fs::write(images.join(".DS_Store"), b"junk").unwrap();

    let message =
        receive_states::run(&args(&[&images, &dir.path().join("rx")])).expect("réception");
    assert!(
        message.contains(&common::hex(&common::sha256_of_tx(&file))),
        "{message}"
    );

    // Dossier non vide : refus avant toute écriture.
    let err = send_states::run(&args(&[&file, &images]))
        .unwrap_err()
        .to_string();
    assert!(err.contains("not empty"), "{err}");
}

/// Erreurs courantes : le message nomme le chemin en cause.
#[test]
fn minimal_examples_name_the_path_in_errors() {
    let dir = common::tempdir("minimal-err");
    let absent = dir.path().join("absent");
    let err = receive_states::run(&args(&[&absent, &dir.path().join("rx")]))
        .unwrap_err()
        .to_string();
    assert!(err.contains("absent"), "{err}");
    let err = send_states::run(&args(&[&absent, &dir.path().join("img")]))
        .unwrap_err()
        .to_string();
    assert!(err.contains("absent"), "{err}");
    let bad = dir.path().join("bad");
    std::fs::create_dir(&bad).unwrap();
    std::fs::write(bad.join("x.pgm"), b"P5\n").unwrap();
    let err = receive_states::run(&args(&[&bad, &dir.path().join("rx")]))
        .unwrap_err()
        .to_string();
    assert!(err.contains("x.pgm") && err.contains("PGM"), "{err}");
    assert!(send_states::run(&[]).is_err());
}
