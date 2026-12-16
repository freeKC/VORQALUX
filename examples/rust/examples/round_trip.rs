//! Boucle complète émission vers réception EN MÉMOIRE, sans écran ni caméra (TEST logiciel, pas
//! une mesure optique) : la façade `vorqalux-tx` émet une source en mémoire en états FF1 ; chaque
//! état passe à la façade `vorqalux-rx` comme une image de caméra idéale, qui perd une image sur
//! dix ; le récepteur travaille sur un stockage en mémoire et publie le fichier après
//! vérification du SHA-256. Sert de test de bout en bout (`examples/rust/tests/round_trip.rs`).
//!
//! ```text
//! cargo run -p vorqalux-examples --example round_trip
//! ```

// ANCHOR: round_trip
use std::error::Error;
use std::io::Read;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use vorqalux_rx::ff1::{
    ff1_limits, Ff1Ingest, Ff1Receiver, Ff1ReceiverConfig, FrameInput, MAX_RX_WINDOW,
};
use vorqalux_rx::{MemoryStorage, Receiver, RxState};
use vorqalux_tx::content::MemorySource;
use vorqalux_tx::ff1::{Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1Renderer, Ff1StateProducer};
use vorqalux_tx::{TxConfig, TxSession};

/// Sends `data` under the name `name` and receives it through an ideal camera that loses one
/// frame in ten. Returns the received bytes and the number of states shown.
pub fn round_trip(name: &str, data: &[u8]) -> Result<(Vec<u8>, u32), Box<dyn Error>> {
    // Sender: prepare the source (SHA-256, Merkle tree, manifest), then produce states.
    let source = Box::new(MemorySource::new(data.to_vec()));
    let no_cancel = AtomicBool::new(false);
    let session = TxSession::from_source(
        name,
        source,
        &TxConfig::default(),
        &mut |_, _| {},
        &no_cancel,
    )?;
    let sha256 = session.prepared().file_sha256;
    let mut format = Ff1Format::default_for(1280, 720);
    format.code = 1;
    let mut producer =
        Ff1StateProducer::new(session, format, Ff1CodeSet::Decided, Default::default(), 7)?;
    let geometry = Arc::new(Ff1Geometry::new_in(format, Ff1CodeSet::Decided)?);
    let mut renderer = Ff1Renderer::new(geometry, producer.flags(), producer.tag())?;

    // Receiver: decoder of camera images, then the persistent receiver, here in memory.
    let mut decoder = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let storage = Box::new(MemoryStorage::new());
    let receiver = Receiver::with_storage(storage, ff1_limits(MAX_RX_WINDOW))?;
    let mut ingest = Ff1Ingest::new(receiver, vorqalux_rx::ff1::Ff1CodeSet::Decided);

    for shown in 0..10_000u32 {
        let state = producer.next_state()?;
        let luma = renderer.render_state(state.counter, &state.payload_refs())?;
        if shown % 10 == 9 {
            continue; // this frame never reaches the camera
        }
        let frame = FrameInput {
            index: u64::from(shown),
            ts: Some(i64::from(shown) * 66_666_667),
            dropped_before: 0,
            luma,
            width: usize::from(format.width),
            height: usize::from(format.height),
        };
        for decoded in decoder.push_frame(&frame).states {
            ingest.ingest_state(&decoded);
        }
        let rx = ingest.receiver_mut();
        rx.set_time(u64::from(shown) * 67);
        if let Some(m) = rx.pending_manifest() {
            rx.confirm(m.manifest_id)?; // an app asks the user first
        }
        rx.run_until_idle()?;
        if rx.state() == RxState::FinalVerify {
            let done = rx.finalize()?; // checks the SHA-256 of the whole file, then publishes
            if done.sha256 != sha256 {
                return Err("published file differs from the file sent".into());
            }
            let mut bytes = Vec::new();
            rx.open_final_file()?.read_to_end(&mut bytes)?;
            return Ok((bytes, shown + 1));
        }
    }
    Err("file not complete after 10 000 states".into())
}
// ANCHOR_END: round_trip

/// Démonstration de la commande : 300 000 octets pseudo-aléatoires (deux chunks de 256 Kio, le
/// second incomplet), envoyés puis reçus ; rend le message à afficher.
pub fn demo() -> Result<String, Box<dyn Error>> {
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let data: Vec<u8> = (0..300_000)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 32) as u8
        })
        .collect();
    let (received, shown) = round_trip("example.bin", &data)?;
    if received != data {
        return Err("received bytes differ from the bytes sent".into());
    }
    Ok(format!(
        "{} bytes received intact after {shown} states",
        received.len()
    ))
}

#[allow(dead_code)] // inclus aussi comme module par les tests, qui appellent `demo`
fn main() {
    match demo() {
        Ok(message) => println!("{message}"),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
