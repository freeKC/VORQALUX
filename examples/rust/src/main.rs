//! Exemple de ligne de commande sur les seules API publiques des SDK Rust, à côté de la CLI de
//! recherche `apps/cli` : `send` écrit les états d'un fichier en images PGM dans un dossier vide,
//! `receive` relit un dossier d'images et reconstruit le fichier. Dépendances normales : `vorqalux-tx` et `vorqalux-rx`, rien d'autre (DEP-4).
//!
//! Le dossier d'images remplace ici l'écran et la caméra : c'est un essai logiciel (TEST), pas
//! une transmission optique. Les messages et les noms de sous-commandes sont en anglais, avec
//! leurs équivalents français (`envoyer`, `recevoir`), pour des intégrateurs de toute langue.

use std::error::Error;
use std::fs::File;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use vorqalux_rx::ff1::{ff1_limits, Ff1Ingest, Ff1Receiver, Ff1ReceiverConfig, FrameInput};
use vorqalux_rx::{MemoryStorage, Receiver, RxState};
use vorqalux_tx::ff1::{FastConfig, Ff1Format, Ff1Geometry, Ff1Renderer, Ff1StateProducer};
use vorqalux_tx::{TxConfig, TxSession};

const USAGE: &str = "usage:
  vorqalux-sdk-example send <file> <image folder> [--size WIDTHxHEIGHT] [--tours N]
  vorqalux-sdk-example receive <image folder> <output file> [--store FOLDER] [--yes]
(French aliases: envoyer, recevoir)";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("send" | "envoyer") => send(&args[1..]),
        Some("receive" | "recevoir") => receive(&args[1..]),
        _ => Err(USAGE.into()),
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

/// `send <file> <image folder>`: one PGM image per optical state.
fn send(args: &[String]) -> Result<(), Box<dyn Error>> {
    let (paths, options) = split(args, &["--size", "--tours"], &[])?;
    let [file, out_dir] = paths.as_slice() else {
        return Err(USAGE.into());
    };
    let (width, height) = match options.get("--size") {
        Some(s) => s.split_once('x').ok_or("--size: WIDTHxHEIGHT expected")?,
        None => ("1280", "720"),
    };
    let (width, height) = (
        width.parse().map_err(|_| "--size: WIDTHxHEIGHT expected")?,
        height
            .parse()
            .map_err(|_| "--size: WIDTHxHEIGHT expected")?,
    );
    let mut format = Ff1Format::default_for(width, height);
    format.code = 1;
    let tours: u32 = options.get("--tours").map_or(Ok(1), |t| t.parse())?;
    if tours == 0 {
        return Err("--tours: 1 or more".into());
    }
    let config = FastConfig {
        max_tours: Some(tours),
        ..FastConfig::default()
    };
    // Old states left in the folder would be read as part of this file: refuse before writing.
    let out_dir = Path::new(out_dir);
    if out_dir.exists() && std::fs::read_dir(out_dir)?.next().is_some() {
        return Err(format!(
            "{}: folder not empty, choose an empty or new one",
            out_dir.display()
        )
        .into());
    }

    let cancel = AtomicBool::new(false);
    let mut progress = |done: u64, total: u64| eprint!("\rpreparing {done}/{total} bytes");
    let session = TxSession::open(
        Path::new(file),
        &TxConfig::default(),
        &mut progress,
        &cancel,
    )
    .map_err(|e| format!("{file}: {e}"))?;
    eprintln!();
    println!(
        "file: {} bytes, SHA-256 {}",
        session.prepared().file_size,
        hex(&session.prepared().file_sha256)
    );
    let counter = std::process::id().wrapping_mul(0x9E37_79B9); // any start value works
    let codes = vorqalux_tx::ff1::Ff1CodeSet::Decided;
    let mut producer = Ff1StateProducer::new(session, format, codes, config, counter)?;
    let geometry = Arc::new(Ff1Geometry::new_in(format, codes)?);
    let mut renderer = Ff1Renderer::new(geometry, producer.flags(), producer.tag())?;
    std::fs::create_dir_all(out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    let mut count = 0u64;
    while !producer.carousel().finished() {
        let state = producer.next_state()?;
        let luma = renderer.render_state(state.counter, &state.payload_refs())?;
        let mut image = format!("P5\n{} {}\n255\n", format.width, format.height).into_bytes();
        image.extend_from_slice(luma);
        let path = out_dir.join(format!("state_{count:06}.pgm"));
        std::fs::write(&path, image).map_err(|e| format!("{}: {e}", path.display()))?;
        count += 1;
    }
    println!(
        "{count} states of {}x{} pixels written to {}",
        format.width,
        format.height,
        out_dir.display()
    );
    Ok(())
}

/// `receive <image folder> <output file>`: decodes the images, asks for consent, checks the
/// SHA-256, then writes the file (never over an existing file).
fn receive(args: &[String]) -> Result<(), Box<dyn Error>> {
    let (paths, options) = split(args, &["--store"], &["--yes"])?;
    let [in_dir, output] = paths.as_slice() else {
        return Err(USAGE.into());
    };
    // Checked now, so that no decoding work is lost on a name that cannot be used.
    if Path::new(output).exists() {
        return Err(format!("{output}: already exists, choose another output file").into());
    }
    let mut images: Vec<PathBuf> = std::fs::read_dir(in_dir)
        .map_err(|e| format!("{in_dir}: {e}"))?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    images.retain(|p| p.extension().is_some_and(|e| e == "pgm"));
    images.sort();
    if images.is_empty() {
        return Err(format!("{in_dir}: no .pgm image").into());
    }

    // ANCHOR: storage
    // A folder store keeps the verified parts on disk: a later run resumes from them.
    let limits = ff1_limits(vorqalux_rx::ff1::MAX_RX_WINDOW);
    let receiver = match options.get("--store") {
        Some(dir) => Receiver::open(Path::new(dir), limits)?,
        None => Receiver::with_storage(Box::new(MemoryStorage::new()), limits)?,
    };
    // ANCHOR_END: storage
    let codes = vorqalux_rx::ff1::Ff1CodeSet::Decided;
    let mut ingest = Ff1Ingest::new(receiver, codes);
    let mut decoder = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let ask = !options.contains_key("--yes");
    // The receiver keeps time only through set_time. Images read from files carry no capture
    // time, so the wall clock since the start of the command stands in for it.
    let started = Instant::now();
    let mut done_early = false;
    for (i, path) in images.iter().enumerate() {
        let (width, height, luma) = read_pgm(path)?;
        let frame = FrameInput {
            index: i as u64,
            ts: None, // no capture time: the images come from files
            dropped_before: 0,
            luma: &luma,
            width,
            height,
        };
        for state in decoder.push_frame(&frame).states {
            ingest.ingest_state(&state);
        }
        let rx = ingest.receiver_mut();
        consent_and_decode(rx, started.elapsed().as_millis() as u64, ask)?;
        // Stop at the first complete file: confirming another offer would close this session.
        if matches!(rx.state(), RxState::FinalVerify | RxState::Complete) {
            done_early = true;
            break;
        }
    }
    if !done_early {
        for state in decoder.flush() {
            ingest.ingest_state(&state);
        }
    }
    let rx = ingest.receiver_mut();
    consent_and_decode(rx, started.elapsed().as_millis() as u64, ask)?;
    // ANCHOR: publish
    match rx.state() {
        // Every chunk verified: hash the whole file, compare with the manifest, publish.
        RxState::FinalVerify => drop(rx.finalize()?),
        // With --store, a transfer finished by an earlier run is taken up again as it is.
        RxState::Complete => println!("already received by an earlier run, copying it"),
        _ => {
            let s = rx.snapshot();
            return Err(match s.manifest {
                Some(m) => format!(
                    "{:?} incomplete: {} of {} bytes verified, show more images",
                    m.name, s.verified_bytes, m.file_size
                ),
                None => format!("no VORQALUX file found in {} images", images.len()),
            }
            .into());
        }
    }
    let info = rx.snapshot().manifest.ok_or("no accepted file")?;
    let mut out = File::create_new(output).map_err(|e| format!("{output}: {e}"))?;
    std::io::copy(&mut rx.open_final_file()?, &mut out)?;
    out.sync_all()?;
    // ANCHOR_END: publish
    println!(
        "received {} ({} bytes, SHA-256 {}) into {output}",
        info.safe_name,
        info.file_size,
        hex(&info.file_sha256)
    );
    Ok(())
}

// ANCHOR: consent
/// Consent: the receiver waits for `confirm` before it starts receiving a new file.
fn consent_and_decode(rx: &mut Receiver, now_ms: u64, ask: bool) -> Result<(), Box<dyn Error>> {
    rx.set_time(now_ms);
    if let Some(m) = rx.pending_manifest() {
        // The name comes from the sender: show it, never use it as a path.
        println!("incoming file: {:?}, {} bytes", m.name, m.file_size);
        if ask {
            print!("accept? [y/N] ");
            std::io::stdout().flush()?;
            let mut answer = String::new();
            std::io::stdin().lock().read_line(&mut answer)?;
            if !answer.trim().eq_ignore_ascii_case("y") {
                return Err("refused".into());
            }
        }
        rx.confirm(m.manifest_id)?;
    }
    rx.run_until_idle()?;
    Ok(())
}
// ANCHOR_END: consent

/// Options lues sur la ligne de commande : nom vers valeur (vide pour un drapeau).
type Options<'a> = std::collections::HashMap<&'a str, &'a str>;

/// Sépare les chemins des options (`--nom valeur` ou drapeau seul).
fn split<'a>(
    args: &'a [String],
    valued: &[&str],
    flags: &[&str],
) -> Result<(Vec<&'a str>, Options<'a>), Box<dyn Error>> {
    let (mut paths, mut options) = (Vec::new(), Options::new());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if valued.contains(&a.as_str()) {
            let v = it.next().ok_or_else(|| format!("{a}: value expected"))?;
            options.insert(a.as_str(), v.as_str());
        } else if flags.contains(&a.as_str()) {
            options.insert(a.as_str(), "");
        } else if a.starts_with("--") {
            return Err(format!("unknown option {a}\n{USAGE}").into());
        } else {
            paths.push(a.as_str());
        }
    }
    Ok((paths, options))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Image PGM binaire (P5) en niveaux de gris 8 bits : (largeur, hauteur, pixels) ; les erreurs
/// portent le chemin du fichier.
fn read_pgm(path: &Path) -> Result<(usize, usize, Vec<u8>), Box<dyn Error>> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse_pgm(&bytes)
        .ok_or_else(|| format!("{}: not an 8-bit binary PGM image", path.display()).into())
}

fn parse_pgm(bytes: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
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
            return None;
        }
        fields.push(std::str::from_utf8(&bytes[start..pos]).ok()?);
    }
    let (w, h): (usize, usize) = (fields[1].parse().ok()?, fields[2].parse().ok()?);
    let pixels = bytes.get(pos + 1..).unwrap_or_default();
    if fields[0] != "P5" || fields[3] != "255" || pixels.len() != w.checked_mul(h)? {
        return None;
    }
    Some((w, h, pixels.to_vec()))
}
