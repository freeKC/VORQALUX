//! La réception FF1 devant le profil universel CANDIDAT (ADR 0023, lot 2). TEST, caméra identité, sans optique.
//!
//! - sans session ouverte, le récepteur ignore le candidat : aucune session, rien de proposé, rien d'écrit ;
//! - une session FF1 en cours ne prend aucun bloc au candidat, mais **elle ne le quitte pas** : elle tente
//!   presque tous ses états. Ce sont les constantes pseudo-aléatoires et le CRC qui la protègent, pas l'octet 0
//!   du bandeau. Constat de la source actuelle, compté ici ; `IND-I8-05` doit le corriger.
//!
//! Cet essai est dans `vq-ff1` pour que la feature `universal-candidate` ne soit nommée par aucune autre crate.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use vq_fast::ff1::{Ff1Receiver, Ff1ReceiverConfig, StateDecoded};
use vq_fast::front::FrameInput;
use vq_ff1::packet::{build_payload, BlockHeader, BlockKind, SYMBOL_LEN};
use vq_ff1::universal::{render_state, Plan, UpHeader, UpType, CANDIDATE};
use vq_ff1::{mixed_flags, Ff1CodeSet, Ff1Geometry, Ff1Header, Ff1Renderer};
use vq_rx::ff1::{ff1_limits, Ff1Ingest};
use vq_rx::{Receiver, RxState};
use vq_sched::{FastConfig, Ff1StateProducer, PolicyChoice, TxConfig, TxSession};
use vq_softfec::prng::SplitMix;

const TAG: [u8; 8] = *b"INCONNU!";

/// Charges bien formées de l'état `counter` : les mêmes sous les deux signaux.
fn payloads(geo: &Ff1Geometry, counter: u32) -> Vec<Vec<u8>> {
    let m = geo.capacity.symbols_per_block;
    let mut rng = SplitMix::new(0x494E_434F ^ (u64::from(counter) << 20));
    (0..geo.capacity.blocks)
        .map(|j| {
            let h = BlockHeader {
                kind: BlockKind::Data,
                first_esi: j as u32 * m as u32,
                chunk: counter % 64,
            };
            let symbols: Vec<[u8; SYMBOL_LEN]> = (0..m)
                .map(|_| std::array::from_fn(|_| rng.next_u64() as u8))
                .collect();
            let mut p = vec![0; geo.payload_len()];
            build_payload(&h, None, &symbols, m, &mut p).unwrap();
            p
        })
        .collect()
}

fn refs(p: &[Vec<u8>]) -> Vec<&[u8]> {
    p.iter().map(Vec::as_slice).collect()
}

/// Image `i` d'une prise à un état de 50 ms par image.
fn frame(luma: &[u8], (width, height): (u16, u16), i: u64) -> FrameInput<'_> {
    FrameInput {
        index: i,
        ts: Some(i as i64 * 50_000_000),
        dropped_before: 0,
        luma,
        width: usize::from(width),
        height: usize::from(height),
    }
}

/// Image d'un état du candidat sur la trame `(L, H, M)`.
fn candidate(screen: (u16, u16, u8), kind: UpType, counter: u32, payloads: &[Vec<u8>]) -> Vec<u8> {
    let h = UpHeader::new(screen, kind, counter, TAG).unwrap();
    render_state(&h, &refs(payloads)).unwrap()
}

// ---------------------------------------------------------------------------------------------------
// Récepteur sans session
// ---------------------------------------------------------------------------------------------------

#[test]
fn a_receiver_that_meets_only_the_candidate_opens_no_session() {
    // Une période entière du programme recommandé, puis les deux autres types universels.
    let plan = CANDIDATE.plan(1280, 720).unwrap();
    let small = (0..16u32).map(|c| ((1280, 720, plan.module), plan.kind_at(c), c));
    let others = [
        ((1920, 1080, 11), UpType::C6_0, 40),
        ((3200, 2000, 20), UpType::C8_0, 41),
    ];
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    for (i, (screen, kind, c)) in small.chain(others).enumerate() {
        let format = kind.kind().format(screen.0, screen.1, screen.2);
        let geo = Ff1Geometry::new(format).unwrap();
        let img = candidate(screen, kind, c, &payloads(&geo, c));
        let s = rx.push_frame(&frame(&img, (screen.0, screen.1), i as u64));
        assert!(!s.frame.invalid_image);
        assert!(s.session.is_none(), "{kind}, état {c}");
        assert!(s.states.is_empty() && s.observed.is_empty());
    }
    assert!(rx.flush().is_empty());
    assert!(rx.geometry().is_none());
}

// ---------------------------------------------------------------------------------------------------
// Session FF1 en cours
// ---------------------------------------------------------------------------------------------------

/// Bilan d'une prise : FF1, puis `shown` états du candidat, puis FF1.
#[derive(Debug, PartialEq)]
struct Outcome {
    /// États du candidat que le récepteur FF1 a tenté de décoder.
    attempted: usize,
    /// Blocs qu'il en a rendus.
    taken: usize,
    /// Blocs FF1 rendus, tous exacts, sur les blocs FF1 émis.
    ff1: (usize, usize),
    /// Session encore ouverte à la dernière image du candidat.
    session_kept: bool,
}

/// Session FF1 des mêmes types, dans le même ordre et sous la même étiquette que le candidat, compteurs
/// contigus : seuls le bandeau et les constantes pseudo-aléatoires distinguent les deux signaux.
fn interrupted(size: (u16, u16), plan: &Plan, mixed: bool, shown: u32) -> Outcome {
    let kinds = match mixed {
        true => vec![plan.universal, UpType::C2_3, UpType::C2_2, UpType::C4_3],
        false => vec![plan.universal],
    };
    let index = |c: u32| match mixed {
        true => kinds.iter().position(|&k| k == plan.kind_at(c)).unwrap(),
        false => 0,
    };
    let geos: Vec<Arc<Ff1Geometry>> = kinds
        .iter()
        .map(|k| {
            let format = k.kind().format(size.0, size.1, plan.module);
            Arc::new(Ff1Geometry::new(format).unwrap())
        })
        .collect();
    let flags = if mixed { mixed_flags(16).unwrap() } else { 0 };
    let mut tx = Ff1Renderer::new_typed(geos.clone(), flags, TAG).unwrap();
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let other = 132..132 + shown;
    let end = other.end + 16;
    let mut states: Vec<StateDecoded> = Vec::new();
    let mut session_kept = false;
    let mut sent = 0;
    for c in 100..end {
        let t = index(c);
        let pl = payloads(&geos[t], c);
        let img = if other.contains(&c) {
            candidate((size.0, size.1, plan.module), kinds[t], c, &pl)
        } else {
            sent += pl.len();
            tx.render_typed(t, c, &refs(&pl)).unwrap().to_vec()
        };
        let s = rx.push_frame(&frame(&img, size, u64::from(c - 100)));
        if c + 1 == other.end {
            session_kept = s.session.is_some();
        }
        states.extend(s.states);
    }
    states.extend(rx.flush());
    let mut out = Outcome {
        attempted: 0,
        taken: 0,
        ff1: (0, sent),
        session_kept,
    };
    for s in &states {
        let c = s.report.counter;
        if other.contains(&c) {
            out.attempted += 1;
            out.taken += s.blocks.len();
        } else {
            let pl = payloads(&geos[index(c)], c);
            assert!(s.blocks.iter().all(|b| b.payload == pl[b.index]));
            out.ff1.0 += s.blocks.len();
        }
    }
    println!(
        "{} × {}, types mêlés {mixed} : {} états du candidat tentés sur {shown}, {} bloc pris",
        size.0, size.1, out.attempted, out.taken
    );
    out
}

/// Vérifie ce qui doit rester vrai (aucun bloc pris, FF1 lu en entier avant et après) et ce qui est un DÉFAUT
/// constaté : la session reste ouverte et au plus deux états du candidat échappent aux tentatives.
fn check(o: &Outcome, shown: usize) {
    assert_eq!(o.taken, 0, "bloc pris au candidat");
    assert_eq!(o.ff1.0, o.ff1.1, "états FF1 perdus");
    assert!(o.attempted <= shown);
    // Quand IND-I8-05 fera quitter la session, ces deux lignes échoueront : écrire alors la borne neuve.
    assert!(o.session_kept);
    assert!(o.attempted + 2 >= shown, "{o:?}");
}

/// Cinq secondes de candidat devant une session à un type : pas d'abandon.
#[test]
fn a_running_ff1_session_attempts_the_candidate_states_but_takes_no_block() {
    let plan = CANDIDATE.plan(1280, 720).unwrap();
    check(&interrupted((1280, 720), &plan, false, 100), 100);
}

/// Session à types mêlés, comme celles des émetteurs publiés, sur les trois familles de trames.
#[test]
fn a_running_mixed_session_takes_no_block_either() {
    for size in [(1280, 720), (1920, 1080), (3200, 2000)] {
        let plan = CANDIDATE.plan(size.0, size.1).unwrap();
        check(&interrupted(size, &plan, true, 32), 32);
    }
}

// ---------------------------------------------------------------------------------------------------
// Chaîne complète : image → `Ff1Receiver` → `Ff1Ingest` → `Receiver` et son magasin
// ---------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum Signal {
    Ff1,
    Candidate,
}

/// Fichiers du dossier `d` et de ses sous-dossiers, avec leur contenu.
fn files(d: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    for e in std::fs::read_dir(d).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            files(&p, out);
        } else {
            out.push((p.display().to_string(), std::fs::read(&p).unwrap()));
        }
    }
    out.sort();
}

/// Joue 12 états du même contenu (vrai carrousel, manifeste compris) sous `signal` ; rend l'ingestion et le contenu du magasin, avant et après.
#[allow(clippy::type_complexity)]
fn play(
    signal: Signal,
    dir: &Path,
) -> (
    Ff1Ingest,
    Vec<(String, Vec<u8>)>,
    Vec<(String, Vec<u8>)>,
    [u8; 8],
) {
    let source = dir.join("source.bin");
    let data: Vec<u8> = (0..100_000u32)
        .map(|i| (i.wrapping_mul(0x9E37_79B1) >> 21) as u8)
        .collect();
    std::fs::write(&source, data).unwrap();
    let config = TxConfig {
        policy: PolicyChoice::P0Carousel,
        ..TxConfig::default()
    };
    let tx = TxSession::open(&source, &config, &mut |_, _| {}, &AtomicBool::new(false)).unwrap();
    let plan = CANDIDATE.plan(1280, 720).unwrap();
    assert_eq!(plan.universal, UpType::C4_0);
    let screen = (1280, 720, plan.module);
    let format = plan.universal.kind().format(1280, 720, plan.module);
    let mut states =
        Ff1StateProducer::new(tx, format, Ff1CodeSet::Decided, FastConfig::default(), 500).unwrap();
    let tag = states.tag();

    let store = dir.join("magasin");
    let rx = Receiver::open(&store, ff1_limits(64)).unwrap();
    let mut ingest = Ff1Ingest::new(rx, Ff1CodeSet::Decided);
    let (mut before, mut after) = (Vec::new(), Vec::new());
    files(&store, &mut before);
    let mut front = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let mut decoded = Vec::new();
    for i in 0..12u64 {
        let st = states.next_state().unwrap();
        let img = match signal {
            Signal::Ff1 => {
                let h = Ff1Header {
                    format,
                    flags: 0,
                    counter: st.counter,
                    tag,
                };
                vq_ff1::render_state(&h, &st.payload_refs()).unwrap()
            }
            Signal::Candidate => {
                let h = UpHeader::new(screen, plan.universal, st.counter, tag).unwrap();
                vq_ff1::universal::render_state(&h, &st.payload_refs()).unwrap()
            }
        };
        decoded.extend(front.push_frame(&frame(&img, (1280, 720), i)).states);
    }
    decoded.extend(front.flush());
    for s in &decoded {
        ingest.ingest_state(s);
    }
    ingest.receiver_mut().poll().unwrap();
    ingest.receiver_mut().flush().unwrap();
    files(&store, &mut after);
    (ingest, before, after, tag)
}

#[test]
fn nothing_is_proposed_nor_written_in_front_of_the_candidate() {
    let dir = tempfile::tempdir().unwrap();
    let (ingest, before, after, _) = play(Signal::Candidate, dir.path());
    assert_eq!(*ingest.stats(), Default::default(), "aucun état remis");
    let rx = ingest.receiver();
    assert_eq!(rx.state(), RxState::Searching);
    assert!(rx.pending_manifest().is_none() && rx.sessions().is_empty());
    assert!(rx.active_tag().is_none());
    assert_eq!(before, after, "magasin inchangé");
}

/// Contrôle positif : l'essai précédent voit bien ce qu'il cherche.
#[test]
fn the_same_states_in_ff1_propose_the_content() {
    let dir = tempfile::tempdir().unwrap();
    let (ingest, _, _, tag) = play(Signal::Ff1, dir.path());
    assert_eq!(ingest.stats().states, 12);
    assert_eq!(
        ingest.stats().state_blocks_decoded,
        ingest.stats().state_blocks
    );
    let rx = ingest.receiver();
    assert_eq!(rx.state(), RxState::AwaitConfirmation);
    let id = rx.pending_manifest().unwrap().manifest_id;
    assert_eq!(id[..8], tag);
}
