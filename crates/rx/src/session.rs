//! Session persistante d'un manifeste : état des chunks, magasin de symboles, journal des
//! commits, `file.part` et finalisation.
//!
//! Répertoire `<root>/sessions/<manifest_id hex>/` :
//! - `manifest.bin` : les 256 octets du manifeste (le nom du répertoire est leur SHA-256) ;
//! - `file.part` : fichier à accès aléatoire de S octets (`set_len`, creux si le système de
//!   fichiers le permet ; jamais alloué en RAM) ; seuls des octets prouvés y sont écrits ;
//! - `commits.log` : journal des chunks vérifiés (voir `commits.rs`) ;
//! - `symbols/` : segments de symboles et de fragments persistés (voir `store.rs`) ;
//! - `final/<nom assaini>` : fichier publié après SHA-256 complet.
//!
//! Mémoire : par chunk, 12 octets d'état ([`Slot`]) ; pour au plus `tracked_blocks` blocs,
//! l'ensemble trié de leurs (ESI, empreinte) ; pour au plus `active_decoders` blocs, leurs
//! symboles ; pour quelques blocs, l'index (ESI → offsets) de leurs fragments persistés. Rien
//! d'autre n'est proportionnel au nombre de symboles ou de fragments reçus.
//!
//! Erreurs d'E/S : une erreur « disque plein » met la session en LOW_STORAGE (récupérable) ;
//! toute autre erreur la suspend (ERROR, cause dans `Progress::error`). Dans les deux cas, aucun
//! bloc ne reste en DECODING sans travail en vol et aucun résultat déjà obtenu n'est perdu.

use std::collections::{BTreeSet, HashMap};
use std::io::{self, Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::Path;

use sha2::{Digest, Sha256};
use vq_content::{leaf_hash, sanitize_name, verify_proof, CHUNK_SIZE_U64};
use vq_wire::ManifestV1;

use crate::assembly::{Partial, Restored, FRAGMENTS, FRAGMENT_LEN, MAX_ALT_VERSIONS};
use crate::commits::{CommitEntry, CommitLog};
use crate::decode::{proof_of, DecodeJob, DecodeResult, Verdict};
use crate::error::{IoContext, RxError};
use crate::lru::Lru;
use crate::progress::{ChunkCell, ChunkState, Counters, FinalFile, MapCounts, RxState};
use crate::short::{ShortPath, ShortPathCounters};
use crate::storage::{OpenMode, Storage, StorageFile, StorePath};
use crate::store::{
    decode_record, encode_fragments, encode_record, fingerprint, record_data, Fingerprint,
    SymbolStore, RECORD_LEN,
};
use crate::util::read_full;
use crate::{Limits, SymbolOutcome};

pub(crate) const MANIFEST_FILE: &str = "manifest.bin";
pub(crate) const PART_FILE: &str = "file.part";
pub(crate) const LOG_FILE: &str = "commits.log";
pub(crate) const SYMBOLS_DIR: &str = "symbols";
pub(crate) const FINAL_DIR: &str = "final";

/// Versions distinctes gardées pour un même (bloc, ESI).
const MAX_SYMBOL_VERSIONS: usize = 4;
/// Taille minimale d'un segment avant compaction de ses enregistrements morts. En dessous, on
/// attend la suppression du segment entier (tous ses blocs vérifiés) : une réécriture recopie
/// les symboles vivants et coûterait plus d'écritures (usure de la flash) qu'elle ne libère.
const COMPACT_MIN_BYTES: u64 = 4 << 20;
/// Tampon de hachage final.
const HASH_BUFFER: usize = 1 << 20;
/// Enregistrements de fragments au plus par bloc, en multiples de K : chaque enregistrement
/// apporte au moins un fragment nouveau d'un symbole source, donc 8·K suffisent à tout
/// représenter ; 4·K borne l'usage disque d'un bloc à ~1,1 Mio.
const FRAG_RECORDS_PER_K: u32 = 4;
/// Part du plafond des données temporaires utilisable par les fragments persistés : les
/// symboles complets restent prioritaires.
const FRAG_CAP_DIVISOR: u64 = 4;

/// État d'un chunk en RAM : 12 octets, seule structure proportionnelle à C.
#[derive(Debug, Clone, Copy, Default)]
struct Slot {
    state: ChunkState,
    q_rounds: u8,
    /// Enregistrements de fragments du bloc dans le magasin.
    frags: u16,
    /// Enregistrements de symboles complets du bloc dans le magasin (toutes versions).
    stored: u32,
    /// Nouvelle tentative de décodage seulement quand `stored >= retry_at`.
    retry_at: u32,
}

impl Slot {
    /// Enregistrements du bloc sur disque, toutes natures confondues.
    fn records(&self) -> u64 {
        u64::from(self.stored) + u64::from(self.frags)
    }
}

/// Le dernier chunk, vu par la progression seulement (ADR 0022, règle 10) : le bourrage que le
/// récepteur connaît n'est ni à réunir, ni compté comme réuni.
#[derive(Debug)]
struct LastChunk {
    block: u32,
    /// ESI du bourrage connu, vide si le chunk est plein.
    padding: Range<u32>,
    /// Symboles à réunir : K moins le bourrage connu ; au moins 1 (fichier vide), car 0 veut dire
    /// « sans session active ».
    need: u32,
    /// Symboles complets dans le magasin, hors bourrage connu (toutes versions).
    held: u32,
}

/// Ensemble des (ESI, empreinte) persistés d'un bloc, pour la déduplication exacte.
#[derive(Debug, Default)]
struct Tracker {
    /// Triés par ESI ; plusieurs entrées pour un ESI en conflit.
    entries: Vec<(u32, Fingerprint)>,
    /// Votes des versions des ESI en conflit : (ESI, empreinte, apparitions).
    votes: Vec<(u32, Fingerprint, u16)>,
    /// ESI distincts dont une version est utilisable (unique ou majoritaire).
    usable: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Classify {
    Duplicate,
    New,
    NewVersion,
    TooManyVersions,
}

impl Tracker {
    fn range(&self, esi: u32) -> (usize, usize) {
        let lo = self.entries.partition_point(|e| e.0 < esi);
        let hi = self.entries.partition_point(|e| e.0 <= esi);
        (lo, hi)
    }

    fn classify(&self, esi: u32, fp: Fingerprint) -> Classify {
        let (lo, hi) = self.range(esi);
        if lo == hi {
            Classify::New
        } else if self.entries[lo..hi].iter().any(|e| e.1 == fp) {
            Classify::Duplicate
        } else if hi - lo >= MAX_SYMBOL_VERSIONS {
            Classify::TooManyVersions
        } else {
            Classify::NewVersion
        }
    }

    /// Version retenue d'un ESI : l'unique, ou la majoritaire avec `lead` votes d'avance.
    fn usable_version(&self, esi: u32, lead: u16) -> Option<Fingerprint> {
        let (lo, hi) = self.range(esi);
        match hi - lo {
            0 => None,
            1 => Some(self.entries[lo].1),
            _ => {
                let mut best: Option<(Fingerprint, u16)> = None;
                let mut second = 0u16;
                for &(e, fp, v) in &self.votes {
                    if e != esi {
                        continue;
                    }
                    match best {
                        Some((_, bv)) if v <= bv => second = second.max(v),
                        Some((_, bv)) => {
                            second = bv;
                            best = Some((fp, v));
                        }
                        None => best = Some((fp, v)),
                    }
                }
                best.filter(|&(_, v)| v >= second.saturating_add(lead))
                    .map(|(fp, _)| fp)
            }
        }
    }

    /// Ajoute une version (déjà classée New ou NewVersion).
    fn insert(&mut self, esi: u32, fp: Fingerprint, lead: u16) {
        let (lo, hi) = self.range(esi);
        let before = self.usable_version(esi, lead).is_some();
        if hi - lo == 1 {
            // Premier conflit sur cet ESI : la version existante entre dans le vote.
            self.votes.push((esi, self.entries[lo].1, 1));
        }
        if hi > lo {
            self.votes.push((esi, fp, 1));
        }
        self.entries.insert(hi, (esi, fp));
        let after = self.usable_version(esi, lead).is_some();
        self.adjust(before, after);
    }

    /// Une copie identique d'une version en conflit a été revue. Retourne vrai si la version
    /// retenue pour cet ESI a changé (nouvelle tentative de décodage utile).
    fn vote(&mut self, esi: u32, fp: Fingerprint, lead: u16) -> bool {
        let Some(i) = self
            .votes
            .iter()
            .position(|(e, c, _)| *e == esi && *c == fp)
        else {
            return false;
        };
        let before = self.usable_version(esi, lead);
        self.votes[i].2 = self.votes[i].2.saturating_add(1);
        let after = self.usable_version(esi, lead);
        self.adjust(before.is_some(), after.is_some());
        before != after
    }

    fn adjust(&mut self, before: bool, after: bool) {
        match (before, after) {
            (false, true) => self.usable += 1,
            (true, false) => self.usable = self.usable.saturating_sub(1),
            _ => {}
        }
    }

    /// ESI hors de `zone` dont une version est utilisable : symboles utiles de la voie courte.
    fn usable_outside(&self, zone: &Range<u32>, lead: u16) -> u32 {
        let mut n = 0;
        let mut i = 0;
        while i < self.entries.len() {
            let esi = self.entries[i].0;
            let versions = self.entries[i..].iter().take_while(|e| e.0 == esi).count();
            if !zone.contains(&esi) && (versions == 1 || self.usable_version(esi, lead).is_some()) {
                n += 1;
            }
            i += versions;
        }
        n
    }

    fn bytes(&self) -> u64 {
        (self.entries.capacity() * std::mem::size_of::<(u32, Fingerprint)>()
            + self.votes.capacity() * std::mem::size_of::<(u32, Fingerprint, u16)>()) as u64
    }
}

#[derive(Debug, Clone)]
struct HotSym {
    esi: u32,
    fp: Fingerprint,
    data: [u8; 256],
}

/// Symboles d'un bloc gardés en RAM : toujours l'image complète de ce qui est sur disque.
#[derive(Debug, Default)]
struct HotBlock {
    syms: Vec<HotSym>,
}

/// Index des fragments persistés d'un bloc : ESI source → offsets de ses enregistrements de
/// fragments dans le segment. Reconstruit d'un balayage, invalidé à toute réécriture.
#[derive(Debug, Default)]
struct FragIndex {
    offsets: HashMap<u32, Vec<u64>>,
}

impl FragIndex {
    fn bytes(&self) -> u64 {
        let per_entry = std::mem::size_of::<(u32, Vec<u64>)>() as u64 + 8;
        self.offsets
            .values()
            .map(|v| per_entry + 8 * v.capacity() as u64)
            .sum()
    }
}

pub(crate) struct Session {
    pub(crate) id: [u8; 32],
    pub(crate) tag: [u8; 8],
    pub(crate) manifest: ManifestV1,
    dir: StorePath,
    k: u32,
    record_len: u64,
    depth: u32,
    slots: Vec<Slot>,
    counts: [u32; 5],
    /// Mêmes compteurs par cellule de la carte : instantané en O(cellules).
    map: MapCounts,
    verified_bytes: u64,
    /// Somme de [`Session::part_of`] sur tous les blocs, tenue à chaque transition (état ou nombre
    /// de symboles d'un bloc) : l'instantané la lit en O(1).
    useful: u64,
    last: LastChunk,
    /// Enregistrements encore sur disque de blocs déjà vérifiés (récupérables).
    dead_records: u64,
    /// Enregistrements de fragments sur disque (tous blocs).
    frag_records: u64,
    store: Option<SymbolStore>,
    log: CommitLog,
    part: Option<Box<dyn StorageFile>>,
    data_path: StorePath,
    trackers: Lru<u32, Tracker>,
    hot: Lru<u32, HotBlock>,
    frag_index: Lru<u32, FragIndex>,
    ready: BTreeSet<u32>,
    inflight: u32,
    temp_cap: u64,
    low_storage: bool,
    last_sync_ms: u64,
    error: Option<String>,
    final_file: Option<FinalFile>,
    max_stored: u32,
    max_frag_records: u32,
    persist_fragments: bool,
    lead: u16,
    max_attempts: u32,
    max_q_rounds: u8,
    fsync_interval_ms: u64,
    /// Voie courte des petits contenus : tout son état, en mémoire seulement.
    short: ShortPath,
}

fn alloc_slots(chunk_count: u32) -> Result<Vec<Slot>, RxError> {
    let mut v = Vec::new();
    let n = usize::try_from(chunk_count).map_err(|_| RxError::OutOfMemory {
        chunks: chunk_count,
    })?;
    v.try_reserve_exact(n).map_err(|_| RxError::OutOfMemory {
        chunks: chunk_count,
    })?;
    v.resize(n, Slot::default());
    Ok(v)
}

fn chunk_offset(block: u32) -> Result<u64, RxError> {
    u64::from(block)
        .checked_mul(CHUNK_SIZE_U64)
        .ok_or_else(|| RxError::Corrupt(format!("offset du chunk {block} hors limites")))
}

fn storage_full(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::StorageFull
}

/// Écrit un fichier de façon atomique : temporaire (même nom, extension `tmp`), fsync,
/// renommage.
fn write_atomic(st: &mut dyn Storage, path: &StorePath, bytes: &[u8]) -> io::Result<()> {
    let name = path.name().unwrap_or_default();
    let tmp_name = Path::new(name).with_extension("tmp");
    let tmp = path
        .parent()
        .unwrap_or_default()
        .join(&tmp_name.to_string_lossy());
    let mut f = st.open(&tmp, OpenMode::CREATE)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    st.rename(&tmp, path)
}

/// Fichier publié d'une session : emplacement dans le système de fichiers de l'hôte s'il en a
/// un, chemin logique sinon (feature `fs`).
#[cfg(feature = "fs")]
fn published(
    st: &dyn Storage,
    path: &StorePath,
    size: u64,
    sha256: [u8; 32],
    safe_name: String,
) -> FinalFile {
    FinalFile {
        path: st.locate(path).unwrap_or_else(|| path.to_path_buf()),
        size,
        sha256,
        safe_name,
    }
}

#[cfg(not(feature = "fs"))]
fn published(
    _st: &dyn Storage,
    _path: &StorePath,
    size: u64,
    sha256: [u8; 32],
    safe_name: String,
) -> FinalFile {
    FinalFile {
        size,
        sha256,
        safe_name,
    }
}

impl Session {
    #[allow(clippy::too_many_arguments)]
    fn assemble(
        dir: &StorePath,
        id: [u8; 32],
        manifest: ManifestV1,
        slots: Vec<Slot>,
        store: Option<SymbolStore>,
        log: CommitLog,
        part: Option<Box<dyn StorageFile>>,
        data_path: StorePath,
        limits: &Limits,
        now_ms: u64,
        last_held: u32,
    ) -> Session {
        let mut tag = [0u8; 8];
        tag.copy_from_slice(&id[..8]);
        let k = manifest.symbols_per_block();
        let short = ShortPath::new(&manifest);
        let mut s = Session {
            id,
            tag,
            k,
            record_len: manifest.record_len(),
            depth: manifest.merkle_depth(),
            map: MapCounts::new(manifest.chunk_count),
            temp_cap: limits.temp_cap_for(manifest.file_size),
            last: LastChunk {
                block: short.block,
                padding: short.padding().clone(),
                need: short.need().max(1),
                held: last_held,
            },
            short,
            manifest,
            dir: dir.clone(),
            slots,
            counts: [0; 5],
            verified_bytes: 0,
            useful: 0,
            dead_records: 0,
            frag_records: 0,
            store,
            log,
            part,
            data_path,
            trackers: Lru::new(limits.tracked_blocks),
            hot: Lru::new(limits.active_decoders),
            frag_index: Lru::new((limits.tracked_blocks / 4).max(16)),
            ready: BTreeSet::new(),
            inflight: 0,
            low_storage: false,
            last_sync_ms: now_ms,
            error: None,
            final_file: None,
            max_stored: k.saturating_add(limits.extra_symbols_per_block),
            max_frag_records: k
                .saturating_mul(FRAG_RECORDS_PER_K)
                .min(u32::from(u16::MAX)),
            persist_fragments: limits.persist_fragments,
            lead: limits.conflict_lead,
            max_attempts: limits.max_decode_attempts,
            max_q_rounds: limits.max_quarantine_rounds.max(1),
            fsync_interval_ms: limits.fsync_interval_ms,
        };
        s.recount();
        s
    }

    /// Crée une session neuve (après confirmation de l'utilisateur).
    pub(crate) fn create(
        st: &mut dyn Storage,
        dir: &StorePath,
        manifest: ManifestV1,
        bytes: &[u8; 256],
        limits: &Limits,
        now_ms: u64,
    ) -> Result<Session, RxError> {
        let id: [u8; 32] = Sha256::digest(bytes).into();
        let slots = alloc_slots(manifest.chunk_count)?;
        st.create_dir_all(dir)
            .ctx("création du répertoire de session")?;
        write_atomic(st, &dir.join(MANIFEST_FILE), bytes).ctx("écriture de manifest.bin")?;
        let symbols = dir.join(SYMBOLS_DIR);
        if st.exists(&symbols) {
            st.remove_dir_all(&symbols).ctx("nettoyage de symbols/")?;
        }
        let part_path = dir.join(PART_FILE);
        let part = st
            .open(&part_path, OpenMode::READ_WRITE_TRUNCATE)
            .ctx("création de file.part")?;
        // Longueur logique S sans écrire d'octets : fichier creux sur ext4/f2fs/APFS ; sous
        // NTFS, l'espace est réservé mais les zéros ne sont matérialisés qu'à l'écriture.
        part.set_len(manifest.file_size)
            .ctx("dimensionnement de file.part")?;
        part.sync_all().ctx("fsync de file.part")?;
        let log = CommitLog::create(st, &dir.join(LOG_FILE), &id, limits.group_blocks)
            .ctx("création de commits.log")?;
        let store = SymbolStore::open(
            st,
            &symbols,
            tag_of(&id),
            limits.group_blocks,
            limits.open_segments,
        )
        .ctx("création du magasin de symboles")?;
        st.sync_dir(dir).ctx("fsync du répertoire de session")?;
        let mut s = Session::assemble(
            dir,
            id,
            manifest,
            slots,
            Some(store),
            log,
            Some(part),
            part_path,
            limits,
            now_ms,
            0,
        );
        // Fichier vide : tout est connu, aucun symbole n'est nécessaire.
        s.check_short();
        Ok(s)
    }

    /// Rouvre une session persistée : relecture du journal, balayage des segments.
    ///
    /// Si ni `file.part` ni le fichier publié n'existent : une session finalisée (entrée
    /// Finalized valide, tous les chunks commités) reste COMPLETE sans rien recréer : le
    /// fichier publié a été exporté ou supprimé, ce que `finalize` signale ; une session non
    /// finalisée a perdu ses octets : ses commits sont révoqués et `file.part` est recréé, dans
    /// la limite de `Limits::disk_budget`.
    pub(crate) fn open(
        st: &mut dyn Storage,
        dir: &StorePath,
        manifest: ManifestV1,
        bytes: &[u8; 256],
        limits: &Limits,
        counters: &mut Counters,
        now_ms: u64,
    ) -> Result<Session, RxError> {
        let id: [u8; 32] = Sha256::digest(bytes).into();
        let c = manifest.chunk_count;
        let mut slots = alloc_slots(c)?;
        let safe = sanitize_name(&manifest.name);
        let part_path = dir.join(PART_FILE);
        let final_path = dir.join(FINAL_DIR).join(&safe);
        let mut data: Option<(Box<dyn StorageFile>, StorePath)> = if st.exists(&part_path) {
            let f = st
                .open(&part_path, OpenMode::READ_WRITE)
                .ctx("ouverture de file.part")?;
            Some((f, part_path.clone()))
        } else if st.exists(&final_path) {
            let f = st
                .open(&final_path, OpenMode::READ_WRITE)
                .ctx("ouverture du fichier final")?;
            Some((f, final_path.clone()))
        } else {
            None
        };
        let part_len = match &data {
            Some((f, _)) => Some(f.size().ctx("taille de file.part")?),
            None => None,
        };

        let depth = manifest.merkle_depth() as usize;
        let root = manifest.merkle_root;
        let reverify = limits.reverify_on_open;
        let mut revoke = BTreeSet::new();
        let mut finalized = false;
        let log_path = dir.join(LOG_FILE);
        let mut chunk_buf = Vec::new();
        let opened = {
            let mut visit = |entry: CommitEntry| -> bool {
                match entry {
                    CommitEntry::Verified {
                        block,
                        chunk_len,
                        proof,
                    } => {
                        if block >= c
                            || manifest.chunk_len(block) != Some(chunk_len)
                            || proof.len() != depth
                        {
                            return false;
                        }
                        counters.commit_entries_replayed += 1;
                        let Some(slot) = slots.get_mut(block as usize) else {
                            return false;
                        };
                        let end = u64::from(block)
                            .checked_mul(CHUNK_SIZE_U64)
                            .and_then(|o| o.checked_add(u64::from(chunk_len)));
                        // Sans fichier de données, la décision est prise après la relecture.
                        if let Some(part_len) = part_len {
                            if end.is_none_or(|e| e > part_len) {
                                // Octets perdus (file.part raccourci) : le commit ne vaut plus.
                                slot.state = ChunkState::Missing;
                                revoke.insert(block);
                                return true;
                            }
                        }
                        if let (true, Some((part, _))) = (reverify, data.as_mut()) {
                            counters.reverify_checked += 1;
                            let ok = reread_leaf(&mut **part, block, chunk_len, &mut chunk_buf)
                                .is_some_and(|leaf| verify_proof(&leaf, block, &proof, &root));
                            if !ok {
                                counters.reverify_failures += 1;
                                slot.state = ChunkState::Missing;
                                revoke.insert(block);
                                return true;
                            }
                        }
                        slot.state = ChunkState::Verified;
                        revoke.remove(&block);
                        true
                    }
                    CommitEntry::Revoked { block } => match slots.get_mut(block as usize) {
                        Some(slot) => {
                            slot.state = ChunkState::Missing;
                            revoke.remove(&block);
                            true
                        }
                        None => false,
                    },
                    CommitEntry::Finalized { sha256 } => {
                        if sha256 != manifest.file_sha256 {
                            return false;
                        }
                        finalized = true;
                        counters.commit_entries_replayed += 1;
                        true
                    }
                }
            };
            CommitLog::open(st, &log_path, &id, &mut visit)
        };
        let mut log = match opened {
            Ok((log, replay)) => {
                counters.commit_tail_truncated_bytes += replay.truncated_bytes;
                log
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                CommitLog::create(st, &log_path, &id, limits.group_blocks)
                    .ctx("création de commits.log")?
            }
            Err(e) if e.kind() == io::ErrorKind::InvalidData => {
                // En-tête illisible : on ne peut plus rien prouver ; on garde l'ancien journal
                // pour diagnostic et on repart d'un journal vide (les chunks seront redécodés).
                counters.commit_logs_reset += 1;
                slots.iter_mut().for_each(|s| s.state = ChunkState::Missing);
                revoke.clear();
                finalized = false;
                st.rename(&log_path, &dir.join("commits.log.bad"))
                    .ctx("mise à l'écart de commits.log")?;
                CommitLog::create(st, &log_path, &id, limits.group_blocks)
                    .ctx("création de commits.log")?
            }
            Err(e) => {
                return Err(RxError::Io {
                    context: "relecture de commits.log",
                    source: e,
                })
            }
        };
        // Un Finalized sans tous les chunks vérifiés est incohérent : ignoré.
        if finalized && slots.iter().any(|s| s.state != ChunkState::Verified) {
            finalized = false;
        }
        if data.is_none() && !finalized {
            // Session non finalisée dont les octets ont disparu : ses commits ne valent plus
            // rien. file.part n'est recréé que si le budget disque connu le permet.
            for (b, s) in slots.iter_mut().enumerate() {
                if s.state == ChunkState::Verified {
                    s.state = ChunkState::Missing;
                    revoke.insert(b as u32);
                }
            }
            if let Some(budget) = limits.disk_budget {
                let needed = manifest
                    .file_size
                    .saturating_add(limits.temp_cap_for(manifest.file_size));
                if needed > budget {
                    return Err(RxError::InsufficientStorage { needed, budget });
                }
            }
            let f = st
                .open(&part_path, OpenMode::READ_WRITE_CREATE)
                .ctx("création de file.part")?;
            data = Some((f, part_path.clone()));
        }
        if !revoke.is_empty() {
            let entries: Vec<CommitEntry> = revoke
                .iter()
                .map(|&block| CommitEntry::Revoked { block })
                .collect();
            log.append(&entries).ctx("révocation de chunks")?;
            log.sync().ctx("fsync de commits.log")?;
            counters.chunks_revoked += entries.len() as u64;
            counters.commit_fsyncs += 1;
        }

        let symbols = dir.join(SYMBOLS_DIR);
        let group_blocks = log.group_blocks();
        // Symboles du dernier chunk hors bourrage connu, comptés au balayage (progression).
        let known = ShortPath::new(&manifest);
        let mut last_held = 0u32;
        let (store, part, data_path) = match data {
            Some((part, path)) if !finalized => {
                let len = part.size().ctx("taille de file.part")?;
                if len != manifest.file_size {
                    part.set_len(manifest.file_size)
                        .ctx("dimensionnement de file.part")?;
                    part.sync_all().ctx("fsync de file.part")?;
                }
                let mut store = SymbolStore::open(
                    st,
                    &symbols,
                    tag_of(&id),
                    group_blocks,
                    limits.open_segments,
                )
                .ctx("ouverture du magasin de symboles")?;
                for g in store.groups() {
                    let scanned = store
                        .scan(st, g, c, &mut |block, esi, mask| {
                            if let Some(s) = slots.get_mut(block as usize) {
                                if mask == 0 {
                                    s.stored = s.stored.saturating_add(1);
                                    if block == known.block && !known.padding().contains(&esi) {
                                        last_held = last_held.saturating_add(1);
                                    }
                                } else {
                                    s.frags = s.frags.saturating_add(1);
                                }
                            }
                        })
                        .ctx("balayage d'un segment")?;
                    counters.segment_records_recovered += scanned.records;
                    counters.segment_corrupt_records += scanned.corrupt;
                    counters.segment_tail_truncated_bytes += scanned.truncated_bytes;
                    if scanned.discarded {
                        counters.segments_discarded += 1;
                    }
                }
                (Some(store), Some(part), path)
            }
            other => {
                // Session finalisée : plus de magasin ni de fichier de travail.
                drop(other);
                if st.exists(&symbols) {
                    st.remove_dir_all(&symbols).ctx("suppression de symbols/")?;
                }
                (None, None, final_path.clone())
            }
        };

        let mut s = Session::assemble(
            dir, id, manifest, slots, store, log, part, data_path, limits, now_ms, last_held,
        );
        if finalized {
            let size = s.manifest.file_size;
            s.final_file = Some(published(
                st,
                &final_path,
                size,
                s.manifest.file_sha256,
                safe,
            ));
        } else {
            for b in 0..c {
                let slot = s.slots[b as usize];
                s.frag_records += u64::from(slot.frags);
                if slot.state == ChunkState::Verified {
                    s.dead_records += slot.records();
                } else if slot.stored >= s.k {
                    s.ready.insert(b);
                }
            }
            if s.dead_records > 0 {
                let groups = s.store.as_ref().map(|st| st.groups()).unwrap_or_default();
                for g in groups {
                    s.reclaim_group(st, g, false, None, counters)
                        .ctx("récupération des enregistrements morts")?;
                }
            }
            // Réception interrompue, ou magasin écrit par une version sans voie courte : ce qui
            // est déjà là suffit peut-être (les symboles sont relus au lancement).
            s.check_short();
        }
        Ok(s)
    }

    /// Recalcule les compteurs par état et les octets vérifiés depuis les slots.
    fn recount(&mut self) {
        self.counts = [0; 5];
        self.map.clear();
        self.verified_bytes = 0;
        self.useful = 0;
        for i in 0..self.slots.len() {
            let mut st = self.slots[i].state;
            if st != ChunkState::Verified {
                st = if self.slots[i].records() > 0 {
                    ChunkState::Partial
                } else {
                    ChunkState::Missing
                };
                self.slots[i].state = st;
            }
            self.counts[st.index()] += 1;
            self.map.add(i as u32, st);
            self.useful += self.part_of(i as u32);
            if st == ChunkState::Verified {
                self.verified_bytes += u64::from(self.manifest.chunk_len(i as u32).unwrap_or(0));
            }
        }
    }

    /// Part d'un bloc dans `symbols_useful` : ce qu'il lui faut s'il est vérifié (K symboles, moins
    /// le bourrage connu pour le dernier), sinon ses symboles complets, bornés à ce besoin.
    fn part_of(&self, block: u32) -> u64 {
        let Some(slot) = self.slots.get(block as usize) else {
            return 0;
        };
        let (need, held) = if block == self.last.block {
            (self.last.need, self.last.held)
        } else {
            (self.k, slot.stored)
        };
        u64::from(if slot.state == ChunkState::Verified {
            need
        } else {
            held.min(need)
        })
    }

    /// Remplace la part `before` d'un bloc dans `useful` par sa part actuelle.
    fn retally(&mut self, block: u32, before: u64) {
        self.useful = self.useful.saturating_sub(before) + self.part_of(block);
    }

    /// Le magasin n'a plus aucun enregistrement de ce bloc.
    fn forget_records(&mut self, block: u32) {
        let before = self.part_of(block);
        if let Some(slot) = self.slots.get_mut(block as usize) {
            slot.stored = 0;
            slot.frags = 0;
        }
        if block == self.last.block {
            self.last.held = 0;
        }
        self.retally(block, before);
    }

    fn chunk_len(&self, block: u32) -> u32 {
        self.manifest.chunk_len(block).unwrap_or(0)
    }

    fn set_state(&mut self, block: u32, new: ChunkState) {
        let len = u64::from(self.chunk_len(block));
        let before = self.part_of(block);
        let Some(slot) = self.slots.get_mut(block as usize) else {
            return;
        };
        let old = slot.state;
        if old == new {
            return;
        }
        slot.state = new;
        self.retally(block, before);
        self.counts[old.index()] = self.counts[old.index()].saturating_sub(1);
        self.counts[new.index()] += 1;
        self.map.transition(block, old, new);
        if old == ChunkState::Verified {
            self.verified_bytes = self.verified_bytes.saturating_sub(len);
        }
        if new == ChunkState::Verified {
            self.verified_bytes += len;
        }
    }

    /// PARTIAL reflète les symboles et fragments persistés (DOSSIER §8).
    fn idle_state(&self, block: u32) -> ChunkState {
        if self.slots[block as usize].records() > 0 {
            ChunkState::Partial
        } else {
            ChunkState::Missing
        }
    }

    // ------------------------------------------------------------------ accès en lecture

    pub(crate) fn chunk_state(&self, block: u32) -> ChunkState {
        self.slots
            .get(block as usize)
            .map(|s| s.state)
            .unwrap_or(ChunkState::Missing)
    }

    pub(crate) fn counts(&self) -> [u32; 5] {
        self.counts
    }

    /// Carte agrégée des chunks, tenue à jour à chaque transition : O(cellules).
    pub(crate) fn chunk_map(&self) -> Vec<ChunkCell> {
        self.map.map()
    }

    pub(crate) fn verified_bytes(&self) -> u64 {
        self.verified_bytes
    }

    /// Symboles à réunir pour tout le fichier : K par chunk, et K moins le bourrage connu pour le
    /// dernier. Fixé par le manifeste : ne change jamais pendant une session.
    pub(crate) fn symbols_needed(&self) -> u64 {
        u64::from(self.last.block) * u64::from(self.k) + u64::from(self.last.need)
    }

    /// Σ sur les chunks de min(symboles complets détenus, besoin), le besoin entier pour un chunk
    /// vérifié, en O(1).
    pub(crate) fn symbols_useful(&self) -> u64 {
        self.useful
    }

    /// Même somme par un parcours complet, O(chunks) : référence des assertions de débogage
    /// et des tests, pas le chemin de l'instantané.
    pub(crate) fn symbols_useful_rescan(&self) -> u64 {
        (0..self.manifest.chunk_count)
            .map(|b| self.part_of(b))
            .sum()
    }

    /// Mêmes champs selon les règles d'avant le lot 2 de l'ADR 0022, (C·K, Σ min(stockés, K)) :
    /// traces de référence des essais internes.
    #[cfg(test)]
    pub(crate) fn old_symbol_counts(&self) -> (u64, u64) {
        let useful = |s: &Slot| match s.state {
            ChunkState::Verified => self.k,
            _ => s.stored.min(self.k),
        };
        (
            u64::from(self.manifest.chunk_count) * u64::from(self.k),
            self.slots.iter().map(|s| u64::from(useful(s))).sum(),
        )
    }

    pub(crate) fn temp_bytes(&self) -> u64 {
        self.store.as_ref().map(|s| s.total_bytes()).unwrap_or(0) + self.log.len()
    }

    pub(crate) fn temp_cap(&self) -> u64 {
        self.temp_cap
    }

    pub(crate) fn final_file(&self) -> Option<&FinalFile> {
        self.final_file.as_ref()
    }

    pub(crate) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub(crate) fn suspend(&mut self, reason: &str) {
        if self.error.is_none() {
            self.error = Some(reason.to_owned());
        }
    }

    pub(crate) fn is_suspended(&self) -> bool {
        self.error.is_some()
    }

    pub(crate) fn is_complete(&self) -> bool {
        self.final_file.is_some()
    }

    pub(crate) fn all_verified(&self) -> bool {
        self.counts[ChunkState::Verified.index()] == self.manifest.chunk_count
    }

    pub(crate) fn has_ready(&self) -> bool {
        !self.ready.is_empty() || self.short.ready
    }

    pub(crate) fn state(&self) -> RxState {
        if self.error.is_some() {
            RxState::Error
        } else if self.final_file.is_some() {
            RxState::Complete
        } else if self.all_verified() {
            RxState::FinalVerify
        } else if self.low_storage {
            RxState::LowStorage
        } else {
            RxState::Receiving
        }
    }

    pub(crate) fn dir(&self) -> &StorePath {
        &self.dir
    }

    /// Ajoute l'empreinte RAM des structures de la session au rapport.
    pub(crate) fn memory(&self, r: &mut crate::MemoryReport) {
        r.chunk_slots = self.slots.len() as u64;
        r.tracked_blocks = self.trackers.len() as u64;
        r.tracked_entries = self.trackers.values().map(|t| t.entries.len() as u64).sum();
        r.hot_blocks = self.hot.len() as u64;
        r.hot_symbols = self.hot.values().map(|h| h.syms.len() as u64).sum();
        r.ready_blocks = self.ready.len() as u64;
        r.fragment_index_blocks = self.frag_index.len() as u64;
        r.fragment_index_entries = self
            .frag_index
            .values()
            .map(|f| f.offsets.len() as u64)
            .sum();
        let lru_entry = 2 * std::mem::size_of::<(u64, u32)>() as u64;
        let slots = (self.slots.capacity() * std::mem::size_of::<Slot>()) as u64;
        let trackers: u64 = self
            .trackers
            .values()
            .map(|t| t.bytes() + std::mem::size_of::<Tracker>() as u64 + lru_entry)
            .sum();
        let hot: u64 = self
            .hot
            .values()
            .map(|h| {
                (h.syms.capacity() * std::mem::size_of::<HotSym>()) as u64
                    + std::mem::size_of::<HotBlock>() as u64
                    + lru_entry
            })
            .sum();
        let frag_index: u64 = self
            .frag_index
            .values()
            .map(|f| f.bytes() + std::mem::size_of::<FragIndex>() as u64 + lru_entry)
            .sum();
        let ready = self.ready.len() as u64 * 2 * std::mem::size_of::<u32>() as u64;
        r.estimated_bytes += slots + trackers + hot + frag_index + ready;
    }

    // ------------------------------------------------------------------ erreurs d'E/S

    /// Compte une erreur d'E/S : « disque plein » passe en LOW_STORAGE (récupérable), toute
    /// autre erreur suspend la session. Retourne l'erreur à propager si la session est
    /// suspendue.
    fn io_failure(
        &mut self,
        e: io::Error,
        context: &'static str,
        counters: &mut Counters,
    ) -> Option<RxError> {
        counters.io_errors += 1;
        if storage_full(&e) {
            if !self.low_storage {
                self.low_storage = true;
                counters.low_storage_events += 1;
            }
            None
        } else {
            self.suspend(&format!("erreur d'entrée/sortie ({context}) : {e}"));
            Some(RxError::Io { context, source: e })
        }
    }

    /// Échec du fsync par lots des segments (les groupes restent à synchroniser).
    pub(crate) fn sync_failure(
        &mut self,
        e: io::Error,
        counters: &mut Counters,
    ) -> Option<RxError> {
        self.io_failure(e, "fsync des segments", counters)
    }

    fn note_io_error(&mut self, e: io::Error, counters: &mut Counters) -> SymbolOutcome {
        match self.io_failure(e, "ingestion d'un symbole", counters) {
            None => {
                counters.symbols_refused_low_storage += 1;
                SymbolOutcome::RefusedLowStorage
            }
            Some(_) => SymbolOutcome::Failed,
        }
    }

    // ------------------------------------------------------------------ ingestion

    /// Range un symbole complet (déjà associé à ce manifeste par son tag validé).
    pub(crate) fn ingest(
        &mut self,
        st: &mut dyn Storage,
        block: u32,
        esi: u32,
        data: &[u8; 256],
        now_ms: u64,
        counters: &mut Counters,
    ) -> SymbolOutcome {
        if self.error.is_some() {
            return SymbolOutcome::Suspended;
        }
        if self.final_file.is_some() {
            counters.symbols_after_complete += 1;
            return SymbolOutcome::SessionComplete;
        }
        if block >= self.manifest.chunk_count {
            counters.symbols_invalid_block += 1;
            return SymbolOutcome::InvalidBlock;
        }
        if self.slots[block as usize].state == ChunkState::Verified {
            counters.symbols_for_verified_chunks += 1;
            return SymbolOutcome::ForVerifiedChunk;
        }
        // Symbole complet reçu : ses fragments persistés n'ont plus à amorcer d'assemblage.
        if let Some(ix) = self.frag_index.peek_mut(&block) {
            ix.offsets.remove(&esi);
        }
        let record = encode_record(block, esi, data);
        let fp = fingerprint(data);
        if let Err(e) = self.ensure_tracker(st, block, counters) {
            return self.note_io_error(e, counters);
        }
        let lead = self.lead;
        let Some(tracker) = self.trackers.get_mut(&block) else {
            return SymbolOutcome::Failed;
        };
        let class = tracker.classify(esi, fp);
        match class {
            Classify::Duplicate => {
                counters.symbols_duplicate += 1;
                if tracker.vote(esi, fp, lead) {
                    counters.symbol_conflicts_resolved += 1;
                    self.slots[block as usize].retry_at = 0;
                    self.check_ready(block);
                    if block == self.short.block {
                        self.short.lift_wait();
                        self.check_short();
                    }
                }
                return SymbolOutcome::Duplicate;
            }
            Classify::TooManyVersions => {
                counters.symbol_conflicts += 1;
                counters.symbols_refused_versions += 1;
                return SymbolOutcome::RefusedVersions;
            }
            Classify::New | Classify::NewVersion => {}
        }
        if self.slots[block as usize].stored >= self.max_stored {
            counters.symbols_refused_block_full += 1;
            return SymbolOutcome::RefusedBlockFull;
        }
        match self.ensure_space(st, RECORD_LEN as u64, counters) {
            Ok(true) => {}
            Ok(false) => {
                counters.symbols_refused_low_storage += 1;
                return SymbolOutcome::RefusedLowStorage;
            }
            Err(e) => return self.note_io_error(e, counters),
        }
        let Some(store) = self.store.as_mut() else {
            return SymbolOutcome::SessionComplete;
        };
        if let Err(e) = store.append(st, block, &record) {
            return self.note_io_error(e, counters);
        }
        if let Some(t) = self.trackers.get_mut(&block) {
            t.insert(esi, fp, lead);
        }
        let before = self.part_of(block);
        self.slots[block as usize].stored += 1;
        if block == self.last.block && !self.last.padding.contains(&esi) {
            self.last.held += 1;
        }
        self.retally(block, before);
        let slot = self.slots[block as usize];
        let first_record = slot.stored == 1;
        if slot.state == ChunkState::Missing {
            self.set_state(block, ChunkState::Partial);
        }
        let sym = HotSym {
            esi,
            fp,
            data: *data,
        };
        if let Some(h) = self.hot.get_mut(&block) {
            h.syms.push(sym);
        } else if first_record {
            // Rien d'autre sur disque pour ce bloc : l'image RAM est complète d'emblée.
            if self
                .hot
                .insert(block, HotBlock { syms: vec![sym] })
                .is_some()
            {
                counters.hot_evictions += 1;
            }
        }
        let outcome = if class == Classify::New {
            counters.symbols_unique += 1;
            SymbolOutcome::Stored
        } else {
            counters.symbol_conflicts += 1;
            SymbolOutcome::Conflict
        };
        self.check_ready(block);
        if block == self.short.block && !self.short.contradicted_by(esi, data) {
            self.check_short();
        }
        // Le symbole est écrit et compté : un échec du fsync par lots qui suit ne change pas
        // son issue (il est compté à part, et la session passe en LOW_STORAGE ou ERROR).
        if let Err(e) = self.maybe_sync(st, now_ms, counters) {
            let _ = self.sync_failure(e, counters);
        }
        outcome
    }

    fn ensure_tracker(
        &mut self,
        st: &mut dyn Storage,
        block: u32,
        counters: &mut Counters,
    ) -> io::Result<()> {
        if self.trackers.get_mut(&block).is_some() {
            return Ok(());
        }
        if self.slots[block as usize].stored == 0 {
            if self.trackers.insert(block, Tracker::default()).is_some() {
                counters.tracker_evictions += 1;
            }
            return Ok(());
        }
        self.load_trackers(st, block, counters)
    }

    /// Reconstruit d'un seul balayage du segment l'ensemble des versions de `block` et, si le
    /// LRU est assez grand, celles des autres blocs partiels du groupe qui n'en ont plus : un
    /// ordre d'émission entrelacé sur plus de `tracked_blocks` blocs coûte alors un balayage
    /// par groupe de blocs et non un par symbole. Les ensembles encore en RAM (votes compris)
    /// sont conservés tels quels.
    fn load_trackers(
        &mut self,
        st: &mut dyn Storage,
        block: u32,
        counters: &mut Counters,
    ) -> io::Result<()> {
        let Some(store) = self.store.as_ref() else {
            return Ok(());
        };
        let gb = store.group_blocks();
        let group = store.group_of(block);
        let first = group * gb;
        let last = first.saturating_add(gb).min(self.manifest.chunk_count);
        let whole_group = self.trackers.capacity() >= 2 * gb as usize;
        let mut fresh: Vec<Option<Tracker>> = (first..last)
            .map(|b| {
                let s = self.slots[b as usize];
                let wanted = b == block
                    || (whole_group
                        && s.stored > 0
                        && s.state != ChunkState::Verified
                        && !self.trackers.contains(&b));
                wanted.then(Tracker::default)
            })
            .collect();
        let lead = self.lead;
        let Some(store) = self.store.as_mut() else {
            return Ok(());
        };
        store.read_group(st, group, &mut |h, data, _| {
            if h.mask != 0 || h.block < first {
                return;
            }
            let Some(Some(t)) = fresh.get_mut((h.block - first) as usize) else {
                return;
            };
            let fp = fingerprint(data);
            match t.classify(h.esi, fp) {
                Classify::New | Classify::NewVersion => t.insert(h.esi, fp, lead),
                // Copie identique (réécriture interrompue) ou excès de versions : ignorée.
                Classify::Duplicate | Classify::TooManyVersions => {}
            }
        })?;
        counters.block_loads += 1;
        // Le bloc demandé est inséré en dernier : il est le plus récent du LRU.
        let mut requested = None;
        for (i, t) in fresh.into_iter().enumerate() {
            let b = first + i as u32;
            match t {
                Some(t) if b == block => requested = Some(t),
                Some(t) => {
                    if self.trackers.insert(b, t).is_some() {
                        counters.tracker_evictions += 1;
                    }
                }
                None => {}
            }
        }
        if let Some(t) = requested {
            if self.trackers.insert(block, t).is_some() {
                counters.tracker_evictions += 1;
            }
        }
        Ok(())
    }

    /// Reconstruit depuis le segment l'image RAM des symboles d'un bloc (et l'ensemble de ses
    /// versions s'il a été évincé ; un ensemble encore en RAM garde ses votes).
    fn load_block(
        &mut self,
        st: &mut dyn Storage,
        block: u32,
        counters: &mut Counters,
    ) -> io::Result<()> {
        let keep_tracker = self.trackers.contains(&block);
        let Some(store) = self.store.as_mut() else {
            return Ok(());
        };
        let lead = self.lead;
        let mut tracker = Tracker::default();
        let mut hot = HotBlock::default();
        store.read_block(st, block, &mut |esi, data| {
            let fp = fingerprint(data);
            match tracker.classify(esi, fp) {
                Classify::New | Classify::NewVersion => tracker.insert(esi, fp, lead),
                // Copie identique (réécriture interrompue) ou excès de versions : ignorée.
                Classify::Duplicate | Classify::TooManyVersions => return,
            }
            hot.syms.push(HotSym {
                esi,
                fp,
                data: *data,
            });
        })?;
        counters.block_loads += 1;
        if keep_tracker {
            let _ = self.trackers.get_mut(&block);
        } else if self.trackers.insert(block, tracker).is_some() {
            counters.tracker_evictions += 1;
        }
        if self.hot.insert(block, hot).is_some() {
            counters.hot_evictions += 1;
        }
        Ok(())
    }

    fn check_ready(&mut self, block: u32) {
        let slot = self.slots[block as usize];
        if matches!(slot.state, ChunkState::Verified | ChunkState::Decoding) {
            return;
        }
        if slot.stored < slot.retry_at {
            return;
        }
        let usable = self
            .trackers
            .peek(&block)
            .map(|t| t.usable)
            .unwrap_or(slot.stored);
        if usable >= self.k {
            self.ready.insert(block);
        }
    }

    fn ensure_space(
        &mut self,
        st: &mut dyn Storage,
        extra: u64,
        counters: &mut Counters,
    ) -> io::Result<bool> {
        if self.temp_bytes().saturating_add(extra) <= self.temp_cap {
            return Ok(true);
        }
        if self.dead_records > 0 {
            // Seuls les enregistrements de blocs déjà vérifiés (réparations excédentaires,
            // doublons de versions, fragments) sont supprimés ; jamais un symbole encore utile.
            let groups = self.store.as_ref().map(|s| s.groups()).unwrap_or_default();
            for g in groups {
                self.reclaim_group(st, g, true, None, counters)?;
            }
            if self.temp_bytes().saturating_add(extra) <= self.temp_cap {
                return Ok(true);
            }
        }
        if !self.low_storage {
            self.low_storage = true;
            counters.low_storage_events += 1;
        }
        Ok(false)
    }

    /// Supprime ou réécrit le segment d'un groupe pour en retirer les enregistrements des
    /// blocs vérifiés (et, si `purge`, ceux d'un bloc purgé après trop de quarantaines).
    fn reclaim_group(
        &mut self,
        st: &mut dyn Storage,
        group: u32,
        force: bool,
        purge: Option<u32>,
        counters: &mut Counters,
    ) -> io::Result<()> {
        let Some(store) = self.store.as_mut() else {
            return Ok(());
        };
        let gb = u64::from(store.group_blocks());
        let first = u64::from(group) * gb;
        let last = (first + gb).min(u64::from(self.manifest.chunk_count));
        let (mut live, mut dead, mut purged) = (0u64, 0u64, 0u64);
        for b in first..last {
            let s = self.slots[b as usize];
            if s.state == ChunkState::Verified {
                dead += s.records();
            } else if Some(b as u32) == purge {
                purged += s.records();
            } else {
                live += s.records();
            }
        }
        if dead == 0 && purged == 0 {
            return Ok(());
        }
        let seg = store.segment_bytes(group);
        if live == 0 {
            store.delete_group(st, group)?;
        } else if force
            || purged > 0
            || (dead * RECORD_LEN as u64 * 2 >= seg && seg >= COMPACT_MIN_BYTES)
        {
            let slots = &self.slots;
            store.rewrite_group(st, group, &|b| {
                Some(b) != purge
                    && slots
                        .get(b as usize)
                        .is_some_and(|s| s.state != ChunkState::Verified)
            })?;
            counters.compactions += 1;
        } else {
            return Ok(());
        }
        for b in first..last {
            // Offsets changés ou fichier supprimé : les index de fragments du groupe sont
            // périmés.
            self.frag_index.remove(&(b as u32));
            let s = self.slots[b as usize];
            if s.state == ChunkState::Verified || Some(b as u32) == purge {
                self.frag_records = self.frag_records.saturating_sub(u64::from(s.frags));
                self.forget_records(b as u32);
            }
        }
        self.dead_records = self.dead_records.saturating_sub(dead);
        counters.records_reclaimed += dead + purged;
        Ok(())
    }

    /// fsync par lots des segments selon l'horloge fournie.
    pub(crate) fn maybe_sync(
        &mut self,
        st: &mut dyn Storage,
        now_ms: u64,
        counters: &mut Counters,
    ) -> io::Result<()> {
        if now_ms.saturating_sub(self.last_sync_ms) < self.fsync_interval_ms {
            return Ok(());
        }
        // Un échec est retenté au lot suivant (les groupes restent à synchroniser), pas à
        // chaque symbole.
        self.last_sync_ms = now_ms;
        self.sync_store(st, counters)
    }

    pub(crate) fn sync_store(
        &mut self,
        st: &mut dyn Storage,
        counters: &mut Counters,
    ) -> io::Result<()> {
        if let Some(store) = self.store.as_mut() {
            if store.has_unsynced() {
                counters.segment_fsyncs += store.sync(st)?;
            }
        }
        Ok(())
    }

    /// Sortie de LOW_STORAGE quand de la place a été libérée (hystérésis).
    pub(crate) fn update_low_storage(&mut self) {
        if self.low_storage {
            let margin = (self.temp_cap / 16).min(1 << 20);
            if self.temp_bytes().saturating_add(margin) <= self.temp_cap {
                self.low_storage = false;
            }
        }
    }

    // ------------------------------------------------------------------ fragments persistés

    /// Peut-on persister ou relire des fragments de (bloc, ESI) ?
    fn fragments_enabled(&self, block: u32, esi: u32) -> bool {
        self.persist_fragments
            && self.error.is_none()
            && self.final_file.is_none()
            && self.store.is_some()
            && block < self.manifest.chunk_count
            && esi < self.k
            && self.slots[block as usize].state != ChunkState::Verified
    }

    fn load_frag_index(
        &mut self,
        st: &mut dyn Storage,
        block: u32,
        counters: &mut Counters,
    ) -> io::Result<()> {
        let Some(store) = self.store.as_mut() else {
            return Ok(());
        };
        let group = store.group_of(block);
        let mut ix = FragIndex::default();
        let mut complete = BTreeSet::new();
        store.read_group(st, group, &mut |h, _, offset| {
            if h.block != block {
                return;
            }
            if h.mask == 0 {
                complete.insert(h.esi);
            } else {
                ix.offsets.entry(h.esi).or_default().push(offset);
            }
        })?;
        // Les symboles déjà complets sur disque n'ont plus besoin de leurs fragments.
        for esi in complete {
            ix.offsets.remove(&esi);
        }
        counters.fragment_index_loads += 1;
        self.frag_index.insert(block, ix);
        Ok(())
    }

    /// Fragments persistés d'un symbole source pas encore complet, pour amorcer son
    /// assemblage (union des enregistrements, copies différentes gardées comme conflits).
    pub(crate) fn restore_fragments(
        &mut self,
        st: &mut dyn Storage,
        block: u32,
        esi: u32,
        counters: &mut Counters,
    ) -> Option<Restored> {
        if !self.fragments_enabled(block, esi) || self.slots[block as usize].frags == 0 {
            return None;
        }
        if !self.frag_index.contains(&block) {
            if let Err(e) = self.load_frag_index(st, block, counters) {
                let _ = self.io_failure(e, "relecture des fragments persistés", counters);
                return None;
            }
        }
        let offsets = self.frag_index.get_mut(&block)?.offsets.get(&esi)?.clone();
        let store = self.store.as_mut()?;
        let group = store.group_of(block);
        let mut r = Restored {
            mask: 0,
            data: [0; 256],
            alts: Vec::new(),
        };
        let mut failure = None;
        for off in offsets {
            let rec = match store.read_at(st, group, off) {
                Ok(Some(rec)) => rec,
                Ok(None) => continue,
                Err(e) => {
                    failure = Some(e);
                    break;
                }
            };
            let Some(h) = decode_record(&rec) else {
                continue;
            };
            if h.block != block || h.esi != esi || h.mask == 0 {
                continue;
            }
            let data = record_data(&rec);
            for f in 0..FRAGMENTS {
                if h.mask & (1 << f) == 0 {
                    continue;
                }
                let mut payload = [0u8; FRAGMENT_LEN];
                payload.copy_from_slice(&data[f * FRAGMENT_LEN..(f + 1) * FRAGMENT_LEN]);
                if r.mask & (1 << f) == 0 {
                    r.data[f * FRAGMENT_LEN..(f + 1) * FRAGMENT_LEN].copy_from_slice(&payload);
                    r.mask |= 1 << f;
                } else if r.data[f * FRAGMENT_LEN..(f + 1) * FRAGMENT_LEN] != payload
                    && !r
                        .alts
                        .iter()
                        .any(|a| usize::from(a.0) == f && a.1 == payload)
                    && r.alts.iter().filter(|a| usize::from(a.0) == f).count() < MAX_ALT_VERSIONS
                {
                    r.alts.push((f as u8, payload));
                }
            }
        }
        if let Some(e) = failure {
            let _ = self.io_failure(e, "relecture des fragments persistés", counters);
            return None;
        }
        if r.mask == 0 {
            return None;
        }
        counters.fragments_restored += r.fragment_count();
        Some(r)
    }

    /// Écrit dans le magasin les fragments pas encore persistés d'un symbole incomplet (à
    /// son éviction du LRU d'assemblage, ou avant fermeture). Retourne le nombre de fragments
    /// qui ne sont pas sur disque à l'issue de l'appel (perdus si l'entrée est évincée).
    pub(crate) fn persist_fragments(
        &mut self,
        st: &mut dyn Storage,
        block: u32,
        esi: u32,
        p: &mut Partial,
        counters: &mut Counters,
    ) -> u64 {
        let pending = p.unpersisted_count();
        if pending == 0 || !self.fragments_enabled(block, esi) {
            return pending;
        }
        let delta = p.present & !p.persisted;
        let mut records: Vec<(u8, [u8; 256])> = Vec::new();
        if delta != 0 {
            let mut data = [0u8; 256];
            for f in 0..FRAGMENTS {
                if delta & (1 << f) != 0 {
                    let r = f * FRAGMENT_LEN..(f + 1) * FRAGMENT_LEN;
                    data[r.clone()].copy_from_slice(&p.data[r]);
                }
            }
            records.push((delta, data));
        }
        for a in p.alts.iter().filter(|a| !a.persisted) {
            let mut data = [0u8; 256];
            let f = usize::from(a.frag);
            data[f * FRAGMENT_LEN..(f + 1) * FRAGMENT_LEN].copy_from_slice(&a.payload);
            records.push((1 << a.frag, data));
        }
        let n = records.len() as u64;
        let bytes = n * RECORD_LEN as u64;
        let slot = self.slots[block as usize];
        if u64::from(slot.frags) + n > u64::from(self.max_frag_records)
            || (self.frag_records + n) * RECORD_LEN as u64 > self.temp_cap / FRAG_CAP_DIVISOR
            || self.temp_bytes().saturating_add(bytes) > self.temp_cap
        {
            counters.fragments_refused_cap += pending;
            return pending;
        }
        let Some(store) = self.store.as_mut() else {
            return pending;
        };
        let mut offsets = Vec::with_capacity(records.len());
        let mut failure = None;
        for (mask, data) in &records {
            match store.append(st, block, &encode_fragments(block, esi, *mask, data)) {
                Ok(off) => offsets.push(off),
                Err(e) => {
                    failure = Some(e);
                    break;
                }
            }
        }
        // Les enregistrements écrits le sont dans l'ordre : le premier porte le delta primaire.
        let mut written = 0u64;
        for (i, (mask, _)) in records.iter().take(offsets.len()).enumerate() {
            written += u64::from(mask.count_ones());
            if i == 0 && delta != 0 {
                p.persisted |= delta;
            }
        }
        let alt_start = usize::from(delta != 0);
        let alts_written = offsets.len().saturating_sub(alt_start);
        for a in p
            .alts
            .iter_mut()
            .filter(|a| !a.persisted)
            .take(alts_written)
        {
            a.persisted = true;
        }
        let w = offsets.len() as u64;
        if w > 0 {
            let slot = &mut self.slots[block as usize];
            slot.frags = slot.frags.saturating_add(w as u16);
            self.frag_records += w;
            counters.fragments_persisted += written;
            counters.fragment_records_written += w;
            if self.slots[block as usize].state == ChunkState::Missing {
                self.set_state(block, ChunkState::Partial);
            }
            if let Some(ix) = self.frag_index.peek_mut(&block) {
                ix.offsets.entry(esi).or_default().extend(offsets);
            }
        }
        if let Some(e) = failure {
            let _ = self.io_failure(e, "persistance de fragments", counters);
        }
        pending - written
    }

    // ------------------------------------------------------------------ décodage

    /// Prochain bloc décodable, sous forme d'un travail autonome. Une erreur de relecture
    /// laisse le bloc dans son état (jamais DECODING) ; il sera reproposé au prochain symbole.
    pub(crate) fn next_job(
        &mut self,
        st: &mut dyn Storage,
        counters: &mut Counters,
    ) -> Result<Option<DecodeJob>, RxError> {
        if self.error.is_some() {
            return Ok(None);
        }
        while let Some(block) = self.ready.pop_first() {
            let slot = self.slots[block as usize];
            if matches!(slot.state, ChunkState::Verified | ChunkState::Decoding) {
                continue;
            }
            // Les deux LRU sont indépendants : l'image RAM n'est exploitable qu'avec l'ensemble
            // des versions qui l'accompagne ; sinon les deux sont reconstruits ensemble.
            if self.hot.get_mut(&block).is_none() || self.trackers.get_mut(&block).is_none() {
                if let Err(e) = self.load_block(st, block, counters) {
                    self.slots[block as usize].retry_at = slot.stored.saturating_add(1);
                    return match self.io_failure(e, "relecture d'un bloc", counters) {
                        Some(err) => Err(err),
                        None => Ok(None),
                    };
                }
            }
            let lead = self.lead;
            let symbols = {
                let (Some(tracker), Some(hot)) =
                    (self.trackers.peek(&block), self.hot.peek_mut(&block))
                else {
                    continue;
                };
                hot.syms.sort_unstable_by_key(|s| (s.esi, s.fp));
                let mut out: Vec<(u32, [u8; 256])> = Vec::with_capacity(hot.syms.len());
                let mut i = 0;
                while i < hot.syms.len() {
                    let esi = hot.syms[i].esi;
                    let mut j = i;
                    while j < hot.syms.len() && hot.syms[j].esi == esi {
                        j += 1;
                    }
                    if let Some(fp) = tracker.usable_version(esi, lead) {
                        if let Some(s) = hot.syms[i..j].iter().find(|s| s.fp == fp) {
                            out.push((esi, s.data));
                        }
                    }
                    i = j;
                }
                out
            };
            if symbols.len() < self.k as usize {
                self.slots[block as usize].retry_at = slot.stored.saturating_add(1);
                continue;
            }
            self.set_state(block, ChunkState::Decoding);
            self.inflight += 1;
            counters.decode_jobs += 1;
            let seed = u64::from(slot.q_rounds) ^ u64::from_be_bytes(self.tag);
            return Ok(Some(DecodeJob {
                session: self.id,
                block,
                record_len: self.record_len,
                k: self.k,
                chunk_len: self.chunk_len(block),
                depth: self.depth,
                root: self.manifest.merkle_root,
                symbols,
                padding: 0..0,
                short: false,
                stored_at_dispatch: slot.stored,
                max_attempts: self.max_attempts,
                seed,
            }));
        }
        // Après les blocs prêts : la voie courte ne passe jamais devant les règles ordinaires.
        Ok(self.next_short_job(st))
    }

    // ------------------------------------------------------------------ voie courte (ADR 0022)

    /// La voie courte agit-elle encore sur son bloc ? Plus à partir de K symboles stockés.
    fn short_applies(&self) -> bool {
        self.final_file.is_none()
            && !self.short.is_closed()
            && self
                .slots
                .get(self.short.block as usize)
                .is_some_and(|s| s.state != ChunkState::Verified && s.stored < self.k)
    }

    /// Prépare une tentative de la voie courte si les symboles utiles y suffisent. Ne modifie que
    /// [`ShortPath`] (lecture des LRU sans changer leur ordre).
    fn check_short(&mut self) {
        if !self.short_applies() {
            return;
        }
        let stored = self.slots[self.short.block as usize].stored;
        if !self.short.allows(stored) {
            return;
        }
        // Ensemble des versions absent de la mémoire (réouverture, éviction) : le compte exact
        // sera fait au lancement, sur les symboles relus.
        let useful = self.trackers.peek(&self.short.block).map_or(stored, |t| {
            t.usable_outside(self.short.padding(), self.lead)
        });
        if self.short.allows(useful) {
            self.short.ready = true;
        }
    }

    /// Travail de la voie courte, s'il y a lieu. Le bloc ne passe pas en DECODING et rien de
    /// l'état ordinaire n'est touché ; une relecture en échec abandonne seulement la tentative.
    fn next_short_job(&mut self, st: &mut dyn Storage) -> Option<DecodeJob> {
        if !std::mem::take(&mut self.short.ready) || !self.short_applies() {
            return None;
        }
        let block = self.short.block;
        let symbols = match self.short_symbols(st, block) {
            Ok(s) => s?,
            Err(_) => {
                self.short.counters.io_failures += 1;
                self.short.failed(self.slots[block as usize].stored);
                self.short.spend(1);
                return None;
            }
        };
        let useful = symbols.len() as u32;
        if !self.short.allows(useful) {
            // Relecture sans suite : comptée aussi, pour que rien n'échappe au plafond.
            self.short.spend(1);
            return None;
        }
        self.short.inflight = true;
        self.short.counters.jobs += 1;
        Some(DecodeJob {
            session: self.id,
            block,
            record_len: self.record_len,
            k: self.k,
            chunk_len: self.chunk_len(block),
            depth: self.depth,
            root: self.manifest.merkle_root,
            symbols,
            padding: self.short.padding().clone(),
            short: true,
            stored_at_dispatch: useful,
            max_attempts: self.max_attempts.min(self.short.budget()),
            seed: u64::from(self.short.failures()) ^ u64::from_be_bytes(self.tag),
        })
    }

    /// Symboles utiles du bloc (hors zone connue, version retenue), triés par ESI. Pris dans
    /// l'image en mémoire si elle existe, sinon relus du magasin, sans rien ajouter aux LRU.
    /// `None` si un symbole reçu contredit le bourrage : la voie est alors fermée.
    #[allow(clippy::type_complexity)]
    fn short_symbols(
        &mut self,
        st: &mut dyn Storage,
        block: u32,
    ) -> io::Result<Option<Vec<(u32, [u8; 256])>>> {
        let lead = self.lead;
        let mut read = Vec::new();
        if self.slots[block as usize].stored > 0 && !self.hot.contains(&block) {
            let Some(store) = self.store.as_mut() else {
                return Ok(None);
            };
            store.read_block(st, block, &mut |esi, data| {
                read.push(HotSym {
                    esi,
                    fp: fingerprint(data),
                    data: *data,
                });
            })?;
        }
        let syms = self.hot.peek(&block).map_or(&read, |h| &h.syms);
        for s in syms {
            if self.short.contradicted_by(s.esi, &s.data) {
                return Ok(None);
            }
        }
        let mut rebuilt = Tracker::default();
        let tracker = match self.trackers.peek(&block) {
            Some(t) => t,
            None => {
                for s in syms {
                    match rebuilt.classify(s.esi, s.fp) {
                        Classify::New | Classify::NewVersion => rebuilt.insert(s.esi, s.fp, lead),
                        Classify::Duplicate | Classify::TooManyVersions => {}
                    }
                }
                &rebuilt
            }
        };
        let mut out: Vec<(u32, [u8; 256])> = syms
            .iter()
            .filter(|s| {
                !self.short.padding().contains(&s.esi)
                    && tracker.usable_version(s.esi, lead) == Some(s.fp)
            })
            .map(|s| (s.esi, s.data))
            .collect();
        out.sort_unstable_by_key(|s| s.0);
        // Copie identique relue du magasin (réécriture interrompue) : une seule compte.
        out.dedup_by_key(|s| s.0);
        Ok(Some(out))
    }

    /// Résultat de la voie courte : rend le record prouvé, ou prépare la tentative suivante.
    fn apply_short(&mut self, r: DecodeResult) -> Option<Vec<u8>> {
        self.short.inflight = false;
        let c = &mut self.short.counters;
        c.attempts += u64::from(r.attempts);
        c.fec_failures += u64::from(r.fec_failures);
        c.merkle_failures += u64::from(r.merkle_failures);
        c.panics += u64::from(r.panicked);
        // Un travail interrompu par une panique ne dit pas combien d'essais il a faits : tous.
        self.short.spend(if r.panicked {
            self.max_attempts
        } else {
            r.attempts
        });
        match r.verdict {
            Verdict::Verified(record) => return Some(record),
            Verdict::NeedMore => self.short.wait_one(r.stored_at_dispatch),
            Verdict::Quarantine => self.short.failed(r.stored_at_dispatch),
        }
        self.check_short();
        None
    }

    /// Commit d'un record prouvé par la voie courte. Les compteurs ordinaires reçoivent ce qu'y
    /// aurait mis un décodage ordinaire réussi du premier coup. Une écriture en échec abandonne la
    /// tentative sans suspendre la session ni rien compter : les règles ordinaires décideront à K
    /// symboles. (`file.part` peut alors porter déjà les octets, prouvés, du chunk.)
    fn commit_short(
        &mut self,
        st: &mut dyn Storage,
        record: Vec<u8>,
        useful: u32,
        counters: &mut Counters,
    ) -> Result<(), RxError> {
        let verified = [(self.short.block, record)];
        let (log_len, before) = (self.log.len(), counters.clone());
        if self.write_chunks(&verified, counters).is_err() {
            self.log.rewind(log_len);
            *counters = before;
            self.short.counters.io_failures += 1;
            self.short.failed(useful);
            return Ok(());
        }
        self.short.counters.successes += 1;
        counters.decode_jobs += 1;
        counters.decode_attempts += 1;
        self.settle(st, &verified, counters)
    }

    pub(crate) fn short_counters(&self) -> ShortPathCounters {
        self.short.counters
    }

    /// Retire la voie courte : récepteur aux règles d'avant l'ADR 0022 (essais internes).
    #[cfg(test)]
    pub(crate) fn disable_short_path(&mut self) {
        self.short = ShortPath::disabled();
    }

    // ------------------------------------------------------------------ résultats

    /// Intègre les résultats de décodage ; les chunks prouvés sont écrits et commités. Tous
    /// les résultats sont traités même si l'un d'eux provoque une erreur d'E/S (la première
    /// est rendue après coup) : aucun bloc ne reste en DECODING, aucun chunk prouvé n'est jeté.
    pub(crate) fn apply(
        &mut self,
        st: &mut dyn Storage,
        results: Vec<DecodeResult>,
        counters: &mut Counters,
    ) -> Result<(), RxError> {
        let mut verified = Vec::new();
        let mut short_verified = None;
        let mut first_err: Option<RxError> = None;
        for r in results {
            if r.session != self.id {
                // L'ancien récepteur n'aurait pas lancé le travail de la voie courte : non compté.
                counters.stale_results += u64::from(!r.short);
                continue;
            }
            if r.short {
                let useful = r.stored_at_dispatch;
                if let Some(record) = self.apply_short(r) {
                    short_verified = Some((record, useful));
                }
                continue;
            }
            self.inflight = self.inflight.saturating_sub(1);
            counters.decode_attempts += u64::from(r.attempts);
            counters.decode_fec_failures += u64::from(r.fec_failures);
            counters.merkle_failures += u64::from(r.merkle_failures);
            if r.panicked {
                counters.decode_panics += 1;
            }
            let b = r.block;
            if b >= self.manifest.chunk_count
                || self.slots[b as usize].state == ChunkState::Verified
            {
                continue;
            }
            match r.verdict {
                Verdict::Verified(record) => verified.push((b, record)),
                Verdict::NeedMore => {
                    let st = self.idle_state(b);
                    self.set_state(b, st);
                    self.slots[b as usize].retry_at = r.stored_at_dispatch.saturating_add(1);
                    self.check_ready(b);
                }
                Verdict::Quarantine => {
                    counters.quarantines += 1;
                    let slot = &mut self.slots[b as usize];
                    slot.q_rounds = slot.q_rounds.saturating_add(1);
                    // Attendre un lot de symboles nouveaux avant de retenter : chaque tour
                    // coûte jusqu'à `max_attempts` décodages complets.
                    let step = (self.k / 16).max(4);
                    let retry_at = r.stored_at_dispatch.saturating_add(step);
                    let purge = slot.q_rounds >= self.max_q_rounds;
                    let purge_err = if purge {
                        self.purge_block(st, b, counters).err()
                    } else {
                        None
                    };
                    if !purge || purge_err.is_some() {
                        // Purge impossible : le bloc reste en quarantaine (son compteur de
                        // tours garde la purge en attente pour le prochain échec).
                        self.slots[b as usize].retry_at = retry_at;
                        self.set_state(b, ChunkState::Quarantined);
                        self.check_ready(b);
                    }
                    if let Some(e) = purge_err {
                        if let Some(err) =
                            self.io_failure(e, "purge d'un bloc en quarantaine", counters)
                        {
                            first_err.get_or_insert(err);
                        }
                    }
                }
            }
        }
        if !verified.is_empty() {
            if let Err(e) = self.commit(st, verified, counters) {
                first_err.get_or_insert(e);
            }
        }
        // Sauf si les règles ordinaires viennent de prouver le même bloc.
        if let Some((record, useful)) = short_verified {
            if self.error.is_none() && self.chunk_state(self.short.block) != ChunkState::Verified {
                if let Err(e) = self.commit_short(st, record, useful, counters) {
                    first_err.get_or_insert(e);
                }
            }
        }
        match first_err {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    fn purge_block(
        &mut self,
        st: &mut dyn Storage,
        block: u32,
        counters: &mut Counters,
    ) -> io::Result<()> {
        let group = self.store.as_ref().map(|s| s.group_of(block)).unwrap_or(0);
        self.reclaim_group(st, group, true, Some(block), counters)?;
        counters.quarantine_purges += 1;
        self.trackers.remove(&block);
        self.hot.remove(&block);
        self.frag_index.remove(&block);
        self.ready.remove(&block);
        self.forget_records(block);
        let slot = &mut self.slots[block as usize];
        slot.q_rounds = 0;
        slot.retry_at = 0;
        self.set_state(block, ChunkState::Missing);
        if block == self.short.block {
            self.short.reset();
            self.check_short();
        }
        Ok(())
    }

    /// file.part → fsync → commits.log → fsync, pour un lot de chunks prouvés.
    fn commit(
        &mut self,
        st: &mut dyn Storage,
        verified: Vec<(u32, Vec<u8>)>,
        counters: &mut Counters,
    ) -> Result<(), RxError> {
        let written = self.write_chunks(&verified, counters);
        if let Err(e) = written {
            // Rien n'est commité : les blocs redeviennent candidats au prochain symbole.
            for (b, _) in &verified {
                let st = self.idle_state(*b);
                self.set_state(*b, st);
                let slot = &mut self.slots[*b as usize];
                slot.retry_at = slot.stored.saturating_add(1);
            }
            if let RxError::Io { source, .. } = &e {
                if storage_full(source) {
                    if !self.low_storage {
                        self.low_storage = true;
                        counters.low_storage_events += 1;
                    }
                    counters.io_errors += 1;
                    return Ok(());
                }
            }
            counters.io_errors += 1;
            self.suspend(&e.to_string());
            return Err(e);
        }
        self.settle(st, &verified, counters)
    }

    /// Chunks prouvés et écrits : états, compteurs, enregistrements devenus inutiles.
    fn settle(
        &mut self,
        st: &mut dyn Storage,
        verified: &[(u32, Vec<u8>)],
        counters: &mut Counters,
    ) -> Result<(), RxError> {
        let mut groups = BTreeSet::new();
        for (b, _) in verified {
            let b = *b;
            counters.decode_successes += 1;
            counters.chunks_committed += 1;
            self.dead_records += self.slots[b as usize].records();
            self.slots[b as usize].q_rounds = 0;
            self.set_state(b, ChunkState::Verified);
            self.trackers.remove(&b);
            self.hot.remove(&b);
            self.frag_index.remove(&b);
            self.ready.remove(&b);
            if let Some(s) = self.store.as_ref() {
                groups.insert(s.group_of(b));
            }
        }
        for g in groups {
            if let Err(e) = self.reclaim_group(st, g, false, None, counters) {
                // Les chunks sont commités ; seuls des enregistrements morts restent sur disque.
                counters.io_errors += 1;
                return Err(RxError::Io {
                    context: "récupération des enregistrements morts",
                    source: e,
                });
            }
        }
        Ok(())
    }

    fn write_chunks(
        &mut self,
        verified: &[(u32, Vec<u8>)],
        counters: &mut Counters,
    ) -> Result<(), RxError> {
        let mut entries = Vec::with_capacity(verified.len());
        {
            let Some(part) = self.part.as_mut() else {
                return Err(RxError::Corrupt("file.part fermé".into()));
            };
            for (b, record) in verified {
                let len = self.manifest.chunk_len(*b).unwrap_or(0) as usize;
                let data = record
                    .get(..len)
                    .ok_or_else(|| RxError::Corrupt("record plus court que le chunk".into()))?;
                if len > 0 {
                    part.seek(SeekFrom::Start(chunk_offset(*b)?))
                        .ctx("positionnement dans file.part")?;
                    part.write_all(data).ctx("écriture dans file.part")?;
                }
                entries.push(CommitEntry::Verified {
                    block: *b,
                    chunk_len: len as u32,
                    proof: proof_of(record),
                });
            }
            part.sync_data().ctx("fsync de file.part")?;
            counters.part_fsyncs += 1;
        }
        self.log.append(&entries).ctx("ajout à commits.log")?;
        self.log.sync().ctx("fsync de commits.log")?;
        counters.commit_fsyncs += 1;
        Ok(())
    }

    // ------------------------------------------------------------------ finalisation

    /// SHA-256 en flux de file.part, comparaison au manifeste, puis publication.
    ///
    /// Si le SHA-256 diffère, les preuves Merkle conservées dans commits.log sont rejouées
    /// contre file.part (DOSSIER §8 : « réévaluer les commits si journal incohérent ») : un
    /// chunk altéré localement après son commit est révoqué durablement et redevient à
    /// recevoir (`NotComplete`). Si toutes les preuves tiennent, c'est le manifeste qui est
    /// incohérent : la session est suspendue (`FinalHashMismatch`). Rien n'est publié.
    pub(crate) fn finalize(
        &mut self,
        st: &mut dyn Storage,
        counters: &mut Counters,
    ) -> Result<FinalFile, RxError> {
        if let Some(f) = &self.final_file {
            // Fichier publié : `data_path` le désigne (finalisation ou réouverture).
            let len = st
                .size(&self.data_path)
                .map_err(|_| RxError::Corrupt("fichier final absent".into()))?;
            if len != f.size {
                return Err(RxError::Corrupt("taille du fichier final modifiée".into()));
            }
            return Ok(f.clone());
        }
        if let Some(e) = &self.error {
            return Err(RxError::Suspended(e.clone()));
        }
        if !self.all_verified() {
            return Err(RxError::NotComplete {
                verified: self.counts[ChunkState::Verified.index()],
                total: self.manifest.chunk_count,
            });
        }
        let size = self.manifest.file_size;
        let Some(part) = self.part.as_mut() else {
            return Err(RxError::Corrupt("file.part fermé".into()));
        };
        part.sync_all().ctx("fsync de file.part")?;
        counters.part_fsyncs += 1;
        let digest = hash_prefix(&mut **part, size).ctx("hachage de file.part")?;
        if digest != self.manifest.file_sha256 {
            let revoked = self.reverify_commits(counters)?;
            if revoked == 0 {
                // Chaque chunk est prouvé contre les octets présents, mais le fichier ne
                // correspond pas à l'empreinte annoncée : le manifeste est incohérent.
                self.suspend("SHA-256 final différent du manifeste : rien n'est publié");
                return Err(RxError::FinalHashMismatch);
            }
            return Err(RxError::NotComplete {
                verified: self.counts[ChunkState::Verified.index()],
                total: self.manifest.chunk_count,
            });
        }
        let safe_name = sanitize_name(&self.manifest.name);
        let final_dir = self.dir.join(FINAL_DIR);
        st.create_dir_all(&final_dir).ctx("création de final/")?;
        let target = final_dir.join(&safe_name);
        self.part = None;
        if self.data_path != target {
            st.rename(&self.data_path, &target)
                .ctx("publication du fichier final")?;
            st.sync_dir(&final_dir).ctx("fsync de final/")?;
        }
        self.data_path = target.clone();
        self.log
            .append(&[CommitEntry::Finalized { sha256: digest }])
            .ctx("ajout à commits.log")?;
        self.log.sync().ctx("fsync de commits.log")?;
        counters.commit_fsyncs += 1;
        if let Some(store) = self.store.take() {
            if store.remove_all(st).is_err() {
                counters.io_errors += 1;
            }
        }
        self.trackers.clear();
        self.hot.clear();
        self.frag_index.clear();
        self.ready.clear();
        let f = published(st, &target, size, digest, safe_name);
        self.final_file = Some(f.clone());
        Ok(f)
    }

    /// Rejoue les preuves des entrées Verified de commits.log contre file.part et révoque
    /// durablement les chunks dont les octets ne les satisfont plus. Retourne leur nombre.
    fn reverify_commits(&mut self, counters: &mut Counters) -> Result<u32, RxError> {
        let root = self.manifest.merkle_root;
        let mut bad = BTreeSet::new();
        let mut buf = Vec::new();
        {
            let Some(part) = self.part.as_mut() else {
                return Err(RxError::Corrupt("file.part fermé".into()));
            };
            let slots = &self.slots;
            self.log
                .entries(&mut |e| {
                    let CommitEntry::Verified {
                        block,
                        chunk_len,
                        proof,
                    } = e
                    else {
                        return;
                    };
                    let verified = slots
                        .get(block as usize)
                        .is_some_and(|s| s.state == ChunkState::Verified);
                    if !verified || bad.contains(&block) {
                        return;
                    }
                    counters.reverify_checked += 1;
                    let ok = reread_leaf(&mut **part, block, chunk_len, &mut buf)
                        .is_some_and(|leaf| verify_proof(&leaf, block, &proof, &root));
                    if !ok {
                        counters.reverify_failures += 1;
                        bad.insert(block);
                    }
                })
                .ctx("relecture de commits.log")?;
        }
        if bad.is_empty() {
            return Ok(0);
        }
        let entries: Vec<CommitEntry> = bad
            .iter()
            .map(|&block| CommitEntry::Revoked { block })
            .collect();
        self.log.append(&entries).ctx("révocation de chunks")?;
        self.log.sync().ctx("fsync de commits.log")?;
        counters.commit_fsyncs += 1;
        counters.chunks_revoked += entries.len() as u64;
        for &b in &bad {
            // Les enregistrements encore sur disque de ce bloc redeviennent utiles.
            let slot = self.slots[b as usize];
            self.dead_records = self.dead_records.saturating_sub(slot.records());
            let st = self.idle_state(b);
            self.set_state(b, st);
            self.slots[b as usize].retry_at = 0;
            self.check_ready(b);
            if b == self.short.block {
                self.short.reset();
                self.check_short();
            }
        }
        Ok(bad.len() as u32)
    }

    /// Vide les tampons et rend durables les segments (fermeture propre).
    pub(crate) fn close(
        &mut self,
        st: &mut dyn Storage,
        counters: &mut Counters,
    ) -> io::Result<()> {
        if let Some(store) = self.store.as_mut() {
            store.flush_all()?;
        }
        self.sync_store(st, counters)
    }
}

fn tag_of(id: &[u8; 32]) -> [u8; 8] {
    let mut t = [0u8; 8];
    t.copy_from_slice(&id[..8]);
    t
}

/// Relit un chunk de file.part et calcule sa feuille Merkle.
fn reread_leaf(
    part: &mut dyn StorageFile,
    block: u32,
    chunk_len: u32,
    buf: &mut Vec<u8>,
) -> Option<[u8; 32]> {
    let offset = u64::from(block).checked_mul(CHUNK_SIZE_U64)?;
    let len = chunk_len as usize;
    buf.resize(len, 0);
    part.seek(SeekFrom::Start(offset)).ok()?;
    if read_full(part, buf).ok()? != len {
        return None;
    }
    leaf_hash(block, buf)
}

/// SHA-256 des `size` premiers octets ; erreur si le fichier est plus court.
fn hash_prefix(file: &mut dyn StorageFile, size: u64) -> io::Result<[u8; 32]> {
    file.seek(SeekFrom::Start(0))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; HASH_BUFFER];
    let mut remaining = size;
    while remaining > 0 {
        let want = usize::try_from(remaining.min(HASH_BUFFER as u64)).unwrap_or(HASH_BUFFER);
        let got = read_full(file, &mut buf[..want])?;
        if got != want {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "file.part trop court",
            ));
        }
        h.update(&buf[..want]);
        remaining -= want as u64;
    }
    let mut extra = [0u8; 1];
    if file.read(&mut extra)? != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "file.part trop long",
        ));
    }
    Ok(h.finalize().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fp(n: u8) -> Fingerprint {
        [n; 8]
    }

    #[test]
    fn tracker_dedup_and_votes() {
        let mut t = Tracker::default();
        assert_eq!(t.classify(5, fp(1)), Classify::New);
        t.insert(5, fp(1), 2);
        assert_eq!(t.usable, 1);
        assert_eq!(t.classify(5, fp(1)), Classify::Duplicate);
        assert!(!t.vote(5, fp(1), 2), "pas de vote hors conflit");
        assert_eq!(t.classify(5, fp(2)), Classify::NewVersion);
        t.insert(5, fp(2), 2);
        assert_eq!(t.usable, 0, "conflit : ESI écarté");
        assert_eq!(t.usable_version(5, 2), None);
        assert!(!t.vote(5, fp(2), 2));
        assert!(t.vote(5, fp(2), 2), "3 contre 1 : la version 2 l'emporte");
        assert_eq!(t.usable_version(5, 2), Some(fp(2)));
        assert_eq!(t.usable, 1);
        t.insert(5, fp(3), 2);
        t.insert(5, fp(4), 2);
        assert_eq!(t.classify(5, fp(9)), Classify::TooManyVersions);
        t.insert(1, fp(7), 2);
        t.insert(9, fp(7), 2);
        assert_eq!(t.entries.first(), Some(&(1, fp(7))));
        assert_eq!(t.entries.last(), Some(&(9, fp(7))));
    }

    #[test]
    fn slot_is_twelve_bytes() {
        assert_eq!(std::mem::size_of::<Slot>(), 12);
    }
}
