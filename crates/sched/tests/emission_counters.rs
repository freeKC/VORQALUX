//! Compteurs d'émission par voie (docs/TRACE_FUNNEL.md §6.2) : partition des paquets par type,
//! fragments et symboles sources / réparations, octets, résumé borné de chaque état affiché.
//! Référence indépendante : une seconde session identique dont on relit les paquets.

mod common;

use std::sync::atomic::AtomicBool;
use std::time::Duration;

use common::random_file;
use vq_sched::{
    BroadcastConfig, BroadcastCounters, Broadcaster, DataId, FramePipeline, Lane, LaneSet,
    PipelineEvent, PolicyChoice, StateSummary, TxConfig, TxSession, CODEWORD_BYTES,
    FRAGMENT_PAYLOAD_BYTES, PACKET_BYTES, TILES_PER_STATE,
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

/// Résumé recalculé à partir des paquets de la session de référence.
fn reference_summary(reference: &mut TxSession, lane: Lane, slot_first: u64) -> StateSummary {
    let k = reference.geometry().k();
    let mut s = StateSummary {
        slot_first,
        ..StateSummary::default()
    };
    for _ in 0..TILES_PER_STATE {
        let p: PacketV1 = reference.next_packet(lane).unwrap();
        s.packets += 1;
        match p.ptype {
            PacketType::Manifest => s.manifest += 1,
            PacketType::Idle => s.idle += 1,
            PacketType::Data => {
                s.data += 1;
                let id = DataId {
                    block: p.block,
                    esi: p.esi,
                    frag: p.frag,
                };
                if s.first_data.is_none() {
                    s.first_data = Some(id);
                }
                s.last_data = Some(id);
                let last = u32::from(p.frag == 7);
                if p.esi < k {
                    s.fragments_source += 1;
                    s.symbols_source += last;
                } else {
                    s.fragments_repair += 1;
                    s.symbols_repair += last;
                }
            }
        }
    }
    s
}

/// Cumuls attendus, tenus à part à partir des résumés de référence.
#[derive(Default)]
struct Expected {
    manifest: [u64; 4],
    data: [u64; 4],
    idle: [u64; 4],
    src: [u64; 4],
    rep: [u64; 4],
    sym_src: [u64; 4],
    sym_rep: [u64; 4],
}

impl Expected {
    fn add(&mut self, i: usize, s: &StateSummary) {
        self.manifest[i] += u64::from(s.manifest);
        self.data[i] += u64::from(s.data);
        self.idle[i] += u64::from(s.idle);
        self.src[i] += u64::from(s.fragments_source);
        self.rep[i] += u64::from(s.fragments_repair);
        self.sym_src[i] += u64::from(s.symbols_source);
        self.sym_rep[i] += u64::from(s.symbols_repair);
    }

    fn check(&self, c: &BroadcastCounters) {
        assert_eq!(c.packets_manifest, self.manifest);
        assert_eq!(c.packets_data, self.data);
        assert_eq!(c.packets_idle, self.idle);
        assert_eq!(c.fragments_source, self.src);
        assert_eq!(c.fragments_repair, self.rep);
        assert_eq!(c.symbols_source, self.sym_src);
        assert_eq!(c.symbols_repair, self.sym_rep);
    }
}

/// Invariants internes d'un relevé : partitions, paquets = états × 18 = slots émis depuis le
/// slot 0, octets = paquets × taille.
fn check_invariants(c: &BroadcastCounters, lanes: LaneSet) {
    for lane in Lane::ALL {
        let i = lane.index();
        assert_eq!(
            c.packets[i],
            c.lane_updates[i] * TILES_PER_STATE,
            "{lane:?}"
        );
        assert_eq!(
            c.packets[i],
            c.packets_manifest[i] + c.packets_data[i] + c.packets_idle[i],
            "{lane:?}"
        );
        assert_eq!(
            c.packets_data[i],
            c.fragments_source[i] + c.fragments_repair[i],
            "{lane:?}"
        );
        // Session neuve : le flux de la voie part du slot 0.
        assert_eq!(c.packets[i], c.slots[i], "{lane:?}");
        assert_eq!(c.codeword_bytes(lane), c.packets[i] * CODEWORD_BYTES);
        assert_eq!(c.packet_bytes(lane), c.packets[i] * PACKET_BYTES);
        assert_eq!(
            c.payload_bytes(lane),
            (c.packets_manifest[i] + c.packets_data[i]) * FRAGMENT_PAYLOAD_BYTES
        );
        // Un symbole complet a eu ses 8 fragments émis : au plus un symbole par 8 fragments.
        assert!(c.symbols_source[i] * 8 <= c.fragments_source[i] + 7);
        assert!(c.symbols_repair[i] * 8 <= c.fragments_repair[i] + 7);
        if !lanes.contains(lane) {
            assert_eq!(c.packets[i], 0, "voie inactive {lane:?}");
        }
    }
    assert_eq!(
        (CODEWORD_BYTES, PACKET_BYTES, FRAGMENT_PAYLOAD_BYTES),
        (96, 60, 32)
    );
}

/// Parcourt `n` présentations (avec des présentations sautées si `skip`) et vérifie chaque
/// image contre la session de référence.
fn run(policy: PolicyChoice, lanes: LaneSet, presents: u64, skip: bool) -> BroadcastCounters {
    let (path, _) = random_file("emc", "e.bin", 3 * 262_144 + 4_321, 77);
    let mut b = Broadcaster::new(open(&path, policy), BroadcastConfig::p0_60hz(lanes)).unwrap();
    let mut reference = open(&path, policy);
    let mut expected = Expected::default();
    let mut last = BroadcastCounters::default();
    let mut n = 0u64;
    for step in 0..presents {
        let f = b.present(n).unwrap();
        for lane in Lane::ALL {
            let i = lane.index();
            if f.updated[i] {
                // L'état neuf commence au slot où la voie en était avant la mise à jour.
                let want = reference_summary(&mut reference, lane, last.slots[i]);
                assert_eq!(f.states[i], want, "n={n} {lane:?}");
                assert_eq!(f.states[i].packets, 18);
                expected.add(i, &want);
            } else if lanes.contains(lane) {
                // État tenu : résumé inchangé.
                assert_eq!(f.states[i].packets, 18, "n={n} {lane:?}");
            } else {
                assert_eq!(f.states[i], StateSummary::default());
            }
        }
        expected.check(&f.counters);
        check_invariants(&f.counters, lanes);
        // Compteurs monotones.
        for i in 0..4 {
            assert!(f.counters.packets_data[i] >= last.packets_data[i]);
            assert!(f.counters.symbols_source[i] >= last.symbols_source[i]);
        }
        last = f.counters;
        n += if skip && step % 7 == 3 { 4 } else { 1 };
    }
    last
}

#[test]
fn p0_counters_partition_every_displayed_packet() {
    let c = run(PolicyChoice::P0Carousel, LaneSet::ALL, 400, false);
    for lane in Lane::ALL {
        let i = lane.index();
        // P0 : un slot sur 16 porte le manifeste (slots 0, 16, 32…).
        assert_eq!(c.packets_manifest[i], c.slots[i].div_ceil(16), "{lane:?}");
        assert_eq!(c.packets_idle[i], 0);
        assert!(c.symbols_source[i] > 0);
    }
    // 400 présentations à tenues 6/3 : B 67 états, H/V/D 134 états.
    assert_eq!(c.lane_updates, [67, 134, 134, 134]);
    // Sommes par voie = nombre de slots émis.
    let total: u64 = c.packets.iter().sum();
    assert_eq!(total, c.slots.iter().sum::<u64>());
    assert_eq!(total, (67 + 3 * 134) * 18);
}

/// Fenêtre conjointe (défaut de l'émetteur), présentations sautées : la prolongation ne change
/// pas la comptabilité des paquets (aucun paquet sauté), seulement `prolonged`.
#[test]
fn joint_counters_with_skipped_presentations() {
    let c = run(PolicyChoice::default(), LaneSet::ALL, 600, true);
    assert!(c.prolonged.iter().all(|&p| p > 0), "{:?}", c.prolonged);
    for i in 0..4 {
        assert!(c.fragments_repair[i] + c.fragments_source[i] > 0);
    }
}

/// Voie B seule : les autres voies restent à zéro ; un fichier de 3 chunks parcouru jusqu'aux
/// réparations (K + R symboles par visite) montre des symboles de réparation.
#[test]
fn b_only_counts_sources_then_repairs() {
    let c = run(PolicyChoice::P0Carousel, LaneSet::B_ONLY, 4_000, false);
    let b = Lane::B.index();
    assert!(c.symbols_source[b] >= 1025, "{:?}", c.symbols_source);
    assert!(c.symbols_repair[b] > 0, "{:?}", c.symbols_repair);
    for l in [Lane::H, Lane::V, Lane::D] {
        assert_eq!(c.packets[l.index()], 0);
        assert_eq!(c.symbols_source[l.index()], 0);
    }
}

/// Le pré-calcul transporte les mêmes compteurs et résumés que le calcul synchrone.
#[test]
fn pipeline_frames_carry_identical_counters_and_summaries() {
    let (path, _) = random_file("emc-pipe", "p.bin", 2 * 262_144, 9);
    let config = BroadcastConfig::p0_120hz(LaneSet::ALL);
    let policy = PolicyChoice::default();
    let mut sync = Broadcaster::new(open(&path, policy), config).unwrap();
    let mut pipe =
        FramePipeline::spawn(Broadcaster::new(open(&path, policy), config).unwrap(), 4).unwrap();
    for _ in 0..300 {
        match pipe.next_timeout(Duration::from_secs(30)) {
            PipelineEvent::Frame(f) => {
                let want = sync.step().unwrap();
                assert_eq!(f.counters, want.counters);
                assert_eq!(f.states, want.states);
            }
            other => panic!("{other:?}"),
        }
    }
}

/// Une présentation en erreur (fichier modifié) ne compte aucun paquet de la voie fautive.
#[test]
fn failed_presentation_leaves_counters_untouched() {
    let (path, mut data) = random_file("emc-err", "x.bin", 4 * 262_144, 51);
    let mtime = std::fs::metadata(&path).unwrap().modified().unwrap();
    let mut b = Broadcaster::new(
        TxSession::open_default(&path).unwrap(),
        BroadcastConfig::p0_60hz(LaneSet::ALL),
    )
    .unwrap();
    let last = data.len() - 1;
    data[last] ^= 1;
    std::fs::write(&path, &data).unwrap();
    let f = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    f.set_modified(mtime).unwrap();
    drop(f);
    let mut failed = false;
    for _ in 0..100 {
        let before = b.counters();
        match b.step() {
            Ok(_) => {}
            Err(_) => {
                // La voie en erreur n'a rien compté ; une voie mise à jour avant elle dans la
                // même présentation reste cohérente (cette image n'est jamais rendue).
                let after = b.counters();
                for i in 0..4 {
                    let grew = after.lane_updates[i] - before.lane_updates[i];
                    assert!(grew <= 1);
                    assert_eq!(after.packets[i], after.lane_updates[i] * TILES_PER_STATE);
                    assert_eq!(
                        after.packets[i],
                        after.packets_manifest[i] + after.packets_data[i] + after.packets_idle[i]
                    );
                    assert_eq!(
                        after.packets_data[i],
                        after.fragments_source[i] + after.fragments_repair[i]
                    );
                }
                failed = true;
                break;
            }
        }
    }
    assert!(failed, "la modification du fichier aurait dû être détectée");
}
