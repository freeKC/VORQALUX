//! Boucle complète émission vers réception en mémoire (exemple `round_trip`, inclus comme
//! module) : TEST de bout en bout par les seules façades, sans écran ni caméra, une image perdue
//! sur dix.

#[path = "../examples/round_trip.rs"]
mod round_trip;

mod common;

#[test]
fn round_trip_in_memory() {
    // Deux chunks de 256 Kio, le second incomplet.
    let data = common::data(300_000, 0x5EED_0042);
    let (received, shown) = round_trip::round_trip("round-trip.bin", &data).expect("aller-retour");
    assert!(received == data, "octets reçus différents");
    eprintln!("aller-retour en mémoire : {shown} états montrés");
}

#[test]
fn round_trip_of_an_empty_file() {
    let (received, _) = round_trip::round_trip("empty.bin", &[]).expect("fichier vide");
    assert!(received.is_empty());
}

/// Le `main` de l'exemple, par sa fonction `demo`.
#[test]
fn round_trip_demo_as_run_by_its_main() {
    let message = round_trip::demo().expect("démonstration");
    assert!(
        message.starts_with("300000 bytes received intact"),
        "{message}"
    );
}
