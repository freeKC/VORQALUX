//! **EXPÉRIMENTAL** — segmentation par contenu FastCDC pour le catalogue D1
//! (RECHERCHE_V3 §3.2 et §7, branche R9 PHOTON-DELTA).
//!
//! Ce module ne participe pas au format V1 : les records V1 restent en chunks fixes de
//! 256 Kio et l'arbre Merkle positionnel n'utilise jamais ces frontières. Un format de record
//! FastCDC devra être versionné séparément (RECHERCHE_V3 §3.3).
//!
//! Implémentation et paramètres épinglés, car toute variation déplace les frontières et donc
//! les `blob_id` :
//! - crate `fastcdc` = 5.0.0 (licence MIT), algorithme `v2020` (FastCDC 2020, Xia et al.) ;
//! - min 64 Kio, moyenne 256 Kio, max 1 Mio, normalisation niveau 1, graine Gear 0
//!   (tables Gear par défaut de la crate).
//!
//! Mémoire : `StreamCDC` garde un tampon de `max` octets et alloue chaque chunk produit
//! (≤ 1 Mio) ; l'empreinte est donc bornée par ≈ 2 Mio quelle que soit la taille du flux.

use std::io::{self, Read};

use fastcdc::v2020::{Error as CdcError, Normalization, StreamCDC};

use crate::d1::{Catalog, CatalogBuilder};
use crate::ContentError;

/// Taille minimale d'un chunk (sauf le dernier).
pub const MIN_SIZE: u32 = 65_536;
/// Taille moyenne visée.
pub const AVG_SIZE: u32 = 262_144;
/// Taille maximale d'un chunk.
pub const MAX_SIZE: u32 = 1_048_576;
/// Niveau de normalisation FastCDC épinglé.
pub const NORMALIZATION: Normalization = Normalization::Level1;
/// Graine XOR des tables Gear (0 = tables par défaut).
pub const GEAR_SEED: u64 = 0;

/// Chunk produit par la segmentation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CdcChunk {
    /// Offset dans le flux.
    pub offset: u64,
    /// Octets du chunk (1..=MAX_SIZE).
    pub data: Vec<u8>,
}

impl CdcChunk {
    /// Longueur du chunk.
    pub fn len(&self) -> u64 {
        self.data.len() as u64
    }

    /// Toujours faux pour un chunk produit par [`CdcChunker`] ; fourni par convention.
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
}

/// `StreamCDC` propage `ErrorKind::Interrupted` comme une erreur fatale : on réessaie ici.
struct RetryInterrupted<R>(R);

impl<R: Read> Read for RetryInterrupted<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            match self.0.read(buf) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                other => return other,
            }
        }
    }
}

/// Itérateur en flux sur les chunks FastCDC d'un lecteur.
pub struct CdcChunker<R: Read> {
    inner: StreamCDC<RetryInterrupted<R>>,
    expected_offset: u64,
    failed: bool,
}

impl<R: Read> CdcChunker<R> {
    /// Segmente `reader` avec les paramètres épinglés.
    pub fn new(reader: R) -> CdcChunker<R> {
        CdcChunker {
            inner: StreamCDC::with_level_and_seed(
                RetryInterrupted(reader),
                MIN_SIZE as usize,
                AVG_SIZE as usize,
                MAX_SIZE as usize,
                NORMALIZATION,
                GEAR_SEED,
            ),
            expected_offset: 0,
            failed: false,
        }
    }

    fn check(&mut self, chunk: fastcdc::v2020::ChunkData) -> Result<CdcChunk, ContentError> {
        // Contrôles défensifs : un changement de comportement de la crate ne doit pas produire
        // silencieusement un catalogue incohérent.
        if chunk.offset != self.expected_offset
            || chunk.length != chunk.data.len()
            || chunk.data.is_empty()
            || chunk.data.len() > MAX_SIZE as usize
        {
            return Err(ContentError::Cdc(format!(
                "chunk incohérent (offset {}, longueur {})",
                chunk.offset, chunk.length
            )));
        }
        self.expected_offset = self
            .expected_offset
            .checked_add(chunk.data.len() as u64)
            .ok_or(ContentError::Cdc("débordement d'offset".to_string()))?;
        Ok(CdcChunk {
            offset: chunk.offset,
            data: chunk.data,
        })
    }
}

impl<R: Read> Iterator for CdcChunker<R> {
    type Item = Result<CdcChunk, ContentError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.failed {
            return None;
        }
        let item = match self.inner.next()? {
            Ok(chunk) => self.check(chunk),
            Err(CdcError::IoError(e)) => Err(ContentError::Io(e)),
            Err(CdcError::Empty) => return None,
            Err(CdcError::Other(s)) => Err(ContentError::Cdc(s)),
        };
        if item.is_err() {
            self.failed = true;
        }
        Some(item)
    }
}

/// Frontières `(offset, longueur)` en flux.
pub fn segments<R: Read>(reader: R) -> impl Iterator<Item = Result<(u64, u64), ContentError>> {
    CdcChunker::new(reader).map(|r| r.map(|c| (c.offset, c.len())))
}

/// Catalogue D1 dont les entrées suivent la segmentation FastCDC.
pub fn build_catalog<R: Read>(reader: R) -> Result<Catalog, ContentError> {
    let mut builder = CatalogBuilder::new();
    for chunk in CdcChunker::new(reader) {
        builder.push_chunk(&chunk?.data)?;
    }
    Ok(builder.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_tiny_inputs() {
        assert_eq!(CdcChunker::new(&[][..]).count(), 0);
        let one: Vec<_> = segments(&b"x"[..]).collect::<Result<_, _>>().unwrap();
        assert_eq!(one, vec![(0, 1)]);
        let cat = build_catalog(&[][..]).unwrap();
        assert_eq!(cat.header.entry_count, 0);
    }

    struct Flaky<'a> {
        data: &'a [u8],
        pos: usize,
        toggle: bool,
    }

    impl Read for Flaky<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.toggle = !self.toggle;
            if self.toggle {
                return Err(io::Error::from(io::ErrorKind::Interrupted));
            }
            let n = buf.len().min(self.data.len() - self.pos).min(4096);
            buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }
    }

    #[test]
    fn interrupted_reads_are_retried() {
        let data: Vec<u8> = (0..300_000u32)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
            .collect();
        let reference: Vec<_> = segments(&data[..]).collect::<Result<_, _>>().unwrap();
        let flaky: Vec<_> = segments(Flaky {
            data: &data,
            pos: 0,
            toggle: false,
        })
        .collect::<Result<_, _>>()
        .unwrap();
        assert_eq!(reference, flaky);
    }
}
