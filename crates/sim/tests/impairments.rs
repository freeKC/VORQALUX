//! Mécanismes non idéaux du canal exigés par DOSSIER §3 et §12 : moiré (structure de sous-pixels,
//! échantillonnage par photosites et mosaïque de Bayer), PWM du rétroéclairage, bougé pendant
//! l'exposition et la lecture, accentuation et débruitage de l'ISP.
//!
//! Ces tests reproduisent le défaut « le canal synthétique exclut le moiré par construction » :
//! avant correction, le canal ne pouvait pas exprimer ces mécanismes.

use vq_sim::{
    Cfa, Channel, ChannelParams, Geometry, IspParams, LinearImage, LumaFrame, MotionParams,
    PhotositeSampling, PwmParams, ScreenView, StaticScreen, SubpixelLayout, SubpixelOrder,
    TransferCurve,
};

fn ideal(w: u32, h: u32) -> ChannelParams {
    let mut p = ChannelParams::ideal();
    p.sensor.width = w;
    p.sensor.height = h;
    p
}

/// Écran vu de face à `occupancy` de la largeur capteur (sans rotation ni perspective).
fn front_view(p: &mut ChannelParams, occupancy: f64) {
    p.geometry = Geometry::ScreenView(ScreenView {
        occupancy,
        ..ScreenView::default()
    });
}

fn stripes() -> SubpixelLayout {
    SubpixelLayout {
        order: SubpixelOrder::Rgb,
        fill_x: 0.85,
        fill_y: 0.82,
    }
}

/// Moyenne et écart-type des codes d'une région.
fn stats(f: &LumaFrame, x0: u32, y0: u32, x1: u32, y1: u32) -> (f64, f64) {
    let mut v = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            v.push(f.get(x, y).unwrap() as f64);
        }
    }
    let m = v.iter().sum::<f64>() / v.len() as f64;
    let var = v.iter().map(|a| (a - m).powi(2)).sum::<f64>() / v.len() as f64;
    (m, var.sqrt())
}

/// Moyenne de chaque colonne d'une bande de lignes.
fn column_profile(f: &LumaFrame, x0: u32, x1: u32, y0: u32, y1: u32) -> Vec<f64> {
    (x0..x1)
        .map(|x| (y0..y1).map(|y| f.get(x, y).unwrap() as f64).sum::<f64>() / (y1 - y0) as f64)
        .collect()
}

/// Période dominante (en échantillons) d'un profil, par transformée de Fourier discrète directe
/// sur les périodes de 2 à `max_period`.
fn dominant_period(profile: &[f64], max_period: f64) -> (f64, f64) {
    let n = profile.len();
    let m = profile.iter().sum::<f64>() / n as f64;
    let mut best = (0.0, 0.0);
    let kmin = (n as f64 / max_period).ceil() as usize;
    for k in kmin.max(1)..n / 2 {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in profile.iter().enumerate() {
            let a = 2.0 * std::f64::consts::PI * (k * i) as f64 / n as f64;
            re += (v - m) * a.cos();
            im += (v - m) * a.sin();
        }
        let amp = 2.0 * (re * re + im * im).sqrt() / n as f64;
        if amp > best.1 {
            best = (n as f64 / k as f64, amp);
        }
    }
    best
}

/// Écran 1600 × 1000 vu à 0,54 pixel capteur par pixel écran : occupation 1,0 d'un capteur
/// 960 × 540 (l'occupation se rapporte à la dimension limitante, ici la hauteur : échelle
/// `min(960/1600, 540/1000) = 0,54`), même rapport qu'une dalle 3200 × 2000 dans une image
/// 1920 × 1080.
const SW: u32 = 1600;
const SH: u32 = 1000;

fn moire_params(sampling: Option<PhotositeSampling>, sigma: f64) -> ChannelParams {
    let mut p = ideal(960, 540);
    front_view(&mut p, 1.0);
    p.display.subpixels = Some(stripes());
    p.sensor.photosites = sampling;
    p.optics.psf_sigma_px = sigma;
    p
}

#[test]
fn uniform_gray_has_no_moire_with_ideal_area_sampling() {
    // Référence : le mode historique (pixels émissifs pleins, intégration surfacique) donne un
    // gris uniforme parfaitement plat.
    let img = LinearImage::filled(SW, SH, 0.5).unwrap();
    let mut p = ideal(960, 540);
    front_view(&mut p, 1.0);
    let f = Channel::new(p, SW, SH)
        .unwrap()
        .capture_once(&StaticScreen(img), 0.0, 0)
        .unwrap();
    let (m, s) = stats(&f, 200, 150, 760, 390);
    assert!(
        (m - 127.5).abs() < 1.0 && s < 0.6,
        "moyenne {m}, écart-type {s}"
    );
}

#[test]
fn subpixel_structure_with_bayer_produces_moire_at_the_beat_period() {
    // Bandes RGB (remplissage 0,85 × 0,82, soit 70 % de surface émissive) observées par une
    // mosaïque de Bayer RGGB réduite 2 × 2 sans flou optique : le plan rouge est échantillonné
    // tous les 1/0,54 = 1,85 pixel écran alors que les bandes rouges ont une période de 1 pixel
    // écran ; le repliement produit un battement de fréquence |1 - 2 * 0,54| = 0,08 cycle par
    // pixel écran, soit une période de 12,5 pixels écran = 6,75 pixels capteur.
    let img = LinearImage::filled(SW, SH, 0.5).unwrap();
    let bayer = PhotositeSampling {
        cfa: Cfa::BayerRggb,
        aperture: 1.0,
    };
    let ch = Channel::new(moire_params(Some(bayer), 0.0), SW, SH).unwrap();
    let f = ch.capture_once(&StaticScreen(img.clone()), 0.0, 0).unwrap();
    let (m, s) = stats(&f, 200, 150, 760, 390);
    // La surface émissive réduite est compensée (luminance moyenne du panneau conservée).
    assert!((m - 127.5).abs() < 3.0, "moyenne {m}");
    assert!(s > 2.0, "moiré absent : écart-type {s}");
    let scale = 540.0 / SH as f64;
    let beat = 1.0 / (1.0 - 2.0 * scale).abs() * scale;
    let prof = column_profile(&f, 200, 760, 200, 340);
    let (period, amp) = dominant_period(&prof, 40.0);
    println!("Bayer σ=0 : écart-type {s:.2}, période {period:.2} px (théorie {beat:.2}), amplitude {amp:.2}");
    assert!(
        (period - beat).abs() < 0.35,
        "période {period}, attendu {beat}"
    );
    assert!(amp > 3.0, "amplitude {amp}");
}

#[test]
fn moire_is_attenuated_by_the_optical_psf_before_sampling() {
    // Le flou optique précède l'échantillonnage : il atténue la structure fine AVANT repliement.
    // Un flou appliqué après échantillonnage laisserait intact le battement de basse fréquence.
    let img = LinearImage::filled(SW, SH, 0.5).unwrap();
    let bayer = PhotositeSampling {
        cfa: Cfa::BayerRggb,
        aperture: 1.0,
    };
    let mut prev = f64::INFINITY;
    for sigma in [0.0, 0.25, 0.5] {
        let ch = Channel::new(moire_params(Some(bayer.clone()), sigma), SW, SH).unwrap();
        let f = ch.capture_once(&StaticScreen(img.clone()), 0.0, 0).unwrap();
        let (_, s) = stats(&f, 200, 150, 760, 390);
        println!("Bayer σ={sigma} : écart-type {s:.3}");
        assert!(s < prev, "σ={sigma} : {s} >= {prev}");
        prev = s;
    }
    // Atténuation gaussienne du fondamental (1 cycle par pixel écran, σ = 0,5 * 1,85 pixel
    // écran) : exp(-2 π² σ²) ~ 1e-7 ; il ne reste que la quantification.
    assert!(prev < 0.6, "σ=0,5 : écart-type {prev}");
}

#[test]
fn mono_sensor_point_sampling_aliases_and_area_sampling_limits_it() {
    // Capteur monochrome : photosite ponctuel (ouverture 0,05) contre photosite plein.
    let img = LinearImage::filled(SW, SH, 0.5).unwrap();
    let sd = |aperture: f64| {
        let ch = Channel::new(
            moire_params(
                Some(PhotositeSampling {
                    cfa: Cfa::Mono,
                    aperture,
                }),
                0.0,
            ),
            SW,
            SH,
        )
        .unwrap();
        let f = ch.capture_once(&StaticScreen(img.clone()), 0.0, 0).unwrap();
        stats(&f, 200, 150, 760, 390).1
    };
    let (point, full) = (sd(0.05), sd(1.0));
    println!("mono : ponctuel {point:.2}, surfacique {full:.2}");
    // Ponctuel : on tombe sur une bande ou sur la matrice noire.
    assert!(point > 40.0, "ponctuel {point}");
    assert!(full > 1.0 && full < 0.25 * point, "surfacique {full}");
}

#[test]
fn photosite_path_matches_area_path_on_full_pixels() {
    // Cohérence : pixels pleins, capteur mono, ouverture 1, sans flou : le chemin
    // « photosites » calcule la même intégrale surfacique que le chemin historique.
    let (sw, sh) = (300u32, 200u32);
    let img = LinearImage::from_fn(sw, sh, |x, y| ((x * 7 + y * 13) % 17) as f32 / 16.0).unwrap();
    let mut a = ideal(240, 160);
    a.geometry = Geometry::ScreenView(ScreenView {
        occupancy: 0.8,
        rotation_deg: 0.0,
        yaw_deg: 8.0,
        pitch_deg: -5.0,
        ..ScreenView::default()
    });
    let mut b = a.clone();
    b.sensor.photosites = Some(PhotositeSampling {
        cfa: Cfa::Mono,
        aperture: 1.0,
    });
    let src = StaticScreen(img);
    let mut c1 = vq_sim::PresentationCache::default();
    let mut c2 = vq_sim::PresentationCache::default();
    let ia = Channel::new(a, sw, sh)
        .unwrap()
        .irradiance(&src, 0.0, &mut c1)
        .unwrap();
    let ib = Channel::new(b, sw, sh)
        .unwrap()
        .irradiance(&src, 0.0, &mut c2)
        .unwrap();
    let worst = ia
        .data
        .iter()
        .zip(&ib.data)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0f32, f32::max);
    assert!(worst < 2e-4, "écart max {worst}");
}

#[test]
fn pwm_produces_row_bands_under_rolling_shutter() {
    // Rétroéclairage modulé à 250 Hz, rapport cyclique 30 %, profondeur 100 % ; exposition
    // 1 ms, lecture 30 ms : chaque ligne voit une phase différente du PWM -> bandes
    // horizontales de période 4 ms / 30 ms * H lignes.
    let (w, h) = (16u32, 300u32);
    let img = LinearImage::filled(w, h, 0.2).unwrap();
    let mut p = ideal(w, h);
    p.sensor.exposure_s = 0.001;
    p.sensor.readout_s = 0.030;
    p.display.pwm = Some(PwmParams {
        freq_hz: 250.0,
        duty: 0.3,
        depth: 1.0,
        phase_s: 0.0,
    });
    let f = Channel::new(p.clone(), w, h)
        .unwrap()
        .capture_once(&StaticScreen(img.clone()), 0.0, 0)
        .unwrap();
    let rows: Vec<f64> = (0..h).map(|y| f.get(3, y).unwrap() as f64).collect();
    let (lo, hi) = rows
        .iter()
        .fold((f64::INFINITY, 0.0f64), |(a, b), &v| (a.min(v), b.max(v)));
    // Lignes entièrement dans la phase éteinte : noir ; dans la phase allumée : 0,2 / 0,3.
    assert_eq!(lo, 0.0);
    assert!((hi - 255.0 * 0.2 / 0.3).abs() <= 1.0, "max {hi}");
    // Moyenne lumineuse conservée sur un nombre entier de périodes (lignes 0..h couvrent
    // 30 ms = 7,5 périodes : on prend 7 périodes exactes = 280 lignes).
    let mean = rows[..280].iter().sum::<f64>() / 280.0;
    assert!((mean - 51.0).abs() < 1.5, "moyenne {mean}");
    // Ligne 10 : fenêtre [1,0 ; 2,0] ms, entièrement allumée (phase 0..1,2 ms) -> partiel.
    let t = |y: u32| y as f64 * 0.030 / h as f64;
    for y in [0u32, 37, 50, 80, 150] {
        let (a, b) = (t(y), t(y) + 0.001);
        // Recouvrement de [a, b] avec les phases allumées [k*4 ms, k*4 ms + 1,2 ms].
        let mut on = 0.0;
        for k in 0..10 {
            let (s, e) = (k as f64 * 0.004, k as f64 * 0.004 + 0.0012);
            on += (b.min(e) - a.max(s)).max(0.0);
        }
        let expected = 255.0 * 0.2 / 0.3 * on / 0.001;
        assert!(
            (rows[y as usize] - expected).abs() <= 0.5 + 1e-6,
            "ligne {y} : {} vs {expected}",
            rows[y as usize]
        );
    }
    // Exposition multiple entière de la période (8 ms = 2 périodes) : aucune bande.
    p.sensor.exposure_s = 0.008;
    let g = Channel::new(p, w, h)
        .unwrap()
        .capture_once(&StaticScreen(img), 0.0, 0)
        .unwrap();
    assert!(g.data.iter().all(|&c| c == 51), "bandes résiduelles");
}

#[test]
fn hand_motion_blurs_and_skews_under_rolling_shutter() {
    // Bord vertical noir | blanc ; caméra en translation horizontale de 1000 px/s.
    let (w, h) = (200u32, 100u32);
    let img = LinearImage::from_fn(w, h, |x, _| if x < 100 { 0.0 } else { 1.0 }).unwrap();
    let edge_pos = |f: &LumaFrame, y: u32| -> f64 {
        // Position du bord = abscisse où la ligne franchit la moitié, par sommation (aire).
        50.0 + (50..150)
            .map(|x| 1.0 - f.get(x, y).unwrap() as f64 / 255.0)
            .sum::<f64>()
    };
    // Largeur de la rampe du bord central (les bords de l'écran, découverts par le bougé, sont
    // exclus).
    let width = |f: &LumaFrame, y: u32| -> usize {
        (50..150)
            .filter(|&x| {
                let c = f.get(x, y).unwrap();
                c > 5 && c < 250
            })
            .count()
    };
    let mut p = ideal(w, h);
    p.sensor.exposure_s = 0.010;
    p.sensor.readout_s = 0.020;
    let still = Channel::new(p.clone(), w, h)
        .unwrap()
        .capture_once(&StaticScreen(img.clone()), 0.0, 0)
        .unwrap();
    assert!(width(&still, 50) <= 1);
    p.motion = Some(MotionParams {
        vx_px_s: 1000.0,
        vy_px_s: 0.0,
    });
    let moving = Channel::new(p, w, h)
        .unwrap()
        .capture_once(&StaticScreen(img), 0.0, 0)
        .unwrap();
    // Flou de bougé : 1000 px/s * 10 ms = 10 px de rampe.
    let wd = width(&moving, 50);
    assert!((8..=12).contains(&wd), "largeur de rampe {wd}");
    // Cisaillement du rolling shutter : 1000 px/s * 20 ms * (99/100) ~ 19,8 px entre la
    // première et la dernière ligne, l'image suivant le mouvement de la caméra.
    let skew = edge_pos(&moving, 99) - edge_pos(&moving, 0);
    assert!((skew - 19.8).abs() < 0.5, "cisaillement {skew}");
    // Position moyenne inchangée (référence au milieu de la capture).
    let mid = edge_pos(&moving, 50) - edge_pos(&still, 50);
    assert!(mid.abs() < 0.6, "décalage au centre {mid}");
}

#[test]
fn isp_sharpening_overshoots_and_denoising_reduces_noise() {
    let (w, h) = (128u32, 64u32);
    let img = LinearImage::from_fn(w, h, |x, _| if x < 64 { 0.2 } else { 0.6 }).unwrap();
    let mut p = ideal(w, h);
    p.optics.psf_sigma_px = 1.0;
    p.sensor.tone = TransferCurve::Srgb;
    let base = Channel::new(p.clone(), w, h)
        .unwrap()
        .capture_once(&StaticScreen(img.clone()), 0.0, 0)
        .unwrap();
    let mut s = p.clone();
    s.sensor.isp = Some(IspParams {
        denoise_sigma_px: 0.0,
        sharpen_amount: 1.0,
        sharpen_sigma_px: 1.5,
    });
    let sharp = Channel::new(s, w, h)
        .unwrap()
        .capture_once(&StaticScreen(img.clone()), 0.0, 0)
        .unwrap();
    let row = |f: &LumaFrame| -> Vec<u8> { (0..w).map(|x| f.get(x, 32).unwrap()).collect() };
    let (rb, rs) = (row(&base), row(&sharp));
    let (plat_lo, plat_hi) = (rb[10], rb[120]);
    // Sans ISP : la transition est monotone et reste entre les plateaux.
    assert!(rb.iter().all(|&c| c >= plat_lo && c <= plat_hi));
    // Accentuation : dépassements (halos) de part et d'autre du bord, plateaux inchangés.
    let min_s = *rs.iter().min().unwrap();
    let max_s = *rs.iter().max().unwrap();
    assert!(
        min_s + 5 < plat_lo && max_s > plat_hi + 5,
        "{min_s} {max_s}"
    );
    assert_eq!((rs[10], rs[120]), (plat_lo, plat_hi));

    // Débruitage : variance réduite sur un fond uniforme bruité.
    let flat = LinearImage::filled(w, h, 0.3).unwrap();
    let mut n = ideal(w, h);
    n.sensor.full_well_e = 500.0;
    n.sensor.read_noise = 0.01;
    let noisy = Channel::new(n.clone(), w, h)
        .unwrap()
        .capture_once(&StaticScreen(flat.clone()), 0.0, 3)
        .unwrap();
    n.sensor.isp = Some(IspParams {
        denoise_sigma_px: 1.5,
        sharpen_amount: 0.0,
        sharpen_sigma_px: 1.0,
    });
    let denoised = Channel::new(n, w, h)
        .unwrap()
        .capture_once(&StaticScreen(flat), 0.0, 3)
        .unwrap();
    let (m0, s0) = stats(&noisy, 8, 8, 120, 56);
    let (m1, s1) = stats(&denoised, 8, 8, 120, 56);
    assert!((m0 - m1).abs() < 1.0, "{m0} vs {m1}");
    assert!(s1 < 0.4 * s0, "écart-type {s1} vs {s0}");
}

#[test]
fn structured_preset_roundtrips_and_old_json_still_parses() {
    let p = ChannelParams::handheld_structured();
    let json = p.to_json().unwrap();
    assert!(json.contains("subpixels") && json.contains("pwm") && json.contains("motion"));
    assert_eq!(ChannelParams::from_json(&json).unwrap(), p);
    // Les paramètres JSON antérieurs (sans les nouveaux champs) restent lisibles et donnent
    // le comportement historique.
    let old = ChannelParams::typical_phone().to_json().unwrap();
    assert!(!old.contains("subpixels") && !old.contains("motion"));
    let back = ChannelParams::from_json(&old).unwrap();
    assert!(back.display.subpixels.is_none() && back.motion.is_none());
    // Validation des nouveaux champs.
    let mut bad = p.clone();
    bad.display.pwm.as_mut().unwrap().duty = 0.0;
    assert!(bad.validate().is_err());
    let mut bad = p.clone();
    bad.display.subpixels.as_mut().unwrap().fill_x = 1.5;
    assert!(bad.validate().is_err());
    let mut bad = p.clone();
    bad.sensor.photosites.as_mut().unwrap().aperture = 0.0;
    assert!(bad.validate().is_err());
    let mut bad = p;
    bad.motion.as_mut().unwrap().vx_px_s = f64::NAN;
    assert!(bad.validate().is_err());
}

#[test]
fn structured_preset_full_hd_capture_is_plausible_and_deterministic() {
    // Dalle 3200 × 2000 dans une image 1920 × 1080 (occupation 0,9 de la hauteur -> 0,486 px
    // capteur par pixel écran), toutes dégradations actives.
    let (sw, sh) = (3200u32, 2000u32);
    let img = LinearImage::from_fn(sw, sh, |x, y| {
        if ((x / 12) + (y / 12)) % 2 == 0 {
            0.3
        } else {
            0.7
        }
    })
    .unwrap();
    let p = ChannelParams::handheld_structured();
    let ch = Channel::new(p.clone(), sw, sh).unwrap();
    let src = StaticScreen(img);
    let a = ch.capture_once(&src, 0.25, 7).unwrap();
    let b = Channel::new(p, sw, sh)
        .unwrap()
        .capture_once(&src, 0.25, 7)
        .unwrap();
    assert_eq!(a, b);
    let center = a.region_mean(860, 440, 1060, 640);
    assert!(center > 60.0 && center < 220.0, "centre {center}");
}
