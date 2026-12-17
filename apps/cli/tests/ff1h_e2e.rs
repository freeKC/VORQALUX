//! Lot A5 (ADR 0012, révision FF1-H « sessions à types mêlés », § 5, § 6 bis et § 7) : essais de
//! bout en bout en SIMULATION, chaîne logicielle seulement (aucun de ces chiffres n'est une
//! mesure ; la caméra `vq-sim` n'est calibrée ni sur le téléphone ni sur l'écran).
//!
//! Simulation logique (`fast-logical`, récepteur `vq-rx` réel : magasin, RaptorQ, Merkle,
//! SHA-256), écran du registre 3200 × 2000, M = 20 :
//! - SHA-256 identique pour 16 Mio (100 Mio : test ignoré, lancé à la main), pertes de blocs 0,
//!   1 et 3 %, programmes G-A et G-C du registre et P-C (5 types) ;
//! - arrivée en cours d'émission ; interruption du récepteur puis reprise sur le même magasin ;
//! - émetteur relancé sans état de reprise (test (4)) : symboles neufs pour un magasin repris en
//!   session mêlée, doublons en session à un type ;
//! - récepteur limité au type robuste qui reconstruit seul (16 Mio ; 256 Kio en un chunk) et
//!   `exclude-densest` (liste du registre) ;
//! - critère (e) du § 6 bis (test (9)) : récepteur limité au type le plus rare, 2, 32 et 64
//!   chunks, une et deux fenêtres, ≤ 1,15 × la durée idéale ; au-delà d'une fenêtre (lot G0),
//!   type dense de G-A en trois fenêtres au-delà de 1,15 avec `vq-rx` réel, couvert par la
//!   prédiction de l'avertissement de l'émetteur.
//!
//! Caméras synthétiques (`fast-synth` + `fast-decode`), petit format 1280 × 800, M = 8 :
//! - le MÊME signal filmé par une caméra « forte » (échelle 1,047) qui décode tous les types et
//!   par une caméra « faible » (échelle 0,5, flou 0,4 px : cellules de 2 px illisibles, analogue
//!   du récepteur 1080p à 0,475 du registre) qui ne décode que la cellule de 4 px et reconstruit
//!   le fichier ; `types.csv` concorde avec le journal de l'émetteur ; `--types exclude-densest`
//!   et `--types robust` reconstruisent seuls ; `fast-decode --realtime` sur la capture mêlée ;
//! - programme à 4 types (4 cellules) : chaque type décodé ;
//! - lot A5-2 : cellules de 4, 8 et 12 px dans un même programme (écran 2400 × 1500, M = 8),
//!   caméra forte et caméra faible (0,4) ; G-C et P-C en pleine résolution : `research/tools/ff1h_croise.sh` ;
//! - interruption puis reprise sur deux captures (`--resume`), arrivée en cours d'émission ;
//! - battement caméra / états (test (5)) : P-A à 20 états/s filmé à 15, 30 et 60 i/s.
//!
//! Les essais caméra s'exécutent l'un après l'autre (verrou) et suppriment leurs jeux.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use common::temp_dir;
use vorqalux_cli::fastdecode::{
    self, FastDecodeOptions, FastDecodeReport, FastDecodeTypes, ResumeInfo,
};
use vorqalux_cli::fastlogical::{self, FastLogicalOptions, FastLogicalReport, RxModel};
use vorqalux_cli::fastsynth::{self, FastSynthOptions};
use vorqalux_cli::fasttypes::{TypeStats, TypesArg, TYPES_CSV_HEADER};
use vq_fast::ff1::{Ff1CodeSet, Ff1Format, Ff1Program, Ff1Type};

/// Programmes du registre de G (ADR 0013, révision après C0) et P-C (pour mémoire, 5 types).
const GA: &str = "c2:3x10,c2:0x6";
const GC: &str = "c2:3x4,c2:2x3,c4:3x4,c8:0x5";
const PC: &str = "c2:3x10,c3:3x3,c4:3x1,c8:3x1,c12:3x1";

/// Un seul essai caméra à la fois (disque et processeur).
static LOCK: Mutex<()> = Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Répertoire supprimé même si le test échoue.
struct Cleanup(PathBuf);

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn t(cell_px: u8, code: u8) -> Ff1Type {
    Ff1Type { cell_px, code }
}

// ------------------------------------------------------------------ simulation logique

/// Simulation logique d'un programme sur l'écran du registre (3200 × 2000, M = 20).
fn logical(work: &Path, program: &str, size: u64) -> FastLogicalOptions {
    let mut o = FastLogicalOptions::new(work.to_path_buf());
    o.program = Some(program.into());
    o.size = Some(size);
    o.states_per_s = vec![20.0];
    o.seed = 11;
    o
}

fn check_logical_pass(r: &FastLogicalReport, what: &str) {
    assert_eq!(r.status, "PASS", "{what}");
    assert_eq!(r.sha_match, Some(true), "{what}");
    assert_eq!(
        r.sha256_out.as_deref(),
        Some(r.sha256_in.as_str()),
        "{what}"
    );
    // Un essai de décodage RaptorQ peut échouer à K symboles (puis réussir avec plus) : compté,
    // sans effet sur le fichier.
}

/// SHA-256 identique pour 16 Mio : G-A avec 0, 1 et 3 % de blocs perdus ; G-C et P-C avec 0 et
/// 3 %. Chaque type porte des symboles neufs du même fichier : les blocs remis par type somment
/// aux blocs reçus, les pertes tirées suivent le taux demandé.
#[test]
fn registry_programs_reconstruct_16_mib_with_block_losses() {
    let dir = temp_dir("ff1h-16m");
    let _c = Cleanup(dir.clone());
    for (program, losses) in [
        (GA, &[0.0, 0.01, 0.03][..]),
        (GC, &[0.0, 0.03]),
        (PC, &[0.0, 0.03]),
    ] {
        for &loss in losses {
            let mut o = logical(&dir.join("w"), program, 16 << 20);
            o.block_loss = loss;
            let r = fastlogical::run(&o).unwrap();
            let what = format!("{program}, pertes {loss}");
            check_logical_pass(&r, &what);
            assert_eq!(r.program.as_deref(), Some(program), "{what}");
            assert_eq!((r.chunk_count, r.period), (64, 16), "{what}");
            let p = Ff1Program::parse(program, Ff1CodeSet::Decided).unwrap();
            assert_eq!(r.types.len(), p.len(), "{what}");
            let delivered: u64 = r.types.iter().map(|x| x.blocks_delivered).sum();
            let lost: u64 = r.types.iter().map(|x| x.blocks_lost).sum();
            assert_eq!(delivered + lost, r.blocks_observed, "{what}");
            assert_eq!(lost, r.blocks_lost, "{what}");
            // Chaque type a émis ses états à la part de la période (à une période près).
            let states: u64 = r.types.iter().map(|x| x.states).sum();
            for (x, e) in r.types.iter().zip(p.entries()) {
                let want = states as f64 * f64::from(e.count) / 16.0;
                assert!((x.states as f64 - want).abs() <= 16.0, "{what} : {x:?}");
                assert!(x.received && x.blocks_delivered > 0, "{what} : {x:?}");
            }
            if loss > 0.0 {
                assert!(
                    (r.observed_block_loss - loss).abs() < loss * 0.5,
                    "{what} : {}",
                    r.observed_block_loss
                );
            } else {
                assert_eq!(r.blocks_lost, 0);
            }
            println!(
                "{what} : {} états, rapport à l'idéal {:.3}",
                r.states_to_complete.unwrap(),
                r.ratio_to_ideal.unwrap()
            );
        }
    }
}

/// Arrivée en cours d'émission (le récepteur arrive au 37ᵉ état) puis deux interruptions du
/// récepteur (magasin fermé pendant 25 états émis, rouvert ensuite) : même fichier, même SHA-256.
/// Pertes propres au type dense (`--type-block-loss`) en plus.
#[test]
fn mid_stream_arrival_and_interrupted_receiver_resume_the_same_store() {
    let dir = temp_dir("ff1h-gap");
    let _c = Cleanup(dir.clone());
    let mut o = logical(&dir.join("w"), GA, 16 << 20);
    o.start_state = 37;
    o.rx_restart_at = vec![20.0, 60.0];
    o.rx_gap_states = 25;
    o.window = 32;
    o.type_block_loss = vec![(t(2, 3), 0.02)];
    let r = fastlogical::run(&o).unwrap();
    check_logical_pass(&r, "G-A, arrivée et interruptions");
    assert_eq!(r.rx_restarts, 2);
    assert_eq!(r.states_unobserved_gap, 50);
    let dense = r.types.iter().find(|x| x.label == "c2:3").unwrap();
    let robust = r.types.iter().find(|x| x.label == "c2:0").unwrap();
    assert!(dense.blocks_lost > 0 && robust.blocks_lost == 0);
    assert_eq!(r.states_emitted, r.states_to_complete.unwrap() + 37);
}

/// Test (4) du § 7 : émetteur relancé sans état de reprise (nouveau compteur initial) après 120
/// états observés, magasin du récepteur repris. Session mêlée : le tour de départ vient du
/// compteur, les symboles reçus après la relance sont tous neufs ; session à un type (code 3,
/// témoin) : le carrousel repart au tour 0 et réémet des ESI déjà reçus.
#[test]
fn relaunched_emitter_brings_fresh_symbols_to_a_resumed_store() {
    let dir = temp_dir("ff1h-relance");
    let _c = Cleanup(dir.clone());
    let mut o = logical(&dir.join("w"), GA, 16 << 20);
    o.tx_relaunch_after = vec![120];
    o.rx_restart_at = vec![0.0];
    let mixed = fastlogical::run(&o).unwrap();
    check_logical_pass(&mixed, "G-A relancé");
    assert_eq!((mixed.tx_relaunches, mixed.rx_restarts), (1, 1));
    assert!(mixed.symbols_after_relaunch > 10_000);
    assert_eq!(mixed.duplicates_after_relaunch, 0, "symboles neufs");
    let mut one = logical(&dir.join("w1"), GA, 16 << 20);
    one.program = None;
    one.format.code = 3;
    one.tx_relaunch_after = vec![120];
    let single = fastlogical::run(&one).unwrap();
    check_logical_pass(&single, "code 3 relancé");
    assert!(
        single.duplicates_after_relaunch * 4 > single.symbols_after_relaunch,
        "témoin à un type : {} doublons sur {}",
        single.duplicates_after_relaunch,
        single.symbols_after_relaunch
    );
    assert!(mixed.states_to_complete < single.states_to_complete);
}

/// Récepteur limité au type le plus robuste (plus grande cellule, puis plus petit rendement) :
/// il reconstruit seul le fichier de 16 Mio (G-A : c2:0 ; G-C : c8:0) et de 256 Kio en un chunk
/// (G-A, G-C, P-C : c12:3) ; `exclude-densest` reçoit la liste écrite au registre (G-A : c2:0 ;
/// G-C : c2:2, c4:3, c8:0) et reconstruit seul.
#[test]
fn robust_and_exclude_densest_receivers_reconstruct_alone() {
    let dir = temp_dir("ff1h-robuste");
    let _c = Cleanup(dir.clone());
    for (program, size, robust) in [
        (GA, 16u64 << 20, t(2, 0)),
        (GC, 16 << 20, t(8, 0)),
        (GA, 256 << 10, t(2, 0)),
        (GC, 256 << 10, t(8, 0)),
        (PC, 256 << 10, t(12, 3)),
    ] {
        let mut o = logical(&dir.join("w"), program, size);
        o.rx_types = TypesArg::Robust;
        let r = fastlogical::run(&o).unwrap();
        let what = format!("{program}, {size} octets, robuste");
        check_logical_pass(&r, &what);
        for x in &r.types {
            assert_eq!(x.received, x.label == robust.to_string(), "{what} : {x:?}");
            assert_eq!(x.blocks_delivered > 0, x.received, "{what} : {x:?}");
        }
        assert!(r.blocks_other_types > 0);
        println!(
            "{what} : {} états, idéal {:.1}, rapport {:.3}",
            r.states_to_complete.unwrap(),
            r.ideal_states.unwrap(),
            r.ratio_to_ideal.unwrap()
        );
    }
    for (program, kept) in [(GA, vec!["c2:0"]), (GC, vec!["c2:2", "c4:3", "c8:0"])] {
        let mut o = logical(&dir.join("w"), program, 4 << 20);
        o.rx_types = TypesArg::ExcludeDensest;
        let r = fastlogical::run(&o).unwrap();
        check_logical_pass(&r, program);
        let got: Vec<&str> = r
            .types
            .iter()
            .filter(|x| x.received)
            .map(|x| x.label.as_str())
            .collect();
        assert_eq!(got, kept, "{program}");
    }
}

/// Critère (e) du § 6 bis (test (9) du § 7) : complétion du récepteur limité au type le plus
/// rare ≤ 1,15 × la durée idéale `C · (K + 2) / (symboles du type par état en moyenne)` à 0 %
/// de pertes, sur 2, 32 et 64 chunks, une et deux fenêtres (modèle de comptage : chunk complet
/// à K + 2 symboles distincts), deux compteurs initiaux (le tour de départ en dépend).
/// Programmes G-A, G-C et P-C (types rares de P-C : c4:3, c8:3 et c12:3, un état sur 16
/// chacun).
///
/// Cas dégénéré relevé et NON borné ici : 2 chunks en DEUX fenêtres (fenêtre d'un seul chunk).
/// Le récepteur limité y reçoit `s_t · Q` symboles par passage (part de symboles `s_t` du type) ;
/// G-A, type c2:0 : `s_t · (1 + ε)` = 0,2497 < 1/4, d'où 5 passages par chunk au lieu de 4 et,
/// selon le compteur initial, 1,07 à 1,48 × l'idéal (TEST, balayage de 20 compteurs). La
/// variante « quota par type proportionnel à la part de symboles » du § 6 bis ne change pas ce
/// nombre de passages ; décision laissée au lot (écart consigné). Ce cas est exécuté (fichier
/// reconstruit) et son rapport publié avec `--nocapture`.
#[test]
fn rarest_type_receiver_meets_criterion_e() {
    let dir = temp_dir("ff1h-critere-e");
    let _c = Cleanup(dir.clone());
    let mut worst: f64 = 0.0;
    for (program, rarest) in [
        (GA, vec![t(2, 0)]),
        (GC, vec![t(2, 2)]),
        (PC, vec![t(4, 3), t(8, 3), t(12, 3)]),
    ] {
        for k in rarest {
            for chunks in [2u32, 32, 64] {
                for windows in [1u32, 2] {
                    for counter in [None, Some(0xFFFF_FF00u32)] {
                        let mut o =
                            logical(&dir.join("w"), program, u64::from(chunks) * (256 << 10));
                        o.receiver = RxModel::Count;
                        o.window = chunks / windows;
                        o.rx_types = TypesArg::List(vec![k]);
                        o.initial_counter = counter;
                        let r = fastlogical::run(&o).unwrap();
                        let what = format!(
                            "{program}, {k}, C = {chunks}, {windows} fenêtre(s), compteur {counter:?}"
                        );
                        assert_eq!(r.status, "PASS", "{what}");
                        assert_eq!((r.chunk_count, r.windows), (chunks, windows), "{what}");
                        let ratio = r.ratio_to_ideal.unwrap();
                        println!("critère (e) : {what} : {ratio:.3}");
                        if chunks == 2 && windows == 2 {
                            continue;
                        }
                        assert!(ratio <= 1.15, "{what} : {ratio:.3} × l'idéal");
                        worst = worst.max(ratio);
                    }
                }
            }
        }
    }
    println!("critère (e) : pire rapport (hors fenêtre d'un chunk) {worst:.3}");
}

/// Critère (e) AU-DELÀ D'UNE FENÊTRE (lot G0, ADR 0012, précisions du lot A5) : G-A en trois
/// fenêtres (6 chunks, W = 2). Le récepteur `vq-rx` RÉEL limité au type dense c2:3 reconstruit
/// le fichier mais dépasse 1,15 × sa durée idéale (le type porte 77 % des symboles : 0,85 de son
/// besoin par visite d'une fenêtre, donc deux visites) ; le modèle de comptage le confirme, et la
/// prédiction de l'émetteur (`FastCarousel::criterion_e_prediction`, pire de trois arrivées,
/// avertissement de `vorqalux send --program`) le couvre : elle ne descend sous aucun des
/// rapports de `fast-logical` (arrivée au premier état) et dépasse 1,15 pour c2:3. En une
/// fenêtre (même fichier, W = 6), tous les récepteurs restent sous 1,15.
#[test]
fn criterion_e_beyond_one_window_is_predicted_for_the_warning() {
    use vq_sched::{FastCarousel, FastConfig, FastProgram, TypeShape, CRITERION_E_LIMIT};
    let dir = temp_dir("ff1h-critere-e-fenetres");
    let _c = Cleanup(dir.clone());
    let counter = 0xFFFF_FF00u32;
    let program = Ff1Program::parse(GA, Ff1CodeSet::Decided).unwrap();
    let caps = program.capacities(3200, 2000, 20).unwrap();
    let fast_program = FastProgram {
        types: caps
            .iter()
            .map(|c| TypeShape {
                m: c.symbols_per_block as u32,
                blocks_per_state: c.blocks as u32,
            })
            .collect(),
        slots: program.slots().to_vec(),
    };
    for (window, windows) in [(2u32, 3u32), (6, 1)] {
        let config = FastConfig {
            epsilon_ppm: 100_000,
            window,
            catchup_permille: 0,
            max_tours: None,
        };
        let fc = FastCarousel::new_mixed(6, 1025, config, fast_program.clone(), counter).unwrap();
        assert_eq!(fc.windows(), windows);
        let pred = fc.criterion_e_prediction(counter, u64::MAX);
        for (i, rx) in [Some(t(2, 3)), Some(t(2, 0)), None].into_iter().enumerate() {
            let p = if i < 2 {
                pred.per_type[i]
            } else {
                pred.all_types
            };
            assert!(p.complete);
            for model in [RxModel::Count, RxModel::VqRx] {
                let mut o = logical(&dir.join("w"), GA, 6 * (256 << 10));
                o.receiver = model;
                o.window = window;
                o.initial_counter = Some(counter);
                if let Some(k) = rx {
                    o.rx_types = TypesArg::List(vec![k]);
                }
                let r = fastlogical::run(&o).unwrap();
                let what = format!("G-A, {windows} fenêtre(s), {rx:?}, {model:?}");
                assert_eq!(r.status, "PASS", "{what}");
                assert_eq!(
                    (r.chunk_count, r.k, r.windows),
                    (6, 1025, windows),
                    "{what}"
                );
                let ratio = r.ratio_to_ideal.unwrap();
                println!(
                    "critère (e) : {what} : {ratio:.3} (prédiction, pire de trois arrivées : {:.3})",
                    p.ratio
                );
                if model == RxModel::Count {
                    assert!(p.ratio >= ratio - 1e-9, "{what} : {} < {ratio}", p.ratio);
                }
                if windows == 1 {
                    assert!(ratio <= CRITERION_E_LIMIT, "{what} : {ratio:.3}");
                } else if rx == Some(t(2, 3)) {
                    assert!(ratio > CRITERION_E_LIMIT, "{what} : {ratio:.3}");
                }
            }
        }
        let warned = pred.per_type[0].ratio > CRITERION_E_LIMIT;
        assert_eq!(warned, windows > 1, "c2:3, {windows} fenêtre(s)");
    }
}

/// 100 Mio en session mêlée G-A avec 1 % de pertes, puis P-C limité au type robuste sur
/// 16 Mio : SHA-256 identique. Long (de l'ordre de la minute en profil de test) : lancé à la
/// main (`cargo test --test ff1h_e2e -- --ignored`).
#[test]
#[ignore = "long : lancé à la main"]
fn hundred_mib_mixed_transfer() {
    let dir = temp_dir("ff1h-100m");
    let _c = Cleanup(dir.clone());
    let mut o = logical(&dir.join("w"), GA, 100 << 20);
    o.block_loss = 0.01;
    let r = fastlogical::run(&o).unwrap();
    check_logical_pass(&r, "G-A, 100 Mio");
    println!(
        "G-A, 100 Mio, 1 % : {} chunks, {} états, rapport à l'idéal {:.3}, pic mémoire vq-rx {} o",
        r.chunk_count,
        r.states_to_complete.unwrap(),
        r.ratio_to_ideal.unwrap(),
        r.rx_peak_memory_bytes
    );
    let mut o = logical(&dir.join("w"), PC, 16 << 20);
    o.rx_types = TypesArg::Robust;
    let r = fastlogical::run(&o).unwrap();
    check_logical_pass(&r, "P-C robuste, 16 Mio");
    println!(
        "P-C robuste, 16 Mio : {} états, rapport à l'idéal {:.3}",
        r.states_to_complete.unwrap(),
        r.ratio_to_ideal.unwrap()
    );
}

// ------------------------------------------------------------------ caméras synthétiques

/// Programme des essais caméra : la cellule de 2 px (dense) et la cellule de 4 px (robuste).
const CAM: &str = "c2:3x4,c4:3x12";
/// Compteur initial des essais caméra (rebouclage pendant la première seconde).
const COUNTER0: u32 = u32::MAX - 20;

/// Émission du petit format (1280 × 800, M = 8) filmée par une caméra « forte » (1,047 px
/// capteur par px écran, capteur 1408 × 880) ; tenue 6 (20 états/s).
fn synth(capture: &Path, program: &str, size: u64, seconds: f64) -> FastSynthOptions {
    let mut o = FastSynthOptions::new(capture.to_path_buf());
    o.format = Ff1Format {
        width: 1280,
        height: 800,
        module: 8,
        cell_px: 2,
        code: 1,
    };
    o.program = Some(program.into());
    o.sensor = Some((1408, 880));
    o.yaw_deg = 2.0;
    o.pitch_deg = -1.5;
    o.size = Some(size);
    o.hold = 6;
    o.initial_counter = Some(COUNTER0);
    o.seconds = Some(seconds);
    o
}

/// Caméra « faible » : 0,5 px capteur par px écran, flou 0,4 px (capteur par défaut).
fn weak(mut o: FastSynthOptions, capture: &Path) -> FastSynthOptions {
    o.capture = capture.to_path_buf();
    o.sensor = None;
    o.scale = 0.5;
    o.blur = 0.4;
    o
}

fn decode(capture: &Path, out: &Path, sha: &str) -> FastDecodeOptions {
    FastDecodeOptions {
        capture: capture.to_path_buf(),
        out: out.to_path_buf(),
        report: None,
        experimental_codes: false,
        expect_sha256: Some(fastdecode::parse_sha256(sha).unwrap()),
        tag: None,
        frames: None,
        stop_when_complete: false,
        force: false,
        progress_every: 0,
        ruler_purity: None,
    }
}

fn decode_types(o: &FastDecodeOptions, t: FastDecodeTypes) -> FastDecodeReport {
    fastdecode::run_typed(o, &t, None, &mut std::io::sink()).unwrap()
}

fn row<'a>(r: &'a FastDecodeReport, label: &str) -> &'a TypeStats {
    r.types
        .iter()
        .find(|x| x.label == label)
        .unwrap_or_else(|| panic!("type {label} absent : {:?}", r.types))
}

fn check_pass(r: &FastDecodeReport, sha: &str) {
    assert_eq!(r.status, "PASS", "{} ; {:?}", r.reason, r.warnings);
    assert_eq!(r.sha256_out.as_deref(), Some(sha));
    assert_eq!(r.sha_match, Some(true));
    assert_eq!(r.epochs, 1);
    assert!(r.mixed);
    assert_eq!(r.period, Some(16));
    assert_eq!(
        (r.type_conflicts, r.types_refused, r.mixed_type_observations),
        (0, 0, 0)
    );
}

/// États du journal de l'émetteur (`txlog.csv` de `fast-synth`) par type, pour les compteurs
/// de `[first, last]`.
fn txlog_states(capture: &Path, first: u32, last: u32) -> BTreeMap<String, u64> {
    let text = std::fs::read_to_string(capture.join("txlog.csv")).unwrap();
    let mut lines = text.lines();
    assert!(lines.next().unwrap().ends_with(",rendu,type"));
    let mut out = BTreeMap::new();
    for l in lines {
        let f: Vec<&str> = l.split(',').collect();
        let c: u32 = f[1].parse().unwrap();
        if c.wrapping_sub(first) <= last.wrapping_sub(first) {
            *out.entry(f[10].to_string()).or_insert(0) += 1;
        }
    }
    out
}

/// Le même signal (programme c2:3 ×4, c4:3 ×12, fichier de 24 Kio) filmé par deux caméras :
/// - forte : décode les deux types, `types.csv` concorde avec le journal de l'émetteur (états
///   par type = programme) et porte les colonnes du § 4.6, `etats.csv` gagne la colonne `type` ;
///   `--types exclude-densest` et `--types robust` (c4:3 seul) reconstruisent seuls ; le rejeu
///   cadencé (`--realtime`) reconstruit aussi ;
/// - faible : aucun bloc de la cellule de 2 px, la cellule de 4 px reconstruit le fichier seule.
#[test]
fn same_signal_filmed_by_strong_and_weak_cameras() {
    use vorqalux_cli::fastrealtime::{self, RealtimeOptions};
    let _g = lock();
    let dir = temp_dir("ff1h-cameras");
    let _c = Cleanup(dir.clone());
    // Type robuste seul : 11 symboles × 12/16 par état, K + 2 = 1 026 → ≈ 125 états (6,2 s).
    let strong = synth(&dir.join("forte"), CAM, 24 << 10, 7.5);
    let syn = fastsynth::run(&strong, &mut std::io::sink()).unwrap();
    let sha = syn.source_sha256.clone().unwrap();
    assert_eq!(syn.program.as_deref(), Some(CAM));
    assert_eq!(syn.types.len(), 2);
    let all = decode_types(
        &decode(&strong.capture, &dir.join("d-all"), &sha),
        FastDecodeTypes::default(),
    );
    check_pass(&all, &sha);
    assert_eq!(all.types.len(), 2);
    for x in &all.types {
        assert!(x.blocks_decoded > 0, "{x:?}");
        assert!(x.loss_pct.unwrap() < 5.0, "{x:?}");
        assert_eq!(x.states_excluded + x.states_skipped, 0);
    }
    // Critère (c) du § 6 bis : états affichés par type = journal de l'émetteur.
    let (first, last) = all.banner_counters.unwrap();
    let tx = txlog_states(&strong.capture, first, last);
    assert_eq!(tx.len(), 2);
    for x in &all.types {
        assert_eq!(x.states_shown, tx[&x.label], "{x:?}");
    }
    let report = Path::new(&all.report_dir);
    let csv = std::fs::read_to_string(report.join("types.csv")).unwrap();
    assert_eq!(csv.lines().next(), Some(TYPES_CSV_HEADER));
    assert_eq!(csv.lines().count(), 3);
    let etats = std::fs::read_to_string(report.join("etats.csv")).unwrap();
    assert!(etats
        .lines()
        .next()
        .unwrap()
        .ends_with(",chunks_verifies,type"));
    assert!(etats
        .lines()
        .skip(1)
        .all(|l| l.ends_with(",c2:3") || l.ends_with(",c4:3")));
    let summary = std::fs::read_to_string(report.join("summary.txt")).unwrap();
    assert!(
        summary.contains("types (session mêlée, période 16)"),
        "{summary}"
    );
    // Décodeurs limités : tous sauf le plus dense, puis le seul type robuste.
    for (types, label) in [
        (TypesArg::ExcludeDensest, "exclude-densest"),
        (TypesArg::Robust, "robust"),
    ] {
        let r = decode_types(
            &decode(&strong.capture, &dir.join(format!("d-{label}")), &sha),
            FastDecodeTypes {
                types,
                ..FastDecodeTypes::default()
            },
        );
        check_pass(&r, &sha);
        assert_eq!(r.type_filter, label);
        let dense = row(&r, "c2:3");
        assert_eq!(
            (dense.states_decoded, dense.blocks_decoded),
            (0, 0),
            "{label}"
        );
        assert!(dense.states_excluded > 0, "{label}");
        assert!(row(&r, "c4:3").blocks_decoded > 0, "{label}");
    }
    // Rejeu cadencé du pipeline temps réel sur la capture mêlée.
    let rt = fastrealtime::run(
        &decode(&strong.capture, &dir.join("d-rt"), &sha),
        &RealtimeOptions {
            speed: 2.0,
            input_queue: 4096,
            degrade: false,
            ..RealtimeOptions::default()
        },
        &mut std::io::sink(),
    )
    .unwrap();
    assert_eq!(rt.status, "PASS", "{}", rt.reason);
    assert_eq!(rt.sha256_out.as_deref(), Some(sha.as_str()));
    std::fs::remove_dir_all(dir.join("forte")).unwrap();
    // Le même signal (mêmes fichier, programme et compteur) filmé par la caméra faible.
    let low = weak(strong.clone(), &dir.join("faible"));
    let syn_low = fastsynth::run(&low, &mut std::io::sink()).unwrap();
    assert_eq!(syn_low.source_sha256.as_deref(), Some(sha.as_str()));
    assert_eq!(syn_low.tag, syn.tag);
    let r = decode_types(
        &decode(&low.capture, &dir.join("d-faible"), &sha),
        FastDecodeTypes::default(),
    );
    check_pass(&r, &sha);
    let dense = row(&r, "c2:3");
    assert!(dense.states_decoded > 0, "la cellule de 2 px est vue…");
    assert_eq!(dense.blocks_decoded, 0, "…mais illisible à 0,5");
    let robust = row(&r, "c4:3");
    assert!(robust.loss_pct.unwrap() < 5.0, "{robust:?}");
    println!(
        "caméras : forte {:.2} s, faible {:.2} s jusqu'au fichier complet ; NET D5 c2:3 {:.1}, c4:3 {:.1} Kio/s",
        all.seconds_useful_to_complete.unwrap(),
        r.seconds_useful_to_complete.unwrap(),
        row(&all, "c2:3").net_d5_kio_s.unwrap(),
        row(&all, "c4:3").net_d5_kio_s.unwrap()
    );
}

/// Programme à 4 types (cellules de 2, 3, 4 et 6 px) filmé par la caméra forte : chaque type
/// est décodé sous SA géométrie, une seule époque, fichier reconstruit.
#[test]
fn four_type_program_is_decoded_type_by_type() {
    let _g = lock();
    let dir = temp_dir("ff1h-4types");
    let _c = Cleanup(dir.clone());
    let program = "c2:3x10,c3:3x2,c4:3x2,c6:3x2";
    let o = synth(&dir.join("cap"), program, 24 << 10, 4.0);
    let syn = fastsynth::run(&o, &mut std::io::sink()).unwrap();
    let sha = syn.source_sha256.unwrap();
    let r = decode_types(
        &decode(&o.capture, &dir.join("d"), &sha),
        FastDecodeTypes::default(),
    );
    check_pass(&r, &sha);
    assert_eq!(r.types.len(), 4);
    for x in &r.types {
        assert!(x.states_decoded > 0 && x.blocks_decoded > 0, "{x:?}");
    }
}

/// Lot A5-2 : cellules de 4, 8 et 12 px dans un même programme (`c4:3 ×8, c8:0 ×4, c12:3 ×4`),
/// écran 2400 × 1500, M = 8 (en 16:10 au pas de 160 px, le plus petit écran de ce module où
/// c12:3 a un bloc de n = 18 576 bits ; 2240 × 1400 est refusé). Le même signal filmé par deux
/// caméras :
/// - forte (1,047 px capteur par px écran) : chaque type décodé sous SA géométrie, sans perte,
///   `types.csv` concorde avec le journal de l'émetteur, fichier reconstruit ;
/// - faible (0,4 px capteur par px écran, flou 0,4 px : cellules de 4, 8 et 12 px à 1,6, 3,2 et
///   4,8 px capteur) : chaque type décode des blocs, une seule époque, aucun conflit de type ;
///   pertes publiées, non bornées (à M = 8 et 0,4, la bande de règle ne fait que 2 px capteur :
///   des rangées sont écartées, ce qui efface surtout les codes de rendement élevé, c12:3
///   compris ; à pleine observation, un état c12:3 se décode en 0 à 4 itérations). La
///   reconstruction par les seules grandes cellules (5
///   symboles par état de 12 px, K + 2 = 1 026 : plus de 400 états) est laissée à l'essai
///   croisé en pleine résolution (`research/tools/ff1h_croise.sh`, G-C et P-C).
#[test]
fn large_cells_8_and_12_px_in_camera() {
    let _g = lock();
    let dir = temp_dir("ff1h-a5-2");
    let _c = Cleanup(dir.clone());
    let program = "c4:3x8,c8:0x4,c12:3x4";
    let mut o = synth(&dir.join("forte"), program, 6 << 10, 3.5);
    // Tenue 8 (15 états/s, deux images par état à 30 i/s) : pas de battement caméra / états.
    o.hold = 8;
    o.format.width = 2400;
    o.format.height = 1500;
    o.sensor = Some((2640, 1650));
    let syn = fastsynth::run(&o, &mut std::io::sink()).unwrap();
    let sha = syn.source_sha256.clone().unwrap();
    assert_eq!(syn.types.len(), 3);
    let all = decode_types(
        &decode(&o.capture, &dir.join("d-all"), &sha),
        FastDecodeTypes::default(),
    );
    check_pass(&all, &sha);
    let (first, last) = all.banner_counters.unwrap();
    let tx = txlog_states(&o.capture, first, last);
    for label in ["c4:3", "c8:0", "c12:3"] {
        let x = row(&all, label);
        assert!(x.blocks_decoded > 0, "{x:?}");
        assert!(x.loss_pct.unwrap() < 5.0, "{x:?}");
        assert_eq!(x.states_shown, tx[label], "{x:?}");
    }
    // Caméra faible sur le même signal (même émission, même compteur initial).
    let mut w = weak(o.clone(), &dir.join("faible"));
    w.scale = 0.4;
    fastsynth::run(&w, &mut std::io::sink()).unwrap();
    let r = decode_types(
        &decode(&w.capture, &dir.join("d-faible"), &sha),
        FastDecodeTypes::default(),
    );
    assert_eq!((r.epochs, r.type_conflicts, r.types_refused), (1, 0, 0));
    for x in &r.types {
        eprintln!(
            "caméra faible 0,4 : {} blocs {} / {} ({:.1} % perdus)",
            x.label,
            x.blocks_decoded,
            x.blocks_shown,
            x.loss_pct.unwrap_or(f64::NAN)
        );
    }
    for label in ["c4:3", "c8:0", "c12:3"] {
        assert!(row(&r, label).blocks_decoded > 0, "{:?}", r.types);
    }
}

/// Interruption puis reprise sur DEUX captures (`--resume`) : la première (1,2 s) s'arrête
/// avant le fichier complet ; la seconde arrive en cours d'émission (à 2,5 s) et reprend le
/// magasin de la première (session rouverte, fragments et symboles persistés) ; le débit est
/// aussi compté sur le temps de capture cumulé. Refus : `--resume` sans `--expect-sha256` ni
/// `--tag`, `--resume` avec `--force`, magasin existant sans `--resume`.
#[test]
fn interrupted_capture_is_resumed_on_a_second_capture() {
    let _g = lock();
    let dir = temp_dir("ff1h-reprise");
    let _c = Cleanup(dir.clone());
    // Deux chunks (300 Kio) : ≈ 48 états sans perte à 20 états/s.
    let first = synth(&dir.join("c1"), GA, 300 << 10, 1.2);
    let syn = fastsynth::run(&first, &mut std::io::sink()).unwrap();
    let sha = syn.source_sha256.unwrap();
    let mut second = first.clone();
    second.capture = dir.join("c2");
    second.start_s = 2.5;
    second.seconds = Some(3.0);
    let syn2 = fastsynth::run(&second, &mut std::io::sink()).unwrap();
    assert!(syn2.first_state_filmed >= 49);
    let out = dir.join("d");
    let r1 = decode_types(
        &decode(&first.capture, &out, &sha),
        FastDecodeTypes::default(),
    );
    assert_eq!(r1.status, "INCOMPLETE", "{}", r1.reason);
    assert!(r1.ingest.symbols > 0);
    let resume = FastDecodeTypes {
        resume: true,
        ..FastDecodeTypes::default()
    };
    // Refus avant toute lecture.
    let mut o = decode(&second.capture, &out, &sha);
    assert!(
        fastdecode::run(&o, &mut std::io::sink()).is_err(),
        "magasin existant"
    );
    o.expect_sha256 = None;
    assert!(fastdecode::run_typed(&o, &resume, None, &mut std::io::sink()).is_err());
    let mut o = decode(&second.capture, &out, &sha);
    o.force = true;
    assert!(fastdecode::run_typed(&o, &resume, None, &mut std::io::sink()).is_err());
    let r2 = decode_types(&decode(&second.capture, &out, &sha), resume.clone());
    check_pass(&r2, &sha);
    let info: &ResumeInfo = r2.resume.as_ref().unwrap();
    assert!(info.session_resumed);
    assert!(
        info.chunks_partial_before + info.chunks_verified_before >= 1,
        "{info:?}"
    );
    assert!(info.temp_bytes_before > 0 || info.chunks_verified_before > 0);
    assert_eq!(info.captures_before, 1);
    let s2 = r2.seconds_useful_to_complete.unwrap();
    assert!(info.seconds_before > 0.5 && info.seconds_cumulative > s2);
    assert!(info.useful_kio_s_cumulative.unwrap() < r2.useful_kio_s.unwrap());
    // La seconde capture seule n'aurait pas reçu tous les symboles avant sa fin : la reprise
    // a servi (moins de symboles neufs que le fichier n'en demande).
    assert!(
        r2.new_symbols_to_complete < 2 * 1026,
        "{}",
        r2.new_symbols_to_complete
    );
    // Non-régression (relecture A5) : `reprise.json` porte l'identité du fichier. Un AUTRE
    // fichier B décodé avec --resume dans le même --out n'a aucune session dans le magasin : les
    // durées précédentes (celles de A) ne sont pas cumulées ; puis A, repris de nouveau, ne
    // cumule que ses deux captures, pas celle de B.
    let mut b = synth(&dir.join("b"), GA, 96 << 10, 1.5);
    b.gen_seed = first.gen_seed.wrapping_add(17);
    let syn_b = fastsynth::run(&b, &mut std::io::sink()).unwrap();
    let sha_b = syn_b.source_sha256.unwrap();
    assert_ne!(sha_b, sha);
    let rb = decode_types(&decode(&b.capture, &out, &sha_b), resume.clone());
    let ib: &ResumeInfo = rb.resume.as_ref().unwrap();
    assert!(!ib.session_resumed);
    assert_eq!((ib.captures_before, ib.seconds_before), (0, 0.0), "{ib:?}");
    // Capture de B seule (1,5 s), sans les secondes de A.
    assert!(ib.seconds_cumulative <= 1.6, "{ib:?}");
    let r3 = decode_types(&decode(&first.capture, &out, &sha), resume);
    let i3: &ResumeInfo = r3.resume.as_ref().unwrap();
    assert!(i3.session_resumed);
    assert_eq!(i3.captures_before, 2, "captures de A seulement : {i3:?}");
    assert!(
        (i3.seconds_before - info.seconds_cumulative).abs() < 1e-6,
        "{i3:?}"
    );
}

/// Test (5) du § 7 : battement caméra / états. P-A (c2:3 ×12, c2:0 ×4 : type robuste aux résidus
/// 0, 4, 8, 12) à 20 états/s filmé à 15, 30 puis 60 i/s, même phase de caméra (100 ms). À
/// 15 i/s (cadence de capture INFÉRIEURE à la cadence d'états), la caméra voit 3 états sur 4 et
/// manque toujours la MÊME classe de résidus modulo 4 (battement de 4 états = 3 images) : à
/// cette phase, c'est celle du type robuste, qui n'est JAMAIS vu (ni lu dans un bandeau : ses
/// états affichés forment la ligne `inconnu`). À 30 et 60 i/s, tous les états affichés sont
/// observés et le type robuste est décodé en entier. D'où la règle du protocole de G : cadence
/// de capture au moins égale à la cadence d'états (plage AE (30, 30)).
#[test]
fn camera_state_beat_at_15_30_and_60_fps() {
    let _g = lock();
    let dir = temp_dir("ff1h-battement");
    let _c = Cleanup(dir.clone());
    let program = "c2:3x12,c2:0x4";
    for fps in [15.0, 30.0, 60.0] {
        let mut o = synth(&dir.join("cap"), program, 24 << 10, 2.5);
        o.fps = fps;
        o.phase_ms = 100.0;
        let syn = fastsynth::run(&o, &mut std::io::sink()).unwrap();
        let sha = syn.source_sha256.unwrap();
        let r = decode_types(
            &decode(&o.capture, &dir.join(format!("d{fps}")), &sha),
            FastDecodeTypes::default(),
        );
        assert!(r.mixed && r.epochs == 1, "{fps} i/s");
        let shown: u64 = r.types.iter().map(|x| x.states_shown).sum();
        let observed: u64 = r.types.iter().map(|x| x.states_observed).sum();
        let robust = r.types.iter().find(|x| x.label == "c2:0");
        println!(
            "battement à {fps} i/s : {observed} / {shown} états observés ; type robuste (observés, affichés, blocs décodés, affichés) : {:?}",
            robust.map(|x| (x.states_observed, x.states_shown, x.blocks_decoded, x.blocks_shown))
        );
        if fps < 20.0 {
            // Le type robuste n'est jamais vu : ses 4 résidus sont inconnus du récepteur.
            assert!(robust.is_none(), "{fps} i/s : {robust:?}");
            let unknown = row(&r, "inconnu");
            assert_eq!(unknown.residues, 4);
            assert_eq!(unknown.states_observed, 0);
            assert!(unknown.states_shown >= 10, "{unknown:?}");
            assert!(observed < shown);
        } else {
            assert!(r.types.iter().all(|x| x.known), "{fps} i/s");
            assert_eq!(observed, shown, "{fps} i/s");
            let robust = robust.expect("type robuste vu");
            assert_eq!(robust.states_observed, robust.states_shown, "{fps} i/s");
            assert_eq!(robust.blocks_decoded, robust.blocks_shown, "{fps} i/s");
        }
        std::fs::remove_dir_all(&o.capture).unwrap();
    }
}

/// Lignes de commande : `--types` et `--skip-policy` analysés ; refusés avec `--realtime` ;
/// `--program` de `fast-logical` et `fast-synth` exclut `--code` et `--cell-px`.
#[test]
fn command_lines_of_the_typed_options() {
    let run = |args: &[&str]| -> (i32, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = vorqalux_cli::cli::main_with(args, &mut out, &mut err);
        (code, String::from_utf8_lossy(&err).into_owned())
    };
    let dir = temp_dir("ff1h-cli");
    let _c = Cleanup(dir.clone());
    let cap = dir.join("absent");
    let cap = cap.to_string_lossy();
    let out = dir.join("out");
    let out = out.to_string_lossy();
    let base = [
        "vorqalux-lab",
        "fast-decode",
        "--capture",
        &cap,
        "--out",
        &out,
    ];
    for bad in [
        &["--types", "c5:3"][..],
        &["--types", "c2:3,c2:3"],
        &["--skip-policy", "oui"],
        &["--resume", "--force"],
        &["--realtime", "--types", "robust"],
        &["--realtime", "--skip-policy", "on"],
    ] {
        let args: Vec<&str> = base.iter().copied().chain(bad.iter().copied()).collect();
        let (code, err) = run(&args);
        assert_eq!(code, 64, "{bad:?} : {err}");
    }
    let (code, err) = run(&[
        "vorqalux-lab",
        "fast-logical",
        "--size",
        "1Kio",
        "--work",
        &out,
        "--program",
        GA,
        "--code",
        "3",
    ]);
    assert_eq!(code, 64, "{err}");
    let (code, err) = run(&[
        "vorqalux-lab",
        "fast-logical",
        "--size",
        "1Kio",
        "--work",
        &out,
        "--program",
        "c2:3x10,c5:0x6",
    ]);
    assert_eq!(code, 64, "{err}");
    assert!(err.contains("--program"), "{err}");
}
