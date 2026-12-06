//! Auto-test plein écran (même principe que `vorqalux-tx selftest`) : pendant l'émission, l'état
//! affiché est figé, l'écran réel est capturé par GDI, puis TOUT l'écran est comparé pixel par
//! pixel, tolérance 0, au rendu logiciel du cœur (`FrameRenderer::render`, BGRA) du même
//! (condition, état).
//!
//! La capture GDI lit le tampon d'image composé par Windows (après le rendu wgpu et la
//! composition DWM, avant la LUT matérielle et l'étalonnage de l'écran) : elle prouve que les
//! octets émis arrivent intacts dans le tampon de l'écran, pas ce que la dalle émet.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use vq_lab_core::render::{FrameRenderer, PixelFormat};

use crate::displays::DisplayInfo;
use crate::play::{wait_frozen, Command, Frozen, Phase, Shared};
use crate::producer::{resolve_condition, PlayItem};
use crate::win32;

/// Options de l'auto-test.
#[derive(Debug, Clone)]
pub struct SelftestOptions {
    /// Conditions à capturer (étiquette ou indice) ; vide = toutes.
    pub conditions: Vec<String>,
    /// Émission avant la première capture (s).
    pub warmup_s: f64,
    /// Répertoire des captures PNG (facultatif).
    pub save_dir: Option<PathBuf>,
    /// Coin haut gauche de la zone capturée dans le bureau virtuel (pixels physiques) : celui
    /// de l'écran en plein écran, celui de la zone cliente en fenêtre d'essai (rempli par
    /// l'application à la création de la fenêtre).
    pub capture_origin: Option<(i32, i32)>,
}

/// Liste de lecture de l'auto-test : chaque condition visée, ses trois premiers états (au plus).
pub fn play_list(r: &FrameRenderer, conditions: &[String]) -> Result<Vec<PlayItem>, String> {
    let conds: Vec<u16> = if conditions.is_empty() {
        (0..r.campaign.conditions.len() as u16).collect()
    } else {
        conditions
            .iter()
            .map(|s| resolve_condition(&r.campaign, s))
            .collect::<Result<_, _>>()?
    };
    Ok(conds
        .into_iter()
        .map(|cond| PlayItem {
            cond,
            states: r.schedule.states[usize::from(cond)].min(3),
        })
        .collect())
}

/// Écart de pixel (diagnostic).
#[derive(Debug, Clone, Serialize)]
pub struct PixelDiff {
    pub x: u32,
    pub y: u32,
    /// Capture B, V, R.
    pub got_bgr: [u8; 3],
    /// Attendu B, V, R.
    pub expected_bgr: [u8; 3],
}

/// Comparaison pixel par pixel.
#[derive(Debug, Clone, Default, Serialize)]
pub struct PixelCompare {
    pub width: u32,
    pub height: u32,
    pub compared_pixels: u64,
    pub mismatches: u64,
    pub max_abs_diff: u8,
    pub first_diffs: Vec<PixelDiff>,
}

/// Compare une capture BGRA à l'image attendue BGRA (alpha ignoré) ; tolérance 0.
pub fn compare_bgra(cap: &[u8], expected: &[u8], width: u32, height: u32) -> PixelCompare {
    let mut out = PixelCompare {
        width,
        height,
        ..Default::default()
    };
    let n = width as usize * height as usize;
    if cap.len() != n * 4 || expected.len() != n * 4 {
        out.mismatches = u64::MAX;
        return out;
    }
    for (i, (g, e)) in cap
        .as_chunks::<4>()
        .0
        .iter()
        .zip(expected.as_chunks::<4>().0)
        .enumerate()
    {
        out.compared_pixels += 1;
        let d = (0..3).map(|k| g[k].abs_diff(e[k])).max().unwrap_or(0);
        if d != 0 {
            out.mismatches += 1;
            out.max_abs_diff = out.max_abs_diff.max(d);
            if out.first_diffs.len() < 12 {
                out.first_diffs.push(PixelDiff {
                    x: (i % width as usize) as u32,
                    y: (i / width as usize) as u32,
                    got_bgr: [g[0], g[1], g[2]],
                    expected_bgr: [e[0], e[1], e[2]],
                });
            }
        }
    }
    out
}

/// Résultat d'une capture.
#[derive(Debug, Clone, Serialize)]
pub struct CaptureResult {
    pub index: u32,
    pub target_cond: u16,
    pub cond: u16,
    pub label: String,
    pub state: u32,
    pub seq: u64,
    pub present: u64,
    pub held_presents: u64,
    pub capture_ms: f64,
    pub pixels: PixelCompare,
    pub saved_png: Option<String>,
    pub pass: bool,
}

/// Bilan de l'auto-test.
#[derive(Debug, Clone, Serialize)]
pub struct SelftestReport {
    pub display: DisplayInfo,
    pub captures: Vec<CaptureResult>,
    pub pass: bool,
    pub error: Option<String>,
}

/// Pilote de l'auto-test : tourne sur son propre thread pendant l'émission.
pub fn drive(
    cmd: Sender<Command>,
    shared: Shared,
    display: DisplayInfo,
    renderer: Arc<FrameRenderer>,
    opts: SelftestOptions,
) -> SelftestReport {
    let mut report = SelftestReport {
        display: display.clone(),
        captures: Vec::new(),
        pass: false,
        error: None,
    };
    let targets: Vec<u16> = match play_list(&renderer, &opts.conditions) {
        Ok(l) => l.iter().map(|i| i.cond).collect(),
        Err(e) => {
            report.error = Some(e);
            let _ = cmd.send(Command::Stop);
            return report;
        }
    };
    // Attendre le démarrage effectif.
    let t = Instant::now();
    loop {
        let s = shared.snapshot();
        if s.phase == Phase::Running && s.presents > 0 {
            break;
        }
        if s.phase == Phase::Ended || t.elapsed() > Duration::from_secs(60) {
            report.error = Some(
                s.error
                    .unwrap_or_else(|| "l'émission n'a pas démarré".into()),
            );
            let _ = cmd.send(Command::Stop);
            return report;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_secs_f64(opts.warmup_s));

    // Chaque capture est comparée aussitôt (l'émission continue pendant ce temps) : on ne garde
    // pas en mémoire 25,6 Mo par capture en 3200 × 2000.
    let (w, h) = (renderer.layout.width, renderer.layout.height);
    let mut expected = vec![0u8; renderer.frame_len(PixelFormat::Bgra8)];
    'targets: for &target in &targets {
        let t = Instant::now();
        loop {
            let s = shared.snapshot();
            if s.phase == Phase::Ended {
                report.error = Some(s.error.unwrap_or_else(|| "émission arrêtée".into()));
                break 'targets;
            }
            if s.cond == target {
                break;
            }
            if t.elapsed() > Duration::from_secs(60) {
                report.error = Some(format!("condition {target} jamais affichée"));
                break 'targets;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let (tx, rx) = mpsc::channel();
        if cmd.send(Command::Freeze(tx)).is_err() {
            report.error = Some("thread de présentation arrêté".into());
            break;
        }
        let Some(frozen) = wait_frozen(&rx, Duration::from_secs(5)) else {
            report.error = Some("aucune réponse au gel de l'état".into());
            break;
        };
        // Laisser la composition se stabiliser sur l'état figé.
        std::thread::sleep(Duration::from_millis(60));
        let t = Instant::now();
        let (cx, cy) = opts.capture_origin.unwrap_or((display.x, display.y));
        let cap = win32::capture_screen_bgra(cx, cy, w, h);
        let capture_ms = t.elapsed().as_secs_f64() * 1e3;
        let _ = cmd.send(Command::Resume);
        let cap = match cap {
            Ok(c) => c,
            Err(e) => {
                report.error = Some(format!("capture d'écran : {e}"));
                break;
            }
        };
        let i = report.captures.len();
        report.captures.push(check_capture(
            &renderer,
            &mut expected,
            &cap,
            frozen,
            target,
            i,
            capture_ms,
            &display,
            &opts,
            w,
            h,
            &mut report.error,
        ));
    }
    let _ = cmd.send(Command::Stop);
    report.pass = report.error.is_none()
        && report.captures.len() == targets.len()
        && report.captures.iter().all(|c| c.pass);
    report
}

/// Compare une capture au rendu attendu du même (condition, état) et l'enregistre si demandé.
#[allow(clippy::too_many_arguments)] // éléments indépendants d'une capture
fn check_capture(
    renderer: &FrameRenderer,
    expected: &mut [u8],
    cap: &[u8],
    frozen: Frozen,
    target: u16,
    index: usize,
    capture_ms: f64,
    display: &DisplayInfo,
    opts: &SelftestOptions,
    w: u32,
    h: u32,
    error: &mut Option<String>,
) -> CaptureResult {
    let pixels = match renderer.render(frozen.cond, frozen.state, PixelFormat::Bgra8, expected) {
        Ok(()) => compare_bgra(cap, expected, w, h),
        Err(e) => {
            error.get_or_insert(format!("rendu attendu : {e}"));
            PixelCompare {
                mismatches: u64::MAX,
                ..Default::default()
            }
        }
    };
    let saved_png = opts.save_dir.as_ref().and_then(|dir| {
        let path = dir.join(format!(
            "selftest_display{}_{index:02}_c{}_s{}.png",
            display.index, frozen.cond, frozen.state
        ));
        save_rgb_png(&path, cap, w, h).ok()?;
        Some(path.display().to_string())
    });
    let pass = pixels.mismatches == 0;
    CaptureResult {
        index: index as u32,
        target_cond: target,
        cond: frozen.cond,
        label: renderer.campaign.conditions[usize::from(frozen.cond)]
            .label
            .clone(),
        state: frozen.state,
        seq: frozen.seq,
        present: frozen.present,
        held_presents: frozen.held_presents,
        capture_ms,
        pixels,
        saved_png,
        pass,
    }
}

fn save_rgb_png(path: &Path, bgra: &[u8], w: u32, h: u32) -> std::io::Result<()> {
    let rgb: Vec<u8> = bgra
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[2], p[1], p[0]])
        .collect();
    let f = std::fs::File::create(path)?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(std::io::Error::other)?;
    writer
        .write_image_data(&rgb)
        .map_err(std::io::Error::other)?;
    Ok(())
}

/// Résumé lisible.
pub fn print_report(r: &SelftestReport, out: &mut dyn std::io::Write) -> std::io::Result<()> {
    writeln!(out, "Auto-test de rendu — écran {}", r.display.label())?;
    for c in &r.captures {
        let p = &c.pixels;
        writeln!(
            out,
            "  capture {} : condition {} « {} » état {} (seq {}, présentation {}, figé {} présentations, capture {:.0} ms) : {} pixels comparés, {} écarts, écart max {} → {}",
            c.index,
            c.cond,
            c.label,
            c.state,
            c.seq,
            c.present,
            c.held_presents,
            c.capture_ms,
            p.compared_pixels,
            p.mismatches,
            p.max_abs_diff,
            if c.pass { "RÉUSSIE" } else { "ÉCHEC" }
        )?;
        for d in &p.first_diffs {
            writeln!(
                out,
                "      ({}, {}) capturé BVR {:?}, attendu {:?}",
                d.x, d.y, d.got_bgr, d.expected_bgr
            )?;
        }
        if let Some(png) = &c.saved_png {
            writeln!(out, "    capture enregistrée : {png}")?;
        }
    }
    if let Some(e) = &r.error {
        writeln!(out, "  erreur : {e}")?;
    }
    writeln!(
        out,
        "  RÉSULTAT : {}",
        if r.pass { "RÉUSSI" } else { "ÉCHEC" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use vq_lab_core::{Campaign, ModulationRegistry};

    /// Une « capture » exacte passe ; un octet modifié est détecté et localisé.
    #[test]
    fn compare_detects_single_byte() {
        let c = Campaign::from_json(
            r#"{"format":"vqlab-campaign-1","name":"t","seed":9,"conditions":[
              {"label":"rgb","modulation":"pam","levels":4,"channels":"rgb","cell_px":1,"hold":1,"duration_s":0.1}
            ]}"#,
        )
        .unwrap();
        let r = FrameRenderer::new(&c, &ModulationRegistry::default(), 960, 600, 60.0).unwrap();
        let mut e = vec![0u8; r.frame_len(PixelFormat::Bgra8)];
        r.render(0, 2, PixelFormat::Bgra8, &mut e).unwrap();
        let mut cap = e.clone();
        // GDI renvoie un alpha quelconque : ignoré.
        for px in cap.as_chunks_mut::<4>().0 {
            px[3] = 0;
        }
        let ok = compare_bgra(&cap, &e, 960, 600);
        assert_eq!((ok.mismatches, ok.compared_pixels), (0, 960 * 600));
        let i = (300 * 960 + 500) * 4 + 1;
        cap[i] ^= 1;
        let bad = compare_bgra(&cap, &e, 960, 600);
        assert_eq!((bad.mismatches, bad.max_abs_diff), (1, 1));
        assert_eq!((bad.first_diffs[0].x, bad.first_diffs[0].y), (500, 300));
        assert_eq!(compare_bgra(&cap[4..], &e, 960, 600).mismatches, u64::MAX);
        let l = play_list(&r, &[]).unwrap();
        assert_eq!(l, vec![PlayItem { cond: 0, states: 3 }]);
    }
}
