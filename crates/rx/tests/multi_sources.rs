//! Collecteur multi-sources (`vq_rx::multi`, étapes MS1 et MS3 de la directive du 2026-12-09).
//! TEST, SIMULATION sans optique : états fabriqués par l'émetteur réel
//! (`vq_sched::Ff1StateProducer`), blocs passés DIRECTEMENT au collecteur comme si chaque source
//! les avait décodés (aucun rendu, aucun LDPC). On valide la logique de collecte : équivalence à
//! une source, doublons, complémentarité, désordre, émissions mêlées, contradiction injectée,
//! disparition d'une source, table bornée. SHA-256 final relu à chaque fois.

use std::path::Path;
use std::sync::atomic::AtomicBool;

use vq_fast::calib::pilots::PilotReport;
use vq_fast::ff1::packet::{BlockKind, BlockView};
use vq_fast::ff1::{DecodedBlock, Ff1CodeSet, Ff1Format, Ff1Header, StateDecoded, StateReport};
use vq_rx::ff1::{ff1_limits, Ff1Ingest};
use vq_rx::multi::{CollectorLimits, FusionStats, MultiCollector, SourceId, SourceInfo};
use vq_rx::{Receiver, RxState};
use vq_sched::{FastConfig, Ff1StateProducer, PolicyChoice, TxConfig, TxSession};

const A: SourceId = SourceId(0);
const B: SourceId = SourceId(1);
const C: SourceId = SourceId(7);

fn format() -> Ff1Format {
    Ff1Format {
        width: 1280,
        height: 800,
        module: 8,
        cell_px: 2,
        code: 1,
    }
}

/// Émission : `n` états fabriqués par l'émetteur réel pour un fichier pseudo-aléatoire.
struct Emission {
    data: Vec<u8>,
    states: Vec<StateDecoded>,
    m: usize,
}

fn emission(dir: &Path, size: usize, seed: u64, n: usize) -> Emission {
    let mut data = vec![0u8; size];
    let mut x = seed;
    for b in data.iter_mut() {
        x = x
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        *b = (x >> 33) as u8;
    }
    let src = dir.join(format!("source-{seed}.bin"));
    std::fs::write(&src, &data).unwrap();
    let tx = TxSession::open(
        &src,
        &TxConfig {
            policy: PolicyChoice::P0Carousel,
            ..TxConfig::default()
        },
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .unwrap();
    let f = format();
    let mut p = Ff1StateProducer::new(
        tx,
        f,
        Ff1CodeSet::Decided,
        FastConfig::with_epsilon(0.10),
        0x1000 + seed as u32,
    )
    .unwrap();
    let tag = p.tag();
    let m = p.capacity().symbols_per_block;
    let mut states = Vec::new();
    for _ in 0..n {
        let st = p.next_state().unwrap();
        let session = Ff1Header {
            format: f,
            flags: 0,
            counter: st.counter,
            tag,
        };
        let blocks: Vec<DecodedBlock> = st
            .payloads
            .iter()
            .enumerate()
            .map(|(index, payload)| DecodedBlock {
                index,
                header: BlockView::parse(payload, m).unwrap().header,
                payload: payload.clone(),
                iterations: 1,
            })
            .collect();
        states.push(StateDecoded {
            session,
            report: StateReport {
                counter: st.counter,
                blocks: blocks.len(),
                decoded: blocks.len(),
                ..StateReport::default()
            },
            calib: PilotReport::default(),
            blocks,
        });
    }
    Emission { data, states, m }
}

fn ingest(root: &Path) -> Ff1Ingest {
    Ff1Ingest::new(
        Receiver::open(root, ff1_limits(128)).unwrap(),
        Ff1CodeSet::Decided,
    )
}

/// Confirme le manifeste en attente s'il est celui de `tag`, avance les décodages.
fn step(rx: &mut Receiver, t: u64, tag: Option<[u8; 8]>) {
    rx.set_time(t);
    if let Some(pm) = rx.pending_manifest() {
        if tag.is_none_or(|g| g == pm.tag) {
            rx.confirm(pm.manifest_id).unwrap();
        }
    }
    rx.run_until_idle().unwrap();
}

fn complete(rx: &Receiver) -> bool {
    matches!(rx.state(), RxState::FinalVerify | RxState::Complete)
}

/// Finalise et relit le fichier publié.
fn finalized(rx: &mut Receiver) -> Option<Vec<u8>> {
    let f = rx.finalize().ok()?;
    Some(std::fs::read(&f.path).unwrap())
}

/// Nombre d'états de l'émission nécessaires à une source unique sans perte.
fn needed(dir: &Path, e: &Emission) -> usize {
    let mut ing = ingest(&dir.join("needed"));
    for (i, st) in e.states.iter().enumerate() {
        ing.ingest_state(st);
        step(ing.receiver_mut(), i as u64, None);
        if complete(ing.receiver()) {
            return i + 1;
        }
    }
    panic!("émission trop courte");
}

/// Somme des sorts des symboles d'une source = symboles remis.
fn check_balance(f: &FusionStats) {
    for s in &f.sources {
        assert_eq!(
            s.symbols,
            s.symbols_stored
                + s.symbols_buffered
                + s.symbols_other_emission
                + s.symbols_dup_self
                + s.symbols_dup_other
                + s.symbols_dup_unattributed
                + s.symbols_for_verified
                + s.symbols_receiver_conflict
                + s.symbols_other,
            "{s:?}"
        );
        assert_eq!(s.symbols_new, s.symbols_stored);
        assert_eq!(
            s.blocks,
            s.blocks_accepted + s.blocks_padding + s.blocks_refused
        );
    }
    let n = f.sources.len();
    for i in 0..n {
        for j in 0..n {
            assert_eq!(f.overlap_states[i][j], f.overlap_states[j][i]);
            assert_eq!(f.overlap_symbols[i][j], f.overlap_symbols[j][i]);
        }
    }
    assert_eq!(f.states_single + f.states_common, f.states_distinct);
    // Exclusivité des symboles : chaque symbole distinct est exclusif à une source ou commun ;
    // la diagonale du recouvrement = exclusifs + partagés de la source.
    let excl: u64 = f.sources.iter().map(|s| s.symbols_exclusive).sum();
    assert_eq!(excl + f.symbols_common, f.symbols_distinct);
    for (i, s) in f.sources.iter().enumerate() {
        assert_eq!(
            s.symbols_exclusive + s.symbols_shared,
            f.overlap_symbols[i][i],
            "{s:?}"
        );
    }
}

/// Symboles de données d'un état (blocs de données et « manifeste + données » hors fin
/// d'émission), lus sur les charges par le test.
fn data_symbols(st: &StateDecoded, m: usize) -> u64 {
    st.blocks
        .iter()
        .filter_map(|b| BlockView::parse(&b.payload, m).ok())
        .filter(|v| v.header.chunk != u32::MAX && v.header.kind != BlockKind::Padding)
        .map(|v| v.symbols().count() as u64)
        .sum()
}

fn hex8(t: &[u8; 8]) -> String {
    t.iter().map(|b| format!("{b:02x}")).collect()
}

fn tmp() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("vq-multi-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap()
}

/// Une source : mêmes compteurs de `Ff1Ingest` et du récepteur que sans collecteur, même fichier.
#[test]
fn one_source_gives_exactly_the_single_source_counters() {
    let dir = tmp();
    let e = emission(dir.path(), 300 * 1024, 1, 80);
    let n = needed(dir.path(), &e);
    let mut plain = ingest(&dir.path().join("plain"));
    let mut multi = MultiCollector::new(
        ingest(&dir.path().join("multi")),
        CollectorLimits::default(),
    );
    for (i, st) in e.states.iter().take(n + 3).enumerate() {
        let a = plain.ingest_state(st);
        let b = multi.ingest_state(A, st);
        assert_eq!(a, b.state);
        step(plain.receiver_mut(), i as u64, None);
        step(multi.receiver_mut(), i as u64, None);
    }
    assert_eq!(plain.stats(), multi.ingest().stats());
    assert_eq!(plain.receiver().counters(), multi.receiver().counters());
    assert_eq!(finalized(plain.receiver_mut()).unwrap(), e.data);
    assert_eq!(finalized(multi.receiver_mut()).unwrap(), e.data);
    let f = multi.stats();
    check_balance(&f);
    let s = &f.sources[0];
    let st = multi.ingest().stats();
    assert_eq!(s.states, st.states);
    assert_eq!(s.symbols, st.symbols);
    assert_eq!(s.symbols_stored, st.symbols_stored);
    assert_eq!(s.symbols_dup_other, 0);
    assert_eq!(f.states_common, 0);
    assert_eq!(f.contradictions, 0);
}

/// Deux sources voient les mêmes états : la seconde n'apporte rien (doublons d'une autre source),
/// une source qui revoit son propre état fait des doublons de soi ; recouvrement complet.
#[test]
fn duplicates_are_attributed_to_self_or_to_the_other_source() {
    let dir = tmp();
    let e = emission(dir.path(), 300 * 1024, 2, 40);
    let mut m = MultiCollector::new(ingest(dir.path()), CollectorLimits::default());
    m.declare(
        B,
        Some(SourceInfo {
            label: Some("seconde".into()),
            width: Some(640),
            height: Some(360),
            ..SourceInfo::default()
        }),
    )
    .unwrap();
    // Quelques états seulement : aucun chunk prouvé, donc aucun « pour chunk prouvé ».
    for (i, st) in e.states.iter().take(4).enumerate() {
        let a = m.ingest_state(A, st);
        assert!(a.first_for_source && !a.seen_elsewhere);
        let b = m.ingest_state(B, st);
        assert!(b.first_for_source && b.seen_elsewhere);
        assert_eq!(b.state.new_symbols, 0);
        step(m.receiver_mut(), i as u64, None);
    }
    let again = m.ingest_state(A, &e.states[0]);
    assert!(!again.first_for_source);
    let f = m.stats();
    check_balance(&f);
    // B, déclarée avant le premier état de A, est la première source (indice 0 des matrices).
    assert_eq!((f.sources[0].source, f.sources[1].source), (B, A));
    let (a, b) = (&f.sources[1], &f.sources[0]);
    assert!(a.symbols_new > 0);
    assert_eq!(b.symbols_new, 0);
    assert_eq!(b.symbols_dup_other, b.symbols);
    assert!(a.symbols_dup_self > 0);
    assert_eq!(a.states_repeated, 1);
    assert_eq!(f.states_distinct, 4);
    assert_eq!(f.states_common, 4);
    assert_eq!(a.states_exclusive + b.states_exclusive, 0);
    assert_eq!(f.overlap_states, vec![vec![4, 4], vec![4, 4]]);
    // Tout symbole de B est un symbole de A : B n'a aucun symbole exclusif.
    assert_eq!(f.overlap_symbols[0][0], f.overlap_symbols[0][1]);
    assert_eq!(b.symbols_exclusive, 0);
    assert!(a.symbols_exclusive > 0 || a.symbols_shared == f.overlap_symbols[1][1]);
    assert!(b.declared && b.info.as_ref().unwrap().width == Some(640));
}

/// Complémentarité : chaque source voit un état sur deux, aucune ne reconstruit seule, l'union
/// reconstruit le fichier (SHA-256 identique) ; trois sources de même.
#[test]
fn complementary_sources_rebuild_only_together() {
    let dir = tmp();
    let e = emission(dir.path(), 300 * 1024, 3, 200);
    let n = needed(dir.path(), &e);
    let budget = n + 2;
    for k in [2usize, 3] {
        // Chaque source seule.
        for s in 0..k {
            let mut one = ingest(&dir.path().join(format!("seule-{k}-{s}")));
            for (i, st) in e.states.iter().take(budget).enumerate() {
                if i % k == s {
                    one.ingest_state(st);
                    step(one.receiver_mut(), i as u64, None);
                }
            }
            assert!(
                !complete(one.receiver()),
                "source {s} sur {k} : complète seule"
            );
        }
        // Union.
        let mut m = MultiCollector::new(
            ingest(&dir.path().join(format!("union-{k}"))),
            CollectorLimits::default(),
        );
        let ids = [A, B, C];
        for (i, st) in e.states.iter().take(budget).enumerate() {
            m.ingest_state(ids[i % k], st);
            step(m.receiver_mut(), i as u64, None);
        }
        assert!(complete(m.receiver()), "union de {k} sources");
        assert_eq!(finalized(m.receiver_mut()).unwrap(), e.data);
        let f = m.stats();
        check_balance(&f);
        assert_eq!(f.sources.len(), k);
        for s in &f.sources {
            assert!(s.symbols_new > 0, "{s:?}");
            assert_eq!(s.states_exclusive, s.states);
        }
        assert_eq!(f.states_common, 0);
    }
}

/// Arrivées désordonnées entre deux sources (états mélangés, en retard ou en avance) : le
/// fichier est reconstruit, SHA-256 identique.
#[test]
fn out_of_order_arrivals_still_rebuild_the_file() {
    let dir = tmp();
    let e = emission(dir.path(), 300 * 1024, 4, 200);
    let n = needed(dir.path(), &e);
    let mut order: Vec<usize> = (0..n + 6).collect();
    // Permutation déterministe : blocs de 7 états retournés, puis entrelacement décalé.
    for c in order.chunks_mut(7) {
        c.reverse();
    }
    let mut m = MultiCollector::new(ingest(dir.path()), CollectorLimits::default());
    for (k, &i) in order.iter().enumerate() {
        let src = if (i / 3) % 2 == 0 { A } else { B };
        m.ingest_state(src, &e.states[i]);
        step(m.receiver_mut(), k as u64, None);
    }
    assert!(complete(m.receiver()));
    assert_eq!(finalized(m.receiver_mut()).unwrap(), e.data);
    check_balance(&m.stats());
}

/// Deux émissions différentes mêlées (une par source) : la session retenue ne reçoit jamais un
/// symbole de l'autre étiquette (comptés `symbols_other_emission`), fichier correct ; le
/// manifeste de l'autre émission reste en attente.
#[test]
fn two_mixed_emissions_are_never_merged() {
    let dir = tmp();
    let x = emission(dir.path(), 300 * 1024, 5, 200);
    let y = emission(dir.path(), 200 * 1024, 6, 200);
    let tx = x.states[0].session.tag;
    let ty = y.states[0].session.tag;
    assert_ne!(tx, ty);
    let n = needed(dir.path(), &x);
    let mut m = MultiCollector::new(ingest(dir.path()), CollectorLimits::default());
    // Oracle tenu par le test, indépendant du collecteur : symboles de Y remis alors que X est
    // déjà la session active, et avant.
    let (mut y_after, mut y_before) = (0u64, 0u64);
    for i in 0..n + 2 {
        // Le récepteur ne garde qu'un manifeste en attente (le dernier vu) : Y d'abord, pour
        // que l'accord (donné à X seulement) trouve X en attente au premier tour.
        let k = data_symbols(&y.states[i], y.m);
        if m.receiver().active_tag() == Some(tx) {
            y_after += k;
        } else {
            y_before += k;
        }
        m.ingest_state(B, &y.states[i]);
        m.ingest_state(A, &x.states[i]);
        step(m.receiver_mut(), i as u64, Some(tx));
    }
    assert!(y_before > 0 && y_after > 0);
    assert!(complete(m.receiver()));
    assert_eq!(m.receiver().active_tag(), Some(tx));
    assert_eq!(finalized(m.receiver_mut()).unwrap(), x.data);
    let f = m.stats();
    check_balance(&f);
    let (b, a) = (&f.sources[0], &f.sources[1]);
    assert_eq!((a.source, b.source), (A, B));
    assert_eq!(a.symbols_other_emission, 0);
    // I1 : Y n'est JAMAIS une contribution, ni après l'accord de X (autre émission), ni avant
    // (tampon avant manifeste : potentiel seulement).
    assert_eq!(b.symbols_other_emission, y_after, "{b:?}");
    assert_eq!(b.symbols_buffered, y_before, "{b:?}");
    assert_eq!(b.symbols_new, 0, "{b:?}");
    assert_eq!(b.symbols_stored, 0, "{b:?}");
    assert!(a.symbols_new > 0);
    // Les états de Y ne comptent pas dans l'émission décrite (X).
    assert_eq!(f.emission_tag.as_deref(), Some(hex8(&tx).as_str()));
    assert_eq!(f.states_distinct, (n + 2) as u64);
    assert_eq!(f.states_other_emission, (n + 2) as u64);
    assert_eq!((b.states_exclusive, b.states_shared), (0, 0));
    assert_eq!(b.states_other_emission, (n + 2) as u64);
    assert_eq!(a.states_exclusive, (n + 2) as u64);
    assert_eq!(f.states_common, 0);
    assert_eq!(f.overlap_symbols[0][1], 0);
    assert_eq!(f.overlap_states[0], vec![0, 0]);
    let pm = m
        .receiver()
        .pending_manifest()
        .expect("manifeste de Y en attente");
    assert_eq!(pm.tag, ty);
}

/// Contradiction injectée : même état, un symbole altéré chez la seconde source. Comptée,
/// signalée (première source, autre source, chunk, ESI), et le fichier reste correct.
#[test]
fn contradictory_observation_is_counted_and_reported() {
    let dir = tmp();
    let e = emission(dir.path(), 300 * 1024, 7, 200);
    let n = needed(dir.path(), &e);
    let mut m = MultiCollector::new(ingest(dir.path()), CollectorLimits::default());
    let mut injected = None;
    for i in 0..n + 6 {
        let st = &e.states[i];
        m.ingest_state(A, st);
        if i == 1 {
            // Bloc 1 (données) : un octet du deuxième symbole changé, en-tête intact.
            let mut bad = st.clone();
            let p = &mut bad.blocks[1].payload;
            p[8 + 256 + 17] ^= 0x5A;
            let v = BlockView::parse(&bad.blocks[1].payload, e.m).unwrap();
            let (esi, _) = v.symbols().nth(1).unwrap();
            injected = Some((v.header.chunk, esi));
            let r = m.ingest_state(B, &bad);
            assert_eq!(r.contradictions, 1);
        }
        step(m.receiver_mut(), i as u64, None);
    }
    assert!(complete(m.receiver()));
    assert_eq!(finalized(m.receiver_mut()).unwrap(), e.data);
    let f = m.stats();
    check_balance(&f);
    assert_eq!(f.contradictions, 1);
    assert_eq!(f.sources[0].contradictions, 1);
    assert_eq!(f.sources[1].contradictions, 1);
    let c = &f.contradictions_recent[0];
    let (chunk, esi) = injected.unwrap();
    assert_eq!((c.source_a, c.source_b, c.chunk, c.esi), (A, B, chunk, esi));
    assert_eq!(c.tag.len(), 16);
}

/// Contradiction dont l'exemplaire ALTÉRÉ arrive le premier (chez B), puis la version correcte
/// trois fois chez A et deux fois chez B : UNE contradiction (un symbole distinct), les deux
/// sources impliquées une fois, aucune désignée fautive ; les copies correctes suivantes sont des
/// doublons ordinaires ; le fichier est correct.
#[test]
fn altered_copy_seen_first_gives_one_contradiction() {
    let dir = tmp();
    let e = emission(dir.path(), 300 * 1024, 17, 200);
    let n = needed(dir.path(), &e);
    let mut m = MultiCollector::new(ingest(dir.path()), CollectorLimits::default());
    let mut bad = e.states[1].clone();
    bad.blocks[1].payload[8 + 256 + 17] ^= 0x5A;
    m.ingest_state(A, &e.states[0]);
    step(m.receiver_mut(), 0, None);
    assert_eq!(m.ingest_state(B, &bad).contradictions, 0);
    let mut first = 0;
    for _ in 0..3 {
        first += m.ingest_state(A, &e.states[1]).contradictions;
    }
    for _ in 0..2 {
        first += m.ingest_state(B, &e.states[1]).contradictions;
    }
    assert_eq!(first, 1);
    for (i, st) in e.states.iter().enumerate().take(n + 6).skip(2) {
        m.ingest_state(A, st);
        step(m.receiver_mut(), i as u64, None);
    }
    assert!(complete(m.receiver()));
    assert_eq!(finalized(m.receiver_mut()).unwrap(), e.data);
    let f = m.stats();
    check_balance(&f);
    assert_eq!(f.contradictions, 1);
    assert_eq!(f.contradictions_recent.len(), 1);
    let c = &f.contradictions_recent[0];
    assert_eq!((c.source_a, c.source_b), (B, A));
    assert_eq!(f.sources[0].contradictions, 1);
    assert_eq!(f.sources[1].contradictions, 1);
    // A revoit sa propre version deux fois : doublons de soi, pas de nouvelles contradictions.
    assert!(f.sources[0].symbols_dup_self > 0);
}

/// Sens de « nouveau » avant l'accord : en mode manuel, tant que le manifeste n'est pas accepté,
/// les symboles vont au tampon avant manifeste (`symbols_buffered`, jamais nouveaux) ; après
/// l'accord, les symboles écrits dans la session sont nouveaux. Oracle indépendant : compteurs
/// de `vq-rx` (écritures uniques = écritures à l'arrivée + versement du tampon).
#[test]
fn new_means_written_into_the_active_session() {
    let dir = tmp();
    let e = emission(dir.path(), 300 * 1024, 18, 200);
    let mut m = MultiCollector::new(ingest(dir.path()), CollectorLimits::default());
    for st in e.states.iter().take(3) {
        m.ingest_state(A, st);
    }
    let f = m.stats();
    check_balance(&f);
    let a = &f.sources[0];
    assert!(m.receiver().active_tag().is_none());
    assert_eq!(a.symbols_new, 0, "{a:?}");
    assert_eq!(a.symbols_buffered, a.symbols, "{a:?}");
    let pm = m.receiver().pending_manifest().unwrap();
    m.receiver_mut().confirm(pm.manifest_id).unwrap();
    for st in e.states.iter().skip(3).take(3) {
        m.ingest_state(B, st);
    }
    let f = m.stats();
    check_balance(&f);
    let b = &f.sources[1];
    assert_eq!(b.symbols_new, b.symbols, "{b:?}");
    let c = m.receiver().counters();
    assert!(c.prebuffer_drained > 0);
    let stored: u64 = f.sources.iter().map(|s| s.symbols_stored).sum();
    assert_eq!(stored + c.prebuffer_drained, c.symbols_unique);
}

/// Disparition d'une source en cours de route : rien n'est perdu (octets prouvés jamais en
/// recul), l'autre source termine, SHA-256 identique ; la source arrêtée reste comptée.
#[test]
fn a_vanishing_source_loses_nothing() {
    let dir = tmp();
    let e = emission(dir.path(), 300 * 1024, 8, 300);
    let n = needed(dir.path(), &e);
    let mut m = MultiCollector::new(ingest(dir.path()), CollectorLimits::default());
    let mut verified = 0u64;
    let mut stop_at = None;
    for (i, st) in e.states.iter().enumerate() {
        let src = if stop_at.is_none() && i % 2 == 1 {
            B
        } else {
            A
        };
        m.ingest_state(src, st);
        step(m.receiver_mut(), i as u64, None);
        let v = m.receiver().verified_bytes();
        assert!(v >= verified);
        verified = v;
        if stop_at.is_none() && i >= n / 2 {
            m.end_source(B);
            stop_at = Some(i);
        }
        if complete(m.receiver()) {
            break;
        }
    }
    assert!(complete(m.receiver()));
    assert_eq!(finalized(m.receiver_mut()).unwrap(), e.data);
    let f = m.stats();
    check_balance(&f);
    let b = &f.sources[1];
    assert!(!b.active && b.ended == 1);
    assert!(b.symbols_new > 0);
    assert!(f.sources[0].active);
}

/// Table bornée : au-delà de sa capacité, les doublons deviennent non attribuables, la mémoire
/// ne grandit pas.
#[test]
fn the_symbol_table_stays_bounded() {
    let dir = tmp();
    let e = emission(dir.path(), 300 * 1024, 9, 40);
    let mut m = MultiCollector::new(
        ingest(dir.path()),
        CollectorLimits {
            symbol_window: 64,
            state_window: 2,
        },
    );
    for st in e.states.iter().take(4) {
        m.ingest_state(A, st);
    }
    for st in e.states.iter().take(4) {
        m.ingest_state(B, st);
    }
    let f = m.stats();
    check_balance(&f);
    assert_eq!(f.symbol_window.capacity, 64);
    assert!(f.symbol_window.len <= 64 && f.symbol_window.evicted > 0);
    assert!(f.state_window.len <= 2 && f.state_window.evicted > 0);
    assert!(f.sources[1].symbols_dup_unattributed > 0);
}
