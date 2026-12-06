//! Mesures longues du lot L3 de l'ADR 0012 (format FF1), hors de la suite de tests.
//!
//! ```text
//! cargo run --release -p vq-fast --example ff1_bench -- <commande> --out DIR [--states N]
//!
//!   ideal      critère (a) : boucle rendu → récepteur complet sur l'image rendue (caméra
//!              identité), 3200 × 2000, M ∈ {20, 12} × c ∈ {2, 3} × codes 0 à 6 (TEST ; 3 :
//!              décidé le 2026-12-03 ; 4 à 6 : codes expérimentaux du lot « hauts rendements »)
//!   render     coût de préparation d'un état (rendu complet, hors écran), 3200 × 2000 et
//!              3840 × 2160 (TEST, ce PC ; objectif L5 : < 66 ms au p99)
//!   degraded   critère (c) : caméra synthétique dégradée (flou, bruit, vignetage, déformation
//!              locale, obturateur déroulant, marqueur effacé), 3200 × 2000, taux de blocs
//!              perdus par code (SIMULATION, non calibrée sur le matériel)
//!   bootstrap  critère (b) : amorçage sans connaître L × H, --states N poses tirées au hasard
//!              par écran et par caméra (défaut 20 ; un état différent par pose) (TEST)
//!   markers    faux candidats de marqueur dans le bandeau, règle du labo contre règle FF1 (TEST)
//!   probe      diagnostic d'une image (FF1_PROBE=<compteur hexadécimal>, --only M,c,code)
//!
//! `render` relève la charge de la machine (PowerShell) avant, pendant et après ; `--burn N`
//! fait tourner N fils de calcul pendant la mesure (charge contrôlée) et écrit
//! `render_burnN.csv`. Modes : pool global de `rayon`, pools dédiés de 4 et 8 fils, un fil.
//! ```
//!
//! `ideal` accepte `--only M,c,code` ; `FF1_DEBUG=1` imprime le bilan du front image par image.
//!
//! Rien n'est une mesure physique ni un transfert. Les CSV sont écrits dans `DIR`.

#[path = "../tests/common/ff1sim.rs"]
mod ff1sim;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use ff1sim::{capture, erase_marker, input, payloads, Camera};
use vq_fast::ff1::front::Ff1Front;
use vq_fast::ff1::{
    Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1Receiver, Ff1ReceiverConfig, Ff1Renderer,
};

/// Banc de labo : codes décidés 0 à 3 ET codes EXPÉRIMENTAUX 4 à 6 (lot « hauts rendements »),
/// admis explicitement (le récepteur du produit n'admet pas 4 à 6).
const LAB_CODES: Ff1CodeSet = Ff1CodeSet::WithExperimental;

/// Récepteur par défaut, codes expérimentaux admis.
fn lab_receiver_config() -> Ff1ReceiverConfig {
    Ff1ReceiverConfig {
        codes: LAB_CODES,
        ..Ff1ReceiverConfig::default()
    }
}
use vq_fast::front::FrontOptions;

struct Args {
    cmd: String,
    out: PathBuf,
    states: Option<u32>,
    /// Réglage seul `M,c,code` (commande `ideal`).
    only: Option<(u8, u8, u8)>,
}

fn args() -> Args {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| {
        a.iter()
            .position(|x| x == k)
            .and_then(|p| a.get(p + 1).cloned())
    };
    let only = get("--only").and_then(|s| {
        let v: Vec<u8> = s.split(',').filter_map(|x| x.parse().ok()).collect();
        (v.len() == 3).then(|| (v[0], v[1], v[2]))
    });
    Args {
        cmd: a.first().cloned().unwrap_or_default(),
        out: PathBuf::from(get("--out").unwrap_or_else(|| "ff1_bench_out".into())),
        states: get("--states").and_then(|s| s.parse().ok()),
        only,
    }
}

fn write(a: &Args, name: &str, text: &str) {
    std::fs::create_dir_all(&a.out).expect("répertoire");
    std::fs::write(a.out.join(name), text).expect("écriture");
    println!("écrit : {}", a.out.join(name).display());
}

fn pct(v: &mut [f64], q: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    v[((v.len() as f64 - 1.0) * q).round() as usize]
}

/// Bilan d'une boucle.
#[derive(Default)]
struct Tally {
    sent: usize,
    decoded: usize,
    wrong_payloads: usize,
    wrong_bits: usize,
    lost: usize,
    rejected: usize,
    iterations: u64,
    tried: usize,
    locked: usize,
    frames: usize,
    epochs: u32,
    rx_ms: Vec<f64>,
    render_ms: Vec<f64>,
}

fn account(
    t: &mut Tally,
    sent: &BTreeMap<(u32, usize), Vec<u8>>,
    states: Vec<vq_fast::ff1::StateDecoded>,
) {
    for s in states {
        if s.report.lost() > 0 {
            eprintln!(
                "état {:#010x} : {} perdus sur {} ; {:?} ; étalonnage {:?}",
                s.report.counter,
                s.report.lost(),
                s.report.blocks,
                s.report,
                s.calib
            );
        }
        t.lost += s.report.lost() - s.report.rejected_header;
        t.rejected += s.report.rejected_header;
        t.iterations += s.report.iterations;
        t.tried += s.report.blocks - s.report.lost_erased;
        for b in s.blocks {
            match sent.get(&(s.report.counter, b.index)) {
                Some(want) if *want == b.payload => t.decoded += 1,
                Some(want) => {
                    t.wrong_payloads += 1;
                    t.wrong_bits += b
                        .payload
                        .iter()
                        .zip(want)
                        .map(|(x, y)| (x ^ y).count_ones() as usize)
                        .sum::<usize>();
                }
                None => t.wrong_payloads += 1,
            }
        }
    }
}

fn formats(width: u16, height: u16) -> Vec<Ff1Format> {
    let mut v = Vec::new();
    for module in [20u8, 12] {
        for cell_px in [2u8, 3] {
            // Codes 0 à 2 (lot L3), 3 (décidé le 2026-12-03) puis expérimentaux 4 à 6.
            for code in 0..7u8 {
                v.push(Ff1Format {
                    width,
                    height,
                    module,
                    cell_px,
                    code,
                });
            }
        }
    }
    v
}

fn cmd_ideal(a: &Args) {
    let states = a.states.unwrap_or(200);
    let mut csv = String::from(
        "width,height,module,cell_px,code,blocks_per_state,states,frames,frames_locked,blocks_sent,blocks_decoded,blocks_lost,blocks_rejected,wrong_payloads,wrong_bits,mean_iterations,epochs,render_p50_ms,render_p99_ms,rx_p50_ms,rx_p99_ms\n",
    );
    for f in formats(3200, 2000) {
        if a.only
            .is_some_and(|(m, c, k)| (f.module, f.cell_px, f.code) != (m, c, k))
        {
            continue;
        }
        let geo = Arc::new(Ff1Geometry::new_in(f, LAB_CODES).expect("format"));
        let tag = *b"L3-IDEAL";
        let mut tx = Ff1Renderer::new(Arc::clone(&geo), 0, tag).expect("rendu");
        let mut rx = Ff1Receiver::new(lab_receiver_config());
        let start = 0xFFFF_FF00u32;
        let mut sent = BTreeMap::new();
        let mut t = Tally::default();
        for i in 0..states {
            let c = start.wrapping_add(i);
            let pl = payloads(&geo, c, 0x1DEA);
            let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
            let img = tx.render_state(c, &refs).expect("rendu").to_vec();
            t.render_ms.push(tx.last.total_ms);
            for (j, p) in pl.into_iter().enumerate() {
                sent.insert((c, j), p);
                t.sent += 1;
            }
            let t0 = Instant::now();
            let step = rx.push_frame(&input(
                &img,
                usize::from(f.width),
                usize::from(f.height),
                u64::from(i),
                Some(i64::from(i) * 66_666_667),
            ));
            t.rx_ms.push(t0.elapsed().as_secs_f64() * 1e3);
            if std::env::var("FF1_DEBUG").is_ok() {
                let fr = &step.frame;
                eprintln!(
                    "image {i} (compteur {c:#x}) : bandeaux {:?} / {:?} {:?}, vus {:x?}, obs {:x?}, clos {:x?}, propres {:.4}, règles {}, préc. {}",
                    fr.headers[0].map(|h| h.counter),
                    fr.headers[1].map(|h| h.counter),
                    fr.banner_errors,
                    fr.seen,
                    step.observed,
                    step.states.iter().map(|s| s.report.counter).collect::<Vec<_>>(),
                    fr.clean_row_fraction,
                    fr.ruler_rows,
                    fr.identified_by_previous
                );
            }
            t.frames += 1;
            t.locked += usize::from(step.frame.locked);
            account(&mut t, &sent, step.states);
        }
        let fl = rx.flush();
        account(&mut t, &sent, fl);
        t.epochs = rx.epoch();
        let line = format!(
            "{},{},{},{},{},{},{states},{},{},{},{},{},{},{},{},{:.2},{},{:.1},{:.1},{:.1},{:.1}",
            f.width,
            f.height,
            f.module,
            f.cell_px,
            f.code,
            geo.capacity.blocks,
            t.frames,
            t.locked,
            t.sent,
            t.decoded,
            t.sent - t.decoded - t.wrong_payloads,
            t.rejected,
            t.wrong_payloads,
            t.wrong_bits,
            t.iterations as f64 / t.tried.max(1) as f64,
            t.epochs,
            pct(&mut t.render_ms, 0.5),
            pct(&mut t.render_ms, 0.99),
            pct(&mut t.rx_ms, 0.5),
            pct(&mut t.rx_ms, 0.99)
        );
        println!("{line}");
        csv.push_str(&line);
        csv.push('\n');
    }
    write(a, "ideal.csv", &csv);
}

/// Charge moyenne des processeurs de la machine (%, Windows : `Win32_Processor.LoadPercentage`,
/// lue par PowerShell) ; `None` ailleurs ou en cas d'échec.
fn machine_load() -> Option<f64> {
    let out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "(Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average",
        ])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

/// Fils qui tournent à vide jusqu'à `stop` (charge machine contrôlée, `--burn N`).
fn burners(
    n: usize,
    stop: &Arc<std::sync::atomic::AtomicBool>,
) -> Vec<std::thread::JoinHandle<()>> {
    (0..n)
        .map(|_| {
            let stop = Arc::clone(stop);
            std::thread::spawn(move || {
                let mut x = 1u64;
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    for _ in 0..10_000 {
                        x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                    }
                    std::hint::black_box(x);
                }
            })
        })
        .collect()
}

fn cmd_render(a: &Args) {
    let states = a.states.unwrap_or(300);
    let burn: usize = std::env::args()
        .skip_while(|x| x != "--burn")
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let load_before = machine_load();
    let threads = burners(burn, &stop);
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let load_burning = machine_load();
    println!("charge avant : {load_before:?} % ; avec {burn} fils de charge : {load_burning:?} %");
    let pools: Vec<(String, Option<Arc<rayon::ThreadPool>>)> = [4usize, 8]
        .iter()
        .map(|&n| {
            (
                format!("pool{n}"),
                Some(Arc::new(
                    rayon::ThreadPoolBuilder::new()
                        .num_threads(n)
                        .build()
                        .expect("pool"),
                )),
            )
        })
        .collect();
    let mut csv = String::from(
        "width,height,module,cell_px,code,mode,states,encode_p50_ms,interleave_p50_ms,paint_p50_ms,total_p50_ms,total_p99_ms,total_max_ms,threads,burn_threads,load_before_pct,load_with_burn_pct,load_after_pct\n",
    );
    let mut cfgs: Vec<Ff1Format> = Vec::new();
    for (w, h) in [(3200u16, 2000u16), (3840, 2160)] {
        for (cell_px, code) in [(2u8, 0u8), (2, 1), (2, 2), (3, 0)] {
            cfgs.push(Ff1Format {
                width: w,
                height: h,
                module: 20,
                cell_px,
                code,
            });
        }
    }
    cfgs.push(Ff1Format {
        module: 12,
        ..Ff1Format::default_for(3200, 2000)
    });
    for f in cfgs {
        let geo = Arc::new(Ff1Geometry::new_in(f, LAB_CODES).expect("format"));
        let mut tx = Ff1Renderer::new(Arc::clone(&geo), 0, *b"L3-TIMER").expect("rendu");
        // Charges préparées à l'avance (le transport les fournira) : seul le rendu est mesuré.
        let pls: Vec<Vec<Vec<u8>>> = (0..8u32).map(|c| payloads(&geo, c, 5)).collect();
        let mut modes: Vec<(String, bool, Option<Arc<rayon::ThreadPool>>, usize)> =
            vec![("parallele".into(), true, None, rayon::current_num_threads())];
        for (name, pool) in &pools {
            let n = pool.as_ref().map_or(0, |p| p.current_num_threads());
            modes.push((name.clone(), true, pool.clone(), n));
        }
        modes.push(("un_fil".into(), false, None, 1));
        let mut lines = Vec::new();
        for (mode, parallel, pool, nthreads) in modes {
            tx.set_parallel(parallel);
            tx.set_thread_pool(pool);
            let (mut enc, mut il, mut paint, mut tot) = (vec![], vec![], vec![], vec![]);
            for i in 0..states + 5 {
                let refs: Vec<&[u8]> = pls[(i % 8) as usize].iter().map(Vec::as_slice).collect();
                tx.render_state(i, &refs).expect("rendu");
                if i >= 5 {
                    enc.push(tx.last.encode_ms);
                    il.push(tx.last.interleave_ms);
                    paint.push(tx.last.paint_ms);
                    tot.push(tx.last.total_ms);
                }
            }
            let line = format!(
                "{},{},{},{},{},{mode},{states},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{nthreads},{burn},{},{}",
                f.width,
                f.height,
                f.module,
                f.cell_px,
                f.code,
                pct(&mut enc, 0.5),
                pct(&mut il, 0.5),
                pct(&mut paint, 0.5),
                pct(&mut tot, 0.5),
                pct(&mut tot, 0.99),
                pct(&mut tot, 1.0),
                load_before.map_or("NA".into(), |x| format!("{x:.0}")),
                load_burning.map_or("NA".into(), |x| format!("{x:.0}")),
            );
            println!("{line}");
            lines.push(line);
        }
        // Charge relevée après chaque format (tous ses modes).
        let after = machine_load().map_or("NA".into(), |x| format!("{x:.0}"));
        for l in lines {
            csv.push_str(&l);
            csv.push(',');
            csv.push_str(&after);
            csv.push('\n');
        }
    }
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    for t in threads {
        let _ = t.join();
    }
    let name = if burn == 0 {
        "render.csv".to_string()
    } else {
        format!("render_burn{burn}.csv")
    };
    write(a, &name, &csv);
}

fn cmd_degraded(a: &Args) {
    let states = a.states.unwrap_or(24);
    let mut csv = String::from(
        "width,height,module,cell_px,code,scale_sensor_per_screen_px,blocks_per_state,states,frames,frames_locked,blocks_sent,blocks_decoded,blocks_lost,bler,wrong_payloads,mean_iterations,epochs\n",
    );
    for scale in [0.92f64, 1.2] {
        for (cell_px, code) in [(2u8, 0u8), (2, 1), (2, 2), (3, 0), (3, 1), (3, 2)] {
            let f = Ff1Format {
                cell_px,
                code,
                ..Ff1Format::default_for(3200, 2000)
            };
            let geo = Arc::new(Ff1Geometry::new_in(f, LAB_CODES).expect("format"));
            let tag = *b"L3-DEGR!";
            let mut tx = Ff1Renderer::new(Arc::clone(&geo), 0, tag).expect("rendu");
            let mut rx = Ff1Receiver::new(lab_receiver_config());
            let start = 0x00C0_FFEEu32;
            let mut sent = BTreeMap::new();
            let mut imgs = Vec::new();
            for i in 0..=states {
                let c = start + i;
                let pl = payloads(&geo, c, 9);
                let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
                imgs.push(tx.render_state(c, &refs).expect("rendu").to_vec());
                if i < states {
                    for (j, p) in pl.into_iter().enumerate() {
                        sent.insert((c, j), p);
                    }
                }
            }
            let mut t = Tally {
                sent: sent.len(),
                ..Default::default()
            };
            for i in 0..states as usize {
                for k in 0..2u64 {
                    let idx = 2 * i as u64 + k;
                    let cam = Camera::degraded(3200, 2000, scale, 7000 + idx);
                    let mut top = imgs[i].clone();
                    if idx % 5 == 4 {
                        erase_marker(&mut top, &geo.layout, (idx as usize / 5) % 4);
                    }
                    let band = (cam.sh as f64 * 0.55, cam.sh as f64 * 0.8);
                    let bottom = (k == 1).then(|| (imgs[i + 1].as_slice(), band));
                    let shot = capture(&cam, &geo.layout, &top, bottom);
                    let step = rx.push_frame(&input(
                        &shot,
                        cam.sw,
                        cam.sh,
                        idx,
                        Some(idx as i64 * 33_333_333),
                    ));
                    t.frames += 1;
                    t.locked += usize::from(step.frame.locked);
                    account(&mut t, &sent, step.states);
                }
            }
            let fl = rx.flush();
            account(&mut t, &sent, fl);
            t.epochs = rx.epoch();
            let lost = t.sent - t.decoded;
            let line = format!(
                "{},{},{},{},{},{scale},{},{states},{},{},{},{},{lost},{:.5},{},{:.2},{}",
                f.width,
                f.height,
                f.module,
                f.cell_px,
                f.code,
                geo.capacity.blocks,
                t.frames,
                t.locked,
                t.sent,
                t.decoded,
                lost as f64 / t.sent.max(1) as f64,
                t.wrong_payloads,
                t.iterations as f64 / t.tried.max(1) as f64,
                t.epochs
            );
            println!("{line}");
            csv.push_str(&line);
            csv.push('\n');
        }
    }
    write(a, "degraded.csv", &csv);
}

/// Caméra de pose tirée au hasard (graine `seed`) : 0,8 à 1,25 px capteur par px écran,
/// rotation ±0,06 rad, perspective ±3·10⁻⁶ par px (≈ ±1 % sur la largeur), écran entier dans le
/// capteur ; dégradée (flou, bruit, vignetage, déformation) si `degraded`.
fn posed(w: u32, h: u32, seed: u64, degraded: bool) -> Camera {
    let mut r = vq_softfec::prng::SplitMix::new(seed ^ 0x504F_5345);
    let scale = 0.8 + 0.45 * r.unit();
    let ang = (r.unit() - 0.5) * 0.12;
    let (p1, p2) = ((r.unit() - 0.5) * 6e-6, (r.unit() - 0.5) * 6e-6);
    let (c, s) = (scale * ang.cos(), scale * ang.sin());
    let map = |x: f64, y: f64| {
        let d = p1 * x + p2 * y + 1.0;
        ((c * x - s * y) / d, (s * x + c * y) / d)
    };
    let pts = [
        map(0.0, 0.0),
        map(f64::from(w), 0.0),
        map(f64::from(w), f64::from(h)),
        map(0.0, f64::from(h)),
    ];
    let (minx, miny) = pts
        .iter()
        .fold((f64::MAX, f64::MAX), |(a, b), p| (a.min(p.0), b.min(p.1)));
    let (maxx, maxy) = pts
        .iter()
        .fold((f64::MIN, f64::MIN), |(a, b), p| (a.max(p.0), b.max(p.1)));
    let (dx, dy) = (40.0 - minx, 40.0 - miny);
    // H = T · H0, T = translation (dx, dy).
    let hm = vq_phy::homography::Homography {
        m: [
            [c + dx * p1, -s + dx * p2, dx],
            [s + dy * p1, c + dy * p2, dy],
            [p1, p2, 1.0],
        ],
    };
    let base = Camera {
        hm,
        sw: (maxx - minx) as usize + 80,
        sh: (maxy - miny) as usize + 80,
        ..Camera::ideal(w, h, scale)
    };
    if degraded {
        Camera {
            blur_passes: 1,
            noise: 3.0,
            vignette: 0.25,
            warp: 1.0,
            seed,
            ..base
        }
    } else {
        base
    }
}

fn cmd_bootstrap(a: &Args) {
    let poses = a.states.unwrap_or(20);
    let mut csv = String::from(
        "width,height,module,camera,poses,ok,anchored,scanned,enumerated,failed,a_err_max_pct,b_err_max_pct,scale_min,scale_max,bootstrap_p50_ms,bootstrap_max_ms,first_frame_p50_ms\n",
    );
    let mut cases: Vec<Ff1Format> = [(3200u16, 2000u16), (2560, 1600), (2560, 1440), (1920, 1080)]
        .iter()
        .map(|&(w, h)| Ff1Format::default_for(w, h))
        .collect();
    cases.push(Ff1Format {
        module: 12,
        ..Ff1Format::default_for(3200, 2000)
    });
    for f in cases {
        let geo = Arc::new(Ff1Geometry::new_in(f, LAB_CODES).expect("format"));
        let mut tx = Ff1Renderer::new(Arc::clone(&geo), 0, *b"L3-BOOT!").expect("rendu");
        let (ta, tb) = (
            f64::from(f.width) / f64::from(f.module),
            f64::from(f.height) / f64::from(f.module),
        );
        for cname in ["ideale", "degradee"] {
            let (mut ms, mut first) = (vec![], vec![]);
            let (mut ok, mut anch, mut scan, mut enumd, mut fail) = (0, 0, 0, 0, 0);
            let (mut ea, mut eb, mut smin, mut smax) = (0f64, 0f64, f64::MAX, 0f64);
            for p in 0..poses {
                // Un état différent par pose : bandeau, règles et données changent aussi.
                let counter = 1000 + p;
                let pl = payloads(&geo, counter, 3);
                let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
                let img = tx.render_state(counter, &refs).expect("rendu").to_vec();
                let seed = u64::from(p) * 7919 + u64::from(f.width) + u64::from(f.module);
                let cam = posed(
                    u32::from(f.width),
                    u32::from(f.height),
                    seed,
                    cname == "degradee",
                );
                let sc = cam.hm.m[0][0].hypot(cam.hm.m[1][0]);
                smin = smin.min(sc);
                smax = smax.max(sc);
                let shot = capture(&cam, &geo.layout, &img, None);
                let mut fe = Ff1Front::new(FrontOptions::default());
                let t0 = Instant::now();
                let out = fe.process(&input(&shot, cam.sw, cam.sh, 0, Some(0)));
                first.push(t0.elapsed().as_secs_f64() * 1e3);
                match (out.bootstrap, out.session_change) {
                    (Some(b), Some(h)) if h.format == f && h.counter == counter => {
                        ok += 1;
                        ms.push(b.ms);
                        ea = ea.max((b.ratio_estimate.0 - ta).abs() / ta * 100.0);
                        eb = eb.max((b.ratio_estimate.1 - tb).abs() / tb * 100.0);
                        match b.method {
                            vq_fast::ff1::BootstrapMethod::Anchored => anch += 1,
                            vq_fast::ff1::BootstrapMethod::Scanned { .. } => scan += 1,
                            vq_fast::ff1::BootstrapMethod::Enumerated { .. } => enumd += 1,
                        }
                    }
                    _ => {
                        fail += 1;
                        eprintln!(
                            "échec {}x{} M{} {cname} pose {p} : marqueurs {:#b}",
                            f.width, f.height, f.module, out.markers
                        );
                    }
                }
            }
            let line = format!(
                "{},{},{},{cname},{poses},{ok},{anch},{scan},{enumd},{fail},{ea:.3},{eb:.3},{smin:.3},{smax:.3},{:.2},{:.2},{:.1}",
                f.width,
                f.height,
                f.module,
                pct(&mut ms, 0.5),
                pct(&mut ms, 1.0),
                pct(&mut first, 0.5)
            );
            println!("{line}");
            csv.push_str(&line);
            csv.push('\n');
        }
    }
    write(a, "bootstrap.csv", &csv);
}

/// Faux candidats de marqueur nés dans le bandeau (relecture adverse) : sur `--states N` images
/// rendues (boucle idéale, 3200 × 2000, M ∈ {20, 12}, c = 2, code 0, caméra identité), compte
/// les images où un candidat d'identifiant 0..3 est loin (> 2 px) du vrai marqueur, celles où
/// la règle du labo (plus grand à Hamming égal) en retient un, et celles où la règle FF1
/// (`vq_fast::ff1::front::select_markers`) en retient un.
fn cmd_markers(a: &Args) {
    use vq_fast::front::{Locator, Sensor};
    let states = a.states.unwrap_or(200);
    let mut csv = String::from(
        "width,height,module,cell_px,code,images,images_with_false_candidate,false_candidates,lab_rule_picks_false,ff1_rule_picks_false\n",
    );
    for module in [20u8, 12] {
        let f = Ff1Format {
            module,
            ..Ff1Format::default_for(3200, 2000)
        };
        let geo = Arc::new(Ff1Geometry::new_in(f, LAB_CODES).expect("format"));
        let mut tx = Ff1Renderer::new(Arc::clone(&geo), 0, *b"L3-IDEAL").expect("rendu");
        let truth: Vec<[(f64, f64); 4]> = (0..4).map(|id| geo.layout.marker_corners(id)).collect();
        let far = |id: usize, c: &[(f64, f64); 4]| {
            (0..4).any(|k| {
                (c[k].0 - truth[id][k].0).abs() > 2.0 || (c[k].1 - truth[id][k].1).abs() > 2.0
            })
        };
        let (mut with_false, mut n_false, mut lab_false, mut ff1_false) = (0, 0, 0, 0);
        for i in 0..states {
            let c = 0xFFFF_FF00u32.wrapping_add(i);
            let pl = payloads(&geo, c, 0x1DEA);
            let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
            let img = tx.render_state(c, &refs).expect("rendu").to_vec();
            let sensor = Sensor::new(&img, 3200, 2000).expect("capteur");
            let mut loc = Locator::default();
            let lab = loc.detect(&sensor);
            let fals = loc
                .candidates()
                .iter()
                .filter(|m| m.id < 4 && far(m.id, &m.corners))
                .count();
            n_false += fals;
            with_false += usize::from(fals > 0);
            lab_false += usize::from(
                lab.iter()
                    .enumerate()
                    .any(|(id, m)| m.is_some_and(|m| far(id, &m.corners))),
            );
            let ff1 = vq_fast::ff1::front::select_markers(loc.candidates());
            ff1_false += usize::from(
                ff1.iter()
                    .enumerate()
                    .any(|(id, m)| m.is_some_and(|m| far(id, &m.corners))),
            );
        }
        let line = format!(
            "3200,2000,{module},2,0,{states},{with_false},{n_false},{lab_false},{ff1_false}"
        );
        println!("{line}");
        csv.push_str(&line);
        csv.push('\n');
    }
    write(a, "markers.csv", &csv);
}

/// Diagnostic : relit `--states N` fois l'image de l'état `FF1_PROBE` (compteur, hexadécimal)
/// au réglage `--only M,c,code` avec un front neuf.
fn cmd_probe(a: &Args) {
    let (m, c, k) = a.only.unwrap_or((20, 2, 0));
    let f = Ff1Format {
        module: m,
        cell_px: c,
        code: k,
        ..Ff1Format::default_for(3200, 2000)
    };
    let counter = std::env::var("FF1_PROBE")
        .ok()
        .and_then(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok())
        .unwrap_or(0);
    let geo = Arc::new(Ff1Geometry::new_in(f, LAB_CODES).expect("format"));
    let mut tx = Ff1Renderer::new(Arc::clone(&geo), 0, *b"L3-IDEAL").expect("rendu");
    let pl = payloads(&geo, counter, 0x1DEA);
    let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
    let img = tx.render_state(counter, &refs).expect("rendu").to_vec();
    println!("image {:08x}", vq_wire::crc32c(&img));
    {
        use vq_fast::front::{read_header_bits, Locator, Sensor};
        let sensor = Sensor::new(&img, 3200, 2000).expect("capteur");
        let mut loc = Locator::default();
        loc.detect(&sensor);
        let best = vq_fast::ff1::front::select_markers(loc.candidates());
        let fg = Locator::fit(&best, &geo.layout).expect("homographie");
        let want = tx.header(counter).bits();
        let r = geo.layout.header[0];
        let m = geo.layout.module;
        let px: Vec<String> = (0..64u32)
            .map(|i| {
                let (x, y) = (r.x0 + i * m + m / 2, r.y0 + m / 2);
                format!(
                    "{}{}",
                    img[(y * 3200 + x) as usize] / 255,
                    u8::from(want[i as usize])
                )
            })
            .collect();
        println!("pixels/bits rangée 0 : {}", px.join(" "));
        println!("homographie {:?}", fg.h);
        for (id, d) in best.iter().enumerate() {
            println!("marqueur {id} : {:?}", d.map(|d| (d.corners, d.hamming)));
        }
        for id in 0..4 {
            println!("attendu {id} : {:?}", geo.layout.marker_corners(id));
        }
        for band in 0..2 {
            let got = read_header_bits(&sensor, &fg, &geo.layout, band);
            let diff = got
                .as_ref()
                .map(|g| g.iter().zip(&want).filter(|(a, b)| a != b).count());
            println!(
                "bandeau {band} : lu {}, bits différents {:?}, décodé {:?}",
                got.is_some(),
                diff,
                got.map(|g| vq_fast::ff1::Ff1Header::decode_bits(&g).map(|h| h.counter))
            );
        }
    }
    for r in 0..a.states.unwrap_or(3) {
        let mut fe = Ff1Front::new(FrontOptions::default());
        let out = fe.process(&input(&img, 3200, 2000, 0, Some(0)));
        println!(
            "essai {r} : marqueurs {:#b}, rms {:.4}, amorçage {:?}, session {:?}, erreurs {:?}, vus {:x?}",
            out.markers,
            out.rms_px,
            out.bootstrap.map(|b| b.method),
            out.session_change.map(|h| h.counter),
            out.banner_errors,
            out.seen
        );
    }
}

fn main() {
    let a = args();
    let t = Instant::now();
    match a.cmd.as_str() {
        "probe" => cmd_probe(&a),
        "ideal" => cmd_ideal(&a),
        "render" => cmd_render(&a),
        "degraded" => cmd_degraded(&a),
        "bootstrap" => cmd_bootstrap(&a),
        "markers" => cmd_markers(&a),
        _ => {
            eprintln!(
                "usage : ff1_bench ideal|render|degraded|bootstrap|markers --out DIR [--states N] [--burn N]"
            );
            std::process::exit(2);
        }
    }
    let mut s = String::new();
    let _ = write!(s, "durée : {:.1} s", t.elapsed().as_secs_f64());
    println!("{s}");
}
