//! Lot L3, critère (a) en format réduit (TEST, boucle logicielle sans canal) : rendu → récepteur
//! complet (front, assemblage, étalonnage aveugle, π⁻¹, `BlockCodec`) sur l'image rendue
//! elle-même (caméra identité), sans aucune connaissance de l'émetteur : 0 bloc perdu, 0 bit faux,
//! pour les sept codes FF1 (0 à 2, 3 décidé le 2026-12-03, et les codes EXPÉRIMENTAUX 4 à 6
//! du lot « hauts rendements », admis par `Ff1CodeSet::WithExperimental`) et pour c = 2 et
//! c = 3. Le compteur
//! part près de 2³² pour exercer le rebouclage. La boucle complète du critère (200 états × codes
//! × c ∈ {2, 3} × M ∈ {20, 12} en 3200 × 2000) est mesurée par
//! `cargo run --release -p vq-fast --example ff1_bench -- ideal`.

#[path = "common/ff1sim.rs"]
mod ff1sim;

use std::collections::BTreeMap;
use std::sync::Arc;

use ff1sim::{input, payloads};
use vq_fast::calib::pilots::PilotCalibrator;
use vq_fast::ff1::decode::l1_pilot_config;
use vq_fast::ff1::{
    Ff1CodeSet, Ff1Format, Ff1Front, Ff1Geometry, Ff1Receiver, Ff1ReceiverConfig, Ff1Renderer,
    Ff1StateDecoder, StateDecoded,
};
use vq_fast::front::FrontOptions;
use vq_fast::{combine, Combine};

/// États par réglage dans la suite de tests (200 dans l'exemple).
const STATES: u32 = 40;

/// L'étalonnage a bien appris sur les pilotes ET sur les bits de bourrage connus (ADR 0012 D3) :
/// sur une image idéale, chaque cellule de référence est observée et s'accorde avec le niveau
/// émis ; l'état porte la session de l'émetteur.
fn check_references(geo: &Ff1Geometry, tag: [u8; 8], s: &StateDecoded) {
    let cap = geo.capacity;
    assert!(cap.padding > 0, "réglage sans bourrage");
    assert_eq!(s.report.reference_cells, cap.pilots + cap.padding);
    assert_eq!(s.report.reference_agreeing, s.report.reference_cells);
    assert!(!s.report.calibration_excluded);
    assert_eq!((s.session.tag, s.session.format), (tag, geo.format));
}

fn run_loop(format: Ff1Format, start: u32, states: u32) -> (usize, usize, usize) {
    let geo = Arc::new(Ff1Geometry::new_in(format, Ff1CodeSet::WithExperimental).unwrap());
    let tag = *b"L3-LOOP!";
    let mut tx = Ff1Renderer::new(Arc::clone(&geo), 0, tag).unwrap();
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig {
        codes: Ff1CodeSet::WithExperimental,
        ..Ff1ReceiverConfig::default()
    });
    let (w, h) = (usize::from(format.width), usize::from(format.height));
    let mut sent: BTreeMap<(u32, usize), Vec<u8>> = BTreeMap::new();
    let mut got: Vec<(u32, usize, Vec<u8>)> = Vec::new();
    let mut lost = 0usize;
    for i in 0..states {
        let counter = start.wrapping_add(i);
        let pl = payloads(&geo, counter, 7);
        let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
        let img = tx.render_state(counter, &refs).unwrap().to_vec();
        for (j, p) in pl.into_iter().enumerate() {
            sent.insert((counter, j), p);
        }
        let step = rx.push_frame(&input(
            &img,
            w,
            h,
            u64::from(i),
            Some(i64::from(i) * 66_666_667),
        ));
        assert!(step.frame.locked, "image {i} non verrouillée");
        for s in step.states {
            check_references(&geo, tag, &s);
            lost += s.report.lost() + s.report.rejected_header;
            for b in s.blocks {
                got.push((s.report.counter, b.index, b.payload));
            }
        }
    }
    for s in rx.flush() {
        check_references(&geo, tag, &s);
        lost += s.report.lost() + s.report.rejected_header;
        for b in s.blocks {
            got.push((s.report.counter, b.index, b.payload));
        }
    }
    let mut wrong_bits = 0usize;
    for (c, j, p) in &got {
        let want = &sent[&(*c, *j)];
        wrong_bits += p
            .iter()
            .zip(want)
            .map(|(a, b)| (a ^ b).count_ones() as usize)
            .sum::<usize>();
    }
    assert_eq!(rx.epoch(), 1, "une seule époque");
    (got.len(), lost, wrong_bits)
}

#[test]
fn ideal_loop_every_code_and_cell_size() {
    for cell_px in [2u8, 3] {
        // Codes 0 à 2 (lot L3), 3 (décidé le 2026-12-03) et expérimentaux 4 à 6.
        for code in 0..7u8 {
            let f = Ff1Format {
                width: 1280,
                height: 800,
                module: 8,
                cell_px,
                code,
            };
            let blocks = f.capacity_in(Ff1CodeSet::WithExperimental).unwrap().blocks;
            let (ok, lost, wrong) = run_loop(f, u32::MAX - 4, STATES);
            assert_eq!(
                (ok, lost, wrong),
                (blocks * STATES as usize, 0, 0),
                "c = {cell_px}, code {code}"
            );
        }
    }
}

/// Révision FF1-H § 1.1 (lot A5) : cellules de 4, 6, 8 et 12 px, sur l'écran du registre
/// (3200 × 2000, M = 20 ; B = 14, 6, 3, 1 aux codes 0 et 3), et 1920 × 1200 au module 8 (où la
/// cellule de 12 px n'a aucun bloc) : même boucle sans canal, 0 bloc perdu, 0 bit faux, sans
/// rien changer au rendu, au front ni au décodeur.
#[test]
fn ideal_loop_large_cells() {
    const FEW: u32 = 6;
    for (width, height, module) in [(3200u16, 2000u16, 20u8), (1920, 1200, 8)] {
        for cell_px in [4u8, 6, 8, 12] {
            for code in [0u8, 3] {
                let f = Ff1Format {
                    width,
                    height,
                    module,
                    cell_px,
                    code,
                };
                let Ok(cap) = f.capacity() else {
                    assert_eq!((width, cell_px), (1920, 12), "{f:?} : {:?}", f.capacity());
                    continue;
                };
                let (ok, lost, wrong) = run_loop(f, u32::MAX - 2, FEW);
                assert_eq!(
                    (ok, lost, wrong),
                    (cap.blocks * FEW as usize, 0, 0),
                    "{width} × {height}, c = {cell_px}, code {code}"
                );
            }
        }
    }
}

/// Outils de rejeu (`Ff1Receiver::keep_observations`) : un groupe d'observations par état décodé,
/// dans l'ordre des états rendus, dont la combinaison redécodée par un décodeur neuf donne le
/// même compte rendu ; rien n'est gardé par défaut, et garder ne change aucun état décodé.
#[test]
fn kept_observations_follow_the_decoded_states() {
    let f = Ff1Format {
        width: 1280,
        height: 800,
        module: 8,
        cell_px: 2,
        code: 1,
    };
    let geo = Arc::new(Ff1Geometry::new(f).unwrap());
    let tag = *b"L3-KEEP!";
    let mut tx = Ff1Renderer::new(Arc::clone(&geo), 0, tag).unwrap();
    let mut plain = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let mut kept = Ff1Receiver::new(Ff1ReceiverConfig::default());
    kept.keep_observations(true);
    let mut dec = Ff1StateDecoder::new(Arc::clone(&geo), 0, tag, l1_pilot_config()).unwrap();
    let mut seen = 0usize;
    let mut check = |a: Vec<StateDecoded>, b: Vec<StateDecoded>, groups: Vec<Vec<_>>| {
        assert_eq!(a.len(), b.len());
        assert_eq!(b.len(), groups.len());
        for ((x, y), g) in a.iter().zip(&b).zip(&groups) {
            assert_eq!(x.report.counter, y.report.counter);
            assert_eq!(
                (x.report.decoded, x.blocks.len()),
                (y.report.decoded, y.blocks.len())
            );
            let refs: Vec<&vq_fast::front::StateObservation> = g.iter().collect();
            assert!(refs.iter().all(|o| o.state == y.report.counter));
            let st = combine(&refs, Combine::Mean).unwrap();
            let again = dec.decode(&st, y.report.epoch);
            assert_eq!(again.report.decoded, y.report.decoded);
            assert_eq!(again.report.reference_agreeing, y.report.reference_agreeing);
            seen += 1;
        }
    };
    for i in 0..8u32 {
        let counter = 1000 + i;
        let pl = payloads(&geo, counter, 3);
        let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
        let img = tx.render_state(counter, &refs).unwrap().to_vec();
        let inp = input(
            &img,
            1280,
            800,
            u64::from(i),
            Some(i64::from(i) * 66_666_667),
        );
        let a = plain.push_frame(&inp).states;
        let b = kept.push_frame(&inp).states;
        assert!(plain.take_observations().is_empty());
        check(a, b, kept.take_observations());
    }
    let (a, b) = (plain.flush(), kept.flush());
    check(a, b, kept.take_observations());
    assert_eq!(seen, 8);
}

/// Le bourrage connu étalonne à lui seul (ADR 0012 D3) : sans aucun pilote observé, les pilotes
/// seuls ne donnent aucune table (toutes les cellules effacées), alors que le décodeur FF1, qui
/// apprend aussi sur les bits de bourrage, décode tous les blocs.
#[test]
fn padding_alone_calibrates_when_no_pilot_is_observed() {
    let f = Ff1Format {
        width: 1280,
        height: 800,
        module: 8,
        cell_px: 2,
        code: 0,
    };
    let geo = Arc::new(Ff1Geometry::new(f).unwrap());
    let tag = *b"L3-PADDN";
    let mut tx = Ff1Renderer::new(Arc::clone(&geo), 0, tag).unwrap();
    let pl = payloads(&geo, 77, 7);
    let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
    let img = tx.render_state(77, &refs).unwrap().to_vec();
    let mut fe = Ff1Front::new(FrontOptions::default());
    let out = fe.process(&input(&img, 1280, 800, 0, Some(0)));
    let obs = out.observations.iter().find(|o| o.pos == 77).unwrap();
    let mut st = combine(&[obs], Combine::Mean).unwrap();
    st.pilot_nobs.fill(0);
    st.pilot_soft.fill(f32::NAN);
    let mut pilots_only = PilotCalibrator::new(l1_pilot_config()).unwrap();
    let (_, rep) = pilots_only.calibrate(&st);
    assert_eq!(rep.pilots_state, 0);
    assert_eq!(rep.erased_cells, geo.capacity.data_cells);
    let mut dec = Ff1StateDecoder::new(Arc::clone(&geo), 0, tag, l1_pilot_config()).unwrap();
    let d = dec.decode(&st, 1);
    assert_eq!(d.report.reference_cells, geo.capacity.padding);
    assert_eq!(d.calib.erased_cells, 0);
    assert_eq!(d.report.decoded, geo.capacity.blocks);
    for b in &d.blocks {
        assert_eq!(b.payload, pl[b.index]);
    }
}
