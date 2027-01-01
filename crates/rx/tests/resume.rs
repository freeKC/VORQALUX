//! T07 reprise : arrêt (drop sans finaliser) ou crash simulé (troncatures arbitraires du
//! journal et des segments) à ~15/60/95 %, puis réouverture et fin du transfert.

mod common;

use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

use common::{check_decode_counters, random_bytes, Feeder, Plan, Rng, Tx};
use vq_rx::{ChunkState, IngestOutcome, Limits, ManifestOutcome, Receiver, ResumeRule, RxState};

const CHUNKS: u32 = 20;

fn source(dir: &Path, seed: u64) -> (Vec<u8>, Tx) {
    let data = random_bytes(CHUNKS as usize * 262_144 - 1234, seed);
    let tx = Tx::from_bytes(dir, "reprise.bin", &data);
    (data, tx)
}

/// Sans pertes : chaque bloc est reconstruit par concaténation de ses sources. Les pertes et
/// le décodage RaptorQ sont couverts par tests/transfer.rs ; ici on teste la reprise, et le
/// profil dev du workspace rend chaque décodage RaptorQ ~1000 fois plus lent (assertions de
/// débogage de la crate raptorq).
fn plan(seed: u64, stop: Option<u32>) -> Plan {
    Plan {
        loss: 0.0,
        dup: 0.1,
        window: 32,
        seed,
        stop_at_verified: stop,
        poll_every: usize::MAX,
        ..Plan::default()
    }
}

fn verified_blocks(rx: &Receiver, c: u32) -> Vec<u32> {
    (0..c)
        .filter(|&b| rx.chunk_state(b) == Some(ChunkState::Verified))
        .collect()
}

/// Blocs des entrées Verified du journal, dans l'ordre (format documenté dans commits.rs).
fn logged_blocks(log: &[u8]) -> Vec<(u32, usize)> {
    let mut out = Vec::new();
    let mut pos = 52;
    while pos + 4 <= log.len() {
        let len = u32::from_be_bytes(log[pos..pos + 4].try_into().expect("len")) as usize;
        let end = pos + 8 + len;
        if end > log.len() {
            break;
        }
        if log[pos + 4] == 1 {
            let block = u32::from_be_bytes(log[pos + 8..pos + 12].try_into().expect("bloc"));
            out.push((block, end));
        }
        pos = end;
    }
    out
}

fn segments(dir: &Path) -> Vec<PathBuf> {
    match fs::read_dir(dir.join("symbols")) {
        Ok(rd) => rd
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "seg"))
            .collect(),
        Err(_) => Vec::new(),
    }
}

fn truncate(path: &Path, len: u64) {
    let f = OpenOptions::new()
        .write(true)
        .open(path)
        .expect("ouverture");
    f.set_len(len).expect("troncature");
}

fn finish(rx: &mut Receiver, tx: &mut Tx, data: &[u8], seed: u64) {
    let mut f = Feeder::new(rx, tx, plan(seed, None));
    f.send_manifest();
    assert!(
        f.run(tx),
        "reprise incomplète : {:?}",
        f.rx.snapshot().chunks
    );
    let done = rx.finalize().expect("finalisation");
    assert_eq!(done.sha256, vq_content::sha256(data));
    assert!(fs::read(&done.path).expect("lecture") == data);
    check_decode_counters(rx);
}

fn interrupted(fraction: f64, crash: bool, seed: u64) {
    let dir = tempfile::tempdir().expect("tempdir");
    let (data, mut tx) = source(dir.path(), seed);
    let root = dir.path().join("rx");
    let target = ((fraction * f64::from(CHUNKS)).round() as u32).clamp(1, CHUNKS - 1);

    // Phase 1 : réception jusqu'à `target` chunks vérifiés, puis symboles d'un bloc partiel.
    let mut rx = Receiver::open(&root, Limits::default()).expect("open");
    common::announce(&mut rx, &tx);
    let mut f = Feeder::new(&mut rx, &tx, plan(seed, Some(target)));
    assert!(!f.run(&mut tx));
    let before = verified_blocks(&rx, CHUNKS);
    assert!(before.len() as u32 >= target);
    let partial = (0..CHUNKS)
        .find(|b| !before.contains(b))
        .expect("bloc non vérifié");
    for esi in (0..tx.k()).step_by(3) {
        let s = tx.symbol(partial, esi);
        rx.ingest_symbol(tx.tag, partial, esi, &s);
    }
    rx.poll().expect("poll");
    let session = rx.session_dir().expect("session");
    drop(rx);

    let log_path = session.join("commits.log");
    let log = fs::read(&log_path).expect("journal");
    let logged = logged_blocks(&log);
    assert_eq!(logged.len(), before.len(), "une entrée par chunk vérifié");
    let mut expected: Vec<u32> = before.clone();
    if crash {
        // Crash simulé : journal et segments tronqués à des longueurs arbitraires.
        let mut rng = Rng::new(seed ^ 0xc0ffee);
        let cut = rng.below(log.len() as u64 + 1);
        truncate(&log_path, cut);
        expected = logged
            .iter()
            .filter(|(_, end)| *end as u64 <= cut && cut >= 52)
            .map(|(b, _)| *b)
            .collect();
        for seg in segments(&session) {
            let len = fs::metadata(&seg).expect("segment").len();
            truncate(&seg, rng.below(len + 1));
        }
    }
    expected.sort_unstable();
    if crash {
        eprintln!(
            "crash simulé (graine {seed}) : {} chunks vérifiés avant, {} conservés par le journal tronqué",
            before.len(),
            expected.len()
        );
    }

    // Phase 2 : réouverture ; la session est reprise dès que son manifeste est revu.
    let mut rx = Receiver::open(&root, Limits::default()).expect("réouverture");
    assert_eq!(rx.state(), RxState::Searching);
    assert_eq!(rx.sessions().len(), 1);
    let mut outcome = None;
    for p in tx.manifest_packets() {
        outcome = Some(rx.ingest_v1(&p));
    }
    assert_eq!(
        outcome,
        Some(IngestOutcome::Manifest(ManifestOutcome::Resumed))
    );
    assert!(
        rx.pending_manifest().is_none(),
        "reprise sans nouvelle confirmation"
    );
    assert_eq!(
        verified_blocks(&rx, CHUNKS),
        expected,
        "chunks vérifiés conservés"
    );
    let snap = rx.snapshot();
    assert_eq!(snap.counters.sessions_resumed, 1);
    if !crash {
        assert_eq!(snap.counters.commit_tail_truncated_bytes, 0);
        assert!(
            snap.counters.segment_records_recovered > 0,
            "les symboles du bloc partiel sont retrouvés"
        );
        assert_eq!(rx.chunk_state(partial), Some(ChunkState::Partial));
    }
    finish(&mut rx, &mut tx, &data, seed + 1);
}

#[test]
fn t07_drop_at_15_percent() {
    interrupted(0.15, false, 101);
}

#[test]
fn t07_drop_at_60_percent() {
    interrupted(0.60, false, 102);
}

#[test]
fn t07_drop_at_95_percent() {
    interrupted(0.95, false, 103);
}

#[test]
fn t07_crash_truncation_at_15_60_95_percent() {
    for (i, frac) in [0.15, 0.60, 0.95].into_iter().enumerate() {
        for round in 0..2u64 {
            interrupted(frac, true, 200 + 10 * i as u64 + round);
        }
    }
}

#[test]
fn reverify_on_open_detects_altered_part_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (data, mut tx) = source(dir.path(), 300);
    let root = dir.path().join("rx");
    let mut rx = Receiver::open(&root, Limits::default()).expect("open");
    common::announce(&mut rx, &tx);
    let mut f = Feeder::new(&mut rx, &tx, plan(300, Some(6)));
    f.run(&mut tx);
    let before = verified_blocks(&rx, CHUNKS);
    let session = rx.session_dir().expect("session");
    drop(rx);
    // Altération d'un octet d'un chunk vérifié (support défaillant, manipulation externe).
    let victim = before[0];
    let part = session.join("file.part");
    let mut bytes = fs::read(&part).expect("file.part");
    bytes[victim as usize * 262_144 + 10] ^= 0x01;
    fs::write(&part, &bytes).expect("écriture");

    let limits = Limits {
        reverify_on_open: true,
        ..Limits::default()
    };
    let mut rx = Receiver::open(&root, limits.clone()).expect("réouverture");
    rx.resume_session(tx.id()).expect("reprise explicite");
    let c = rx.counters().clone();
    assert_eq!(c.reverify_checked, before.len() as u64);
    assert_eq!(c.reverify_failures, 1);
    assert_eq!(c.chunks_revoked, 1);
    assert_ne!(rx.chunk_state(victim), Some(ChunkState::Verified));
    assert_eq!(verified_blocks(&rx, CHUNKS).len(), before.len() - 1);
    drop(rx);
    // La révocation est durable : sans revérification, le chunk reste non vérifié.
    let mut rx = Receiver::open(&root, Limits::default()).expect("réouverture");
    rx.resume_session(tx.id()).expect("reprise");
    assert_ne!(rx.chunk_state(victim), Some(ChunkState::Verified));
    finish(&mut rx, &mut tx, &data, 301);
}

#[test]
fn completed_session_reopens_as_complete() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = random_bytes(300_000, 5);
    let mut tx = Tx::from_bytes(dir.path(), "fin.bin", &data);
    let root = dir.path().join("rx");
    let mut rx = Receiver::open(&root, Limits::default()).expect("open");
    common::announce(&mut rx, &tx);
    finish(&mut rx, &mut tx, &data, 6);
    let done = rx.finalize().expect("final");
    drop(rx);
    let limits = Limits {
        reverify_on_open: true,
        ..Limits::default()
    };
    let mut rx = Receiver::open(&root, limits).expect("réouverture");
    assert_eq!(
        rx.ingest_manifest(tx.tag, &tx.bytes),
        IngestOutcome::Manifest(ManifestOutcome::Resumed)
    );
    assert_eq!(rx.state(), RxState::Complete);
    assert_eq!(rx.finalize().expect("final"), done);
    let s = tx.symbol(0, 0);
    assert_eq!(
        rx.ingest_symbol(tx.tag, 0, 0, &s),
        IngestOutcome::Symbol(vq_rx::SymbolOutcome::SessionComplete)
    );
}

#[test]
fn completed_session_with_removed_final_file_is_not_silently_restarted() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = random_bytes(3 * 262_144 - 17, 7);
    let mut tx = Tx::from_bytes(dir.path(), "x.bin", &data);
    let root = dir.path().join("rx");
    let mut rx = Receiver::open(&root, Limits::default()).expect("open");
    common::announce(&mut rx, &tx);
    finish(&mut rx, &mut tx, &data, 8);
    let done = rx.finalize().expect("final");
    let session = rx.session_dir().expect("session");
    drop(rx);
    // L'application a exporté puis supprimé sa copie interne.
    fs::remove_file(&done.path).expect("suppression du fichier final");
    let log_len = fs::metadata(session.join("commits.log"))
        .expect("journal")
        .len();

    let mut rx = Receiver::open(&root, Limits::default()).expect("réouverture");
    let out = rx.ingest_manifest(tx.tag, &tx.bytes);
    assert_eq!(out, IngestOutcome::Manifest(ManifestOutcome::Resumed));
    assert_eq!(
        rx.state(),
        RxState::Complete,
        "l'état COMPLETE est conservé"
    );
    let snap = rx.snapshot();
    assert_eq!(snap.counters.chunks_revoked, 0);
    assert_eq!(snap.chunks.verified, tx.c());
    assert!(
        !session.join("file.part").exists(),
        "aucune réallocation de S"
    );
    assert_eq!(
        fs::metadata(session.join("commits.log"))
            .expect("journal")
            .len(),
        log_len,
        "journal inchangé"
    );
    // Le fichier publié manque : signalé, jamais recréé en silence.
    assert!(rx.finalize().is_err());
    let s = tx.symbol(0, 0);
    assert_eq!(
        rx.ingest_symbol(tx.tag, 0, 0, &s),
        IngestOutcome::Symbol(vq_rx::SymbolOutcome::SessionComplete)
    );
    drop(rx);
    assert!(!session.join("file.part").exists());
}

#[test]
fn final_sha_mismatch_reverifies_and_revokes_bad_chunk() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (data, mut tx) = source(dir.path(), 400);
    let root = dir.path().join("rx");
    let mut rx = Receiver::open(&root, Limits::default()).expect("open");
    common::announce(&mut rx, &tx);
    let mut f = Feeder::new(&mut rx, &tx, plan(400, None));
    assert!(f.run(&mut tx));
    assert_eq!(rx.state(), RxState::FinalVerify);
    // Altération locale d'un chunk déjà commité (support défaillant).
    let victim = 3u32;
    let part = rx.session_dir().expect("session").join("file.part");
    {
        use std::io::{Read, Seek, SeekFrom, Write};
        let mut f = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&part)
            .expect("file.part");
        let at = u64::from(victim) * 262_144 + 10;
        let mut b = [0u8; 1];
        f.seek(SeekFrom::Start(at)).expect("seek");
        f.read_exact(&mut b).expect("lecture");
        b[0] ^= 1;
        f.seek(SeekFrom::Start(at)).expect("seek");
        f.write_all(&b).expect("écriture");
        f.sync_all().expect("fsync");
    }
    let r = rx.finalize();
    assert!(r.is_err(), "rien n'est publié : {r:?}");
    let c = rx.counters().clone();
    assert_eq!(c.chunks_revoked, 1, "{c:?}");
    assert_eq!(c.reverify_failures, 1, "{c:?}");
    assert_ne!(rx.chunk_state(victim), Some(ChunkState::Verified));
    assert_eq!(rx.state(), RxState::Receiving);
    assert!(!rx.session_dir().expect("session").join("final").exists());
    // La révocation est durable ; le chunk est reçu de nouveau et le fichier final est exact.
    drop(rx);
    let mut rx = Receiver::open(&root, Limits::default()).expect("réouverture");
    rx.resume_session(tx.id()).expect("reprise");
    assert_ne!(rx.chunk_state(victim), Some(ChunkState::Verified));
    finish(&mut rx, &mut tx, &data, 401);
}

/// Reprise soumise à l'accord (`set_resume_needs_confirmation`, ABI C 3.0, ADR 0018) : la session
/// persistée revue n'est PAS reprise d'elle-même ; elle est proposée en attente, marquée
/// reprenable, et ne reprend qu'à la confirmation. Sans le réglage : reprise automatique.
#[test]
fn persisted_session_waits_for_confirmation_when_asked() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = random_bytes(300_000, 11);
    let tx = Tx::from_bytes(dir.path(), "accord.bin", &data);
    let root = dir.path().join("rx");
    let mut rx = Receiver::open(&root, Limits::default()).expect("open");
    common::announce(&mut rx, &tx);
    drop(rx);

    let mut rx = Receiver::open(&root, Limits::default()).expect("réouverture");
    rx.set_resume_needs_confirmation(true);
    assert_eq!(
        rx.ingest_manifest(tx.tag, &tx.bytes),
        IngestOutcome::Manifest(ManifestOutcome::AwaitingConfirmation)
    );
    assert_eq!(rx.state(), RxState::AwaitConfirmation);
    assert!(
        rx.session_dir().is_none(),
        "aucune session active avant l'accord"
    );
    let pending = rx.pending_manifest().expect("offre en attente");
    assert!(pending.resumable, "offre marquée reprenable");
    rx.confirm(pending.manifest_id).expect("accord");
    assert!(rx.session_dir().is_some(), "session reprise après l'accord");
    drop(rx);

    let mut rx = Receiver::open(&root, Limits::default()).expect("réouverture 2");
    assert_eq!(
        rx.ingest_manifest(tx.tag, &tx.bytes),
        IngestOutcome::Manifest(ManifestOutcome::Resumed),
        "réglage par défaut : reprise automatique inchangée"
    );
}

/// Règle `AutoUnlessOffered` (ABI C 3.5) : reprise seule du premier contenu, jamais d'un contenu mis en
/// attente ni après une session, même terminée ; échec de reprise : mis en attente, l'accord rend
/// l'erreur. La règle historique `Auto`, celle de l'ancien pont Android (0.3.5), ne
/// change pas.
#[test]
fn automatic_resume_never_overrides_a_question() {
    let dir = tempfile::tempdir().expect("tempdir");
    let a = Tx::from_bytes(dir.path(), "a.bin", &random_bytes(300_000, 12));
    let b = Tx::from_bytes(dir.path(), "b.bin", &random_bytes(300_000, 13));
    let root = dir.path().join("rx");
    let open = |rule| {
        let mut rx = Receiver::open(&root, Limits::default()).expect("open");
        rx.set_resume_rule(rule);
        rx
    };
    let see = |rx: &mut Receiver, tx: &Tx| rx.ingest_manifest(tx.tag, &tx.bytes);
    let seen = IngestOutcome::Manifest;
    for tx in [&a, &b] {
        common::announce(&mut open(ResumeRule::Ask), tx);
    }

    // Session en cours : le second contenu attend, et attendra encore une fois la place libre.
    let mut rx = open(ResumeRule::AutoUnlessOffered);
    assert_eq!(see(&mut rx, &a), seen(ManifestOutcome::Resumed));
    assert_eq!(see(&mut rx, &b), seen(ManifestOutcome::OtherSessionActive));
    assert!(rx.pending_manifest().expect("b en attente").resumable);
    drop(rx);

    // Reprise impossible : en attente, l'accord dit pourquoi, et rien ne reprend ensuite tout seul.
    let symbols = root.join("sessions").join(hexa(&a.id())).join("symbols");
    fs::remove_dir_all(&symbols).expect("symboles retirés");
    fs::write(&symbols, b"x").expect("fichier à la place du dossier");
    let mut rx = open(ResumeRule::AutoUnlessOffered);
    assert_eq!(see(&mut rx, &a), seen(ManifestOutcome::ResumeFailed));
    assert_eq!(rx.state(), RxState::AwaitConfirmation);
    assert!(rx.confirm(a.id()).is_err());
    assert_eq!(
        see(&mut rx, &a),
        seen(ManifestOutcome::AwaitingConfirmation)
    );
    drop(rx);

    // Règle historique : même panne, aucune mise en attente (comportement gardé).
    let mut rx = open(ResumeRule::Auto);
    assert_eq!(see(&mut rx, &a), seen(ManifestOutcome::ResumeFailed));
    assert!(rx.pending_manifest().is_none());
}

fn hexa(id: &[u8; 32]) -> String {
    id.iter().map(|x| format!("{x:02x}")).collect()
}
