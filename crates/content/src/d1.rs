//! Catalogue de recherche D1 (RECHERCHE_V3 §3.2) : format logique de laboratoire, pas encore
//! sur le fil.
//!
//! ```text
//! en-tête (52 octets) : "VQD1" | u64be taille totale | u64be nombre d'entrées | file_sha256
//! entrée  (48 octets) : u64be offset | u64be longueur | blob_id (32 octets)
//! catalog_id = SHA256("VQ3-CATALOG\0" || catalogue canonique)
//! ```
//!
//! Le constructeur conserve 48 octets par entrée (comme l'arbre Merkle, c'est la seule
//! structure proportionnelle au fichier) car l'en-tête, écrit en premier, dépend du SHA-256
//! final. Le lecteur, lui, est strictement en flux : il ne garde que l'en-tête et l'offset
//! courant, et calcule `catalog_id` au fil de la lecture.

use std::io::{self, Read, Write};
#[cfg(feature = "fs")]
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest, Sha256};

use crate::{blob_id, finalize, read_full, ContentError, Hash, CHUNK_SIZE};

/// Magic de l'en-tête.
pub const MAGIC: &[u8; 4] = b"VQD1";
/// Longueur de l'en-tête.
pub const HEADER_LEN: usize = 52;
/// Longueur d'une entrée.
pub const ENTRY_LEN: usize = 48;
/// Préfixe de domaine de [`catalog_id`] (un unique octet nul final).
pub const CATALOG_DOMAIN: &[u8; 12] = b"VQ3-CATALOG\0";
/// Taille de chunk de la ligne de base « chunks fixes » : celle des records V1.
pub const FIXED_CHUNK_SIZE: usize = CHUNK_SIZE;
/// Plafond de taille de chunk accepté par [`build_fixed`] : borne le tampon de lecture.
pub const MAX_FIXED_CHUNK_SIZE: usize = 16 * 1024 * 1024;
/// Plafond d'entrées par défaut du parseur : 100 Gio en chunks de 256 Kio.
pub const DEFAULT_MAX_ENTRIES: u64 = 409_600;

/// En-tête du catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// Taille totale du fichier décrit.
    pub total_size: u64,
    /// Nombre d'entrées.
    pub entry_count: u64,
    /// SHA-256 du fichier décrit (non vérifiable par le parseur seul).
    pub file_sha256: Hash,
}

impl Header {
    /// Sérialisation canonique.
    pub fn to_bytes(&self) -> [u8; HEADER_LEN] {
        let mut out = [0u8; HEADER_LEN];
        out[..4].copy_from_slice(MAGIC);
        out[4..12].copy_from_slice(&self.total_size.to_be_bytes());
        out[12..20].copy_from_slice(&self.entry_count.to_be_bytes());
        out[20..52].copy_from_slice(&self.file_sha256);
        out
    }

    /// Longueur canonique du catalogue complet, ou `None` en cas de débordement.
    pub fn catalog_len(&self) -> Option<u64> {
        self.entry_count
            .checked_mul(ENTRY_LEN as u64)?
            .checked_add(HEADER_LEN as u64)
    }
}

/// Entrée du catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// Offset du chunk dans le fichier.
    pub offset: u64,
    /// Longueur du chunk (> 0).
    pub length: u64,
    /// Identité de contenu du chunk.
    pub blob_id: Hash,
}

impl Entry {
    /// Sérialisation canonique.
    pub fn to_bytes(&self) -> [u8; ENTRY_LEN] {
        let mut out = [0u8; ENTRY_LEN];
        out[..8].copy_from_slice(&self.offset.to_be_bytes());
        out[8..16].copy_from_slice(&self.length.to_be_bytes());
        out[16..48].copy_from_slice(&self.blob_id);
        out
    }

    fn from_bytes(b: &[u8; ENTRY_LEN]) -> Entry {
        let mut offset = [0u8; 8];
        let mut length = [0u8; 8];
        let mut id = [0u8; 32];
        offset.copy_from_slice(&b[..8]);
        length.copy_from_slice(&b[8..16]);
        id.copy_from_slice(&b[16..48]);
        Entry {
            offset: u64::from_be_bytes(offset),
            length: u64::from_be_bytes(length),
            blob_id: id,
        }
    }
}

/// `catalog_id` d'un catalogue canonique en mémoire.
pub fn catalog_id(catalog: &[u8]) -> Hash {
    let mut h = CatalogIdHasher::new();
    h.update(catalog);
    h.finalize()
}

/// Calcul incrémental de `catalog_id`.
#[derive(Clone)]
pub struct CatalogIdHasher(Sha256);

impl CatalogIdHasher {
    /// Nouveau calcul, préfixe de domaine déjà absorbé.
    pub fn new() -> CatalogIdHasher {
        let mut h = Sha256::new();
        h.update(CATALOG_DOMAIN);
        CatalogIdHasher(h)
    }

    /// Absorbe des octets du catalogue.
    pub fn update(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }

    /// Termine le calcul.
    pub fn finalize(self) -> Hash {
        finalize(self.0)
    }
}

impl Default for CatalogIdHasher {
    fn default() -> Self {
        CatalogIdHasher::new()
    }
}

/// Catalogue construit, prêt à être sérialisé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    /// En-tête.
    pub header: Header,
    /// Entrées ordonnées.
    pub entries: Vec<Entry>,
}

impl Catalog {
    /// Écrit le catalogue canonique dans `w` et retourne son `catalog_id`, sans matérialiser
    /// la sérialisation complète en mémoire.
    pub fn write_to<W: Write>(&self, w: &mut W) -> io::Result<Hash> {
        let mut id = CatalogIdHasher::new();
        let header = self.header.to_bytes();
        id.update(&header);
        w.write_all(&header)?;
        for e in &self.entries {
            let b = e.to_bytes();
            id.update(&b);
            w.write_all(&b)?;
        }
        Ok(id.finalize())
    }

    /// Sérialisation canonique complète (pratique pour les petits catalogues et les tests).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER_LEN + ENTRY_LEN * self.entries.len());
        // L'écriture dans un Vec ne peut pas échouer.
        let _ = self.write_to(&mut out);
        out
    }

    /// `catalog_id` calculé en flux.
    pub fn id(&self) -> Hash {
        // `io::sink` n'échoue jamais : la valeur de repli n'est jamais produite, elle évite
        // seulement un `unwrap` dans une bibliothèque.
        self.write_to(&mut io::sink()).unwrap_or([0u8; 32])
    }
}

/// Constructeur incrémental : on lui passe les chunks dans l'ordre du fichier.
#[derive(Clone)]
pub struct CatalogBuilder {
    file_hasher: Sha256,
    total: u64,
    entries: Vec<Entry>,
}

impl CatalogBuilder {
    /// Constructeur vide (catalogue du fichier vide si aucun chunk n'est ajouté).
    pub fn new() -> CatalogBuilder {
        CatalogBuilder {
            file_hasher: Sha256::new(),
            total: 0,
            entries: Vec::new(),
        }
    }

    /// Ajoute le chunk suivant. Un chunk vide est refusé (D1 : toute entrée a une longueur > 0).
    pub fn push_chunk(&mut self, data: &[u8]) -> Result<(), ContentError> {
        if data.is_empty() {
            return Err(ContentError::EmptyChunk);
        }
        let length = data.len() as u64;
        let index = self.entries.len() as u64;
        let end = self
            .total
            .checked_add(length)
            .ok_or(ContentError::CatalogOverflow { index })?;
        self.entries.try_reserve(1).map_err(|_| {
            ContentError::Io(io::Error::new(
                io::ErrorKind::OutOfMemory,
                "catalogue D1 : mémoire insuffisante",
            ))
        })?;
        self.file_hasher.update(data);
        self.entries.push(Entry {
            offset: self.total,
            length,
            blob_id: blob_id(data),
        });
        self.total = end;
        Ok(())
    }

    /// Nombre d'entrées déjà ajoutées.
    pub fn entry_count(&self) -> u64 {
        self.entries.len() as u64
    }

    /// Octets déjà couverts.
    pub fn total_size(&self) -> u64 {
        self.total
    }

    /// Termine la construction.
    pub fn finish(self) -> Catalog {
        Catalog {
            header: Header {
                total_size: self.total,
                entry_count: self.entries.len() as u64,
                file_sha256: finalize(self.file_hasher),
            },
            entries: self.entries,
        }
    }
}

impl Default for CatalogBuilder {
    fn default() -> Self {
        CatalogBuilder::new()
    }
}

/// Catalogue D1 « chunks fixes » d'un flux, lu avec un tampon de `chunk_size` octets.
///
/// `cancel`, s'il est fourni, est consulté avant chaque chunk.
pub fn build_fixed<R: Read>(
    mut reader: R,
    chunk_size: usize,
    cancel: Option<&AtomicBool>,
) -> Result<Catalog, ContentError> {
    if chunk_size == 0 || chunk_size > MAX_FIXED_CHUNK_SIZE {
        return Err(ContentError::InvalidParameter(
            "taille de chunk D1 hors de 1..=16 Mio",
        ));
    }
    let mut builder = CatalogBuilder::new();
    let mut buf = vec![0u8; chunk_size];
    loop {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            return Err(ContentError::Cancelled);
        }
        let n = read_full(&mut reader, &mut buf)?;
        if n == 0 {
            break;
        }
        builder.push_chunk(&buf[..n])?;
        if n < chunk_size {
            break;
        }
    }
    Ok(builder.finish())
}

/// [`build_fixed`] sur un fichier, avec la taille de chunk V1 (256 Kio).
#[cfg(feature = "fs")]
pub fn build_fixed_file(path: &Path, cancel: Option<&AtomicBool>) -> Result<Catalog, ContentError> {
    let file = std::fs::File::open(path)?;
    build_fixed(file, FIXED_CHUNK_SIZE, cancel)
}

/// Résultat d'une lecture complète et validée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Verified {
    /// En-tête validé.
    pub header: Header,
    /// `catalog_id` des octets effectivement lus.
    pub catalog_id: Hash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Entries,
    Done(Hash),
    Failed,
}

/// Parseur en flux borné.
///
/// Il ne conserve que l'en-tête, l'offset attendu et l'état du hachage. Les entrées produites
/// par l'itérateur ne sont **pas** encore validées au sens du catalogue : seule la fin sans
/// erreur (itérateur épuisé, ou [`CatalogReader::finish`] réussi) garantit couverture exacte,
/// absence d'octets en trop et `catalog_id`. RECHERCHE_V3 §3.2 impose de vérifier
/// intégralement le catalogue avant de réutiliser les données qu'il désigne.
pub struct CatalogReader<R: Read> {
    reader: R,
    header: Header,
    next_index: u64,
    expected_offset: u64,
    id: CatalogIdHasher,
    state: State,
}

fn read_exact_or_truncated<R: Read>(reader: &mut R, buf: &mut [u8]) -> Result<(), ContentError> {
    let n = read_full(reader, buf)?;
    if n != buf.len() {
        return Err(ContentError::CatalogTruncated);
    }
    Ok(())
}

impl<R: Read> CatalogReader<R> {
    /// Lit et valide l'en-tête. `max_entries` plafonne le nombre d'entrées accepté.
    pub fn new(mut reader: R, max_entries: u64) -> Result<CatalogReader<R>, ContentError> {
        let mut raw = [0u8; HEADER_LEN];
        read_exact_or_truncated(&mut reader, &mut raw)?;
        if &raw[..4] != MAGIC {
            return Err(ContentError::CatalogHeader);
        }
        let mut size = [0u8; 8];
        let mut count = [0u8; 8];
        let mut sha = [0u8; 32];
        size.copy_from_slice(&raw[4..12]);
        count.copy_from_slice(&raw[12..20]);
        sha.copy_from_slice(&raw[20..52]);
        let header = Header {
            total_size: u64::from_be_bytes(size),
            entry_count: u64::from_be_bytes(count),
            file_sha256: sha,
        };
        if header.entry_count > max_entries {
            return Err(ContentError::CatalogTooManyEntries {
                count: header.entry_count,
                max: max_entries,
            });
        }
        // Chaque entrée couvre au moins un octet : rejet précoce d'un en-tête incohérent.
        if header.entry_count > header.total_size {
            return Err(ContentError::CatalogCountExceedsSize {
                count: header.entry_count,
                size: header.total_size,
            });
        }
        if header.catalog_len().is_none() {
            return Err(ContentError::CatalogOverflow {
                index: header.entry_count,
            });
        }
        let mut id = CatalogIdHasher::new();
        id.update(&raw);
        Ok(CatalogReader {
            reader,
            header,
            next_index: 0,
            expected_offset: 0,
            id,
            state: State::Entries,
        })
    }

    /// En-tête lu (valide syntaxiquement, couverture non encore vérifiée).
    pub fn header(&self) -> &Header {
        &self.header
    }

    /// Entrée suivante ; `Ok(None)` après la dernière, une fois les contrôles finaux passés.
    pub fn next_entry(&mut self) -> Result<Option<Entry>, ContentError> {
        match self.state {
            State::Done(_) => return Ok(None),
            State::Failed => return Err(ContentError::InvalidParameter("catalogue déjà rejeté")),
            State::Entries => {}
        }
        let result = self.step();
        if result.is_err() {
            self.state = State::Failed;
        }
        result
    }

    fn step(&mut self) -> Result<Option<Entry>, ContentError> {
        let size = self.header.total_size;
        if self.next_index == self.header.entry_count {
            if self.expected_offset != size {
                return Err(ContentError::CatalogCoverage {
                    covered: self.expected_offset,
                    size,
                });
            }
            let mut probe = [0u8; 1];
            if read_full(&mut self.reader, &mut probe)? != 0 {
                return Err(ContentError::CatalogTrailingData);
            }
            let id = std::mem::take(&mut self.id).finalize();
            self.state = State::Done(id);
            return Ok(None);
        }
        let index = self.next_index;
        let mut raw = [0u8; ENTRY_LEN];
        read_exact_or_truncated(&mut self.reader, &mut raw)?;
        self.id.update(&raw);
        let entry = Entry::from_bytes(&raw);
        if entry.offset != self.expected_offset {
            return Err(ContentError::CatalogOffset {
                index,
                expected: self.expected_offset,
                found: entry.offset,
            });
        }
        if entry.length == 0 {
            return Err(ContentError::CatalogZeroLength { index });
        }
        // expected_offset ≤ size est un invariant ; la soustraction vérifiée le garantit même
        // si une évolution du code le cassait.
        let room = size
            .checked_sub(self.expected_offset)
            .ok_or(ContentError::CatalogOverflow { index })?;
        if entry.length > room {
            return Err(ContentError::CatalogOverflow { index });
        }
        self.expected_offset += entry.length;
        self.next_index += 1;
        Ok(Some(entry))
    }

    /// Consomme les entrées restantes, applique les contrôles finaux et retourne le résultat.
    pub fn finish(mut self) -> Result<Verified, ContentError> {
        while self.next_entry()?.is_some() {}
        match self.state {
            State::Done(catalog_id) => Ok(Verified {
                header: self.header,
                catalog_id,
            }),
            _ => Err(ContentError::InvalidParameter("catalogue inachevé")),
        }
    }

    /// `catalog_id`, disponible seulement après validation complète.
    pub fn catalog_id(&self) -> Option<Hash> {
        match self.state {
            State::Done(id) => Some(id),
            _ => None,
        }
    }
}

impl<R: Read> Iterator for CatalogReader<R> {
    type Item = Result<Entry, ContentError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.state == State::Failed {
            return None;
        }
        self.next_entry().transpose()
    }
}

/// Analyse complète d'un catalogue en mémoire.
///
/// La longueur totale est comparée à l'en-tête avant toute allocation proportionnelle au
/// nombre d'entrées.
pub fn parse_catalog(bytes: &[u8], max_entries: u64) -> Result<(Catalog, Hash), ContentError> {
    let mut reader = CatalogReader::new(bytes, max_entries)?;
    let expected = reader
        .header()
        .catalog_len()
        .ok_or(ContentError::CatalogOverflow {
            index: reader.header().entry_count,
        })?;
    if expected != bytes.len() as u64 {
        return Err(ContentError::CatalogLength {
            expected,
            actual: bytes.len() as u64,
        });
    }
    // Borné par la longueur réelle de `bytes` grâce au contrôle ci-dessus.
    let mut entries = Vec::with_capacity(usize::try_from(reader.header().entry_count).unwrap_or(0));
    while let Some(e) = reader.next_entry()? {
        entries.push(e);
    }
    let header = *reader.header();
    let id = reader
        .catalog_id()
        .ok_or(ContentError::InvalidParameter("catalogue inachevé"))?;
    Ok((Catalog { header, entries }, id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_roundtrip_and_len() {
        let h = Header {
            total_size: 5,
            entry_count: 2,
            file_sha256: [7u8; 32],
        };
        let b = h.to_bytes();
        assert_eq!(&b[..4], b"VQD1");
        assert_eq!(h.catalog_len(), Some(52 + 96));
        let huge = Header {
            entry_count: u64::MAX,
            ..h
        };
        assert_eq!(huge.catalog_len(), None);
    }

    #[test]
    fn build_fixed_splits_exactly() {
        let data: Vec<u8> = (0..1000u32).map(|i| (i * 7) as u8).collect();
        let cat = build_fixed(&data[..], 300, None).unwrap();
        let lens: Vec<u64> = cat.entries.iter().map(|e| e.length).collect();
        assert_eq!(lens, vec![300, 300, 300, 100]);
        assert_eq!(cat.header.total_size, 1000);
        assert_eq!(cat.header.file_sha256, crate::sha256(&data));
        let bytes = cat.to_bytes();
        let (parsed, id) = parse_catalog(&bytes, 10).unwrap();
        assert_eq!(parsed, cat);
        assert_eq!(id, cat.id());
        assert_eq!(id, catalog_id(&bytes));
        // Taille multiple exacte : pas d'entrée vide finale.
        let cat2 = build_fixed(&data[..900], 300, None).unwrap();
        assert_eq!(cat2.entries.len(), 3);
        assert!(build_fixed(&data[..], 0, None).is_err());
        let cancel = AtomicBool::new(true);
        assert!(matches!(
            build_fixed(&data[..], 300, Some(&cancel)),
            Err(ContentError::Cancelled)
        ));
    }
}
