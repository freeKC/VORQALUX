//! Symboles sources **distincts** émis (`BroadcastCounters::symbols_source_distinct`) face aux
//! émissions (`symbols_source`, qui comptent chaque réémission : cycles du carrousel, même
//! symbole sur plusieurs voies). Référence indépendante : une seconde session identique dont on
//! relit les paquets, l'ensemble des couples (bloc, ESI < K) au fragment 7 étant tenu à part.

mod common;

use std::collections::HashSet;
use std::sync::atomic::AtomicBool;

use common::random_file;
use vq_sched::{
    BroadcastConfig, Broadcaster, Lane, LaneSet, PolicyChoice, TxConfig, TxSession, TILES_PER_STATE,
};
use vq_wire::{PacketType, PacketV1};

fn open(path: &std::path::Path, policy: PolicyChoice) -> TxSession {
    TxSession::open(
        path,
        &TxConfig {
            policy,
            ..TxConfig::default()
        },
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .unwrap()
}

/// Parcourt `presents` présentations et compare, image par image, le compteur distinct du
/// diffuseur à l'ensemble recalculé ; rend (Σ symbols_source, distincts, C × K).
fn run(policy: PolicyChoice, lanes: LaneSet, presents: u64) -> (u64, u64, u64) {
    let (path, _) = random_file("emd", "d.bin", 3 * 262_144 + 4_321, 91);
    let mut b = Broadcaster::new(open(&path, policy), BroadcastConfig::p0_120hz(lanes)).unwrap();
    let mut reference = open(&path, policy);
    let g = *reference.geometry();
    let k = g.k();
    let mut seen: HashSet<(u32, u32)> = HashSet::new();
    let mut emitted = 0u64;
    let mut last_distinct = 0u64;
    for _ in 0..presents {
        let f = b.step().unwrap();
        for lane in Lane::ALL {
            if !f.updated[lane.index()] {
                continue;
            }
            for _ in 0..TILES_PER_STATE {
                let p: PacketV1 = reference.next_packet(lane).unwrap();
                if p.ptype == PacketType::Data && p.esi < k && p.frag == PacketV1::FRAGMENTS - 1 {
                    emitted += 1;
                    seen.insert((p.block, p.esi));
                }
            }
        }
        let c = f.counters;
        assert_eq!(c.symbols_source.iter().sum::<u64>(), emitted);
        assert_eq!(c.symbols_source_distinct, seen.len() as u64);
        // Monotone, jamais au-delà des émissions.
        assert!(c.symbols_source_distinct >= last_distinct);
        assert!(c.symbols_source_distinct <= emitted);
        last_distinct = c.symbols_source_distinct;
    }
    let total = u64::from(g.chunk_count()) * u64::from(k);
    (emitted, last_distinct, total)
}

/// Carrousel P0, 4 voies, assez longtemps pour boucler : les émissions dépassent le nombre de
/// symboles sources distincts, qui plafonne à C × K.
#[test]
fn p0_reemissions_are_not_distinct_symbols() {
    let (emitted, distinct, total) = run(PolicyChoice::P0Carousel, LaneSet::ALL, 6_000);
    assert_eq!(
        distinct, total,
        "toutes les sources émises au moins une fois"
    );
    assert!(
        emitted > distinct,
        "{emitted} émissions pour {distinct} distincts"
    );
}

/// Fenêtre conjointe (défaut de l'émetteur) et voie B seule : même contrôle image par image.
#[test]
fn joint_and_b_only_distinct_matches_reference() {
    let (emitted, distinct, total) = run(PolicyChoice::default(), LaneSet::ALL, 2_000);
    assert!(distinct <= total && distinct <= emitted);
    let (emitted, distinct, total) = run(PolicyChoice::P0Carousel, LaneSet::B_ONLY, 1_500);
    assert!(distinct <= total && distinct <= emitted);
}
