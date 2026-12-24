//! Auto-test du rendu réel : capture GDI de l'écran pendant que la diffusion est figée sur un
//! état connu, puis
//!
//! (a) comparaison PIXEL PAR PIXEL, tolérance 0, de tout l'écran (canvas + fond 0,5) avec les
//!     octets sRGB attendus du modulateur placés par `vorqalux_tx::p0::ScreenLayout` ; seul le
//!     bandeau d'informations (rectangle connu, hors canvas) est exclu ;
//! (b) démodulation de la capture par `vorqalux_rx::p0::Demodulator` et contrôle que chaque
//!     paquet valide est exactement l'un des mots émis dans l'état figé, et qu'ils y sont tous.
//!
//! La capture GDI lit le tampon d'image composé par Windows (après le rendu wgpu et la
//! composition DWM, avant la LUT matérielle / l'étalonnage de l'écran) : elle prouve que les
//! octets émis arrivent intacts dans le tampon de l'écran, pas ce que la dalle émet.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

use serde::Serialize;
// Démodulation de la capture (partie b) : façade de réception (A15, voie 1) ; comparaison
// pixel par pixel (partie a) : modulateur de la façade d'émission.
use vorqalux_rx::frame::{FrameMeta, SourceKind};
use vorqalux_rx::p0::{CaptureStatus, DemodConfig, Demodulator, TILE_COUNT};
use vorqalux_tx::p0::{FrameState, LaneSet, Modulator};

use crate::broadcast::{wait_frozen, Command, Frozen, Phase, Shared};
use crate::displays::DisplayInfo;
use crate::layout::Placement;
use crate::system;

/// Options de l'auto-test.
#[derive(Debug, Clone)]
pub struct SelftestOptions {
    /// Diffusion avant la première capture (s).
    pub warmup_s: f64,
    /// Nombre de captures (états distincts).
    pub captures: u32,
    /// Délai de diffusion entre deux captures (s).
    pub between_s: f64,
    /// Répertoire où écrire les captures PNG (facultatif).
    pub save_dir: Option<PathBuf>,
}

/// Écart de pixel (diagnostic).
#[derive(Debug, Clone, Serialize)]
pub struct PixelDiff {
    pub x: u32,
    pub y: u32,
    /// Capture B, G, R.
    pub got_bgr: [u8; 3],
    pub expected: u8,
}

/// Comparaison pixel par pixel.
#[derive(Debug, Clone, Default, Serialize)]
pub struct PixelCompare {
    pub width: u32,
    pub height: u32,
    pub compared_pixels: u64,
    pub excluded_band_pixels: u64,
    pub canvas_pixels: u64,
    pub mismatches_total: u64,
    pub mismatches_canvas: u64,
    pub mismatches_outside_canvas: u64,
    /// Pixels où B, G, R ne sont pas égaux (teinte introduite par la chaîne d'affichage).
    pub non_gray_pixels: u64,
    pub max_abs_diff: u8,
    pub first_diffs: Vec<PixelDiff>,
}

/// Démodulation d'une capture.
#[derive(Debug, Clone, Default, Serialize)]
pub struct DemodCheck {
    pub locked: bool,
    pub status: String,
    pub markers_mask: u8,
    pub residual_rms_px: f64,
    pub macro_cell_px: f64,
    pub expected_packets: usize,
    pub valid_packets: usize,
    /// Paquets valides identiques au mot émis dans la même tuile et la même voie.
    pub matching_packets: usize,
    /// Paquets valides différents du mot émis (ne devrait jamais arriver).
    pub foreign_packets: usize,
    /// Couples (tuile, voie) émis mais non retrouvés.
    pub missing: Vec<(u8, String)>,
    pub rs_corrected_total: usize,
    pub manifest_packets: usize,
    pub data_packets: usize,
    pub idle_packets: usize,
    pub decode_ms: f64,
}

/// Résultat d'une capture.
#[derive(Debug, Clone, Serialize)]
pub struct CaptureResult {
    pub index: u32,
    /// Présentation logique figée à l'écran.
    pub presentation: u64,
    pub held_presents: u64,
    pub capture_ms: f64,
    pub pixels: PixelCompare,
    pub demod: DemodCheck,
    pub saved_png: Option<String>,
    pub pass: bool,
}

/// Bilan de l'auto-test.
#[derive(Debug, Clone, Serialize)]
pub struct SelftestReport {
    pub display: DisplayInfo,
    pub lanes: String,
    pub captures: Vec<CaptureResult>,
    /// Les captures portent des états différents (le carrousel avance réellement).
    pub distinct_states: bool,
    pub pass: bool,
    pub error: Option<String>,
}

/// Pilote de l'auto-test : tourne sur son propre thread pendant la diffusion.
pub fn drive(
    cmd: Sender<Command>,
    shared: Shared,
    display: DisplayInfo,
    lanes: LaneSet,
    opts: SelftestOptions,
) -> SelftestReport {
    let mut report = SelftestReport {
        display: display.clone(),
        lanes: lanes_label(lanes),
        captures: Vec::new(),
        distinct_states: false,
        pass: false,
        error: None,
    };
    // Attendre le démarrage effectif.
    let t = Instant::now();
    loop {
        let s = shared.snapshot();
        if matches!(s.phase, Phase::Running | Phase::Paused) && s.presents > 0 {
            break;
        }
        if s.phase == Phase::Ended || t.elapsed() > Duration::from_secs(20) {
            report.error = Some(
                s.error
                    .unwrap_or_else(|| "la diffusion n'a pas démarré".into()),
            );
            let _ = cmd.send(Command::Stop);
            return report;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_secs_f64(opts.warmup_s));

    let mut frozen_caps: Vec<(Frozen, Vec<u8>, f64)> = Vec::new();
    for i in 0..opts.captures {
        if i > 0 {
            std::thread::sleep(Duration::from_secs_f64(opts.between_s));
        }
        let (tx, rx) = mpsc::channel();
        if cmd.send(Command::Freeze(tx)).is_err() {
            report.error = Some("thread de rendu arrêté".into());
            break;
        }
        let Some(frozen) = wait_frozen(&rx, Duration::from_secs(5)) else {
            report.error = Some("aucune réponse au gel de l'état".into());
            break;
        };
        // Laisser la composition se stabiliser sur l'état figé (quelques rafraîchissements).
        std::thread::sleep(Duration::from_millis(60));
        let t = Instant::now();
        let cap = system::capture_screen_bgra(display.x, display.y, display.width, display.height);
        let capture_ms = t.elapsed().as_secs_f64() * 1000.0;
        let _ = cmd.send(Command::Resume);
        match cap {
            Ok(c) => frozen_caps.push((frozen, c, capture_ms)),
            Err(e) => {
                report.error = Some(format!("capture d'écran : {e}"));
                break;
            }
        }
    }
    let _ = cmd.send(Command::Stop);

    // Analyse après l'arrêt (le démodulateur est coûteux en CPU).
    for (i, (frozen, cap, capture_ms)) in frozen_caps.iter().enumerate() {
        let pixels = compare_pixels(cap, &frozen.frame.state, &frozen.placement);
        let luma: Vec<u8> = cap.as_chunks::<4>().0.iter().map(|p| p[1]).collect();
        let demod = demodulate(
            &luma,
            display.width,
            display.height,
            &frozen.frame.state,
            lanes,
            i as u64,
        );
        let saved_png = opts.save_dir.as_ref().and_then(|dir| {
            let path = dir.join(format!("selftest_display{}_{}.png", display.index, i));
            save_gray_png(&path, &luma, display.width, display.height).ok()?;
            Some(path.display().to_string())
        });
        let pass = pixels.mismatches_total == 0
            && demod.locked
            && demod.matching_packets == demod.expected_packets
            && demod.foreign_packets == 0
            && demod.valid_packets == demod.expected_packets;
        report.captures.push(CaptureResult {
            index: i as u32,
            presentation: frozen.frame.presentation,
            held_presents: frozen.held_presents,
            capture_ms: *capture_ms,
            pixels,
            demod,
            saved_png,
            pass,
        });
    }
    report.distinct_states = frozen_caps.len() >= 2
        && frozen_caps
            .windows(2)
            .all(|w| w[0].0.frame.state.tiles != w[1].0.frame.state.tiles);
    report.pass = report.error.is_none()
        && report.captures.len() == opts.captures as usize
        && report.captures.iter().all(|c| c.pass)
        && (opts.captures < 2 || report.distinct_states);
    report
}

fn lanes_label(l: LaneSet) -> String {
    l.iter()
        .map(|x| format!("{x:?}"))
        .collect::<Vec<_>>()
        .join("+")
}

/// Compare la capture BGRA à l'image attendue (gris sRGB 8 bits) ; tolérance 0.
pub fn compare_pixels(cap_bgra: &[u8], state: &FrameState, placement: &Placement) -> PixelCompare {
    let l = &placement.layout;
    let (w, h) = (l.screen_w, l.screen_h);
    let mut m = Modulator::new();
    m.render(state);
    let mut expected = vec![0u8; (w * h) as usize];
    let mut out = PixelCompare {
        width: w,
        height: h,
        ..Default::default()
    };
    if m.write_gray(l, &mut expected).is_err() || cap_bgra.len() != expected.len() * 4 {
        out.mismatches_total = u64::MAX;
        return out;
    }
    let c = l.canvas_rect();
    for y in 0..h {
        for x in 0..w {
            if placement.in_band(x, y) {
                out.excluded_band_pixels += 1;
                continue;
            }
            let i = (y * w + x) as usize;
            let p = &cap_bgra[i * 4..i * 4 + 3];
            let e = expected[i];
            out.compared_pixels += 1;
            let in_canvas = x >= c.x && x < c.x + c.w && y >= c.y && y < c.y + c.h;
            if in_canvas {
                out.canvas_pixels += 1;
            }
            if p[0] != p[1] || p[1] != p[2] {
                out.non_gray_pixels += 1;
            }
            let d = p.iter().map(|&v| v.abs_diff(e)).max().unwrap_or(0);
            if d != 0 {
                out.mismatches_total += 1;
                if in_canvas {
                    out.mismatches_canvas += 1;
                } else {
                    out.mismatches_outside_canvas += 1;
                }
                out.max_abs_diff = out.max_abs_diff.max(d);
                if out.first_diffs.len() < 12 {
                    out.first_diffs.push(PixelDiff {
                        x,
                        y,
                        got_bgr: [p[0], p[1], p[2]],
                        expected: e,
                    });
                }
            }
        }
    }
    out
}

/// Démodule la capture et confronte les paquets aux mots émis.
pub fn demodulate(
    luma: &[u8],
    w: u32,
    h: u32,
    state: &FrameState,
    lanes: LaneSet,
    seq: u64,
) -> DemodCheck {
    let mut demod = Demodulator::new(DemodConfig {
        parallel: true,
        ..DemodConfig::default()
    });
    let meta = FrameMeta::packed8(seq, w, h, SourceKind::Replay);
    let t = Instant::now();
    let r = demod.decode_capture(luma, &meta);
    let mut out = DemodCheck {
        decode_ms: t.elapsed().as_secs_f64() * 1000.0,
        locked: r.status == CaptureStatus::Locked,
        status: format!("{:?}", r.status),
        expected_packets: TILE_COUNT * lanes.iter().count(),
        valid_packets: r.observations.len(),
        ..Default::default()
    };
    if let Some(lock) = &r.lock {
        out.markers_mask = lock.markers_mask;
        out.residual_rms_px = lock.residual_rms_px;
        out.macro_cell_px = lock.macro_cell_px;
    }
    let mut seen = [[false; 4]; TILE_COUNT];
    for o in &r.observations {
        let tile = usize::from(o.tile);
        out.rs_corrected_total += o.rs_corrected;
        match o.packet.ptype {
            vorqalux_rx::wire::PacketType::Manifest => out.manifest_packets += 1,
            vorqalux_rx::wire::PacketType::Data => out.data_packets += 1,
            vorqalux_rx::wire::PacketType::Idle => out.idle_packets += 1,
        }
        let emitted = state.word(tile, o.lane);
        let got = o.packet.try_to_wire().ok();
        if emitted.is_some() && got.as_ref() == emitted {
            out.matching_packets += 1;
            if let Some(s) = seen.get_mut(tile) {
                s[o.lane.index()] = true;
            }
        } else {
            out.foreign_packets += 1;
        }
    }
    for (tile, s) in seen.iter().enumerate() {
        for lane in lanes.iter() {
            if !s[lane.index()] {
                out.missing.push((tile as u8, format!("{lane:?}")));
            }
        }
    }
    out
}

fn save_gray_png(path: &Path, luma: &[u8], w: u32, h: u32) -> std::io::Result<()> {
    let f = std::fs::File::create(path)?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    enc.set_color(png::ColorType::Grayscale);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(std::io::Error::other)?;
    writer
        .write_image_data(luma)
        .map_err(std::io::Error::other)?;
    Ok(())
}

/// Résumé lisible.
pub fn print_report(r: &SelftestReport, out: &mut dyn std::io::Write) -> std::io::Result<()> {
    writeln!(out, "Auto-test de rendu - écran {}", r.display.label())?;
    writeln!(out, "  voies émises : {}", r.lanes)?;
    for c in &r.captures {
        let p = &c.pixels;
        let d = &c.demod;
        writeln!(
            out,
            "  capture {} (présentation logique {}, tenue {} présentations, capture {:.0} ms) : {}",
            c.index,
            c.presentation,
            c.held_presents,
            c.capture_ms,
            if c.pass { "RÉUSSIE" } else { "ÉCHEC" }
        )?;
        writeln!(
            out,
            "    pixels : {} comparés ({} dans le canvas), {} exclus (bandeau), écarts {} (canvas {}, hors canvas {}), écart max {}, pixels non gris {}",
            p.compared_pixels,
            p.canvas_pixels,
            p.excluded_band_pixels,
            p.mismatches_total,
            p.mismatches_canvas,
            p.mismatches_outside_canvas,
            p.max_abs_diff,
            p.non_gray_pixels
        )?;
        for diff in &p.first_diffs {
            writeln!(
                out,
                "      ({}, {}) capturé BGR {:?}, attendu {}",
                diff.x, diff.y, diff.got_bgr, diff.expected
            )?;
        }
        writeln!(
            out,
            "    démodulation : {} ; paquets valides {}/{} attendus, identiques aux mots émis {}, étrangers {}, corrections RS {}, (manifeste {}, données {}, idle {}), macro-cellule {:.2} px, résidu {:.3} px, {:.0} ms",
            d.status,
            d.valid_packets,
            d.expected_packets,
            d.matching_packets,
            d.foreign_packets,
            d.rs_corrected_total,
            d.manifest_packets,
            d.data_packets,
            d.idle_packets,
            d.macro_cell_px,
            d.residual_rms_px,
            d.decode_ms
        )?;
        if !d.missing.is_empty() {
            writeln!(out, "      manquants : {:?}", d.missing)?;
        }
        if let Some(png) = &c.saved_png {
            writeln!(out, "    capture enregistrée : {png}")?;
        }
    }
    writeln!(
        out,
        "  états distincts entre captures : {}",
        if r.distinct_states { "oui" } else { "non" }
    )?;
    if let Some(e) = &r.error {
        writeln!(out, "  erreur : {e}")?;
    }
    writeln!(
        out,
        "  RÉSULTAT : {}",
        if r.pass { "RÉUSSI" } else { "ÉCHEC" }
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use vorqalux_tx::p0::Lane;

    fn state(seed: u8) -> FrameState {
        let mut s = FrameState::inactive();
        for tile in 0..TILE_COUNT {
            for lane in Lane::ALL {
                let mut w = [0u8; 96];
                for (i, b) in w.iter_mut().enumerate() {
                    *b = (i as u8)
                        .wrapping_mul(37)
                        .wrapping_add(seed)
                        .wrapping_add(tile as u8);
                }
                s.set(tile, lane, Some(w));
            }
        }
        s
    }

    /// Une « capture » synthétique exacte passe ; un pixel modifié dans le canvas est détecté.
    #[test]
    fn compare_detects_single_pixel() {
        let p = Placement::new(1920, 1080, None).unwrap();
        let s = state(3);
        let mut m = Modulator::new();
        m.render(&s);
        let mut rgba = vec![0u8; p.layout.rgba_len().unwrap()];
        m.write_rgba(&p.layout, &mut rgba).unwrap();
        let mut bgra = rgba.clone();
        let r = compare_pixels(&bgra, &s, &p);
        assert_eq!(r.mismatches_total, 0);
        assert_eq!(r.canvas_pixels, 1664 * 896);
        let band = p.info_band.unwrap();
        assert_eq!(r.excluded_band_pixels, u64::from(band.w * band.h));
        // Pixel du canvas décalé d'un niveau.
        let i = ((500 * 1920 + 700) * 4) as usize;
        bgra[i] = bgra[i].wrapping_add(1);
        let r = compare_pixels(&bgra, &s, &p);
        assert_eq!(
            (r.mismatches_total, r.mismatches_canvas, r.non_gray_pixels),
            (1, 1, 1)
        );
        // Un pixel du bandeau n'est pas compté.
        let mut bgra2 = rgba;
        let j = (((band.y + 3) * 1920 + band.x + 3) * 4) as usize;
        bgra2[j] = 0;
        assert_eq!(compare_pixels(&bgra2, &s, &p).mismatches_total, 0);
    }

    /// La démodulation d'une image d'écran exacte retrouve les 72 paquets émis (mots RS
    /// valides construits par vq-sched) : même chemin que l'auto-test réel.
    #[test]
    fn demod_of_exact_screen_finds_all_packets() {
        use std::sync::atomic::AtomicBool;
        let dir = std::env::temp_dir().join(format!("vq-tx-selftest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.bin");
        std::fs::write(
            &path,
            (0..300_000u32)
                .map(|i| (i * 7 % 251) as u8)
                .collect::<Vec<_>>(),
        )
        .unwrap();
        let session = vorqalux_tx::TxSession::open(
            &path,
            &vorqalux_tx::TxConfig::default(),
            &mut |_, _| {},
            &AtomicBool::new(false),
        )
        .unwrap();
        let mut b = vorqalux_tx::p0::Broadcaster::new(
            session,
            vorqalux_tx::p0::BroadcastConfig::p0_120hz(LaneSet::ALL),
        )
        .unwrap();
        let mut f = b.step().unwrap();
        for _ in 0..30 {
            f = b.step().unwrap();
        }
        for (w, h) in [(1920u32, 1080u32), (3200, 2000)] {
            let p = Placement::new(w, h, None).unwrap();
            let mut m = Modulator::new();
            m.render(&f.state);
            let mut gray = vec![0u8; (w * h) as usize];
            m.write_gray(&p.layout, &mut gray).unwrap();
            let d = demodulate(&gray, w, h, &f.state, LaneSet::ALL, 0);
            assert!(d.locked, "{w}x{h} {}", d.status);
            assert_eq!(
                (d.valid_packets, d.matching_packets, d.foreign_packets),
                (72, 72, 0),
                "{w}x{h} {d:?}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
