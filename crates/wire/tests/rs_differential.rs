//! Test différentiel contre la crate indépendante `reed-solomon` 0.2.1 (même GF, mêmes racines
//! alpha^0..alpha^(n-k-1)) : encodages identiques, et toute solution trouvée par l'une à
//! l'intérieur du rayon de décodage doit être trouvée, identique, par l'autre.

mod common;

use std::panic::{catch_unwind, AssertUnwindSafe};

use common::Rng;
use vq_wire::rs::RsCodec;

fn reference_decode(nsym: usize, word: &[u8], erasures: &[usize]) -> Option<Vec<u8>> {
    let positions: Vec<u8> = erasures.iter().map(|&p| p as u8).collect();
    let decoder = reed_solomon::Decoder::new(nsym);
    // La crate de référence peut paniquer sur certaines entrées : on l'isole.
    catch_unwind(AssertUnwindSafe(|| {
        decoder
            .correct(word, Some(&positions))
            .ok()
            .map(|b| b[..].to_vec())
    }))
    .ok()
    .flatten()
}

#[test]
fn encoders_agree() {
    let mut rng = Rng::new(0xd1ff_0001);
    for (n, k) in [(96, 60), (192, 144), (255, 223), (40, 8), (17, 16)] {
        let codec = RsCodec::new(n, k).expect("valide");
        let reference = reed_solomon::Encoder::new(n - k);
        for _ in 0..200 {
            let mut msg = vec![0u8; k];
            rng.fill(&mut msg);
            assert_eq!(
                codec.encode(&msg),
                reference.encode(&msg)[..].to_vec(),
                "RS({n},{k})"
            );
        }
    }
}

#[test]
fn decoders_agree_inside_the_decoding_radius() {
    let mut rng = Rng::new(0xd1ff_0002);
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let mut compared = 0usize;
    for (n, k) in [(96, 60), (192, 144), (64, 40)] {
        let codec = RsCodec::new(n, k).expect("valide");
        let nsym = n - k;
        for _ in 0..3000 {
            let mut msg = vec![0u8; k];
            rng.fill(&mut msg);
            let clean = codec.encode(&msg);
            // Charge répartie autour de la capacité : en deçà, à la limite et au-delà.
            let erasures = rng.below(nsym + 1);
            let errors = rng.below((nsym - erasures) / 2 + 6).min(n - erasures);
            let mut word = clean.clone();
            let positions = rng.distinct_positions(n, errors + erasures);
            for &p in &positions[..errors] {
                word[p] ^= rng.nonzero_byte();
            }
            let list = positions[errors..].to_vec();
            for &p in &list {
                word[p] = rng.byte();
            }

            let mut mine = word.clone();
            let ours = codec.decode(&mut mine, &list).ok().map(|_| mine);
            let theirs = reference_decode(nsym, &word, &list);

            // Toute solution valide dans le rayon est unique : si l'une la trouve, l'autre aussi.
            for solution in [&ours, &theirs].into_iter().flatten() {
                if !codec.is_codeword(solution) {
                    continue;
                }
                let outside = (0..n)
                    .filter(|p| !list.contains(p) && solution[*p] != word[*p])
                    .count();
                if 2 * outside + list.len() <= nsym {
                    assert_eq!(
                        ours.as_ref(),
                        Some(solution),
                        "RS({n},{k}) {errors}e+{erasures}v"
                    );
                }
            }
            if 2 * errors + erasures <= nsym {
                assert_eq!(ours.as_ref(), Some(&clean));
                compared += 1;
            }
        }
    }
    std::panic::set_hook(previous_hook);
    assert!(compared > 1000);
}
