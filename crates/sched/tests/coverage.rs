//! T-couverture : chaque voie SEULE couvre en un cycle tous les blocs et tous les symboles
//! sources (8 fragments chacun), et le manifeste complet revient en au plus 128 slots depuis
//! n'importe quel point d'entrée.

use std::collections::{HashMap, HashSet};

use vq_sched::{
    Geometry, InterleavedPolicy, Lane, P0Carousel, PacketSpec, R1sAffinePolicy, SchedulePolicy,
    MANIFEST_CYCLE_SLOTS,
};

fn policies(geom: Geometry) -> Vec<Box<dyn SchedulePolicy>> {
    vec![
        Box::new(P0Carousel::new(geom)),
        Box::new(R1sAffinePolicy::new(geom, [9; 32])),
        Box::new(InterleavedPolicy::new(geom, 3).unwrap()),
    ]
}

#[test]
fn each_lane_alone_covers_everything_in_one_cycle() {
    for &(c, k) in &[(1u32, 7u32), (2, 4), (5, 5), (11, 3), (16, 2), (31, 1)] {
        let geom = Geometry::new(c, k).unwrap();
        let r = geom.repair_count();
        let cycle_slots = (u64::from(c * (k + r)) * 8 * 16).div_ceil(15);
        for lane in Lane::ALL {
            for mut p in policies(geom) {
                // P0 et entrelacement répètent le même ordre à chaque cycle : une fenêtre d'un
                // cycle ouverte à un point arbitraire couvre tout. R1-S change de permutation
                // à chaque tour : sa couverture est garantie par tour, on y entre donc à une
                // frontière de cycle (après un tour complet).
                let skip = match p.kind() {
                    vq_sched::PolicyKind::R1sAffine => {
                        while p.lane_state(lane).cycle == 0 {
                            p.next(lane);
                        }
                        0
                    }
                    _ => 37 * (lane.index() + 1),
                };
                for _ in 0..skip {
                    p.next(lane);
                }
                let mut frags: HashMap<(u32, u32), u8> = HashMap::new();
                let mut blocks = HashSet::new();
                let mut manifest_seen = [false; 8];
                let mut manifest_complete_at = None;
                // Un cycle de données, ou 128 slots si le cycle est plus court (C et K minuscules).
                for slot in 0..cycle_slots.max(MANIFEST_CYCLE_SLOTS) + 16 {
                    match p.next(lane) {
                        PacketSpec::Manifest { frag } => {
                            manifest_seen[frag as usize] = true;
                            if manifest_complete_at.is_none() && manifest_seen.iter().all(|&s| s) {
                                manifest_complete_at = Some(slot + 1);
                            }
                        }
                        PacketSpec::Data { block, esi, frag } => {
                            assert!(block < c);
                            blocks.insert(block);
                            if esi < k {
                                *frags.entry((block, esi)).or_default() |= 1 << frag;
                            }
                        }
                        PacketSpec::Idle => {}
                    }
                }
                let name = format!("{:?} C={c} K={k} voie={lane:?}", p.kind());
                assert_eq!(blocks.len(), c as usize, "{name} : blocs");
                for b in 0..c {
                    for s in 0..k {
                        assert_eq!(frags.get(&(b, s)), Some(&0xff), "{name} : source {b}/{s}");
                    }
                }
                let at = manifest_complete_at.expect("manifeste complet");
                assert!(
                    at <= MANIFEST_CYCLE_SLOTS,
                    "{name} : manifeste en {at} slots"
                );
            }
        }
    }
}

/// Pire cas d'entrée pour le manifeste : quel que soit le slot d'entrée, 128 slots suffisent.
#[test]
fn manifest_complete_within_128_slots_from_any_entry() {
    let geom = Geometry::new(3, 4).unwrap();
    let mut p = P0Carousel::new(geom);
    let stream: Vec<PacketSpec> = (0..2000).map(|_| p.next(Lane::D)).collect();
    let mut worst = 0;
    for start in 0..stream.len() - 200 {
        let mut seen = [false; 8];
        let mut n = 0;
        for s in &stream[start..] {
            n += 1;
            if let PacketSpec::Manifest { frag } = s {
                seen[*frag as usize] = true;
                if seen.iter().all(|&x| x) {
                    break;
                }
            }
        }
        worst = worst.max(n);
    }
    // Entrée juste après un slot manifeste : 15 slots puis 8 slots manifeste espacés de 16.
    assert_eq!(worst, 15 + 7 * 16 + 1);
    assert!(worst as u64 <= MANIFEST_CYCLE_SLOTS);
}
