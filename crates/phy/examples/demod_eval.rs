//! Évaluation du démodulateur P0 sur le canal simulé `vq-sim` : taux de paquets valides par
//! voie, faux paquets, temps par image.
//!
//! Commande : `cargo run -p vq-phy --release --example demod_eval -- [typical|degrade|res|rs|time|all]`
//!
//! Les chiffres ne valent que pour l'exécution qui les imprime (seeds fixes, machine locale) ;
//! ce sont des mesures sur canal simulé, pas sur matériel.

#[path = "../tests/common/mod.rs"]
mod common;

use std::time::Instant;

use common::{capture, capture_source, meta_of, packet_state, screen_image, tally, Emitted};
use vq_phy::demod::{DemodConfig, Demodulator};
use vq_phy::profile::Lane;
use vq_sim::{ChannelParams, FrameSequence, Geometry, ScreenView, SequenceEnd};

/// Canal « téléphone typique » : préréglage `typical_phone` de vq-sim, écran à ~70 % de la
/// largeur d'une image 1920×1080, perspective 10°.
pub fn typical(seed: u64) -> ChannelParams {
    let mut p = ChannelParams::typical_phone();
    p.seed = seed;
    p.geometry = Geometry::ScreenView(ScreenView {
        occupancy: 0.7,
        rotation_deg: 2.0,
        yaw_deg: 10.0,
        pitch_deg: -6.0,
        offset_x_px: 20.0,
        offset_y_px: -12.0,
        hfov_deg: 70.0,
    });
    p
}

struct Acc {
    ok: [usize; 4],
    expected: [usize; 4],
    false_packets: usize,
    locked: usize,
    captures: usize,
    ms: Vec<f64>,
}

impl Acc {
    fn new() -> Acc {
        Acc {
            ok: [0; 4],
            expected: [0; 4],
            false_packets: 0,
            locked: 0,
            captures: 0,
            ms: Vec::new(),
        }
    }

    fn line(&self, name: &str) -> String {
        let rate = |l: usize| {
            if self.expected[l] == 0 {
                "   -  ".to_string()
            } else {
                format!(
                    "{:5.1}%",
                    100.0 * self.ok[l] as f64 / self.expected[l] as f64
                )
            }
        };
        let mut ms = self.ms.clone();
        ms.sort_by(f64::total_cmp);
        let med = if ms.is_empty() { 0.0 } else { ms[ms.len() / 2] };
        format!(
            "{name:<34} verrou {}/{}  B {}  H {}  V {}  D {}  faux {}  médiane {:.1} ms",
            self.locked,
            self.captures,
            rate(0),
            rate(1),
            rate(2),
            rate(3),
            self.false_packets,
            med
        )
    }
}

fn run(acc: &mut Acc, params: &ChannelParams, sw: u32, sh: u32, seed: u64, cfg: &DemodConfig) {
    let (state, emitted) = packet_state(seed, &[]);
    let screen = screen_image(&state, sw, sh);
    let frame = capture(params, &screen, seed);
    let mut d = Demodulator::new(cfg.clone());
    let t = Instant::now();
    let r = d.decode_capture(&frame.data, &meta_of(&frame));
    acc.ms.push(t.elapsed().as_secs_f64() * 1e3);
    let tl = tally(&r, &[&emitted]);
    acc.captures += 1;
    if r.lock.is_some() {
        acc.locked += 1;
    }
    for l in 0..4 {
        acc.ok[l] += tl.per_lane[l];
        acc.expected[l] += emitted.iter().filter(|e| e.1.index() == l).count();
    }
    acc.false_packets += tl.false_packets;
}

fn typical_table(n: u64) {
    println!("== Canal téléphone typique (1920×1080, écran ~70 %, perspective 10°, flou σ=1) ==");
    let cfg = DemodConfig::default();
    let mut acc = Acc::new();
    for s in 0..n {
        run(&mut acc, &typical(100 + s), 1920, 1080, 1000 + s, &cfg);
    }
    println!("{}", acc.line(&format!("typique ({n} captures)")));
}

fn degrade_table(n: u64) {
    println!("== Dégradation (base : téléphone typique 1920×1080) ==");
    let cfg = DemodConfig::default();
    for sigma in [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0] {
        let mut acc = Acc::new();
        for s in 0..n {
            let mut p = typical(200 + s);
            p.optics.psf_sigma_px = sigma;
            run(&mut acc, &p, 1920, 1080, 2000 + s, &cfg);
        }
        println!("{}", acc.line(&format!("flou σ={sigma:.1} px")));
    }
    for (fw, rn) in [
        (20000.0, 0.001),
        (6000.0, 0.002),
        (2000.0, 0.005),
        (800.0, 0.01),
        (300.0, 0.02),
    ] {
        let mut acc = Acc::new();
        for s in 0..n {
            let mut p = typical(300 + s);
            p.sensor.full_well_e = fw;
            p.sensor.read_noise = rn;
            run(&mut acc, &p, 1920, 1080, 3000 + s, &cfg);
        }
        println!(
            "{}",
            acc.line(&format!("bruit puits {fw:.0} e⁻, lecture {rn}"))
        );
    }
    for occ in [0.8, 0.5, 0.3] {
        let mut acc = Acc::new();
        for s in 0..n {
            let mut p = typical(400 + s);
            if let Geometry::ScreenView(v) = &mut p.geometry {
                v.occupancy = occ;
            }
            run(&mut acc, &p, 1920, 1080, 4000 + s, &cfg);
        }
        println!(
            "{}",
            acc.line(&format!("écran {:.0} % de l'image", occ * 100.0))
        );
    }
}

fn resolution_table(n: u64) {
    println!("== Résolutions capteur (téléphone typique, écran ~70 %) ==");
    let cfg = DemodConfig::default();
    for (w, h) in [(1280u32, 720u32), (1920, 1080), (3840, 2160)] {
        let mut acc = Acc::new();
        for s in 0..n {
            let mut p = typical(500 + s);
            p.sensor.width = w;
            p.sensor.height = h;
            // Le flou reste ~1 pixel capteur : à résolution double, l'optique est meilleure.
            run(&mut acc, &p, 1920, 1080, 5000 + s, &cfg);
        }
        println!("{}", acc.line(&format!("{w}×{h}")));
    }
}

/// Rolling shutter : l'écran change d'état pendant la lecture du capteur.
fn rolling_table(n: u64) {
    println!("== Rolling shutter + exposition intégrée, transition d'état pendant la capture ==");
    for exposure in [1.0 / 120.0, 1.0 / 2000.0] {
        for row_retry in [true, false] {
            let cfg = DemodConfig {
                row_erasure_retry: row_retry,
                ..DemodConfig::default()
            };
            rolling_run(n, &cfg, row_retry, exposure);
        }
    }
}

fn rolling_run(n: u64, cfg: &DemodConfig, row_retry: bool, exposure: f64) {
    let mut acc_all = Acc::new();
    let mut from_a = 0usize;
    let mut from_b = 0usize;
    for s in 0..n {
        let (sa, ea) = packet_state(6000 + 2 * s, &[]);
        let (sb, eb) = packet_state(6001 + 2 * s, &[]);
        let fa = screen_image(&sa, 1920, 1080);
        let fb = screen_image(&sb, 1920, 1080);
        // 60 Hz : présentations paires = A, impaires = B ; chaque état tenu 1 rafraîchissement.
        let seq = FrameSequence::new(vec![fa, fb], SequenceEnd::Loop).expect("séquence");
        let mut p = typical(600 + s);
        p.display.phase_s = 0.0;
        p.display.repeat_prob = 0.0;
        p.sensor.exposure_s = exposure;
        // Même exposition lumineuse : gain compensé pour une exposition courte.
        p.sensor.exposure_gain = 1.0;
        // Début d'exposition de la ligne 0 à 30 % d'une période : la transition A→B balaie
        // l'image (readout 20 ms > période 16,7 ms).
        let t0 = 0.3 / 60.0 + (s as f64) * 0.0011;
        let frame = capture_source(&p, &seq, t0, s);
        let mut d = Demodulator::new(cfg.clone());
        let t = Instant::now();
        let r = d.decode_capture(&frame.data, &meta_of(&frame));
        acc_all.ms.push(t.elapsed().as_secs_f64() * 1e3);
        let both: [&[Emitted]; 2] = [&ea, &eb];
        let tl = tally(&r, &both);
        let ta = tally(&r, &[&ea]);
        let tb = tally(&r, &[&eb]);
        from_a += ta.total();
        from_b += tb.total();
        acc_all.captures += 1;
        acc_all.locked += usize::from(r.lock.is_some());
        acc_all.false_packets += tl.false_packets;
        for l in 0..4 {
            acc_all.ok[l] += tl.per_lane[l];
            acc_all.expected[l] += 18;
        }
    }
    println!(
        "{}",
        acc_all.line(&format!(
            "A→B exp {:.1} ms, rangées {}",
            exposure * 1e3,
            if row_retry { "oui" } else { "non" }
        ))
    );
    println!("   paquets issus de l'état A : {from_a}, de l'état B : {from_b}");
}

fn timing(n: usize) {
    println!("== Temps par image (--release, image suivie, 1 cœur puis tuiles en parallèle) ==");
    for (w, h) in [(1920u32, 1080u32), (3840, 2160)] {
        let (state, _) = packet_state(77, &[]);
        let screen = screen_image(&state, 1920, 1080);
        let mut p = typical(700);
        p.sensor.width = w;
        p.sensor.height = h;
        let frame = capture(&p, &screen, 7);
        let meta = meta_of(&frame);
        for parallel in [false, true] {
            let cfg = DemodConfig {
                parallel,
                ..DemodConfig::default()
            };
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(if parallel { 0 } else { 1 })
                .build()
                .expect("pool");
            pool.install(|| {
                let mut d = Demodulator::new(cfg.clone());
                // Détection initiale (à froid).
                let mut cold = Vec::new();
                for _ in 0..5 {
                    d.reset_tracking();
                    let t = Instant::now();
                    let r = d.decode_capture(&frame.data, &meta);
                    cold.push((t.elapsed().as_secs_f64() * 1e3, r.timings));
                }
                let mut warm = Vec::new();
                let mut last = None;
                for _ in 0..n {
                    let t = Instant::now();
                    let r = d.decode_capture(&frame.data, &meta);
                    warm.push(t.elapsed().as_secs_f64() * 1e3);
                    last = Some(r);
                }
                warm.sort_by(f64::total_cmp);
                cold.sort_by(|a, b| a.0.total_cmp(&b.0));
                let r = last.expect("au moins une image");
                let ok = r.observations.len();
                let tm = r.timings;
                println!(
                    "{w}×{h} {:<10} détection initiale médiane {:.1} ms (détection {:.1} ms) | suivi médiane {:.2} ms, min {:.2} ms, p90 {:.2} ms | {ok} paquets | étapes : entrée {:.2} détection {:.2} géométrie {:.2} tuiles-échant. {:.2} tuiles-décision {:.2} ms",
                    if parallel { "parallèle" } else { "1 cœur" },
                    cold[cold.len() / 2].0,
                    cold[cold.len() / 2].1.detect.as_secs_f64() * 1e3,
                    warm[warm.len() / 2],
                    warm[0],
                    warm[warm.len() * 9 / 10],
                    tm.input.as_secs_f64() * 1e3,
                    tm.detect.as_secs_f64() * 1e3,
                    tm.geometry.as_secs_f64() * 1e3,
                    tm.tiles_sample.as_secs_f64() * 1e3,
                    tm.tiles_decode.as_secs_f64() * 1e3,
                );
                let _ = Lane::B;
            });
        }
    }
}

fn main() {
    let what = std::env::args().nth(1).unwrap_or_else(|| "all".into());
    let n: u64 = std::env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(4);
    if what == "typical" || what == "all" {
        typical_table(n);
    }
    if what == "harsh" || what == "all" {
        println!("== Préréglage vq-sim « harsh » (yaw 15°, pitch −12°, flou 2,5 px, reflet) ==");
        let cfg = DemodConfig::default();
        let mut acc = Acc::new();
        for s in 0..n {
            let mut p = ChannelParams::harsh();
            p.seed = 800 + s;
            run(&mut acc, &p, 1920, 1080, 8000 + s, &cfg);
        }
        println!("{}", acc.line(&format!("harsh ({n} captures)")));
    }
    if what == "degrade" || what == "all" {
        degrade_table(n);
    }
    if what == "res" || what == "all" {
        resolution_table(n);
    }
    if what == "rs" || what == "all" {
        rolling_table(n);
    }
    if what == "time" || what == "all" {
        timing(30);
    }
}
