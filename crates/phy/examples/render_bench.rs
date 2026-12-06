//! Mesure du temps de rendu d'une frame complète.
//!
//! Commande : `cargo run -p vq-phy --release --example render_bench`
//!
//! « Frame complète » = toutes les tuiles redessinées (`render_full`, état entièrement neuf) +
//! conversion sRGB (incluse dans le rendu de tuile) + mise à l'échelle entière vers l'écran.
//! Les chiffres dépendent de la machine ; ils ne valent que pour l'exécution qui les imprime.

use std::time::{Duration, Instant};

use vq_phy::p1::{FineLane, P1FrameState, P1Modulator, FINE_WORD_BYTES};
use vq_phy::profile::{Lane, TILE_COUNT, WORD_BYTES};
use vq_phy::{FrameState, Modulator, ScreenLayout};

struct Rng(u64);

impl Rng {
    fn byte(&mut self) -> u8 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 56) as u8
    }
}

fn random_state(rng: &mut Rng) -> FrameState {
    let mut s = FrameState::default();
    for tile in 0..TILE_COUNT {
        for lane in Lane::ALL {
            let mut w = [0u8; WORD_BYTES];
            w.iter_mut().for_each(|b| *b = rng.byte());
            s.set(tile, lane, Some(w));
        }
    }
    s
}

fn report(name: &str, mut samples: Vec<Duration>) {
    samples.sort();
    let n = samples.len();
    let mean = samples.iter().sum::<Duration>() / n as u32;
    println!(
        "{name:<48} n={n:<4} moyenne={:>8.3} ms  médiane={:>8.3} ms  p99={:>8.3} ms  max={:>8.3} ms",
        mean.as_secs_f64() * 1e3,
        samples[n / 2].as_secs_f64() * 1e3,
        samples[(n * 99) / 100].as_secs_f64() * 1e3,
        samples[n - 1].as_secs_f64() * 1e3,
    );
}

fn bench_p0(name: &str, screen: (u32, u32), rgba: bool, full: bool) {
    let mut rng = Rng(42);
    let states: Vec<FrameState> = (0..16).map(|_| random_state(&mut rng)).collect();
    let layout = Modulator::layout(screen.0, screen.1).expect("écran");
    let len = if rgba {
        layout.rgba_len()
    } else {
        layout.gray_len()
    }
    .expect("taille");
    let mut out = vec![0u8; len];
    let mut m = Modulator::new();
    let mut samples = Vec::new();
    for i in 0..1000 {
        let mut state = states[i % states.len()].clone();
        if !full {
            // Une seule tuile modifiée par rapport à la frame précédente.
            state = m.state().clone();
            let mut w = [0u8; WORD_BYTES];
            w.iter_mut().for_each(|b| *b = rng.byte());
            state.set(i % TILE_COUNT, Lane::H, Some(w));
        }
        let t = Instant::now();
        if full {
            m.render_full(&state);
        } else {
            m.render(&state);
        }
        if rgba {
            m.write_rgba(&layout, &mut out).expect("rgba");
        } else {
            m.write_gray(&layout, &mut out).expect("gris");
        }
        let dt = t.elapsed();
        if i >= 50 {
            samples.push(dt);
        }
    }
    std::hint::black_box(&out);
    report(name, samples);
}

fn bench_p1(name: &str, screen: (u32, u32), rgba: bool) {
    let mut rng = Rng(7);
    let mut state = P1FrameState {
        base: random_state(&mut rng),
        ..Default::default()
    };
    for tile in 0..TILE_COUNT {
        for lane in FineLane::ALL {
            let mut w = [0u8; FINE_WORD_BYTES];
            w.iter_mut().for_each(|b| *b = rng.byte());
            state.fine[tile][lane.index()] = Some(w);
        }
    }
    let layout: ScreenLayout = P1Modulator::layout(screen.0, screen.1).expect("écran");
    let len = if rgba {
        layout.rgba_len()
    } else {
        layout.gray_len()
    }
    .expect("taille");
    let mut out = vec![0u8; len];
    let mut m = P1Modulator::new();
    let mut samples = Vec::new();
    let mut render_only = Vec::new();
    for i in 0..500 {
        let t = Instant::now();
        m.render_full(&state);
        let t_render = t.elapsed();
        if i >= 50 {
            render_only.push(t_render);
        }
        if rgba {
            m.write_rgba(&layout, &mut out).expect("rgba");
        } else {
            m.write_gray(&layout, &mut out).expect("gris");
        }
        let dt = t.elapsed();
        if i >= 50 {
            samples.push(dt);
        }
    }
    std::hint::black_box(&out);
    report(name, samples);
    report("  dont rendu canvas P1 seul (render_full)", render_only);
}

fn main() {
    println!(
        "vq-phy render_bench (profil {})",
        if cfg!(debug_assertions) {
            "debug : NON représentatif"
        } else {
            "release"
        }
    );
    bench_p0("P0 complet + gris 1664x896", (1664, 896), false, true);
    bench_p0("P0 complet + RGBA 1664x896", (1664, 896), true, true);
    bench_p0(
        "P0 complet + gris 1920x1080 (centré)",
        (1920, 1080),
        false,
        true,
    );
    bench_p0(
        "P0 complet + RGBA 1920x1080 (centré)",
        (1920, 1080),
        true,
        true,
    );
    bench_p0(
        "P0 incrémental 1 tuile + gris 1664x896",
        (1664, 896),
        false,
        false,
    );
    bench_p1("P1 complet + gris 1664x896", (1664, 896), false);
    bench_p1("P1 complet + RGBA 1664x896", (1664, 896), true);
}
