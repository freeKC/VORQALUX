//! Exemple minimal de réception, par la seule façade `vorqalux-rx` : relit un
//! dossier d'images de luminance PGM (celles de l'exemple `send_states` de `vorqalux-tx`, ou les
//! images d'une caméra converties en luminance 8 bits), reconstruit le fichier et le publie après
//! vérification de son SHA-256. Le consentement est donné ici sans question ; une application
//! montre le nom et la taille annoncés et demande l'accord de l'utilisateur.
//!
//! ```text
//! cargo run -p vorqalux-rx --example receive_states -- <dossier d'images> <dossier de réception>
//! ```
//!
//! Lancé par les tests du paquet `vorqalux-examples` (`examples/rust/tests/minimal.rs`).
//! Extraits cités dans `docs/sdk/` entre les marqueurs `ANCHOR` (contrôle :
//! `tools/check_sdk_docs.py`).

// ANCHOR: receive
use std::error::Error;
use std::path::{Path, PathBuf};

use vorqalux_rx::ff1::{
    ff1_limits, Ff1CodeSet, Ff1Ingest, Ff1Receiver, Ff1ReceiverConfig, FrameInput, MAX_RX_WINDOW,
};
use vorqalux_rx::{FinalFile, Receiver};

/// Decodes the camera images `images` (PGM files, in capture order) and publishes the file
/// under the reception folder `store`.
pub fn receive(images: &[PathBuf], store: &Path) -> Result<FinalFile, Box<dyn Error>> {
    let mut decoder = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let receiver = Receiver::open(store, ff1_limits(MAX_RX_WINDOW))?;
    let mut ingest = Ff1Ingest::new(receiver, Ff1CodeSet::Decided);
    for (i, path) in images.iter().enumerate() {
        let (width, height, luma) = read_pgm(path)?;
        let ts_ns = i as i64 * 33_333_333; // capture time given by the camera, here 30 images/s
        let frame = FrameInput {
            index: i as u64,
            ts: Some(ts_ns),
            dropped_before: 0,
            luma: &luma,
            width,
            height,
        };
        let mut states = decoder.push_frame(&frame).states;
        if i + 1 == images.len() {
            states.extend(decoder.flush()); // last image: no more frames will come
        }
        for state in &states {
            ingest.ingest_state(state);
        }
        let rx = ingest.receiver_mut();
        rx.set_time(ts_ns as u64 / 1_000_000); // the receiver's only clock, in milliseconds
        if let Some(m) = rx.pending_manifest() {
            rx.confirm(m.manifest_id)?; // an app shows m.name and m.file_size, then asks
        }
        rx.run_until_idle()?;
    }
    Ok(ingest.receiver_mut().finalize()?) // checks the SHA-256 of the whole file, publishes it
}
// ANCHOR_END: receive

/// Image PGM binaire (P5) en niveaux de gris 8 bits : (largeur, hauteur, pixels) ; les erreurs
/// portent le chemin du fichier.
fn read_pgm(path: &Path) -> Result<(usize, usize, Vec<u8>), Box<dyn Error>> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let bad = || format!("{}: not an 8-bit binary PGM image", path.display());
    let mut fields = Vec::new();
    let mut pos = 0;
    while fields.len() < 4 {
        while bytes.get(pos).is_some_and(u8::is_ascii_whitespace) {
            pos += 1;
        }
        let start = pos;
        while bytes.get(pos).is_some_and(|b| !b.is_ascii_whitespace()) {
            pos += 1;
        }
        if start == pos {
            return Err(bad().into());
        }
        fields.push(String::from_utf8_lossy(&bytes[start..pos]).into_owned());
    }
    let (w, h) = match (fields[1].parse::<usize>(), fields[2].parse::<usize>()) {
        (Ok(w), Ok(h)) => (w, h),
        _ => return Err(bad().into()),
    };
    let pixels = bytes.get(pos + 1..).unwrap_or_default();
    if fields[0] != "P5" || fields[3] != "255" || Some(pixels.len()) != w.checked_mul(h) {
        return Err(bad().into());
    }
    Ok((w, h, pixels.to_vec()))
}

/// Ligne de commande de l'exemple : `<dossier d'images> <dossier de réception>` ; rend le message
/// à afficher. Seuls les fichiers `.pgm` du dossier sont lus, dans l'ordre de leurs noms (un
/// `Thumbs.db` ou un `.DS_Store` est ignoré).
pub fn run(args: &[String]) -> Result<String, Box<dyn Error>> {
    let [in_dir, store] = args else {
        return Err("usage: receive_states <image folder> <reception folder>".into());
    };
    let mut images: Vec<PathBuf> = std::fs::read_dir(in_dir)
        .map_err(|e| format!("{in_dir}: {e}"))?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    images.retain(|p| p.extension().is_some_and(|e| e == "pgm"));
    images.sort();
    if images.is_empty() {
        return Err(format!("{in_dir}: no .pgm image").into());
    }
    let file = receive(&images, Path::new(store))?;
    let sha256: String = file.sha256.iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!(
        "{} ({} bytes, SHA-256 {sha256})",
        file.path.display(),
        file.size
    ))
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
