//! Concordance avec les fixtures du kit (`docs/spec/fixtures/v1.json`, `docs/spec/fixtures/research_v3.json`).

mod common;

use std::fs::File;
use std::sync::atomic::AtomicBool;

use common::{fixture, hex, hex32, TempDir};
use vq_content::d1::{self, CatalogBuilder, CatalogReader};
use vq_content::{blob_id, prepare, verify_record, ContentError, Prepared, CHUNK_SIZE};

fn prepare_bytes(dir: &TempDir, name: &str, data: &[u8]) -> (Prepared, std::path::PathBuf) {
    let path = dir.file(name, data);
    let cancel = AtomicBool::new(false);
    let p = prepare(&path, &mut |_, _| {}, &cancel).expect("prepare");
    (p, path)
}

#[test]
fn v1_merkle_three_chunks() {
    let fx = fixture("v1.json");
    let m = &fx["merkle_three_chunks"];
    // bytes(range(256)) répété 2048 fois puis "end".
    let mut data: Vec<u8> = (0..=255u8).cycle().take(256 * 2048).collect();
    data.extend_from_slice(b"end");
    let dir = TempDir::new("three");
    let (p, path) = prepare_bytes(&dir, "three.bin", &data);

    assert_eq!(p.chunk_count, 3);
    assert_eq!(p.depth(), 2);
    assert_eq!(p.file_size, data.len() as u64);
    assert_eq!(p.merkle_root, hex32(m["root_hex"].as_str().unwrap()));
    assert_eq!(p.file_sha256, vq_content::sha256(&data));

    let mut file = File::open(&path).unwrap();
    let proofs = m["proofs"].as_array().unwrap();
    assert_eq!(proofs.len(), 3);
    for entry in proofs {
        let index = entry["index"].as_u64().unwrap() as u32;
        let length = entry["length"].as_u64().unwrap() as u32;
        assert_eq!(p.chunk_len(index), Some(length));
        assert_eq!(
            p.leaf(index),
            Some(&hex32(entry["leaf_hex"].as_str().unwrap()))
        );
        let expected: Vec<[u8; 32]> = entry["proof_hex"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| hex32(h.as_str().unwrap()))
            .collect();
        assert_eq!(p.proof(index), expected);

        let record = p.read_record(&mut file, index).unwrap();
        assert_eq!(record.len(), CHUNK_SIZE + 64);
        let start = index as usize * CHUNK_SIZE;
        let real = verify_record(&record, index, length, 2, &p.merkle_root).unwrap();
        assert_eq!(real, &data[start..start + length as usize]);
    }
}

#[test]
fn v1_small_manifest_sha_and_root() {
    let fx = fixture("v1.json");
    let data = hex(fx["small_file_hex"].as_str().unwrap());
    assert_eq!(data, b"VORQALUX fixture\n");
    let manifest = hex(fx["manifest_hex"].as_str().unwrap());
    assert_eq!(manifest.len(), 256);
    let dir = TempDir::new("small");
    let (p, path) = prepare_bytes(&dir, "fixture.bin", &data);

    assert_eq!(&manifest[12..20], &p.file_size.to_be_bytes());
    assert_eq!(&manifest[26..30], &p.chunk_count.to_be_bytes());
    assert_eq!(&manifest[30..62], &p.file_sha256);
    assert_eq!(&manifest[62..94], &p.merkle_root);
    assert_eq!(p.depth(), 0);
    assert!(p.proof(0).is_empty());

    let mut file = File::open(&path).unwrap();
    let record = p.read_record(&mut file, 0).unwrap();
    assert_eq!(record.len(), CHUNK_SIZE);
    let real = verify_record(&record, 0, data.len() as u32, 0, &p.merkle_root).unwrap();
    assert_eq!(real, &data[..]);
}

#[test]
fn v1_empty_manifest_sha_and_root() {
    let fx = fixture("v1.json");
    let manifest = hex(fx["empty_manifest_hex"].as_str().unwrap());
    let dir = TempDir::new("empty");
    let (p, path) = prepare_bytes(&dir, "empty.bin", b"");

    assert_eq!(p.file_size, 0);
    assert_eq!(p.chunk_count, 1);
    assert_eq!(&manifest[12..20], &0u64.to_be_bytes());
    assert_eq!(&manifest[26..30], &1u32.to_be_bytes());
    assert_eq!(&manifest[30..62], &p.file_sha256);
    assert_eq!(&manifest[62..94], &p.merkle_root);
    assert!(p.proof(0).is_empty());
    assert_eq!(p.chunk_len(0), Some(0));

    let mut file = File::open(&path).unwrap();
    let record = p.read_record(&mut file, 0).unwrap();
    assert_eq!(record, vec![0u8; CHUNK_SIZE]);
    assert_eq!(
        verify_record(&record, 0, 0, 0, &p.merkle_root).unwrap(),
        b""
    );
}

fn research_chunks() -> Vec<Vec<u8>> {
    vec![
        b"VORQALUX".to_vec(),
        (0..16u8).collect(),
        b"VORQALUX".to_vec(),
    ]
}

#[test]
fn research_v3_catalog_vectors() {
    let fx = fixture("research_v3.json");
    let mut b = CatalogBuilder::new();
    for c in research_chunks() {
        b.push_chunk(&c).unwrap();
    }
    let cat = b.finish();
    let bytes = cat.to_bytes();
    assert_eq!(bytes, hex(fx["catalog_hex"].as_str().unwrap()));
    assert_eq!(cat.id(), hex32(fx["catalog_id"].as_str().unwrap()));
    assert_eq!(d1::catalog_id(&bytes), cat.id());
    assert_eq!(
        cat.header.file_sha256,
        hex32(fx["file_sha256"].as_str().unwrap())
    );
    let ids: Vec<[u8; 32]> = fx["blob_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| hex32(h.as_str().unwrap()))
        .collect();
    for (c, id) in research_chunks().iter().zip(&ids) {
        assert_eq!(blob_id(c), *id);
    }
    assert_eq!(
        ids[0], ids[2],
        "même contenu, même blob_id quelle que soit la position"
    );
    let entry_ids: Vec<[u8; 32]> = cat.entries.iter().map(|e| e.blob_id).collect();
    assert_eq!(entry_ids, ids);

    // Écriture en flux = sérialisation canonique.
    let mut out = Vec::new();
    let id = cat.write_to(&mut out).unwrap();
    assert_eq!(out, bytes);
    assert_eq!(id, cat.id());

    // Parseur en mémoire et parseur en flux.
    let (parsed, pid) = d1::parse_catalog(&bytes, 10).unwrap();
    assert_eq!(parsed, cat);
    assert_eq!(pid, cat.id());
    let mut reader = CatalogReader::new(&bytes[..], 10).unwrap();
    assert_eq!(reader.header().total_size, 32);
    let streamed: Vec<_> = reader.by_ref().collect::<Result<_, _>>().unwrap();
    assert_eq!(streamed, cat.entries);
    assert_eq!(reader.catalog_id(), Some(cat.id()));
    let verified = CatalogReader::new(&bytes[..], 10)
        .unwrap()
        .finish()
        .unwrap();
    assert_eq!(verified.catalog_id, cat.id());
    assert_eq!(verified.header, cat.header);
}

#[test]
fn research_v3_empty_catalog() {
    let fx = fixture("research_v3.json");
    let cat = CatalogBuilder::new().finish();
    let bytes = cat.to_bytes();
    assert_eq!(bytes, hex(fx["empty_catalog_hex"].as_str().unwrap()));
    let (parsed, _) = d1::parse_catalog(&bytes, 0).unwrap();
    assert_eq!(parsed.header.total_size, 0);
    assert!(parsed.entries.is_empty());
    // Le constructeur à chunks fixes donne le même catalogue pour un flux vide.
    let fixed = d1::build_fixed(&[][..], d1::FIXED_CHUNK_SIZE, None).unwrap();
    assert_eq!(fixed.to_bytes(), bytes);
}

fn reference_catalog() -> Vec<u8> {
    hex(fixture("research_v3.json")["catalog_hex"].as_str().unwrap())
}

fn set_u64(buf: &mut [u8], at: usize, v: u64) {
    buf[at..at + 8].copy_from_slice(&v.to_be_bytes());
}

/// Rejet attendu par les deux parseurs (mémoire et flux).
fn assert_rejected(bytes: &[u8], max: u64, check: impl Fn(&ContentError) -> bool) {
    let e = d1::parse_catalog(bytes, max).expect_err("parse_catalog aurait dû rejeter");
    assert!(check(&e), "erreur inattendue (mémoire) : {e:?}");
    let streamed = CatalogReader::new(bytes, max).and_then(|r| r.finish());
    let e = streamed.expect_err("CatalogReader aurait dû rejeter");
    assert!(check(&e), "erreur inattendue (flux) : {e:?}");
}

#[test]
fn research_v3_rejections() {
    let good = reference_catalog();

    // Tronqué (comme l'oracle : d[:-1]), et tronqué dans l'en-tête.
    assert_rejected(&good[..good.len() - 1], 10, |e| {
        matches!(
            e,
            ContentError::CatalogTruncated | ContentError::CatalogLength { .. }
        )
    });
    assert_rejected(&good[..30], 10, |e| {
        matches!(e, ContentError::CatalogTruncated)
    });
    assert_rejected(&[], 10, |e| matches!(e, ContentError::CatalogTruncated));

    // Octets en trop.
    let mut long = good.clone();
    long.push(0);
    assert_rejected(&long, 10, |e| {
        matches!(
            e,
            ContentError::CatalogTrailingData | ContentError::CatalogLength { .. }
        )
    });

    // Magic invalide.
    let mut bad = good.clone();
    bad[0] = b'X';
    assert_rejected(&bad, 10, |e| matches!(e, ContentError::CatalogHeader));

    // Offset incohérent (oracle : bad[59] = 1, octet de poids faible de l'offset de l'entrée 0).
    let mut bad = good.clone();
    bad[59] = 1;
    assert_rejected(&bad, 10, |e| {
        matches!(
            e,
            ContentError::CatalogOffset {
                index: 0,
                expected: 0,
                found: 1
            }
        )
    });

    // Offset incohérent sur une entrée intermédiaire.
    let mut bad = good.clone();
    set_u64(&mut bad, 52 + 48, 9);
    assert_rejected(&bad, 10, |e| {
        matches!(e, ContentError::CatalogOffset { index: 1, .. })
    });

    // Longueur nulle.
    let mut bad = good.clone();
    set_u64(&mut bad, 52 + 8, 0);
    assert_rejected(&bad, 10, |e| {
        matches!(e, ContentError::CatalogZeroLength { index: 0 })
    });

    // Dépassement : longueur u64::MAX (offset + longueur déborderait u64).
    let mut bad = good.clone();
    set_u64(&mut bad, 52 + 48 + 8, u64::MAX);
    assert_rejected(&bad, 10, |e| {
        matches!(e, ContentError::CatalogOverflow { index: 1 })
    });

    // Dépassement de la taille totale sans débordement u64.
    let mut bad = good.clone();
    set_u64(&mut bad, 52 + 2 * 48 + 8, 9);
    assert_rejected(&bad, 10, |e| {
        matches!(e, ContentError::CatalogOverflow { index: 2 })
    });

    // Couverture insuffisante : taille totale annoncée supérieure à la somme.
    let mut bad = good.clone();
    set_u64(&mut bad, 4, 33);
    assert_rejected(&bad, 10, |e| {
        matches!(
            e,
            ContentError::CatalogCoverage {
                covered: 32,
                size: 33
            }
        )
    });

    // Trop d'entrées pour le plafond.
    assert_rejected(&good, 2, |e| {
        matches!(e, ContentError::CatalogTooManyEntries { count: 3, max: 2 })
    });

    // Nombre d'entrées énorme : rejeté sur l'en-tête, sans allocation.
    let mut bad = good.clone();
    set_u64(&mut bad, 12, u64::MAX);
    assert_rejected(&bad, u64::MAX, |e| {
        matches!(e, ContentError::CatalogCountExceedsSize { .. })
    });
    let mut bad = good.clone();
    set_u64(&mut bad, 4, u64::MAX);
    set_u64(&mut bad, 12, u64::MAX);
    assert_rejected(&bad, u64::MAX, |e| {
        matches!(e, ContentError::CatalogOverflow { .. })
    });

    // Plus d'entrées annoncées que présentes.
    let mut bad = good.clone();
    set_u64(&mut bad, 12, 4);
    assert_rejected(&bad, 10, |e| {
        matches!(
            e,
            ContentError::CatalogTruncated | ContentError::CatalogLength { .. }
        )
    });

    // Moins d'entrées annoncées que présentes.
    let mut bad = good.clone();
    set_u64(&mut bad, 12, 2);
    assert_rejected(&bad, 10, |e| {
        matches!(
            e,
            ContentError::CatalogCoverage { .. } | ContentError::CatalogLength { .. }
        )
    });

    // Fichier vide annonçant une entrée.
    let mut bad = hex(fixture("research_v3.json")["empty_catalog_hex"]
        .as_str()
        .unwrap());
    set_u64(&mut bad, 12, 1);
    assert_rejected(&bad, 10, |e| {
        matches!(e, ContentError::CatalogCountExceedsSize { .. })
    });

    // L'itérateur s'arrête après la première erreur.
    let mut bad = good.clone();
    bad[59] = 1;
    let items: Vec<_> = CatalogReader::new(&bad[..], 10).unwrap().collect();
    assert_eq!(items.len(), 1);
    assert!(items[0].is_err());

    // catalog_id distingue un catalogue tronqué.
    assert_ne!(
        d1::catalog_id(&good),
        d1::catalog_id(&good[..good.len() - 1])
    );
}

#[test]
fn every_single_byte_mutation_and_truncation_is_handled() {
    let good = reference_catalog();
    let good_id = d1::catalog_id(&good);
    for pos in 0..good.len() {
        for flip in [0x01u8, 0x80, 0xff] {
            let mut bad = good.clone();
            bad[pos] ^= flip;
            let mem = d1::parse_catalog(&bad, 10);
            let stream = CatalogReader::new(&bad[..], 10).and_then(|r| r.finish());
            assert_eq!(
                mem.is_ok(),
                stream.is_ok(),
                "divergence mémoire/flux à {pos}"
            );
            // Seuls file_sha256 (20..52) et les blob_id (16..48 de chaque entrée) sont libres
            // syntaxiquement ; tout autre octet modifié doit être rejeté.
            let in_entry = pos >= 52 && (pos - 52) % 48 >= 16;
            let free = (20..52).contains(&pos) || in_entry;
            assert_eq!(mem.is_ok(), free, "octet {pos} ^ {flip:#x}");
            if let Ok((_, id)) = mem {
                assert_ne!(id, good_id, "catalog_id insensible à l'octet {pos}");
            }
        }
    }
    for len in 0..good.len() {
        assert!(d1::parse_catalog(&good[..len], 10).is_err());
        assert!(CatalogReader::new(&good[..len], 10)
            .and_then(|r| r.finish())
            .is_err());
    }
}

#[test]
fn builder_rejects_empty_chunk() {
    let mut b = CatalogBuilder::new();
    assert!(matches!(b.push_chunk(b""), Err(ContentError::EmptyChunk)));
    b.push_chunk(b"a").unwrap();
    assert_eq!(b.entry_count(), 1);
    assert_eq!(b.total_size(), 1);
}
