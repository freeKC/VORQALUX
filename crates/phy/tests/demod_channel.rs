//! Démodulateur P0 sur le canal simulé `vq-sim` : téléphone typique, dégradations, rolling
//! shutter, strides/rotation/miroir/recadrage, absence d'écran, occultation, suivi.
//!
//! Tous les tirages sont à seed fixe. Les taux imprimés sont ceux du canal simulé, pas d'un
//! matériel réel : `cargo test -p vq-phy --release --test demod_channel -- --nocapture`.

mod common;

use common::{capture, capture_source, meta_of, packet_state, screen_image, tally, Emitted};
use vq_phy::demod::{CaptureReport, CaptureStatus, DemodConfig, Demodulator};
use vq_phy::frame::{CropRect, FrameMeta, SourceKind};
use vq_phy::profile::Lane;
use vq_sim::{ChannelParams, FrameSequence, Geometry, LumaFrame, ScreenView, SequenceEnd};

/// Canal « téléphone typique » : préréglage `typical_phone` (flou σ = 1 px, bruit de grenaille
/// et de lecture, gamma caméra sRGB, écran 60 Hz gamma 2,2, vignettage, reflet), écran à
/// ~70 % de la largeur d'une image 1920 × 1080, perspective 10°.
fn typical(seed: u64) -> ChannelParams {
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

fn decode(frame: &LumaFrame) -> CaptureReport {
    Demodulator::new(DemodConfig::default()).decode_capture(&frame.data, &meta_of(frame))
}

fn run_once(params: &ChannelParams, packet_seed: u64) -> (CaptureReport, Vec<Emitted>) {
    let (state, emitted) = packet_state(packet_seed, &[]);
    let screen = screen_image(&state, 1920, 1080);
    let frame = capture(params, &screen, packet_seed);
    (decode(&frame), emitted)
}

#[test]
fn typical_phone_channel_all_lanes() {
    let mut per_lane = [0usize; 4];
    let n = 2;
    for s in 0..n {
        let (r, emitted) = run_once(&typical(10 + s), 100 + s);
        assert_eq!(r.status, CaptureStatus::Locked);
        let t = tally(&r, &[&emitted]);
        assert_eq!(t.false_packets, 0);
        assert_eq!(t.per_lane[0], 18, "B doit rester à 100 % : {:?}", r.lanes);
        for l in 1..4 {
            assert!(t.per_lane[l] >= 15, "voie {l} : {:?}", t.per_lane);
        }
        for l in 0..4 {
            per_lane[l] += t.per_lane[l];
        }
        let lock = r.lock.unwrap();
        assert!(lock.macro_cell_px > 5.0 && lock.macro_cell_px < 8.0);
        assert!(lock.residual_rms_px < 1.0, "{}", lock.residual_rms_px);
    }
    println!(
        "téléphone typique, {n} captures : B {}/{} H {}/{} V {}/{} D {}/{}",
        per_lane[0],
        18 * n,
        per_lane[1],
        18 * n,
        per_lane[2],
        18 * n,
        per_lane[3],
        18 * n
    );
}

#[test]
fn b_survives_when_details_vanish() {
    // Flou σ = 2 px : les détails disparaissent, B doit rester décodé, sans faux paquet.
    let mut p = typical(20);
    p.optics.psf_sigma_px = 2.0;
    let (r, emitted) = run_once(&p, 200);
    let t = tally(&r, &[&emitted]);
    assert_eq!(t.false_packets, 0);
    assert!(t.per_lane[0] >= 17, "{:?}", t.per_lane);
    assert!(
        t.per_lane[1] + t.per_lane[2] + t.per_lane[3] <= 6,
        "{:?}",
        t.per_lane
    );
    // Écran à 30 % de l'image (macro-cellule ≈ 2,4 px) : verrou et B seulement.
    let mut p = typical(21);
    if let Geometry::ScreenView(v) = &mut p.geometry {
        v.occupancy = 0.3;
    }
    let (r, emitted) = run_once(&p, 201);
    let t = tally(&r, &[&emitted]);
    assert_eq!(t.false_packets, 0);
    assert_eq!(r.status, CaptureStatus::Locked);
    assert!(t.per_lane[0] >= 15, "{:?}", t.per_lane);
}

/// Tableau complet : flou 0..3 px, bruit croissant, occupation 80/50/30 %, résolutions
/// 1280×720 / 1920×1080 / 3840×2160 (54 captures ; ~4 s mesurées sur la machine de
/// développement, y compris en profil de test). Pour imprimer le tableau :
/// `cargo test -p vq-phy --release --test demod_channel -- --nocapture degradation`
#[test]
fn degradation_table() {
    let n = 3u64;
    let mut total_false = 0;
    let mut row = |name: String, params: &dyn Fn(u64) -> ChannelParams, b_min: f64| {
        let mut ok = [0usize; 4];
        let mut locked = 0;
        for s in 0..n {
            let (r, emitted) = run_once(&params(s), 7000 + s);
            let t = tally(&r, &[&emitted]);
            total_false += t.false_packets;
            locked += usize::from(r.lock.is_some());
            for l in 0..4 {
                ok[l] += t.per_lane[l];
            }
        }
        let pct = |v: usize| 100.0 * v as f64 / (18 * n) as f64;
        println!(
            "{name:<30} verrou {locked}/{n}  B {:5.1}%  H {:5.1}%  V {:5.1}%  D {:5.1}%",
            pct(ok[0]),
            pct(ok[1]),
            pct(ok[2]),
            pct(ok[3])
        );
        assert!(pct(ok[0]) >= b_min, "{name} : B {}", pct(ok[0]));
    };
    for sigma in [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0] {
        let b_min = if sigma >= 3.0 { 0.0 } else { 95.0 };
        row(
            format!("flou σ={sigma:.1} px"),
            &|s| {
                let mut p = typical(7100 + s);
                p.optics.psf_sigma_px = sigma;
                p
            },
            b_min,
        );
    }
    for (fw, rn) in [
        (20000.0, 0.001),
        (6000.0, 0.002),
        (2000.0, 0.005),
        (800.0, 0.01),
        (300.0, 0.02),
    ] {
        row(
            format!("bruit {fw:.0} e⁻ / lecture {rn}"),
            &|s| {
                let mut p = typical(7200 + s);
                p.sensor.full_well_e = fw;
                p.sensor.read_noise = rn;
                p
            },
            95.0,
        );
    }
    for occ in [0.8, 0.5, 0.3] {
        row(
            format!("écran {:.0} % de l'image", occ * 100.0),
            &|s| {
                let mut p = typical(7300 + s);
                if let Geometry::ScreenView(v) = &mut p.geometry {
                    v.occupancy = occ;
                }
                p
            },
            90.0,
        );
    }
    for (w, h) in [(1280u32, 720u32), (1920, 1080), (3840, 2160)] {
        row(
            format!("capteur {w}×{h}"),
            &|s| {
                let mut p = typical(7400 + s);
                p.sensor.width = w;
                p.sensor.height = h;
                p
            },
            95.0,
        );
    }
    assert_eq!(total_false, 0, "aucun faux paquet ne doit être produit");
}

#[test]
fn rolling_shutter_transition_has_no_false_packet() {
    let mut from = [0usize; 2];
    let mut false_packets = 0;
    let n = 3u64;
    for s in 0..n {
        let (sa, ea) = packet_state(300 + 2 * s, &[]);
        let (sb, eb) = packet_state(301 + 2 * s, &[]);
        let seq = FrameSequence::new(
            vec![screen_image(&sa, 1920, 1080), screen_image(&sb, 1920, 1080)],
            SequenceEnd::Loop,
        )
        .unwrap();
        let mut p = typical(30 + s);
        p.display.phase_s = 0.0;
        p.display.repeat_prob = 0.0;
        // Lecture 20 ms > période 16,7 ms et exposition 1/120 s : la transition A → B balaie
        // l'image, une bande de lignes intègre les deux états.
        let t0 = 0.3 / 60.0 + s as f64 * 0.0013;
        let frame = capture_source(&p, &seq, t0, s);
        let r = decode(&frame);
        let both: [&[Emitted]; 2] = [&ea, &eb];
        false_packets += tally(&r, &both).false_packets;
        from[0] += tally(&r, &[&ea]).total();
        from[1] += tally(&r, &[&eb]).total();
    }
    println!(
        "rolling shutter, {n} captures : {} paquets de l'état A, {} de l'état B, {} faux, sur {} emplacements",
        from[0],
        from[1],
        false_packets,
        72 * n
    );
    assert_eq!(false_packets, 0);
    // Les tuiles hors de la bande de transition restent décodables.
    assert!(from[0] + from[1] >= 72 * n as usize / 3);
}

#[test]
fn row_stride_rotation_crop_and_pixel_stride() {
    let (state, emitted) = packet_state(400, &[]);
    let screen = screen_image(&state, 1920, 1080);
    let frame = capture(&typical(40), &screen, 4);
    let (w, h) = (frame.width as usize, frame.height as usize);
    let base = decode(&frame);
    let base_t = tally(&base, &[&emitted]);
    assert_eq!(base_t.false_packets, 0);
    assert!(base_t.total() >= 68);

    // row_stride > largeur + rotation signalée à 90°.
    let stride = w + 77;
    let mut padded = vec![0xA5u8; stride * h];
    for y in 0..h {
        padded[y * stride..y * stride + w].copy_from_slice(&frame.data[y * w..(y + 1) * w]);
    }
    let mut meta = FrameMeta::packed8(5, w as u32, h as u32, SourceKind::PhoneCamera);
    meta.row_stride = stride as u32;
    meta.rotation_deg = 90;
    let r = Demodulator::new(DemodConfig::default()).decode_capture(&padded, &meta);
    assert_eq!(tally(&r, &[&emitted]), base_t);
    let lock = r.lock.unwrap();
    assert_eq!(lock.display_quadrant_deg, 90);
    // Coin haut-gauche de l'écran : (x, y) dans le plan → (h − y, x) à l'affichage.
    let (q, d) = (lock.quad[0], lock.quad_display[0]);
    assert!((d.0 - (h as f64 - q.1)).abs() < 1e-6 && (d.1 - q.0).abs() < 1e-6);

    // Plan entrelacé (pixel_stride = 2) et recadrage contenant l'écran.
    let mut inter = vec![0u8; 2 * w * h];
    for (i, &v) in frame.data.iter().enumerate() {
        inter[2 * i] = v;
        inter[2 * i + 1] = 255 - v;
    }
    let mut meta = FrameMeta::packed8(6, w as u32, h as u32, SourceKind::PhoneCamera);
    meta.pixel_stride = 2;
    meta.row_stride = 2 * w as u32;
    meta.crop = Some(CropRect {
        x: 100,
        y: 60,
        w: (w - 160) as u32,
        h: (h - 100) as u32,
    });
    let r = Demodulator::new(DemodConfig::default()).decode_capture(&inter, &meta);
    let t = tally(&r, &[&emitted]);
    assert_eq!(t.false_packets, 0);
    assert!(t.total() >= 68, "{t:?}");
    // Le quadrilatère est rendu dans le plan d'origine (origine du recadrage ajoutée).
    let lq = r.lock.unwrap().quad[0];
    assert!((lq.0 - base.lock.unwrap().quad[0].0).abs() < 1.0);

    // Tampon trop court, géométrie absurde : refus propre.
    let r = Demodulator::new(DemodConfig::default())
        .decode_capture(&frame.data[..1000], &meta_of(&frame));
    assert!(matches!(r.status, CaptureStatus::InvalidInput(_)));
    let mut bad = meta_of(&frame);
    bad.rotation_deg = 45;
    let r = Demodulator::new(DemodConfig::default()).decode_capture(&frame.data, &bad);
    assert!(matches!(r.status, CaptureStatus::InvalidInput(_)));
}

#[test]
fn mirrored_image_is_decoded_when_signalled() {
    let (state, emitted) = packet_state(450, &[]);
    let screen = screen_image(&state, 1920, 1080);
    let frame = capture(&typical(45), &screen, 5);
    let (w, h) = (frame.width as usize, frame.height as usize);
    let mut flipped = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            flipped[y * w + x] = frame.data[y * w + (w - 1 - x)];
        }
    }
    let mut meta = meta_of(&frame);
    meta.mirror = true;
    let r = Demodulator::new(DemodConfig::default()).decode_capture(&flipped, &meta);
    let t = tally(&r, &[&emitted]);
    assert_eq!(t.false_packets, 0);
    assert!(t.total() >= 68, "{t:?}");
    // Sans le drapeau, les marqueurs lus à l'envers ne correspondent à aucun ID cohérent.
    meta.mirror = false;
    let r = Demodulator::new(DemodConfig::default()).decode_capture(&flipped, &meta);
    assert_eq!(tally(&r, &[&emitted]).false_packets, 0);
}

#[test]
fn images_without_screen_produce_nothing() {
    let (w, h) = (1280usize, 720usize);
    let mut rng = common::Rng(0x5EED);
    // Bruit blanc, dégradé, image uniforme noire puis blanche.
    let mut images: Vec<Vec<u8>> = vec![
        (0..w * h).map(|_| rng.next() as u8).collect(),
        (0..w * h).map(|i| ((i % w) * 255 / w) as u8).collect(),
        vec![0u8; w * h],
        vec![255u8; w * h],
    ];
    // Scène de rectangles noirs et blancs (faux candidats carrés) avec un damier.
    let mut scene = vec![150u8; w * h];
    for _ in 0..120 {
        let (x0, y0) = (
            (rng.next() % w as u64) as usize,
            (rng.next() % h as u64) as usize,
        );
        let s = 8 + (rng.next() % 60) as usize;
        let v = if rng.next() % 2 == 0 { 10 } else { 245 };
        for y in y0..(y0 + s).min(h) {
            for x in x0..(x0 + s).min(w) {
                scene[y * w + x] = if (x / 6 + y / 6) % 3 == 0 { 255 - v } else { v };
            }
        }
    }
    images.push(scene);
    let mut d = Demodulator::new(DemodConfig::default());
    for (i, img) in images.iter().enumerate() {
        let meta = FrameMeta::packed8(i as u64, w as u32, h as u32, SourceKind::Synthetic);
        let r = d.decode_capture(img, &meta);
        assert!(r.lock.is_none(), "image {i}");
        assert!(r.observations.is_empty(), "image {i}");
    }
}

#[test]
fn occlusion_and_partial_view() {
    let (state, emitted) = packet_state(500, &[]);
    let screen = screen_image(&state, 1920, 1080);
    let frame = capture(&typical(50), &screen, 6);
    let (w, h) = (frame.width as usize, frame.height as usize);
    let base = decode(&frame);
    let lock = base.lock.unwrap();
    let hmg = lock.homography;
    // Masque gris sur le marqueur 2 (bas-droit) et sur la tuile 8.
    let mut img = frame.data.clone();
    let mut paint = |cx0: f64, cy0: f64, cx1: f64, cy1: f64| {
        let pts = [(cx0, cy0), (cx1, cy0), (cx1, cy1), (cx0, cy1)];
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in pts {
            let (x, y) = hmg.apply(p.0, p.1).unwrap();
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        for y in (y0.max(0.0) as usize)..(y1.min(h as f64) as usize) {
            for x in (x0.max(0.0) as usize)..(x1.min(w as f64) as usize) {
                img[y * w + x] = 120;
            }
        }
    };
    // Marqueur 2 : macro-cellules (200..208, 104..112) → sous-cellules ×2.
    paint(400.0, 208.0, 416.0, 224.0);
    // Tuile 8 : origine (72, 40) macro → (144, 80) sous-cellules, côté 64, masquée à moitié.
    paint(144.0 + 10.0, 80.0 + 10.0, 144.0 + 40.0, 80.0 + 60.0);
    let r = Demodulator::new(DemodConfig::default()).decode_capture(&img, &meta_of(&frame));
    assert_eq!(r.status, CaptureStatus::Locked);
    assert_eq!(
        r.lock.unwrap().markers_mask,
        0b1011,
        "3 marqueurs suffisent"
    );
    let t = tally(&r, &[&emitted]);
    assert_eq!(t.false_packets, 0);
    assert!(
        r.observations.iter().all(|o| o.tile != 8),
        "tuile 8 masquée"
    );
    // Toutes les autres tuiles restent décodables.
    let others = r.observations.iter().filter(|o| o.tile != 8).count();
    assert!(others >= 64, "{others}");
    println!("occultation : {} paquets hors tuile masquée sur 68", others);

    // Écran partiellement hors champ : le recadrage retire le tiers droit de l'image, donc
    // les marqueurs 1 et 2. Limite documentée : 3 marqueurs sont nécessaires, aucun verrou.
    let mut meta = meta_of(&frame);
    meta.crop = Some(CropRect {
        x: 0,
        y: 0,
        w: (w * 2 / 3) as u32,
        h: h as u32,
    });
    let r = Demodulator::new(DemodConfig::default()).decode_capture(&frame.data, &meta);
    assert!(r.lock.is_none());
    assert!(r.observations.is_empty());
}

#[test]
fn tracking_reacquisition_and_parallel() {
    let (state, emitted) = packet_state(600, &[]);
    let screen = screen_image(&state, 1920, 1080);
    let mut d = Demodulator::new(DemodConfig::default());
    let mut dp = Demodulator::new(DemodConfig {
        parallel: true,
        ..DemodConfig::default()
    });
    let mut tracked = 0;
    for i in 0..4u64 {
        // Léger mouvement d'image en image (main qui bouge).
        let mut p = typical(60 + i);
        if let Geometry::ScreenView(v) = &mut p.geometry {
            v.offset_x_px += 1.5 * i as f64;
            v.offset_y_px -= 0.8 * i as f64;
            v.rotation_deg += 0.1 * i as f64;
        }
        let frame = capture(&p, &screen, 60 + i);
        let r = d.decode_capture(&frame.data, &meta_of(&frame));
        let t = tally(&r, &[&emitted]);
        assert_eq!(t.false_packets, 0);
        assert!(t.total() >= 68, "image {i} : {t:?}");
        if r.lock.unwrap().tracked {
            tracked += 1;
        }
        // Le parallélisme par tuile ne change pas le résultat.
        let rp = dp.decode_capture(&frame.data, &meta_of(&frame));
        assert_eq!(rp.observations, r.observations);
    }
    assert_eq!(tracked, 3, "les images 1..3 sont suivies");
    // Écran perdu puis retrouvé : réacquisition automatique.
    let blank = vec![40u8; 1920 * 1080];
    let r = d.decode_capture(
        &blank,
        &FrameMeta::packed8(9, 1920, 1080, SourceKind::Synthetic),
    );
    assert!(r.lock.is_none());
    let frame = capture(&typical(70), &screen, 70);
    let r = d.decode_capture(&frame.data, &meta_of(&frame));
    assert!(!r.lock.unwrap().tracked);
    assert!(tally(&r, &[&emitted]).total() >= 68);
}

#[test]
fn inactive_lanes_are_not_reported() {
    let inactive = [
        (0, Lane::H),
        (3, Lane::B),
        (5, Lane::D),
        (5, Lane::V),
        (11, Lane::H),
        (17, Lane::B),
    ];
    let (state, emitted) = packet_state(800, &inactive);
    let screen = screen_image(&state, 1920, 1080);
    let frame = capture(&typical(80), &screen, 8);
    let r = decode(&frame);
    let t = tally(&r, &[&emitted]);
    assert_eq!(t.false_packets, 0);
    for o in &r.observations {
        assert!(!inactive.contains(&(usize::from(o.tile), o.lane)));
    }
    assert!(t.total() >= 62, "{t:?}");
    assert_eq!(r.lanes[0].tiles_active, 16);
}

/// Peint une grille de carrés sombres (code 20) de `side` pixels au pas `pitch`, entourés d'un
/// liseré clair (code 200) de 2 pixels, sur les `rows` premières rangées de la grille
/// (texte, étagère, second moniteur au-dessus de l'écran). Rend le nombre de carrés.
fn paint_dark_squares(img: &mut [u8], w: usize, rows: usize, side: usize, pitch: usize) -> usize {
    let mut n = 0;
    for r in 0..rows {
        let yy = 4 + r * pitch;
        let mut xx = 4;
        while xx + side < w {
            for y in yy.saturating_sub(2)..yy + side + 2 {
                for x in xx.saturating_sub(2)..(xx + side + 2).min(w) {
                    let inside = (yy..yy + side).contains(&y) && (xx..xx + side).contains(&x);
                    img[y * w + x] = if inside { 20 } else { 200 };
                }
            }
            n += 1;
            xx += pitch;
        }
    }
    n
}

#[test]
fn markers_found_below_dense_clutter() {
    // Écran à 50 % de l'image, de face, dans la moitié basse ; au-dessus, plus de 2300 taches
    // sombres isolées qui passent toutes les filtres de taille et de forme. Le plafond de
    // candidats ne doit pas jeter les marqueurs parce qu'ils sont plus bas dans l'image.
    let (state, emitted) = packet_state(4242, &[]);
    let screen = screen_image(&state, 1920, 1080);
    let mut p = typical(77);
    if let Geometry::ScreenView(v) = &mut p.geometry {
        v.occupancy = 0.5;
        v.offset_y_px = 250.0;
        v.rotation_deg = 0.0;
        v.yaw_deg = 0.0;
        v.pitch_deg = 0.0;
    }
    let frame = capture(&p, &screen, 1);
    let mut img = frame.data.clone();
    let n = paint_dark_squares(&mut img, frame.width as usize, 15, 8, 12);
    assert!(n >= 2300, "{n} taches");
    let mut d = Demodulator::new(DemodConfig::default());
    let r = d.decode_capture(&img, &meta_of(&frame));
    let t = tally(&r, &[&emitted]);
    println!(
        "{n} taches au-dessus de l'écran : {:?}, paquets {:?}, détecteur {:?}",
        r.status,
        t.per_lane,
        d.detector_stats()
    );
    assert_eq!(r.status, CaptureStatus::Locked);
    assert_eq!(t.false_packets, 0);
    assert!(t.per_lane[0] >= 15, "{:?}", t.per_lane);
    // Même scène, écran perdu puis retrouvé : la redétection complète réussit aussi.
    let blank = vec![40u8; img.len()];
    let r = d.decode_capture(
        &blank,
        &FrameMeta::packed8(2, frame.width, frame.height, SourceKind::Synthetic),
    );
    assert!(r.lock.is_none());
    let r = d.decode_capture(&img, &meta_of(&frame));
    assert_eq!(r.status, CaptureStatus::Locked);
}

/// Gain par ligne `1 − a·(1 + cos(2π·y/P + φ))/2` appliqué en lumière linéaire à une capture
/// encodée en sRGB (gradation PWM ou éclairage 100/120 Hz sous obturateur roulant).
fn apply_row_banding(frame: &mut LumaFrame, amp: f64, period: f64, phase: f64) {
    let srgb = vq_sim::TransferCurve::Srgb;
    let lut: Vec<f64> = (0..256).map(|c| srgb.decode(c as f64 / 255.0)).collect();
    let (w, stride) = (frame.width as usize, frame.stride as usize);
    for y in 0..frame.height as usize {
        let ph = 2.0 * std::f64::consts::PI * y as f64 / period + phase;
        let gain = 1.0 - amp * 0.5 * (1.0 + ph.cos());
        for v in &mut frame.data[y * stride..y * stride + w] {
            let lin = lut[usize::from(*v)] * gain;
            *v = (srgb.encode(lin) * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

#[test]
fn b_survives_row_banding() {
    // Les détails sont différentiels dans la macro-cellule et survivent à une modulation de
    // gain ligne à ligne ; la voie B, prioritaire, ne doit pas tomber avant eux.
    let mut per_lane = [0usize; 4];
    let mut false_packets = 0;
    for s in 0..3u64 {
        let (state, emitted) = packet_state(500 + s, &[]);
        let screen = screen_image(&state, 1920, 1080);
        let mut frame = capture(&typical(100 + s), &screen, s);
        apply_row_banding(
            &mut frame,
            0.4,
            225.0,
            2.0 * std::f64::consts::PI * 0.37 * s as f64,
        );
        let r = decode(&frame);
        assert_eq!(r.status, CaptureStatus::Locked, "capture {s}");
        let t = tally(&r, &[&emitted]);
        false_packets += t.false_packets;
        println!(
            "bandes a = 0,4, P = 225 lignes, capture {s} : {:?}",
            t.per_lane
        );
        assert!(t.per_lane[0] >= 17, "capture {s} : {:?}", t.per_lane);
        for l in 0..4 {
            per_lane[l] += t.per_lane[l];
        }
    }
    assert_eq!(false_packets, 0);
    assert!(per_lane[0] >= per_lane[3], "{per_lane:?}");
}

#[test]
fn clutter_without_screen_is_cheap() {
    // 1590 carrés sombres isolés de 24 px sur fond clair, aucun écran : chaque image refait
    // une détection complète (et la passe permissive). Le raffinement sous-pixel, coûteux,
    // ne doit être tenté que sur des candidats dont la lecture brute est plausible.
    let (w, h) = (1920usize, 1080usize);
    let (side, gap) = (24usize, 12usize);
    let mut img = vec![200u8; w * h];
    let mut n = 0;
    let mut yy = 4;
    while yy + side < h {
        let mut xx = 4;
        while xx + side < w {
            for y in yy..yy + side {
                img[y * w + xx..y * w + xx + side].fill(30);
            }
            n += 1;
            xx += side + gap;
        }
        yy += side + gap;
    }
    assert_eq!(n, 1590);
    let meta = FrameMeta::packed8(1, w as u32, h as u32, SourceKind::Synthetic);
    let flat = vec![200u8; w * h];
    let mut d = Demodulator::new(DemodConfig::default());
    // Meilleur de 3 essais (temps peu sensibles à la charge de la machine de test).
    let mut best = |img: &[u8]| {
        (0..3)
            .map(|_| {
                let r = d.decode_capture(img, &meta);
                assert!(r.lock.is_none() && r.observations.is_empty());
                r.timings.detect
            })
            .min()
            .unwrap()
    };
    let t_flat = best(&flat);
    let t_clutter = best(&img);
    let stats = d.detector_stats();
    println!(
        "{n} carrés : détection {t_clutter:?} (image uniforme {t_flat:?}), détecteur {stats:?}"
    );
    // Les carrés pleins sont lus d'un bloc (bordure et anneau corrects, intérieur sans motif) :
    // aucun ne doit coûter un raffinement.
    assert!(stats.components >= 1500, "{stats:?}");
    assert!(stats.refined <= stats.components / 20, "{stats:?}");
}

#[test]
fn marker_corners_match_simulator_truth() {
    // Vérité : coins du canvas → écran (échelle 4, décalage 128, 92) → capteur par
    // l'homographie du simulateur.
    let (state, _) = packet_state(900, &[]);
    let screen = screen_image(&state, 1920, 1080);
    let params = typical(90);
    let frame = capture(&params, &screen, 9);
    let ch = vq_sim::Channel::new(params, 1920, 1080).unwrap();
    let layout = vq_phy::Modulator::layout(1920, 1080).unwrap();
    let r = decode(&frame);
    assert_eq!(r.markers.len(), 4);
    let mut sum = 0.0;
    let mut max = 0.0f64;
    for m in &r.markers {
        let c = vq_phy::profile::marker_corners(m.id).unwrap();
        for k in 0..4 {
            let (sx, sy) = layout.canvas_to_screen(c[k].0, c[k].1);
            let t = ch.homography().apply(sx, sy).unwrap();
            let e = (t.0 - m.corners[k].0).hypot(t.1 - m.corners[k].1);
            sum += e;
            max = max.max(e);
        }
    }
    let mean = sum / 16.0;
    println!("coins, canal typique : erreur moyenne {mean:.3} px, max {max:.3} px");
    assert!(mean < 0.3 && max < 0.6, "{mean} {max}");
}
