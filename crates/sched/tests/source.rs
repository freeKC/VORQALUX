//! Session ouverte depuis une source d'émission (`TxSession::from_source`, étape MIG-9b) :
//! mêmes manifeste, paquets P0 et symboles FF1 qu'une session ouverte sur le fichier de même
//! contenu ; refus d'une source modifiée entre la préparation et la lecture, comme pour un
//! fichier ; contrôles de configuration avant toute lecture.

mod common;

use std::io;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use common::{random_file, temp_dir};
use vq_content::{MemorySource, Source, SourceChange, SourceStamp};
use vq_sched::{Lane, PolicyChoice, TxConfig, TxError, TxSession};

fn config(policy: PolicyChoice) -> TxConfig {
    TxConfig {
        policy,
        ..TxConfig::default()
    }
}

fn from_source(
    name: &str,
    source: Box<dyn Source + Send>,
    config: &TxConfig,
) -> Result<TxSession, TxError> {
    TxSession::from_source(
        name,
        source,
        config,
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
}

/// Paquets P0 des quatre voies (entrelacées), puis groupes de symboles FF1 de chaque chunk.
fn emit(s: &mut TxSession) -> (Vec<vq_wire::PacketV1>, Vec<[u8; 256]>) {
    let mut packets = Vec::new();
    for i in 0..4 * 600 {
        packets.push(s.next_packet(Lane::ALL[i % 4]).expect("paquet"));
    }
    let mut symbols = Vec::new();
    for chunk in 0..s.manifest().chunk_count {
        let mut out = [[0u8; 256]; 5];
        s.symbols_into(chunk, 1000 + chunk, &mut out)
            .expect("symboles");
        symbols.extend_from_slice(&out);
    }
    (packets, symbols)
}

/// Vide, un octet, un chunk exact, taille non multiple, plusieurs chunks.
const SIZES: [usize; 5] = [0, 1, 262_144, 300_000, 3 * 262_144 + 7];

#[test]
fn memory_and_file_sources_emit_the_same_packets() {
    for (k, &size) in SIZES.iter().enumerate() {
        let (path, data) = random_file("src-same", "même nom.bin", size, 0x50 + k as u64);
        for policy in [PolicyChoice::P0Carousel, PolicyChoice::default()] {
            let cfg = config(policy);
            let mut progress_file = Vec::new();
            let mut by_path = TxSession::open(
                &path,
                &cfg,
                &mut |d, t| progress_file.push((d, t)),
                &AtomicBool::new(false),
            )
            .expect("session sur le fichier");
            let mut progress_mem = Vec::new();
            let mut by_mem = TxSession::from_source(
                "même nom.bin",
                Box::new(MemorySource::new(data.clone())),
                &cfg,
                &mut |d, t| progress_mem.push((d, t)),
                &AtomicBool::new(false),
            )
            .expect("session sur la mémoire");
            let what = format!("taille {size}, {}", policy.name());
            assert_eq!(progress_file, progress_mem, "{what} : progression");
            assert_eq!(by_path.manifest(), by_mem.manifest(), "{what} : manifeste");
            assert_eq!(by_path.manifest_bytes(), by_mem.manifest_bytes(), "{what}");
            assert_eq!(by_path.manifest_id(), by_mem.manifest_id(), "{what}");
            assert_eq!(by_mem.manifest().file_sha256, vq_content::sha256(&data));
            assert_eq!(
                by_path.encoder_cache_capacity(),
                by_mem.encoder_cache_capacity()
            );
            assert_eq!(emit(&mut by_path), emit(&mut by_mem), "{what} : émission");
            assert_eq!(by_path.stats(), by_mem.stats(), "{what} : compteurs");
            assert_eq!(by_path.save_state(), by_mem.save_state(), "{what} : état");
        }
        // Le fichier ouvert, passé comme source, émet de même.
        let mut by_box = from_source(
            "même nom.bin",
            Box::new(std::fs::File::open(&path).unwrap()),
            &TxConfig::default(),
        )
        .expect("session sur le fichier ouvert");
        let mut by_path = TxSession::open(
            &path,
            &TxConfig::default(),
            &mut |_, _| {},
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(by_box.manifest_bytes(), by_path.manifest_bytes());
        assert_eq!(
            emit(&mut by_box),
            emit(&mut by_path),
            "taille {size}, fichier ouvert"
        );
    }
}

#[test]
fn source_name_follows_the_file_name_rule() {
    let dir = temp_dir("src-name");
    // Nom de plus de 128 octets : même forme assainie et tronquée que par un chemin.
    let long = format!("{}.bin", "n".repeat(150));
    let path = dir.join(&long);
    std::fs::write(&path, b"x").unwrap();
    let by_path = TxSession::open_default(&path).unwrap();
    let by_mem = from_source(
        &long,
        Box::new(MemorySource::new(&b"x"[..])),
        &config(PolicyChoice::P0Carousel),
    )
    .unwrap();
    assert_eq!(by_path.manifest(), by_mem.manifest());
    assert!(by_mem.manifest().name.len() <= 128);
    // NFC, comme pour un nom de fichier.
    let s = from_source(
        "e\u{301}te\u{301}.txt",
        Box::new(MemorySource::new(&b"ete"[..])),
        &TxConfig::default(),
    )
    .unwrap();
    assert_eq!(s.manifest().name, "\u{e9}t\u{e9}.txt");
    assert_eq!(s.prepared().path(), std::path::Path::new(""));
}

/// Source de l'hôte dont le contenu et la date peuvent changer sous la session.
#[derive(Clone)]
struct Shared {
    data: Arc<Mutex<Vec<u8>>>,
    modified: Arc<Mutex<Option<SystemTime>>>,
    reads: Arc<Mutex<u64>>,
}

impl Shared {
    fn new(data: Vec<u8>) -> Shared {
        Shared {
            data: Arc::new(Mutex::new(data)),
            modified: Arc::new(Mutex::new(Some(SystemTime::UNIX_EPOCH))),
            reads: Arc::new(Mutex::new(0)),
        }
    }
}

impl Source for Shared {
    fn stamp(&self) -> io::Result<SourceStamp> {
        let len = self.data.lock().unwrap().len() as u64;
        Ok(SourceStamp::new(len, *self.modified.lock().unwrap()))
    }

    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
        *self.reads.lock().unwrap() += 1;
        MemorySource::new(self.data.lock().unwrap().as_slice()).read_at(offset, buf)
    }
}

fn first_error(s: &mut TxSession, n: usize) -> TxError {
    (0..n)
        .find_map(|_| s.next_packet(Lane::B).err())
        .expect("erreur attendue")
}

#[test]
fn modified_source_is_refused_like_a_file() {
    let mut data = vec![0u8; 2 * 262_144];
    common::Rng(9).fill(&mut data);

    // 1. Contenu changé à taille et date égales : feuille relue différente.
    let host = Shared::new(data.clone());
    let mut s = from_source("h.bin", Box::new(host.clone()), &TxConfig::default()).unwrap();
    for _ in 0..100 {
        s.next_packet(Lane::B).unwrap();
    }
    host.data.lock().unwrap()[5] ^= 0xff;
    s.drop_encoders();
    let err = first_error(&mut s, 100);
    assert!(
        matches!(
            err,
            TxError::SourceChanged(SourceChange::ChunkContent { index: 0 })
        ),
        "{err:?}"
    );
    assert!(matches!(s.next_packet(Lane::H), Err(TxError::Halted(_))));
    assert!(s.halted().is_some());

    // 2. Taille changée : contrôle périodique, même sans changement de bloc.
    let host = Shared::new(data.clone());
    let cfg = TxConfig {
        source_check_interval: 16,
        ..TxConfig::default()
    };
    let mut s = from_source("h.bin", Box::new(host.clone()), &cfg).unwrap();
    for _ in 0..40 {
        s.next_packet(Lane::B).unwrap();
    }
    host.data.lock().unwrap().extend_from_slice(b"ajout");
    let err = first_error(&mut s, 32);
    assert!(
        matches!(
            err,
            TxError::SourceChanged(SourceChange::Size {
                expected: 524_288,
                actual: 524_293
            })
        ),
        "{err:?}"
    );

    // 3. Date changée : refusée au prochain contrôle.
    let host = Shared::new(data.clone());
    let mut s = from_source("h.bin", Box::new(host.clone()), &cfg).unwrap();
    *host.modified.lock().unwrap() = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1));
    let err = first_error(&mut s, 32);
    assert!(
        matches!(err, TxError::SourceChanged(SourceChange::ModifiedTime)),
        "{err:?}"
    );

    // 4. Contenu changé pendant la préparation (après la passe, avant le contrôle final) :
    // la préparation elle-même refuse une source qui a grandi.
    struct Growing(Shared);
    impl Source for Growing {
        fn stamp(&self) -> io::Result<SourceStamp> {
            self.0.stamp()
        }
        fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
            let n = self.0.read_at(offset, buf)?;
            if offset + n as u64 == self.0.data.lock().unwrap().len() as u64 && n > 0 {
                self.0.data.lock().unwrap().push(0);
            }
            Ok(n)
        }
    }
    let r = from_source(
        "h.bin",
        Box::new(Growing(Shared::new(data))),
        &TxConfig::default(),
    );
    assert!(
        matches!(r, Err(TxError::SourceChanged(SourceChange::Grown))),
        "{r:?}"
    );
}

#[test]
fn file_passed_as_source_is_refused_when_modified() {
    let (path, mut data) = random_file("src-file-mod", "m.bin", 2 * 262_144, 3);
    let mtime = std::fs::metadata(&path).unwrap().modified().unwrap();
    let file = std::fs::File::open(&path).unwrap();
    let mut s = from_source("m.bin", Box::new(file), &TxConfig::default()).unwrap();
    for _ in 0..100 {
        s.next_packet(Lane::B).unwrap();
    }
    data[5] ^= 0xff;
    std::fs::write(&path, &data).unwrap();
    let f = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    f.set_modified(mtime).unwrap();
    drop(f);
    s.drop_encoders();
    let err = first_error(&mut s, 100);
    assert!(
        matches!(
            err,
            TxError::SourceChanged(SourceChange::ChunkContent { index: 0 })
        ),
        "{err:?}"
    );
}

#[test]
fn configuration_is_checked_before_reading_and_cancel_stops() {
    let host = Shared::new(vec![7u8; 1000]);
    let bad = TxConfig {
        encoder_cache: 0,
        ..TxConfig::default()
    };
    assert!(matches!(
        from_source("a.bin", Box::new(host.clone()), &bad),
        Err(TxError::Config(_))
    ));
    let wide = config(PolicyChoice::Joint { window: 65 });
    assert!(matches!(
        from_source("a.bin", Box::new(host.clone()), &wide),
        Err(TxError::Config(_))
    ));
    assert_eq!(*host.reads.lock().unwrap(), 0, "aucune lecture avant refus");
    let r = TxSession::from_source(
        "a.bin",
        Box::new(host),
        &TxConfig::default(),
        &mut |_, _| {},
        &AtomicBool::new(true),
    );
    assert!(matches!(r, Err(TxError::Cancelled)));
}
