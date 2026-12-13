//! Source d'émission (`docs/product/SDK_ARCHITECTURE.md` § 10.2) : contenu de taille connue, lu
//! par positions, dont l'identité observable permet de refuser une modification survenue depuis
//! la préparation.
//!
//! Le protocole impose de lire tout le contenu avant la première image (taille, SHA-256 complet
//! et racine Merkle dans le manifeste), puis de relire chaque chunk pendant l'émission : une
//! source doit donc connaître sa taille et accepter des lectures à n'importe quelle position.
//! Un flux sans taille est mis en tampon par l'hôte avant d'être présenté comme source.
//!
//! Implémentations fournies : [`std::fs::File`] (feature `fs`, active par défaut) et
//! [`MemorySource`] (octets en mémoire, immuables). Un hôte peut implémenter [`Source`] pour un
//! descripteur qu'il détient (partage Android, fichier du Web).

#[cfg(feature = "fs")]
use std::fs::{File, Metadata};
use std::io;
#[cfg(feature = "fs")]
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;
use std::time::SystemTime;

use crate::{ContentError, SourceChange};

/// Identité observable d'une source : taille et date de dernière modification (ou équivalent
/// fourni par l'hôte), relevée par la préparation puis comparée avant chaque relecture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceStamp {
    len: u64,
    // `None` si la plateforme ne fournit pas de date : on s'appuie alors sur la taille et
    // sur la revalidation de feuille, qui reste la garantie forte.
    modified: Option<SystemTime>,
}

impl SourceStamp {
    /// Identité de taille `size` octets et de date de modification `modified`.
    pub fn new(size: u64, modified: Option<SystemTime>) -> SourceStamp {
        SourceStamp {
            len: size,
            modified,
        }
    }

    /// Taille en octets.
    pub fn size(&self) -> u64 {
        self.len
    }

    /// Date de dernière modification, si la source en a une.
    pub fn modified(&self) -> Option<SystemTime> {
        self.modified
    }

    /// Identité d'un fichier d'après ses métadonnées.
    #[cfg(feature = "fs")]
    pub(crate) fn of(meta: &Metadata) -> SourceStamp {
        SourceStamp {
            len: meta.len(),
            modified: meta.modified().ok(),
        }
    }

    /// Compare l'identité mémorisée (`self`) à l'identité observée `now`.
    pub(crate) fn compare(&self, now: &SourceStamp) -> Result<(), ContentError> {
        if self.len != now.len {
            return Err(ContentError::SourceChanged(SourceChange::Size {
                expected: self.len,
                actual: now.len,
            }));
        }
        if self.modified != now.modified {
            return Err(ContentError::SourceChanged(SourceChange::ModifiedTime));
        }
        Ok(())
    }
}

/// Source d'émission : taille connue, lecture positionnelle, identité observable.
///
/// La préparation ([`crate::prepare_source`]) relève [`Source::stamp`] avant et après sa passe
/// de lecture ; chaque relecture d'un record ([`crate::Prepared::read_record_from`]) le compare
/// de nouveau, puis revalide la feuille Merkle du chunk relu (garantie forte : un contenu modifié
/// à taille et date égales est refusé aussi).
pub trait Source {
    /// Identité observable actuelle : taille en octets et date de modification (ou équivalent).
    fn stamp(&self) -> io::Result<SourceStamp>;

    /// Lit à partir de la position `offset` dans `buf` et rend le nombre d'octets lus. Comme
    /// [`std::io::Read::read`], la lecture peut être partielle ; 0 signale la fin de la source
    /// (ou un `buf` vide) ; `ErrorKind::Interrupted` est réessayée par l'appelant.
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<usize>;
}

/// Lit à partir de `offset` jusqu'à remplir `buf` ou atteindre la fin de la source ; rend le
/// nombre d'octets lus (même contrat que `read_full`, en lecture positionnelle).
pub(crate) fn read_full_at(src: &mut dyn Source, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        // filled ≤ buf.len() : la conversion ne perd rien sur les plateformes visées.
        let at = offset.saturating_add(filled as u64);
        match src.read_at(at, &mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(filled)
}

/// Fichier ouvert en lecture : identité d'après ses métadonnées (taille, date de modification),
/// lecture par positionnement puis lecture.
#[cfg(feature = "fs")]
impl Source for File {
    fn stamp(&self) -> io::Result<SourceStamp> {
        Ok(SourceStamp::of(&self.metadata()?))
    }

    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
        self.seek(SeekFrom::Start(offset))?;
        self.read(buf)
    }
}

/// Contenu en mémoire, immuable : il ne peut pas changer après la préparation. Son identité est
/// sa taille, sans date ; la revalidation de feuille à chaque relecture reste faite.
#[derive(Clone)]
pub struct MemorySource {
    data: Arc<[u8]>,
}

impl MemorySource {
    /// Source sur les octets `data` (`Vec<u8>`, `Box<[u8]>`, `Arc<[u8]>`, `&[u8]` copié).
    pub fn new(data: impl Into<Arc<[u8]>>) -> MemorySource {
        MemorySource { data: data.into() }
    }

    /// Octets de la source.
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }
}

impl std::fmt::Debug for MemorySource {
    // Le contenu peut peser des centaines de mégaoctets : on n'affiche que sa taille.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MemorySource")
            .field("size", &self.data.len())
            .finish_non_exhaustive()
    }
}

impl Source for MemorySource {
    fn stamp(&self) -> io::Result<SourceStamp> {
        // usize -> u64 ne peut pas perdre d'information sur les plateformes visées (≤ 64 bits).
        Ok(SourceStamp::new(self.data.len() as u64, None))
    }

    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
        let len = self.data.len();
        let start = usize::try_from(offset).map_or(len, |o| o.min(len));
        let n = buf.len().min(len - start);
        buf[..n].copy_from_slice(&self.data[start..start + n]);
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_source_reads_at_any_offset() {
        let mut m = MemorySource::new(vec![1u8, 2, 3, 4, 5]);
        assert_eq!(m.stamp().unwrap(), SourceStamp::new(5, None));
        let mut buf = [0u8; 3];
        assert_eq!(m.read_at(1, &mut buf).unwrap(), 3);
        assert_eq!(buf, [2, 3, 4]);
        assert_eq!(m.read_at(3, &mut buf).unwrap(), 2);
        assert_eq!(&buf[..2], &[4, 5]);
        assert_eq!(m.read_at(5, &mut buf).unwrap(), 0);
        assert_eq!(m.read_at(u64::MAX, &mut buf).unwrap(), 0);
        assert_eq!(m.read_at(0, &mut []).unwrap(), 0);
    }

    /// Source qui ne rend qu'un octet par lecture et s'interrompt une fois sur deux.
    struct Stingy {
        data: Vec<u8>,
        calls: u32,
    }

    impl Source for Stingy {
        fn stamp(&self) -> io::Result<SourceStamp> {
            Ok(SourceStamp::new(self.data.len() as u64, None))
        }
        fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
            self.calls += 1;
            if self.calls % 2 == 1 {
                return Err(io::Error::from(io::ErrorKind::Interrupted));
            }
            let o = offset as usize;
            if o >= self.data.len() || buf.is_empty() {
                return Ok(0);
            }
            buf[0] = self.data[o];
            Ok(1)
        }
    }

    #[test]
    fn read_full_at_loops_over_partial_and_interrupted_reads() {
        let mut s = Stingy {
            data: (0u8..10).collect(),
            calls: 0,
        };
        let mut buf = [0u8; 4];
        assert_eq!(read_full_at(&mut s, 3, &mut buf).unwrap(), 4);
        assert_eq!(buf, [3, 4, 5, 6]);
        let mut tail = [0u8; 8];
        assert_eq!(read_full_at(&mut s, 7, &mut tail).unwrap(), 3);
        assert_eq!(&tail[..3], &[7, 8, 9]);
    }

    #[test]
    fn stamp_comparison_reports_size_then_date() {
        let t = SystemTime::UNIX_EPOCH;
        let a = SourceStamp::new(10, Some(t));
        assert!(a.compare(&a.clone()).is_ok());
        assert!(matches!(
            a.compare(&SourceStamp::new(11, None)),
            Err(ContentError::SourceChanged(SourceChange::Size {
                expected: 10,
                actual: 11
            }))
        ));
        assert!(matches!(
            a.compare(&SourceStamp::new(10, None)),
            Err(ContentError::SourceChanged(SourceChange::ModifiedTime))
        ));
    }
}
