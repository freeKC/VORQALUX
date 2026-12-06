//! Corpus de tailles : prepare -> read_record -> verify_record, altérations et changements de source.

mod common;

use std::fs::{File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicBool, Ordering};

use common::{pseudo_random, TempDir};
use vq_content::{
    leaf_hash, prepare, verify_proof, verify_record, ContentError, Prepared, SourceChange,
    CHUNK_SIZE,
};

const C: usize = CHUNK_SIZE;

fn sizes() -> Vec<usize> {
    vec![0, 1, 255, 256, 257, C - 1, C, C + 1, 3 * C + 12_345]
}

fn prepare_ok(path: &std::path::Path) -> Prepared {
    let cancel = AtomicBool::new(false);
    prepare(path, &mut |_, _| {}, &cancel).expect("prepare")
}

#[test]
fn corpus_roundtrip_and_tampering() {
    let dir = TempDir::new("corpus");
    for (k, &size) in sizes().iter().enumerate() {
        let data = pseudo_random(size, 0x5eed + k as u64);
        let path = dir.file(&format!("f{size}.bin"), &data);
        let p = prepare_ok(&path);

        let expected_c = size.div_ceil(C).max(1) as u32;
        assert_eq!(p.chunk_count, expected_c, "taille {size}");
        assert_eq!(p.file_size, size as u64);
        assert_eq!(p.file_sha256, vq_content::sha256(&data));
        let d = p.depth();
        assert_eq!(p.record_len(), C + 32 * d as usize);

        let mut file = File::open(&path).unwrap();
        for index in 0..p.chunk_count {
            let len = p.chunk_len(index).unwrap();
            let start = index as usize * C;
            let real_data = &data[start..start + len as usize];
            let record = p.read_record(&mut file, index).unwrap();
            assert_eq!(record.len(), p.record_len());

            // Record valide : retourne exactement les octets réels.
            let out = verify_record(&record, index, len, d, &p.merkle_root).unwrap();
            assert_eq!(out, real_data, "taille {size} index {index}");
            // Cohérence de l'API de preuve.
            let leaf = leaf_hash(index, real_data).unwrap();
            assert!(verify_proof(&leaf, index, &p.proof(index), &p.merkle_root));

            // Un octet modifié dans les données.
            if len > 0 {
                for pos in [0, len as usize / 2, len as usize - 1] {
                    let mut bad = record.clone();
                    bad[pos] ^= 0x01;
                    assert!(
                        matches!(
                            verify_record(&bad, index, len, d, &p.merkle_root),
                            Err(ContentError::ProofMismatch)
                        ),
                        "données altérées acceptées : taille {size} index {index} pos {pos}"
                    );
                }
            }
            // Un octet modifié dans le bourrage.
            if (len as usize) < C {
                for pos in [len as usize, (len as usize + C) / 2, C - 1] {
                    let mut bad = record.clone();
                    bad[pos] = 0x80;
                    assert!(
                        matches!(
                            verify_record(&bad, index, len, d, &p.merkle_root),
                            Err(ContentError::NonZeroPadding { offset }) if offset == pos
                        ),
                        "bourrage altéré accepté : taille {size} index {index} pos {pos}"
                    );
                }
            }
            // Un octet modifié dans la preuve.
            if d > 0 {
                for pos in [C, C + 31, record.len() - 1] {
                    let mut bad = record.clone();
                    bad[pos] ^= 0x40;
                    assert!(matches!(
                        verify_record(&bad, index, len, d, &p.merkle_root),
                        Err(ContentError::ProofMismatch)
                    ));
                }
            }
            // Mauvais index (dans l'arbre, puis hors de l'arbre).
            if d > 0 {
                assert!(verify_record(&record, index ^ 1, len, d, &p.merkle_root).is_err());
            }
            assert!(matches!(
                verify_record(&record, 1u32 << d, len, d, &p.merkle_root),
                Err(ContentError::IndexOutOfRange { .. })
            ));
            // Mauvaise longueur réelle annoncée.
            if len > 0 {
                assert!(verify_record(&record, index, len - 1, d, &p.merkle_root).is_err());
            }
            if (len as usize) < C {
                assert!(verify_record(&record, index, len + 1, d, &p.merkle_root).is_err());
            }
            // Record de mauvaise longueur, mauvaise profondeur, mauvaise racine.
            assert!(matches!(
                verify_record(&record[..record.len() - 1], index, len, d, &p.merkle_root),
                Err(ContentError::RecordLength { .. })
            ));
            let mut longer = record.clone();
            longer.extend_from_slice(&[0u8; 32]);
            assert!(verify_record(&longer, index, len, d + 1, &p.merkle_root).is_err());
            let mut other_root = p.merkle_root;
            other_root[31] ^= 1;
            assert!(verify_record(&record, index, len, d, &other_root).is_err());
        }

        // Index hors limites côté émetteur.
        let bad = p.chunk_count;
        assert!(matches!(
            p.read_record(&mut file, bad),
            Err(ContentError::IndexOutOfRange { .. })
        ));
        assert!(p.try_proof(bad).is_none());
        assert!(p.proof(bad).is_empty());
        assert!(p.chunk_len(bad).is_none());
    }
}

#[test]
fn progress_reports_every_chunk_and_cancel_stops() {
    let dir = TempDir::new("progress");
    let data = pseudo_random(3 * C + 7, 42);
    let path = dir.file("p.bin", &data);
    let cancel = AtomicBool::new(false);
    let mut calls = Vec::new();
    prepare(&path, &mut |done, total| calls.push((done, total)), &cancel).unwrap();
    let total = data.len() as u64;
    assert_eq!(
        calls,
        vec![
            (C as u64, total),
            (2 * C as u64, total),
            (3 * C as u64, total),
            (total, total)
        ]
    );

    // Annulation déclenchée pendant la lecture.
    let mut seen = 0;
    let r = prepare(
        &path,
        &mut |_, _| {
            seen += 1;
            cancel.store(true, Ordering::Relaxed);
        },
        &cancel,
    );
    assert!(matches!(r, Err(ContentError::Cancelled)));
    assert_eq!(seen, 1);

    // Fichier vide : un appel de progression.
    let empty = dir.file("e.bin", b"");
    let cancel = AtomicBool::new(false);
    let mut calls = Vec::new();
    prepare(&empty, &mut |d, t| calls.push((d, t)), &cancel).unwrap();
    assert_eq!(calls, vec![(0, 0)]);
}

#[test]
fn prepare_rejects_directory_and_missing_file() {
    let dir = TempDir::new("notfile");
    let cancel = AtomicBool::new(false);
    let r = prepare(dir.path(), &mut |_, _| {}, &cancel);
    assert!(matches!(
        r,
        Err(ContentError::NotAFile) | Err(ContentError::Io(_))
    ));
    let r = prepare(&dir.path().join("absent"), &mut |_, _| {}, &cancel);
    assert!(matches!(r, Err(ContentError::Io(_))));
}

fn overwrite(path: &std::path::Path, offset: u64, bytes: &[u8]) {
    let mut f = OpenOptions::new().write(true).open(path).unwrap();
    f.seek(SeekFrom::Start(offset)).unwrap();
    f.write_all(bytes).unwrap();
    f.sync_all().unwrap();
}

#[test]
fn source_modified_after_prepare_is_detected() {
    let dir = TempDir::new("modified");
    let data = pseudo_random(2 * C + 100, 7);

    // 1. Contenu modifié à taille constante : la revalidation de feuille (ou la date) le voit.
    let path = dir.file("a.bin", &data);
    let p = prepare_ok(&path);
    let mut file = File::open(&path).unwrap();
    assert!(p.read_record(&mut file, 1).is_ok());
    overwrite(&path, C as u64 + 10, &[data[C + 10] ^ 0xff]);
    let e = p.read_record(&mut file, 1).unwrap_err();
    assert!(
        matches!(
            e,
            ContentError::SourceChanged(SourceChange::ChunkContent { index: 1 })
                | ContentError::SourceChanged(SourceChange::ModifiedTime)
        ),
        "{e:?}"
    );

    // 2. Fichier raccourci.
    let path = dir.file("b.bin", &data);
    let p = prepare_ok(&path);
    let mut file = File::open(&path).unwrap();
    OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap()
        .set_len(C as u64 + 5)
        .unwrap();
    let e = p.read_record(&mut file, 2).unwrap_err();
    assert!(
        matches!(
            e,
            ContentError::SourceChanged(SourceChange::Size { expected, actual })
                if expected == data.len() as u64 && actual == C as u64 + 5
        ),
        "{e:?}"
    );

    // 3. Fichier allongé.
    let path = dir.file("c.bin", &data);
    let p = prepare_ok(&path);
    let mut file = File::open(&path).unwrap();
    overwrite(&path, data.len() as u64, b"extra");
    assert!(matches!(
        p.read_record(&mut file, 0),
        Err(ContentError::SourceChanged(SourceChange::Size { .. }))
    ));

    // 4. Autre fichier de même taille passé à read_record : la feuille ne correspond pas.
    let path = dir.file("d.bin", &data);
    let p = prepare_ok(&path);
    let mut other = data.clone();
    other[5] ^= 1;
    let other_path = dir.file("d2.bin", &other);
    let mut other_file = File::open(&other_path).unwrap();
    let e = p.read_record(&mut other_file, 0).unwrap_err();
    assert!(matches!(e, ContentError::SourceChanged(_)), "{e:?}");

    // 5. Un chunk non modifié reste lisible si seule la date est identique ? Non : toute
    //    modification change la date, et l'erreur doit être explicite plutôt qu'un record faux.
    let path = dir.file("e.bin", &data);
    let p = prepare_ok(&path);
    let mut file = File::open(&path).unwrap();
    overwrite(&path, 0, &[data[0] ^ 1]);
    for index in 0..p.chunk_count {
        match p.read_record(&mut file, index) {
            Err(ContentError::SourceChanged(_)) => {}
            // Si la date n'a pas bougé (granularité du système de fichiers), seuls les chunks
            // réellement modifiés doivent être rejetés.
            Ok(rec) => {
                assert_ne!(index, 0, "chunk modifié servi sans erreur");
                let len = p.chunk_len(index).unwrap();
                verify_record(&rec, index, len, p.depth(), &p.merkle_root).unwrap();
            }
            Err(other) => panic!("erreur inattendue : {other:?}"),
        }
    }
}

#[test]
fn prepare_is_deterministic_and_matches_independent_tree() {
    // Racine recalculée indépendamment de Prepared (arbre complet naïf).
    let dir = TempDir::new("naive");
    let data = pseudo_random(5 * C + 3, 99);
    let path = dir.file("n.bin", &data);
    let p = prepare_ok(&path);
    let chunks: Vec<&[u8]> = data.chunks(C).collect();
    let n = 1usize << p.depth();
    let mut level: Vec<[u8; 32]> = chunks
        .iter()
        .enumerate()
        .map(|(i, c)| leaf_hash(i as u32, c).unwrap())
        .collect();
    for i in chunks.len()..n {
        level.push(vq_content::padding_leaf_hash(i as u32));
    }
    while level.len() > 1 {
        level = level
            .chunks(2)
            .map(|pair| vq_content::parent_hash(&pair[0], &pair[1]))
            .collect();
    }
    assert_eq!(p.merkle_root, level[0]);
    assert_eq!(prepare_ok(&path).merkle_root, p.merkle_root);
    assert!(p.tree_bytes() <= 64 * p.chunk_count as usize + 64 * (p.depth() as usize + 1));
}
