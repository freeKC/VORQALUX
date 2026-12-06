//! Préparation d'un fichier côté émetteur : une seule passe de lecture en flux.

use std::fs::{File, Metadata};
use std::io::{Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::SystemTime;

use sha2::{Digest, Sha256};

use crate::merkle::{build_levels, depth_for_chunk_count, leaf_hash, record_len_for_depth};
use crate::{finalize, read_full, ContentError, Hash, SourceChange, CHUNK_SIZE, CHUNK_SIZE_U64};

/// Nombre maximal de chunks : l'index 0xffffffff est réservé sur le fil (DOSSIER §6).
pub const MAX_CHUNK_COUNT: u32 = 0xffff_fffe;

/// C = max(1, ceil(S / 262144)), ou `None` si la limite protocolaire est dépassée.
pub fn chunk_count_for_size(size: u64) -> Option<u32> {
    let count = size.div_ceil(CHUNK_SIZE_U64).max(1);
    u32::try_from(count).ok().filter(|&c| c <= MAX_CHUNK_COUNT)
}

/// Identité observable du fichier source, comparée avant chaque relecture.
#[derive(Debug, Clone, PartialEq, Eq)]
struct SourceStamp {
    len: u64,
    // `None` si la plateforme ne fournit pas de date : on s'appuie alors sur la taille et
    // sur la revalidation de feuille, qui reste la garantie forte.
    modified: Option<SystemTime>,
}

impl SourceStamp {
    fn of(meta: &Metadata) -> SourceStamp {
        SourceStamp {
            len: meta.len(),
            modified: meta.modified().ok(),
        }
    }

    fn compare(&self, now: &SourceStamp) -> Result<(), ContentError> {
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

/// Résultat de [`prepare`] : identités du fichier et arbre Merkle compact.
#[derive(Clone)]
pub struct Prepared {
    /// Taille S du fichier en octets.
    pub file_size: u64,
    /// Nombre de chunks C (≥ 1, le fichier vide a un chunk de longueur 0).
    pub chunk_count: u32,
    /// SHA-256 du fichier entier.
    pub file_sha256: Hash,
    /// Racine Merkle VQ.
    pub merkle_root: Hash,
    /// Niveaux de l'arbre, des feuilles (indice 0) à la racine ; voir `merkle::build_levels`.
    levels: Vec<Vec<Hash>>,
    stamp: SourceStamp,
    path: PathBuf,
}

impl std::fmt::Debug for Prepared {
    // Les niveaux peuvent compter des millions d'empreintes : on ne les affiche pas.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Prepared")
            .field("path", &self.path)
            .field("file_size", &self.file_size)
            .field("chunk_count", &self.chunk_count)
            .field("depth", &self.depth())
            .field("file_sha256", &HexDisplay(&self.file_sha256))
            .field("merkle_root", &HexDisplay(&self.merkle_root))
            .finish_non_exhaustive()
    }
}

struct HexDisplay<'a>(&'a [u8]);

impl std::fmt::Debug for HexDisplay<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for b in self.0 {
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}

/// Lit `path` en une seule passe (tampon de 256 Kio réutilisé) et calcule le SHA-256 du
/// fichier, les feuilles et l'arbre Merkle.
///
/// `progress(octets_lus, taille_totale)` est appelé après chaque chunk (et une fois pour le
/// fichier vide). `cancel` est consulté avant chaque chunk.
///
/// La taille et la date de modification sont relevées avant et après la lecture : toute
/// divergence, ou un nombre d'octets lus différent de la taille annoncée, produit
/// [`ContentError::SourceChanged`].
pub fn prepare(
    path: &Path,
    progress: &mut dyn FnMut(u64, u64),
    cancel: &AtomicBool,
) -> Result<Prepared, ContentError> {
    let mut file = File::open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(ContentError::NotAFile);
    }
    let stamp = SourceStamp::of(&meta);
    let size = stamp.len;
    let chunk_count = chunk_count_for_size(size).ok_or(ContentError::FileTooLarge { size })?;

    let mut leaves: Vec<Hash> = Vec::new();
    leaves
        .try_reserve_exact(chunk_count as usize)
        .map_err(|_| ContentError::OutOfMemory { chunk_count })?;

    let file_sha256 = scan(&mut file, size, chunk_count, &mut leaves, progress, cancel)?;
    let mut probe = [0u8; 1];
    if read_full(&mut file, &mut probe)? != 0 {
        return Err(ContentError::SourceChanged(SourceChange::Grown));
    }
    stamp.compare(&SourceStamp::of(&file.metadata()?))?;

    let levels = build_levels(leaves)?;
    let merkle_root = levels
        .last()
        .and_then(|l| l.first())
        .copied()
        .ok_or(ContentError::InvalidParameter("arbre sans racine"))?;
    Ok(Prepared {
        file_size: size,
        chunk_count,
        file_sha256,
        merkle_root,
        levels,
        stamp,
        path: path.to_path_buf(),
    })
}

/// Nombre de tampons de 256 Kio en circulation entre le lecteur et le thread de hachage
/// du fichier : borne la mémoire du pipeline à 1 Mio.
const PIPELINE_BUFFERS: usize = 4;

/// Lit les `chunk_count` chunks, remplit `leaves` et retourne le SHA-256 du fichier.
///
/// Le SHA-256 du fichier et les feuilles portent sur les mêmes octets : en séquentiel chaque
/// octet est haché deux fois sur un seul cœur. Le hachage du fichier part donc sur un second
/// thread, qui reçoit les tampons dans l'ordre (canal FIFO) et les rend une fois traités ; le
/// thread appelant lit et calcule les feuilles. Les tampons sont partagés en lecture seule via
/// `Arc`, sans copie.
fn scan(
    file: &mut File,
    size: u64,
    chunk_count: u32,
    leaves: &mut Vec<Hash>,
    progress: &mut dyn FnMut(u64, u64),
    cancel: &AtomicBool,
) -> Result<Hash, ContentError> {
    std::thread::scope(|s| {
        let (to_hasher, from_reader) =
            mpsc::sync_channel::<(Arc<Vec<u8>>, usize)>(PIPELINE_BUFFERS);
        let (to_reader, returned) = mpsc::channel::<Arc<Vec<u8>>>();
        let hasher = s.spawn(move || {
            let mut h = Sha256::new();
            for (buf, len) in from_reader {
                h.update(&buf[..len]);
                // Le lecteur peut avoir abandonné : le tampon est alors simplement libéré.
                let _ = to_reader.send(buf);
            }
            finalize(h)
        });

        let mut allocated = 0usize;
        let mut done: u64 = 0;
        for index in 0..chunk_count {
            if cancel.load(Ordering::Relaxed) {
                return Err(ContentError::Cancelled);
            }
            let mut buf = match returned.try_recv() {
                Ok(arc) => reclaim(arc),
                Err(_) if allocated < PIPELINE_BUFFERS => {
                    allocated += 1;
                    vec![0u8; CHUNK_SIZE]
                }
                Err(_) => match returned.recv() {
                    Ok(arc) => reclaim(arc),
                    Err(_) => {
                        return Err(ContentError::InvalidParameter("thread de hachage arrêté"))
                    }
                },
            };
            // remaining ≤ CHUNK_SIZE dans la branche min : la conversion ne peut pas tronquer.
            let remaining = size - done;
            let want = usize::try_from(remaining.min(CHUNK_SIZE_U64)).unwrap_or(CHUNK_SIZE);
            let got = read_full(file, &mut buf[..want])?;
            if got != want {
                return Err(ContentError::SourceChanged(SourceChange::Truncated {
                    index,
                }));
            }
            let shared = Arc::new(buf);
            if to_hasher.send((Arc::clone(&shared), want)).is_err() {
                return Err(ContentError::InvalidParameter("thread de hachage arrêté"));
            }
            let leaf = leaf_hash(index, &shared[..want])
                .ok_or(ContentError::InvalidChunkLength(want as u64))?;
            drop(shared);
            leaves.push(leaf);
            done += want as u64;
            progress(done, size);
        }
        drop(to_hasher);
        hasher
            .join()
            .map_err(|_| ContentError::InvalidParameter("thread de hachage interrompu"))
    })
}

/// Récupère le tampon rendu par le thread de hachage. Le lecteur a toujours relâché sa copie
/// avant de demander un tampon, donc l'`Arc` est unique ; sinon on réalloue plutôt que de
/// paniquer.
fn reclaim(arc: Arc<Vec<u8>>) -> Vec<u8> {
    Arc::try_unwrap(arc).unwrap_or_else(|_| vec![0u8; CHUNK_SIZE])
}

impl Prepared {
    /// Profondeur d = ceil(log2(C)).
    pub fn depth(&self) -> u32 {
        depth_for_chunk_count(self.chunk_count)
    }

    /// Longueur F d'un record = 262144 + 32·d.
    pub fn record_len(&self) -> usize {
        // d ≤ 32 par construction (C ≤ 0xfffffffe) : le calcul ne peut pas échouer.
        record_len_for_depth(self.depth()).unwrap_or(usize::MAX)
    }

    /// Chemin du fichier préparé.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Longueur réelle du chunk `index`, ou `None` hors limites.
    pub fn chunk_len(&self, index: u32) -> Option<u32> {
        if index >= self.chunk_count {
            return None;
        }
        let start = u64::from(index).checked_mul(CHUNK_SIZE_U64)?;
        let len = self.file_size.checked_sub(start)?.min(CHUNK_SIZE_U64);
        u32::try_from(len).ok()
    }

    /// Feuille Merkle du chunk `index`.
    pub fn leaf(&self, index: u32) -> Option<&Hash> {
        if index >= self.chunk_count {
            return None;
        }
        self.levels.first()?.get(index as usize)
    }

    /// Preuve Merkle (d frères, du bas vers la racine) ; `None` si `index ≥ C`.
    pub fn try_proof(&self, index: u32) -> Option<Vec<Hash>> {
        if index >= self.chunk_count {
            return None;
        }
        let inner = self.levels.split_last()?.1;
        let mut pos = index as usize;
        let mut proof = Vec::with_capacity(inner.len());
        for level in inner {
            proof.push(*level.get(pos ^ 1)?);
            pos >>= 1;
        }
        Some(proof)
    }

    /// Preuve Merkle du chunk `index` (contrat §3.2).
    ///
    /// Pour `index ≥ C`, retourne un vecteur vide : un tel record ne peut de toute façon pas
    /// être vérifié. Utiliser [`Prepared::try_proof`] pour distinguer ce cas.
    pub fn proof(&self, index: u32) -> Vec<Hash> {
        self.try_proof(index).unwrap_or_default()
    }

    /// Octets occupés par l'arbre en mémoire (mesure de l'empreinte RAM).
    pub fn tree_bytes(&self) -> usize {
        self.levels
            .iter()
            .map(|l| l.len() * std::mem::size_of::<Hash>())
            .sum()
    }

    /// Vérifie que `file` a toujours la taille et la date de modification relevées par `prepare`.
    pub fn check_source(&self, file: &File) -> Result<(), ContentError> {
        self.stamp.compare(&SourceStamp::of(&file.metadata()?))
    }

    /// Record = données réelles + zéros jusqu'à 262144 + preuve (32·d).
    ///
    /// Relit le chunk depuis `file`, contrôle taille et date, puis revalide la feuille : un
    /// chunk modifié depuis `prepare` produit [`ContentError::SourceChanged`] au lieu d'un
    /// record dont la preuve serait fausse chez tous les récepteurs.
    pub fn read_record(&self, file: &mut File, index: u32) -> Result<Vec<u8>, ContentError> {
        let len = self.chunk_len(index).ok_or(ContentError::IndexOutOfRange {
            index: u64::from(index),
            bound: u64::from(self.chunk_count),
        })? as usize;
        let expected_leaf = *self.leaf(index).ok_or(ContentError::IndexOutOfRange {
            index: u64::from(index),
            bound: u64::from(self.chunk_count),
        })?;
        let proof = self.try_proof(index).ok_or(ContentError::IndexOutOfRange {
            index: u64::from(index),
            bound: u64::from(self.chunk_count),
        })?;
        self.check_source(file)?;

        let offset =
            u64::from(index)
                .checked_mul(CHUNK_SIZE_U64)
                .ok_or(ContentError::FileTooLarge {
                    size: self.file_size,
                })?;
        let mut record = vec![0u8; self.record_len()];
        file.seek(SeekFrom::Start(offset))?;
        let got = read_full(file, &mut record[..len])?;
        if got != len {
            return Err(ContentError::SourceChanged(SourceChange::Truncated {
                index,
            }));
        }
        if leaf_hash(index, &record[..len]) != Some(expected_leaf) {
            return Err(ContentError::SourceChanged(SourceChange::ChunkContent {
                index,
            }));
        }
        for (dst, sibling) in record[CHUNK_SIZE..].chunks_exact_mut(32).zip(&proof) {
            dst.copy_from_slice(sibling);
        }
        Ok(record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_count_limits() {
        assert_eq!(chunk_count_for_size(0), Some(1));
        assert_eq!(chunk_count_for_size(1), Some(1));
        assert_eq!(chunk_count_for_size(CHUNK_SIZE_U64), Some(1));
        assert_eq!(chunk_count_for_size(CHUNK_SIZE_U64 + 1), Some(2));
        let max = u64::from(MAX_CHUNK_COUNT) * CHUNK_SIZE_U64;
        assert_eq!(chunk_count_for_size(max), Some(MAX_CHUNK_COUNT));
        assert_eq!(chunk_count_for_size(max + 1), None);
        assert_eq!(chunk_count_for_size(u64::MAX), None);
    }
}
