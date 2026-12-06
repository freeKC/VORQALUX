//! Lot L3, critère (c) en format réduit (TEST sur caméra SYNTHÉTIQUE, non calibrée sur le
//! matériel) : la caméra dégradée des tests de `vq-fast` (flou binomial, bruit σ = 3, vignetage,
//! déformation locale de ±1 px écran, obturateur déroulant mélangeant deux états, marqueur
//! effacé une image sur cinq) filme une suite d'états FF1 ; le récepteur complet doit amorcer,
//! assembler, étalonner en aveugle et décoder, et ne jamais rendre une charge fausse. Les taux de
//! blocs perdus publiés (SIMULATION) viennent de l'exemple `ff1_bench degraded` (plus d'états,
//! 3200 × 2000).

#[path = "common/ff1sim.rs"]
mod ff1sim;

use std::collections::BTreeMap;
use std::sync::Arc;

use ff1sim::{capture, erase_marker, input, payloads, Camera};
use vq_fast::ff1::{
    Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1Receiver, Ff1ReceiverConfig, Ff1Renderer,
};

/// (blocs envoyés, blocs décodés, blocs faux rendus, images verrouillées, images).
fn run(format: Ff1Format, states: u32) -> (usize, usize, usize, usize, usize) {
    // Codes expérimentaux 4 à 6 admis explicitement (lot « hauts rendements » ; 3 est décidé).
    let geo = Arc::new(Ff1Geometry::new_in(format, Ff1CodeSet::WithExperimental).unwrap());
    let tag = *b"DEGRADE1";
    let mut tx = Ff1Renderer::new(Arc::clone(&geo), 0, tag).unwrap();
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig {
        codes: Ff1CodeSet::WithExperimental,
        ..Ff1ReceiverConfig::default()
    });
    let (w, h) = (u32::from(format.width), u32::from(format.height));
    let start = 0x1234_5678u32;
    let mut sent: BTreeMap<(u32, usize), Vec<u8>> = BTreeMap::new();
    let mut imgs = Vec::new();
    for i in 0..=states {
        let c = start + i;
        let pl = payloads(&geo, c, 3);
        let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
        imgs.push(tx.render_state(c, &refs).unwrap().to_vec());
        for (j, p) in pl.into_iter().enumerate() {
            sent.insert((c, j), p);
        }
    }
    let (mut ok, mut wrong, mut locked, mut frames) = (0, 0, 0, 0);
    let mut check = |states: Vec<vq_fast::ff1::StateDecoded>| {
        for s in states {
            for b in s.blocks {
                if sent.get(&(s.report.counter, b.index)) == Some(&b.payload) {
                    ok += 1;
                } else {
                    wrong += 1;
                }
            }
        }
    };
    // Deux images par état : l'une pure, l'autre à cheval sur l'état suivant (obturateur
    // déroulant sur un quart du capteur).
    for i in 0..states as usize {
        for k in 0..2u64 {
            let idx = 2 * i as u64 + k;
            let cam = Camera::degraded(w, h, 1.55, 900 + idx);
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
            frames += 1;
            locked += usize::from(step.frame.locked);
            check(step.states);
        }
    }
    check(rx.flush());
    // Le dernier état n'est montré que dans la moitié basse de la dernière image : non compté.
    (
        geo.capacity.blocks * states as usize,
        ok,
        wrong,
        locked,
        frames,
    )
}

#[test]
fn degraded_camera_never_returns_a_wrong_payload() {
    // Codes 0 et 1 (lot L3), 3 (décidé le 2026-12-03) et expérimentaux 4 à 6.
    for (cell_px, code) in [(2u8, 0u8), (2, 1), (3, 1), (2, 3), (2, 4), (2, 5), (2, 6)] {
        let f = Ff1Format {
            width: 1280,
            height: 800,
            module: 8,
            cell_px,
            code,
        };
        let (sent, ok, wrong, locked, frames) = run(f, 4);
        println!("c = {cell_px}, code {code} : {ok} / {sent} blocs, {wrong} faux, {locked} / {frames} images verrouillées");
        assert_eq!(wrong, 0, "charge fausse rendue");
        assert_eq!(locked, frames);
        // Caméra dégradée mais nette (≥ 3 px capteur par cellule de 2 px) : tout passe.
        assert!(ok >= sent, "c = {cell_px}, code {code} : {ok} / {sent}");
    }
}
