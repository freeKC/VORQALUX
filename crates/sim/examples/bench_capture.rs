//! Mesure du temps de capture 1920x1080 (flou + bruit + rolling shutter).
//!
//! Commande : `cargo run -p vq-sim --release --example bench_capture [-- <dossier_png>]`
//! Si un dossier est fourni, la première capture de chaque préréglage y est écrite en PNG.

use std::path::PathBuf;
use std::time::Instant;

use vq_sim::{
    write_png_gray, Channel, ChannelParams, FnScreen, LinearImage, PresentationCache, Simulator,
};

fn hash01(i: u64) -> f32 {
    let mut z = i.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

/// Présentation k : blocs 8x8 à 0.3/0.7, différents à chaque présentation.
fn pattern(k: i64) -> LinearImage {
    LinearImage::from_fn(1920, 1080, |x, y| {
        let cell = ((y / 8) as u64 * 240 + (x / 8) as u64) ^ ((k as u64) << 20);
        if hash01(cell) < 0.5 {
            0.3
        } else {
            0.7
        }
    })
    .expect("dimensions valides")
}

/// (minimum, médiane) : la machine pouvant être partagée, le minimum approche le coût CPU réel.
fn stats(mut v: Vec<f64>) -> (f64, f64) {
    v.sort_by(|a, b| a.total_cmp(b));
    (v[0], v[v.len() / 2])
}

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let out_dir = std::env::args().nth(1).map(PathBuf::from);
    let threads_list = [1usize, 0];
    for (name, params) in [
        ("typical_phone", ChannelParams::typical_phone()),
        ("harsh", ChannelParams::harsh()),
        // Sous-pixels + Bayer (PSF avant échantillonnage), PWM, bougé, ISP.
        ("handheld_structured", ChannelParams::handheld_structured()),
    ] {
        for &threads in &threads_list {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()?;
            let n_threads = pool.current_num_threads();
            pool.install(|| -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
                // Rendu des présentations hors chronométrage (coût de l'émetteur, pas du canal).
                let frames: Vec<LinearImage> = (0..8).map(pattern).collect();
                let src = FnScreen::new(1920, 1080, |k: i64, _t: f64| {
                    frames[k.rem_euclid(8) as usize].clone()
                });
                let ch = Channel::new(params.clone(), 1920, 1080)?;

                // Capture à froid : préparation de toutes les présentations recouvertes incluse.
                let mut cold = Vec::new();
                for i in 0..5 {
                    let t = Instant::now();
                    let f = ch.capture_once(&src, 0.25 + i as f64 * 0.0333, i)?;
                    cold.push(t.elapsed().as_secs_f64() * 1e3);
                    if i == 0 && threads == 1 {
                        if let Some(dir) = &out_dir {
                            write_png_gray(&dir.join(format!("{name}.png")), &f)?;
                        }
                    }
                }
                // Régime établi : capture seule, présentations déjà en cache.
                let mut cache = PresentationCache::new(16);
                let mut warm = Vec::new();
                for i in 0..12 {
                    let t0 = 0.25 + i as f64 * 0.0333;
                    ch.irradiance(&src, t0, &mut cache)?; // remplit le cache
                    let t = Instant::now();
                    ch.capture(&src, t0, i, &mut cache)?;
                    warm.push(t.elapsed().as_secs_f64() * 1e3);
                }
                // Simulation cadencée complète (horloge, pertes, cache glissant).
                let mut sim = Simulator::new(
                    params.clone(),
                    FnScreen::new(1920, 1080, |k: i64, _t: f64| {
                        frames[k.rem_euclid(8) as usize].clone()
                    }),
                )?;
                let t = Instant::now();
                let n = 20;
                for _ in 0..n {
                    sim.next_frame()?;
                }
                let per_frame = t.elapsed().as_secs_f64() * 1e3 / n as f64;
                let (cmin, cmed) = stats(cold);
                let (wmin, wmed) = stats(warm);
                println!(
                    "{name:14} threads={n_threads:2} : à froid min {cmin:6.1} / méd {cmed:6.1} ms | \
                     cache chaud min {wmin:6.1} / méd {wmed:6.1} ms | simulateur {per_frame:6.1} ms/image"
                );
                Ok(())
            })?;
        }
    }
    Ok(())
}
