//! T14 adversarial : symbole corrompu à CRC valide, faux manifestes, taille excessive, conflits
//! de fragments et de symboles, nom hostile. Jamais de fichier final incorrect.

mod common;

use std::fs;
use std::path::Path;

use common::{announce, check_decode_counters, random_bytes, Tx};
use vq_rx::{
    ChunkState, FragmentOutcome, IngestOutcome, Limits, ManifestOutcome, ManifestReject, Receiver,
    RxError, RxState, SymbolOutcome, GIB, MIB,
};
use vq_wire::ManifestV1;

/// Fichier d'un seul chunk : K = 1024, preuve vide.
fn one_chunk(dir: &Path, seed: u64) -> (Vec<u8>, Tx) {
    let data = random_bytes(200_000, seed);
    let tx = Tx::from_bytes(dir, "un.bin", &data);
    assert_eq!(tx.k(), 1024);
    (data, tx)
}

fn corrupt(mut s: [u8; 256]) -> [u8; 256] {
    s[100] ^= 0x5a;
    s
}

fn final_ok(rx: &mut Receiver, data: &[u8]) {
    let done = rx.finalize().expect("finalisation");
    assert!(fs::read(&done.path).expect("lecture") == data);
    check_decode_counters(rx);
}

fn session_count(root: &Path) -> usize {
    fs::read_dir(root.join("sessions"))
        .map(|d| d.count())
        .unwrap_or(0)
}

#[test]
fn corrupted_source_with_valid_crc_is_rejected_by_merkle_and_recovered() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (data, mut tx) = one_chunk(dir.path(), 1);
    let mut rx = Receiver::open(&dir.path().join("rx"), Limits::default()).expect("open");
    announce(&mut rx, &tx);
    // La source 3 n'arrive que corrompue (CRC de transport valide, contenu faux).
    for esi in 0..tx.k() + 40 {
        let s = tx.symbol(0, esi);
        let s = if esi == 3 { corrupt(s) } else { s };
        rx.ingest_symbol(tx.tag, 0, esi, &s);
    }
    rx.run_until_idle().expect("décodage");
    let c = rx.counters().clone();
    assert!(
        c.merkle_failures >= 1,
        "la concaténation corrompue est rejetée : {c:?}"
    );
    assert_eq!(rx.chunk_state(0), Some(ChunkState::Verified));
    final_ok(&mut rx, &data);
}

#[test]
fn quarantine_then_recovery_with_more_symbols() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (data, mut tx) = one_chunk(dir.path(), 2);
    let mut rx = Receiver::open(&dir.path().join("rx"), Limits::default()).expect("open");
    announce(&mut rx, &tx);
    for esi in 0..tx.k() {
        let s = tx.symbol(0, esi);
        let s = if esi == 700 { corrupt(s) } else { s };
        rx.ingest_symbol(tx.tag, 0, esi, &s);
    }
    rx.run_until_idle().expect("décodage");
    // Exactement K symboles dont un faux : impossible de savoir lequel écarter.
    assert_eq!(rx.chunk_state(0), Some(ChunkState::Quarantined));
    assert_eq!(rx.counters().quarantines, 1);
    assert!(matches!(rx.finalize(), Err(RxError::NotComplete { .. })));
    assert!(!rx.session_dir().expect("session").join("final").exists());
    // Des réparations supplémentaires permettent d'écarter le symbole corrompu.
    for esi in tx.k()..tx.k() + 80 {
        let s = tx.symbol(0, esi);
        rx.ingest_symbol(tx.tag, 0, esi, &s);
    }
    rx.run_until_idle().expect("décodage");
    assert_eq!(rx.chunk_state(0), Some(ChunkState::Verified));
    final_ok(&mut rx, &data);
}

#[test]
fn symbol_conflict_waits_for_repetition() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (data, mut tx) = one_chunk(dir.path(), 3);
    let mut rx = Receiver::open(&dir.path().join("rx"), Limits::default()).expect("open");
    announce(&mut rx, &tx);
    let good = tx.symbol(0, 5);
    assert_eq!(
        rx.ingest_symbol(tx.tag, 0, 5, &corrupt(good)),
        IngestOutcome::Symbol(SymbolOutcome::Stored)
    );
    // Une copie différente : conflit, l'ESI est écarté (jamais « premier arrivé gagne »).
    assert_eq!(
        rx.ingest_symbol(tx.tag, 0, 5, &good),
        IngestOutcome::Symbol(SymbolOutcome::Conflict)
    );
    for esi in (0..tx.k()).filter(|&e| e != 5) {
        let s = tx.symbol(0, esi);
        rx.ingest_symbol(tx.tag, 0, esi, &s);
    }
    rx.run_until_idle().expect("décodage");
    assert_eq!(
        rx.chunk_state(0),
        Some(ChunkState::Partial),
        "K-1 ESI utilisables"
    );
    // Répétitions de la bonne version : 3 contre 1, conflit tranché, bloc décodé.
    rx.ingest_symbol(tx.tag, 0, 5, &good);
    rx.ingest_symbol(tx.tag, 0, 5, &good);
    rx.run_until_idle().expect("décodage");
    let c = rx.counters().clone();
    assert_eq!((c.symbol_conflicts, c.symbol_conflicts_resolved), (1, 1));
    assert_eq!(
        c.merkle_failures, 0,
        "la version corrompue n'a jamais été utilisée"
    );
    final_ok(&mut rx, &data);
}

#[test]
fn fragment_conflict_is_quarantined_until_majority() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (data, mut tx) = one_chunk(dir.path(), 4);
    let mut rx = Receiver::open(&dir.path().join("rx"), Limits::default()).expect("open");
    announce(&mut rx, &tx);
    let sym = tx.symbol(0, 9);
    let frags = Tx::fragments(tx.tag, 0, 9, &sym);
    let mut bad = frags[2];
    bad.payload[0] ^= 1;
    assert_eq!(
        rx.ingest_v1(&bad),
        IngestOutcome::Fragment(FragmentOutcome::New)
    );
    let mut outs = Vec::new();
    for p in &frags {
        outs.push(rx.ingest_v1(p));
    }
    assert_eq!(outs[2], IngestOutcome::Fragment(FragmentOutcome::Conflict));
    assert!(
        !outs.contains(&IngestOutcome::Symbol(SymbolOutcome::Stored)),
        "symbole retenu en quarantaine d'assemblage"
    );
    assert_eq!(rx.counters().assembly_quarantined_symbols, 1);
    rx.ingest_v1(&frags[2]);
    assert_eq!(
        rx.ingest_v1(&frags[2]),
        IngestOutcome::Symbol(SymbolOutcome::Stored)
    );
    for esi in (0..tx.k()).filter(|&e| e != 9) {
        let s = tx.symbol(0, esi);
        rx.ingest_symbol(tx.tag, 0, esi, &s);
    }
    rx.run_until_idle().expect("décodage");
    assert_eq!(rx.counters().fragment_conflicts, 1);
    final_ok(&mut rx, &data);
}

#[test]
fn fake_manifests_are_rejected() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (_, tx) = one_chunk(dir.path(), 5);
    let root = dir.path().join("rx");
    let mut rx = Receiver::open(&root, Limits::default()).expect("open");
    let tag_of = |b: &[u8; 256]| {
        let mut t = [0u8; 8];
        t.copy_from_slice(&vq_content::sha256(b)[..8]);
        t
    };
    // Champ modifié, tag recalculé : C incohérent avec S.
    let mut m = tx.bytes;
    m[29] ^= 1;
    assert_eq!(
        rx.ingest_manifest(tag_of(&m), &m),
        IngestOutcome::Manifest(ManifestOutcome::Rejected(ManifestReject::Invalid))
    );
    // Octet réservé non nul.
    let mut m = tx.bytes;
    m[240] = 1;
    assert_eq!(
        rx.ingest_manifest(tag_of(&m), &m),
        IngestOutcome::Manifest(ManifestOutcome::Rejected(ManifestReject::Invalid))
    );
    // Hash incohérent : octets modifiés sous le tag d'origine (aussi par fragments V1).
    let mut m = tx.bytes;
    m[70] ^= 0x80;
    let mut last = None;
    for p in Tx::manifest_packets_for(&m, tx.tag) {
        last = Some(rx.ingest_v1(&p));
    }
    assert_eq!(
        last,
        Some(IngestOutcome::Manifest(ManifestOutcome::Rejected(
            ManifestReject::TagMismatch
        )))
    );
    assert!(rx.pending_manifest().is_none());
    assert_eq!(rx.counters().manifests_rejected, 3);
    assert!(rx.snapshot().last_rejection.is_some());
    assert_eq!(session_count(&root), 0);
}

#[test]
fn lying_merkle_root_never_produces_a_final_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (_, mut tx) = one_chunk(dir.path(), 6);
    // Manifeste structurellement valide, racine Merkle fausse, tag cohérent.
    let liar = ManifestV1::new(
        tx.manifest.file_size,
        tx.manifest.file_sha256,
        [0x42; 32],
        "un.bin",
    )
    .expect("manifeste");
    let (bytes, tag) = (liar.to_bytes(), liar.tag());
    let limits = Limits {
        max_decode_attempts: 1,
        max_quarantine_rounds: 2,
        ..Limits::default()
    };
    let mut rx = Receiver::open(&dir.path().join("rx"), limits).expect("open");
    rx.ingest_manifest(tag, &bytes);
    rx.confirm(liar.id()).expect("confirmation");
    for round in 0..2u32 {
        let esis: Vec<u32> = if round == 0 {
            (0..tx.k()).collect()
        } else {
            (tx.k()..tx.k() + 64).collect()
        };
        for esi in esis {
            let s = tx.symbol(0, esi);
            rx.ingest_symbol(tag, 0, esi, &s);
        }
        rx.run_until_idle().expect("décodage");
    }
    let c = rx.counters().clone();
    assert_eq!(c.quarantines, 2);
    assert_eq!(
        c.quarantine_purges, 1,
        "symboles purgés après les tours bornés"
    );
    assert_eq!(rx.chunk_state(0), Some(ChunkState::Missing));
    assert_eq!(rx.snapshot().verified_bytes, 0);
    assert!(matches!(rx.finalize(), Err(RxError::NotComplete { .. })));
    assert!(!rx.session_dir().expect("session").join("final").exists());
}

#[test]
fn wrong_file_sha_is_never_published() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (_, mut tx) = one_chunk(dir.path(), 7);
    let liar = ManifestV1::new(
        tx.manifest.file_size,
        [0x24; 32],
        tx.manifest.merkle_root,
        "un.bin",
    )
    .expect("manifeste");
    let mut rx = Receiver::open(&dir.path().join("rx"), Limits::default()).expect("open");
    rx.ingest_manifest(liar.tag(), &liar.to_bytes());
    rx.confirm(liar.id()).expect("confirmation");
    for esi in 0..tx.k() {
        let s = tx.symbol(0, esi);
        rx.ingest_symbol(liar.tag(), 0, esi, &s);
    }
    rx.run_until_idle().expect("décodage");
    assert_eq!(rx.state(), RxState::FinalVerify, "chaque chunk est prouvé");
    assert!(matches!(rx.finalize(), Err(RxError::FinalHashMismatch)));
    assert_eq!(rx.state(), RxState::Error);
    let session = rx.session_dir().expect("session");
    assert!(!session.join("final").exists());
    assert!(session.join("file.part").exists(), "rien n'est publié");
}

#[test]
fn excessive_size_is_refused_before_any_allocation() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().join("rx");
    let mut rx = Receiver::open(&root, Limits::default()).expect("open");
    // 200 Gio : au-delà de la limite produit par défaut (100 Gio).
    let huge = ManifestV1::new(200 * GIB, [1; 32], [2; 32], "énorme.bin").expect("manifeste");
    assert_eq!(
        rx.ingest_manifest(huge.tag(), &huge.to_bytes()),
        IngestOutcome::Manifest(ManifestOutcome::Rejected(ManifestReject::TooLarge))
    );
    // Limite configurée à 1 Mio, fichier de 2 Mio.
    let mut rx = Receiver::open(
        &root,
        Limits {
            max_file_size: MIB,
            ..Limits::default()
        },
    )
    .expect("open");
    let two = ManifestV1::new(2 * MIB, [1; 32], [2; 32], "deux.bin").expect("manifeste");
    assert_eq!(
        rx.ingest_manifest(two.tag(), &two.to_bytes()),
        IngestOutcome::Manifest(ManifestOutcome::Rejected(ManifestReject::TooLarge))
    );
    assert_eq!(rx.counters().manifests_too_large, 1);
    assert!(matches!(
        rx.confirm(two.id()),
        Err(RxError::UnknownManifest)
    ));
    assert_eq!(session_count(&root), 0, "aucun fichier créé");
    // Budget disque insuffisant : refus à la confirmation, rien n'est créé.
    let mut rx = Receiver::open(
        &root,
        Limits {
            disk_budget: Some(10 * MIB),
            ..Limits::default()
        },
    )
    .expect("open");
    let m = ManifestV1::new(MIB, [1; 32], [2; 32], "m.bin").expect("manifeste");
    rx.ingest_manifest(m.tag(), &m.to_bytes());
    assert!(matches!(
        rx.confirm(m.id()),
        Err(RxError::InsufficientStorage { .. })
    ));
    assert_eq!(session_count(&root), 0);
}

/// Une session relue du stockage n'est reprise que si son fichier tient dans la limite : ni son
/// état en mémoire ni `file.part` ne sont dimensionnés par un manifeste trop grand.
#[test]
fn persisted_session_beyond_the_size_limit_is_not_resumed() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().join("rx");
    let big = ManifestV1::new(2 * MIB, [1; 32], [2; 32], "deux.bin").expect("manifeste");
    let mut rx = Receiver::open(&root, Limits::default()).expect("open");
    rx.ingest_manifest(big.tag(), &big.to_bytes());
    rx.confirm(big.id()).expect("accord");
    drop(rx);
    let limits = |max_file_size| Limits {
        max_file_size,
        ..Limits::default()
    };
    let mut rx = Receiver::open(&root, limits(2 * MIB - 1)).expect("open");
    assert_eq!(rx.sessions().len(), 1);
    assert!(matches!(
        rx.resume_session(big.id()),
        Err(RxError::FileTooLarge { size, limit }) if size == 2 * MIB && limit == size - 1
    ));
    assert!(rx.active_tag().is_none());
    // À la limite exacte, la reprise a lieu ; la session refusée n'avait rien perdu.
    let mut rx = Receiver::open(&root, limits(2 * MIB)).expect("open");
    rx.resume_session(big.id()).expect("reprise");
}

#[test]
fn hostile_name_stays_inside_session_directory() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = random_bytes(5000, 8);
    let mut tx = Tx::from_bytes(dir.path(), "../../foo", &data);
    assert_eq!(tx.manifest.name, "../../foo");
    let root = dir.path().join("rx");
    let mut rx = Receiver::open(&root, Limits::default()).expect("open");
    announce(&mut rx, &tx);
    let info = rx.snapshot().manifest.expect("manifeste");
    assert!(!info.safe_name.contains('/') && !info.safe_name.contains('\\'));
    assert!(!info.safe_name.contains(".."));
    for esi in 0..tx.k() {
        let s = tx.symbol(0, esi);
        rx.ingest_symbol(tx.tag, 0, esi, &s);
    }
    // Symboles adressés hors du fichier : refusés et comptés.
    let s = tx.symbol(0, 0);
    assert_eq!(
        rx.ingest_symbol(tx.tag, 1, 0, &s),
        IngestOutcome::Symbol(SymbolOutcome::InvalidBlock)
    );
    rx.run_until_idle().expect("décodage");
    let done = rx.finalize().expect("finalisation");
    let session = rx.session_dir().expect("session");
    assert_eq!(done.path.parent(), Some(session.join("final").as_path()));
    assert_eq!(done.safe_name, info.safe_name);
    assert!(fs::read(&done.path).expect("lecture") == data);
    assert!(!dir.path().join("foo").exists() && !root.join("foo").exists());
}

/// Fichier de deux chunks (K = 1025).
fn two_chunks(dir: &Path, seed: u64) -> (Vec<u8>, Tx) {
    let data = random_bytes(2 * 262_144 - 777, seed);
    let tx = Tx::from_bytes(dir, "deux.bin", &data);
    assert_eq!(tx.c(), 2);
    (data, tx)
}

#[test]
fn io_error_during_purge_does_not_strand_blocks() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (_, mut tx) = two_chunks(dir.path(), 21);
    let limits = Limits {
        max_quarantine_rounds: 1,
        ..Limits::default()
    };
    let mut rx = Receiver::open(&dir.path().join("rx"), limits).expect("open");
    announce(&mut rx, &tx);
    let k = tx.k();
    // Bloc 0 : exactement K symboles dont un faux (quarantaine puis purge) ; bloc 1 : sain.
    for esi in 0..k {
        let s = tx.symbol(0, esi);
        let s = if esi == 5 { corrupt(s) } else { s };
        rx.ingest_symbol(tx.tag, 0, esi, &s);
    }
    for esi in 0..k {
        let s = tx.symbol(1, esi);
        rx.ingest_symbol(tx.tag, 1, esi, &s);
    }
    // Obstacle : la réécriture du segment (purge du bloc 0) échoue.
    let obstacle = rx
        .session_dir()
        .expect("session")
        .join("symbols")
        .join("seg-00000000.tmp");
    fs::create_dir_all(&obstacle).expect("obstacle");
    let r = rx.poll();
    assert!(r.is_err(), "l'échec d'E/S est signalé : {r:?}");
    fs::remove_dir_all(&obstacle).expect("retrait de l'obstacle");
    // Le chunk 1, prouvé dans le même lot, n'est pas perdu.
    assert_eq!(rx.chunk_state(1), Some(ChunkState::Verified));
    assert_ne!(rx.chunk_state(0), Some(ChunkState::Decoding));
    let c = rx.counters().clone();
    assert!(c.io_errors >= 1, "{c:?}");
    // Aucun bloc ne reste en DECODING sans travail en vol.
    let _ = rx.run_until_idle();
    assert_eq!(rx.chunk_counts().decoding, 0);
    assert_eq!(
        rx.state(),
        RxState::Error,
        "session suspendue, cause visible"
    );
    assert!(rx.snapshot().error.is_some());
}

#[test]
fn scheduling_error_after_collect_keeps_collected_results() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = random_bytes(3 * 262_144 - 99, 22);
    let mut tx = Tx::from_bytes(dir.path(), "trois.bin", &data);
    let limits = Limits {
        worker_threads: 1,
        active_decoders: 1,
        ..Limits::default()
    };
    let mut rx = Receiver::open(&dir.path().join("rx"), limits).expect("open");
    announce(&mut rx, &tx);
    let k = tx.k();
    for esi in 0..k {
        let s = tx.symbol(0, esi);
        rx.ingest_symbol(tx.tag, 0, esi, &s);
    }
    // Le bloc 0 part au thread de travail.
    rx.poll().expect("poll");
    assert_eq!(rx.chunk_state(0), Some(ChunkState::Decoding));
    // Bloc 1 décodable, mais son image RAM est évincée par un symbole du bloc 2.
    for esi in 0..k {
        let s = tx.symbol(1, esi);
        rx.ingest_symbol(tx.tag, 1, esi, &s);
    }
    let s = tx.symbol(2, 0);
    rx.ingest_symbol(tx.tag, 2, 0, &s);
    // Le segment disparaît : la relecture du bloc 1 échouera après la collecte du bloc 0.
    let symbols = rx.session_dir().expect("session").join("symbols");
    fs::rename(
        symbols.join("seg-00000000.seg"),
        symbols.join("ailleurs.bin"),
    )
    .expect("renommage");
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let r = rx.poll();
    assert!(r.is_err(), "la relecture impossible est signalée : {r:?}");
    assert_eq!(
        rx.chunk_state(0),
        Some(ChunkState::Verified),
        "le résultat collecté n'est pas perdu"
    );
    assert_eq!(rx.chunk_counts().decoding, 0);
    assert!(rx.counters().io_errors >= 1);
    assert_eq!(rx.state(), RxState::Error);
}

/// Écart `d` non nul, confiné au fragment 2 (octets 64..96), tel que CRC32C(x ⊕ d) = CRC32C(x)
/// pour tout message x dont les 256 derniers octets portent d : CRC32C est affine, son noyau
/// linéaire se trouve par élimination de Gauss sur 40 bits candidats.
fn crc_kernel_delta() -> [u8; 256] {
    let zero = [0u8; 256];
    let base = vq_wire::crc32c(&zero);
    let bits: Vec<usize> = (0..40).map(|i| 64 * 8 + i * 5).collect();
    // basis[p] : vecteur réduit de bit de tête p, avec sa combinaison de bits candidats.
    let mut basis: [Option<(u32, u64)>; 32] = [None; 32];
    for (i, &bit) in bits.iter().enumerate() {
        let mut v = zero;
        v[bit / 8] ^= 0x80 >> (bit % 8);
        let mut row = (vq_wire::crc32c(&v) ^ base, 1u64 << i);
        while row.0 != 0 {
            let p = 31 - row.0.leading_zeros() as usize;
            match basis[p] {
                Some(b) => {
                    row.0 ^= b.0;
                    row.1 ^= b.1;
                }
                None => {
                    basis[p] = Some(row);
                    break;
                }
            }
        }
        if row.0 == 0 {
            let mut d = zero;
            for (j, &b) in bits.iter().enumerate() {
                if row.1 >> j & 1 == 1 {
                    d[b / 8] ^= 0x80 >> (b % 8);
                }
            }
            assert!(d.iter().any(|&b| b != 0));
            assert!(d[..64].iter().chain(&d[96..]).all(|&b| b == 0));
            return d;
        }
    }
    panic!("aucune combinaison nulle trouvée");
}

fn xor(a: &[u8; 256], b: &[u8; 256]) -> [u8; 256] {
    let mut o = *a;
    for (x, y) in o.iter_mut().zip(b) {
        *x ^= y;
    }
    o
}

#[test]
fn crc_kernel_delta_collides() {
    let d = crc_kernel_delta();
    let x: [u8; 256] = random_bytes(256, 9).try_into().expect("256");
    assert_ne!(x, xor(&x, &d));
    assert_eq!(vq_wire::crc32c(&x), vq_wire::crc32c(&xor(&x, &d)));
    // Même collision sur un enregistrement du magasin (8 octets d'en-tête + symbole).
    let mut a = vec![1, 2, 3, 4, 5, 6, 7, 8];
    a.extend_from_slice(&x);
    let mut b = vec![1, 2, 3, 4, 5, 6, 7, 8];
    b.extend_from_slice(&xor(&x, &d));
    assert_eq!(vq_wire::crc32c(&a), vq_wire::crc32c(&b));
}

#[test]
fn crc_colliding_forgery_is_a_conflict_not_a_duplicate() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (data, mut tx) = one_chunk(dir.path(), 23);
    let d = crc_kernel_delta();
    let mut rx = Receiver::open(&dir.path().join("rx"), Limits::default()).expect("open");

    // Avant manifeste : les deux versions sont gardées dans le tampon.
    let s1 = tx.symbol(0, 1);
    assert_eq!(
        rx.ingest_symbol(tx.tag, 0, 1, &xor(&s1, &d)),
        IngestOutcome::Symbol(SymbolOutcome::Buffered)
    );
    assert_eq!(
        rx.ingest_symbol(tx.tag, 0, 1, &s1),
        IngestOutcome::Symbol(SymbolOutcome::Buffered),
        "un faux de même CRC n'est pas un doublon"
    );
    announce(&mut rx, &tx);
    assert_eq!(rx.counters().symbol_conflicts, 1, "{:?}", rx.counters());

    // Session : un faux de même CRC puis la copie authentique.
    let good = tx.symbol(0, 5);
    assert_eq!(
        rx.ingest_symbol(tx.tag, 0, 5, &xor(&good, &d)),
        IngestOutcome::Symbol(SymbolOutcome::Stored)
    );
    assert_eq!(
        rx.ingest_symbol(tx.tag, 0, 5, &good),
        IngestOutcome::Symbol(SymbolOutcome::Conflict)
    );

    // Assemblage V1 : fragment 2 faux (même CRC de symbole), puis copies authentiques.
    let s9 = tx.symbol(0, 9);
    for p in Tx::fragments(tx.tag, 0, 9, &xor(&s9, &d)) {
        rx.ingest_v1(&p);
    }
    let authentic = Tx::fragments(tx.tag, 0, 9, &s9)[2];
    let mut outs = Vec::new();
    for _ in 0..3 {
        outs.push(rx.ingest_v1(&authentic));
    }
    assert_eq!(
        outs.last(),
        Some(&IngestOutcome::Symbol(SymbolOutcome::Conflict)),
        "le symbole corrigé est livré au magasin : {outs:?}"
    );

    // Répétitions authentiques : les votes tranchent, aucune preuve Merkle n'échoue.
    for _ in 0..3 {
        rx.ingest_symbol(tx.tag, 0, 1, &s1);
        rx.ingest_symbol(tx.tag, 0, 5, &good);
        rx.ingest_symbol(tx.tag, 0, 9, &s9);
    }
    for esi in (0..tx.k()).filter(|e| ![1, 5, 9].contains(e)) {
        let s = tx.symbol(0, esi);
        rx.ingest_symbol(tx.tag, 0, esi, &s);
    }
    rx.run_until_idle().expect("décodage");
    let c = rx.counters().clone();
    assert_eq!(c.merkle_failures, 0, "{c:?}");
    assert_eq!(rx.chunk_state(0), Some(ChunkState::Verified));
    final_ok(&mut rx, &data);
}
