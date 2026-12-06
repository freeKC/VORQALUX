//! Bloc complet : aller-retour pour chaque code, brouillage, CRC, entrées dégénérées, longueurs
//! invalides, lots, propriétés sur des charges utiles pseudo-aléatoires.

use vq_softfec::awgn::{biawgn_sigma_limit, word_llr};
use vq_softfec::block::scramble_bit;
use vq_softfec::prng::SplitMix;
use vq_softfec::{
    quantize_llr, standard_codes, BlockBatchScratch, BlockCodec, BlockScratch, DecodeError,
    LdpcCode, BATCH, LLR_SCALE,
};

/// LLR sûrs (± 32 = ± 4 népères) des bits émis.
fn sure(bits: &[u8]) -> Vec<i8> {
    bits.iter()
        .map(|&t| if t == 0 { 32 } else { -32 })
        .collect()
}

fn payload(rng: &mut SplitMix, len: usize) -> Vec<u8> {
    (0..len).map(|_| rng.next_u64() as u8).collect()
}

#[test]
fn noiseless_round_trip_for_every_code_and_capacities() {
    let expected = [59, 80, 122, 164, 185, 206, 500, 668, 1004, 1340, 1508, 1676];
    let mut rng = SplitMix::new(1);
    for (code, &cap) in standard_codes().into_iter().zip(&expected) {
        let codec = BlockCodec::new(code).unwrap();
        assert_eq!(codec.payload_len(), cap, "{}", codec.code().name());
        let mut s = BlockScratch::for_codec(&codec);
        for _ in 0..2 {
            let p = payload(&mut rng, cap);
            let seed = rng.next_u64();
            let bits = codec.encode(&p, seed).unwrap();
            assert_eq!(bits.len(), codec.coded_bits());
            assert!(bits.iter().all(|&b| b <= 1));
            let mut out = vec![0u8; cap];
            let r = codec
                .decode_into(&sure(&bits), seed, &mut s, &mut out)
                .unwrap();
            assert_eq!(out, p);
            assert_eq!(r.iterations, 0, "mot sans bruit : déjà un mot de code");
            // Le mot débrouillé est un mot de code dont l'information porte la charge et le CRC.
            assert!(codec.code().is_codeword(s.hard()));
        }
    }
}

#[test]
fn noisy_round_trip_and_batches_equal_single_decoding() {
    let mut rng = SplitMix::new(2);
    for (n, a, b) in [(2016, 1, 2), (2016, 5, 6), (16128, 3, 4)] {
        let codec = BlockCodec::new(LdpcCode::standard(n, a, b).unwrap()).unwrap();
        let p = codec.payload_len();
        let sigma = 0.80 * biawgn_sigma_limit(codec.code().rate());
        let count = 21;
        let mut llrs = Vec::new();
        let mut seeds = Vec::new();
        let mut payloads = Vec::new();
        let mut v = Vec::new();
        for blk in 0..count {
            let pl = payload(&mut rng, p);
            let seed = rng.next_u64();
            let bits = codec.encode(&pl, seed).unwrap();
            // Un bloc sur 7 est gravement bruité (échec attendu), un sur 11 effacé.
            let s = if blk % 7 == 3 {
                1.3 * sigma / 0.8
            } else {
                sigma
            };
            word_llr(s, &bits, 5, blk as u64, &mut v);
            let mut q: Vec<i8> = v.iter().map(|&x| quantize_llr(x, LLR_SCALE)).collect();
            if blk % 11 == 5 {
                q.iter_mut().for_each(|x| *x = 0);
            }
            llrs.push(q);
            seeds.push(seed);
            payloads.push(pl);
        }
        let mut s = BlockScratch::for_codec(&codec);
        let single: Vec<Result<Vec<u8>, DecodeError>> = llrs
            .iter()
            .zip(&seeds)
            .map(|(l, &sd)| codec.decode(l, sd, &mut s))
            .collect();
        let mut ok = 0;
        for (r, pl) in single.iter().zip(&payloads) {
            match r {
                Ok(x) => {
                    assert_eq!(x, pl, "charge utile fausse rendue");
                    ok += 1;
                }
                Err(e) => assert!(
                    matches!(e, DecodeError::NotConverged { .. } | DecodeError::Erased),
                    "{e:?}"
                ),
            }
        }
        assert!(ok >= 15, "{} : {ok} / {count}", codec.code().name());
        // Lots de BATCH blocs : mêmes issues, mêmes charges utiles.
        let mut bs = BlockBatchScratch::for_codec(&codec);
        for (c, chunk) in llrs.chunks(BATCH).enumerate() {
            let refs: Vec<&[i8]> = chunk.iter().map(Vec::as_slice).collect();
            let sd = &seeds[c * BATCH..c * BATCH + chunk.len()];
            let mut out = vec![0u8; chunk.len() * p];
            let mut res = vec![Err(DecodeError::Erased); chunk.len()];
            codec
                .decode_batch_into(&refs, sd, &mut bs, &mut out, &mut res)
                .unwrap();
            for (j, r) in res.iter().enumerate() {
                let i = c * BATCH + j;
                match (&single[i], r) {
                    (Ok(x), Ok(_)) => assert_eq!(&out[j * p..(j + 1) * p], &x[..]),
                    (Err(a), Err(b)) => assert_eq!(a, b),
                    (a, b) => panic!("bloc {i} : seul {a:?}, en lot {b:?}"),
                }
            }
        }
    }
}

#[test]
fn scrambling_hides_constant_content() {
    let codec = BlockCodec::new(LdpcCode::standard(2016, 1, 2).unwrap()).unwrap();
    let zeros = vec![0u8; codec.payload_len()];
    let a = codec.encode(&zeros, 1).unwrap();
    let b = codec.encode(&zeros, 2).unwrap();
    let ones_a = a.iter().filter(|&&x| x == 1).count();
    // Contenu constant : bits émis équilibrés (≈ 1 008 uns sur 2 016) et différents d'une
    // graine à l'autre.
    assert!((900..1116).contains(&ones_a), "{ones_a}");
    let diff = a.iter().zip(&b).filter(|(x, y)| x != y).count();
    assert!((900..1116).contains(&diff), "{diff}");
    // Débrouillés par la suite normative, les bits émis forment un mot de code.
    let c: Vec<u8> = a
        .iter()
        .enumerate()
        .map(|(i, &t)| t ^ scramble_bit(1, i))
        .collect();
    assert!(codec.code().is_codeword(&c));
    assert!(!codec.code().is_codeword(&a));
}

#[test]
fn wrong_seed_or_degenerate_input_never_returns_a_payload() {
    let mut rng = SplitMix::new(3);
    for (n, a, b) in [(2016, 1, 4), (2016, 1, 2), (2016, 5, 6), (16128, 1, 2)] {
        let codec = BlockCodec::new(LdpcCode::standard(n, a, b).unwrap()).unwrap();
        let mut s = BlockScratch::for_codec(&codec);
        let p = payload(&mut rng, codec.payload_len());
        let seed = rng.next_u64();
        let bits = codec.encode(&p, seed).unwrap();
        // Mauvaise graine de brouillage (mauvaise identité de bloc) : le mot débrouillé avec la
        // mauvaise suite ressemble à du bruit pour le décodeur, qui ne converge pas ; c'est la
        // non-convergence qui rejette, le CRC n'est qu'un dernier recours (ADR 0011).
        for wrong in [
            seed ^ 1,
            seed.wrapping_add(1),
            0,
            u64::MAX,
            vq_softfec::block::SCRAMBLE_DOMAIN,
        ] {
            assert!(
                matches!(
                    codec.decode(&sure(&bits), wrong, &mut s),
                    Err(DecodeError::NotConverged { .. })
                ),
                "{} graine {wrong:#x}",
                codec.code().name()
            );
        }
        // Tout effacé : refusé avant décodage.
        assert_eq!(
            codec.decode(&vec![0i8; n], seed, &mut s),
            Err(DecodeError::Erased)
        );
        // Tout saturé faux, tout à +127, tout à −128.
        let wrong: Vec<i8> = bits
            .iter()
            .map(|&t| if t == 0 { -127 } else { 127 })
            .collect();
        for l in [wrong, vec![127i8; n], vec![-128i8; n]] {
            assert!(codec.decode(&l, seed, &mut s).is_err());
        }
        // Moitié effacée (alternée, première, seconde) : jamais une charge fausse.
        let sl = sure(&bits);
        for half in 0..3 {
            let l: Vec<i8> = sl
                .iter()
                .enumerate()
                .map(|(i, &x)| {
                    let erased = match half {
                        0 => i % 2 == 0,
                        1 => i < n / 2,
                        _ => i >= n / 2,
                    };
                    if erased {
                        0
                    } else {
                        x
                    }
                })
                .collect();
            if let Ok(x) = codec.decode(&l, seed, &mut s) {
                assert_eq!(x, p);
            }
        }
    }
    // Rendement 1/4, une position sur deux effacée : le code la récupère.
    let codec = BlockCodec::new(LdpcCode::standard(2016, 1, 4).unwrap()).unwrap();
    let mut s = BlockScratch::for_codec(&codec);
    let p = payload(&mut rng, codec.payload_len());
    let bits = codec.encode(&p, 77).unwrap();
    let l: Vec<i8> = sure(&bits)
        .iter()
        .enumerate()
        .map(|(i, &x)| if i % 2 == 0 { 0 } else { x })
        .collect();
    assert_eq!(codec.decode(&l, 77, &mut s).unwrap(), p);
}

#[test]
fn invalid_lengths_are_errors_not_panics() {
    let codec = BlockCodec::new(LdpcCode::standard(2016, 2, 3).unwrap()).unwrap();
    let p = codec.payload_len();
    let mut s = BlockScratch::default();
    assert!(matches!(
        codec.encode(&vec![0u8; p + 1], 0),
        Err(vq_softfec::EncodeError::InvalidLength { .. })
    ));
    assert!(codec.encode(&[], 0).is_err());
    assert!(codec.encode_into(&vec![0u8; p], 0, &mut [0u8; 10]).is_err());
    for len in [0usize, 1, 2015, 2017, 4032] {
        assert!(matches!(
            codec.decode(&vec![5i8; len], 0, &mut s),
            Err(DecodeError::InvalidLength { .. })
        ));
    }
    let bits = codec.encode(&vec![9u8; p], 4).unwrap();
    let mut short = vec![0u8; p - 1];
    assert!(codec
        .decode_into(&sure(&bits), 4, &mut s, &mut short)
        .is_err());
    // Scratch vide (non dimensionné) : redimensionné, puis décodage normal.
    assert_eq!(codec.decode(&sure(&bits), 4, &mut s).unwrap(), vec![9u8; p]);
    // Lots : nombres incohérents → erreur globale ; bloc de mauvaise longueur → erreur locale.
    let mut bs = BlockBatchScratch::default();
    let good = sure(&bits);
    let bad = [1i8; 7];
    let mut out = vec![0u8; 2 * p];
    let mut res = vec![Err(DecodeError::Erased); 2];
    assert!(codec
        .decode_batch_into(&[&good[..], &bad[..]], &[4], &mut bs, &mut out, &mut res)
        .is_err());
    assert!(codec
        .decode_batch_into(
            &[&good[..], &bad[..]],
            &[4, 4],
            &mut bs,
            &mut out[..p],
            &mut res
        )
        .is_err());
    codec
        .decode_batch_into(&[&good[..], &bad[..]], &[4, 4], &mut bs, &mut out, &mut res)
        .unwrap();
    assert!(res[0].is_ok());
    assert_eq!(&out[..p], &vec![9u8; p][..]);
    assert!(matches!(res[1], Err(DecodeError::InvalidLength { .. })));
    let many: Vec<&[i8]> = (0..BATCH + 1).map(|_| &good[..]).collect();
    let mut out = vec![0u8; (BATCH + 1) * p];
    let mut res = vec![Err(DecodeError::Erased); BATCH + 1];
    assert!(codec
        .decode_batch_into(&many, &[4; BATCH + 1], &mut bs, &mut out, &mut res)
        .is_err());
    // Codes sans octet de charge utile ou à k non multiple de 8 : refusés.
    assert!(BlockCodec::new(LdpcCode::ira(120, 32, &[(3, 1)], 1).unwrap()).is_none());
    assert!(BlockCodec::new(LdpcCode::ira(120, 40, &[(3, 1)], 1).unwrap()).is_some());
    assert!(BlockCodec::new(LdpcCode::ira(608, 304, &[(3, 1)], 1).unwrap()).is_some());
    assert!(BlockCodec::new(LdpcCode::ira(603, 301, &[(3, 1)], 1).unwrap()).is_none());
}

#[test]
fn pseudo_random_payloads_survive_moderate_noise() {
    // Propriété : pour des charges et graines pseudo-aléatoires, à 0,75 × limite de Shannon
    // (bien au-dessus du seuil de chaque code), tout bloc décodé est exact et presque tous le
    // sont.
    let mut rng = SplitMix::new(4);
    let mut v = Vec::new();
    for code in standard_codes().into_iter().filter(|c| c.n() == 2016) {
        let codec = BlockCodec::new(code).unwrap();
        let mut s = BlockScratch::for_codec(&codec);
        let sigma = 0.75 * biawgn_sigma_limit(codec.code().rate());
        let mut ok = 0;
        for blk in 0..24 {
            let p = payload(&mut rng, codec.payload_len());
            let seed = rng.next_u64();
            let bits = codec.encode(&p, seed).unwrap();
            word_llr(sigma, &bits, 6, blk, &mut v);
            let q: Vec<i8> = v.iter().map(|&x| quantize_llr(x, LLR_SCALE)).collect();
            if let Ok(x) = codec.decode(&q, seed, &mut s) {
                assert_eq!(x, p);
                ok += 1;
            }
        }
        assert!(ok >= 23, "{} : {ok} / 24", codec.code().name());
    }
}

/// Codes FF1 à charge alignée (ADR 0012 D4, lot L3) : capacité `8 + 256·m`, aller-retour sans
/// bruit (CRC32C, brouillage), lots de 16 identiques au décodage seul sous bruit, mauvaise
/// graine (mauvaise identité de bloc) jamais rendue, contenu constant brouillé.
#[test]
fn ff1_aligned_codes_through_the_block_codec() {
    let mut rng = SplitMix::new(0xF1);
    let mut v = Vec::new();
    // Codes décidés 0 à 3 (3 depuis le 2026-12-03) puis codes EXPÉRIMENTAUX 4 à 6.
    let set = vq_softfec::Ff1CodeSet::WithExperimental;
    for (id, code) in vq_softfec::ff1_codes_in(set).into_iter().enumerate() {
        let m = set.symbols_per_block(id as u8).unwrap();
        let codec = BlockCodec::new(code).unwrap();
        let p = codec.payload_len();
        assert_eq!(p, 8 + 256 * m, "{}", codec.code().name());
        let mut s = BlockScratch::for_codec(&codec);
        // Sans bruit : charge rendue, mot débrouillé = mot de code, CRC en fin d'information.
        let pl = payload(&mut rng, p);
        let seed = rng.next_u64();
        let bits = codec.encode(&pl, seed).unwrap();
        assert_eq!(codec.decode(&sure(&bits), seed, &mut s).unwrap(), pl);
        assert!(codec.code().is_codeword(s.hard()));
        let crc = vq_wire::crc32c(&pl).to_be_bytes();
        let info: Vec<u8> = s.hard()[..codec.code().k()]
            .chunks(8)
            .map(|b| b.iter().fold(0u8, |a, &x| (a << 1) | x))
            .collect();
        assert_eq!(&info[p..], &crc[..]);
        // Mauvaise graine : non-convergence, jamais une charge.
        for wrong in [seed ^ 1, seed.wrapping_add(1 << 16)] {
            assert!(matches!(
                codec.decode(&sure(&bits), wrong, &mut s),
                Err(DecodeError::NotConverged { .. })
            ));
        }
        // Contenu constant : bits émis équilibrés.
        let zeros = codec.encode(&vec![0u8; p], 9).unwrap();
        let ones = zeros.iter().filter(|&&x| x == 1).count();
        let n = codec.coded_bits();
        assert!(ones > n * 47 / 100 && ones < n * 53 / 100, "{ones} / {n}");
        // Sous bruit (0,85 × limite de Shannon) : lots de 16 = décodages seuls, charges exactes.
        let sigma = 0.85 * biawgn_sigma_limit(codec.code().rate());
        let (mut llrs, mut seeds, mut pls) = (Vec::new(), Vec::new(), Vec::new());
        for blk in 0..BATCH as u64 {
            let pl = payload(&mut rng, p);
            let sd = rng.next_u64();
            word_llr(sigma, &codec.encode(&pl, sd).unwrap(), 0xF1F1, blk, &mut v);
            llrs.push(
                v.iter()
                    .map(|&x| quantize_llr(x, LLR_SCALE))
                    .collect::<Vec<i8>>(),
            );
            seeds.push(sd);
            pls.push(pl);
        }
        let refs: Vec<&[i8]> = llrs.iter().map(Vec::as_slice).collect();
        let mut bs = BlockBatchScratch::for_codec(&codec);
        let mut out = vec![0u8; BATCH * p];
        let mut res = vec![Err(DecodeError::Erased); BATCH];
        codec
            .decode_batch_into(&refs, &seeds, &mut bs, &mut out, &mut res)
            .unwrap();
        let mut ok = 0;
        for j in 0..BATCH {
            let single = codec.decode(&llrs[j], seeds[j], &mut s);
            match (&single, &res[j]) {
                (Ok(x), Ok(_)) => {
                    assert_eq!(x, &pls[j]);
                    assert_eq!(&out[j * p..(j + 1) * p], &x[..]);
                    ok += 1;
                }
                (Err(a), Err(b)) => assert_eq!(a, b),
                (a, b) => panic!("bloc {j} : seul {a:?}, en lot {b:?}"),
            }
        }
        assert!(ok >= 15, "{} : {ok} / {BATCH}", codec.code().name());
    }
}
