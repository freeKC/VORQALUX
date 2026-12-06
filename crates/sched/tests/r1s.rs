//! R1-S (EXPÉRIMENTAL) : dérivation (a, c) comparée à l'oracle Python indépendant
//! `tests/oracle/r1s_vectors.py`, et bijectivité de chaque tour.
//!
//! Vecteurs régénérables par : `python -I crates/sched/tests/oracle/r1s_vectors.py`.

use vq_sched::{r1s_affine_params, Geometry, Lane, PacketSpec, R1sAffinePolicy, SchedulePolicy};

/// (C, tour, voie, a, c) produits par l'oracle Python pour manifest_id = 00 01 .. 1f.
const VECTORS: &[(u32, u64, usize, u32, u32)] = &[
    (1, 0, 0, 1, 0),
    (1, 0, 1, 1, 0),
    (1, 0, 2, 1, 0),
    (1, 0, 3, 1, 0),
    (1, 1, 0, 1, 0),
    (1, 1, 1, 1, 0),
    (1, 1, 2, 1, 0),
    (1, 1, 3, 1, 0),
    (1, 7, 0, 1, 0),
    (1, 7, 1, 1, 0),
    (1, 7, 2, 1, 0),
    (1, 7, 3, 1, 0),
    (1, 1099511627779, 0, 1, 0),
    (1, 1099511627779, 1, 1, 0),
    (1, 1099511627779, 2, 1, 0),
    (1, 1099511627779, 3, 1, 0),
    (2, 0, 0, 1, 0),
    (2, 0, 1, 1, 1),
    (2, 0, 2, 1, 1),
    (2, 0, 3, 1, 1),
    (2, 1, 0, 1, 0),
    (2, 1, 1, 1, 1),
    (2, 1, 2, 1, 1),
    (2, 1, 3, 1, 1),
    (2, 7, 0, 1, 1),
    (2, 7, 1, 1, 1),
    (2, 7, 2, 1, 1),
    (2, 7, 3, 1, 1),
    (2, 1099511627779, 0, 1, 0),
    (2, 1099511627779, 1, 1, 1),
    (2, 1099511627779, 2, 1, 1),
    (2, 1099511627779, 3, 1, 0),
    (5, 0, 0, 3, 4),
    (5, 0, 1, 3, 4),
    (5, 0, 2, 1, 4),
    (5, 0, 3, 1, 0),
    (5, 1, 0, 1, 0),
    (5, 1, 1, 2, 3),
    (5, 1, 2, 2, 2),
    (5, 1, 3, 3, 4),
    (5, 7, 0, 1, 4),
    (5, 7, 1, 2, 4),
    (5, 7, 2, 4, 0),
    (5, 7, 3, 4, 2),
    (5, 1099511627779, 0, 1, 2),
    (5, 1099511627779, 1, 4, 0),
    (5, 1099511627779, 2, 3, 0),
    (5, 1099511627779, 3, 3, 4),
    (12, 0, 0, 5, 3),
    (12, 0, 1, 5, 3),
    (12, 0, 2, 7, 3),
    (12, 0, 3, 5, 11),
    (12, 1, 0, 11, 8),
    (12, 1, 1, 11, 3),
    (12, 1, 2, 7, 8),
    (12, 1, 3, 5, 5),
    (12, 7, 0, 7, 5),
    (12, 7, 1, 1, 8),
    (12, 7, 2, 7, 3),
    (12, 7, 3, 7, 8),
    (12, 1099511627779, 0, 1, 2),
    (12, 1099511627779, 1, 11, 11),
    (12, 1099511627779, 2, 5, 11),
    (12, 1099511627779, 3, 5, 4),
    (1024, 0, 0, 19, 314),
    (1024, 0, 1, 713, 435),
    (1024, 0, 2, 259, 839),
    (1024, 0, 3, 61, 367),
    (1024, 1, 0, 491, 516),
    (1024, 1, 1, 1019, 575),
    (1024, 1, 2, 679, 715),
    (1024, 1, 3, 405, 37),
    (1024, 7, 0, 219, 965),
    (1024, 7, 1, 193, 745),
    (1024, 7, 2, 887, 143),
    (1024, 7, 3, 309, 855),
    (1024, 1099511627779, 0, 285, 400),
    (1024, 1099511627779, 1, 275, 655),
    (1024, 1099511627779, 2, 999, 905),
    (1024, 1099511627779, 3, 265, 180),
    (40960, 0, 0, 15379, 5434),
    (40960, 0, 1, 40649, 35251),
    (40960, 0, 2, 39171, 5959),
    (40960, 0, 3, 6511, 21470),
    (40960, 1, 0, 22181, 32927),
    (40960, 1, 1, 23547, 12863),
    (40960, 1, 2, 28327, 39627),
    (40960, 1, 3, 33173, 13349),
    (40960, 7, 0, 26843, 31685),
    (40960, 7, 1, 17601, 31465),
    (40960, 7, 2, 31179, 20300),
    (40960, 7, 3, 309, 14167),
    (40960, 1099511627779, 0, 19741, 8592),
    (40960, 1099511627779, 1, 1679, 1835),
    (40960, 1099511627779, 2, 37863, 36745),
    (40960, 1099511627779, 3, 15989, 22187),
    (4294967294, 0, 0, 141650765, 1217154240),
    (4294967294, 0, 1, 1012724335, 3248105867),
    (4294967294, 0, 2, 2136243121, 3207549381),
    (4294967294, 0, 3, 799500637, 2219009277),
    (4294967294, 1, 0, 1128312989, 610235992),
    (4294967294, 1, 1, 771639831, 2955952469),
    (4294967294, 1, 2, 3148282879, 1128769811),
    (4294967294, 1, 3, 3769761943, 2792553219),
    (4294967294, 7, 0, 1553450889, 2079820167),
    (4294967294, 7, 1, 116538297, 3069139587),
    (4294967294, 7, 2, 786439277, 1566645677),
    (4294967294, 7, 3, 644397807, 2646705501),
    (4294967294, 1099511627779, 0, 1511635689, 1210635466),
    (4294967294, 1099511627779, 1, 2914610321, 10041213),
    (4294967294, 1099511627779, 2, 2051921327, 254222503),
    (4294967294, 1099511627779, 3, 1469875095, 1324991190),
];

#[test]
fn r1s_params_match_python_oracle() {
    let mid: [u8; 32] = std::array::from_fn(|i| i as u8);
    for &(c, round, lane, a, b) in VECTORS {
        let lane = Lane::from_index(lane).unwrap();
        assert_eq!(
            r1s_affine_params(&mid, round, lane, c),
            (a, b),
            "C={c} tour={round} voie={lane:?}"
        );
    }
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

#[test]
fn r1s_params_are_units_and_in_range() {
    let mid = [0x5au8; 32];
    for c in [1u32, 2, 3, 4, 6, 30, 210, 1 << 20, 0xffff_fffe] {
        for round in 0..20u64 {
            for lane in Lane::ALL {
                let (a, b) = r1s_affine_params(&mid, round, lane, c);
                if c == 1 {
                    assert_eq!((a, b), (1, 0));
                    continue;
                }
                assert!(a < c && b < c);
                assert_eq!(gcd(u64::from(a), u64::from(c)), 1);
            }
        }
    }
}

/// Chaque tour de chaque voie est une bijection des C blocs, avec K sources puis R
/// réparations par visite comme en P0 ; les tours successifs changent d'ordre.
#[test]
fn r1s_each_round_is_a_bijection() {
    let mid = [7u8; 32];
    for c in [1u32, 2, 5, 13, 16] {
        let geom = Geometry::new(c, 3).unwrap(); // K=3, R=1
        let mut p = R1sAffinePolicy::new(geom, mid);
        assert!(!p.is_reference_p0());
        for lane in Lane::ALL {
            let mut orders = Vec::new();
            for round in 0..4u64 {
                let mut blocks = Vec::new();
                let mut data = 0;
                while data < c as usize * 4 * 8 {
                    if let PacketSpec::Data { block, esi, frag } = p.next(lane) {
                        if esi == 0 && frag == 0 {
                            blocks.push(block);
                        }
                        data += 1;
                    }
                }
                let (a, b) = r1s_affine_params(&mid, round, lane, c);
                let expected: Vec<u32> = (0..c)
                    .map(|i| ((u64::from(a) * u64::from(i) + u64::from(b)) % u64::from(c)) as u32)
                    .collect();
                assert_eq!(blocks, expected, "C={c} voie={lane:?} tour={round}");
                let mut sorted = blocks.clone();
                sorted.sort_unstable();
                assert_eq!(sorted, (0..c).collect::<Vec<_>>());
                orders.push(blocks);
            }
            if c >= 5 {
                assert!(orders.windows(2).any(|w| w[0] != w[1]), "ordre figé, C={c}");
            }
        }
    }
}

#[test]
fn r1s_state_roundtrip_recomputes_permutation() {
    let geom = Geometry::new(11, 5).unwrap();
    let mut a = R1sAffinePolicy::new(geom, [3; 32]);
    for i in 0..5000 {
        a.next(Lane::ALL[i % 4]);
    }
    let saved = a.save_state();
    let mut b = R1sAffinePolicy::new(geom, [3; 32]);
    b.restore_state(&saved).unwrap();
    for i in 0..5000 {
        let lane = Lane::ALL[(i * 7) % 4];
        assert_eq!(a.next(lane), b.next(lane));
    }
}
