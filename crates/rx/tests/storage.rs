//! Stockage du récepteur (MIG-9c, docs/product/SDK_ARCHITECTURE.md § 10.1).
//!
//! 1. Suite figée des opérations de stockage sur un scénario fixe (réception, arrêt, reprise,
//!    finalisation, relecture du fichier publié) : la même sur le stockage en mémoire et sur le
//!    système de fichiers, et égale à `tests/vectors/storage_ops.txt`. Toute modification de
//!    l'ordre des écritures, des synchronisations, des renommages ou des suppressions la fait
//!    échouer.
//! 2. Reprise sur `MemoryStorage` : les scénarios de `tests/resume.rs` (arrêt et crash simulé à
//!    ~15/60/95 %, revérification, session finalisée, fichier publié supprimé, SHA-256 final
//!    différent), le stockage étant gardé par l'hôte entre deux récepteurs.

mod common;

use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use common::{check_decode_counters, random_bytes, Feeder, Plan, Rng, Tx};
use vq_rx::{
    ChunkState, IngestOutcome, Limits, ListVisitor, ManifestOutcome, MemoryStorage, OpenMode,
    Receiver, RxState, Storage, StorageEntry, StorageFile, StorePath, SymbolOutcome,
};

// ------------------------------------------------------------------------------------------
// Enregistrement des opérations

#[derive(Clone, Default)]
struct Ctx {
    log: Arc<Mutex<Vec<String>>>,
    next: Arc<Mutex<u32>>,
}

impl Ctx {
    fn note(&self, line: String) {
        self.log.lock().expect("journal").push(line);
    }

    fn lines(&self) -> Vec<String> {
        self.log.lock().expect("journal").clone()
    }

    fn wrap(&self, inner: Box<dyn StorageFile>) -> (u32, Box<dyn StorageFile>) {
        let mut n = self.next.lock().expect("compteur");
        *n += 1;
        let id = *n;
        (
            id,
            Box::new(RecFile {
                inner,
                id,
                ctx: self.clone(),
            }),
        )
    }
}

fn mode(m: OpenMode) -> String {
    [
        (m.read, 'r'),
        (m.write, 'w'),
        (m.append, 'a'),
        (m.create, 'c'),
        (m.truncate, 't'),
    ]
    .iter()
    .map(|&(on, c)| if on { c } else { '-' })
    .collect()
}

fn outcome<T>(r: &io::Result<T>) -> &'static str {
    if r.is_ok() {
        "ok"
    } else {
        "erreur"
    }
}

/// Accès au stockage enveloppé (possédé ou prêté par un parcours de répertoire).
trait Inner: Send {
    fn st(&mut self) -> &mut dyn Storage;
    fn st_ref(&self) -> &dyn Storage;
}

impl Inner for Box<dyn Storage + Send> {
    fn st(&mut self) -> &mut dyn Storage {
        &mut **self
    }
    fn st_ref(&self) -> &dyn Storage {
        &**self
    }
}

impl Inner for &mut dyn Storage {
    fn st(&mut self) -> &mut dyn Storage {
        &mut **self
    }
    fn st_ref(&self) -> &dyn Storage {
        &**self
    }
}

/// Stockage qui consigne chaque opération (lectures exceptées) avant de la déléguer.
struct Rec<I: Inner> {
    inner: I,
    ctx: Ctx,
}

struct RecEntry<'a> {
    inner: &'a mut dyn StorageEntry,
    ctx: Ctx,
}

impl StorageEntry for RecEntry<'_> {
    fn name(&self) -> Option<&str> {
        self.inner.name()
    }
    fn size(&mut self) -> io::Result<u64> {
        let r = self.inner.size();
        self.ctx.note(format!(
            "  taille de l'entrée {} : {}",
            self.inner.name().unwrap_or("?"),
            outcome(&r)
        ));
        r
    }
}

impl<I: Inner> Storage for Rec<I> {
    fn create_dir_all(&mut self, dir: &StorePath) -> io::Result<()> {
        let r = self.inner.st().create_dir_all(dir);
        self.ctx
            .note(format!("create_dir_all {dir} : {}", outcome(&r)));
        r
    }

    fn list(&mut self, dir: &StorePath, visit: &mut ListVisitor<'_>) -> io::Result<()> {
        self.ctx.note(format!("list {dir}"));
        let ctx = self.ctx.clone();
        let r = self.inner.st().list(dir, &mut |st, e| {
            ctx.note(format!("  entrée {}", e.name().unwrap_or("?")));
            let mut rec = Rec {
                inner: st,
                ctx: ctx.clone(),
            };
            let mut entry = RecEntry {
                inner: e,
                ctx: ctx.clone(),
            };
            visit(&mut rec, &mut entry)
        });
        self.ctx
            .note(format!("fin de list {dir} : {}", outcome(&r)));
        r
    }

    fn open(&mut self, path: &StorePath, m: OpenMode) -> io::Result<Box<dyn StorageFile>> {
        match self.inner.st().open(path, m) {
            Ok(f) => {
                let (id, f) = self.ctx.wrap(f);
                self.ctx.note(format!("open {path} {} -> #{id}", mode(m)));
                Ok(f)
            }
            Err(e) => {
                self.ctx
                    .note(format!("open {path} {} : erreur {:?}", mode(m), e.kind()));
                Err(e)
            }
        }
    }

    fn exists(&self, path: &StorePath) -> bool {
        let r = self.inner.st_ref().exists(path);
        self.ctx.note(format!("exists {path} : {r}"));
        r
    }

    fn size(&self, path: &StorePath) -> io::Result<u64> {
        let r = self.inner.st_ref().size(path);
        self.ctx.note(format!("size {path} : {}", outcome(&r)));
        r
    }

    fn rename(&mut self, from: &StorePath, to: &StorePath) -> io::Result<()> {
        let r = self.inner.st().rename(from, to);
        self.ctx
            .note(format!("rename {from} -> {to} : {}", outcome(&r)));
        r
    }

    fn remove_file(&mut self, path: &StorePath) -> io::Result<()> {
        let r = self.inner.st().remove_file(path);
        self.ctx
            .note(format!("remove_file {path} : {}", outcome(&r)));
        r
    }

    fn remove_dir_all(&mut self, dir: &StorePath) -> io::Result<()> {
        let r = self.inner.st().remove_dir_all(dir);
        self.ctx
            .note(format!("remove_dir_all {dir} : {}", outcome(&r)));
        r
    }

    fn sync_dir(&mut self, dir: &StorePath) -> io::Result<()> {
        let r = self.inner.st().sync_dir(dir);
        self.ctx.note(format!("sync_dir {dir} : {}", outcome(&r)));
        r
    }

    fn locate(&self, path: &StorePath) -> Option<PathBuf> {
        self.inner.st_ref().locate(path)
    }
}

struct RecFile {
    inner: Box<dyn StorageFile>,
    id: u32,
    ctx: Ctx,
}

impl StorageFile for RecFile {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buf)
    }

    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let r = self.inner.write(buf);
        self.ctx.note(format!(
            "  #{} write {} -> {}",
            self.id,
            buf.len(),
            r.as_ref().map(|n| n.to_string()).unwrap_or("erreur".into())
        ));
        r
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }

    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let r = self.inner.seek(pos);
        self.ctx.note(format!("  #{} seek {pos:?}", self.id));
        r
    }

    fn size(&self) -> io::Result<u64> {
        let r = self.inner.size();
        self.ctx.note(format!("  #{} size", self.id));
        r
    }
    fn set_len(&self, size: u64) -> io::Result<()> {
        let r = self.inner.set_len(size);
        self.ctx.note(format!("  #{} set_len {size}", self.id));
        r
    }
    fn sync_all(&self) -> io::Result<()> {
        let r = self.inner.sync_all();
        self.ctx.note(format!("  #{} sync_all", self.id));
        r
    }
    fn sync_data(&self) -> io::Result<()> {
        let r = self.inner.sync_data();
        self.ctx.note(format!("  #{} sync_data", self.id));
        r
    }
    fn try_clone(&self) -> io::Result<Box<dyn StorageFile>> {
        let (id, f) = self.ctx.wrap(self.inner.try_clone()?);
        self.ctx.note(format!("  #{} try_clone -> #{id}", self.id));
        Ok(f)
    }
}

impl Drop for RecFile {
    fn drop(&mut self) {
        self.ctx.note(format!("  #{} close", self.id));
    }
}

fn recording(inner: Box<dyn Storage + Send>, ctx: &Ctx) -> Box<dyn Storage + Send> {
    Box::new(Rec {
        inner,
        ctx: ctx.clone(),
    })
}

// ------------------------------------------------------------------------------------------
// Suite figée

/// Lignes consécutives identiques regroupées (`… ×n`) : les écritures tamponnées de 64 Kio.
fn compact(lines: &[String]) -> Vec<String> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for l in lines {
        match out.last_mut() {
            Some((prev, n)) if prev == l => *n += 1,
            _ => out.push((l.clone(), 1)),
        }
    }
    out.into_iter()
        .map(|(l, n)| if n > 1 { format!("{l} ×{n}") } else { l })
        .collect()
}

const OPS_CHUNKS: u32 = 6;
/// Plafond des données temporaires du scénario : atteint pendant la réception du bloc 1, il
/// déclenche la compaction du segment (enregistrements morts du bloc 0 retirés).
const OPS_TEMP_CAP: u64 = 450_000;

/// Scénario fixe : blocs 0 et 1 reçus entrelacés, bloc 0 décodé, suite du bloc 1 jusqu'au
/// plafond temporaire (compaction du segment), bloc 1 décodé (segment supprimé), bloc 2 partiel,
/// arrêt ; réouverture, reprise au manifeste, blocs 2 à 5, finalisation, relecture du fichier
/// publié. Horloge : 1 ms par symbole (fsync des segments par lots de 1000). Un seul groupe de
/// blocs : une entrée au plus par répertoire listé (ordre indépendant du système de fichiers).
fn ops_scenario(dir: &Path, backing: &dyn Fn() -> Box<dyn Storage + Send>) -> Vec<String> {
    let data = random_bytes(OPS_CHUNKS as usize * 262_144 - 1000, 71);
    let mut tx = Tx::from_bytes(dir, "ops.bin", &data);
    let limits = Limits {
        group_blocks: 64,
        temp_cap: Some(OPS_TEMP_CAP),
        ..Limits::default()
    };
    let ctx = Ctx::default();
    let k = tx.k();
    let mut clock = 0u64;
    let mut send = |rx: &mut Receiver, tx: &mut Tx, block: u32, esi: u32| {
        clock += 1;
        rx.set_time(clock);
        let s = tx.symbol(block, esi);
        let out = rx.ingest_symbol(tx.tag, block, esi, &s);
        assert!(
            matches!(
                out,
                IngestOutcome::Symbol(SymbolOutcome::Stored | SymbolOutcome::Duplicate)
            ),
            "bloc {block}, ESI {esi} : {out:?}"
        );
    };

    ctx.note("== ouverture".into());
    let mut rx = Receiver::with_storage(recording(backing(), &ctx), limits.clone()).expect("open");
    ctx.note("== confirmation".into());
    common::announce(&mut rx, &tx);
    ctx.note("== blocs 0 et 1 entrelacés".into());
    let mut sent1 = 0;
    for esi in 0..k {
        send(&mut rx, &mut tx, 0, esi);
        if esi % 4 == 0 {
            send(&mut rx, &mut tx, 1, sent1);
            sent1 += 1;
        }
    }
    ctx.note("== décodage du bloc 0".into());
    rx.run_until_idle().expect("décodage");
    assert_eq!(rx.chunk_state(0), Some(ChunkState::Verified));
    ctx.note("== suite du bloc 1".into());
    for esi in sent1..k {
        send(&mut rx, &mut tx, 1, esi);
    }
    assert_eq!(
        rx.counters().compactions,
        1,
        "compaction au plafond temporaire"
    );
    ctx.note("== décodage du bloc 1".into());
    rx.run_until_idle().expect("décodage");
    assert_eq!(rx.chunk_state(1), Some(ChunkState::Verified));
    ctx.note("== bloc 2 partiel".into());
    for esi in (0..k).step_by(3) {
        send(&mut rx, &mut tx, 2, esi);
    }
    rx.poll().expect("poll");
    ctx.note("== arrêt".into());
    drop(rx);

    ctx.note("== réouverture".into());
    let mut rx = Receiver::with_storage(recording(backing(), &ctx), limits).expect("réouverture");
    ctx.note("== reprise".into());
    assert_eq!(
        rx.ingest_manifest(tx.tag, &tx.bytes),
        IngestOutcome::Manifest(ManifestOutcome::Resumed)
    );
    assert_eq!(rx.chunk_state(2), Some(ChunkState::Partial));
    for block in 2..OPS_CHUNKS {
        ctx.note(format!("== bloc {block}"));
        for esi in 0..k {
            send(&mut rx, &mut tx, block, esi);
        }
        rx.run_until_idle().expect("décodage");
        assert_eq!(rx.chunk_state(block), Some(ChunkState::Verified));
    }
    ctx.note("== finalisation".into());
    let done = rx.finalize().expect("finalisation");
    assert_eq!(done.sha256, vq_content::sha256(&data));
    ctx.note("== relecture du fichier publié".into());
    let mut out = Vec::new();
    rx.open_final_file()
        .expect("fichier publié")
        .read_to_end(&mut out)
        .expect("lecture");
    assert!(out == data, "fichier publié relu depuis le stockage");
    ctx.note("== fermeture".into());
    drop(rx);
    compact(&ctx.lines())
}

const OPS_VECTOR: &str = include_str!("vectors/storage_ops.txt");

fn check_frozen(name: &str, got: &[String]) {
    let expected: Vec<&str> = OPS_VECTOR.lines().collect();
    if got.iter().map(String::as_str).ne(expected.iter().copied()) {
        let out = std::env::temp_dir().join(format!("vq_rx_storage_ops_{name}.txt"));
        let mut text = got.join("\n");
        text.push('\n');
        let _ = std::fs::write(&out, text);
        let first = got
            .iter()
            .zip(&expected)
            .position(|(a, b)| a != b)
            .unwrap_or(got.len().min(expected.len()));
        panic!(
            "suite d'opérations de stockage ({name}) différente de tests/vectors/storage_ops.txt \
             à la ligne {} ({} lignes obtenues, {} attendues) ; suite obtenue : {}",
            first + 1,
            got.len(),
            expected.len(),
            out.display()
        );
    }
}

#[test]
fn storage_operations_match_frozen_sequence_on_both_storages() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mem = MemoryStorage::new();
    let on_memory = ops_scenario(dir.path(), &|| Box::new(mem.clone()));
    check_frozen("memoire", &on_memory);
    let root = dir.path().join("rx");
    let on_disk = ops_scenario(dir.path(), &|| Box::new(vq_rx::FsStorage::new(&root)));
    check_frozen("fichiers", &on_disk);
    // Mêmes fichiers, mêmes octets, dans les deux stockages.
    for p in mem.files() {
        let disk = std::fs::read(vq_rx::FsStorage::new(&root).resolve(&p)).expect("fichier");
        assert!(mem.read_file(&p).expect("mémoire") == disk, "{p}");
    }
}

// ------------------------------------------------------------------------------------------
// Reprise sur MemoryStorage (équivalents de tests/resume.rs)

const CHUNKS: u32 = 20;

fn source(dir: &Path, seed: u64) -> (Vec<u8>, Tx) {
    let data = random_bytes(CHUNKS as usize * 262_144 - 1234, seed);
    let tx = Tx::from_bytes(dir, "reprise.bin", &data);
    (data, tx)
}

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

fn open(mem: &MemoryStorage, limits: Limits) -> Receiver {
    Receiver::with_storage(Box::new(mem.clone()), limits).expect("open")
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

fn segments(mem: &MemoryStorage, session: &StorePath) -> Vec<StorePath> {
    let symbols = session.join("symbols");
    mem.files()
        .into_iter()
        .filter(|p| p.parent().as_ref() == Some(&symbols))
        .filter(|p| p.name().is_some_and(|n| n.ends_with(".seg")))
        .collect()
}

fn truncate(mem: &MemoryStorage, path: &StorePath, len: u64) {
    let mut bytes = mem.read_file(path).expect("fichier");
    bytes.truncate(len as usize);
    mem.write_file(path, &bytes).expect("troncature");
}

fn read_final(rx: &mut Receiver) -> Vec<u8> {
    let mut out = Vec::new();
    rx.open_final_file()
        .expect("fichier publié")
        .read_to_end(&mut out)
        .expect("lecture");
    out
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
    assert!(read_final(rx) == data);
    check_decode_counters(rx);
}

fn interrupted(fraction: f64, crash: bool, seed: u64) {
    let dir = tempfile::tempdir().expect("tempdir");
    let (data, mut tx) = source(dir.path(), seed);
    let mem = MemoryStorage::new();
    let target = ((fraction * f64::from(CHUNKS)).round() as u32).clamp(1, CHUNKS - 1);

    // Phase 1 : réception jusqu'à `target` chunks vérifiés, puis symboles d'un bloc partiel.
    let mut rx = open(&mem, Limits::default());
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
    let session = rx.session_location().expect("session");
    drop(rx);

    let log_path = session.join("commits.log");
    let log = mem.read_file(&log_path).expect("journal");
    let logged = logged_blocks(&log);
    assert_eq!(logged.len(), before.len(), "une entrée par chunk vérifié");
    let mut expected: Vec<u32> = before.clone();
    if crash {
        // Crash simulé : journal et segments tronqués à des longueurs arbitraires.
        let mut rng = Rng::new(seed ^ 0xc0ffee);
        let cut = rng.below(log.len() as u64 + 1);
        truncate(&mem, &log_path, cut);
        expected = logged
            .iter()
            .filter(|(_, end)| *end as u64 <= cut && cut >= 52)
            .map(|(b, _)| *b)
            .collect();
        for seg in segments(&mem, &session) {
            let len = mem.read_file(&seg).expect("segment").len() as u64;
            truncate(&mem, &seg, rng.below(len + 1));
        }
    }
    expected.sort_unstable();

    // Phase 2 : nouveau récepteur sur le même stockage ; reprise dès que le manifeste est revu.
    let mut rx = open(&mem, Limits::default());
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
    assert!(rx.pending_manifest().is_none());
    assert_eq!(verified_blocks(&rx, CHUNKS), expected);
    let snap = rx.snapshot();
    assert_eq!(snap.counters.sessions_resumed, 1);
    if !crash {
        assert_eq!(snap.counters.commit_tail_truncated_bytes, 0);
        assert!(snap.counters.segment_records_recovered > 0);
        assert_eq!(rx.chunk_state(partial), Some(ChunkState::Partial));
    }
    finish(&mut rx, &mut tx, &data, seed + 1);
    // Le magasin de symboles est supprimé ; restent le manifeste, le journal et le fichier.
    let mut left: Vec<String> = mem.files().iter().map(|p| p.to_string()).collect();
    left.sort();
    let prefix = session.to_string();
    assert_eq!(
        left,
        vec![
            format!("{prefix}/commits.log"),
            format!("{prefix}/final/reprise.bin"),
            format!("{prefix}/manifest.bin"),
        ]
    );
}

#[test]
fn memory_drop_at_15_60_95_percent() {
    for (i, frac) in [0.15, 0.60, 0.95].into_iter().enumerate() {
        interrupted(frac, false, 101 + i as u64);
    }
}

#[test]
fn memory_crash_truncation_at_15_60_95_percent() {
    for (i, frac) in [0.15, 0.60, 0.95].into_iter().enumerate() {
        for round in 0..2u64 {
            interrupted(frac, true, 200 + 10 * i as u64 + round);
        }
    }
}

#[test]
fn memory_reverify_on_open_detects_altered_part_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (data, mut tx) = source(dir.path(), 300);
    let mem = MemoryStorage::new();
    let mut rx = open(&mem, Limits::default());
    common::announce(&mut rx, &tx);
    let mut f = Feeder::new(&mut rx, &tx, plan(300, Some(6)));
    f.run(&mut tx);
    let before = verified_blocks(&rx, CHUNKS);
    let session = rx.session_location().expect("session");
    drop(rx);
    let victim = before[0];
    let part = session.join("file.part");
    let mut bytes = mem.read_file(&part).expect("file.part");
    bytes[victim as usize * 262_144 + 10] ^= 0x01;
    mem.write_file(&part, &bytes).expect("écriture");

    let limits = Limits {
        reverify_on_open: true,
        ..Limits::default()
    };
    let mut rx = open(&mem, limits);
    rx.resume_session(tx.id()).expect("reprise explicite");
    let c = rx.counters().clone();
    assert_eq!(c.reverify_checked, before.len() as u64);
    assert_eq!(c.reverify_failures, 1);
    assert_eq!(c.chunks_revoked, 1);
    assert_ne!(rx.chunk_state(victim), Some(ChunkState::Verified));
    drop(rx);
    let mut rx = open(&mem, Limits::default());
    rx.resume_session(tx.id()).expect("reprise");
    assert_ne!(rx.chunk_state(victim), Some(ChunkState::Verified));
    finish(&mut rx, &mut tx, &data, 301);
}

#[test]
fn memory_completed_session_reopens_as_complete() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = random_bytes(300_000, 5);
    let mut tx = Tx::from_bytes(dir.path(), "fin.bin", &data);
    let mem = MemoryStorage::new();
    let mut rx = open(&mem, Limits::default());
    common::announce(&mut rx, &tx);
    finish(&mut rx, &mut tx, &data, 6);
    let done = rx.finalize().expect("final");
    drop(rx);
    let limits = Limits {
        reverify_on_open: true,
        ..Limits::default()
    };
    let mut rx = open(&mem, limits);
    assert_eq!(
        rx.ingest_manifest(tx.tag, &tx.bytes),
        IngestOutcome::Manifest(ManifestOutcome::Resumed)
    );
    assert_eq!(rx.state(), RxState::Complete);
    assert_eq!(rx.finalize().expect("final"), done);
    assert!(read_final(&mut rx) == data);
    let s = tx.symbol(0, 0);
    assert_eq!(
        rx.ingest_symbol(tx.tag, 0, 0, &s),
        IngestOutcome::Symbol(vq_rx::SymbolOutcome::SessionComplete)
    );
}

#[test]
fn memory_completed_session_with_removed_final_file_is_not_silently_restarted() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = random_bytes(3 * 262_144 - 17, 7);
    let mut tx = Tx::from_bytes(dir.path(), "x.bin", &data);
    let mem = MemoryStorage::new();
    let mut rx = open(&mem, Limits::default());
    common::announce(&mut rx, &tx);
    finish(&mut rx, &mut tx, &data, 8);
    let published = rx.final_location().expect("fichier publié");
    let session = rx.session_location().expect("session");
    drop(rx);
    // L'hôte a exporté puis supprimé sa copie interne.
    let mut st = mem.clone();
    st.remove_file(&published)
        .expect("suppression du fichier final");
    let log_len = mem
        .read_file(&session.join("commits.log"))
        .expect("journal")
        .len();

    let mut rx = open(&mem, Limits::default());
    let out = rx.ingest_manifest(tx.tag, &tx.bytes);
    assert_eq!(out, IngestOutcome::Manifest(ManifestOutcome::Resumed));
    assert_eq!(rx.state(), RxState::Complete);
    assert_eq!(rx.snapshot().counters.chunks_revoked, 0);
    assert!(!mem.files().contains(&session.join("file.part")));
    assert_eq!(
        mem.read_file(&session.join("commits.log"))
            .expect("journal")
            .len(),
        log_len
    );
    assert!(rx.finalize().is_err());
    assert!(rx.open_final_file().is_err());
    drop(rx);
    assert!(!mem.files().contains(&session.join("file.part")));
}

#[test]
fn memory_final_sha_mismatch_reverifies_and_revokes_bad_chunk() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (data, mut tx) = source(dir.path(), 400);
    let mem = MemoryStorage::new();
    let mut rx = open(&mem, Limits::default());
    common::announce(&mut rx, &tx);
    let mut f = Feeder::new(&mut rx, &tx, plan(400, None));
    assert!(f.run(&mut tx));
    assert_eq!(rx.state(), RxState::FinalVerify);
    // Altération locale d'un chunk déjà commité, par un descripteur ouvert dans le stockage.
    let victim = 3u32;
    let part = rx.session_location().expect("session").join("file.part");
    {
        let mut st = mem.clone();
        let mut f = st.open(&part, OpenMode::READ_WRITE).expect("file.part");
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
    drop(rx);
    let mut rx = open(&mem, Limits::default());
    rx.resume_session(tx.id()).expect("reprise");
    assert_ne!(rx.chunk_state(victim), Some(ChunkState::Verified));
    finish(&mut rx, &mut tx, &data, 401);
}
