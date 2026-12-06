//! `vq_ffi_fast_replay` — rejeu d'un jeu `vqlab-capture-1` (meta.json, frames.jsonl, luma.raw)
//! à travers la session rapide native `FastSession`, exactement comme le ferait le fil caméra de
//! l'application : une image à la fois, à la cadence de ses horodatages capteur (accélérée d'un
//! facteur `--speed`) ou sans cadence (`--free`), sans jamais attendre le pipeline. À la fin :
//! finalisation, résumé lisible, bilan JSON complet (`--out`), empreintes du décodage comparées
//! aux valeurs attendues.
//!
//! **REJEU hors ligne** d'images enregistrées (rafale filmée : REJEU d'images réelles ; jeu de
//! `fast-synth` : SIMULATION) ; sur PC, ce n'est PAS une mesure du téléphone. Sert à comparer
//! le cœur natif à la chaîne de la CLI et de modèle au banc de rejeu de l'application.
//!
//! ```text
//! vq_ffi_fast_replay --capture DIR --store DIR [--config JSON] [--speed X | --free]
//!                    [--loops N] [--no-preload] [--trace FICHIER.jsonl] [--out FICHIER.json]
//!                    [--expect-decode SHA256] [--expect-blocks SHA256] [--expect-states N]
//!                    [--expect-blocks-decoded N] [--resume]
//! ```
//!
//! `--config` : JSON de `nativeFastCreate` (défaut `{"accept":"first","fingerprint":true}`).
//! `--loops N` : rejoue le jeu N fois de suite (numéros d'image et horodatages décalés pour
//! rester croissants ; chaque retour au début est un recul du compteur d'état, donc une nouvelle
//! époque, comme le banc `vq_fast_bench realtime` : `back_tolerance` vaut alors 4 si `--config`
//! ne le fixe pas). Le magasin `--store` doit être absent ou vide, sauf
//! `--resume` (reprise d'une session persistée).

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use vorqalux_cli::capture::{CaptureReader, FrameRecord};
use vq_ffi::session::fast::{FastFinal, FastFrame, FastSession, FastSubmit};

struct Args {
    capture: PathBuf,
    store: PathBuf,
    config: String,
    speed: Option<f64>,
    loops: u32,
    preload: bool,
    trace: Option<PathBuf>,
    out: Option<PathBuf>,
    expect_decode: Option<String>,
    expect_blocks: Option<String>,
    expect_states: Option<u64>,
    expect_blocks_decoded: Option<u64>,
    resume: bool,
}

fn usage() -> String {
    "usage : vq_ffi_fast_replay --capture DIR --store DIR [--config JSON] [--speed X | --free] \
     [--loops N] [--no-preload] [--trace FICHIER] [--out FICHIER] [--expect-decode SHA256] \
     [--expect-blocks SHA256] [--expect-states N] [--expect-blocks-decoded N] [--resume]"
        .into()
}

fn parse() -> Result<Args, String> {
    let mut a = Args {
        capture: PathBuf::new(),
        store: PathBuf::new(),
        config: r#"{"accept":"first","fingerprint":true}"#.into(),
        speed: Some(1.0),
        loops: 1,
        preload: true,
        trace: None,
        out: None,
        expect_decode: None,
        expect_blocks: None,
        expect_states: None,
        expect_blocks_decoded: None,
        resume: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut val = || {
            it.next()
                .ok_or_else(|| format!("{k} : valeur manquante\n{}", usage()))
        };
        match k.as_str() {
            "--capture" => a.capture = PathBuf::from(val()?),
            "--store" => a.store = PathBuf::from(val()?),
            "--config" => a.config = val()?,
            "--speed" => {
                let x: f64 = val()?.parse().map_err(|_| "--speed : nombre attendu")?;
                if !(x.is_finite() && x > 0.0) {
                    return Err("--speed : facteur positif attendu".into());
                }
                a.speed = Some(x);
            }
            "--free" => a.speed = None,
            "--loops" => {
                a.loops = val()?.parse().map_err(|_| "--loops : entier attendu")?;
                if a.loops == 0 {
                    return Err("--loops : au moins 1".into());
                }
            }
            "--no-preload" => a.preload = false,
            "--trace" => a.trace = Some(PathBuf::from(val()?)),
            "--out" => a.out = Some(PathBuf::from(val()?)),
            "--expect-decode" => a.expect_decode = Some(val()?.to_lowercase()),
            "--expect-blocks" => a.expect_blocks = Some(val()?.to_lowercase()),
            "--expect-states" => {
                a.expect_states = Some(val()?.parse().map_err(|_| "--expect-states : entier")?)
            }
            "--expect-blocks-decoded" => {
                a.expect_blocks_decoded = Some(
                    val()?
                        .parse()
                        .map_err(|_| "--expect-blocks-decoded : entier")?,
                )
            }
            "--resume" => a.resume = true,
            "-h" | "--help" => return Err(usage()),
            other => return Err(format!("argument inconnu : {other}\n{}", usage())),
        }
    }
    if a.capture.as_os_str().is_empty() || a.store.as_os_str().is_empty() {
        return Err(usage());
    }
    Ok(a)
}

/// Images du jeu : préchargées, ou relues à la demande.
enum Source {
    Preloaded(Vec<(FrameRecord, Vec<u8>)>),
    Stream(Box<CaptureReader>, Vec<u8>),
}

fn read_next(r: &mut CaptureReader, buf: &mut Vec<u8>) -> Result<Option<FrameRecord>, String> {
    loop {
        let Some(rec) = r.next_record().map_err(|e| e.to_string())? else {
            return Ok(None);
        };
        let Ok(rec) = rec else { continue };
        match r.read_luma(&rec, buf) {
            Ok(()) => return Ok(Some(rec)),
            Err(e) => return Err(format!("image {} : {e}", rec.rank)),
        }
    }
}

fn run(a: &Args) -> Result<(FastFinal, bool), String> {
    if !a.resume && std::fs::read_dir(&a.store).is_ok_and(|mut d| d.next().is_some()) {
        return Err(format!(
            "{} n'est pas vide (session précédente) : un autre --store, ou --resume",
            a.store.display()
        ));
    }
    let reader = CaptureReader::open(&a.capture).map_err(|e| e.to_string())?;
    let (w, h) = (reader.meta.width, reader.meta.height);
    let period_ns: i64 = reader
        .meta
        .fps_target
        .filter(|f| *f > 0.1 && *f < 1000.0)
        .map_or(33_333_333, |f| (1e9 / f) as i64);
    let mut src = if a.preload {
        let mut r = reader;
        let mut v = Vec::new();
        let mut buf = Vec::new();
        while let Some(rec) = read_next(&mut r, &mut buf)? {
            v.push((rec, std::mem::take(&mut buf)));
        }
        if v.is_empty() {
            return Err("jeu sans image".into());
        }
        eprintln!("{} images préchargées ({w} × {h})", v.len());
        Source::Preloaded(v)
    } else {
        Source::Stream(Box::new(reader), Vec::new())
    };
    // Rejeu en boucle : à chaque jointure, le compteur d'état recule de toute la longueur de
    // l'extrait ; sans `back_tolerance` réduit, les états des tours suivants seraient pris pour
    // des observations en retard (même réglage que `vq_fast_bench realtime` : 4).
    let mut config = a.config.clone();
    if a.loops > 1 {
        let mut v: serde_json::Value = serde_json::from_str(if config.trim().is_empty() {
            "{}"
        } else {
            &config
        })
        .map_err(|e| format!("--config : {e}"))?;
        if let Some(o) = v.as_object_mut() {
            if !o.contains_key("back_tolerance") {
                o.insert("back_tolerance".into(), 4.into());
                eprintln!("rejeu en boucle : back_tolerance = 4 (comme vq_fast_bench realtime)");
            }
        }
        config = v.to_string();
    }
    let session = FastSession::create(&a.store, &config).map_err(|e| e.to_string())?;
    if let Some(t) = &a.trace {
        session.start_trace(t).map_err(|e| e.to_string())?;
    }
    // Décalage d'un tour à l'autre (index et horodatages croissants).
    let (span_idx, span_ns) = match &src {
        Source::Preloaded(v) => {
            let (f, l) = (&v[0].0, &v[v.len() - 1].0);
            let ts = |r: &FrameRecord| r.sensor_timestamp_ns.unwrap_or(r.rank as i64 * period_ns);
            (l.index - f.index + 1, ts(l) - ts(f) + period_ns)
        }
        Source::Stream(..) => (0, 0),
    };
    if a.loops > 1 && span_idx == 0 {
        return Err("--loops exige le préchargement".into());
    }
    let t0 = Instant::now();
    let mut first_ts: Option<i64> = None;
    let mut counts = [0u64; 4];
    let mut lateness_max = 0f64;
    let mut last_print = Instant::now();
    let mut submit_one = |rec: &FrameRecord, luma: &[u8], k: u32| {
        let off = i64::from(k) * span_ns;
        let ts = rec
            .sensor_timestamp_ns
            .unwrap_or(rec.rank as i64 * period_ns)
            + off;
        let t_rel = ts - *first_ts.get_or_insert(ts);
        if let Some(x) = a.speed {
            let due = t0 + Duration::from_secs_f64(t_rel.max(0) as f64 * 1e-9 / x);
            let now = Instant::now();
            if due > now {
                std::thread::sleep(due - now);
            }
            lateness_max = lateness_max.max(Instant::now().duration_since(due).as_secs_f64() * 1e3);
        }
        let r = session.submit(&FastFrame {
            luma,
            width: w as u32,
            height: h as u32,
            row_stride: w as u32,
            pixel_stride: 1,
            timestamp_ns: Some(ts),
            frame_number: Some(rec.index + u64::from(k) * span_idx),
            dropped_before: Some(rec.dropped_before.unwrap_or(0)),
        });
        counts[match r {
            FastSubmit::Accepted => 0,
            FastSubmit::RefusedQueueFull => 1,
            FastSubmit::Paused | FastSubmit::Closed => 2,
            _ => 3,
        }] += 1;
        if last_print.elapsed() > Duration::from_secs(2) {
            last_print = Instant::now();
            if let Ok(v) = session.snapshot() {
                eprintln!(
                    "[rejeu] {} soumises, {} traitées, {} états, {} / {} blocs, {} états perdus",
                    v.frames.submitted,
                    v.frames.processed,
                    v.states.decoded,
                    v.blocks.decoded,
                    v.blocks.shown,
                    v.pipeline.counters.states_lost
                );
            }
        }
    };
    match &mut src {
        Source::Preloaded(v) => {
            for k in 0..a.loops {
                for (rec, luma) in v.iter() {
                    submit_one(rec, luma, k);
                }
            }
        }
        Source::Stream(r, buf) => {
            while let Some(rec) = read_next(r, buf)? {
                submit_one(&rec, buf, 0);
            }
        }
    }
    let replay_s = t0.elapsed().as_secs_f64();
    let fin = session.finalize().map_err(|e| e.to_string())?;
    let _ = session.stop_trace();
    drop(session);
    let s = &fin.snapshot;
    let c = &s.pipeline.counters;
    let l = &s.pipeline.latency_ms;
    println!("vq_ffi_fast_replay : {} ({})", fin.status, fin.reason);
    println!(
        "nature : REJEU d'un jeu enregistré dans la session rapide native, sur cette machine \
         (jeu de fast-synth : SIMULATION) ; aucune mesure du téléphone"
    );
    println!(
        "rejeu {} : {} tour(s), {:.2} s ; soumises {} : acceptées {}, refusées file pleine {}, \
         refusées arrêt/pause {}, autres refus {} ; retard de soumission max {:.2} ms",
        a.speed.map_or("libre".into(), |x| format!("×{x}")),
        a.loops,
        replay_s,
        s.frames.submitted,
        counts[0],
        counts[1],
        counts[2],
        counts[3],
        lateness_max
    );
    println!(
        "pipeline : {} traitées, {} retirées (prédites couvertes), {} pertes consécutives ; états \
         {} clos, {} décodés, {} non décodables ; abandonnés : époque {}, avant étalonnage {}, \
         avant LDPC {} ; jamais vus {} ; LDPC plafonné {} ; temps réel {}",
        c.frames_processed,
        c.evicted_predicted_covered,
        c.lost_consecutive,
        c.states_closed,
        c.states_output,
        c.states_undecodable,
        c.abandoned_epoch,
        c.abandoned_before_calibration,
        c.abandoned_before_ldpc,
        c.states_never_seen,
        c.ldpc_capped_states,
        if s.pipeline.realtime_held {
            "TENU"
        } else {
            "NON TENU"
        }
    );
    println!(
        "blocs : {} / {} décodés ; fichier : {} ; débit utile (horloge capteur) {} Kio/s",
        s.blocks.decoded,
        s.blocks.shown,
        s.progress
            .as_ref()
            .map_or("aucune session".into(), |p| format!(
                "{} / {} chunks, {} / {} octets",
                p.verified, p.chunk_count, p.verified_bytes, p.file_size
            )),
        s.throughput
            .useful_kio_s_sensor
            .map_or("-".into(), |v| format!("{v:.1}"))
    );
    for (n, x) in [
        ("soumission", &l.submit),
        ("attente d'entrée", &l.input_wait),
        ("front", &l.front),
        ("démodulation", &l.demod),
        ("étalonnage", &l.calib),
        ("LDPC", &l.ldpc),
        ("total par état", &l.state_total),
        ("ingestion", &l.ingest),
    ] {
        println!(
            "  {n:<18} p50 {:>8.2} ms  p95 {:>8.2} ms  max {:>8.2} ms  (n = {})",
            x.p50, x.p95, x.max, x.n
        );
    }
    println!(
        "fils occupés (équivalent) : {:.2} ; files max : entrée {}, étalonnage {}, LDPC {} ; \
         mémoire {} ; cœurs CPU du processus {}",
        s.pipeline.busy_threads,
        s.pipeline.queues.input.max,
        s.pipeline.queues.calib.max,
        s.pipeline.queues.ldpc.max,
        s.process
            .status
            .rss_peak_bytes
            .map_or("non lue sur cette plateforme".into(), |b| format!(
                "pic {:.1} Mio",
                b as f64 / 1048576.0
            )),
        s.process
            .cpu_cores_avg
            .map_or("-".into(), |v| format!("{v:.2}"))
    );
    let mut ok = true;
    if let Some(fp) = &s.fingerprint {
        println!(
            "empreintes : {} états, {} / {} blocs ; empreinte_decodage {} ; empreinte_blocs {} ; \
             empreinte_etats {}",
            fp.states,
            fp.blocks_decoded,
            fp.blocks_shown,
            fp.decode_sha256,
            fp.blocks_sha256,
            fp.states_sha256
        );
        let mut check = |what: &str, want: &Option<String>, got: &str| {
            if let Some(w) = want {
                let same = w == got;
                ok &= same;
                println!(
                    "  {what} attendue {w} : {}",
                    if same { "IDENTIQUE" } else { "DIFFÉRENTE" }
                );
            }
        };
        check("empreinte_decodage", &a.expect_decode, &fp.decode_sha256);
        check("empreinte_blocs", &a.expect_blocks, &fp.blocks_sha256);
        for (what, want, got) in [
            ("états", a.expect_states, fp.states),
            ("blocs décodés", a.expect_blocks_decoded, fp.blocks_decoded),
        ] {
            if let Some(w) = want {
                ok &= w == got;
                println!(
                    "  {what} attendus {w}, obtenus {got} : {}",
                    if w == got { "IDENTIQUE" } else { "DIFFÉRENT" }
                );
            }
        }
    } else if a.expect_decode.is_some() || a.expect_blocks.is_some() {
        println!("empreintes absentes : ajouter \"fingerprint\": true à --config");
        ok = false;
    }
    Ok((fin, ok))
}

fn main() -> ExitCode {
    let a = match parse() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    match run(&a) {
        Ok((fin, ok)) => {
            if let Some(p) = &a.out {
                match serde_json::to_string_pretty(&fin) {
                    Ok(j) => {
                        if let Err(e) = std::fs::write(p, j) {
                            eprintln!("écriture de {} : {e}", p.display());
                            return ExitCode::from(1);
                        }
                    }
                    Err(e) => {
                        eprintln!("bilan JSON : {e}");
                        return ExitCode::from(1);
                    }
                }
            }
            if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(e) => {
            eprintln!("erreur : {e}");
            ExitCode::from(1)
        }
    }
}
