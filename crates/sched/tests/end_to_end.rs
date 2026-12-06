//! Bout en bout LOGIQUE, sans optique : TxSession → paquets V1 (passés en partie par le mot
//! de code RS de 96 octets) → pertes aléatoires → récepteur logique wire/content/fountain.
//!
//! Les nombres de slots imprimés sont des résultats de SIMULATION LOGIQUE (pertes i.i.d. de
//! paquets, aucun canal optique). Pour les voir : `cargo test -p vq-sched --release --test
//! end_to_end -- --nocapture`.

mod common;

use common::{random_file, LogicalRx, Rng};
use vq_sched::{Lane, LaneSet, PolicyChoice, TxConfig, TxSession};
use vq_wire::PacketV1;

struct Outcome {
    /// Slots offerts par voie active (perdus compris) jusqu'à reconstruction.
    slots_per_lane: u64,
    total_slots: u64,
    received: u64,
}

/// Modèle de pertes de paquets.
#[derive(Clone, Copy)]
enum Loss {
    /// Pertes indépendantes de probabilité p.
    Iid(f64),
    /// Gilbert : depuis l'état « bon », entrée en rafale avec probabilité `start` ; une rafale
    /// dure en moyenne `mean_len` paquets consécutifs, tous perdus.
    Burst { start: f64, mean_len: f64 },
}

struct LossModel {
    kind: Loss,
    rng: Rng,
    in_burst: bool,
}

impl LossModel {
    fn lost(&mut self) -> bool {
        match self.kind {
            Loss::Iid(p) => self.rng.chance(p),
            Loss::Burst { start, mean_len } => {
                self.in_burst = if self.in_burst {
                    !self.rng.chance(1.0 / mean_len)
                } else {
                    self.rng.chance(start)
                };
                self.in_burst
            }
        }
    }
}

/// Émet en tourniquet sur les voies actives, après `skip` slots par voie non observés
/// (entrée au milieu d'un cycle), en appliquant le modèle de pertes paquet par paquet.
fn run(
    session: &mut TxSession,
    lanes: LaneSet,
    skip: u64,
    loss: Loss,
    seed: u64,
    expected: &[u8],
) -> Outcome {
    for lane in lanes.iter() {
        for _ in 0..skip {
            session.next_packet(lane).unwrap();
        }
    }
    let mut rx = LogicalRx::new();
    let mut model = LossModel {
        kind: loss,
        rng: Rng(seed),
        in_burst: false,
    };
    let mut rounds = 0u64;
    let mut total = 0u64;
    let limit = 2_000_000u64;
    while !rx.complete() {
        rounds += 1;
        assert!(
            rounds < limit,
            "pas de reconstruction après {limit} slots par voie"
        );
        for lane in lanes.iter() {
            let p = session.next_packet(lane).unwrap();
            total += 1;
            if model.lost() {
                continue;
            }
            // Un paquet sur 32 traverse le mot de code complet (RS + CRC) : le chemin filaire
            // réel est exercé sans multiplier le coût de la simulation.
            let p = if total % 32 == 0 {
                let (q, corrected) = PacketV1::from_wire(&p.to_wire(), &[]).unwrap();
                assert_eq!(corrected, 0);
                q
            } else {
                p
            };
            rx.ingest(&p);
        }
    }
    assert_eq!(rx.conflicts, 0);
    assert_eq!(
        rx.file().unwrap(),
        expected,
        "fichier reconstruit différent"
    );
    Outcome {
        slots_per_lane: rounds,
        total_slots: total,
        received: rx.packets,
    }
}

/// Session avec une politique explicite.
fn open_with(path: &std::path::Path, policy: PolicyChoice) -> TxSession {
    TxSession::open(
        path,
        &TxConfig {
            policy,
            ..TxConfig::default()
        },
        &mut |_, _| {},
        &std::sync::atomic::AtomicBool::new(false),
    )
    .unwrap()
}

/// Un cas de la matrice {B seule, B+H+V+D} × {0, 10, 30 % de pertes}, entrée au milieu d'un
/// cycle (dans un bloc et au milieu d'un symbole), pour le carrousel P0 strict ET pour
/// l'ordonnancement par défaut de l'émetteur (fenêtre conjointe, ADR 0010).
fn matrix_case(lanes: LaneSet, label: &str, loss: f64, seed: u64) {
    for policy in [PolicyChoice::P0Carousel, PolicyChoice::default()] {
        matrix_case_with(policy, lanes, label, loss, seed);
    }
}

fn matrix_case_with(policy: PolicyChoice, lanes: LaneSet, label: &str, loss: f64, seed: u64) {
    // 3 chunks pleins + 12 345 octets : C = 4, d = 2, F = 262 208, K = 1025, R = 257.
    let len = 3 * 262_144 + 12_345;
    let (path, data) = random_file("e2e", "donnees.bin", len, 0xC0FFEE);
    let k = 1025u64;
    let r = 257u64;
    let cycle_slots = (4 * (k + r) * 8 * 16).div_ceil(15);
    let skip = cycle_slots / 2 + 3;
    let mut session = open_with(&path, policy);
    assert_eq!(
        session.is_reference_p0(),
        policy == PolicyChoice::P0Carousel
    );
    assert_eq!(session.geometry().k() as u64, k);
    let o = run(&mut session, lanes, skip, Loss::Iid(loss), seed, &data);
    // Une ligne par cas, en un seul appel pour ne pas s'entremêler entre tests parallèles.
    println!(
        "[simulation logique] {} C=4 K={k} R={r} cycle={cycle_slots} slots | voies {label} | entrée +{skip} | pertes {:.0} % | {} slots/voie | {} slots totaux | {} paquets reçus | {:.2} cycle(s)/voie",
        policy.name(),
        loss * 100.0,
        o.slots_per_lane,
        o.total_slots,
        o.received,
        o.slots_per_lane as f64 / cycle_slots as f64
    );
    if lanes == LaneSet::B_ONLY && loss == 0.0 {
        // Sans perte une voie seule finit en au plus un cycle (+ manifeste + marge de
        // quelques réparations si le décodage à K échoue).
        assert!(o.slots_per_lane <= cycle_slots + 2 * 128 + 4 * 8 * 16);
    }
}

#[test]
fn e2e_lane_b_lossless_mid_cycle() {
    matrix_case(LaneSet::B_ONLY, "B", 0.0, 1);
}

#[test]
fn e2e_lane_b_10pct_loss() {
    matrix_case(LaneSet::B_ONLY, "B", 0.10, 2);
}

#[test]
fn e2e_lane_b_30pct_loss() {
    matrix_case(LaneSet::B_ONLY, "B", 0.30, 3);
}

#[test]
fn e2e_four_lanes_lossless_mid_cycle() {
    matrix_case(LaneSet::ALL, "BHVD", 0.0, 1);
}

#[test]
fn e2e_four_lanes_10pct_loss() {
    matrix_case(LaneSet::ALL, "BHVD", 0.10, 2);
}

#[test]
fn e2e_four_lanes_30pct_loss() {
    matrix_case(LaneSet::ALL, "BHVD", 0.30, 3);
}

/// Fichier vide (C = 1, aucun octet) et fichier d'un octet : reconstruits par la voie B seule.
#[test]
fn tiny_files_end_to_end() {
    for (len, name) in [(0usize, "vide.bin"), (1, "un.bin"), (262_145, "limite.bin")] {
        let (path, data) = random_file("tiny", name, len, len as u64 + 11);
        let mut session = TxSession::open_default(&path).unwrap();
        assert_eq!(session.manifest().file_size, len as u64);
        let o = run(&mut session, LaneSet::B_ONLY, 5, Loss::Iid(0.0), 9, &data);
        println!("{name}: {} slots sur B", o.slots_per_lane);
    }
}

/// Les politiques expérimentales reconstruisent aussi le fichier (aucune n'est P0).
#[test]
fn experimental_policies_end_to_end() {
    let (path, data) = random_file("e2e-exp", "exp.bin", 2 * 262_144 + 100, 77);
    for policy in [
        PolicyChoice::R1sAffine,
        PolicyChoice::Interleaved { window: 2 },
        PolicyChoice::Staggered { window: 2 },
        PolicyChoice::Joint { window: 2 },
        PolicyChoice::Joint { window: 64 },
    ] {
        let config = TxConfig {
            policy,
            ..TxConfig::default()
        };
        let mut session = TxSession::open(
            &path,
            &config,
            &mut |_, _| {},
            &std::sync::atomic::AtomicBool::new(false),
        )
        .unwrap();
        assert!(!session.is_reference_p0());
        let o = run(&mut session, LaneSet::ALL, 1000, Loss::Iid(0.10), 5, &data);
        println!(
            "{policy:?}: {} slots/voie (4 voies, 10 % de pertes)",
            o.slots_per_lane
        );
    }
    // Une voie autre que B, seule, suffit aussi (P0 et défaut de l'émetteur).
    for policy in [PolicyChoice::P0Carousel, PolicyChoice::default()] {
        let mut session = open_with(&path, policy);
        let o = run(
            &mut session,
            LaneSet::from_lanes(&[Lane::D]),
            0,
            Loss::Iid(0.0),
            1,
            &data,
        );
        println!(
            "{} voie D seule : {} slots",
            policy.name(),
            o.slots_per_lane
        );
    }
}

/// Étude (EXPÉRIMENTALE) de robustesse aux rafales : voie B seule, pertes en rafales de
/// 160 paquets en moyenne (20 symboles de 8 fragments), taux moyen ≈ 20 %, mêmes graines
/// de pertes pour P0 et pour l'entrelacement W = 4. Les nombres imprimés sont une indication
/// de simulation logique sur quelques graines, pas une conclusion statistique.
///
/// Lourd en profil dev (~100 s), 0,2 s en release :
/// `cargo test --release -p vq-sched --test end_to_end burst -- --ignored --nocapture`
#[test]
#[ignore]
fn burst_losses_p0_vs_interleaved() {
    // C = 6 : K = 1025 (d = 3), R = 257.
    let (path, data) = random_file("e2e-burst", "rafales.bin", 5 * 262_144 + 4321, 99);
    let mean_len = 160.0;
    // Taux moyen = start·L / (1 + start·L) ≈ 0,2 pour start = 0,25 / L.
    let burst = Loss::Burst {
        start: 0.25 / mean_len,
        mean_len,
    };
    for policy in [
        PolicyChoice::P0Carousel,
        PolicyChoice::Interleaved { window: 4 },
    ] {
        let mut results = Vec::new();
        for seed in [11u64, 12, 13] {
            let config = TxConfig {
                policy,
                ..TxConfig::default()
            };
            let mut session = TxSession::open(
                &path,
                &config,
                &mut |_, _| {},
                &std::sync::atomic::AtomicBool::new(false),
            )
            .unwrap();
            let o = run(&mut session, LaneSet::B_ONLY, 7_000, burst, seed, &data);
            results.push(o.slots_per_lane);
        }
        println!(
            "[simulation logique, rafales moy. {mean_len} paquets, ~20 %] {policy:?} : slots B jusqu'à reconstruction = {results:?}"
        );
    }
}
