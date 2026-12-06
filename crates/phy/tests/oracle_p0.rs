//! Concordance Rust ↔ oracle Python indépendant (`tools/sim/p0_reference.py`).
//!
//! La fixture `tools/sim/fixtures/p0_canvas.json` est produite par l'oracle à partir de la
//! spécification ; ce test reconstruit le même état de test et compare les empreintes du canvas
//! en millièmes, de l'image sRGB 8 bits, de l'écran 1920 × 1080, ainsi que des sondes.
//! Régénérer la fixture : `python tools/sim/p0_reference.py --write`.

use serde_json::Value;
use sha2::{Digest, Sha256};
use vq_phy::modulator::{read_ideal, LaneReading, Modulator};
use vq_phy::profile::{self, Lane, TILE_COUNT, WORD_BYTES};
use vq_phy::srgb;
use vq_phy::FrameState;

fn fixture() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tools/sim/fixtures/p0_canvas.json"
    );
    let text = std::fs::read_to_string(path).expect("fixture p0_canvas.json");
    serde_json::from_str(&text).expect("JSON valide")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// État de test décrit par `state_recipe` dans la fixture.
fn test_state() -> FrameState {
    let mut s = FrameState::default();
    for tile in 0..TILE_COUNT {
        for lane in Lane::ALL {
            let l = lane.index();
            if (4 * tile + l) % 7 == 3 {
                continue;
            }
            let mut word = [0u8; WORD_BYTES];
            for i in 0..3u8 {
                let mut h = Sha256::new();
                h.update(b"VQ-P0-CANVAS");
                h.update([tile as u8, l as u8, i]);
                word[32 * i as usize..32 * (i as usize + 1)].copy_from_slice(&h.finalize());
            }
            s.set(tile, lane, Some(word));
        }
    }
    s
}

#[test]
fn canvas_matches_python_oracle() {
    let fx = fixture();
    let mut m = Modulator::new();
    let state = test_state();
    m.render(&state);

    // Le canvas f32 est exactement m/1000 : la reconversion en millièmes est sans perte.
    for (&mi, &f) in m.milli().iter().zip(m.canvas().data()) {
        assert_eq!((f * 1000.0).round() as u16, mi);
    }
    let be: Vec<u8> = m.milli().iter().flat_map(|v| v.to_be_bytes()).collect();
    assert_eq!(
        hex(&Sha256::digest(&be)),
        fx["canvas_milli_sha256"].as_str().unwrap(),
        "canvas en millièmes"
    );
    assert_eq!(
        hex(&Sha256::digest(m.srgb8())),
        fx["srgb8_sha256"].as_str().unwrap(),
        "canvas sRGB 8 bits"
    );

    // Écran 1920 x 1080, échelle 4, centré, fond 0,5.
    let layout = Modulator::layout(1920, 1080).unwrap();
    let sc = &fx["screen"];
    assert_eq!(u64::from(layout.scale), sc["scale"].as_u64().unwrap());
    assert_eq!(
        u64::from(layout.offset_x),
        sc["offset"][0].as_u64().unwrap()
    );
    assert_eq!(
        u64::from(layout.offset_y),
        sc["offset"][1].as_u64().unwrap()
    );
    assert_eq!(
        u64::from(srgb::NEUTRAL_FILL_SRGB8),
        sc["fill_srgb8"].as_u64().unwrap()
    );
    let mut screen = vec![0u8; layout.gray_len().unwrap()];
    m.write_gray(&layout, &mut screen).unwrap();
    assert_eq!(
        hex(&Sha256::digest(&screen)),
        fx["screen_gray_sha256"].as_str().unwrap(),
        "écran 1920x1080"
    );
    // La sortie RGBA est la même image, canal par canal.
    let mut rgba = vec![0u8; layout.rgba_len().unwrap()];
    m.write_rgba(&layout, &mut rgba).unwrap();
    assert!(rgba
        .chunks_exact(4)
        .zip(&screen)
        .all(|(p, &g)| p == [g, g, g, 255]));

    for p in fx["probes"].as_array().unwrap() {
        let (x, y) = (
            p["x"].as_u64().unwrap() as u32,
            p["y"].as_u64().unwrap() as u32,
        );
        let i = (y * profile::CANVAS_W + x) as usize;
        assert_eq!(
            u64::from(m.milli()[i]),
            p["milli"].as_u64().unwrap(),
            "sonde ({x},{y})"
        );
        assert_eq!(
            u64::from(m.srgb8()[i]),
            p["srgb8"].as_u64().unwrap(),
            "sonde sRGB ({x},{y})"
        );
    }
    let table = fx["srgb8_of_milli"].as_array().unwrap();
    assert_eq!(table.len(), 1001);
    for (mi, v) in table.iter().enumerate() {
        assert_eq!(
            u64::from(srgb::srgb8_of_milli(mi as u16)),
            v.as_u64().unwrap(),
            "sRGB({mi})"
        );
    }

    // Les voies se relisent exactement, y compris les voies inactives de la recette.
    for tile in 0..TILE_COUNT {
        let read = read_ideal(m.canvas(), tile).unwrap();
        for lane in Lane::ALL {
            let expected = match state.word(tile, lane) {
                Some(w) => LaneReading::Active {
                    word: *w,
                    pilots_ok: true,
                },
                None => LaneReading::Inactive,
            };
            assert_eq!(read[lane.index()], expected);
        }
    }
}

#[test]
fn marker_corners_match_opencv_detection() {
    let fx = fixture();
    let layout = Modulator::layout(1920, 1080).unwrap();
    let markers = &fx["aruco_detection"]["markers"];
    for id in 0..4 {
        let corners = profile::marker_corners(id).unwrap();
        let entry = &markers[id.to_string()];
        for (k, &(cx, cy)) in corners.iter().enumerate() {
            let (sx, sy) = layout.canvas_to_screen(cx, cy);
            // Convention OpenCV : centre du pixel i en i.
            let (ex, ey) = (sx - 0.5, sy - 0.5);
            let expected = &entry["expected"][k];
            assert_eq!(
                (ex, ey),
                (expected[0].as_f64().unwrap(), expected[1].as_f64().unwrap())
            );
            let detected = &entry["detected"][k];
            let (dx, dy) = (detected[0].as_f64().unwrap(), detected[1].as_f64().unwrap());
            assert!(
                (dx - ex).abs() <= 1.0 && (dy - ey).abs() <= 1.0,
                "marqueur {id} coin {k}"
            );
        }
    }
}
