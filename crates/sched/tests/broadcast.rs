//! Broadcaster : tenues 6/3, affectation aux tuiles ligne-major, prolongation sans saut de
//! paquet, voies actives, reprise depuis l'état sérialisé, pré-calcul en arrière-plan.

mod common;

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use common::random_file;
use vq_phy::profile::TILE_COUNT;
use vq_sched::{
    BroadcastConfig, Broadcaster, FramePipeline, Lane, LaneSet, PipelineEvent, PolicyChoice,
    TickFrame, TxConfig, TxError, TxSession,
};

fn file(label: &str) -> std::path::PathBuf {
    random_file(label, "b.bin", 2 * 262_144 + 999, 42).0
}

/// Vérifie que la mise à jour de `lane` dans `frame` porte les 18 paquets suivants de la
/// session de référence, tuile 0 à 17.
fn check_update(frame: &TickFrame, lane: Lane, reference: &mut TxSession) {
    for tile in 0..TILE_COUNT {
        let want = reference.next_packet(lane).unwrap().to_wire();
        assert_eq!(
            frame.state.word(tile, lane),
            Some(&want),
            "tuile {tile} voie {lane:?}"
        );
    }
}

/// Session au carrousel P0 strict (l'émetteur utilise par défaut la fenêtre conjointe de
/// l'ADR 0010 ; ce test vérifie les décalages P0).
fn open_p0(path: &std::path::Path) -> TxSession {
    TxSession::open(
        path,
        &TxConfig {
            policy: PolicyChoice::P0Carousel,
            ..TxConfig::default()
        },
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .unwrap()
}

#[test]
fn holds_6_and_3_at_60hz_and_row_major_tiles() {
    let path = file("bc-hold");
    let session = open_p0(&path);
    let mut reference = open_p0(&path);
    let mut b = Broadcaster::new(session, BroadcastConfig::p0_60hz(LaneSet::ALL)).unwrap();
    for n in 0..=36u64 {
        let f = b.present(n).unwrap();
        assert_eq!(f.presentation, n);
        assert_eq!(f.updated[Lane::B.index()], n % 6 == 0, "B à n={n}");
        for lane in [Lane::H, Lane::V, Lane::D] {
            assert_eq!(f.updated[lane.index()], n % 3 == 0, "{lane:?} à n={n}");
        }
        for lane in Lane::ALL {
            if f.updated[lane.index()] {
                check_update(&f, lane, &mut reference);
            }
        }
    }
    let c = b.counters();
    assert_eq!(c.presentations, 37);
    assert_eq!(c.lane_updates, [7, 13, 13, 13]);
    assert_eq!(c.packets, [7 * 18, 13 * 18, 13 * 18, 13 * 18]);
    assert_eq!(c.prolonged, [0; 4]);
    assert_eq!(c.slots, [7 * 18, 13 * 18, 13 * 18, 13 * 18]);
    assert_eq!(c.cycles, [0; 4]);
    // C = 3 : offsets floor(lane·3/4) = 0, 0, 1, 2.
    assert_eq!(c.current_block, [Some(0), Some(0), Some(1), Some(2)]);
}

#[test]
fn holds_12_and_6_at_120hz() {
    let path = file("bc-120");
    let mut b = Broadcaster::new(
        TxSession::open_default(&path).unwrap(),
        BroadcastConfig::p0_120hz(LaneSet::ALL),
    )
    .unwrap();
    for n in 0..48u64 {
        let f = b.step().unwrap();
        assert_eq!(f.presentation, n);
        assert_eq!(f.updated, [n % 12 == 0, n % 6 == 0, n % 6 == 0, n % 6 == 0]);
    }
}

/// Présentations sautées : une seule mise à jour, l'état précédent est prolongé, et les
/// paquets restent contigus avec la session de référence (aucun saut).
#[test]
fn missed_presentations_prolong_without_skipping_packets() {
    let path = file("bc-miss");
    let mut reference = TxSession::open_default(&path).unwrap();
    let mut b = Broadcaster::new(
        TxSession::open_default(&path).unwrap(),
        BroadcastConfig::p0_60hz(LaneSet::ALL),
    )
    .unwrap();
    let mut check = |f: &TickFrame| {
        for lane in Lane::ALL {
            if f.updated[lane.index()] {
                check_update(f, lane, &mut reference);
            }
        }
    };
    let f0 = b.present(0).unwrap();
    check(&f0);
    let f1 = b.present(1).unwrap();
    assert_eq!(f1.updated, [false; 4]);
    assert!(Arc::ptr_eq(&f0.state, &f1.state), "état inchangé partagé");
    // 2..7 manquées : B (due à 6) et H/V/D (dues à 3) sont mises à jour une seule fois à 8.
    let f8 = b.present(8).unwrap();
    assert_eq!(f8.updated, [true; 4]);
    check(&f8);
    assert_eq!(f8.counters.prolonged, [2, 5, 5, 5]);
    // Prochaines échéances : B à 14, détails à 11.
    for n in 9..=14u64 {
        let f = b.present(n).unwrap();
        assert_eq!(
            f.updated,
            [
                n == 14,
                n == 11 || n == 14,
                n == 11 || n == 14,
                n == 11 || n == 14
            ],
            "n={n}"
        );
        check(&f);
    }
    // Même présentation répétée : aucun paquet consommé ; présentation en recul : erreur.
    let again = b.present(14).unwrap();
    assert_eq!(again.updated, [false; 4]);
    assert!(matches!(
        b.present(13),
        Err(TxError::PresentationOrder { last: 14, got: 13 })
    ));
    assert_eq!(b.counters().lane_updates, [3, 4, 4, 4]);
}

#[test]
fn inactive_lanes_stay_empty_and_config_is_validated() {
    let path = file("bc-lanes");
    let mut b = Broadcaster::new(
        TxSession::open_default(&path).unwrap(),
        BroadcastConfig::p0_60hz(LaneSet::B_ONLY),
    )
    .unwrap();
    for _ in 0..20 {
        let f = b.step().unwrap();
        for tile in 0..TILE_COUNT {
            assert!(f.state.word(tile, Lane::B).is_some());
            for lane in [Lane::H, Lane::V, Lane::D] {
                assert!(f.state.word(tile, lane).is_none());
            }
        }
    }
    let c = b.counters();
    assert_eq!(c.current_block[1..], [None, None, None]);
    assert_eq!(c.slots[1..], [0, 0, 0]);
    // Débits théoriques (DOSSIER §11) : B seule 5760 o/s, toutes voies 40 320 o/s à 60 Hz.
    let rate = b.theoretical_rate();
    assert_eq!(rate.packets_per_s, [180.0, 0.0, 0.0, 0.0]);
    assert!((rate.payload_bytes_per_s - 5760.0).abs() < 1e-9);
    assert!((rate.data_bytes_per_s - 5400.0).abs() < 1e-9);
    let all = Broadcaster::new(
        TxSession::open_default(&path).unwrap(),
        BroadcastConfig::p0_60hz(LaneSet::ALL),
    )
    .unwrap();
    let rate = all.theoretical_rate();
    assert!((rate.payload_bytes_per_s - 40_320.0).abs() < 1e-9);
    // K = 1025, R = 257 : part source 1025/1282.
    assert!((rate.source_bytes_per_s - 40_320.0 * 15.0 / 16.0 * 1025.0 / 1282.0).abs() < 1e-6);

    for bad in [
        BroadcastConfig {
            hold_b: 0,
            ..BroadcastConfig::p0_60hz(LaneSet::ALL)
        },
        BroadcastConfig {
            hold_detail: 0,
            ..BroadcastConfig::p0_60hz(LaneSet::ALL)
        },
        BroadcastConfig::p0_60hz(LaneSet::from_lanes(&[])),
        BroadcastConfig {
            nominal_hz: f64::NAN,
            ..BroadcastConfig::p0_60hz(LaneSet::ALL)
        },
    ] {
        assert!(Broadcaster::new(TxSession::open_default(&path).unwrap(), bad).is_err());
    }
}

/// Reprise : depuis `save_state()` la suite est identique ; depuis `resume_state` d'une
/// image, les paquets de la dernière mise à jour affichée sont réémis (rejeu, jamais saut).
#[test]
fn resume_from_serialized_state() {
    let path = file("bc-resume");
    let config = BroadcastConfig::p0_60hz(LaneSet::ALL);
    let mut a = Broadcaster::new(TxSession::open_default(&path).unwrap(), config).unwrap();
    let mut last = None;
    for _ in 0..=20 {
        last = Some(a.step().unwrap());
    }
    let shown = last.unwrap(); // n = 20 : dernière mise à jour B à 18, détails à 18
    let exact = a.save_state();

    let mut b =
        Broadcaster::resume(TxSession::open_default(&path).unwrap(), config, &exact).unwrap();
    // Le nouveau diffuseur met toutes les voies à jour à sa première présentation ; la
    // suite des paquets continue exactement celle de `a`.
    let mut reference = TxSession::open_default(&path).unwrap();
    reference.restore_state(&exact).unwrap();
    let f = b.present(1000).unwrap();
    assert_eq!(f.updated, [true; 4]);
    for lane in Lane::ALL {
        check_update(&f, lane, &mut reference);
    }
    assert_eq!(f.counters.slots, {
        let mut s = shown.counters.slots;
        for x in s.iter_mut() {
            *x += 18;
        }
        s
    });

    // Rejeu depuis l'image affichée : la première mise à jour redonne les mots de n = 18.
    let mut c = Broadcaster::resume(
        TxSession::open_default(&path).unwrap(),
        config,
        &shown.resume_state,
    )
    .unwrap();
    let g = c.step().unwrap();
    for lane in Lane::ALL {
        for tile in 0..TILE_COUNT {
            assert_eq!(g.state.word(tile, lane), shown.state.word(tile, lane));
        }
    }
}

/// Reprise depuis le `resume_state` d'une image où seules les voies de détail viennent
/// d'être mises à jour : le lot B encore affiché (mis à jour plus tôt) doit lui aussi être
/// réémis, sinon sa tenue serait écourtée (DOSSIER §4.3 : B tenue 6 présentations à 60 Hz).
#[test]
fn resume_state_replays_every_visible_lane_batch() {
    let path = file("bc-resume-lanes");
    for (config, last_n) in [
        (BroadcastConfig::p0_60hz(LaneSet::ALL), 21u64),
        (BroadcastConfig::p0_60hz(LaneSet::ALL), 22),
        (BroadcastConfig::p0_60hz(LaneSet::ALL), 23),
        (BroadcastConfig::p0_60hz(LaneSet::ALL), 24),
        (BroadcastConfig::p0_120hz(LaneSet::ALL), 30),
        (BroadcastConfig::p0_120hz(LaneSet::ALL), 47),
    ] {
        let mut a = Broadcaster::new(TxSession::open_default(&path).unwrap(), config).unwrap();
        let mut last = None;
        for _ in 0..=last_n {
            last = Some(a.step().unwrap());
        }
        let shown = last.unwrap();
        assert_eq!(shown.presentation, last_n);
        let mut c = Broadcaster::resume(
            TxSession::open_default(&path).unwrap(),
            config,
            &shown.resume_state,
        )
        .unwrap();
        let g = c.step().unwrap();
        assert_eq!(g.updated, [true; 4]);
        for lane in Lane::ALL {
            for tile in 0..TILE_COUNT {
                assert_eq!(
                    g.state.word(tile, lane),
                    shown.state.word(tile, lane),
                    "n={last_n} tenue B={} voie {lane:?} tuile {tile}",
                    config.hold_b
                );
            }
        }
        // Rejouer ne fait jamais sauter : la suite reprend exactement après chaque lot rejoué.
        for lane in Lane::ALL {
            let i = lane.index();
            assert_eq!(
                g.counters.slots[i], shown.counters.slots[i],
                "voie {lane:?} : slots après rejeu"
            );
        }
    }
}

/// Même contrat de reprise pour les politiques expérimentales (l'état composé par voie doit
/// être relu par chaque politique, y compris R1-S dont les paramètres sont recalculés).
/// C = 3, reprises à intervalles irréguliers sur 400 présentations.
#[test]
fn resume_state_replays_with_experimental_policies() {
    let path = file("bc-resume-pol");
    for policy in [
        PolicyChoice::P0Carousel,
        PolicyChoice::R1sAffine,
        PolicyChoice::Interleaved { window: 2 },
        PolicyChoice::Staggered { window: 2 },
        PolicyChoice::Joint { window: 2 },
        PolicyChoice::Joint { window: 64 },
    ] {
        let open = || {
            TxSession::open(
                &path,
                &TxConfig {
                    policy,
                    ..TxConfig::default()
                },
                &mut |_, _| {},
                &AtomicBool::new(false),
            )
            .unwrap()
        };
        let config = BroadcastConfig::p0_60hz(LaneSet::ALL);
        let mut a = Broadcaster::new(open(), config).unwrap();
        for last_n in 0..400u64 {
            let shown = a.step().unwrap();
            if last_n % 37 != 4 {
                continue;
            }
            let mut c = Broadcaster::resume(open(), config, &shown.resume_state).unwrap();
            let g = c.step().unwrap();
            for lane in Lane::ALL {
                for tile in 0..TILE_COUNT {
                    assert_eq!(
                        g.state.word(tile, lane),
                        shown.state.word(tile, lane),
                        "{policy:?} n={last_n} voie {lane:?} tuile {tile}"
                    );
                }
            }
        }
    }
}

/// Avec des présentations manquées, l'instantané par voie reste celui d'avant la dernière
/// mise à jour de chaque voie.
#[test]
fn resume_state_after_missed_presentations() {
    let path = file("bc-resume-miss");
    let config = BroadcastConfig::p0_60hz(LaneSet::ALL);
    let mut a = Broadcaster::new(TxSession::open_default(&path).unwrap(), config).unwrap();
    for n in [0u64, 1, 2, 8, 11, 12, 13] {
        a.present(n).unwrap();
    }
    // B mise à jour à 8 (prochaine à 14), détails à 8 puis 11 (prochaine à 14).
    let shown = a.present(13).unwrap();
    let mut c = Broadcaster::resume(
        TxSession::open_default(&path).unwrap(),
        config,
        &shown.resume_state,
    )
    .unwrap();
    let g = c.step().unwrap();
    for lane in Lane::ALL {
        for tile in 0..TILE_COUNT {
            assert_eq!(g.state.word(tile, lane), shown.state.word(tile, lane));
        }
    }
}

/// La voie B porte seule la couverture intégrale de l'objet (DOSSIER §1, RECHERCHE_V3 §1,
/// ARCHITECTURE §5) : une diffusion sans B est refusée hors mode laboratoire explicite.
#[test]
fn broadcast_without_lane_b_requires_laboratory_mode() {
    let path = file("bc-no-b");
    for lanes in [
        LaneSet::from_lanes(&[Lane::H]),
        LaneSet::from_lanes(&[Lane::H, Lane::V, Lane::D]),
        LaneSet::from_lanes(&[Lane::D]),
    ] {
        let config = BroadcastConfig::p0_60hz(lanes);
        assert!(!config.carries_fundamental());
        let err = Broadcaster::new(TxSession::open_default(&path).unwrap(), config).unwrap_err();
        assert!(matches!(err, TxError::Config(_)), "{err:?}");
        let saved = TxSession::open_default(&path).unwrap().save_state();
        assert!(matches!(
            Broadcaster::resume(TxSession::open_default(&path).unwrap(), config, &saved),
            Err(TxError::Config(_))
        ));
        // Mode laboratoire explicite : accepté et signalé.
        let mut lab =
            Broadcaster::new_laboratory(TxSession::open_default(&path).unwrap(), config).unwrap();
        assert!(lab.is_laboratory());
        let f = lab.step().unwrap();
        assert!(!f.updated[Lane::B.index()]);
        for tile in 0..TILE_COUNT {
            assert!(f.state.word(tile, Lane::B).is_none());
        }
        // La validation ordinaire s'applique aussi en laboratoire.
        assert!(Broadcaster::new_laboratory(
            TxSession::open_default(&path).unwrap(),
            BroadcastConfig {
                hold_b: 0,
                ..config
            }
        )
        .is_err());
    }
    for lanes in [LaneSet::B_ONLY, LaneSet::ALL] {
        let config = BroadcastConfig::p0_60hz(lanes);
        assert!(config.carries_fundamental());
        let b = Broadcaster::new(TxSession::open_default(&path).unwrap(), config).unwrap();
        assert!(!b.is_laboratory());
        let lab =
            Broadcaster::new_laboratory(TxSession::open_default(&path).unwrap(), config).unwrap();
        assert!(!lab.is_laboratory(), "B présente : diffusion ordinaire");
    }
}

/// Pré-calcul : même suite d'images que le calcul synchrone, file bornée, arrêt propre.
#[test]
fn precompute_pipeline_matches_synchronous_broadcaster() {
    let path = file("bc-pipe");
    let config = BroadcastConfig::p0_60hz(LaneSet::ALL);
    let mut sync = Broadcaster::new(TxSession::open_default(&path).unwrap(), config).unwrap();
    let mut pipe = FramePipeline::spawn(
        Broadcaster::new(TxSession::open_default(&path).unwrap(), config).unwrap(),
        4,
    )
    .unwrap();
    assert!(FramePipeline::spawn(
        Broadcaster::new(TxSession::open_default(&path).unwrap(), config).unwrap(),
        0
    )
    .is_err());
    let mut got = 0;
    while got < 200 {
        assert!(pipe.ready() <= pipe.capacity() + 1);
        match pipe.next_timeout(Duration::from_secs(30)) {
            PipelineEvent::Frame(f) => {
                let want = sync.step().unwrap();
                assert_eq!(f.presentation, want.presentation);
                assert_eq!(f.updated, want.updated);
                assert_eq!(*f.state, *want.state);
                assert_eq!(f.counters, want.counters);
                got += 1;
            }
            other => panic!("événement inattendu {other:?}"),
        }
    }
    // Retraits non bloquants : jamais d'attente, soit une image, soit `Pending`.
    for _ in 0..10 {
        match pipe.try_next() {
            PipelineEvent::Frame(_) | PipelineEvent::Pending => {}
            other => panic!("{other:?}"),
        }
    }
    let b = pipe.stop().unwrap();
    assert!(b.counters().presentations >= 200);
}

/// Une erreur du thread de travail (fichier modifié) est délivrée une fois, puis la file se ferme.
#[test]
fn precompute_pipeline_reports_source_change() {
    let (path, mut data) = random_file("bc-pipe-err", "e.bin", 4 * 262_144, 50);
    let mtime = std::fs::metadata(&path).unwrap().modified().unwrap();
    let b = Broadcaster::new(
        TxSession::open_default(&path).unwrap(),
        BroadcastConfig::p0_60hz(LaneSet::ALL),
    )
    .unwrap();
    // Modifier le dernier chunk avant que le thread ne l'ait lu (voie D : offset 3).
    let last = data.len() - 1;
    data[last] ^= 1;
    std::fs::write(&path, &data).unwrap();
    let f = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    f.set_modified(mtime).unwrap();
    drop(f);
    let mut pipe = FramePipeline::spawn(b, 8).unwrap();
    let mut failed = false;
    for _ in 0..100 {
        match pipe.next_timeout(Duration::from_secs(30)) {
            PipelineEvent::Frame(_) => {}
            PipelineEvent::Failed(e) => {
                assert!(matches!(e, TxError::SourceChanged(_)), "{e:?}");
                failed = true;
                break;
            }
            other => panic!("{other:?}"),
        }
    }
    assert!(failed);
    assert!(matches!(
        pipe.next_timeout(Duration::from_secs(5)),
        PipelineEvent::Closed
    ));
}
