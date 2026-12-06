//! Exporte des captures simulées (PNG) avec les coins de marqueurs vrais (homographie du
//! simulateur) et ceux du détecteur VORQALUX, pour comparaison avec `cv2.aruco` par
//! `tools/sim/demod_opencv_compare.py`.
//!
//! Commande : `cargo run -p vq-phy --release --example export_detect -- <dossier>`
//!
//! Coordonnées du JSON : convention OpenCV (centre du pixel `i` en `i`).

#[path = "../tests/common/mod.rs"]
mod common;

use std::fmt::Write as _;
use std::path::PathBuf;

use common::{capture, meta_of, packet_state, screen_image};
use vq_phy::demod::{DemodConfig, Demodulator};
use vq_phy::detect::to_opencv;
use vq_phy::profile;
use vq_sim::{write_png_gray, Channel, ChannelParams, Geometry, ScreenView};

fn view(occ: f64, rot: f64, yaw: f64, pitch: f64) -> Geometry {
    Geometry::ScreenView(ScreenView {
        occupancy: occ,
        rotation_deg: rot,
        yaw_deg: yaw,
        pitch_deg: pitch,
        offset_x_px: 20.0,
        offset_y_px: -12.0,
        hfov_deg: 70.0,
    })
}

fn main() {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "opencv_cmp".into()),
    );
    std::fs::create_dir_all(&dir).expect("dossier");
    let mut cases: Vec<(&str, ChannelParams)> = Vec::new();
    cases.push((
        "ideal_perspective",
        ChannelParams {
            geometry: view(0.9, 3.0, 12.0, -9.0),
            ..ChannelParams::ideal()
        },
    ));
    let mut t = ChannelParams::typical_phone();
    t.geometry = view(0.7, 2.0, 10.0, -6.0);
    cases.push(("typical", t.clone()));
    let mut b = t.clone();
    b.optics.psf_sigma_px = 2.0;
    cases.push(("blur2", b));
    let mut o = t.clone();
    o.geometry = view(0.5, -20.0, -12.0, 8.0);
    cases.push(("occ50_rot20", o));
    let mut r = t.clone();
    r.geometry = view(0.55, 90.0, 5.0, 5.0);
    cases.push(("rot90", r));

    let (state, _) = packet_state(4242, &[]);
    let screen = screen_image(&state, 1920, 1080);
    let layout = vq_phy::Modulator::layout(1920, 1080).expect("layout");
    let mut json = String::from("{\"images\": [\n");
    for (i, (name, params)) in cases.iter().enumerate() {
        let frame = capture(params, &screen, 90 + i as u64);
        let file = format!("{name}.png");
        write_png_gray(&dir.join(&file), &frame).expect("png");
        let ch = Channel::new(params.clone(), 1920, 1080).expect("canal");
        let mut d = Demodulator::new(DemodConfig::default());
        let rep = d.decode_capture(&frame.data, &meta_of(&frame));
        let _ = write!(json, "{{\"file\": \"{file}\", \"truth\": {{");
        for id in 0..4 {
            let c = profile::marker_corners(id).expect("coins");
            let pts: Vec<String> = c
                .iter()
                .map(|&(x, y)| {
                    let (sx, sy) = layout.canvas_to_screen(x, y);
                    let p = ch.homography().apply(sx, sy).expect("point");
                    let q = to_opencv(p);
                    format!("[{:.4}, {:.4}]", q.0, q.1)
                })
                .collect();
            let _ = write!(
                json,
                "\"{id}\": [{}]{}",
                pts.join(", "),
                if id < 3 { ", " } else { "" }
            );
        }
        json.push_str("}, \"vorqalux\": {");
        let dets: Vec<String> = rep
            .markers
            .iter()
            .map(|m| {
                let pts: Vec<String> = m
                    .corners
                    .iter()
                    .map(|&p| {
                        let q = to_opencv(p);
                        format!("[{:.4}, {:.4}]", q.0, q.1)
                    })
                    .collect();
                format!("\"{}\": [{}]", m.id, pts.join(", "))
            })
            .collect();
        json.push_str(&dets.join(", "));
        let _ = writeln!(
            json,
            "}}, \"packets\": {}}}{}",
            rep.observations.len(),
            if i + 1 < cases.len() { "," } else { "" }
        );
        println!(
            "{name}: {} marqueurs, {} paquets",
            rep.markers.len(),
            rep.observations.len()
        );
    }
    json.push_str("]}\n");
    std::fs::write(dir.join("detections.json"), json).expect("json");
    println!("écrit dans {}", dir.display());
}
