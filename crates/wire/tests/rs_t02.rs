//! T02 (DOSSIER §12) : 18 octets erronés corrigés ; 36 effacements corrigés ; combinaisons
//! mixtes ; au-delà de la capacité, jamais de paquet accepté avec un CRC invalide.
//! Tous les tirages sont seedés (reproductibles).

mod common;

use common::Rng;
use vq_wire::rs::{self, RsCodec, RsError};
use vq_wire::{BulkV2, PacketType, PacketV1, WireError};

fn random_codeword(codec: &RsCodec, rng: &mut Rng) -> Vec<u8> {
    let mut msg = vec![0u8; codec.k()];
    rng.fill(&mut msg);
    codec.encode(&msg)
}

/// Applique `errors` erreurs (valeur toujours modifiée) et `erasures` effacements (valeur
/// quelconque, éventuellement inchangée) à des positions toutes distinctes.
fn corrupt(word: &mut [u8], rng: &mut Rng, errors: usize, erasures: usize) -> Vec<usize> {
    let positions = rng.distinct_positions(word.len(), errors + erasures);
    for &p in &positions[..errors] {
        word[p] ^= rng.nonzero_byte();
    }
    for &p in &positions[errors..] {
        word[p] = rng.byte();
    }
    positions[errors..].to_vec()
}

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b).filter(|(x, y)| x != y).count()
}

#[test]
fn eighteen_errors_are_corrected() {
    let codec = rs::v1();
    let mut rng = Rng::new(0x7102_0001);
    for _ in 0..2000 {
        let clean = random_codeword(codec, &mut rng);
        let mut word = clean.clone();
        corrupt(&mut word, &mut rng, 18, 0);
        assert_eq!(codec.decode(&mut word, &[]), Ok(18));
        assert_eq!(word, clean);
    }
}

#[test]
fn thirty_six_erasures_are_corrected() {
    let codec = rs::v1();
    let mut rng = Rng::new(0x7102_0002);
    for _ in 0..2000 {
        let clean = random_codeword(codec, &mut rng);
        let mut word = clean.clone();
        let erasures = corrupt(&mut word, &mut rng, 0, 36);
        let damaged = differing(&word, &clean);
        assert_eq!(codec.decode(&mut word, &erasures), Ok(damaged));
        assert_eq!(word, clean);
    }
    // Cas extrême : les 36 positions de parité effacées et mises à zéro.
    let clean = random_codeword(codec, &mut rng);
    let mut word = clean.clone();
    word[60..].fill(0);
    let erasures: Vec<usize> = (60..96).collect();
    assert!(codec.decode(&mut word, &erasures).is_ok());
    assert_eq!(word, clean);
}

#[test]
fn every_mixed_combination_within_capacity_is_corrected() {
    for (codec, trials, seed) in [
        (rs::v1(), 40, 0x7102_0003u64),
        (rs::v2_half(), 12, 0x7102_0004),
    ] {
        let nsym = codec.parity_len();
        let mut rng = Rng::new(seed);
        for errors in 0..=nsym / 2 {
            for erasures in 0..=nsym - 2 * errors {
                for _ in 0..trials {
                    let clean = random_codeword(codec, &mut rng);
                    let mut word = clean.clone();
                    let list = corrupt(&mut word, &mut rng, errors, erasures);
                    let damaged = differing(&word, &clean);
                    assert_eq!(
                        codec.decode(&mut word, &list),
                        Ok(damaged),
                        "RS({},{}) {errors} erreurs + {erasures} effacements",
                        codec.n(),
                        codec.k()
                    );
                    assert_eq!(word, clean);
                }
            }
        }
    }
}

#[test]
fn ten_errors_plus_sixteen_erasures_on_a_packet() {
    let mut rng = Rng::new(0x7102_0005);
    for _ in 0..500 {
        let packet = PacketV1::data(
            rng.bytes(),
            rng.below(1000) as u32,
            rng.below(1 << 24) as u32,
            rng.below(8) as u8,
            rng.bytes(),
        )
        .expect("valide");
        let mut wire = packet.to_wire();
        let erasures = corrupt(&mut wire, &mut rng, 10, 16);
        let (decoded, corrected) = PacketV1::from_wire(&wire, &erasures).expect("dans la capacité");
        assert_eq!(decoded, packet);
        assert!((10..=26).contains(&corrected));
    }
}

#[test]
fn beyond_capacity_never_yields_a_wrong_packet() {
    let mut rng = Rng::new(0x7102_0006);
    let codec = rs::v1();
    let (mut trials, mut accepted, mut rs_failures, mut rs_miscorrections, mut crc_rejections) =
        (0, 0, 0, 0, 0);
    for errors in 19..=40usize {
        for _ in 0..400 {
            trials += 1;
            let packet = PacketV1::data(
                rng.bytes(),
                rng.below(1 << 20) as u32,
                rng.below(1 << 24) as u32,
                rng.below(8) as u8,
                rng.bytes(),
            )
            .expect("valide");
            let clean = packet.to_wire();
            let mut wire = clean;
            corrupt(&mut wire, &mut rng, errors, 0);

            // Niveau RS : succès éventuel = mot valide à distance <= 18 du mot reçu.
            let mut word = wire;
            match codec.decode(&mut word, &[]) {
                Ok(changed) => {
                    assert!(codec.is_codeword(&word));
                    assert!(changed <= 18 && differing(&word, &wire) == changed);
                    assert_ne!(
                        word, clean,
                        "{errors} erreurs > 18 ne peuvent pas revenir au mot émis"
                    );
                    rs_miscorrections += 1;
                }
                Err(e) => {
                    assert_eq!(e, RsError::Uncorrectable);
                    assert_eq!(word, wire, "un échec ne modifie pas le tampon");
                    rs_failures += 1;
                }
            }

            // Niveau paquet : seul un paquet au CRC valide peut sortir, et ce serait le bon.
            match PacketV1::from_wire(&wire, &[]) {
                Ok((p, _)) => {
                    assert_eq!(p, packet);
                    accepted += 1;
                }
                Err(WireError::Rs(_)) => {}
                Err(_) => crc_rejections += 1,
            }
        }
    }
    println!(
        "au-delà de la capacité : {trials} tirages, {rs_failures} échecs RS, {rs_miscorrections} mauvaises corrections RS, \
         {crc_rejections} rejets après RS (CRC/champs), {accepted} paquets acceptés"
    );
    assert_eq!(accepted, 0);
    assert_eq!(rs_failures + rs_miscorrections, trials);
}

/// Les mauvaises corrections RS(96,60) sont trop rares pour être observées par tirage aléatoire
/// (aucune sur 8800 tirages ci-dessus) : on les provoque. Le mot reçu est placé à distance <= 18
/// d'un AUTRE mot de code dont le message est arbitraire ; RS « réussit » vers ce mot, et c'est
/// le CRC qui doit refuser le paquet.
#[test]
fn forced_rs_miscorrection_is_caught_by_crc() {
    let mut rng = Rng::new(0x7102_000b);
    let codec = rs::v1();
    let mut crc_rejections = 0;
    for _ in 0..5000 {
        let mut foreign = [0u8; 60];
        rng.fill(&mut foreign);
        foreign[0..3].copy_from_slice(&[b'V', b'Q', 1]);
        let mut wire = [0u8; 96];
        wire.copy_from_slice(&codec.encode(&foreign));
        let errors = rng.below(19);
        corrupt(&mut wire, &mut rng, errors, 0);
        match PacketV1::from_wire(&wire, &[]) {
            Err(WireError::Crc { .. }) => crc_rejections += 1,
            Err(e) => panic!("rejet inattendu : {e}"),
            Ok((p, _)) => panic!("paquet accepté avec un CRC aléatoire : {p:?}"),
        }
    }
    assert_eq!(crc_rejections, 5000);
}

#[test]
fn beyond_capacity_with_erasures_is_rejected_or_valid() {
    let mut rng = Rng::new(0x7102_0007);
    let codec = rs::v1();
    for _ in 0..3000 {
        let clean = random_codeword(codec, &mut rng);
        let erasures = rng.below(37);
        // 2e + v > 36 : au moins une erreur de trop.
        let min_errors = (36 - erasures) / 2 + 1;
        let errors = min_errors + rng.below(8);
        if errors + erasures > 96 {
            continue;
        }
        let mut word = clean.clone();
        let list = corrupt(&mut word, &mut rng, errors, erasures);
        let received = word.clone();
        match codec.decode(&mut word, &list) {
            Ok(_) => {
                assert!(codec.is_codeword(&word));
                let outside = (0..96)
                    .filter(|p| !list.contains(p) && word[*p] != received[*p])
                    .count();
                assert!(
                    2 * outside + erasures <= 36,
                    "solution hors du rayon de décodage"
                );
            }
            Err(_) => assert_eq!(word, received),
        }
    }
}

#[test]
fn erasure_lists_are_validated() {
    let codec = rs::v1();
    let mut rng = Rng::new(0x7102_0008);
    let clean = random_codeword(codec, &mut rng);

    let mut word = clean.clone();
    word[5] ^= 0x40;
    let snapshot = word.clone();
    assert_eq!(
        codec.decode(&mut word, &[96]),
        Err(RsError::ErasureOutOfRange {
            position: 96,
            n: 96
        })
    );
    assert_eq!(
        codec.decode(&mut word, &[usize::MAX]),
        Err(RsError::ErasureOutOfRange {
            position: usize::MAX,
            n: 96
        })
    );
    assert_eq!(word, snapshot);

    let too_many: Vec<usize> = (0..37).collect();
    assert_eq!(
        codec.decode(&mut word, &too_many),
        Err(RsError::TooManyErasures { count: 37, max: 36 })
    );
    assert_eq!(word, snapshot);

    // Doublons fusionnés : 36 positions distinctes répétées restent dans la capacité.
    let mut dup: Vec<usize> = (0..36).collect();
    dup.extend(0..36);
    assert_eq!(codec.decode(&mut word, &dup), Ok(1));
    assert_eq!(word, clean);

    // Effacements déclarés sur un mot intact : rien à corriger.
    let mut intact = clean.clone();
    assert_eq!(codec.decode(&mut intact, &[1, 2, 3]), Ok(0));
    assert_eq!(intact, clean);
}

#[test]
fn bulk_v2_corrects_each_half_independently() {
    let mut rng = Rng::new(0x7102_0009);
    for round in 0..300 {
        let packet = BulkV2::data(
            rng.bytes(),
            rng.below(1 << 30) as u32,
            rng.below(1 << 24) as u32,
            rng.bytes(),
        )
        .expect("valide");
        let clean = packet.to_wire();
        let mut wire = clean;
        // Moitié 1 : 24 erreurs ; moitié 2 : 48 effacements (ou l'inverse un tour sur deux).
        let (errs, erased) = if round % 2 == 0 { (0, 192) } else { (192, 0) };
        for p in rng.distinct_positions(192, 24) {
            wire[errs + p] ^= rng.nonzero_byte();
        }
        let erasures: Vec<usize> = rng
            .distinct_positions(192, 48)
            .into_iter()
            .map(|p| erased + p)
            .collect();
        for &p in &erasures {
            wire[p] = rng.byte();
        }
        let (decoded, _) =
            BulkV2::from_wire(&wire, &erasures).expect("dans la capacité de chaque moitié");
        assert_eq!(decoded, packet);

        // 25 erreurs dans une moitié : jamais de paquet faux.
        let mut bad = clean;
        for p in rng.distinct_positions(192, 25) {
            bad[p] ^= rng.nonzero_byte();
        }
        if let Ok((p, _)) = BulkV2::from_wire(&bad, &[]) {
            assert_eq!(p, packet);
        }
    }
    let idle = BulkV2::idle([3; 8]);
    assert_eq!(idle.ptype, PacketType::Idle);
    assert!(matches!(
        BulkV2::from_wire(&idle.to_wire(), &[384]),
        Err(WireError::Rs(RsError::ErasureOutOfRange {
            position: 384,
            n: 384
        }))
    ));
}

#[test]
fn other_code_sizes_reach_their_capacity() {
    let mut rng = Rng::new(0x7102_000a);
    for (n, k) in [(255, 223), (255, 1), (10, 2), (2, 1), (64, 63), (200, 100)] {
        let codec = RsCodec::new(n, k).expect("paramètres valides");
        let nsym = n - k;
        for _ in 0..30 {
            let errors = rng.below(nsym / 2 + 1);
            let erasures = rng.below(nsym - 2 * errors + 1);
            let clean = random_codeword(&codec, &mut rng);
            let mut word = clean.clone();
            let list = corrupt(&mut word, &mut rng, errors, erasures);
            assert!(
                codec.decode(&mut word, &list).is_ok(),
                "RS({n},{k}) {errors}e+{erasures}v"
            );
            assert_eq!(word, clean);
        }
    }
}
