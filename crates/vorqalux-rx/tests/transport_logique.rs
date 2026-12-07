//! Tests d'intégration de la façade `vorqalux-rx` (étape MIG-1a), en transport LOGIQUE, sans
//! optique (TEST) : la réception passe par la façade seule (aucun import de `vq_rx`, `vq_fast`,
//! `vq_phy` ni `vq_wire` dans ce fichier). Le flux est fabriqué par l'émetteur logique existant
//! (`vq-sched`, dépendance de développement admise par la règle DEP-5) ; les types qu'il échange
//! avec le récepteur (`Lane`, `PacketV1`, `Ff1Format`, `Ff1CodeSet`) sont pris dans la façade,
//! ce qui vérifie au passage qu'elle réexporte les types d'origine sans enveloppe.
//!
//! 1. P0 : fichier de 3 chunks, paquets V1 de la voie B du carrousel P0, 10 % de pertes et
//!    quelques doublons, consentement, finalisation, octets identiques (SHA-256 vérifié par
//!    `finalize`).
//! 2. FF1 : fichier de 3 chunks, charges de blocs du producteur d'états FF1 (code 1) passées
//!    directement à `Ff1Ingest`, 5 % de blocs perdus ; un bloc annoncé sous le code
//!    expérimental 4 est refusé avec le jeu de codes par défaut.
//! 3. Chemins optiques, sans optique : une image noire passe par le démodulateur P0, le
//!    récepteur FF1 hors ligne et le pipeline FF1 temps réel, tous nommés par la façade seule ;
//!    aucun écran n'est trouvé et aucun état n'est décodé (contrôle de plomberie des réexports
//!    `frame`, `p0`, `ff1` et `ff1::realtime`, pas un essai de décodage).
//!
//! Fichiers temporaires sous CARGO_TARGET_TMPDIR (quelques Mio), supprimés par `tempfile`.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use vorqalux_rx::ff1::realtime::{Ff1Realtime, FramePlane, RealtimeConfig, Submit};
use vorqalux_rx::ff1::{
    ff1_limits, BlockOutcome, BlockRefusal, Ff1CodeSet, Ff1Format, Ff1Header, Ff1Ingest,
    Ff1Receiver, Ff1ReceiverConfig, FrameInput,
};
use vorqalux_rx::frame::{FrameMeta, SourceKind};
use vorqalux_rx::p0::{CaptureStatus, DemodConfig, Demodulator, Lane};
use vorqalux_rx::wire::PacketV1;
use vorqalux_rx::{Limits, Receiver, RxState};
use vq_sched::{FastConfig, Ff1StateProducer, PolicyChoice, TxConfig, TxSession};

/// SplitMix64 déterministe (données et pertes).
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

/// Trois chunks de 256 Kio, le dernier incomplet.
const TAILLE: usize = 600_000;

fn source(dir: &Path, seed: u64) -> (PathBuf, Vec<u8>) {
    let mut data = vec![0u8; TAILLE];
    Rng(seed).fill(&mut data);
    let p = dir.join("source.bin");
    std::fs::write(&p, &data).expect("écriture de la source");
    (p, data)
}

fn tempdir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("vorqalux-rx-facade-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .expect("dossier temporaire")
}

/// Finalise et compare le fichier publié à la source.
fn verifier_fichier(rx: &mut Receiver, data: &[u8]) {
    assert_eq!(rx.state(), RxState::FinalVerify);
    let done = rx.finalize().expect("finalisation");
    assert_eq!(rx.state(), RxState::Complete);
    assert_eq!(done.size, data.len() as u64);
    let got = std::fs::read(&done.path).expect("lecture du fichier publié");
    assert!(got == data, "fichier publié différent de la source");
}

#[test]
fn p0_paquets_v1_par_la_facade() {
    let dir = tempdir();
    let (src, data) = source(dir.path(), 0x0F0C_ADE0);
    let mut tx = TxSession::open_default(&src).expect("session d'émission");
    let chunks = tx.manifest().chunk_count;
    assert_eq!(chunks, 3);

    let mut rx = Receiver::open(&dir.path().join("rx"), Limits::default()).expect("récepteur");
    let mut rng = Rng(7);
    let mut confirmed = false;
    let mut done = false;
    // Budget large : environ 19 000 fragments utiles, plus les réparations et le manifeste.
    for t in 0..200_000u64 {
        let pkt: PacketV1 = tx.next_packet(Lane::B).expect("paquet");
        if rng.chance(0.10) {
            continue;
        }
        rx.set_time(t);
        rx.ingest_v1(&pkt);
        if rng.chance(0.02) {
            rx.ingest_v1(&pkt);
        }
        if !confirmed {
            if let Some(m) = rx.pending_manifest() {
                assert_eq!(rx.state(), RxState::AwaitConfirmation);
                assert_eq!(m.file_size, TAILLE as u64);
                assert_eq!(m.name, "source.bin");
                rx.confirm(m.manifest_id).expect("accord");
                confirmed = true;
            }
        }
        if t % 64 == 0 {
            rx.poll().expect("décodage");
            if rx.chunk_counts().verified == chunks {
                done = true;
                break;
            }
        }
    }
    assert!(confirmed, "manifeste jamais présenté");
    rx.run_until_idle().expect("décodage final");
    assert!(
        done || rx.chunk_counts().verified == chunks,
        "transfert incomplet : {:?}",
        rx.chunk_counts()
    );
    verifier_fichier(&mut rx, &data);
}

#[test]
fn ff1_blocs_par_la_facade() {
    let dir = tempdir();
    let (src, data) = source(dir.path(), 0xF1F1_0001);
    let session = TxSession::open(
        &src,
        &TxConfig {
            policy: PolicyChoice::P0Carousel,
            ..TxConfig::default()
        },
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .expect("session d'émission");
    // Écran du rejeu de la rafale du soir (3200 × 2000, M = 20, 2 px), code 1 (jeu décidé).
    let format = Ff1Format {
        width: 3200,
        height: 2000,
        module: 20,
        cell_px: 2,
        code: 1,
    };
    let codes = Ff1CodeSet::Decided;
    let mut cfg = FastConfig::with_epsilon(0.10);
    cfg.window = 64;
    let mut p =
        Ff1StateProducer::new(session, format, codes, cfg, 0x0000_1234).expect("producteur");
    let tag = p.tag();
    let chunks = p.session().manifest().chunk_count;
    assert_eq!(chunks, 3);

    let rx = Receiver::open(&dir.path().join("rx"), ff1_limits(cfg.window)).expect("récepteur");
    let mut ing = Ff1Ingest::new(rx, codes);
    let mut rng = Rng(11);
    let mut refus_code_4 = false;
    let mut done = false;
    for s in 0..2_000u64 {
        let st = p.next_state().expect("état");
        let header = Ff1Header {
            format: st.format,
            flags: 0,
            counter: st.counter,
            tag,
        };
        for payload in st.payloads {
            if rng.chance(0.05) {
                continue;
            }
            ing.ingest_block(&header, payload);
            if !refus_code_4 {
                // Code expérimental 4 : hors du jeu par défaut, refus propre et compté.
                let mut h4 = header;
                h4.format.code = 4;
                assert_eq!(
                    ing.ingest_block(&h4, payload),
                    BlockOutcome::Refused(BlockRefusal::Code(4))
                );
                refus_code_4 = true;
            }
        }
        let r = ing.receiver_mut();
        r.set_time(s * 67);
        if let Some(m) = r.pending_manifest() {
            assert_eq!(m.file_size, TAILLE as u64);
            r.confirm(m.manifest_id).expect("accord");
        }
        r.run_until_idle().expect("décodage");
        if r.chunk_counts().verified == chunks {
            done = true;
            break;
        }
    }
    assert!(
        done,
        "transfert FF1 incomplet : {:?}",
        ing.receiver().chunk_counts()
    );
    assert!(refus_code_4);
    assert_eq!(ing.stats().refused_code, 1);
    verifier_fichier(ing.receiver_mut(), &data);
}

#[test]
fn chemins_optiques_par_la_facade() {
    const L: u32 = 640;
    const H: u32 = 480;
    let noir = vec![0u8; (L * H) as usize];

    // P0 : image noire, aucun écran localisé.
    let meta = FrameMeta::packed8(0, L, H, SourceKind::Synthetic);
    let mut demod = Demodulator::new(DemodConfig::default());
    let rapport = demod.decode_capture(&noir, &meta);
    assert!(
        !matches!(rapport.status, CaptureStatus::Locked),
        "écran localisé sur une image noire : {:?}",
        rapport.status
    );

    // FF1 hors ligne : aucun état décodé.
    let mut ff1 = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let pas = ff1.push_frame(&FrameInput {
        index: 0,
        ts: Some(0),
        dropped_before: 0,
        luma: &noir,
        width: L as usize,
        height: H as usize,
    });
    assert!(pas.states.is_empty());

    // FF1 temps réel : l'image est acceptée, puis le pipeline s'arrête proprement.
    let mut rt = Ff1Realtime::start(RealtimeConfig::default()).expect("démarrage du pipeline");
    let r = rt.submit(FramePlane {
        luma: &noir,
        width: L as usize,
        height: H as usize,
        row_stride: L as usize,
        index: 0,
        ts: Some(0),
        dropped_before: 0,
    });
    assert_eq!(r, Submit::Accepted);
    let stats = rt.finish();
    assert_eq!(stats.submitted, 1);
    assert_eq!(stats.accepted, 1);
}
