//! Préparation d'un contenu côté émetteur : une seule passe de lecture en flux.
//!
//! La voie générale lit une [`Source`] ([`prepare_source`], [`Prepared::read_record_from`]) ;
//! sous la feature `fs`, [`prepare`], [`Prepared::check_source`] et [`Prepared::read_record`]
//! en sont des enveloppes minces pour un chemin ou un fichier ouvert. Sous la feature
//! `threads`, le SHA-256 du contenu est calculé sur un second fil ; sans elle, sur le fil
//! appelant : les résultats sont identiques.

#[cfg(feature = "fs")]
use std::fs::File;
#[cfg(feature = "fs")]
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(feature = "threads")]
use std::sync::{mpsc, Arc};

use sha2::{Digest, Sha256};

use crate::merkle::{build_levels, depth_for_chunk_count, leaf_hash, record_len_for_depth};
use crate::source::{read_full_at, Source, SourceStamp};
use crate::{finalize, ContentError, Hash, SourceChange, CHUNK_SIZE, CHUNK_SIZE_U64};

/// Nombre maximal de chunks : l'index 0xffffffff est réservé sur le fil (DOSSIER §6).
pub const MAX_CHUNK_COUNT: u32 = 0xffff_fffe;

/// C = max(1, ceil(S / 262144)), ou `None` si la limite protocolaire est dépassée.
pub fn chunk_count_for_size(size: u64) -> Option<u32> {
    let count = size.div_ceil(CHUNK_SIZE_U64).max(1);
    u32::try_from(count).ok().filter(|&c| c <= MAX_CHUNK_COUNT)
}

/// Résultat de [`prepare_source`] (ou de [`prepare`]) : identités du contenu et arbre Merkle
/// compact.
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
    // Vide pour une source sans chemin (prepare_source).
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
/// fichier, les feuilles et l'arbre Merkle : enveloppe de [`prepare_source`] sur le fichier
/// ouvert, qui doit être un fichier régulier ([`ContentError::NotAFile`] sinon).
///
/// `progress(octets_lus, taille_totale)` est appelé après chaque chunk (et une fois pour le
/// fichier vide). `cancel` est consulté avant chaque chunk.
///
/// La taille et la date de modification sont relevées avant et après la lecture : toute
/// divergence, ou un nombre d'octets lus différent de la taille annoncée, produit
/// [`ContentError::SourceChanged`].
#[cfg(feature = "fs")]
pub fn prepare(
    path: &Path,
    progress: &mut dyn FnMut(u64, u64),
    cancel: &AtomicBool,
) -> Result<Prepared, ContentError> {
    let mut file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(ContentError::NotAFile);
    }
    let mut prepared = prepare_source(&mut file, progress, cancel)?;
    prepared.path = path.to_path_buf();
    Ok(prepared)
}

/// Lit la source `src` en une seule passe (tampon de 256 Kio réutilisé) et calcule le SHA-256
/// du contenu, les feuilles et l'arbre Merkle.
///
/// `progress(octets_lus, taille_totale)` est appelé après chaque chunk (et une fois pour le
/// contenu vide). `cancel` est consulté avant chaque chunk.
///
/// L'identité de la source ([`Source::stamp`] : taille, date de modification) est relevée avant
/// et après la lecture : toute divergence, ou un nombre d'octets lus différent de la taille
/// annoncée, produit [`ContentError::SourceChanged`].
pub fn prepare_source(
    src: &mut dyn Source,
    progress: &mut dyn FnMut(u64, u64),
    cancel: &AtomicBool,
) -> Result<Prepared, ContentError> {
    prepare_with(src, progress, cancel, SCAN)
}

/// Passe de lecture : remplit les feuilles et rend le SHA-256 du contenu.
type ScanFn = fn(
    &mut dyn Source,
    u64,
    u32,
    &mut Vec<Hash>,
    &mut dyn FnMut(u64, u64),
    &AtomicBool,
) -> Result<Hash, ContentError>;

/// Passe retenue selon la feature `threads`.
#[cfg(feature = "threads")]
const SCAN: ScanFn = scan_threaded;
#[cfg(not(feature = "threads"))]
const SCAN: ScanFn = scan_sequential;

fn prepare_with(
    src: &mut dyn Source,
    progress: &mut dyn FnMut(u64, u64),
    cancel: &AtomicBool,
    scan: ScanFn,
) -> Result<Prepared, ContentError> {
    let stamp = src.stamp()?;
    let size = stamp.size();
    let chunk_count = chunk_count_for_size(size).ok_or(ContentError::FileTooLarge { size })?;

    let mut leaves: Vec<Hash> = Vec::new();
    leaves
        .try_reserve_exact(chunk_count as usize)
        .map_err(|_| ContentError::OutOfMemory { chunk_count })?;

    let file_sha256 = scan(src, size, chunk_count, &mut leaves, progress, cancel)?;
    let mut probe = [0u8; 1];
    if read_full_at(src, size, &mut probe)? != 0 {
        return Err(ContentError::SourceChanged(SourceChange::Grown));
    }
    stamp.compare(&src.stamp()?)?;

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
        path: PathBuf::new(),
    })
}

/// Longueur du chunk lu après `done` octets : min(reste, 262144).
fn want_after(size: u64, done: u64) -> usize {
    // remaining ≤ CHUNK_SIZE dans la branche min : la conversion ne peut pas tronquer.
    let remaining = size - done;
    usize::try_from(remaining.min(CHUNK_SIZE_U64)).unwrap_or(CHUNK_SIZE)
}

/// Lit les `chunk_count` chunks sur le fil appelant, remplit `leaves` et retourne le SHA-256
/// du contenu (chaque octet haché deux fois sur un seul cœur : feuille, puis contenu entier).
#[cfg(any(test, not(feature = "threads")))]
fn scan_sequential(
    src: &mut dyn Source,
    size: u64,
    chunk_count: u32,
    leaves: &mut Vec<Hash>,
    progress: &mut dyn FnMut(u64, u64),
    cancel: &AtomicBool,
) -> Result<Hash, ContentError> {
    let mut h = Sha256::new();
    let mut buf = vec![0u8; CHUNK_SIZE];
    let mut done: u64 = 0;
    for index in 0..chunk_count {
        if cancel.load(Ordering::Relaxed) {
            return Err(ContentError::Cancelled);
        }
        let want = want_after(size, done);
        let got = read_full_at(src, done, &mut buf[..want])?;
        if got != want {
            return Err(ContentError::SourceChanged(SourceChange::Truncated {
                index,
            }));
        }
        h.update(&buf[..want]);
        let leaf =
            leaf_hash(index, &buf[..want]).ok_or(ContentError::InvalidChunkLength(want as u64))?;
        leaves.push(leaf);
        done += want as u64;
        progress(done, size);
    }
    Ok(finalize(h))
}

/// Nombre de tampons de 256 Kio en circulation entre le lecteur et le thread de hachage
/// du fichier : borne la mémoire du pipeline à 1 Mio.
#[cfg(feature = "threads")]
const PIPELINE_BUFFERS: usize = 4;

/// Lit les `chunk_count` chunks, remplit `leaves` et retourne le SHA-256 du fichier.
///
/// Le SHA-256 du fichier et les feuilles portent sur les mêmes octets : en séquentiel chaque
/// octet est haché deux fois sur un seul cœur. Le hachage du fichier part donc sur un second
/// thread, qui reçoit les tampons dans l'ordre (canal FIFO) et les rend une fois traités ; le
/// thread appelant lit et calcule les feuilles. Les tampons sont partagés en lecture seule via
/// `Arc`, sans copie.
#[cfg(feature = "threads")]
fn scan_threaded(
    src: &mut dyn Source,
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
            let want = want_after(size, done);
            let got = read_full_at(src, done, &mut buf[..want])?;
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
#[cfg(feature = "threads")]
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

    /// Chemin du fichier préparé par [`prepare`] ; vide pour une source préparée par
    /// [`prepare_source`].
    pub fn path(&self) -> &std::path::Path {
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

    /// Vérifie que la source a toujours l'identité (taille, date de modification) relevée par la
    /// préparation.
    pub fn check_source_from(&self, src: &dyn Source) -> Result<(), ContentError> {
        self.stamp.compare(&src.stamp()?)
    }

    /// Vérifie que `file` a toujours la taille et la date de modification relevées par `prepare`.
    #[cfg(feature = "fs")]
    pub fn check_source(&self, file: &File) -> Result<(), ContentError> {
        self.check_source_from(file)
    }

    /// Record = données réelles + zéros jusqu'à 262144 + preuve (32·d).
    ///
    /// Relit le chunk depuis `file` : enveloppe de [`Prepared::read_record_from`].
    #[cfg(feature = "fs")]
    pub fn read_record(&self, file: &mut File, index: u32) -> Result<Vec<u8>, ContentError> {
        self.read_record_from(file, index)
    }

    /// Record = données réelles + zéros jusqu'à 262144 + preuve (32·d).
    ///
    /// Relit le chunk depuis `src`, contrôle son identité (taille et date), puis revalide la
    /// feuille : un chunk modifié depuis la préparation produit [`ContentError::SourceChanged`]
    /// au lieu d'un record dont la preuve serait fausse chez tous les récepteurs.
    pub fn read_record_from(
        &self,
        src: &mut dyn Source,
        index: u32,
    ) -> Result<Vec<u8>, ContentError> {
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
        self.check_source_from(src)?;

        let offset =
            u64::from(index)
                .checked_mul(CHUNK_SIZE_U64)
                .ok_or(ContentError::FileTooLarge {
                    size: self.file_size,
                })?;
        let mut record = vec![0u8; self.record_len()];
        let got = read_full_at(src, offset, &mut record[..len])?;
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

    /// Contenu pseudo-aléatoire déterministe (SplitMix64).
    fn content(size: usize, seed: u64) -> Vec<u8> {
        let mut out = vec![0u8; size];
        let mut s = seed;
        for c in out.chunks_mut(8) {
            s = s.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            let v = (z ^ (z >> 31)).to_le_bytes();
            c.copy_from_slice(&v[..c.len()]);
        }
        out
    }

    /// Vide, un octet, un chunk exact, taille non multiple, plusieurs chunks (dont un exact).
    const SIZES: [usize; 6] = [
        0,
        1,
        CHUNK_SIZE,
        CHUNK_SIZE + 12_345,
        3 * CHUNK_SIZE + 7,
        4 * CHUNK_SIZE,
    ];

    /// Tous les champs observables, feuilles et preuves comprises.
    fn assert_same(a: &Prepared, b: &Prepared, what: &str) {
        assert_eq!(a.file_size, b.file_size, "{what} : taille");
        assert_eq!(a.chunk_count, b.chunk_count, "{what} : nombre de chunks");
        assert_eq!(a.file_sha256, b.file_sha256, "{what} : SHA-256");
        assert_eq!(a.merkle_root, b.merkle_root, "{what} : racine");
        assert_eq!(a.levels, b.levels, "{what} : niveaux (feuilles comprises)");
        assert_eq!(a.stamp.size(), b.stamp.size(), "{what} : identité");
        for i in 0..a.chunk_count {
            assert_eq!(a.try_proof(i), b.try_proof(i), "{what} : preuve {i}");
        }
    }

    fn run(src: &mut dyn Source, scan: ScanFn) -> (Prepared, Vec<(u64, u64)>) {
        let mut calls = Vec::new();
        let cancel = AtomicBool::new(false);
        let p = prepare_with(src, &mut |d, t| calls.push((d, t)), &cancel, scan).expect("prepare");
        (p, calls)
    }

    #[test]
    fn sequential_scan_matches_reference_and_threaded_scan() {
        for (k, &size) in SIZES.iter().enumerate() {
            let data = content(size, 0x5eed_0000 + k as u64);
            let (seq, seq_calls) =
                run(&mut crate::MemorySource::new(data.clone()), scan_sequential);
            // Référence indépendante : SHA-256 du tampon entier, feuilles chunk par chunk.
            assert_eq!(seq.file_size, size as u64);
            assert_eq!(seq.file_sha256, crate::sha256(&data));
            let expected_leaves: Vec<Hash> = if data.is_empty() {
                vec![leaf_hash(0, &[]).unwrap()]
            } else {
                data.chunks(CHUNK_SIZE)
                    .enumerate()
                    .map(|(i, c)| leaf_hash(i as u32, c).unwrap())
                    .collect()
            };
            assert_eq!(seq.levels[0], expected_leaves, "taille {size}");
            assert_eq!(seq_calls.len(), seq.chunk_count as usize);
            assert_eq!(seq_calls.last(), Some(&(size as u64, size as u64)));
            #[cfg(feature = "threads")]
            {
                let (thr, thr_calls) =
                    run(&mut crate::MemorySource::new(data.clone()), scan_threaded);
                assert_same(&seq, &thr, &format!("taille {size}, fil contre mono-fil"));
                assert_eq!(seq_calls, thr_calls, "taille {size} : progression");
            }
            // Voie publique : même résultat que la passe mono-fil.
            let public = prepare_source(
                &mut crate::MemorySource::new(data),
                &mut |_, _| {},
                &AtomicBool::new(false),
            )
            .expect("prepare_source");
            assert_same(&seq, &public, &format!("taille {size}, voie publique"));
        }
    }

    #[test]
    fn sequential_scan_refuses_like_the_threaded_scan() {
        // Annulation avant le premier chunk.
        let cancel = AtomicBool::new(true);
        let mut m = crate::MemorySource::new(content(10, 1));
        let r = prepare_with(&mut m, &mut |_, _| {}, &cancel, scan_sequential);
        assert!(matches!(r, Err(ContentError::Cancelled)));

        // Source qui annonce plus d'octets qu'elle n'en rend : chunk tronqué.
        struct Short(crate::MemorySource);
        impl Source for Short {
            fn stamp(&self) -> std::io::Result<SourceStamp> {
                Ok(SourceStamp::new(self.0.bytes().len() as u64 + 1, None))
            }
            fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
                self.0.read_at(offset, buf)
            }
        }
        let mut s = Short(crate::MemorySource::new(content(CHUNK_SIZE + 5, 2)));
        let scans: &[ScanFn] = &[
            scan_sequential,
            #[cfg(feature = "threads")]
            scan_threaded,
        ];
        for &scan in scans {
            let r = prepare_with(&mut s, &mut |_, _| {}, &AtomicBool::new(false), scan);
            assert!(
                matches!(
                    r,
                    Err(ContentError::SourceChanged(SourceChange::Truncated {
                        index: 1
                    }))
                ),
                "{r:?}"
            );
        }
    }

    #[cfg(feature = "fs")]
    #[test]
    fn file_and_memory_sources_prepare_identically() {
        // Moins de 2,5 Mio au total, supprimés à la fin.
        let dir = std::env::temp_dir().join(format!("vq-content-prepare-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (k, &size) in SIZES.iter().enumerate() {
            let data = content(size, 0xf11e_0000 + k as u64);
            let path = dir.join(format!("f{size}.bin"));
            std::fs::write(&path, &data).unwrap();
            let by_path = prepare(&path, &mut |_, _| {}, &AtomicBool::new(false)).unwrap();
            let mut mem = crate::MemorySource::new(data);
            let by_mem = prepare_source(&mut mem, &mut |_, _| {}, &AtomicBool::new(false)).unwrap();
            assert_same(
                &by_path,
                &by_mem,
                &format!("taille {size}, fichier contre mémoire"),
            );
            let (seq_file, _) = run(&mut File::open(&path).unwrap(), scan_sequential);
            assert_same(
                &by_path,
                &seq_file,
                &format!("taille {size}, fichier mono-fil"),
            );
            assert_eq!(by_path.path(), path.as_path());
            assert_eq!(by_mem.path(), Path::new(""));
            // Mêmes records, relus par l'enveloppe fichier et par la voie générale.
            let mut file = File::open(&path).unwrap();
            for i in 0..by_path.chunk_count {
                assert_eq!(
                    by_path.read_record(&mut file, i).unwrap(),
                    by_mem.read_record_from(&mut mem, i).unwrap(),
                    "taille {size}, record {i}"
                );
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
