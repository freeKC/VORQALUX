//! Diagnostic d'une capture simulée : marqueurs, verrou, voies.
//!
//! Commande : `cargo run -p vq-phy --release --example demod_debug -- <sigma> <occupation> [png|-]
//! [seed_canal] [seed_paquets] [puits_e] [bruit_lecture]`

#[path = "../tests/common/mod.rs"]
mod common;

use common::{capture, meta_of, packet_state, screen_image, tally};
use vq_phy::demod::{DemodConfig, Demodulator};
use vq_sim::{write_png_gray, ChannelParams, Geometry, ScreenView};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let sigma: f64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let occ: f64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0.7);
    let num = |i: usize, d: f64| args.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let mut p = if std::env::var("VQ_HARSH").is_ok() {
        ChannelParams::harsh()
    } else {
        ChannelParams::typical_phone()
    };
    p.seed = num(4, 200.0) as u64;
    p.sensor.full_well_e = num(6, p.sensor.full_well_e);
    p.sensor.read_noise = num(7, p.sensor.read_noise);
    p.optics.psf_sigma_px = sigma;
    if std::env::var("VQ_HARSH").is_err() {
        p.geometry = Geometry::ScreenView(ScreenView {
            occupancy: occ,
            rotation_deg: 2.0,
            yaw_deg: 10.0,
            pitch_deg: -6.0,
            offset_x_px: 20.0,
            offset_y_px: -12.0,
            hfov_deg: 70.0,
        });
    }
    let (state, emitted) = packet_state(num(5, 2000.0) as u64, &[]);
    let screen = screen_image(&state, 1920, 1080);
    let frame = capture(&p, &screen, 1);
    if let Some(path) = args.get(3).filter(|s| s.as_str() != "-") {
        write_png_gray(std::path::Path::new(path), &frame).expect("png");
    }
    let mut d = Demodulator::new(DemodConfig::default());
    let r = d.decode_capture(&frame.data, &meta_of(&frame));
    println!("statut {:?}", r.status);
    println!("détecteur {:?}", d.detector_stats());
    for m in &r.markers {
        println!(
            "marqueur {} ham {} noir {:.0} blanc {:.0} raffiné {} coins {:?}",
            m.id, m.hamming, m.black, m.white, m.refined, m.corners
        );
    }
    if let Some(l) = r.lock {
        println!(
            "verrou résidu {:.3} px, macro {:.2} px, lut {:?}",
            l.residual_rms_px, l.macro_cell_px, l.lut_source
        );
    }
    println!("voies {:?}", r.lanes);
    for (i, t) in r.tiles.iter().enumerate() {
        println!("tuile {i:2} {:?}", t);
    }
    println!("{:?}", tally(&r, &[&emitted]));
}
