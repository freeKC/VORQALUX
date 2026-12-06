//! T04 (DOSSIER §12) : image synthétique sans bruit — marqueurs localisés, orientation
//! correcte, les 4 voies × 18 tuiles décodées.

mod common;

use common::{capture, meta_of, packet_state, screen_image, tally};
use vq_phy::demod::{CaptureStatus, DemodConfig, Demodulator};
use vq_phy::detect::to_opencv;
use vq_phy::profile;
use vq_sim::{ChannelParams, Geometry, ScreenView};

fn ideal_view(view: ScreenView) -> ChannelParams {
    ChannelParams {
        geometry: Geometry::ScreenView(view),
        ..ChannelParams::ideal()
    }
}

#[test]
fn t04_integer_scale_identity_decodes_72_of_72() {
    let (state, emitted) = packet_state(0x7404, &[]);
    let screen = screen_image(&state, 1920, 1080);
    let frame = capture(&ChannelParams::ideal(), &screen, 0);
    let mut d = Demodulator::new(DemodConfig::default());
    let r = d.decode_capture(&frame.data, &meta_of(&frame));
    assert_eq!(r.status, CaptureStatus::Locked, "{:?}", r.markers);
    let t = tally(&r, &[&emitted]);
    assert_eq!(t.false_packets, 0);
    assert_eq!(t.per_lane, [18, 18, 18, 18], "{:?}", r.lanes);
    // Coins des marqueurs : échelle 4, décalage (128, 92) ; coin continu du canvas = 4·s + o.
    let lock = r.lock.expect("verrou");
    assert_eq!(lock.markers_mask, 0b1111);
    for m in &r.markers {
        let expect = profile::marker_corners(m.id).unwrap();
        for k in 0..4 {
            let ex = (128.0 + 4.0 * expect[k].0, 92.0 + 4.0 * expect[k].1);
            let got = m.corners[k];
            assert!(
                (got.0 - ex.0).abs() < 0.2 && (got.1 - ex.1).abs() < 0.2,
                "marqueur {} coin {k} : {got:?} vs {ex:?}",
                m.id
            );
        }
        // Repère OpenCV : centre de pixel en i.
        let cv = to_opencv(m.corners[0]);
        assert!((cv.0 - (m.corners[0].0 - 0.5)).abs() < 1e-12);
    }
    assert!(
        (lock.macro_cell_px - 8.0).abs() < 0.05,
        "{}",
        lock.macro_cell_px
    );
    assert!(lock.screen_angle_deg.abs() < 0.1);
    assert_eq!(lock.display_quadrant_deg, 0);
    // Toutes les observations sur un mot intact : aucune correction RS.
    assert!(r
        .observations
        .iter()
        .all(|o| o.rs_corrected == 0 && o.confidence == 1000));
}

#[test]
fn t04_perspective_decodes_72_of_72() {
    let (state, emitted) = packet_state(0x7405, &[]);
    let screen = screen_image(&state, 1920, 1080);
    let params = ideal_view(ScreenView {
        occupancy: 0.9,
        rotation_deg: 3.0,
        yaw_deg: 12.0,
        pitch_deg: -9.0,
        offset_x_px: 15.0,
        offset_y_px: -10.0,
        hfov_deg: 70.0,
    });
    let frame = capture(&params, &screen, 1);
    let mut d = Demodulator::new(DemodConfig::default());
    let r = d.decode_capture(&frame.data, &meta_of(&frame));
    assert_eq!(r.status, CaptureStatus::Locked, "{:?}", r.markers);
    let t = tally(&r, &[&emitted]);
    assert_eq!(t.false_packets, 0);
    assert_eq!(t.per_lane, [18, 18, 18, 18], "{:?}", r.lanes);
}

#[test]
fn t04_four_rotations_orientation_and_72_of_72() {
    for (i, rot) in [0.0f64, 90.0, 180.0, 270.0].into_iter().enumerate() {
        let (state, emitted) = packet_state(0x7410 + i as u64, &[]);
        let screen = screen_image(&state, 1920, 1080);
        let params = ideal_view(ScreenView {
            occupancy: 0.55,
            rotation_deg: rot,
            ..ScreenView::default()
        });
        let frame = capture(&params, &screen, 2 + i as u64);
        let mut d = Demodulator::new(DemodConfig::default());
        let r = d.decode_capture(&frame.data, &meta_of(&frame));
        assert_eq!(r.status, CaptureStatus::Locked, "rotation {rot}");
        let lock = r.lock.unwrap();
        let mut ang = lock.screen_angle_deg.rem_euclid(360.0);
        if ang > 359.0 {
            ang -= 360.0;
        }
        assert!((ang - rot).abs() < 0.5, "rotation {rot} : angle {ang}");
        assert_eq!(u32::from(lock.display_quadrant_deg), rot as u32);
        let t = tally(&r, &[&emitted]);
        assert_eq!(t.false_packets, 0);
        assert_eq!(
            t.per_lane,
            [18, 18, 18, 18],
            "rotation {rot} : {:?}",
            r.lanes
        );
    }
}
