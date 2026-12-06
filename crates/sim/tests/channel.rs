//! Tests d'intégration du canal synthétique (exigences de la mission vq-sim).

use vq_sim::{
    CameraClock, CaptureKind, Channel, ChannelParams, ClockParams, FrameSequence, Geometry,
    GilbertElliott, LinearImage, PresentationCache, ScreenView, SequenceEnd, SimError, Simulator,
    StaticScreen, TransferCurve,
};

/// Canal idéal à la taille voulue.
fn ideal(w: u32, h: u32) -> ChannelParams {
    let mut p = ChannelParams::ideal();
    p.sensor.width = w;
    p.sensor.height = h;
    p
}

/// Pseudo-aléa déterministe pour fabriquer des mires (indépendant du simulateur).
fn hash01(i: u64) -> f32 {
    let mut z = i.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

#[test]
fn identity_channel_recovers_image_up_to_quantization() {
    let (w, h) = (97u32, 61u32);
    let img = LinearImage::from_fn(w, h, |x, y| hash01((y * w + x) as u64)).unwrap();
    let ch = Channel::new(ideal(w, h), w, h).unwrap();
    let f = ch
        .capture_once(&StaticScreen(img.clone()), 0.003, 0)
        .unwrap();
    assert_eq!((f.width, f.height, f.stride), (w, h, w));
    for y in 0..h {
        for x in 0..w {
            let v = img.get(x, y).unwrap() as f64 * 255.0;
            let c = f.get(x, y).unwrap() as f64;
            assert!(
                (c - v).abs() <= 0.5 + 1e-3,
                "({x},{y}) code {c} attendu {v}"
            );
        }
    }
}

#[test]
fn blur_preserves_mean() {
    let (w, h) = (160u32, 90u32);
    let img = LinearImage::from_fn(w, h, |x, y| hash01((y * w + x) as u64 * 3)).unwrap();
    let src = StaticScreen(img.clone());
    let sharp = Channel::new(ideal(w, h), w, h).unwrap();
    let mut p = ideal(w, h);
    p.optics.psf_sigma_px = 2.5;
    let blurred = Channel::new(p, w, h).unwrap();
    let mut cache = PresentationCache::default();
    let a = sharp.irradiance(&src, 0.0, &mut cache).unwrap();
    let mut cache = PresentationCache::default();
    let b = blurred.irradiance(&src, 0.0, &mut cache).unwrap();
    assert!((a.mean() - img.mean()).abs() < 1e-6);
    assert!(
        (b.mean() - a.mean()).abs() < 1e-5,
        "{} vs {}",
        b.mean(),
        a.mean()
    );
    // Le flou a bien agi : la variance chute fortement.
    let var = |im: &LinearImage| {
        let m = im.mean();
        im.data.iter().map(|&v| (v as f64 - m).powi(2)).sum::<f64>() / im.data.len() as f64
    };
    assert!(var(&b) < 0.1 * var(&a));
}

#[test]
fn blur_is_applied_in_linear_light() {
    // Damier d'un pixel 0/1 : flouté en lumière linéaire, il donne un gris de luminance 0.5,
    // codé par la caméra sRGB à 255*encode(0.5) ~ 187.5 ; un flou appliqué aux codes donnerait
    // la moyenne des codes 127.5.
    let (w, h) = (128u32, 128u32);
    let img = LinearImage::from_fn(w, h, |x, y| ((x + y) % 2) as f32).unwrap();
    let mut p = ideal(w, h);
    p.optics.psf_sigma_px = 2.0;
    p.sensor.tone = TransferCurve::Srgb;
    let ch = Channel::new(p, w, h).unwrap();
    let f = ch.capture_once(&StaticScreen(img), 0.0, 0).unwrap();
    let expected = 255.0 * TransferCurve::Srgb.encode(0.5);
    let mean = f.region_mean(16, 16, 112, 112);
    assert!(
        (mean - expected).abs() < 1.0,
        "moyenne {mean}, attendu {expected}"
    );
    assert!((mean - 127.5).abs() > 50.0);
    for y in 16..112 {
        for x in 16..112 {
            assert!((f.get(x, y).unwrap() as f64 - expected).abs() <= 1.0);
        }
    }
}

#[test]
fn rolling_shutter_black_to_white_transition() {
    let (w, h) = (8u32, 100u32);
    let black = LinearImage::filled(w, h, 0.0).unwrap();
    let white = LinearImage::filled(w, h, 1.0).unwrap();
    let seq = FrameSequence::new(vec![black, white], SequenceEnd::Hold).unwrap();
    let mut p = ideal(w, h);
    let (exposure, readout) = (0.004, 0.030);
    p.sensor.exposure_s = exposure;
    p.sensor.readout_s = readout;
    let ch = Channel::new(p, w, h).unwrap();
    let f = ch.capture_once(&seq, 0.0, 0).unwrap();
    let t_switch = 1.0 / 60.0;
    assert_eq!(f.get(0, 0), Some(0));
    assert_eq!(f.get(0, h - 1), Some(255));
    for y in 0..h {
        let a = y as f64 * readout / h as f64;
        let frac = ((a + exposure - t_switch) / exposure).clamp(0.0, 1.0);
        let expected = 255.0 * frac;
        for x in 0..w {
            let c = f.get(x, y).unwrap() as f64;
            assert!(
                (c - expected).abs() <= 0.5 + 1e-6,
                "ligne {y} : {c} vs {expected}"
            );
        }
    }
    // Ligne 50 : fenêtre [15 ms, 19 ms], blanc à partir de 16,667 ms -> 58,3 % -> code 149.
    assert_eq!(f.get(3, 50), Some(149));
    // Obturateur global : toutes les lignes identiques.
    let mut p = ideal(w, h);
    p.sensor.exposure_s = exposure;
    let g = Channel::new(p, w, h)
        .unwrap()
        .capture_once(&seq, t_switch - 0.001, 0)
        .unwrap();
    assert!(g.data.iter().all(|&c| c == 191)); // 75 % de blanc
}

#[test]
fn pixel_response_time_delays_transition() {
    let (w, h) = (4u32, 100u32);
    let seq = FrameSequence::new(
        vec![
            LinearImage::filled(w, h, 0.0).unwrap(),
            LinearImage::filled(w, h, 1.0).unwrap(),
        ],
        SequenceEnd::Hold,
    )
    .unwrap();
    let mut fast = ideal(w, h);
    fast.sensor.exposure_s = 0.004;
    fast.sensor.readout_s = 0.030;
    let mut slow = fast.clone();
    slow.display.response_time_s = 0.005;
    let a = Channel::new(fast, w, h)
        .unwrap()
        .capture_once(&seq, 0.0, 0)
        .unwrap();
    let b = Channel::new(slow, w, h)
        .unwrap()
        .capture_once(&seq, 0.0, 0)
        .unwrap();
    // Ligne 60 : fenêtre [18 ms, 22 ms], entièrement après la bascule.
    assert_eq!(a.get(0, 60), Some(255));
    let tau: f64 = 0.005;
    let (lo, hi) = (0.018 - 1.0 / 60.0, 0.022 - 1.0 / 60.0);
    let mean = 1.0 - tau * ((-lo / tau).exp() - (-hi / tau).exp()) / 0.004;
    assert!((b.get(0, 60).unwrap() as f64 - 255.0 * mean).abs() <= 0.5 + 1e-6);
    assert!(b.get(0, 60).unwrap() < 255);
}

#[test]
fn same_seed_same_bytes_different_seed_differs() {
    let (sw, sh) = (320u32, 180u32);
    let mut p = ChannelParams::typical_phone();
    p.sensor.width = 320;
    p.sensor.height = 180;
    let frames: Vec<LinearImage> = (0..4)
        .map(|k| {
            LinearImage::from_fn(sw, sh, |x, y| hash01(((k * sh + y) * sw + x) as u64)).unwrap()
        })
        .collect();
    let seq = FrameSequence::new(frames, SequenceEnd::Loop).unwrap();
    let a = Channel::new(p.clone(), sw, sh)
        .unwrap()
        .capture_once(&seq, 0.0123, 5)
        .unwrap();
    let b = Channel::new(p.clone(), sw, sh)
        .unwrap()
        .capture_once(&seq, 0.0123, 5)
        .unwrap();
    assert_eq!(a, b);
    let c = Channel::new(p.clone(), sw, sh)
        .unwrap()
        .capture_once(&seq, 0.0123, 6)
        .unwrap();
    assert_ne!(a.data, c.data);
    let mut q = p.clone();
    q.seed += 1;
    let d = Channel::new(q, sw, sh)
        .unwrap()
        .capture_once(&seq, 0.0123, 5)
        .unwrap();
    assert_ne!(a.data, d.data);

    // Simulation complète (horloge, pertes, doublons, répétitions écran) : mêmes octets,
    // y compris avec un pool rayon d'un seul thread.
    let run = |threads: usize| {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        pool.install(|| {
            let mut sim = Simulator::new(ChannelParams::harsh_small(), seq.clone()).unwrap();
            (0..6)
                .map(|_| sim.next_frame().unwrap())
                .map(|f| (f.frame, f.truth))
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(run(1), run(4));
}

/// Variante réduite de `harsh` pour les tests rapides.
trait Small {
    fn harsh_small() -> ChannelParams;
}
impl Small for ChannelParams {
    fn harsh_small() -> ChannelParams {
        let mut p = ChannelParams::harsh();
        p.sensor.width = 320;
        p.sensor.height = 180;
        p
    }
}

#[test]
fn noise_statistics_match_model() {
    let (w, h) = (512u32, 512u32);
    for level in [0.5f32, 0.2] {
        let img = LinearImage::filled(w, h, level).unwrap();
        let mut p = ideal(w, h);
        p.sensor.full_well_e = 2000.0;
        p.sensor.read_noise = 0.01;
        let ch = Channel::new(p, w, h).unwrap();
        let f = ch.capture_once(&StaticScreen(img), 0.0, 1).unwrap();
        let n = f.data.len() as f64;
        let mean = f.data.iter().map(|&v| v as f64).sum::<f64>() / n;
        let var = f
            .data
            .iter()
            .map(|&v| (v as f64 - mean).powi(2))
            .sum::<f64>()
            / (n - 1.0);
        let l = level as f64;
        let model_var = 255.0f64.powi(2) * (l / 2000.0 + 0.01f64.powi(2)) + 1.0 / 12.0;
        assert!(
            (mean - 255.0 * l).abs() < 0.1,
            "niveau {l} : moyenne {mean}"
        );
        assert!(
            (var / model_var - 1.0).abs() < 0.03,
            "niveau {l} : variance {var} vs modèle {model_var}"
        );
    }
}

#[test]
fn gilbert_elliott_mean_rate_and_bursts() {
    let ge = GilbertElliott {
        p_good_to_bad: 0.05,
        p_bad_to_good: 0.25,
        loss_good: 0.01,
        loss_bad: 0.6,
    };
    let clock = CameraClock::new(
        ClockParams {
            loss: ge,
            ..ClockParams::ideal()
        },
        42,
    )
    .unwrap();
    let n = 300_000usize;
    let lost: Vec<bool> = clock
        .take(n)
        .map(|e| e.kind == CaptureKind::Dropped)
        .collect();
    let rate = lost.iter().filter(|&&l| l).count() as f64 / n as f64;
    let expected = ge.mean_loss_rate();
    assert!((expected - 0.108_333).abs() < 1e-5);
    assert!((rate - expected).abs() < 0.004, "taux {rate} vs {expected}");
    // Rafales : P(perte | perte précédente) nettement supérieure au taux moyen.
    let (mut pairs, mut both) = (0usize, 0usize);
    for w in lost.windows(2) {
        if w[0] {
            pairs += 1;
            both += w[1] as usize;
        }
    }
    let cond = both as f64 / pairs as f64;
    assert!(cond > 2.5 * rate, "P(perte|perte) = {cond}, taux {rate}");
}

#[test]
fn simulator_drops_duplicates_and_independent_clocks() {
    // 4 niveaux uniformes en boucle sur un écran 60 Hz, caméra 29.97 i/s à obturateur global
    // instantané : chaque image doit montrer exactement la présentation visible à son instant.
    let (w, h) = (16u32, 8u32);
    let levels = [0.1f32, 0.4, 0.7, 0.95];
    let frames: Vec<LinearImage> = levels
        .iter()
        .map(|&l| LinearImage::filled(w, h, l).unwrap())
        .collect();
    let seq = FrameSequence::new(frames, SequenceEnd::Loop).unwrap();
    let mut p = ideal(w, h);
    p.seed = 77;
    p.display.phase_s = 0.00377;
    p.display.repeat_prob = 0.1;
    p.clock = ClockParams {
        fps: 29.97,
        phase_s: 0.0011,
        jitter_s: 0.0005,
        clock_offset_s: 50.0,
        drift_ppm: 100.0,
        loss: GilbertElliott {
            p_good_to_bad: 0.1,
            p_bad_to_good: 0.3,
            loss_good: 0.0,
            loss_bad: 0.5,
        },
        duplicate_prob: 0.1,
    };
    let mut sim = Simulator::new(p, seq).unwrap();
    let (mut dups, mut drops, mut prev_ts) = (0, 0, 0u64);
    let mut originals = std::collections::HashMap::new();
    for i in 0..400u64 {
        let f = sim.next_frame().unwrap();
        assert_eq!(f.frame.seq, i);
        assert!(f.frame.timestamp_ns > prev_ts);
        prev_ts = f.frame.timestamp_ns;
        drops += f.truth.dropped_before;
        match f.truth.duplicate_of {
            Some(orig) => {
                dups += 1;
                assert_eq!(&originals[&orig], &f.frame.data);
            }
            None => {
                let d = sim.channel().display();
                let c = d.content_of_slot(d.slot_at(f.truth.t_start_s));
                assert_eq!(f.truth.presentations, vec![c]);
                let expected = (255.0 * levels[c.rem_euclid(4) as usize]).round() as u8;
                assert!(f.frame.data.iter().all(|&v| v == expected));
                originals.insert(f.frame.seq, f.frame.data.clone());
            }
        }
    }
    assert!(dups > 10 && drops > 10, "doublons {dups}, pertes {drops}");
}

#[test]
fn area_integration_prevents_aliasing_under_minification() {
    // Propriété du modèle IDÉAL (par défaut : pixels pleins, préfiltre boîte), pas du monde
    // réel : le moiré physique (sous-pixels, Bayer, photosites) est simulé et vérifié dans
    // tests/impairments.rs.
    // Damier d'un pixel vu à environ 0,3 pixel capteur par pixel écran, tourné et incliné :
    // l'échantillonnage ponctuel produirait un moiré 0/255 ; l'intégration surfacique donne un
    // gris proche de 0.5 (écart borné par la géométrie de la boîte, voir commentaire).
    let (sw, sh) = (1200u32, 900u32);
    let img = LinearImage::from_fn(sw, sh, |x, y| ((x + y) % 2) as f32).unwrap();
    let mut p = ideal(400, 300);
    p.geometry = Geometry::ScreenView(ScreenView {
        occupancy: 0.9,
        rotation_deg: 7.0,
        yaw_deg: 10.0,
        pitch_deg: -5.0,
        ..ScreenView::default()
    });
    let ch = Channel::new(p, sw, sh).unwrap();
    let f = ch.capture_once(&StaticScreen(img), 0.0, 0).unwrap();
    let mut worst = 0.0f64;
    for y in 120..180 {
        for x in 170..230 {
            worst = worst.max((f.get(x, y).unwrap() as f64 - 127.5).abs());
        }
    }
    assert!(worst < 15.0, "écart max {worst}");
}

#[test]
fn screen_view_places_screen_and_keeps_outside_dark() {
    let (sw, sh) = (320u32, 180u32);
    let white = LinearImage::filled(sw, sh, 1.0).unwrap();
    let mut p = ideal(640, 360);
    p.geometry = Geometry::ScreenView(ScreenView {
        occupancy: 0.5,
        ..ScreenView::default()
    });
    let ch = Channel::new(p, sw, sh).unwrap();
    let f = ch.capture_once(&StaticScreen(white), 0.0, 0).unwrap();
    // Écran occupant [160, 480) x [90, 270) à l'échelle 1.
    assert_eq!(f.get(320, 180), Some(255));
    assert_eq!(f.get(160, 90), Some(255));
    assert_eq!(f.get(159, 180), Some(0));
    assert_eq!(f.get(320, 270), Some(0));
    assert_eq!(f.get(10, 10), Some(0));
}

#[test]
fn ambient_vignetting_and_saturation() {
    let (w, h) = (200u32, 100u32);
    let img = LinearImage::filled(w, h, 0.5).unwrap();
    let mut p = ideal(w, h);
    p.optics.vignetting = 0.4;
    p.optics.ambient.constant = 0.1;
    let ch = Channel::new(p.clone(), w, h).unwrap();
    let f = ch.capture_once(&StaticScreen(img.clone()), 0.0, 0).unwrap();
    let center = f.get(100, 50).unwrap() as f64;
    let corner = f.get(0, 0).unwrap() as f64;
    assert!((center - 255.0 * 0.6).abs() <= 1.0);
    assert!(corner < center - 50.0);
    p.sensor.exposure_gain = 4.0;
    let s = Channel::new(p, w, h)
        .unwrap()
        .capture_once(&StaticScreen(img), 0.0, 0)
        .unwrap();
    assert_eq!(s.get(100, 50), Some(255));
}

#[test]
fn presets_serialize_roundtrip_and_validation() {
    for p in [
        ChannelParams::ideal(),
        ChannelParams::typical_phone(),
        ChannelParams::harsh(),
    ] {
        let json = p.to_json().unwrap();
        let back = ChannelParams::from_json(&json).unwrap();
        assert_eq!(p, back);
    }
    let json = ChannelParams::typical_phone().to_json().unwrap();
    let bad = json.replacen("\"psf_sigma_px\": 1.0", "\"psf_sigma_px\": -1.0", 1);
    assert_ne!(bad, json);
    assert!(matches!(
        ChannelParams::from_json(&bad),
        Err(SimError::InvalidParam(_))
    ));
    let unknown = json.replacen("\"seed\": 1", "\"seed\": 1, \"bogus\": 3", 1);
    assert!(matches!(
        ChannelParams::from_json(&unknown),
        Err(SimError::Json(_))
    ));
    assert!(ChannelParams::from_json("{").is_err());
    assert!(ChannelParams::from_json("").is_err());
}

#[test]
fn bad_inputs_are_errors_not_panics() {
    let ch = Channel::new(ideal(8, 8), 8, 8).unwrap();
    let wrong = StaticScreen(LinearImage::filled(9, 8, 0.5).unwrap());
    assert!(matches!(
        ch.capture_once(&wrong, 0.0, 0),
        Err(SimError::ImageSize(_))
    ));
    let broken = StaticScreen(LinearImage {
        width: 8,
        height: 8,
        data: vec![0.0; 3],
    });
    assert!(ch.capture_once(&broken, 0.0, 0).is_err());
    assert!(ch
        .capture_once(
            &StaticScreen(LinearImage::filled(8, 8, f32::NAN).unwrap()),
            0.0,
            0
        )
        .is_ok());
    assert!(ch
        .capture_once(
            &StaticScreen(LinearImage::filled(8, 8, 0.1).unwrap()),
            f64::NAN,
            0
        )
        .is_err());
    let mut p = ideal(8, 8);
    p.sensor.width = 0;
    assert!(Channel::new(p, 8, 8).is_err());
    let mut p = ideal(8, 8);
    p.geometry = Geometry::Matrix { m: [[0.0; 3]; 3] };
    assert!(Channel::new(p, 8, 8).is_err());
    let mut p = ideal(8, 8);
    p.sensor.exposure_s = 1.0;
    p.sensor.readout_s = 1.0;
    let ch = Channel::new(p, 8, 8).unwrap();
    assert!(ch
        .capture_once(
            &StaticScreen(LinearImage::filled(8, 8, 0.1).unwrap()),
            0.0,
            0
        )
        .is_err());
}

#[test]
fn full_hd_presets_produce_plausible_frames() {
    let (sw, sh) = (1920u32, 1080u32);
    // Mire : blocs de 8x8 aléatoires 0.3/0.7 (ordre de grandeur d'une macro-cellule P0).
    let img = LinearImage::from_fn(sw, sh, |x, y| {
        if hash01(((y / 8) * 1000 + x / 8) as u64) < 0.5 {
            0.3
        } else {
            0.7
        }
    })
    .unwrap();
    for p in [ChannelParams::typical_phone(), ChannelParams::harsh()] {
        let ch = Channel::new(p, sw, sh).unwrap();
        let f = ch.capture_once(&StaticScreen(img.clone()), 0.5, 0).unwrap();
        assert_eq!(f.data.len(), 1920 * 1080);
        let center = f.region_mean(860, 440, 1060, 640);
        assert!(center > 60.0 && center < 240.0, "centre {center}");
    }
}
