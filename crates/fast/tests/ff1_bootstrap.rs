//! Lot L3, critère (b) (TEST, caméra synthétique) : amorçage d'un récepteur qui ne connaît ni
//! `L × H`, ni `M`, ni le code, sur 3200 × 2000, 2560 × 1600, 2560 × 1440 et 1920 × 1080 (et
//! 3200 × 2000 à M = 12) : le premier bandeau est lu par le repère des modules (ancrage à `10M`),
//! la session adoptée, la géométrie recalculée ; durée publiée par
//! `cargo test --release -p vq-fast --test ff1_bootstrap -- --nocapture`.

#[path = "common/ff1sim.rs"]
mod ff1sim;

use std::sync::Arc;

use std::time::Instant;

use ff1sim::{capture, input, payloads, Camera};
use vq_fast::ff1::front::{
    bootstrap_enumerate, bootstrap_from, estimate_ratios, select_markers, Ff1Front,
};
use vq_fast::ff1::{BootstrapMethod, Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1Renderer};
use vq_fast::front::{FrontOptions, Locator, Sensor};

fn shot(format: Ff1Format, scale: f64, counter: u32) -> (Vec<u8>, Camera) {
    shot_with(format, scale, counter, false)
}

/// Image capteur de l'état `counter` ; `hide_top` : bandeau haut repeint au fond (masqué).
fn shot_with(format: Ff1Format, scale: f64, counter: u32, hide_top: bool) -> (Vec<u8>, Camera) {
    let geo = Arc::new(Ff1Geometry::new(format).unwrap());
    let mut tx = Ff1Renderer::new(Arc::clone(&geo), 0, *b"BOOTSTRP").unwrap();
    let pl = payloads(&geo, counter, 1);
    let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
    let mut img = tx.render_state(counter, &refs).unwrap().to_vec();
    if hide_top {
        let (r, w) = (geo.layout.header[0], geo.layout.width);
        for y in r.y0..r.y1 {
            img[(y * w + r.x0) as usize..(y * w + r.x1) as usize].fill(188);
        }
    }
    let cam = Camera {
        supersample: 1,
        ..Camera::ideal(u32::from(format.width), u32::from(format.height), scale)
    };
    (capture(&cam, &geo.layout, &img, None), cam)
}

#[test]
fn bootstrap_without_knowing_the_screen() {
    let cases = [
        Ff1Format::default_for(3200, 2000),
        Ff1Format::default_for(2560, 1600),
        Ff1Format::default_for(2560, 1440),
        Ff1Format::default_for(1920, 1080),
        Ff1Format {
            module: 12,
            code: 1,
            ..Ff1Format::default_for(3200, 2000)
        },
    ];
    for f in cases {
        let (img, cam) = shot(f, 0.5, 77);
        // Estimation de L/M, H/M par les seuls marqueurs.
        let sensor = Sensor::new(&img, cam.sw, cam.sh).unwrap();
        let mut loc = Locator::default();
        loc.detect(&sensor);
        let best = select_markers(loc.candidates());
        let (a, b) = estimate_ratios(&best).expect("estimation");
        let (ta, tb) = (
            f64::from(f.width) / f64::from(f.module),
            f64::from(f.height) / f64::from(f.module),
        );
        let mut fe = Ff1Front::new(FrontOptions::default());
        let out = fe.process(&input(&img, cam.sw, cam.sh, 0, Some(0)));
        let info = out.bootstrap.expect("amorçage");
        let h = out.session_change.expect("session adoptée");
        assert_eq!(h.format, f, "format lu");
        assert_eq!(h.counter, 77);
        assert!(out.locked);
        assert_eq!(fe.geometry().unwrap().format, f);
        println!(
            "amorçage {}x{} M={} : A {:.3} (vrai {ta:.3}), B {:.3} (vrai {tb:.3}), {:?}, {:.2} ms",
            f.width, f.height, f.module, a, b, info.method, info.ms
        );
        assert!((a - ta).abs() < 0.05 * ta && (b - tb).abs() < 0.05 * tb);
        assert!(matches!(
            info.method,
            BootstrapMethod::Anchored | BootstrapMethod::Scanned { .. }
        ));
    }
}

/// Régression (boucle idéale du lot L3, M = 12, compteur 0xFFFFFF98) : le bandeau, dont les
/// cellules ont la taille d'un module de marqueur, contient une fausse « marqueur 3 » de
/// distance de Hamming 0, plus grande que le vrai ; la sélection du labo (plus grand à Hamming
/// égal) la retenait, l'homographie était fausse (résidu nul sur 13 coins) et l'image perdue.
#[test]
fn false_marker_in_the_banner_is_not_selected() {
    let f = Ff1Format {
        module: 12,
        ..Ff1Format::default_for(3200, 2000)
    };
    let geo = Arc::new(Ff1Geometry::new(f).unwrap());
    let mut tx = Ff1Renderer::new(Arc::clone(&geo), 0, *b"L3-IDEAL").unwrap();
    let pl = payloads(&geo, 0xFFFF_FF98, 1);
    let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
    let img = tx.render_state(0xFFFF_FF98, &refs).unwrap().to_vec();
    let sensor = Sensor::new(&img, 3200, 2000).unwrap();
    let mut loc = Locator::default();
    let lab_pick = loc.detect(&sensor);
    let false_lab = lab_pick[3].is_some_and(|m| m.corners[0].1 < 100.0);
    let best = select_markers(loc.candidates());
    for (id, m) in best.iter().enumerate() {
        let m = m.expect("marqueur");
        let want = geo.layout.marker_corners(id);
        for k in 0..4 {
            assert!((m.corners[k].0 - want[k].0).abs() < 0.5, "{id} {k}");
            assert!((m.corners[k].1 - want[k].1).abs() < 0.5, "{id} {k}");
        }
    }
    let mut fe = Ff1Front::new(FrontOptions::default());
    let out = fe.process(&input(&img, 3200, 2000, 0, Some(0)));
    assert_eq!(out.session_change.map(|h| h.counter), Some(0xFFFF_FF98));
    assert_eq!(out.seen, vec![0xFFFF_FF98]);
    // Le cas est bien exercé : la règle du labo retient la fausse détection.
    assert!(
        false_lab,
        "fausse détection non retenue par la règle du labo"
    );
}

/// Marqueurs et estimation `(A, B)` d'une image capteur.
fn markers(img: &[u8], cam: &Camera) -> ([Option<vq_phy::detect::MarkerDetection>; 4], (f64, f64)) {
    let sensor = Sensor::new(img, cam.sw, cam.sh).unwrap();
    let mut loc = Locator::default();
    loc.detect(&sensor);
    let best = select_markers(loc.candidates());
    let est = estimate_ratios(&best).expect("estimation");
    (best, est)
}

/// Secours de l'amorçage (relecture adverse : jamais exercés) : une estimation de `A` biaisée
/// de 2 % (perspective) est rattrapée par le balayage, même bandeau haut masqué (le balayage lit
/// les deux bandeaux) ; sans biais, la lecture directe suffit.
#[test]
fn scan_recovers_a_biased_ratio_estimate() {
    for f in [
        Ff1Format::default_for(3200, 2000),
        Ff1Format::default_for(1920, 1080),
        Ff1Format {
            module: 12,
            ..Ff1Format::default_for(3200, 2000)
        },
    ] {
        for (hide_top, bias) in [(false, 1.0), (false, 1.02), (true, 0.98), (true, 1.03)] {
            let (img, cam) = shot_with(f, 0.5, 9, hide_top);
            let (best, (a, b)) = markers(&img, &cam);
            let sensor = Sensor::new(&img, cam.sw, cam.sh).unwrap();
            let (h, info) = bootstrap_from(
                &sensor,
                &best,
                (a * bias, b),
                Instant::now(),
                Ff1CodeSet::Decided,
            )
            .unwrap_or_else(|e| panic!("{f:?} {hide_top} {bias} : {e}"));
            assert_eq!((h.format, h.counter), (f, 9));
            if bias == 1.0 {
                assert_eq!(info.method, BootstrapMethod::Anchored);
            } else {
                assert!(
                    matches!(info.method, BootstrapMethod::Scanned { .. }),
                    "{f:?} {hide_top} {bias} : {:?}",
                    info.method
                );
            }
        }
    }
}

/// Énumération de secours (relecture adverse : jamais exercée) : à sa géométrie exacte, un
/// écran de la liste est lu même avec une estimation biaisée de 3 % sur `A` et `B` ; un écran
/// hors de la liste (2000 × 1250) ne l'est pas, ni une estimation hors de la tolérance de 5 %.
#[test]
fn enumeration_reads_listed_screens_only() {
    for (f, listed) in [
        (Ff1Format::default_for(3200, 2000), true),
        (Ff1Format::default_for(2560, 1440), true),
        (
            Ff1Format {
                module: 12,
                ..Ff1Format::default_for(3200, 2000)
            },
            true,
        ),
        (Ff1Format::default_for(2000, 1250), false),
    ] {
        let (img, cam) = shot_with(f, 0.5, 11, true);
        let (best, (a, b)) = markers(&img, &cam);
        let sensor = Sensor::new(&img, cam.sw, cam.sh).unwrap();
        for bias in [1.0, 1.03, 0.97] {
            let (got, _) =
                bootstrap_enumerate(&sensor, &best, (a * bias, b * bias), Ff1CodeSet::Decided);
            match got {
                Some((h, tried)) => {
                    assert!(listed, "{f:?}");
                    assert_eq!((h.format, h.counter), (f, 11));
                    assert!(tried >= 1);
                }
                None => assert!(!listed, "{f:?} {bias}"),
            }
        }
        let (got, _) = bootstrap_enumerate(&sensor, &best, (a * 1.08, b), Ff1CodeSet::Decided);
        assert!(got.is_none(), "hors tolérance");
    }
}
