//! Lot L4 de l'ADR 0012 (TEST, sans optique) : transport du profil rapide FF1 de bout en bout,
//! fichier → `vq_sched::Ff1StateProducer` (`FastCarousel`) → charges de blocs passées
//! DIRECTEMENT au consommateur `vq_rx::ff1::Ff1Ingest` (aucun rendu, aucun LDPC : un bloc
//! « reçu » est un bloc que le décodeur aurait rendu) → `vq-rx` → fichier final. À chaque fois :
//! SHA-256 identique, ou échec propre attendu (aucune panique).
//!
//! Relecture adverse : fichiers à PLUSIEURS fenêtres (130 chunks, W = 64, rattrapage ρ = 0 et
//! 5 %), configuration exacte de la séance B (120 chunks, une seule fenêtre W = 128, code 3,
//! arrivée en cours de carrousel, motif de pertes en grappes rejoué de la rafale A-r2), blocs
//! ouverts ≤ 2W, et deux sessions entrelacées dans le même consommateur (chaque bloc est rangé
//! sous l'étiquette de SON état). Fichiers temporaires sous CARGO_TARGET_TMPDIR (≤ 35 Mo de source
//! et autant de magasin à la fois), supprimés par `tempfile` même en cas d'échec.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use vq_fast::ff1::packet::{payload_len, BlockHeader, BlockKind, MAX_ESI};
use vq_fast::ff1::{Ff1CodeSet, Ff1Format, Ff1Header, FLAG_MIRE};
use vq_rx::ff1::{ff1_limits, BlockOutcome, BlockRefusal, Ff1Ingest, Ff1IngestStats};
use vq_rx::{ManifestOutcome, ManifestReject, Receiver, RxError};
use vq_sched::{BlockSpec, FastConfig, Ff1StateProducer, PolicyChoice, TxConfig, TxSession};

struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn chance(&mut self, p: f64) -> bool {
        ((self.next_u64() >> 11) as f64 / (1u64 << 53) as f64) < p
    }
    fn fill(&mut self, b: &mut [u8]) {
        for c in b.chunks_mut(8) {
            let v = self.next_u64().to_le_bytes();
            c.copy_from_slice(&v[..c.len()]);
        }
    }
}

/// Écran du rejeu de la rafale du soir (3200 × 2000, M = 20, 2 px).
fn format(code: u8) -> Ff1Format {
    Ff1Format {
        width: 3200,
        height: 2000,
        module: 20,
        cell_px: 2,
        code,
    }
}

fn session(path: &Path) -> TxSession {
    let cfg = TxConfig {
        policy: PolicyChoice::P0Carousel,
        ..TxConfig::default()
    };
    TxSession::open(path, &cfg, &mut |_, _| {}, &AtomicBool::new(false)).expect("session")
}

fn write_source(dir: &Path, size: usize, seed: u64) -> (PathBuf, Vec<u8>) {
    let mut data = vec![0u8; size];
    Rng(seed).fill(&mut data);
    let p = dir.join("source.bin");
    std::fs::write(&p, &data).expect("écriture de la source");
    (p, data)
}

/// Motif de pertes rejoué (format de `research/reports/data/ff1_L4/motifs/`, lu à la compilation) :
/// une ligne par état affiché, `true` = bloc perdu.
fn pattern(csv: &str) -> Vec<Vec<bool>> {
    let mut rows = Vec::new();
    for line in csv.lines().skip(1) {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = line.splitn(4, ',').collect();
        let b: usize = f[1].parse().unwrap();
        let mut row = vec![false; b];
        match f.get(3).map_or("", |x| x.trim()) {
            "" => {}
            "*" => row.fill(true),
            l => {
                for j in l.split(';') {
                    row[j.parse::<usize>().unwrap()] = true;
                }
            }
        }
        rows.push(row);
    }
    rows
}

/// Rafale A-r2 (cadrage 0,843), code 3 : 164 blocs perdus sur 8 791 (1,87 %), en grappes. Copie à
/// l'octet de research/reports/data/ff1_L4/motifs/r2_t8_c3.csv.
const R2_C3: &str = include_str!("vectors/r2_t8_c3.csv");

#[derive(Clone)]
struct Opts {
    code: u8,
    size: usize,
    epsilon: f64,
    window: u32,
    rho_permille: u32,
    max_tours: Option<u32>,
    start: u64,
    block_loss: f64,
    state_loss: f64,
    /// Perte décidée par (état émis, rang du bloc, spécification).
    drop: Option<fn(u64, usize, &BlockSpec) -> bool>,
    duplicate: bool,
    hostile: f64,
    rx_restart: Vec<u32>,
    tx_restart: Vec<u32>,
    max_states: u64,
    seed: u64,
    /// Motif de pertes rejoué (état émis `s` → ligne `(s + décalage) mod lignes`).
    pattern: Option<(Vec<Vec<bool>>, u64)>,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts {
            code: 1,
            size: 1 << 20,
            epsilon: 0.10,
            window: 64,
            rho_permille: 0,
            max_tours: None,
            start: 0,
            block_loss: 0.0,
            state_loss: 0.0,
            drop: None,
            duplicate: false,
            hostile: 0.0,
            rx_restart: Vec::new(),
            tx_restart: Vec::new(),
            max_states: 5_000,
            seed: 1,
            pattern: None,
        }
    }
}

#[derive(Debug)]
struct Outcome {
    /// États observés jusqu'au décodage complet (`None` : budget épuisé).
    states: Option<u64>,
    sha_ok: bool,
    stats: Ff1IngestStats,
    finalize_error: Option<String>,
    /// Blocs ouverts (chunks reçus non vérifiés) au plus.
    max_open: u32,
}

fn add(a: &mut Ff1IngestStats, b: &Ff1IngestStats) {
    a.blocks += b.blocks;
    a.padding += b.padding;
    a.refused_mire += b.refused_mire;
    a.refused_no_tag += b.refused_no_tag;
    a.refused_code += b.refused_code;
    a.refused_length += b.refused_length;
    a.refused_kind += b.refused_kind;
    a.refused_esi += b.refused_esi;
    a.refused_chunk += b.refused_chunk;
    a.manifest_only += b.manifest_only;
    a.manifests += b.manifests;
    a.manifests_rejected += b.manifests_rejected;
    a.symbols += b.symbols;
    a.symbols_stored += b.symbols_stored;
    a.symbols_buffered += b.symbols_buffered;
    a.symbols_duplicate += b.symbols_duplicate;
    a.symbols_for_verified += b.symbols_for_verified;
    a.symbols_other += b.symbols_other;
}

fn hostile_block(rng: &mut Rng, m: usize, chunks: u32) -> Vec<u8> {
    let len = payload_len(m);
    let mut p = vec![0u8; len];
    rng.fill(&mut p);
    match rng.next_u64() % 6 {
        0 => {}
        1 => p.truncate(len - 1 - (rng.next_u64() % 100) as usize),
        2 => p[0] = 3 + (rng.next_u64() % 253) as u8,
        3 => {
            p[0] = 0;
            p[1..4].copy_from_slice(&MAX_ESI.to_be_bytes()[1..]);
        }
        4 => {
            p[0] = 0;
            p[4..8].copy_from_slice(&(chunks + (rng.next_u64() % 9) as u32).to_be_bytes());
        }
        // En-tête forgé DANS le fichier, symboles faux, ESI jamais émis par le carrousel.
        _ => {
            p[0] = 0;
            let esi = 0x00F0_0000 + (rng.next_u64() % 0x1000) as u32;
            p[1..4].copy_from_slice(&esi.to_be_bytes()[1..]);
            let c = (rng.next_u64() % u64::from(chunks)) as u32;
            p[4..8].copy_from_slice(&c.to_be_bytes());
        }
    }
    p
}

fn run(o: &Opts) -> Outcome {
    let dir = tempfile::Builder::new()
        .prefix("vq-ff1-transport-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .expect("tempdir");
    let (src, data) = write_source(dir.path(), o.size, o.seed ^ 0x5EED);
    let mut cfg = FastConfig::with_epsilon(o.epsilon);
    cfg.window = o.window;
    cfg.catchup_permille = o.rho_permille;
    cfg.max_tours = o.max_tours;
    let f = format(o.code);
    let codes = Ff1CodeSet::Decided;
    let mut p =
        Ff1StateProducer::new(session(&src), f, codes, cfg, 0xFFFF_FFF0).expect("producteur");
    let tag = p.tag();
    let chunks = p.session().manifest().chunk_count;
    let m = p.capacity().symbols_per_block;
    let root = dir.path().join("rx");
    let open_rx = || {
        Ff1Ingest::new(
            Receiver::open(&root, ff1_limits(o.window)).expect("rx"),
            codes,
        )
    };
    let mut ing = open_rx();
    let mut acc = Ff1IngestStats::default();
    let mut rng = Rng(o.seed);
    let (mut rx_r, mut tx_r) = (o.rx_restart.clone(), o.tx_restart.clone());
    let mut s = 0u64;
    let mut done = None;
    let mut max_open = 0u32;
    loop {
        let st = p.next_state().expect("état");
        let counter = st.counter;
        if s >= o.start {
            let observed = s - o.start + 1;
            let header = Ff1Header {
                format: f,
                flags: 0,
                counter,
                tag,
            };
            let state_lost = rng.chance(o.state_loss);
            for (j, (payload, spec)) in st.payloads.iter().zip(st.specs).enumerate() {
                let replayed = o.pattern.as_ref().is_some_and(|(rows, off)| {
                    rows[((s + off) % rows.len() as u64) as usize]
                        .get(j)
                        .copied()
                        .unwrap_or(false)
                });
                let lost = state_lost
                    || replayed
                    || rng.chance(o.block_loss)
                    || o.drop.is_some_and(|d| d(s, j, spec));
                if lost {
                    continue;
                }
                ing.ingest_block(&header, payload);
                if o.duplicate {
                    ing.ingest_block(&header, payload);
                }
                if o.hostile > 0.0 && rng.chance(o.hostile) {
                    let h = hostile_block(&mut rng, m, chunks);
                    assert!(matches!(
                        ing.ingest_block(&header, &h),
                        BlockOutcome::Refused(_)
                            | BlockOutcome::Accepted { .. }
                            | BlockOutcome::Padding
                    ));
                }
            }
            let r = ing.receiver_mut();
            r.set_time(observed * 67);
            if let Some(pm) = r.pending_manifest() {
                r.confirm(pm.manifest_id).expect("accord");
            }
            r.run_until_idle().expect("décodage");
            let counts = r.chunk_counts();
            max_open = max_open.max(counts.partial + counts.decoding + counts.quarantined);
            let verified = counts.verified;
            if verified == chunks {
                done = Some(observed);
                break;
            }
            let pct = 100 * verified / chunks;
            if let Some(i) = rx_r.iter().position(|&x| pct >= x) {
                rx_r.remove(i);
                add(&mut acc, ing.stats());
                drop(ing);
                ing = open_rx();
            }
            if let Some(i) = tx_r.iter().position(|&x| pct >= x) {
                tx_r.remove(i);
                let saved = p.save_state();
                let next = (rng.next_u64() as u32) | 1;
                drop(p);
                p = Ff1StateProducer::new(session(&src), f, codes, cfg, 7).expect("producteur");
                p.restore_state(&saved, next).expect("reprise");
            }
            if observed >= o.max_states {
                break;
            }
        }
        s += 1;
    }
    add(&mut acc, ing.stats());
    let mut sha_ok = false;
    let mut finalize_error = None;
    match ing.receiver_mut().finalize() {
        Ok(ff) => {
            let out = std::fs::read(&ff.path).expect("lecture du fichier final");
            sha_ok = out == data;
        }
        Err(e) => finalize_error = Some(e.to_string()),
    }
    Outcome {
        states: done,
        sha_ok,
        stats: acc,
        finalize_error,
        max_open,
    }
}

fn assert_ok(o: &Opts, what: &str) -> Outcome {
    let r = run(o);
    assert!(r.states.is_some(), "{what} : incomplet ({r:?})");
    assert!(r.sha_ok, "{what} : SHA-256 différent ({r:?})");
    r
}

/// Fichier vide, 1 octet, 1 Mio (codes décidés 0 à 3), taille non multiple du chunk.
#[test]
fn sizes_and_every_decided_code_round_trip() {
    for (size, code) in [
        (0usize, 0u8),
        (1, 3),
        (1 << 20, 0),
        (1 << 20, 1),
        (1 << 20, 2),
        (1 << 20, 3),
        (3 * 262_144 + 1000, 1),
    ] {
        let r = assert_ok(
            &Opts {
                code,
                size,
                ..Opts::default()
            },
            &format!("{size} octets, code {code}"),
        );
        // Sans perte : un seul passage suffit (C·K symboles, plus le dernier état entamé).
        let c = (size.div_ceil(262_144)).max(1) as u64;
        let per_state = format(code).capacity().unwrap().data_symbols as u64;
        let bound = (c * 1027).div_ceil(per_state) + 2;
        assert!(r.states.unwrap() <= bound, "{size}/{code} : {r:?}");
        assert_eq!(r.stats.symbols_duplicate, 0);
        assert_eq!(r.stats.manifests_rejected, 0);
    }
}

/// Pertes de blocs indépendantes 0, 1, 3 et 15 % (15 % dépasse ε = 10 % : un second tour).
#[test]
fn independent_block_losses() {
    for (i, p) in [0.0, 0.01, 0.03, 0.15].into_iter().enumerate() {
        assert_ok(
            &Opts {
                size: 6 * 262_144 + 77,
                block_loss: p,
                seed: 11 + i as u64,
                ..Opts::default()
            },
            &format!("pertes {p}"),
        );
    }
}

/// 5 % d'états entièrement perdus ; arrivée en cours de route.
#[test]
fn lost_states_and_late_arrival() {
    assert_ok(
        &Opts {
            size: 5 * 262_144,
            state_loss: 0.05,
            seed: 21,
            ..Opts::default()
        },
        "5 % d'états perdus",
    );
    for start in [1u64, 13, 37] {
        let r = assert_ok(
            &Opts {
                size: 5 * 262_144,
                code: 3,
                start,
                ..Opts::default()
            },
            &format!("arrivée à l'état {start}"),
        );
        assert!(r.stats.manifests > 0);
    }
}

/// Redémarrage de l'émetteur (sauvegarde, nouvelle session, nouveau compteur) et du récepteur
/// (fermeture, réouverture du magasin) à 15, 60 et 95 % : aucun ESI réémis par l'émetteur.
#[test]
fn transmitter_and_receiver_restarts() {
    let r = assert_ok(
        &Opts {
            size: 12 * 262_144,
            code: 2,
            tx_restart: vec![15, 60, 95],
            ..Opts::default()
        },
        "émetteur redémarré",
    );
    assert_eq!(r.stats.symbols_duplicate, 0, "un ESI a été réémis : {r:?}");
    assert_ok(
        &Opts {
            size: 12 * 262_144,
            code: 1,
            rx_restart: vec![15, 60, 95],
            block_loss: 0.01,
            ..Opts::default()
        },
        "récepteur redémarré",
    );
}

/// Blocs dupliqués et blocs hostiles (octets aléatoires, en-têtes forgés) mêlés au flux.
#[test]
fn duplicated_and_hostile_blocks() {
    let r = assert_ok(
        &Opts {
            size: 3 * 262_144 + 5,
            duplicate: true,
            ..Opts::default()
        },
        "doublons",
    );
    assert!(r.stats.symbols_duplicate > 0);
    let r = assert_ok(
        &Opts {
            size: 3 * 262_144 + 5,
            hostile: 0.5,
            block_loss: 0.02,
            seed: 5,
            ..Opts::default()
        },
        "blocs hostiles",
    );
    let s = &r.stats;
    assert!(s.refused_length > 0 && s.refused_kind > 0 && s.refused_esi > 0);
    assert!(s.refused_chunk > 0, "{s:?}");
}

/// Rattrapage seul : sans les cases de données ordinaires (hors bloc 0), le fichier se
/// décode avec les réparations de rattrapage (ESI ≥ 2²³).
#[test]
fn catchup_repairs_alone_decode_the_file() {
    fn drop_main(_: u64, j: usize, spec: &BlockSpec) -> bool {
        j > 0 && matches!(spec, BlockSpec::Data(g) if !g.catchup)
    }
    assert_ok(
        &Opts {
            size: 2 * 262_144,
            rho_permille: 500,
            drop: Some(drop_main),
            ..Opts::default()
        },
        "rattrapage seul",
    );
}

/// Émission bornée à un tour avec 20 % de pertes : le fichier ne peut pas être complet ; après
/// le tour, manifeste seul et bourrage ; échec propre de la finalisation.
#[test]
fn bounded_emission_fails_cleanly() {
    let r = run(&Opts {
        size: 4 * 262_144,
        block_loss: 0.20,
        max_tours: Some(1),
        max_states: 200,
        ..Opts::default()
    });
    assert!(r.states.is_none() && !r.sha_ok);
    assert!(r.stats.padding > 0 && r.stats.manifest_only > 0, "{r:?}");
    assert!(r.finalize_error.is_some());
}

/// Refus propres : mode mire, étiquette nulle, code non admis, longueur fausse, manifeste dont
/// le SHA-256 ne commence pas par l'étiquette de la session, chunk hors fichier.
#[test]
fn incoherent_blocks_are_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (src, _) = write_source(dir.path(), 262_144 + 3, 9);
    let f = format(1);
    let mut p = Ff1StateProducer::new(
        session(&src),
        f,
        Ff1CodeSet::Decided,
        FastConfig::default(),
        1,
    )
    .expect("producteur");
    let tag = p.tag();
    let st = p.next_state().expect("état");
    let b0 = st.payloads[0].clone();
    let b1 = st.payloads[1].clone();
    let rx = Receiver::open(&dir.path().join("rx"), ff1_limits(64)).expect("rx");
    let mut ing = Ff1Ingest::new(rx, Ff1CodeSet::Decided);
    let h = Ff1Header {
        format: f,
        flags: 0,
        counter: 1,
        tag,
    };
    let mire = Ff1Header {
        flags: FLAG_MIRE,
        ..h
    };
    assert_eq!(
        ing.ingest_block(&mire, &b1),
        BlockOutcome::Refused(BlockRefusal::Mire)
    );
    let notag = Ff1Header { tag: [0; 8], ..h };
    assert_eq!(
        ing.ingest_block(&notag, &b1),
        BlockOutcome::Refused(BlockRefusal::NoTag)
    );
    let exp = Ff1Header {
        format: Ff1Format { code: 4, ..f },
        ..h
    };
    assert_eq!(
        ing.ingest_block(&exp, &b1),
        BlockOutcome::Refused(BlockRefusal::Code(4))
    );
    // Même charge annoncée sous le code 3 (m = 6) : longueur incohérente.
    let other = Ff1Header {
        format: Ff1Format { code: 3, ..f },
        ..h
    };
    assert!(matches!(
        ing.ingest_block(&other, &b1),
        BlockOutcome::Refused(BlockRefusal::Length { .. })
    ));
    assert!(matches!(
        ing.ingest_block(&h, &b1[..b1.len() - 1]),
        BlockOutcome::Refused(BlockRefusal::Length { .. })
    ));
    // Étiquette de bandeau différente du manifeste : refusé par vq-rx, aucune session.
    let wrong = Ff1Header {
        tag: *b"AUTRE-ID",
        ..h
    };
    assert!(matches!(
        ing.ingest_block(&wrong, &b0),
        BlockOutcome::Accepted {
            manifest: Some(ManifestOutcome::Rejected(ManifestReject::TagMismatch)),
            ..
        }
    ));
    assert!(ing.receiver().pending_manifest().is_none());
    // Le vrai manifeste : connu, puis un chunk hors fichier (C = 2) est refusé.
    assert!(matches!(
        ing.ingest_block(&h, &b0),
        BlockOutcome::Accepted {
            manifest: Some(ManifestOutcome::AwaitingConfirmation),
            ..
        }
    ));
    let mut far = b1.clone();
    let mut hb = [0u8; 8];
    hb.copy_from_slice(&far[..8]);
    let mut hdr = BlockHeader::from_bytes(&hb).unwrap();
    hdr.chunk = 2;
    far[..8].copy_from_slice(&hdr.to_bytes());
    assert_eq!(
        ing.ingest_block(&h, &far),
        BlockOutcome::Refused(BlockRefusal::Chunk(2))
    );
    hdr.chunk = u32::MAX;
    far[..8].copy_from_slice(&hdr.to_bytes());
    assert_eq!(
        ing.ingest_block(&h, &far),
        BlockOutcome::Refused(BlockRefusal::Chunk(u32::MAX))
    );
    let mut pad = vec![0u8; b1.len()];
    pad[0] = BlockKind::Padding.byte();
    assert_eq!(ing.ingest_block(&h, &pad), BlockOutcome::Padding);
    // Aucun fichier sans accord ni données complètes.
    assert!(matches!(
        ing.receiver_mut().finalize(),
        Err(RxError::NoActiveSession)
    ));
}

/// Fichier à TROIS fenêtres (130 chunks, W = 64 : fenêtres de 43 à 44 chunks), 3 % de pertes
/// indépendantes, sans rattrapage puis avec ρ = 5 % : SHA-256 identique, blocs ouverts ≤ 2W
/// (relecture adverse : changement de fenêtre et rattrapage vers des fenêtres passées n'étaient
/// testés qu'avec le carrousel seul).
#[test]
fn multi_window_file_with_losses_and_catchup() {
    for rho in [0u32, 50] {
        let r = assert_ok(
            &Opts {
                code: 3,
                size: 130 * 262_144 - 999,
                window: 64,
                rho_permille: rho,
                block_loss: 0.03,
                seed: 40 + u64::from(rho),
                max_states: 3_000,
                ..Opts::default()
            },
            &format!("130 chunks, W = 64, ρ = {rho} ‰"),
        );
        assert!(
            r.max_open <= 128,
            "ρ = {rho} ‰ : {} blocs ouverts",
            r.max_open
        );
        assert_eq!(r.stats.refused_chunk, 0);
    }
}

/// Configuration exacte de la séance B : 30 Mio (120 chunks), code 3, une seule fenêtre W = 128
/// (cache de 120 encodeurs, `ff1_limits(128)`), ε = 10 %, carrousel continu, caméra arrivée à
/// l'état 60, motif de pertes en grappes REJOUÉ de la rafale A-r2 (1,87 % de blocs perdus,
/// rejeu coset : pas une trame FF1 filmée). SIMULATION du transport.
#[test]
fn seance_b_configuration_single_window_late_arrival_replayed_losses() {
    let r = assert_ok(
        &Opts {
            code: 3,
            size: 30 << 20,
            window: 128,
            start: 60,
            pattern: Some((pattern(R2_C3), 91)),
            max_states: 2_000,
            ..Opts::default()
        },
        "séance B : 120 chunks, W = 128, arrivée à l'état 60, motif A-r2",
    );
    // Sans perte, 352 états suffisent (lot L4) ; le motif A-r2 en coûte une dizaine.
    let n = r.states.unwrap();
    assert!((352..=400).contains(&n), "{n} états");
    assert!(r.max_open <= 256, "{} blocs ouverts", r.max_open);
    assert_eq!(r.stats.symbols_other, 0, "{:?}", r.stats);
}

/// Deux sessions (deux fichiers, deux étiquettes) dont les états ALTERNENT dans le même
/// consommateur : chaque bloc est rangé sous l'étiquette de SON état, jamais une étiquette
/// courante (invariant du module `vq_rx::ff1`) ; la première session est confirmée et finalisée
/// avec son SHA-256, aucun échec de décodage ni de preuve Merkle, les symboles de la seconde
/// attendent dans le tampon avant manifeste ; la seconde, confirmée ensuite, se finalise aussi
/// avec son SHA-256. Relecture adverse : la mutation « étiquette de la première session
/// connue » survivait à tous les tests.
#[test]
fn interleaved_sessions_keep_their_own_tags() {
    let dir = tempfile::Builder::new()
        .prefix("vq-ff1-two-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .expect("tempdir");
    let fa = dir.path().join("a");
    let fb = dir.path().join("b");
    std::fs::create_dir_all(&fa).unwrap();
    std::fs::create_dir_all(&fb).unwrap();
    let (src_a, data_a) = write_source(&fa, 3 * 262_144 + 11, 71);
    let (src_b, data_b) = write_source(&fb, 2 * 262_144 + 5, 72);
    let f = format(1);
    let codes = Ff1CodeSet::Decided;
    let mut pa = Ff1StateProducer::new(session(&src_a), f, codes, FastConfig::default(), 100)
        .expect("producteur A");
    let mut pb = Ff1StateProducer::new(session(&src_b), f, codes, FastConfig::default(), 900)
        .expect("producteur B");
    let (tag_a, tag_b) = (pa.tag(), pb.tag());
    assert_ne!(tag_a, tag_b);
    let id_a = *pa.session().manifest_id();
    let id_b = *pb.session().manifest_id();
    let (chunks_a, chunks_b) = (
        pa.session().manifest().chunk_count,
        pb.session().manifest().chunk_count,
    );
    assert_eq!((chunks_a, chunks_b), (4, 3));
    let rx = Receiver::open(&dir.path().join("rx"), ff1_limits(64)).expect("rx");
    let mut ing = Ff1Ingest::new(rx, codes);
    let feed = |ing: &mut Ff1Ingest, p: &mut Ff1StateProducer| {
        let tag = p.tag();
        let st = p.next_state().expect("état");
        let h = Ff1Header {
            format: f,
            flags: 0,
            counter: st.counter,
            tag,
        };
        for payload in st.payloads {
            ing.ingest_block(&h, payload);
        }
    };
    let mut done_a = None;
    for i in 0..400u32 {
        feed(&mut ing, &mut pa);
        // Accord pour la session A seulement, état par état (comme `fast-decode` : `vq-rx` ne
        // garde qu'un manifeste en attente, le plus récent).
        let r = ing.receiver_mut();
        if let Some(pm) = r.pending_manifest() {
            if pm.manifest_id == id_a {
                r.confirm(id_a).expect("accord A");
            }
        }
        feed(&mut ing, &mut pb);
        let r = ing.receiver_mut();
        r.run_until_idle().expect("décodage");
        if r.chunk_counts().verified == chunks_a {
            done_a = Some(i);
            break;
        }
    }
    assert!(done_a.is_some(), "A incomplet");
    let r = ing.receiver_mut();
    let c = r.counters().clone();
    assert_eq!(c.decode_fec_failures, 0, "{c:?}");
    assert_eq!(c.merkle_failures, 0, "{c:?}");
    assert_eq!(c.quarantines, 0, "{c:?}");
    assert!(
        c.prebuffer_buffered > 0,
        "symboles de B attendus dans le tampon"
    );
    let fin = r.finalize().expect("finalisation A");
    assert_eq!(std::fs::read(&fin.path).unwrap(), data_a, "SHA-256 de A");
    // Session B : son manifeste revient avec le bloc 0 de chaque état ; accord, puis fin.
    let mut done_b = false;
    for _ in 0..400 {
        feed(&mut ing, &mut pb);
        let r = ing.receiver_mut();
        if let Some(pm) = r.pending_manifest() {
            if pm.manifest_id == id_b {
                r.confirm(id_b).expect("accord B");
            }
        }
        r.run_until_idle().expect("décodage");
        if r.chunk_counts().verified == chunks_b {
            done_b = true;
            break;
        }
    }
    assert!(done_b, "B incomplet");
    let r = ing.receiver_mut();
    assert_eq!(r.counters().merkle_failures, 0);
    assert_eq!(r.counters().decode_fec_failures, 0);
    let fin = r.finalize().expect("finalisation B");
    assert_eq!(std::fs::read(&fin.path).unwrap(), data_b, "SHA-256 de B");
}

/// Lot A5 (ADR 0012, révision FF1-H § 4.3 ; aucun code de `vq-rx` changé) : session à types
/// mêlés G-A (`c2:3x10,c2:0x6` : code 3, m = 6 ; code 0, m = 3) dans le même consommateur.
/// Chaque bloc est lu avec le `m` du code de SON état (bandeau de l'état : format du type,
/// drapeaux de la session mêlée) : aucun refus de longueur ni de code, SHA-256 identique. Un
/// récepteur limité au type robuste (code 0, 6 états sur 16) reconstruit aussi le fichier seul.
#[test]
fn mixed_session_with_two_m_round_trips() {
    use vq_fast::ff1::Ff1Program;
    let program = Ff1Program::parse("c2:3x10,c2:0x6", Ff1CodeSet::Decided).expect("programme");
    let robust = program.most_robust();
    assert_eq!(program.entries()[robust].kind.code, 0);
    let ms: Vec<usize> = program
        .capacities(3200, 2000, 20)
        .unwrap()
        .iter()
        .map(|c| c.symbols_per_block)
        .collect();
    assert_eq!(ms, vec![6, 3], "deux m");
    for only_robust in [false, true] {
        let dir = tempfile::Builder::new()
            .prefix("vq-ff1-mixed-")
            .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
            .expect("tempdir");
        let (src, data) = write_source(dir.path(), (1 << 20) + 333, 81);
        let codes = Ff1CodeSet::Decided;
        let mut p = Ff1StateProducer::with_program(
            session(&src),
            &program,
            3200,
            2000,
            20,
            FastConfig::default(),
            u32::MAX - 40,
        )
        .expect("producteur");
        let (tag, flags) = (p.tag(), p.flags());
        assert_eq!(flags, program.flags());
        let chunks = p.session().manifest().chunk_count;
        let rx = Receiver::open(&dir.path().join("rx"), ff1_limits(64)).expect("rx");
        let mut ing = Ff1Ingest::new(rx, codes);
        let mut seen_m = [0usize; 2];
        let mut done = None;
        for s in 0..3000u32 {
            let st = p.next_state().expect("état");
            assert_eq!(st.kind, program.type_index_at(st.counter));
            assert_eq!(
                st.format,
                program.type_at(st.counter).format(3200, 2000, 20)
            );
            if only_robust && st.kind != robust {
                continue;
            }
            let h = Ff1Header {
                format: st.format,
                flags,
                counter: st.counter,
                tag,
            };
            for payload in st.payloads {
                assert_eq!(payload.len(), payload_len(ms[st.kind]));
                assert!(matches!(
                    ing.ingest_block(&h, payload),
                    BlockOutcome::Accepted { .. } | BlockOutcome::Padding
                ));
            }
            seen_m[st.kind] += 1;
            let r = ing.receiver_mut();
            if let Some(pm) = r.pending_manifest() {
                r.confirm(pm.manifest_id).expect("accord");
            }
            r.run_until_idle().expect("décodage");
            if r.chunk_counts().verified == chunks {
                done = Some(s);
                break;
            }
        }
        assert!(done.is_some(), "incomplet (robuste seul : {only_robust})");
        let st = *ing.stats();
        assert_eq!(
            (
                st.refused_length,
                st.refused_code,
                st.refused_kind,
                st.refused_esi
            ),
            (0, 0, 0, 0),
            "{st:?}"
        );
        assert!(seen_m[robust] > 0);
        assert_eq!(seen_m[1 - robust] > 0, !only_robust);
        let fin = ing.receiver_mut().finalize().expect("finalisation");
        assert_eq!(std::fs::read(&fin.path).unwrap(), data, "SHA-256");
    }
}
