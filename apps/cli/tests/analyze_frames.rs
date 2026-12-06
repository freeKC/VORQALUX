//! `analyze-frames` et `decode-frames` sur un dossier au format de l'enregistreur d'images du
//! récepteur Android (PGM `P5` 8 bits + `frames.jsonl`, `crates/ffi/src/session/framedump.rs`).
//!
//! Les images viennent d'`export-frames` (présentations de l'émetteur, sans canal optique),
//! converties en PGM avec un index de même forme que celui du téléphone. Ce sont des images
//! SYNTHÉTIQUES : ces tests vérifient la lecture du format et la cohérence des diagnostics,
//! pas un comportement de caméra.

mod common;

use std::fs;
use std::io::{BufReader, Write};
use std::path::Path;

use common::{random_file, run, run_json, s, temp_dir};
use serde_json::{json, Value};

/// Décode un PNG gris 8 bits d'`export-frames`.
fn read_png(path: &Path) -> (u32, u32, Vec<u8>) {
    let dec = png::Decoder::new(BufReader::new(fs::File::open(path).expect("png")));
    let mut reader = dec.read_info().expect("en-tête png");
    let mut buf = vec![0u8; reader.output_buffer_size().expect("taille")];
    let info = reader.next_frame(&mut buf).expect("image png");
    assert_eq!(info.color_type, png::ColorType::Grayscale);
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf)
}

fn write_pgm(path: &Path, w: u32, h: u32, px: &[u8]) {
    let mut f = fs::File::create(path).expect("pgm");
    write!(f, "P5\n{w} {h}\n255\n").unwrap();
    f.write_all(px).unwrap();
}

/// Ligne d'index de même forme que celle du cœur natif (`IndexLine`).
fn index_line(index: u64, w: u32, h: u32, ts_ns: u64, demod: Value) -> Value {
    json!({
        "index": index,
        "file": format!("frame_{index:06}.pgm"),
        "frame_seq": index * 3,
        "session_ms": 1000 + index * 50,
        "width": w,
        "height": h,
        "rotation_deg": 90,
        "sensor_timestamp_ns": ts_ns,
        "exposure_ns": 8_333_333,
        "iso": 1232,
        "frame_duration_ns": 33_333_333,
        "readout_skew_ns": null,
        "demod": demod,
    })
}

fn phone_locked() -> Value {
    json!({"status": "locked", "markers_found": 4, "markers_mask": 15,
           "packets_valid": [18, 18, 18, 18], "tiles_attempted": [18, 18, 18, 18],
           "tiles_active": [18, 18, 18, 18], "macro_cell_px": 6.0, "proc_ms": 20.0})
}

/// Convertit les PNG triés de `src` en enregistrement PGM dans `dst` ; `tweak` peut altérer
/// chaque image avant écriture. Rend (largeur, hauteur, lignes d'index).
fn convert(
    src: &Path,
    dst: &Path,
    mut tweak: impl FnMut(u64, u32, u32, &mut [u8]),
) -> (u32, u32, Vec<String>) {
    fs::create_dir_all(dst).unwrap();
    let mut pngs: Vec<_> = fs::read_dir(src)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "png"))
        .collect();
    pngs.sort();
    let mut lines = Vec::new();
    let (mut w0, mut h0) = (0, 0);
    for (i, p) in pngs.iter().enumerate() {
        let i = i as u64;
        let (w, h, mut px) = read_png(p);
        (w0, h0) = (w, h);
        tweak(i, w, h, &mut px);
        write_pgm(&dst.join(format!("frame_{i:06}.pgm")), w, h, &px);
        // Horodatages capteur à 20 i/s à partir d'une origine arbitraire (horloge de boot).
        let ts = 5_000_000_000 + i * 50_000_000;
        lines.push(index_line(i, w, h, ts, phone_locked()).to_string());
    }
    (w0, h0, lines)
}

fn write_index(dst: &Path, lines: &[String]) {
    let mut text = lines.join("\n");
    text.push('\n');
    fs::write(dst.join("frames.jsonl"), text).unwrap();
}

/// Analyse d'un enregistrement de 8 images nettes ou altérées, plus une image sans écran, un
/// PGM tronqué et deux lignes d'index refusées.
#[test]
fn analyze_frames_reports_per_frame_lane_and_tile_diagnostics() {
    let dir = temp_dir("analyze");
    let file = dir.join("a.bin");
    random_file(&file, 70_000, 11);
    let pngs = dir.join("png");
    let scale = 3u32;
    run_json(
        &[
            "export-frames",
            &s(&file),
            "--out",
            &s(&pngs),
            "--count",
            "8",
            "--scale",
            &scale.to_string(),
            "--json",
        ],
        0,
    );
    let dump = dir.join("dump");
    // Image 5 : intérieur de la tuile 0 remplacé par un gris uniforme (occultation).
    let margin = 16 * scale;
    let o = vq_phy::profile::tile_origin(0).unwrap();
    let (tx, ty) = (margin + o.x * 2 * scale, margin + o.y * 2 * scale);
    let (w, h, mut lines) = convert(&pngs, &dump, |i, w, _h, px| {
        if i == 5 {
            for y in ty + 6 * scale..ty + 58 * scale {
                for x in tx + 6 * scale..tx + 58 * scale {
                    px[(y * w + x) as usize] = 128;
                }
            }
        }
    });
    // Image 8 : aucun écran (plan uniforme). Image 9 : PGM tronqué.
    write_pgm(
        &dump.join("frame_000008.pgm"),
        w,
        h,
        &vec![90u8; (w * h) as usize],
    );
    lines.push(
        index_line(
            8,
            w,
            h,
            5_400_000_000,
            json!({"status": "no_screen", "markers_found": 0, "markers_mask": null,
                   "packets_valid": [0, 0, 0, 0], "tiles_attempted": [0, 0, 0, 0],
                   "tiles_active": [0, 0, 0, 0], "macro_cell_px": null, "proc_ms": 3.0}),
        )
        .to_string(),
    );
    let mut trunc = format!("P5\n{w} {h}\n255\n").into_bytes();
    trunc.extend(std::iter::repeat_n(7u8, (w * h / 2) as usize));
    fs::write(dump.join("frame_000009.pgm"), trunc).unwrap();
    lines.push(index_line(9, w, h, 5_450_000_000, phone_locked()).to_string());
    // Lignes refusées : chemin hors du dossier, JSON invalide.
    lines.push(json!({"index": 10, "file": "../evasion.pgm"}).to_string());
    lines.push("pas du json".into());
    write_index(&dump, &lines);

    let r = run_json(&["analyze-frames", &s(&dump), "--json"], 0);
    assert_eq!(r["input_format"], "pgm");
    assert_eq!(r["frames_total"], 10);
    assert_eq!(
        r["index_problems"].as_array().unwrap().len(),
        2,
        "{}",
        r["index_problems"]
    );
    let sum = &r["summary"];
    assert_eq!(sum["frames_analyzed"], 9);
    assert_eq!(sum["frames_unreadable"], 1);
    assert_eq!(sum["locked"], 8);
    assert_eq!(sum["no_screen"], 1);
    let frames = r["frames"].as_array().unwrap();
    assert_eq!(frames.len(), 10);
    assert_eq!(frames[9]["status"], "unreadable");
    assert!(frames[9]["error"].as_str().unwrap().contains("octets"));
    assert_eq!(frames[8]["status"], "no_screen");
    assert_eq!(frames[8]["markers_found"], 0);
    let macro_px = f64::from(2 * scale);
    for (i, f) in frames.iter().take(8).enumerate() {
        assert_eq!(f["status"], "locked", "image {i}");
        assert_eq!(f["markers_found"], 4);
        assert_eq!(f["markers_mask"], 15);
        assert_eq!(f["rotation_deg"], 90);
        assert_eq!(f["exposure_ns"], 8_333_333);
        assert_eq!(f["frame_seq"], i as u64 * 3);
        let mc = f["macro_cell_px"].as_f64().unwrap();
        assert!((mc - macro_px).abs() < 0.1, "macro-cellule {mc} px");
        assert!(f["residual_rms_px"].as_f64().unwrap() < 0.5);
        // Étalons : codes croissants avec le niveau, aucun en butée, LUT des deux rangées.
        let e = &f["etalons"];
        assert_eq!(e["lut_source"], "both_rows");
        assert_eq!(e["clipped"], 0);
        for row in ["top", "bottom"] {
            let c: Vec<f64> = e[row]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect();
            assert_eq!(c.len(), 7);
            assert!(c.windows(2).all(|p| p[1] > p[0] + 5.0), "{row} {c:?}");
        }
        // Netteté : images sans flou, front limité par l'interpolation (≈ 0,8 px).
        let sh = &f["sharpness"];
        assert!(sh["edges_measured"].as_u64().unwrap() >= 8, "{sh}");
        let edge = sh["edge_10_90_px"].as_f64().unwrap();
        assert!(edge > 0.3 && edge < 1.5, "front {edge} px");
        assert!(sh["ring_quality_median"].as_f64().unwrap() > 0.5, "{sh}");
        // Par voie : échecs = tentées − valides ; somme des échecs par tuile = échecs de la
        // voie pour H, V, D (classement de la télémétrie native).
        let tiles = f["tiles"].as_array().unwrap();
        assert_eq!(tiles.len(), 18);
        for (l, lane) in f["lanes"].as_array().unwrap().iter().enumerate() {
            let att = lane["tiles_attempted"].as_u64().unwrap();
            let ok = lane["valid"].as_u64().unwrap();
            assert_eq!(lane["rs_fail"].as_u64().unwrap(), att - ok);
            let tile_ok = tiles.iter().filter(|t| t["state"][l] == "ok").count() as u64;
            assert_eq!(tile_ok, ok, "image {i} voie {l}");
            if l > 0 {
                let tile_fail = tiles.iter().filter(|t| t["state"][l] == "rs_fail").count();
                assert_eq!(tile_fail as u64, att - ok, "image {i} voie {l}");
            }
            if i != 5 {
                assert_eq!(ok, 18, "image {i} voie {l} : {lane}");
                assert_eq!(att, 18);
            }
        }
        if i == 5 {
            for l in 0..4 {
                assert_ne!(tiles[0]["state"][l], "ok", "tuile 0 occultée, voie {l}");
                assert_eq!(tiles[1]["state"][l], "ok", "tuile 1 intacte, voie {l}");
            }
        }
        assert!(f["phone"]["packets_valid"].is_array());
    }
    // Résumé : tuile 0 sans paquet valide sur l'image occultée seulement.
    let t0 = &sum["tiles"][0];
    for l in 0..4 {
        assert_eq!(t0["valid"][l], 7, "{t0}");
        assert_eq!(sum["tiles"][1]["valid"][l], 8);
    }
    for (l, lane) in sum["lanes"].as_array().unwrap().iter().enumerate() {
        assert_eq!(lane["valid"], 18 * 7 + 17, "voie {l} : {lane}");
        assert!(lane["unique_packets"].as_u64().unwrap() > 0);
    }
    assert_eq!(sum["macro_cell_px"]["n"], 8);
    assert_eq!(sum["markers_found_histogram"], json!([1, 0, 0, 0, 8]));
    assert_eq!(sum["exposures"][0]["exposure_ns"], 8_333_333);
    assert_eq!(sum["exposures"][0]["iso"], 1232);
    assert_eq!(sum["exposures"][0]["frames"], 9);
    // Comparaison avec le résultat recopié du téléphone (fictif ici) : 9 images lisibles.
    assert_eq!(sum["phone"]["frames_compared"], 9);
    assert_eq!(sum["phone"]["status_agree"], 9);
    assert_eq!(
        sum["phone"]["phone_packets_valid"],
        json!([144, 144, 144, 144])
    );

    // Les PNG d'origine donnent les mêmes paquets sur les images non altérées.
    let rp = run_json(&["analyze-frames", &s(&pngs), "--json"], 0);
    assert_eq!(rp["input_format"], "png");
    assert_eq!(rp["summary"]["locked"], 8);
    for l in 0..4 {
        assert_eq!(rp["summary"]["lanes"][l]["valid"], 18 * 8);
    }

    // Mode texte : une ligne par image puis le résumé.
    let out = run(&["analyze-frames", &s(&dump)]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("[image 0] frame_000000.pgm seq 0 : verrouillé, 4 marqueurs"));
    assert!(text.contains("[image 9] frame_000009.pgm : illisible"));
    assert!(text.contains("[résumé] voie B"));
    assert!(text.contains("tuile  0"));
    // Dossier vide : erreur.
    let empty = dir.join("vide");
    fs::create_dir_all(&empty).unwrap();
    let out = run(&["analyze-frames", &s(&empty)]);
    assert_eq!(out.status.code(), Some(1));
    let _ = fs::remove_dir_all(&dir);
}

/// `decode-frames` rejoue un enregistrement PGM + `frames.jsonl` jusqu'au fichier vérifié.
#[test]
fn decode_frames_replays_a_receiver_frame_dump() {
    let dir = temp_dir("decode-pgm");
    let file = dir.join("petit.bin");
    let sha = random_file(&file, 50_000, 2);
    let pngs = dir.join("png");
    run_json(
        &[
            "export-frames",
            &s(&file),
            "--out",
            &s(&pngs),
            "--count",
            "500",
            "--scale",
            "1",
            "--refresh",
            "20",
            "--json",
        ],
        0,
    );
    let dump = dir.join("dump");
    let (_, _, lines) = convert(&pngs, &dump, |_, _, _, _| {});
    write_index(&dump, &lines);
    let _ = fs::remove_dir_all(&pngs);
    let trace = dir.join("t.jsonl");
    let r = run_json(
        &[
            "decode-frames",
            &s(&dump),
            "--store",
            &s(&dir.join("store")),
            "--trace",
            &s(&trace),
            "--progress-every",
            "0",
            "--json",
        ],
        0,
    );
    assert_eq!(r["status"], "PASS", "{r}");
    assert_eq!(r["input_format"], "pgm");
    assert_eq!(r["final_file"]["sha256"], sha.as_str());
    assert_eq!(r["frames_unreadable"], 0);
    assert_eq!(r["frames_sensor_timestamp"], r["frames_decoded"]);
    assert_eq!(r["optical"]["locked"], r["frames_decoded"]);
    assert!(r["source"].as_str().unwrap().contains("PGM"));
    let text = fs::read_to_string(&trace).unwrap();
    assert!(text.lines().next().unwrap().contains("PGM"));
    assert!(text.lines().last().unwrap().contains("\"complete\""));
    let _ = fs::remove_dir_all(&dir);
}

fn srgb_to_linear(c: u8) -> f64 {
    let c = f64::from(c) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(v: f64) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let c = if v <= 0.003_130_8 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (c * 255.0).round() as u8
}

/// Flou gaussien séparable d'écart-type `sigma` (pixels), appliqué en lumière linéaire.
fn blur(w: u32, h: u32, px: &[u8], sigma: f64) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
    let r = (4.0 * sigma).ceil() as isize;
    let k: Vec<f64> = (-r..=r)
        .map(|x| (-(x * x) as f64 / (2.0 * sigma * sigma)).exp())
        .collect();
    let ks: f64 = k.iter().sum();
    let lin: Vec<f64> = px.iter().map(|&c| srgb_to_linear(c)).collect();
    let pass = |src: &[f64], horizontal: bool| -> Vec<f64> {
        let mut out = vec![0.0; w * h];
        for y in 0..h {
            for x in 0..w {
                let mut acc = 0.0;
                for (j, kv) in k.iter().enumerate() {
                    let d = j as isize - r;
                    let (sx, sy) = if horizontal {
                        ((x as isize + d).clamp(0, w as isize - 1) as usize, y)
                    } else {
                        (x, (y as isize + d).clamp(0, h as isize - 1) as usize)
                    };
                    acc += kv * src[sy * w + sx];
                }
                out[y * w + x] = acc / ks;
            }
        }
        out
    };
    let a = pass(&lin, true);
    pass(&a, false).into_iter().map(linear_to_srgb).collect()
}

/// La netteté mesurée suit un flou connu : largeur 10–90 % d'un front gaussien = 2,563·σ
/// (σ effectif augmenté de l'interpolation bilinéaire, variance 1/6 px²).
#[test]
fn analyze_frames_sharpness_tracks_known_blur() {
    let dir = temp_dir("analyze-blur");
    let file = dir.join("b.bin");
    random_file(&file, 30_000, 5);
    let pngs = dir.join("png");
    run_json(
        &[
            "export-frames",
            &s(&file),
            "--out",
            &s(&pngs),
            "--count",
            "1",
            "--scale",
            "4",
            "--json",
        ],
        0,
    );
    let src = fs::read_dir(&pngs)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|x| x == "png"))
        .unwrap();
    let (w, h, px) = read_png(&src);
    let dump = dir.join("dump");
    fs::create_dir_all(&dump).unwrap();
    let sigmas = [0.0, 1.0, 2.0, 3.0];
    for (i, &sigma) in sigmas.iter().enumerate() {
        let img = if sigma > 0.0 {
            blur(w, h, &px, sigma)
        } else {
            px.clone()
        };
        write_pgm(&dump.join(format!("frame_{i:06}.pgm")), w, h, &img);
    }
    // Sans index : PGM listés dans l'ordre des noms, cadence déclarée.
    let r = run_json(&["analyze-frames", &s(&dump), "--json"], 0);
    assert_eq!(r["input_format"], "pgm");
    let frames = r["frames"].as_array().unwrap();
    assert_eq!(frames.len(), sigmas.len());
    let mut prev_edge = 0.0;
    for (f, &sigma) in frames.iter().zip(&sigmas) {
        assert_eq!(f["status"], "locked", "σ = {sigma}");
        let edge = f["sharpness"]["edge_10_90_px"].as_f64().unwrap();
        let ring = f["sharpness"]["ring_quality_median"].as_f64().unwrap();
        assert!(edge > prev_edge, "σ = {sigma} : front {edge} px");
        // L'anneau reste lisible : sa qualité n'est pas une mesure de netteté (mesuré :
        // 1,01 / 1,09 / 1,10 / 1,06 pour σ = 0 / 1 / 2 / 3).
        assert!(ring > 0.5, "σ = {sigma} : anneau {ring}");
        if sigma > 0.0 {
            let expected = 2.563 * (sigma * sigma + 1.0 / 6.0).sqrt();
            assert!(
                (edge / expected - 1.0).abs() < 0.15,
                "σ = {sigma} : front {edge:.2} px, attendu {expected:.2} px"
            );
        }
        prev_edge = edge;
    }
    let _ = fs::remove_dir_all(&dir);
}
