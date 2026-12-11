//! `vq_ffi_multi_replay` : rejeu de 1 à 8 jeux `vqlab-capture-1` à travers UNE session rapide
//! native multi-sources (`FastSession`, EXPÉRIMENTAL) : un jeu par source, un pipeline par
//! source, un collecteur commun, un récepteur. Sert à rejouer des prises réelles ou synthétiques
//! dans le collecteur et à lire ses statistiques par source et croisées.
//!
//! **REJEU hors ligne** sur PC (prises filmées : REJEU d'images réelles ; jeux de `fast-synth` :
//! SIMULATION) ; ce n'est PAS une mesure du téléphone ni du temps réel. Les jeux sont soumis
//! sans cadence, avec contre-pression (jamais plus de `--inflight` images en attente par source :
//! aucune image retirée ni refusée), dans l'ordre `--order` :
//!
//! * `sequential` (défaut) : toutes les images de la source 0, puis celles de la source 1, etc.
//!   (prises SUCCESSIVES d'une émission continue : c'est leur ordre réel) ;
//! * `interleaved` : une image de chaque source à tour de rôle.
//!
//! ```text
//! vq_ffi_multi_replay --store DIR --source JEU[:DÉBUT:FIN] [--source …] [--config JSON]
//!                     [--order sequential|interleaved] [--inflight N] [--out FICHIER.json]
//! ```
//!
//! Le bilan donne aussi le chronométrage du collecteur (`FastSession::fusion_timing`,
//! EXPÉRIMENTAL) : appels de `MultiCollector::ingest_state`, durée cumulée, plus long appel ; il
//! n'entre pas dans le JSON de `--out` (résultat de la finalisation, format inchangé).
//!
//! `DÉBUT:FIN` : tranche d'images `[DÉBUT, FIN)` du jeu (rang des lignes de `frames.jsonl`).
//! `--config` : JSON de `nativeFastCreate` (défaut : `{"accept":"first","degrade":false,
//! "input_queue":64,"standby_after_frames":0}` : veille coupée ; elle se décide sur des images
//! traitées, mais un rejeu sans cadence n'a pas le rythme d'une caméra). Le magasin `--store` doit être absent ou vide. Code de sortie : 0 PASS,
//! 2 INCOMPLETE, 3 autre statut, 1 erreur.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use vorqalux_cli::capture::{CaptureReader, FrameRecord};
use vq_ffi::session::fast::{FastFrame, FastSession, FastSubmit};
use vq_rx::multi::ObservationMeta;

struct SourceArg {
    capture: PathBuf,
    range: Option<(u64, u64)>,
}

struct Args {
    store: PathBuf,
    sources: Vec<SourceArg>,
    config: String,
    interleaved: bool,
    inflight: u64,
    out: Option<PathBuf>,
}

fn usage() -> String {
    "usage : vq_ffi_multi_replay --store DIR --source JEU[:DÉBUT:FIN] [--source …] \
     [--config JSON] [--order sequential|interleaved] [--inflight N] [--out FICHIER.json]"
        .into()
}

fn parse_source(v: &str) -> Result<SourceArg, String> {
    // Chemin Windows possible (lettre de lecteur suivie de « : ») : la tranche est cherchée à la
    // fin seulement.
    let parts: Vec<&str> = v.rsplitn(3, ':').collect();
    if parts.len() == 3 {
        if let (Ok(b), Ok(e)) = (parts[1].parse::<u64>(), parts[0].parse::<u64>()) {
            if b >= e {
                return Err(format!("--source {v} : tranche vide"));
            }
            return Ok(SourceArg {
                capture: PathBuf::from(parts[2]),
                range: Some((b, e)),
            });
        }
    }
    Ok(SourceArg {
        capture: PathBuf::from(v),
        range: None,
    })
}

fn parse() -> Result<Args, String> {
    let mut a = Args {
        store: PathBuf::new(),
        sources: Vec::new(),
        config: r#"{"accept":"first","degrade":false,"input_queue":64,"standby_after_frames":0}"#
            .into(),
        interleaved: false,
        inflight: 8,
        out: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut val = || {
            it.next()
                .ok_or_else(|| format!("{k} : valeur manquante\n{}", usage()))
        };
        match k.as_str() {
            "--store" => a.store = PathBuf::from(val()?),
            "--source" => a.sources.push(parse_source(&val()?)?),
            "--config" => a.config = val()?,
            "--order" => {
                a.interleaved = match val()?.as_str() {
                    "sequential" => false,
                    "interleaved" => true,
                    o => return Err(format!("--order {o} : sequential ou interleaved")),
                }
            }
            "--inflight" => {
                a.inflight = val()?.parse().map_err(|_| "--inflight : entier attendu")?;
                if a.inflight == 0 {
                    return Err("--inflight : au moins 1".into());
                }
            }
            "--out" => a.out = Some(PathBuf::from(val()?)),
            "-h" | "--help" => return Err(usage()),
            o => return Err(format!("argument inconnu : {o}\n{}", usage())),
        }
    }
    if a.store.as_os_str().is_empty() || a.sources.is_empty() || a.sources.len() > 8 {
        return Err(usage());
    }
    Ok(a)
}

/// Lecteur d'un jeu limité à sa tranche.
struct Feed {
    reader: CaptureReader,
    range: Option<(u64, u64)>,
    buf: Vec<u8>,
    done: bool,
    sent: u64,
}

impl Feed {
    fn next(&mut self) -> Result<Option<FrameRecord>, String> {
        if self.done {
            return Ok(None);
        }
        loop {
            let Some(rec) = self.reader.next_record().map_err(|e| e.to_string())? else {
                self.done = true;
                return Ok(None);
            };
            let Ok(rec) = rec else { continue };
            if let Some((b, e)) = self.range {
                if rec.rank >= e {
                    self.done = true;
                    return Ok(None);
                }
                if rec.rank < b {
                    continue;
                }
            }
            self.reader
                .read_luma(&rec, &mut self.buf)
                .map_err(|e| format!("image {} : {e}", rec.rank))?;
            return Ok(Some(rec));
        }
    }
}

/// Attend que la source `i` ait moins de `limit` images acceptées non traitées.
fn backpressure(s: &FastSession, i: usize, limit: u64) -> Result<(), String> {
    let t = Instant::now();
    loop {
        let v = s.snapshot().map_err(|e| e.to_string())?;
        let f = &v.sources[i].frames;
        if f.accepted.saturating_sub(f.processed) < limit {
            return Ok(());
        }
        if t.elapsed() > Duration::from_secs(120) {
            return Err(format!("source {i} : aucune image traitée en 120 s"));
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn run(a: &Args) -> Result<String, String> {
    if std::fs::read_dir(&a.store).is_ok_and(|mut d| d.next().is_some()) {
        return Err(format!("{} n'est pas vide", a.store.display()));
    }
    let mut feeds = Vec::new();
    for s in &a.sources {
        let reader = CaptureReader::open(&s.capture).map_err(|e| e.to_string())?;
        eprintln!(
            "source {} : {} ({} × {}){}",
            feeds.len(),
            s.capture.display(),
            reader.meta.width,
            reader.meta.height,
            s.range
                .map(|(b, e)| format!(", images [{b}, {e})"))
                .unwrap_or_default()
        );
        feeds.push(Feed {
            reader,
            range: s.range,
            buf: Vec::new(),
            done: false,
            sent: 0,
        });
    }
    let session = FastSession::create(&a.store, &a.config).map_err(|e| e.to_string())?;
    for (i, f) in feeds.iter().enumerate().skip(1) {
        let json = format!(
            r#"{{"input_queue": {}, "info": {{"width": {}, "height": {}, "label": "jeu {i}"}}}}"#,
            session.config().input_queue,
            f.reader.meta.width,
            f.reader.meta.height
        );
        session
            .declare_source(i as u32, &json)
            .map_err(|e| e.to_string())?;
    }
    let t0 = Instant::now();
    let mut last_print = Instant::now();
    let mut refused = 0u64;
    loop {
        let mut any = false;
        for i in 0..feeds.len() {
            if !a.interleaved && feeds[..i].iter().any(|f| !f.done) {
                break;
            }
            let Some(rec) = feeds[i].next()? else {
                continue;
            };
            any = true;
            backpressure(&session, i, a.inflight)?;
            let f = &feeds[i];
            let (w, h) = (f.reader.meta.width, f.reader.meta.height);
            let meta = ObservationMeta {
                capture_number: Some(rec.index),
                timestamp_ns: rec.sensor_timestamp_ns,
                exposure_ns: rec.exposure_ns,
                iso: rec.iso.and_then(|x| u32::try_from(x).ok()),
                rolling_shutter_skew_ns: rec.rolling_shutter_skew_ns,
                ..ObservationMeta::default()
            };
            let r = session.submit_source(
                i as u32,
                &FastFrame {
                    luma: &f.buf,
                    width: w as u32,
                    height: h as u32,
                    row_stride: w as u32,
                    pixel_stride: 1,
                    timestamp_ns: rec.sensor_timestamp_ns,
                    frame_number: Some(rec.index),
                    dropped_before: Some(rec.dropped_before.unwrap_or(0)),
                },
                &meta,
            );
            if r != FastSubmit::Accepted {
                refused += 1;
            }
            feeds[i].sent += 1;
            if last_print.elapsed() > Duration::from_secs(5) {
                last_print = Instant::now();
                if let Ok(v) = session.snapshot() {
                    let p = v.progress.as_ref().map_or(0, |p| p.verified);
                    eprintln!(
                        "[{:.0} s] {} images soumises, {} états, {} blocs, {p} chunk(s) prouvé(s)",
                        t0.elapsed().as_secs_f64(),
                        v.frames.submitted,
                        v.states.decoded,
                        v.blocks.decoded
                    );
                }
            }
            if a.interleaved {
                continue;
            }
            break;
        }
        if !any && feeds.iter().all(|f| f.done) {
            break;
        }
    }
    let fin = session.finalize().map_err(|e| e.to_string())?;
    let v = &fin.snapshot;
    println!("statut : {} ({})", fin.status, fin.reason);
    println!(
        "nature : REJEU hors ligne sur PC, {} source(s), ordre {}, {:.1} s ; images refusées {refused}",
        feeds.len(),
        if a.interleaved {
            "entrelacé"
        } else {
            "successif"
        },
        t0.elapsed().as_secs_f64()
    );
    if let Some(f) = &fin.final_file {
        println!(
            "fichier : {} octets, SHA-256 relu {}",
            f.size,
            f.sha256_reread.as_deref().unwrap_or("-")
        );
    }
    if let Some(p) = &v.progress {
        println!("chunks prouvés : {} / {}", p.verified, p.chunk_count);
    }
    for (src, fs) in v.sources.iter().zip(&feeds) {
        let st = v.fusion.sources.iter().find(|s| s.source.0 == src.index);
        println!(
            "source {} : {} images, {} états, {} / {} blocs ; {}",
            src.index,
            fs.sent,
            src.states.decoded,
            src.blocks.decoded,
            src.blocks.shown,
            match st {
                Some(s) => format!(
                    "symboles {} : nouveaux {} (session {}, tampon {}), doublons de soi {}, d'une \
                     autre source {}, non attribuables {}, chunk déjà prouvé {}, autres {} ; \
                     autre émission {} ; états exclusifs {}, partagés {}",
                    s.symbols,
                    s.symbols_new,
                    s.symbols_stored,
                    s.symbols_buffered,
                    s.symbols_dup_self,
                    s.symbols_dup_other,
                    s.symbols_dup_unattributed,
                    s.symbols_for_verified,
                    s.symbols_other,
                    s.symbols_other_emission,
                    s.states_exclusive,
                    s.states_shared
                ),
                None => "aucun état remis au collecteur".into(),
            }
        );
    }
    let f = &v.fusion;
    println!(
        "collecteur : {} états distincts, {} communs, {} vus par une seule source ; \
         contradictions {} ; recouvrement des symboles {:?} ; des états {:?}",
        f.states_distinct,
        f.states_common,
        f.states_single,
        f.contradictions,
        f.overlap_symbols,
        f.overlap_states
    );
    // Chronométrage du collecteur (EXPÉRIMENTAL, ACC-02) : accesseur Rust, absent du JSON.
    let ft = session.fusion_timing().map_err(|e| e.to_string())?;
    println!(
        "chronométrage du collecteur (ingest_state) : {} appels, {} ns cumulés ({:.3} ms), \
         maximum {} ns, moyenne {}",
        ft.calls,
        ft.total_ns,
        ft.total_ns as f64 / 1e6,
        ft.max_ns,
        ft.mean_ns()
            .map_or_else(|| "-".into(), |m| format!("{:.0} ns", m))
    );
    if let Some(out) = &a.out {
        let j = serde_json::to_string_pretty(&fin).map_err(|e| e.to_string())?;
        std::fs::write(out, j).map_err(|e| format!("{} : {e}", out.display()))?;
    }
    Ok(fin.status)
}

fn main() -> ExitCode {
    let a = match parse() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    match run(&a) {
        Ok(s) if s == "PASS" => ExitCode::SUCCESS,
        Ok(s) if s == "INCOMPLETE" => ExitCode::from(2),
        Ok(_) => ExitCode::from(3),
        Err(e) => {
            eprintln!("erreur : {e}");
            ExitCode::from(1)
        }
    }
}
