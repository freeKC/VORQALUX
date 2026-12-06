//! Module expérimental FastCDC : bornes, couverture, stabilité, catalogue D1 associé.

mod common;

use common::pseudo_random;
use vq_content::cdc::{self, CdcChunker, AVG_SIZE, MAX_SIZE, MIN_SIZE};
use vq_content::d1;

fn segments(data: &[u8]) -> Vec<(u64, u64)> {
    cdc::segments(data).collect::<Result<_, _>>().unwrap()
}

#[test]
fn segments_cover_input_within_bounds() {
    let data = pseudo_random(12 * 1024 * 1024 + 777, 2024);
    let segs = segments(&data);
    let mut offset = 0u64;
    for (i, &(o, l)) in segs.iter().enumerate() {
        assert_eq!(o, offset);
        assert!(l <= u64::from(MAX_SIZE));
        if i + 1 < segs.len() {
            assert!(l >= u64::from(MIN_SIZE), "chunk {i} trop court : {l}");
        }
        offset += l;
    }
    assert_eq!(offset, data.len() as u64);
    // Moyenne plausible pour des données aléatoires (pas d'égalité stricte : statistique).
    let mean = data.len() as f64 / segs.len() as f64;
    assert!(
        mean > f64::from(AVG_SIZE) / 2.0 && mean < f64::from(AVG_SIZE) * 2.0,
        "moyenne {mean}"
    );
    // Les octets des chunks sont bien ceux du flux.
    for chunk in CdcChunker::new(&data[..]) {
        let c = chunk.unwrap();
        let o = c.offset as usize;
        assert_eq!(&data[o..o + c.data.len()], &c.data[..]);
    }
}

#[test]
fn segmentation_is_deterministic_and_reader_independent() {
    let data = pseudo_random(5 * 1024 * 1024, 7);
    let a = segments(&data);
    let b = segments(&data);
    assert_eq!(a, b);
    // Lecteur qui fournit des morceaux de 1000 octets : mêmes frontières.
    struct Small<'a>(&'a [u8]);
    impl std::io::Read for Small<'_> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = buf.len().min(self.0.len()).min(1000);
            buf[..n].copy_from_slice(&self.0[..n]);
            self.0 = &self.0[n..];
            Ok(n)
        }
    }
    let c: Vec<_> = cdc::segments(Small(&data))
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(a, c);
}

#[test]
fn boundaries_resynchronise_after_insertion() {
    // Propriété recherchée par R9 : une insertion en tête ne décale pas tous les blob_id.
    let base = pseudo_random(8 * 1024 * 1024, 11);
    let mut shifted = b"insertion de quelques octets en tete".to_vec();
    shifted.extend_from_slice(&base);
    let ca = cdc::build_catalog(&base[..]).unwrap();
    let cb = cdc::build_catalog(&shifted[..]).unwrap();
    let ids_a: std::collections::HashSet<_> = ca.entries.iter().map(|e| e.blob_id).collect();
    let shared = cb
        .entries
        .iter()
        .filter(|e| ids_a.contains(&e.blob_id))
        .count();
    assert!(
        shared * 10 >= ca.entries.len() * 8,
        "{shared} blobs partagés sur {}",
        ca.entries.len()
    );
    // À l'inverse, des chunks fixes décalés ne partagent rien.
    let fa = d1::build_fixed(&base[..], d1::FIXED_CHUNK_SIZE, None).unwrap();
    let fb = d1::build_fixed(&shifted[..], d1::FIXED_CHUNK_SIZE, None).unwrap();
    let fixed_a: std::collections::HashSet<_> = fa.entries.iter().map(|e| e.blob_id).collect();
    assert_eq!(
        fb.entries
            .iter()
            .filter(|e| fixed_a.contains(&e.blob_id))
            .count(),
        0
    );
}

#[test]
fn cdc_catalog_parses_and_matches_file_hash() {
    let data = pseudo_random(3 * 1024 * 1024 + 5, 3);
    let cat = cdc::build_catalog(&data[..]).unwrap();
    assert_eq!(cat.header.total_size, data.len() as u64);
    assert_eq!(cat.header.file_sha256, vq_content::sha256(&data));
    let bytes = cat.to_bytes();
    let (parsed, id) = d1::parse_catalog(&bytes, d1::DEFAULT_MAX_ENTRIES).unwrap();
    assert_eq!(parsed, cat);
    assert_eq!(id, d1::catalog_id(&bytes));
    for e in &cat.entries {
        let o = e.offset as usize;
        assert_eq!(
            e.blob_id,
            vq_content::blob_id(&data[o..o + e.length as usize])
        );
    }
}

/// Non-régression : frontières produites par fastcdc 5.0.0 avec les paramètres épinglés sur
/// un flux pseudo-aléatoire fixé. Ce n'est PAS un oracle indépendant : ces valeurs ont été
/// relevées sur cette implémentation et servent à détecter tout changement de comportement
/// (mise à jour de crate, paramètre modifié) qui invaliderait des catalogues existants.
#[test]
fn pinned_boundaries_regression() {
    let data = pseudo_random(4 * 1024 * 1024, 0xC0FFEE);
    let lens: Vec<u64> = segments(&data).iter().map(|s| s.1).collect();
    assert_eq!(lens, PINNED_LENGTHS.to_vec());
}

const PINNED_LENGTHS: &[u64] = &[
    313_995, 297_250, 457_144, 121_976, 652_883, 462_446, 318_451, 506_505, 418_655, 498_120,
    146_879,
];
