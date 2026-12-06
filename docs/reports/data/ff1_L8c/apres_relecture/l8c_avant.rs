//! Correction L8c (relecture) : empreintes de référence du décodeur D'AVANT le lot (arbre
//! exporté de HEAD par git archive), recopiées en dur dans crates/fast/tests/ff1_neighbor.rs.
#[path = "common/ff1sim.rs"]
mod ff1sim;

use std::sync::Arc;

use ff1sim::{capture, input, payloads, Camera};
use vq_fast::ff1::{
    Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1Receiver, Ff1ReceiverConfig, Ff1Renderer, StateDecoded,
};

const FORMAT: Ff1Format = Ff1Format {
    width: 1280,
    height: 800,
    module: 8,
    cell_px: 2,
    code: 1,
};

fn frames(cam: &Camera, states: u32, seed: u64) -> Vec<Vec<u8>> {
    let geo = Arc::new(Ff1Geometry::new_in(FORMAT, Ff1CodeSet::Decided).unwrap());
    let mut tx = Ff1Renderer::new(Arc::clone(&geo), 0, *b"L8C-EGAL").unwrap();
    let mut out = Vec::new();
    for i in 0..states {
        let c = 100 + i;
        let pl = payloads(&geo, c, seed);
        let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
        let img = tx.render_state(c, &refs).unwrap().to_vec();
        let f = capture(cam, &geo.layout, &img, None);
        out.push(f.clone());
        out.push(f);
    }
    out
}

type Key = (u32, usize, usize, usize, u64, Vec<(usize, u32, Vec<u8>)>);

fn key(s: &StateDecoded) -> Key {
    (
        s.report.counter,
        s.report.blocks,
        s.report.decoded,
        s.report.reference_agreeing,
        s.report.iterations,
        s.blocks
            .iter()
            .map(|b| (b.index, b.iterations, b.payload.clone()))
            .collect(),
    )
}

fn decode_all(cfg: Ff1ReceiverConfig, cam: &Camera, frames: &[Vec<u8>]) -> Vec<Key> {
    let mut rx = Ff1Receiver::new(cfg);
    let mut out = Vec::new();
    for (k, f) in frames.iter().enumerate() {
        let inp = input(f, cam.sw, cam.sh, k as u64, Some(1_000_000 + k as i64 * 33_333_333));
        out.extend(rx.push_frame(&inp).states.iter().map(key));
    }
    out.extend(rx.flush().iter().map(key));
    out
}

fn fnv(h: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *h ^= u64::from(b);
        *h = h.wrapping_mul(0x0100_0000_01B3);
    }
}

fn keys_print(keys: &[Key]) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325u64;
    for k in keys {
        fnv(&mut h, &k.0.to_le_bytes());
        for v in [k.1 as u64, k.2 as u64, k.3 as u64, k.4] {
            fnv(&mut h, &v.to_le_bytes());
        }
        for (i, it, p) in &k.5 {
            fnv(&mut h, &(*i as u64).to_le_bytes());
            fnv(&mut h, &it.to_le_bytes());
            fnv(&mut h, &(p.len() as u64).to_le_bytes());
            fnv(&mut h, p);
        }
    }
    h
}

#[test]
fn reference_prints_before_the_lot() {
    let cam = Camera::degraded(1280, 800, 1.1, 4);
    let a = decode_all(Ff1ReceiverConfig::default(), &cam, &frames(&cam, 6, 4));
    let blur = Camera {
        blur_passes: 3,
        ..Camera::degraded(1280, 800, 1.1, 8)
    };
    let b = decode_all(Ff1ReceiverConfig::default(), &blur, &frames(&blur, 8, 8));
    println!(
        "AVANT degradee etats={} empreinte={:016x} ; floue etats={} empreinte={:016x} decodes={} accord={}",
        a.len(),
        keys_print(&a),
        b.len(),
        keys_print(&b),
        b.iter().map(|k| k.2).sum::<usize>(),
        b.iter().map(|k| k.3).sum::<usize>()
    );
}
