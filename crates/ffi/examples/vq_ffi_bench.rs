//! Banc du cœur natif `vq_ffi::session` sur un dossier de PNG exporté par
//! `vorqalux-lab export-frames` (rejeu de fichiers : cadence déclarée, pas une capture caméra).
//!
//! Mesure, sur la machine qui l'exécute (PC ou téléphone via adb), le temps d'appel de
//! `NativeSession::process_frame` (validation + démodulation + dépôt des paquets ; le décodage
//! PNG est hors chronomètre), en démodulation séquentielle (`--demod-threads 0`) ou parallèle,
//! puis, si le dossier contient assez d'images, termine le transfert : confirmation du
//! manifeste, finalisation, SHA-256 relu et comparé à `frames.json`.
//!
//! ```text
//! vq_ffi_bench --frames DIR --store DIR [--demod-threads N] [--pad P] [--limit N]
//!              [--repeat N] [--no-transfer]
//! ```
//!
//! `--repeat N` : en mode `--no-transfer`, redémodule N fois les images chargées (mesure de
//! temps seulement, le récepteur ne voit que des doublons).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use vq_ffi::session::{codes, FrameInput, NativeSession};

struct Args {
    frames: PathBuf,
    store: PathBuf,
    demod_threads: usize,
    pad: u32,
    limit: usize,
    repeat: usize,
    transfer: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        frames: PathBuf::new(),
        store: PathBuf::new(),
        demod_threads: 0,
        pad: 64,
        limit: usize::MAX,
        repeat: 1,
        transfer: true,
    };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || {
            it.next()
                .ok_or_else(|| format!("valeur manquante après {k}"))
        };
        match k.as_str() {
            "--frames" => a.frames = PathBuf::from(v()?),
            "--store" => a.store = PathBuf::from(v()?),
            "--demod-threads" => a.demod_threads = v()?.parse().map_err(|e| format!("{e}"))?,
            "--pad" => a.pad = v()?.parse().map_err(|e| format!("{e}"))?,
            "--limit" => a.limit = v()?.parse().map_err(|e| format!("{e}"))?,
            "--repeat" => a.repeat = v()?.parse().map_err(|e| format!("{e}"))?,
            "--no-transfer" => a.transfer = false,
            other => return Err(format!("option inconnue {other}")),
        }
    }
    if a.frames.as_os_str().is_empty() || a.store.as_os_str().is_empty() {
        return Err("--frames et --store sont obligatoires".into());
    }
    Ok(a)
}

/// PNG gris 8 bits → (largeur, hauteur, octets).
fn read_png(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let dec = png::Decoder::new(std::io::BufReader::new(file));
    let mut reader = dec.read_info().map_err(|e| e.to_string())?;
    let size = reader.output_buffer_size().ok_or("taille PNG")?;
    let mut buf = vec![0u8; size];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    if info.color_type != png::ColorType::Grayscale || info.bit_depth != png::BitDepth::Eight {
        return Err(format!("{} : gris 8 bits attendu", path.display()));
    }
    let w = info.width as usize;
    let mut data = Vec::with_capacity(w * info.height as usize);
    for y in 0..info.height as usize {
        data.extend_from_slice(&buf[y * info.line_size..y * info.line_size + w]);
    }
    Ok((info.width, info.height, data))
}

fn field<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let i = json.find(&format!("\"{key}\""))?;
    let rest = &json[i + key.len() + 2..];
    let q = rest.find('"')?;
    let rest = &rest[q + 1..];
    Some(&rest[..rest.find('"')?])
}

fn stats(mut v: Vec<f64>) -> String {
    if v.is_empty() {
        return "null".into();
    }
    v.sort_by(f64::total_cmp);
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    format!(
        "{{\"n\":{},\"mean_ms\":{:.3},\"median_ms\":{:.3},\"p95_ms\":{:.3},\"min_ms\":{:.3},\"max_ms\":{:.3}}}",
        v.len(),
        mean,
        v[v.len() / 2],
        v[((v.len() as f64 * 0.95) as usize).min(v.len() - 1)],
        v[0],
        v[v.len() - 1]
    )
}

fn main() {
    if let Err(e) = run() {
        eprintln!("erreur : {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let a = parse_args()?;
    let mut meta = String::new();
    std::fs::File::open(a.frames.join("frames.json"))
        .and_then(|mut f| f.read_to_string(&mut meta))
        .map_err(|e| format!("frames.json : {e}"))?;
    let expected_sha = field(&meta, "file_sha256").unwrap_or("").to_owned();
    let mut pngs: Vec<PathBuf> = std::fs::read_dir(&a.frames)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "png"))
        .collect();
    pngs.sort();
    pngs.truncate(a.limit);
    if pngs.is_empty() {
        return Err("aucun PNG".into());
    }
    let _ = std::fs::remove_dir_all(&a.store);
    let config = format!(
        "{{\"decode_threads\":2,\"demod_threads\":{},\"backlog_frames\":16}}",
        a.demod_threads
    );
    let s = NativeSession::create(&a.store, &config).map_err(|e| e.to_string())?;
    let mut call_ms = Vec::new();
    let mut packets = 0u64;
    let mut backlog_retries = 0u64;
    let mut confirmed = false;
    let mut plane = Vec::new();
    let t_wall = Instant::now();
    let mut n = 0u64;
    'outer: for rep in 0..a.repeat.max(1) {
        for (i, p) in pngs.iter().enumerate() {
            let (w, h, data) = read_png(p)?;
            let stride = w + a.pad;
            plane.clear();
            plane.resize(((h - 1) * stride + w) as usize, 0xA5);
            for y in 0..h as usize {
                let o = y * stride as usize;
                plane[o..o + w as usize]
                    .copy_from_slice(&data[y * w as usize..(y + 1) * w as usize]);
            }
            let input = FrameInput {
                width: w,
                height: h,
                row_stride: stride,
                pixel_stride: 1,
                rotation_deg: 0,
                timestamp_ns: Some(1_000_000_000 + n * 16_666_667),
                exposure_ns: None,
                iso: None,
                frame_duration_ns: Some(16_666_667),
                readout_skew_ns: None,
            };
            n += 1;
            let rc = loop {
                let t = Instant::now();
                let rc = s.process_frame(&plane, &input);
                let d = t.elapsed();
                if rc == codes::E_BACKLOG_FULL {
                    backlog_retries += 1;
                    std::thread::sleep(Duration::from_millis(2));
                    continue;
                }
                if rc >= 0 {
                    call_ms.push(d.as_secs_f64() * 1e3);
                }
                break rc;
            };
            if rc < 0 {
                return Err(format!("image {i} (passe {rep}) : code {rc}"));
            }
            packets += rc as u64;
            if a.transfer && i % 10 == 9 {
                let snap = s.snapshot_json().map_err(|e| e.to_string())?;
                if !confirmed && snap.contains("\"state\":\"AWAIT_CONFIRMATION\"") {
                    let pending = &snap[snap.find("\"pending_manifest\"").unwrap_or(0)..];
                    let id = field(pending, "manifest_id").unwrap_or("").to_owned();
                    s.confirm(&id).map_err(|e| e.to_string())?;
                    confirmed = true;
                }
                if snap.contains("\"state\":\"COMPLETE\"") {
                    break 'outer;
                }
            }
        }
    }
    let feed_s = t_wall.elapsed().as_secs_f64();
    let mut complete = false;
    let mut sha_match = None;
    let mut final_size = None;
    if a.transfer {
        // Fin des décodages en cours : attente bornée ; arrêt dès que plus rien ne bouge.
        let deadline = Instant::now() + Duration::from_secs(120);
        let mut idle_checks = 0;
        while Instant::now() < deadline {
            let v: serde_json::Value =
                serde_json::from_str(&s.snapshot_json().map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            if v["state"] == "COMPLETE" {
                complete = true;
                break;
            }
            let busy = v["chunks"]["decoding"].as_u64().unwrap_or(0) > 0
                || v["frames"]["backlog_batches"].as_u64().unwrap_or(0) > 0
                || v["state"] == "FINAL_VERIFY";
            idle_checks = if busy { 0 } else { idle_checks + 1 };
            if idle_checks >= 40 {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        if complete {
            let f = s.finalize().map_err(|e| e.to_string())?;
            let bytes = std::fs::read(&f.path).map_err(|e| e.to_string())?;
            let sha: String = Sha256::digest(&bytes)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            sha_match = Some(sha == expected_sha && f.sha256 == expected_sha);
            final_size = Some(f.size);
        }
    }
    let snap: serde_json::Value =
        serde_json::from_str(&s.snapshot_json().map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    s.close();
    let _ = std::fs::remove_dir_all(&a.store);
    println!(
        "{{\"source\":\"rejeu PNG (cadence déclarée, pas une capture)\",\"arch\":\"{}\",\"os\":\"{}\",\"threads_available\":{},\"frames\":{},\"width\":{},\"height\":{},\"pad\":{},\"demod_threads\":{},\"packets\":{},\"backlog_retries\":{},\"process_frame\":{},\"native_proc_ms_avg\":{},\"native_proc_ms_max\":{},\"feed_seconds\":{:.3},\"transfer\":{},\"complete\":{},\"final_size\":{},\"sha_match\":{},\"rss_bytes\":{}}}",
        std::env::consts::ARCH,
        std::env::consts::OS,
        std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
        n,
        snap["frames"]["last_width"],
        snap["frames"]["last_height"],
        a.pad,
        a.demod_threads,
        packets,
        backlog_retries,
        stats(call_ms),
        snap["frames"]["proc_ms_avg"],
        snap["frames"]["proc_ms_max"],
        feed_s,
        a.transfer,
        complete,
        final_size.map_or("null".into(), |v| v.to_string()),
        sha_match.map_or("null".into(), |v| v.to_string()),
        snap["process"]["rss_bytes"],
    );
    Ok(())
}
