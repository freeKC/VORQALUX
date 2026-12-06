//! Fenêtre conjointe (ordonnancement par défaut de l'émetteur, ADR 0010) et fenêtres décalées :
//! ordre exact recalculé ici indépendamment, couverture par voie seule, partition des rangs à
//! chaque tour, synchronisation des voies, fraîcheur et bouclage des ESI, reprise de l'état,
//! bornes du récepteur dans le banc de simulation logique.

use std::collections::{HashMap, HashSet};

use vq_sched::packet_sim::{self, BaseLoss, LossSpec, RxModel, SimConfig};
use vq_sched::{
    joint_slice, Geometry, JointPolicy, Lane, LaneSet, P0Carousel, PacketSpec, PolicyChoice,
    PolicyKind, SchedulePolicy, StaggeredPolicy, DEFAULT_JOINT_WINDOW, MAX_JOINT_WINDOW,
};

/// Ordre attendu de la voie `lane`, recalculé directement depuis la spécification de
/// `JointPolicy` (sans réutiliser son code) : liste des (bloc, ESI) des `n` premiers symboles.
fn expected_joint(c: u32, k: u32, w: u32, lane: Lane, n: usize) -> Vec<(u32, u32)> {
    let r = k.div_ceil(4);
    let visit = k + r;
    let nb = visit.div_ceil(7);
    let slice = if lane == Lane::B { nb } else { 2 * nb };
    let phase = [0u32, 1, 3, 5][lane.index()];
    let mut out = Vec::new();
    let mut round = 0u64;
    'outer: loop {
        let unit = ((round % 7) as u32 + phase) % 7;
        let mut base = 0;
        while base < c {
            let width = w.min(c - base);
            for t in 0..slice {
                let rank = ((unit * nb + t) % (7 * nb)) % visit;
                for b in base..base + width {
                    let esi = if rank < k {
                        rank
                    } else {
                        let e = round as u32; // époque = tour (pas de bouclage dans ce test)
                        k + (4 * e + lane.index() as u32) * r + (rank - k)
                    };
                    out.push((b, esi));
                    if out.len() == n {
                        break 'outer;
                    }
                }
            }
            base += width;
        }
        round += 1;
    }
    out
}

/// Symboles (bloc, ESI) des `n` premiers symboles de données de la voie, en vérifiant que
/// les 8 fragments se suivent et que les slots manifeste tombent sur s ≡ 0 (mod 16).
fn symbols_of(p: &mut dyn SchedulePolicy, lane: Lane, n: usize) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut expect_frag = 0u8;
    // On s'arrête après le 8e fragment du n-ième symbole (jamais au milieu d'un symbole).
    while out.len() < n || expect_frag != 0 {
        // Compteur de slots de la voie (il continue d'un appel à l'autre).
        let slot = p.lane_state(lane).slot;
        match p.next(lane) {
            PacketSpec::Manifest { frag } => {
                assert_eq!(slot % 16, 0);
                assert_eq!(u64::from(frag), (slot / 16) % 8);
            }
            PacketSpec::Data { block, esi, frag } => {
                assert_ne!(slot % 16, 0);
                assert_eq!(frag, expect_frag, "fragments consécutifs");
                if frag == 0 {
                    out.push((block, esi));
                } else {
                    assert_eq!(*out.last().unwrap(), (block, esi));
                }
                expect_frag = (frag + 1) % 8;
            }
            PacketSpec::Idle => panic!("aucun bourrage attendu"),
        }
    }
    out
}

#[test]
fn joint_order_matches_independent_recomputation() {
    for &(c, k, w) in &[
        (3u32, 5u32, 2u32),
        (7, 9, 3),
        (5, 13, 64),
        (1, 4, 1),
        (10, 1, 4),
    ] {
        let geom = Geometry::new(c, k).unwrap();
        for lane in Lane::ALL {
            let mut p = JointPolicy::new(geom, w).unwrap();
            let n = (3 * c * (k + k.div_ceil(4)) + 17) as usize;
            let got = symbols_of(&mut p, lane, n);
            let want = expected_joint(c, k, w, lane, n);
            assert_eq!(got, want, "C={c} K={k} W={w} voie {lane:?}");
        }
    }
}

#[test]
fn joint_slices_and_phases() {
    let geom = Geometry::new(400, 1026).unwrap();
    // K+R = 1026 + 257 = 1283 ; n_B = ceil(1283/7) = 184.
    assert_eq!(joint_slice(&geom, Lane::B), 184);
    for lane in [Lane::H, Lane::V, Lane::D] {
        assert_eq!(joint_slice(&geom, lane), 368);
    }
    let p = JointPolicy::new(geom, DEFAULT_JOINT_WINDOW).unwrap();
    assert_eq!(p.kind(), PolicyKind::Joint { window: 64 });
    assert!(!p.is_reference_p0());
    assert_eq!(p.blocks_in_flight(), 64);
    assert_eq!(p.encoder_working_set(), 68);
    assert!(JointPolicy::new(geom, 0).is_err());
}

/// À chaque tour, les tranches des quatre voies couvrent tous les rangs de chaque bloc : les
/// K sources et R réparations par voie présente, sans autre doublon que le débord (≤ 6 rangs)
/// ramené au début.
#[test]
fn every_round_partitions_the_ranks() {
    let (c, k, w) = (9u32, 21u32, 4u32);
    let geom = Geometry::new(c, k).unwrap();
    let r = k.div_ceil(4);
    let nb = (k + r).div_ceil(7);
    let excess = 7 * nb - (k + r);
    let mut p = JointPolicy::new(geom, w).unwrap();
    for round in 0..9u64 {
        let mut per_block: HashMap<u32, Vec<u32>> = HashMap::new();
        for lane in Lane::ALL {
            let n = (c * joint_slice(&geom, lane)) as usize;
            for (b, esi) in symbols_of(&mut p, lane, n) {
                per_block.entry(b).or_default().push(esi);
            }
            assert_eq!(p.lane_state(lane).cycle, round + 1, "voie {lane:?}");
        }
        assert_eq!(per_block.len(), c as usize);
        for (b, esis) in per_block {
            let distinct: HashSet<u32> = esis.iter().copied().collect();
            let sources = distinct.iter().filter(|&&e| e < k).count() as u32;
            assert_eq!(sources, k, "tour {round} bloc {b} : toutes les sources");
            assert_eq!(esis.len() as u32 - distinct.len() as u32, excess);
            assert_eq!(distinct.len() as u32, k + r, "tour {round} bloc {b}");
        }
    }
}

/// Chaque voie SEULE couvre toutes les sources de tous les blocs en au plus 7 tours ; ses
/// réparations ne se répètent jamais avant le bouclage de l'espace d'ESI.
#[test]
fn each_lane_alone_covers_everything_with_fresh_repairs() {
    let (c, k) = (6u32, 30u32);
    let geom = Geometry::new(c, k).unwrap();
    for lane in Lane::ALL {
        let mut p = JointPolicy::new(geom, 4).unwrap();
        // B : une unité par tour, 7 tours ; H, V, D : unités (r+φ, r+φ+1), 6 tours suffisent.
        let rounds = if lane == Lane::B { 7 } else { 6 };
        let n = (rounds * c * joint_slice(&geom, lane)) as usize;
        let syms = symbols_of(&mut p, lane, n);
        let mut sources: HashSet<(u32, u32)> = HashSet::new();
        let mut repairs: HashSet<(u32, u32)> = HashSet::new();
        for (b, esi) in syms {
            assert!(b < c);
            if esi < k {
                sources.insert((b, esi));
            } else {
                assert!(repairs.insert((b, esi)), "réparation répétée {b}/{esi}");
            }
        }
        assert_eq!(sources.len() as u32, c * k, "voie {lane:?}");
    }
}

/// Les quatre voies restent dans la même fenêtre : à temps égal (1 paquet de B pour 2 de
/// chaque voie de détail), leurs positions ne diffèrent que de quelques blocs au changement
/// de fenêtre.
#[test]
fn lanes_stay_in_the_same_window() {
    let (c, k, w) = (50u32, 40u32, 8u32);
    let geom = Geometry::new(c, k).unwrap();
    let mut p = JointPolicy::new(geom, w).unwrap();
    let mut far = 0u32;
    for step in 0..200_000u64 {
        p.next(Lane::B);
        for lane in [Lane::H, Lane::V, Lane::D] {
            p.next(lane);
            p.next(lane);
        }
        let windows: Vec<u32> = Lane::ALL
            .iter()
            .map(|&l| p.lane_state(l).block_pos / w)
            .collect();
        let rounds: Vec<u64> = Lane::ALL.iter().map(|&l| p.lane_state(l).cycle).collect();
        if windows.iter().any(|&x| x != windows[0]) || rounds.iter().any(|&x| x != rounds[0]) {
            far += 1;
        }
        assert!(far < 200, "voies désynchronisées au pas {step}");
        if step % 1000 == 0 {
            far = 0;
        }
    }
}

/// Bouclage de l'espace d'ESI : l'époque (= tour) revient à 0 avant de dépasser la borne.
#[test]
fn esi_space_wraps_without_overflow() {
    let (c, k) = (2u32, 8u32);
    // R = 2 ; borne 60 : époques 0..=max_epoch(voie).
    let geom = Geometry::with_esi_limit(c, k, 60).unwrap();
    let mut p = JointPolicy::new(geom, 2).unwrap();
    for lane in Lane::ALL {
        let mut seen_wrap = false;
        let mut last_epoch = 0;
        for _ in 0..20_000 {
            if let PacketSpec::Data { esi, .. } = p.next(lane) {
                assert!(esi <= 60);
            }
            let e = p.lane_state(lane).epoch;
            assert!(e <= geom.max_epoch(lane));
            if e < last_epoch {
                seen_wrap = true;
            }
            last_epoch = e;
        }
        assert!(seen_wrap, "voie {lane:?}");
    }
}

/// Reprise : un état sauvegardé au milieu d'un symbole se restaure dans une politique neuve
/// et la suite est identique ; un état d'une autre politique, ou corrompu, est refusé.
#[test]
fn save_and_restore_continue_identically() {
    let geom = Geometry::new(11, 17).unwrap();
    let mut a = JointPolicy::new(geom, 4).unwrap();
    for i in 0..12_345u32 {
        a.next(Lane::ALL[(i % 4) as usize]);
    }
    let saved = a.save_state();
    let mut b = JointPolicy::new(geom, 4).unwrap();
    b.restore_state(&saved).unwrap();
    for i in 0..50_000u32 {
        let lane = Lane::ALL[(i % 3) as usize];
        assert_eq!(a.next(lane), b.next(lane));
    }
    // Autre fenêtre, autre politique : refusé.
    assert!(JointPolicy::new(geom, 5)
        .unwrap()
        .restore_state(&saved)
        .is_err());
    assert!(P0Carousel::new(geom).restore_state(&saved).is_err());
    assert!(StaggeredPolicy::new(geom, 4)
        .unwrap()
        .restore_state(&saved)
        .is_err());
    // Toute altération d'un octet est refusée sans panique.
    for i in 0..saved.len() {
        let mut bad = saved.clone();
        bad[i] ^= 0x10;
        assert!(JointPolicy::new(geom, 4)
            .unwrap()
            .restore_state(&bad)
            .is_err());
    }
}

/// Fenêtres décalées (ablation) : sans rotation, l'ordre des rangs est celui du P0 ; avec, la
/// voie commence sa visite au rang floor((K+R)·{0,1,3,5}/7). Départs pondérés des voies.
#[test]
fn staggered_offsets_and_rank_rotation() {
    let geom = Geometry::new(14, 10).unwrap();
    assert_eq!(Lane::ALL.map(|l| geom.staggered_offset(l)), [0, 2, 6, 10]);
    // K+R = 13 : phases floor(13·{0,1,3,5}/7) = 0, 1, 5, 9.
    assert_eq!(
        Lane::ALL.map(|l| geom.staggered_rank_phase(l)),
        [0, 1, 5, 9]
    );
    let mut rot = StaggeredPolicy::new(geom, 1).unwrap();
    let mut plain = StaggeredPolicy::with_rank_rotation(geom, 1, false).unwrap();
    let first_rot = symbols_of(&mut rot, Lane::D, 1)[0];
    let first_plain = symbols_of(&mut plain, Lane::D, 1)[0];
    assert_eq!(first_plain, (10, 0));
    // Rang 9 de la voie D (lane 3) à e = 0 : réparation K + 3·R + (9 - K) = 10 + 9 + ... ;
    // ici 9 < K = 10 : c'est la source 9.
    assert_eq!(first_rot, (10, 9));
}

/// Changement d'ordonnancement d'une session préparée : même manifeste, nouvel ordre, état de
/// l'ancienne politique refusé, fenêtre hors bornes refusée sans modifier la session.
#[test]
fn session_set_policy_switches_order_without_repreparing() {
    let dir = std::env::temp_dir().join(format!("vq-joint-setpol-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("f.bin");
    let data: Vec<u8> = (0..(3 * 262_144 + 77))
        .map(|i| (i * 31 % 251) as u8)
        .collect();
    std::fs::write(&path, &data).unwrap();
    let mut s = vq_sched::TxSession::open(
        &path,
        &vq_sched::TxConfig::default(),
        &mut |_, _| {},
        &std::sync::atomic::AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(s.policy_choice(), PolicyChoice::default());
    assert!(!s.is_reference_p0());
    // C = 4 : max(8 par défaut, min(64, C) + 4) = 8 encodeurs.
    assert_eq!(s.encoder_cache_capacity(), 8);
    let id = *s.manifest_id();
    for _ in 0..100 {
        s.next_packet(Lane::H).unwrap();
    }
    let joint_state = s.save_state();
    s.set_policy(PolicyChoice::P0Carousel).unwrap();
    assert!(s.is_reference_p0());
    assert_eq!(*s.manifest_id(), id);
    assert!(s.restore_state(&joint_state).is_err());
    // Même suite qu'une session P0 neuve.
    let mut p0 = P0Carousel::new(*s.geometry());
    for _ in 0..200 {
        let spec = p0.next(Lane::V);
        let pkt = s.next_packet(Lane::V).unwrap();
        if let PacketSpec::Data { block, esi, frag } = spec {
            assert_eq!((pkt.block, pkt.esi, pkt.frag), (block, esi, frag));
        }
    }
    assert!(s
        .set_policy(PolicyChoice::Joint {
            window: MAX_JOINT_WINDOW + 1
        })
        .is_err());
    assert!(s.is_reference_p0());
    // Au-delà de 64 blocs, l'index des fragments de vq-rx 0.1.0 (tracked_blocks / 4 = 64) est
    // saturé : refus explicite, même si le cache d'encodeurs de l'émetteur suffirait.
    for w in [65u32, 124] {
        match s.set_policy(PolicyChoice::Joint { window: w }) {
            Err(e) => assert!(e.to_string().contains("vq-rx"), "{e}"),
            Ok(()) => panic!("fenêtre conjointe {w} acceptée"),
        }
    }
    assert!(s.is_reference_p0());
    s.set_policy(PolicyChoice::Joint { window: 64 }).unwrap();
    assert_eq!(s.policy_choice(), PolicyChoice::Joint { window: 64 });
    s.set_policy(PolicyChoice::P0Carousel).unwrap();
    // open_default reste le carrousel P0 de référence (outils et tests historiques).
    assert!(vq_sched::TxSession::open_default(&path)
        .unwrap()
        .is_reference_p0());
    std::fs::remove_dir_all(&dir).ok();
}

/// Choix de politique : nom stable, analyse, défaut, bornes.
#[test]
fn policy_choice_names_and_defaults() {
    assert_eq!(
        PolicyChoice::default(),
        PolicyChoice::Joint {
            window: DEFAULT_JOINT_WINDOW
        }
    );
    for c in [
        PolicyChoice::P0Carousel,
        PolicyChoice::R1sAffine,
        PolicyChoice::Interleaved { window: 8 },
        PolicyChoice::Staggered { window: 32 },
        PolicyChoice::Joint { window: 64 },
    ] {
        assert_eq!(PolicyChoice::parse(&c.name()), Ok(c));
    }
    assert_eq!(PolicyChoice::parse("joint"), Ok(PolicyChoice::default()));
    assert_eq!(PolicyChoice::parse(" P0 "), Ok(PolicyChoice::P0Carousel));
    for bad in ["", "p0:3", "joint:0", "joint:x", "interleaved", "carrousel"] {
        assert!(PolicyChoice::parse(bad).is_err(), "{bad}");
    }
    assert!(PolicyChoice::P0Carousel.is_reference_p0());
    assert!(!PolicyChoice::default().is_reference_p0());
    // Borne = index des fragments du récepteur vq-rx 0.1.0 (tracked_blocks / 4 = 256 / 4).
    assert_eq!(MAX_JOINT_WINDOW, 64);
    const { assert!(DEFAULT_JOINT_WINDOW <= MAX_JOINT_WINDOW) };
}

fn sim(
    policy: &mut dyn SchedulePolicy,
    base: BaseLoss,
    start_tick: u64,
    seed: u64,
) -> packet_sim::SimResult {
    packet_sim::run(
        policy,
        &SimConfig {
            lanes: LaneSet::ALL,
            loss: LossSpec { base, blind: None },
            start_tick,
            max_ticks: 50_000_000,
            seed,
            rx: RxModel::default(),
            tx_encoder_cache: 8,
        },
    )
}

/// Banc logique : avec 1 % de pertes par paquet, la fenêtre conjointe garde au plus W blocs
/// ouverts chez le récepteur (indépendamment de C), ne recharge aucun segment pour cause de
/// LRU, et termine plus tôt que le carrousel P0 ; arrivée tardive comprise.
#[test]
fn simulated_receiver_stays_bounded_and_finishes_sooner() {
    let (c, k, w) = (40u32, 64u32, 8u32);
    let geom = Geometry::new(c, k).unwrap();
    for (seed, start) in [(1u64, 0u64), (2, 123_457)] {
        let j = sim(
            &mut JointPolicy::new(geom, w).unwrap(),
            BaseLoss::Independent(0.01),
            start,
            seed,
        );
        let p0 = sim(
            &mut P0Carousel::new(geom),
            BaseLoss::Independent(0.01),
            start,
            seed,
        );
        assert!(j.complete && p0.complete);
        assert!(
            j.max_open_blocks <= 2 * w,
            "blocs ouverts {}",
            j.max_open_blocks
        );
        assert!(
            j.ticks < p0.ticks,
            "conjointe {} / P0 {}",
            j.ticks,
            p0.ticks
        );
        // Fichier de 40 blocs : le pic d'octets temporaires reste de l'ordre de 2W blocs.
        assert!(j.max_temp_bytes <= u64::from(2 * w * (k + k / 4)) * packet_sim::RECORD_BYTES * 2);
    }
}

/// Écart maximal, en positions de bloc absolues (tour × C + position), entre les voies d'une
/// fenêtre conjointe émise comme le fait `Broadcaster` : 18 paquets par mise à jour de voie,
/// B toutes les `hold_b` présentations, H, V, D toutes les `hold_detail`.
fn max_lane_spread(hold_b: u32, hold_detail: u32, presentations: u32) -> u64 {
    let (c, k, w) = (300u32, 20u32, 8u32);
    let mut p = JointPolicy::new(Geometry::new(c, k).unwrap(), w).unwrap();
    let mut spread = 0u64;
    for t in 0..presentations {
        for lane in Lane::ALL {
            let hold = if lane == Lane::B { hold_b } else { hold_detail };
            if t % hold == 0 {
                for _ in 0..18 {
                    p.next(lane);
                }
            }
        }
        let abs: Vec<u64> = Lane::ALL
            .iter()
            .map(|&l| {
                let st = p.lane_state(l);
                st.cycle * u64::from(c) + u64::from(st.block_pos)
            })
            .collect();
        spread = spread.max(abs.iter().max().unwrap() - abs.iter().min().unwrap());
    }
    spread
}

/// La fenêtre conjointe suppose des cadences exactement 1:2:2:2 : avec des tenues au rapport
/// 2 (120 Hz : 12 / 6 ; 165 Hz verrouillé : 16 / 8 ; 50 Hz verrouillé : 6 / 3), les voies
/// restent dans la même fenêtre ou la suivante pendant des dizaines de tours ; avec les tenues
/// arrondies séparément (165 Hz : 17 / 8, 90 Hz : 9 / 5, 50 Hz : 5 / 3), elles dérivent de
/// plusieurs fenêtres. D'où `Cadence::for_schedule` dans l'émetteur.
#[test]
fn lanes_stay_together_only_with_exact_1_2_holds() {
    let w = 8u64;
    for (hb, hd) in [(12u32, 6u32), (16, 8), (6, 3), (10, 5)] {
        let s = max_lane_spread(hb, hd, 200_000);
        assert!(s < 2 * w, "tenues {hb}/{hd} : écart {s}");
    }
    for (hb, hd) in [(17u32, 8u32), (9, 5), (5, 3)] {
        let s = max_lane_spread(hb, hd, 200_000);
        assert!(s > 4 * w, "tenues {hb}/{hd} : écart {s}");
    }
}

/// Variante de laboratoire à redondance accrue par passage : q = 4 est exactement la
/// politique de l'ADR 0010 ; pour q > 4, chaque tour livre K + ceil(q·R/4) ESI distincts par
/// bloc (quatre voies réunies), toutes sous la borne, réparations fraîches d'un tour à
/// l'autre ; état sérialisé distinct de celui de q = 4.
#[test]
fn redundant_pass_variant_partitions_extended_ranks() {
    let (c, k, w) = (5u32, 40u32, 2u32);
    let geom = Geometry::new(c, k).unwrap();
    let r = geom.repair_count();
    // q = 4 : mêmes paquets que JointPolicy::new.
    let mut a = JointPolicy::new(geom, w).unwrap();
    let mut b = JointPolicy::with_pass_repairs(geom, w, 4).unwrap();
    for i in 0..20_000 {
        let lane = Lane::ALL[i % 4];
        assert_eq!(a.next(lane), b.next(lane));
    }
    assert_eq!(b.kind(), PolicyKind::Joint { window: w });
    assert!(JointPolicy::with_pass_repairs(geom, w, 3).is_err());
    assert!(JointPolicy::with_pass_repairs(geom, w, 17).is_err());

    for q in [5u32, 6, 8, 12, 16] {
        let rext = (q * r).div_ceil(4);
        let p = JointPolicy::with_pass_repairs(geom, w, q).unwrap();
        assert_eq!(p.pass_repairs(), rext);
        let nb = (k + rext).div_ceil(7);
        let mut seen_repairs: HashSet<(u32, u32)> = HashSet::new();
        for round in 0..3u64 {
            // Symboles d'un tour par voie : C blocs × tranche, 8 fragments chacun.
            let mut per_block: HashMap<u32, HashSet<u32>> = HashMap::new();
            let mut p = JointPolicy::with_pass_repairs(geom, w, q).unwrap();
            for lane in Lane::ALL {
                let slice = if lane == Lane::B { nb } else { 2 * nb };
                let per_round = u64::from(c) * u64::from(slice);
                let mut data = 0u64;
                while data < per_round * 8 * (round + 1) {
                    if let PacketSpec::Data { block, esi, frag } = p.next(lane) {
                        if data >= per_round * 8 * round && frag == 0 {
                            assert!(esi <= geom.esi_limit());
                            per_block.entry(block).or_default().insert(esi);
                            if esi >= k {
                                assert!(esi < k + 4 * r * (round as u32 + 1));
                                assert!(esi >= k + 4 * r * round as u32);
                            }
                        }
                        data += 1;
                    }
                }
            }
            for blk in 0..c {
                let set = &per_block[&blk];
                assert_eq!(set.len() as u32, k + rext, "q {q} tour {round} bloc {blk}");
                for &e in set.iter().filter(|&&e| e >= k) {
                    assert!(seen_repairs.insert((blk, e)), "réparation répétée");
                }
            }
        }
        // État : reprise exacte, refus croisé avec q = 4.
        let mut p = JointPolicy::with_pass_repairs(geom, w, q).unwrap();
        for i in 0..7_777 {
            p.next(Lane::ALL[i % 4]);
        }
        let saved = p.save_state();
        let mut restored = JointPolicy::with_pass_repairs(geom, w, q).unwrap();
        restored.restore_state(&saved).unwrap();
        for i in 0..5_000 {
            assert_eq!(p.next(Lane::ALL[i % 4]), restored.next(Lane::ALL[i % 4]));
        }
        assert!(JointPolicy::new(geom, w)
            .unwrap()
            .restore_state(&saved)
            .is_err());
    }
}
