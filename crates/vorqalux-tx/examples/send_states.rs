//! Exemple minimal d'émission, par la seule façade `vorqalux-tx` : prépare un fichier
//! et écrit un tour complet du carrousel FF1 en images de luminance PGM (une image par état), au
//! lieu de les afficher. Aucun écran : un émetteur réel montre chaque état pendant sa durée de
//! tenue et tourne sans fin jusqu'à l'arrêt volontaire.
//!
//! ```text
//! cargo run -p vorqalux-tx --example send_states -- <fichier> <dossier d'images vide>
//! ```
//!
//! Relu par l'exemple `receive_states` de `vorqalux-rx` ; lancé par les tests du paquet
//! `vorqalux-examples` (`examples/rust/tests/minimal.rs`). Extraits cités dans `docs/sdk/`
//! entre les marqueurs `ANCHOR` (contrôle : `tools/check_sdk_docs.py`).

// ANCHOR: send
use std::error::Error;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use vorqalux_tx::ff1::{
    FastConfig, Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1Renderer, Ff1StateProducer,
};
use vorqalux_tx::{TxConfig, TxSession};

/// Writes one carousel tour of `file` as PGM images in `out_dir`. Returns the number of states.
pub fn send(file: &Path, out_dir: &Path) -> Result<u64, Box<dyn Error>> {
    let stop = AtomicBool::new(false); // set it to true to cancel the preparation
    let session = TxSession::open(file, &TxConfig::default(), &mut |_, _| {}, &stop)?;
    let mut format = Ff1Format::default_for(1280, 720); // frame size in physical pixels
    format.code = 1; // LDPC code 1 (rate 1/2), the default FF1 code
    let tours = FastConfig {
        max_tours: Some(1), // one pass over the file; a real sender loops until stopped
        ..FastConfig::default()
    };
    let counter = 0x5EED; // a real sender draws the first counter at random
    let mut producer = Ff1StateProducer::new(session, format, Ff1CodeSet::Decided, tours, counter)?;
    let geometry = Arc::new(Ff1Geometry::new_in(format, Ff1CodeSet::Decided)?);
    let mut renderer = Ff1Renderer::new(geometry, producer.flags(), producer.tag())?;
    std::fs::create_dir_all(out_dir)?;
    let mut count = 0;
    while !producer.carousel().finished() {
        let state = producer.next_state()?;
        let luma = renderer.render_state(state.counter, &state.payload_refs())?;
        let mut image = format!("P5\n{} {}\n255\n", format.width, format.height).into_bytes();
        image.extend_from_slice(luma); // one byte per pixel, row after row
        std::fs::write(out_dir.join(format!("state_{count:06}.pgm")), image)?;
        count += 1;
    }
    Ok(count)
}
// ANCHOR_END: send

/// Ligne de commande de l'exemple : `<fichier> <dossier d'images>` ; rend le message à afficher.
/// Le dossier doit être vide ou absent : des états d'un autre fichier y seraient relus avec ceux-ci.
pub fn run(args: &[String]) -> Result<String, Box<dyn Error>> {
    let [file, out_dir] = args else {
        return Err("usage: send_states <file> <empty output folder>".into());
    };
    let (file, out_dir) = (Path::new(file), Path::new(out_dir));
    if out_dir.exists() && std::fs::read_dir(out_dir)?.next().is_some() {
        return Err(format!("{}: folder not empty", out_dir.display()).into());
    }
    let count = send(file, out_dir).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(format!("{count} states written to {}", out_dir.display()))
}

#[allow(dead_code)] // inclus aussi comme module par les tests, qui appellent `run`
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(message) => println!("{message}"),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
