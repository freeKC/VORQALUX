//! Ordre P0 (DOSSIER §7.1) comparé à une énumération directe de la spécification, écrite
//! ici indépendamment de la machine à états de la crate (boucles imbriquées puis
//! intercalage des slots manifeste).

use std::collections::{HashMap, HashSet};

use vq_sched::{
    Geometry, InterleavedPolicy, Lane, P0Carousel, PacketSpec, SchedError, SchedulePolicy,
    MANIFEST_CYCLE_SLOTS,
};

/// Énumération littérale : `slots` premiers paquets de la voie `lane` pour C blocs de K
/// symboles, avec borne d'ESI `limit` (inclusive).
fn spec_stream(c: u32, k: u32, limit: u32, lane: u32, slots: usize) -> Vec<PacketSpec> {
    let r = k.div_ceil(4);
    // 1. Flux de données : cycles e = 0, 1, … ; retour à e = 0 lorsque la plage de
    //    l'époque suivante dépasserait la borne.
    let mut data: Vec<PacketSpec> = Vec::new();
    let needed = slots; // borne large : il y a moins de slots de données que de slots
    let offset = (u64::from(lane) * u64::from(c) / 4) as u32;
    let mut e: u64 = 0;
    'outer: loop {
        for i in 0..c {
            let block = ((u64::from(offset) + u64::from(i)) % u64::from(c)) as u32;
            let mut esis: Vec<u32> = (0..k).collect();
            for j in 0..r {
                let esi = u64::from(k) + (4 * e + u64::from(lane)) * u64::from(r) + u64::from(j);
                assert!(esi <= u64::from(limit), "énumération : ESI hors borne");
                esis.push(esi as u32);
            }
            for esi in esis {
                for frag in 0..8u8 {
                    data.push(PacketSpec::Data { block, esi, frag });
                }
            }
            if data.len() >= needed {
                break 'outer;
            }
        }
        // Frontière de cycle : plage de e+1 = [K + (4(e+1)+lane)R, … + R - 1].
        let next_last =
            u64::from(k) + (4 * (e + 1) + u64::from(lane)) * u64::from(r) + u64::from(r) - 1;
        e = if next_last > u64::from(limit) {
            0
        } else {
            e + 1
        };
    }
    // 2. Intercalage : slot ≡ 0 mod 16 → fragment floor(slot/16) mod 8 du manifeste.
    let mut out = Vec::with_capacity(slots);
    let mut it = data.into_iter();
    for slot in 0..slots as u64 {
        if slot % 16 == 0 {
            out.push(PacketSpec::Manifest {
                frag: ((slot / 16) % 8) as u8,
            });
        } else {
            out.push(it.next().expect("flux de données assez long"));
        }
    }
    out
}

fn policy_stream(p: &mut dyn SchedulePolicy, lane: Lane, slots: usize) -> Vec<PacketSpec> {
    (0..slots).map(|_| p.next(lane)).collect()
}

/// C = 1, 2, 5, 7 (premier), 13 (premier), 8 et 16 (puissances de deux), K variés.
#[test]
fn p0_matches_spec_enumeration() {
    for &(c, k) in &[
        (1u32, 1u32),
        (1, 5),
        (2, 3),
        (5, 4),
        (5, 9),
        (7, 2),
        (13, 5),
        (8, 6),
        (16, 3),
    ] {
        let geom = Geometry::new(c, k).unwrap();
        let r = k.div_ceil(4);
        // Trois cycles complets + un morceau.
        let slots = ((3 * c * (k + r) * 8) as usize * 16).div_ceil(15) + 37;
        for lane in Lane::ALL {
            let mut p = P0Carousel::new(geom);
            assert!(p.is_reference_p0());
            let got = policy_stream(&mut p, lane, slots);
            let want = spec_stream(c, k, 0xff_ffff, lane.index() as u32, slots);
            assert_eq!(got, want, "C={c} K={k} voie={lane:?}");
        }
    }
}

/// Les voies ont des curseurs indépendants : entrelacer les appels ne change pas le flux
/// de chaque voie.
#[test]
fn lanes_are_independent() {
    let geom = Geometry::new(5, 4).unwrap();
    let mut shared = P0Carousel::new(geom);
    let mut per_lane: Vec<Vec<PacketSpec>> = vec![Vec::new(); 4];
    let pattern = [0usize, 0, 3, 1, 2, 2, 2, 0, 1, 3, 3];
    for i in 0..20_000 {
        let lane = Lane::ALL[pattern[i % pattern.len()]];
        per_lane[lane.index()].push(shared.next(lane));
    }
    for lane in Lane::ALL {
        let n = per_lane[lane.index()].len();
        assert_eq!(
            per_lane[lane.index()],
            spec_stream(5, 4, 0xff_ffff, lane.index() as u32, n)
        );
    }
}

/// Retour à e = 0 avec une borne d'ESI injectée, comparé à l'énumération.
#[test]
fn epoch_wraps_with_injected_limit() {
    // K=8, R=2. Borne 60 : voie 0 tient e ≤ 6 (8+24·2+1=57), voie 3 e ≤ 5 (8+23·2+1=55).
    let (c, k, limit) = (3u32, 8u32, 60u32);
    let geom = Geometry::with_esi_limit(c, k, limit).unwrap();
    let slots = (12 * c * 10 * 8) as usize * 16 / 15;
    for lane in Lane::ALL {
        let mut p = P0Carousel::new(geom);
        let got = policy_stream(&mut p, lane, slots);
        assert_eq!(
            got,
            spec_stream(c, k, limit, lane.index() as u32, slots),
            "voie {lane:?}"
        );
        let max = got
            .iter()
            .filter_map(|s| match s {
                PacketSpec::Data { esi, .. } => Some(*esi),
                _ => None,
            })
            .max()
            .unwrap();
        assert!(max <= limit);
        // Le retour à 0 a bien eu lieu : plus de 7 cycles émis.
        assert!(p.lane_state(lane).cycle > u64::from(geom.max_epoch(lane)) + 1);
    }
    // Avec le K réel le plus grand (d = 32 : K = 1028) la voie D boucle après 16 315 cycles.
    let g = Geometry::new(4, 1028).unwrap();
    assert_eq!(g.repair_count(), 257);
    for lane in Lane::ALL {
        let m = g.max_epoch(lane);
        assert!(g.esi(lane, m, 1028 + 256).unwrap() <= 0xff_ffff);
        assert!(!g.epoch_fits(lane, m + 1));
    }
    // Une borne trop basse pour e = 0 est refusée à la construction.
    assert!(matches!(
        Geometry::with_esi_limit(3, 8, 14),
        Err(SchedError::EsiSpace { .. })
    ));
}

/// ESI de réparation disjoints entre voies et visites (avant retour à 0), aucun ESI > 0xffffff,
/// sources identiques entre voies.
#[test]
fn repair_esis_disjoint_between_lanes_and_visits() {
    let (c, k) = (5u32, 9u32);
    let geom = Geometry::new(c, k).unwrap();
    let mut owner: HashMap<(u32, u32), (Lane, u64)> = HashMap::new();
    let mut sources: Vec<HashSet<(u32, u32)>> = vec![HashSet::new(); 4];
    for lane in Lane::ALL {
        let mut p = P0Carousel::new(geom);
        let slots = (6 * c * 12 * 8) as usize * 16 / 15;
        for _ in 0..slots {
            let cycle = p.lane_state(lane).cycle;
            if let PacketSpec::Data { block, esi, frag } = p.next(lane) {
                assert!(esi <= 0xff_ffff);
                if frag != 0 {
                    continue;
                }
                if esi < k {
                    sources[lane.index()].insert((block, esi));
                    continue;
                }
                let prev = owner.insert((block, esi), (lane, cycle));
                assert!(
                    prev.is_none(),
                    "ESI {esi} du bloc {block} répété : {prev:?} puis {lane:?}/{cycle}"
                );
            }
        }
    }
    for lane in 1..4 {
        assert_eq!(sources[0], sources[lane]);
    }
}

/// Le slot manifeste n'avale aucun fragment de données : la suite des fragments de données
/// est exactement 0..7 répété.
#[test]
fn manifest_slots_never_skip_data() {
    let geom = Geometry::new(3, 5).unwrap();
    let mut p = P0Carousel::new(geom);
    let mut expected_frag = 0u8;
    let mut manifest_frags = Vec::new();
    for slot in 0..10_000u64 {
        match p.next(Lane::V) {
            PacketSpec::Manifest { frag } => {
                assert_eq!(slot % 16, 0);
                manifest_frags.push(frag);
            }
            PacketSpec::Data { frag, .. } => {
                assert_ne!(slot % 16, 0);
                assert_eq!(frag, expected_frag);
                expected_frag = (expected_frag + 1) % 8;
            }
            PacketSpec::Idle => panic!("idle inattendu"),
        }
    }
    for (i, f) in manifest_frags.iter().enumerate() {
        assert_eq!(*f as usize, i % 8);
    }
    assert_eq!(MANIFEST_CYCLE_SLOTS, 128);
}

/// Reprise : l'état sérialisé à un instant quelconque redonne exactement la suite.
#[test]
fn state_roundtrip_resumes_exactly() {
    let geom = Geometry::with_esi_limit(7, 6, 80).unwrap();
    let mut a = P0Carousel::new(geom);
    for i in 0..12_345 {
        a.next(Lane::ALL[(i * 5 + i / 3) % 4]);
    }
    let saved = a.save_state();
    let mut b = P0Carousel::new(geom);
    b.restore_state(&saved).unwrap();
    for lane in Lane::ALL {
        assert_eq!(a.lane_state(lane), b.lane_state(lane));
    }
    for i in 0..50_000 {
        let lane = Lane::ALL[i % 4];
        assert_eq!(a.next(lane), b.next(lane));
    }
    // Paramètres différents : refusé.
    let mut other = P0Carousel::new(Geometry::new(7, 6).unwrap());
    assert!(other.restore_state(&saved).is_err());
}

/// Un état au CRC valide mais aux champs hors domaine est refusé sans panique.
#[test]
fn state_with_valid_crc_but_bad_fields_is_rejected() {
    let geom = Geometry::new(4, 5).unwrap();
    let p = P0Carousel::new(geom);
    let saved = p.save_state();
    // Champs de la voie 0 : en-tête 8+1+4+4+4+4 = 25 octets, puis cycle(8) epoch(4)
    // block_pos(4) symbol(4) frag(1) slot(8).
    let reseal = |mut s: Vec<u8>| {
        let n = s.len() - 4;
        let crc = vq_wire::crc32c(&s[..n]);
        s[n..].copy_from_slice(&crc.to_be_bytes());
        s
    };
    let cases: [(usize, Vec<u8>); 4] = [
        (25 + 8, 0xffff_fff0u32.to_be_bytes().to_vec()), // époque hors domaine
        (25 + 12, 4u32.to_be_bytes().to_vec()),          // position = C
        (25 + 16, 7u32.to_be_bytes().to_vec()),          // rang = K+R
        (25 + 20, vec![8]),                              // fragment 8
    ];
    for (offset, bytes) in cases {
        let mut s = saved.clone();
        s[offset..offset + bytes.len()].copy_from_slice(&bytes);
        let s = reseal(s);
        assert!(p.clone().restore_state(&s).is_err(), "offset {offset}");
    }
    assert!(p.clone().restore_state(&reseal(saved.clone())).is_ok());
}

/// Entrelacement : W = 1 redonne P0 ; sinon chaque cycle contient exactement les mêmes
/// paquets que P0, dans l'ordre documenté.
#[test]
fn interleaved_policy_order() {
    let (c, k) = (7u32, 5u32);
    let r = k.div_ceil(4);
    let geom = Geometry::new(c, k).unwrap();
    let cycle_data = (c * (k + r) * 8) as usize;
    let slots = (2 * cycle_data * 16).div_ceil(15) + 5;
    for lane in Lane::ALL {
        let mut w1 = InterleavedPolicy::new(geom, 1).unwrap();
        let mut p0 = P0Carousel::new(geom);
        assert_eq!(
            policy_stream(&mut w1, lane, slots),
            policy_stream(&mut p0, lane, slots)
        );
    }
    assert!(InterleavedPolicy::new(geom, 0).is_err());
    for w in [2u32, 3, 7, 10] {
        for lane in Lane::ALL {
            let mut p = InterleavedPolicy::new(geom, w).unwrap();
            assert!(!p.is_reference_p0());
            let data: Vec<PacketSpec> = policy_stream(&mut p, lane, slots)
                .into_iter()
                .filter(|s| matches!(s, PacketSpec::Data { .. }))
                .take(2 * cycle_data)
                .collect();
            // Énumération attendue pour le premier cycle (e = 0) et le second (e = 1).
            let offset = (lane.index() as u64 * u64::from(c) / 4) as u32;
            let mut want = Vec::new();
            for e in 0..2u32 {
                let mut base = 0;
                while base < c {
                    let width = w.min(c - base);
                    for s in 0..k + r {
                        for j in 0..width {
                            let block = (offset + base + j) % c;
                            let esi = if s < k {
                                s
                            } else {
                                k + (4 * e + lane.index() as u32) * r + (s - k)
                            };
                            for frag in 0..8 {
                                want.push(PacketSpec::Data { block, esi, frag });
                            }
                        }
                    }
                    base += width;
                }
            }
            assert_eq!(data, want, "W={w} voie={lane:?}");
        }
    }
}
