//! Magasin de symboles sur disque : segments append-only par groupe de blocs.
//!
//! # Pourquoi pas l'index SQLite du DOSSIER §8
//!
//! Un index (bloc, ESI) → offset est proportionnel au nombre de symboles en attente (des
//! millions sous fortes pertes) et exige une dépendance C. Ici, aucun index par symbole
//! n'existe, ni en RAM ni sur disque : un bloc n'est relu que lorsqu'il devient décodable ou
//! que son état de déduplication a été évincé, en balayant séquentiellement le seul segment de
//! son groupe. La sémantique de crash est explicite : un enregistrement est valide si et
//! seulement si son CRC32C l'est ; une queue déchirée est tronquée à l'ouverture. Un tampon
//! d'écriture dont le vidage échoue (disque plein) n'est jamais abandonné : il reste ouvert et
//! son contenu sera écrit à la suite, à sa place, au prochain vidage réussi.
//!
//! # Format (version 1, entiers big-endian)
//!
//! Fichier `symbols/seg-GGGGGGGG.seg`, G = numéro de groupe en hexadécimal sur 8 chiffres ;
//! le groupe g contient les blocs `g·B .. g·B + B - 1` (B = `group_blocks`, figé par session).
//!
//! En-tête, 32 octets :
//!
//! | Offset | Taille | Champ |
//! |---|---:|---|
//! | 0 | 8 | magic ASCII `VQRXSEG1` |
//! | 8 | 1 | version = 1 |
//! | 9 | 3 | réservé = 0 |
//! | 12 | 4 | numéro de groupe g |
//! | 16 | 4 | B, blocs par groupe |
//! | 20 | 8 | tag du manifeste (lien faible ; le répertoire porte le manifest_id complet) |
//! | 28 | 4 | CRC32C des octets 0..27 |
//!
//! Enregistrements de taille fixe, 268 octets, à partir de l'offset 32 :
//!
//! | Offset | Taille | Champ |
//! |---|---:|---|
//! | 0 | 4 | block_id |
//! | 4 | 1 | masque de fragments m (0 : symbole complet) |
//! | 5 | 3 | ESI (≤ 0xffffff) |
//! | 8 | 256 | symbole RaptorQ, ou fragments du symbole si m ≠ 0 |
//! | 264 | 4 | CRC32C des octets 0..263 |
//!
//! m = 0 : symbole complet (format d'origine : les octets 4..8 sont l'ESI sur 32 bits).
//! m ≠ 0 : enregistrement de fragments V1 d'un symbole incomplet ; le bit f de m indique que
//! les octets `32·f .. 32·f + 32` des données portent le fragment f (les autres sont nuls). Un
//! même (bloc, ESI) peut avoir plusieurs enregistrements de fragments : leur union, avec
//! détection des copies différentes d'un même fragment (conflit), forme l'état persisté de
//! l'assemblage. Un lecteur antérieur à ces enregistrements les rejette (ESI > 0xffffff) et
//! les compte comme corrompus, sans autre effet.
//!
//! Identité d'une version : le CRC d'enregistrement ne sert qu'à l'intégrité du stockage.
//! CRC32C est affine : un faux de même CRC se construit sans calcul coûteux. La déduplication
//! et l'arbitrage des conflits utilisent donc une empreinte non linéaire, les 64 premiers bits
//! du SHA-256 du symbole ([`fingerprint`]), recalculée à la relecture. Ce n'est pas une preuve :
//! la preuve Merkle reste seule juge de l'exactitude d'un chunk.
//!
//! Plusieurs versions d'un même (bloc, ESI) peuvent coexister (conflit en attente d'arbitrage).
//! Les enregistrements des blocs VERIFIED sont morts : le segment est supprimé quand il ne
//! contient plus que des morts, ou réécrit (fichier temporaire, fsync, renommage atomique)
//! quand les morts dominent. Écritures tamponnées ; fsync par lots à l'initiative de l'appelant.

use std::collections::{BTreeSet, HashMap};
use std::io::{self, BufReader, BufWriter, Seek, SeekFrom, Write};

use sha2::{Digest, Sha256};
use vq_wire::{crc32c, MAX_ESI};

use crate::lru::Lru;
use crate::storage::{OpenMode, Storage, StorageFile, StorePath};
use crate::util::read_full;

pub(crate) const SEG_MAGIC: [u8; 8] = *b"VQRXSEG1";
pub(crate) const SEG_VERSION: u8 = 1;
pub(crate) const SEG_HEADER_LEN: usize = 32;
/// Taille d'un enregistrement de symbole.
pub(crate) const RECORD_LEN: usize = 268;
const WRITE_BUFFER: usize = 64 * 1024;
const READ_BUFFER: usize = 256 * 1024;
/// Descripteurs de lecture gardés ouverts pour les lectures ponctuelles ([`SymbolStore::read_at`]).
const READ_HANDLES: usize = 4;

/// Empreinte de contenu d'un symbole (64 premiers bits de SHA-256) : identité d'une version
/// pour la déduplication et les votes, non affine contrairement au CRC32C.
pub(crate) type Fingerprint = [u8; 8];

pub(crate) fn fingerprint(data: &[u8; 256]) -> Fingerprint {
    let d = Sha256::digest(data);
    let mut f = [0u8; 8];
    f.copy_from_slice(&d[..8]);
    f
}

/// Encode un enregistrement de symbole complet (masque 0).
pub(crate) fn encode_record(block: u32, esi: u32, data: &[u8; 256]) -> [u8; RECORD_LEN] {
    encode_fragments(block, esi, 0, data)
}

/// Encode un enregistrement ; `mask` ≠ 0 : fragments présents dans `data`.
pub(crate) fn encode_fragments(
    block: u32,
    esi: u32,
    mask: u8,
    data: &[u8; 256],
) -> [u8; RECORD_LEN] {
    let mut r = [0u8; RECORD_LEN];
    r[0..4].copy_from_slice(&block.to_be_bytes());
    let word = (u32::from(mask) << 24) | (esi & MAX_ESI);
    r[4..8].copy_from_slice(&word.to_be_bytes());
    r[8..264].copy_from_slice(data);
    let crc = crc32c(&r[..264]);
    r[264..268].copy_from_slice(&crc.to_be_bytes());
    r
}

pub(crate) fn record_crc(r: &[u8; RECORD_LEN]) -> u32 {
    u32::from_be_bytes([r[264], r[265], r[266], r[267]])
}

/// Champs d'un enregistrement valide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RecordHead {
    pub block: u32,
    pub esi: u32,
    /// 0 : symbole complet ; sinon masque des fragments présents.
    pub mask: u8,
    pub crc: u32,
}

/// Décode l'en-tête d'un enregistrement si son CRC est valide.
pub(crate) fn decode_record(r: &[u8; RECORD_LEN]) -> Option<RecordHead> {
    let crc = record_crc(r);
    if crc32c(&r[..264]) != crc {
        return None;
    }
    let block = u32::from_be_bytes([r[0], r[1], r[2], r[3]]);
    let word = u32::from_be_bytes([r[4], r[5], r[6], r[7]]);
    Some(RecordHead {
        block,
        esi: word & MAX_ESI,
        mask: (word >> 24) as u8,
        crc,
    })
}

pub(crate) fn record_data(r: &[u8; RECORD_LEN]) -> &[u8; 256] {
    // Tranche de longueur constante : la conversion ne peut pas échouer.
    r[8..264].try_into().unwrap_or(&[0u8; 256])
}

fn header(group: u32, group_blocks: u32, tag: &[u8; 8]) -> [u8; SEG_HEADER_LEN] {
    let mut h = [0u8; SEG_HEADER_LEN];
    h[0..8].copy_from_slice(&SEG_MAGIC);
    h[8] = SEG_VERSION;
    h[12..16].copy_from_slice(&group.to_be_bytes());
    h[16..20].copy_from_slice(&group_blocks.to_be_bytes());
    h[20..28].copy_from_slice(tag);
    let crc = crc32c(&h[..28]);
    h[28..32].copy_from_slice(&crc.to_be_bytes());
    h
}

/// Injection de fautes d'E/S pour les tests unitaires (par thread).
#[cfg(test)]
pub(crate) mod fault {
    use std::cell::Cell;

    thread_local! {
        /// Octets encore acceptés par les écritures de segments avant « disque plein ».
        pub(crate) static WRITE_BUDGET: Cell<Option<u64>> = const { Cell::new(None) };
        /// Nombre de prochains `sync_data` de segments qui échouent (disque plein).
        pub(crate) static FAILING_SYNCS: Cell<u32> = const { Cell::new(0) };
    }

    pub(crate) fn set_write_budget(b: Option<u64>) {
        WRITE_BUDGET.with(|c| c.set(b));
    }

    pub(crate) fn fail_next_syncs(n: u32) {
        FAILING_SYNCS.with(|c| c.set(n));
    }

    pub(crate) fn storage_full() -> std::io::Error {
        std::io::Error::new(std::io::ErrorKind::StorageFull, "disque plein (injecté)")
    }
}

/// Fichier de segment ; en test, point d'injection de fautes. Sans surcoût hors test.
struct SegFile(Box<dyn StorageFile>);

impl SegFile {
    fn sync_data(&self) -> io::Result<()> {
        #[cfg(test)]
        {
            let fail = fault::FAILING_SYNCS.with(|c| {
                let n = c.get();
                if n > 0 {
                    c.set(n - 1);
                }
                n > 0
            });
            if fail {
                return Err(fault::storage_full());
            }
        }
        self.0.sync_data()
    }
}

impl Write for SegFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        #[cfg(test)]
        {
            if let Some(budget) = fault::WRITE_BUDGET.with(|c| c.get()) {
                if budget == 0 {
                    return Err(fault::storage_full());
                }
                let n = usize::try_from(budget).unwrap_or(usize::MAX).min(buf.len());
                let written = self.0.write(&buf[..n])?;
                fault::WRITE_BUDGET.with(|c| c.set(Some(budget - written as u64)));
                return Ok(written);
            }
        }
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

/// Bilan du balayage d'un segment à l'ouverture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ScanStats {
    pub records: u64,
    pub corrupt: u64,
    pub truncated_bytes: u64,
    pub discarded: bool,
}

pub(crate) struct SymbolStore {
    dir: StorePath,
    tag: [u8; 8],
    group_blocks: u32,
    /// Taille de chaque segment (en-tête + enregistrements, tampon d'écriture compris).
    sizes: HashMap<u32, u64>,
    writers: Lru<u32, BufWriter<SegFile>>,
    /// Descripteurs de lecture ponctuelle, par groupe.
    readers: Lru<u32, Box<dyn StorageFile>>,
    /// Groupes écrits depuis le dernier fsync réussi.
    dirty: BTreeSet<u32>,
    total: u64,
}

impl SymbolStore {
    /// Ouvre (ou crée) le répertoire ; supprime les réécritures interrompues (`*.tmp`).
    pub(crate) fn open(
        st: &mut dyn Storage,
        dir: &StorePath,
        tag: [u8; 8],
        group_blocks: u32,
        open_segments: usize,
    ) -> io::Result<SymbolStore> {
        st.create_dir_all(dir)?;
        let mut sizes = HashMap::new();
        let mut total = 0u64;
        st.list(dir, &mut |st, entry| {
            let Some(name) = entry.name() else {
                return Ok(());
            };
            if name.ends_with(".tmp") {
                let path = dir.join(name);
                st.remove_file(&path)?;
                return Ok(());
            }
            let Some(group) = parse_segment_name(name) else {
                return Ok(());
            };
            let len = entry.size()?;
            sizes.insert(group, len);
            total = total.saturating_add(len);
            Ok(())
        })?;
        Ok(SymbolStore {
            dir: dir.clone(),
            tag,
            group_blocks: group_blocks.max(1),
            sizes,
            writers: Lru::new(open_segments),
            readers: Lru::new(READ_HANDLES),
            dirty: BTreeSet::new(),
            total,
        })
    }

    pub(crate) fn group_of(&self, block: u32) -> u32 {
        block / self.group_blocks
    }

    pub(crate) fn group_blocks(&self) -> u32 {
        self.group_blocks
    }

    pub(crate) fn total_bytes(&self) -> u64 {
        self.total
    }

    pub(crate) fn segment_bytes(&self, group: u32) -> u64 {
        self.sizes.get(&group).copied().unwrap_or(0)
    }

    pub(crate) fn groups(&self) -> Vec<u32> {
        let mut g: Vec<u32> = self.sizes.keys().copied().collect();
        g.sort_unstable();
        g
    }

    #[cfg(test)]
    pub(crate) fn segment_count(&self) -> usize {
        self.sizes.len()
    }

    fn seg_path(&self, group: u32) -> StorePath {
        self.dir.join(&format!("seg-{group:08x}.seg"))
    }

    fn tmp_path(&self, group: u32) -> StorePath {
        self.dir.join(&format!("seg-{group:08x}.tmp"))
    }

    /// Ferme le tampon d'écriture d'un groupe après l'avoir vidé (sans fsync). En cas
    /// d'échec, le tampon reste ouvert : rien de ce qui a été accepté n'est abandonné.
    fn close_writer(&mut self, group: u32) -> io::Result<()> {
        if let Some(mut w) = self.writers.remove(&group) {
            if let Err(e) = w.flush() {
                // La place vient d'être libérée : la réinsertion n'évince rien.
                self.writers.insert(group, w);
                return Err(e);
            }
        }
        Ok(())
    }

    /// Balaye un segment : `visit(bloc, ESI, masque)` pour chaque enregistrement valide du
    /// groupe. Les enregistrements invalides au milieu sont ignorés et comptés ; la queue
    /// invalide ou incomplète est tronquée. Un en-tête invalide fait écarter tout le segment.
    pub(crate) fn scan(
        &mut self,
        st: &mut dyn Storage,
        group: u32,
        chunk_count: u32,
        visit: &mut dyn FnMut(u32, u32, u8),
    ) -> io::Result<ScanStats> {
        self.close_writer(group)?;
        self.readers.remove(&group);
        let path = self.seg_path(group);
        let mut stats = ScanStats::default();
        let mut file = st.open(&path, OpenMode::READ_WRITE)?;
        let file_len = file.size()?;
        let mut reader = BufReader::with_capacity(READ_BUFFER, &mut *file);
        let mut h = [0u8; SEG_HEADER_LEN];
        let header_ok = read_full(&mut reader, &mut h)? == SEG_HEADER_LEN
            && h == header(group, self.group_blocks, &self.tag);
        if !header_ok {
            drop(reader);
            drop(file);
            st.remove_file(&path)?;
            let old = self.sizes.remove(&group).unwrap_or(file_len);
            self.total = self.total.saturating_sub(old);
            self.dirty.remove(&group);
            stats.discarded = true;
            stats.truncated_bytes = file_len;
            return Ok(stats);
        }
        let first = u64::from(group) * u64::from(self.group_blocks);
        let last = first + u64::from(self.group_blocks);
        let mut pos = SEG_HEADER_LEN as u64;
        let mut valid_end = pos;
        let mut corrupt_since_valid = 0u64;
        let mut rec = [0u8; RECORD_LEN];
        loop {
            let n = read_full(&mut reader, &mut rec)?;
            if n < RECORD_LEN {
                break;
            }
            pos += RECORD_LEN as u64;
            match decode_record(&rec) {
                Some(r)
                    if u64::from(r.block) >= first
                        && u64::from(r.block) < last
                        && r.block < chunk_count =>
                {
                    visit(r.block, r.esi, r.mask);
                    stats.records += 1;
                    stats.corrupt += corrupt_since_valid;
                    corrupt_since_valid = 0;
                    valid_end = pos;
                }
                _ => corrupt_since_valid += 1,
            }
        }
        drop(reader);
        if file_len > valid_end {
            file.set_len(valid_end)?;
            file.sync_all()?;
            stats.truncated_bytes = file_len - valid_end;
        }
        let old = self.sizes.insert(group, valid_end).unwrap_or(file_len);
        self.total = self.total.saturating_sub(old).saturating_add(valid_end);
        Ok(stats)
    }

    /// Ajoute un enregistrement au segment de son bloc (écriture tamponnée, sans fsync) ;
    /// retourne son offset dans le segment.
    pub(crate) fn append(
        &mut self,
        st: &mut dyn Storage,
        block: u32,
        record: &[u8; RECORD_LEN],
    ) -> io::Result<u64> {
        let group = self.group_of(block);
        if !self.writers.contains(&group) {
            if self.writers.len() >= self.writers.capacity() {
                // Un segment évincé est rendu durable tout de suite : il ne serait plus
                // atteignable par le prochain fsync par lots. En cas d'échec (disque plein),
                // son tampon est remis en place, intact : aucun enregistrement accepté n'est
                // perdu et le segment reste aligné.
                if let Some((old_group, mut old)) = self.writers.pop_lru() {
                    let done = old.flush().and_then(|()| old.get_ref().sync_data());
                    if let Err(e) = done {
                        self.writers.insert(old_group, old);
                        return Err(e);
                    }
                    self.dirty.remove(&old_group);
                }
            }
            let path = self.seg_path(group);
            let exists = self.sizes.contains_key(&group);
            let file = st.open(&path, OpenMode::APPEND_CREATE)?;
            let mut w = BufWriter::with_capacity(WRITE_BUFFER, SegFile(file));
            if !exists {
                w.write_all(&header(group, self.group_blocks, &self.tag))?;
                self.sizes.insert(group, SEG_HEADER_LEN as u64);
                self.total = self.total.saturating_add(SEG_HEADER_LEN as u64);
                self.dirty.insert(group);
            }
            self.writers.insert(group, w);
        }
        let Some(w) = self.writers.get_mut(&group) else {
            return Err(io::Error::other("segment introuvable après ouverture"));
        };
        // BufWriter n'accepte l'enregistrement qu'entier : en cas d'erreur, rien n'est compté.
        w.write_all(record)?;
        let size = self.sizes.entry(group).or_insert(SEG_HEADER_LEN as u64);
        let offset = *size;
        *size += RECORD_LEN as u64;
        self.total = self.total.saturating_add(RECORD_LEN as u64);
        self.dirty.insert(group);
        Ok(offset)
    }

    fn open_reader(
        &mut self,
        st: &mut dyn Storage,
        group: u32,
    ) -> io::Result<BufReader<Box<dyn StorageFile>>> {
        if let Some(w) = self.writers.peek_mut(&group) {
            w.flush()?;
        }
        Ok(BufReader::with_capacity(
            READ_BUFFER,
            st.open(&self.seg_path(group), OpenMode::READ)?,
        ))
    }

    /// Relit tous les enregistrements valides du groupe : `visit(en-tête, données, offset)`.
    pub(crate) fn read_group(
        &mut self,
        st: &mut dyn Storage,
        group: u32,
        visit: &mut dyn FnMut(&RecordHead, &[u8; 256], u64),
    ) -> io::Result<()> {
        if !self.sizes.contains_key(&group) {
            return Ok(());
        }
        let mut reader = self.open_reader(st, group)?;
        let mut h = [0u8; SEG_HEADER_LEN];
        if read_full(&mut reader, &mut h)? != SEG_HEADER_LEN {
            return Ok(());
        }
        let mut rec = [0u8; RECORD_LEN];
        let mut pos = SEG_HEADER_LEN as u64;
        while read_full(&mut reader, &mut rec)? == RECORD_LEN {
            if let Some(head) = decode_record(&rec) {
                visit(&head, record_data(&rec), pos);
            }
            pos += RECORD_LEN as u64;
        }
        Ok(())
    }

    /// Relit les symboles complets valides de `block` : `visit(ESI, données)`.
    pub(crate) fn read_block(
        &mut self,
        st: &mut dyn Storage,
        block: u32,
        visit: &mut dyn FnMut(u32, &[u8; 256]),
    ) -> io::Result<()> {
        let group = self.group_of(block);
        self.read_group(st, group, &mut |h, data, _| {
            if h.block == block && h.mask == 0 {
                visit(h.esi, data);
            }
        })
    }

    /// Lecture ponctuelle d'un enregistrement à `offset` ; `None` s'il est invalide.
    pub(crate) fn read_at(
        &mut self,
        st: &mut dyn Storage,
        group: u32,
        offset: u64,
    ) -> io::Result<Option<[u8; RECORD_LEN]>> {
        if offset.saturating_add(RECORD_LEN as u64) > self.segment_bytes(group) {
            return Ok(None);
        }
        if let Some(w) = self.writers.peek_mut(&group) {
            w.flush()?;
        }
        if self.readers.get_mut(&group).is_none() {
            let f = st.open(&self.seg_path(group), OpenMode::READ)?;
            self.readers.insert(group, f);
        }
        let Some(f) = self.readers.get_mut(&group) else {
            return Ok(None);
        };
        f.seek(SeekFrom::Start(offset))?;
        let mut rec = [0u8; RECORD_LEN];
        if read_full(f, &mut rec)? != RECORD_LEN {
            return Ok(None);
        }
        Ok(decode_record(&rec).map(|_| rec))
    }

    /// Vide les tampons et fsync les segments modifiés ; retourne le nombre de fsync. Un
    /// groupe ne quitte l'ensemble des groupes à rendre durables qu'après un fsync réussi :
    /// après un échec, tous les groupes non traités seront retentés.
    pub(crate) fn sync(&mut self, st: &mut dyn Storage) -> io::Result<u64> {
        let dirty: Vec<u32> = self.dirty.iter().copied().collect();
        let mut n = 0;
        for g in dirty {
            match self.writers.peek_mut(&g) {
                Some(w) => {
                    w.flush()?;
                    w.get_ref().sync_data()?;
                }
                None => {
                    // Tampon déjà vidé et fermé (réécriture échouée, fermeture) : le fichier
                    // doit tout de même être rendu durable.
                    if self.sizes.contains_key(&g) {
                        let f = st.open(&self.seg_path(g), OpenMode::WRITE)?;
                        SegFile(f).sync_data()?;
                    }
                }
            }
            self.dirty.remove(&g);
            n += 1;
        }
        Ok(n)
    }

    pub(crate) fn has_unsynced(&self) -> bool {
        !self.dirty.is_empty()
    }

    /// Supprime le segment d'un groupe ; retourne les octets libérés.
    pub(crate) fn delete_group(&mut self, st: &mut dyn Storage, group: u32) -> io::Result<u64> {
        self.writers.remove(&group);
        self.readers.remove(&group);
        self.dirty.remove(&group);
        let Some(len) = self.sizes.remove(&group) else {
            return Ok(0);
        };
        match st.remove_file(&self.seg_path(group)) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        self.total = self.total.saturating_sub(len);
        Ok(len)
    }

    /// Réécrit le segment en ne gardant que les enregistrements dont `keep(bloc)` est vrai
    /// (et une seule copie de chaque enregistrement identique). Retourne (gardés, retirés).
    pub(crate) fn rewrite_group(
        &mut self,
        st: &mut dyn Storage,
        group: u32,
        keep: &dyn Fn(u32) -> bool,
    ) -> io::Result<(u64, u64)> {
        if !self.sizes.contains_key(&group) {
            return Ok((0, 0));
        }
        self.close_writer(group)?;
        self.readers.remove(&group);
        let path = self.seg_path(group);
        let tmp = self.tmp_path(group);
        let mut reader = BufReader::with_capacity(READ_BUFFER, st.open(&path, OpenMode::READ)?);
        let mut h = [0u8; SEG_HEADER_LEN];
        let header_ok = read_full(&mut reader, &mut h)? == SEG_HEADER_LEN;
        let mut kept = 0u64;
        let mut removed = 0u64;
        let mut seen = BTreeSet::new();
        let out = st.open(&tmp, OpenMode::CREATE)?;
        let mut w = BufWriter::with_capacity(WRITE_BUFFER, out);
        let written = (|| -> io::Result<()> {
            w.write_all(&header(group, self.group_blocks, &self.tag))?;
            let mut rec = [0u8; RECORD_LEN];
            while header_ok && read_full(&mut reader, &mut rec)? == RECORD_LEN {
                match decode_record(&rec) {
                    Some(r) if keep(r.block) && seen.insert((r.block, r.esi, r.mask, r.crc)) => {
                        w.write_all(&rec)?;
                        kept += 1;
                    }
                    _ => removed += 1,
                }
            }
            Ok(())
        })();
        drop(reader);
        let file = match written.and_then(|()| w.into_inner().map_err(|e| e.into_error())) {
            Ok(f) => f,
            Err(e) => {
                let _ = st.remove_file(&tmp);
                return Err(e);
            }
        };
        if let Err(e) = file.sync_all() {
            drop(file);
            let _ = st.remove_file(&tmp);
            return Err(e);
        }
        drop(file);
        let old = self.sizes.get(&group).copied().unwrap_or(0);
        if kept == 0 {
            st.remove_file(&tmp)?;
            st.remove_file(&path)?;
            self.sizes.remove(&group);
            self.total = self.total.saturating_sub(old);
        } else {
            st.rename(&tmp, &path)?;
            let new_len = SEG_HEADER_LEN as u64 + kept * RECORD_LEN as u64;
            self.sizes.insert(group, new_len);
            self.total = self.total.saturating_sub(old).saturating_add(new_len);
        }
        // Le nouveau segment est durable (fsync ci-dessus) : plus rien à synchroniser.
        self.dirty.remove(&group);
        st.sync_dir(&self.dir)?;
        Ok((kept, removed))
    }

    /// Vide tous les tampons (sans fsync), par exemple avant fermeture.
    pub(crate) fn flush_all(&mut self) -> io::Result<()> {
        let groups: Vec<u32> = self.writers.keys().copied().collect();
        for g in groups {
            if let Some(w) = self.writers.peek_mut(&g) {
                w.flush()?;
            }
        }
        Ok(())
    }

    /// Supprime tout le magasin (session finalisée).
    pub(crate) fn remove_all(mut self, st: &mut dyn Storage) -> io::Result<()> {
        self.writers.clear();
        self.readers.clear();
        match st.remove_dir_all(&self.dir) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }
}

fn parse_segment_name(name: &str) -> Option<u32> {
    let hex = name.strip_prefix("seg-")?.strip_suffix(".seg")?;
    if hex.len() != 8 {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::MemoryStorage;

    /// Exécute `scenario` sur le stockage en mémoire puis, avec la feature `fs`, sur le système
    /// de fichiers (répertoire temporaire propre au test).
    fn on_both(name: &str, scenario: fn(&mut dyn Storage, &StorePath)) {
        let dir = StorePath::root().join("symbols");
        scenario(&mut MemoryStorage::new(), &dir);
        #[cfg(feature = "fs")]
        {
            let root =
                std::env::temp_dir().join(format!("vq-rx-store-{name}-{}", std::process::id()));
            let mut st = crate::FsStorage::new(&root);
            let _ = st.remove_dir_all(&StorePath::root());
            scenario(&mut st, &dir);
            let _ = st.remove_dir_all(&StorePath::root());
        }
        #[cfg(not(feature = "fs"))]
        let _ = name;
    }

    #[test]
    fn record_roundtrip_and_corruption() {
        let r = encode_record(7, 0xff_ffff, &[9; 256]);
        let h = decode_record(&r).expect("valide");
        assert_eq!((h.block, h.esi, h.mask), (7, 0xff_ffff, 0));
        let mut bad = r;
        bad[100] ^= 1;
        assert_eq!(decode_record(&bad), None);
        let f = encode_fragments(7, 12, 0b1010_0001, &[3; 256]);
        let h = decode_record(&f).expect("valide");
        assert_eq!((h.block, h.esi, h.mask), (7, 12, 0b1010_0001));
        assert_ne!(fingerprint(&[1; 256]), fingerprint(&[2; 256]));
    }

    #[test]
    fn append_scan_truncate_and_rewrite() {
        on_both("a", |st, dir| {
            let mut s = SymbolStore::open(st, dir, [1; 8], 4, 2).expect("ouverture");
            for block in 0..8u32 {
                for esi in 0..3u32 {
                    s.append(st, block, &encode_record(block, esi, &[block as u8; 256]))
                        .expect("ajout");
                }
            }
            s.sync(st).expect("fsync");
            assert_eq!(s.segment_count(), 2);
            assert_eq!(s.total_bytes(), 2 * 32 + 24 * RECORD_LEN as u64);
            drop(s);

            // Queue déchirée : 100 octets de trop dans le segment 0.
            let p0 = dir.join("seg-00000000.seg");
            let mut f = st.open(&p0, OpenMode::APPEND_CREATE).expect("seg");
            f.write_all(&[0xaa; 100]).expect("écriture");
            drop(f);
            let mut s = SymbolStore::open(st, dir, [1; 8], 4, 2).expect("réouverture");
            let mut seen = Vec::new();
            let stats = s
                .scan(st, 0, 8, &mut |b, e, _| seen.push((b, e)))
                .expect("scan");
            assert_eq!(stats.records, 12);
            assert_eq!(stats.truncated_bytes, 100);
            assert_eq!(st.size(&p0).expect("taille"), 32 + 12 * RECORD_LEN as u64);
            let mut esis = Vec::new();
            s.read_block(st, 2, &mut |e, d| {
                assert_eq!(d[0], 2);
                esis.push(e)
            })
            .expect("lecture");
            assert_eq!(esis, vec![0, 1, 2]);
            let at = s.read_at(st, 0, 32).expect("lecture").expect("valide");
            assert_eq!(decode_record(&at).map(|h| (h.block, h.esi)), Some((0, 0)));
            let (kept, removed) = s.rewrite_group(st, 0, &|b| b != 1).expect("réécriture");
            assert_eq!((kept, removed), (9, 3));
            assert_eq!(s.segment_bytes(0), 32 + 9 * RECORD_LEN as u64);
            assert_eq!(
                s.delete_group(st, 1).expect("suppression"),
                32 + 12 * RECORD_LEN as u64
            );
            assert_eq!(s.total_bytes(), 32 + 9 * RECORD_LEN as u64);
            s.remove_all(st).expect("nettoyage");
            assert!(!st.exists(dir));
        });
    }

    #[test]
    fn bad_header_discards_segment() {
        on_both("b", |st, dir| {
            let mut s = SymbolStore::open(st, dir, [1; 8], 4, 2).expect("ouverture");
            s.append(st, 0, &encode_record(0, 0, &[0; 256]))
                .expect("ajout");
            s.sync(st).expect("fsync");
            drop(s);
            // Autre tag : segment d'une autre session, écarté.
            let mut s = SymbolStore::open(st, dir, [2; 8], 4, 2).expect("réouverture");
            let stats = s.scan(st, 0, 8, &mut |_, _, _| {}).expect("scan");
            assert!(stats.discarded);
            assert_eq!(s.total_bytes(), 0);
            assert!(!st.exists(&dir.join("seg-00000000.seg")));
        });
    }

    /// Disque plein pendant l'éviction d'un tampon de segment : écriture courte puis
    /// StorageFull. Tout enregistrement accepté doit rester relisable et aligné.
    #[test]
    fn enospc_on_evicted_writer_loses_nothing() {
        on_both("c", |st, dir| {
            // Un seul segment ouvert, un bloc par groupe.
            let mut s = SymbolStore::open(st, dir, [1; 8], 1, 1).expect("ouverture");
            let mut accepted = 0u32;
            for esi in 0..200u32 {
                s.append(st, 0, &encode_record(0, esi, &[esi as u8; 256]))
                    .expect("ajout");
                accepted += 1;
            }
            // ≈ 53 Kio dans le tampon ; il ne reste que 30 000 octets « libres ».
            fault::set_write_budget(Some(30_000));
            let r = s.append(st, 1, &encode_record(1, 0, &[7; 256]));
            assert_eq!(
                r.map(|_| ()).map_err(|e| e.kind()),
                Err(io::ErrorKind::StorageFull)
            );
            // L'espace revient ; d'autres symboles du bloc 0 sont acceptés.
            fault::set_write_budget(None);
            for esi in 200..210u32 {
                s.append(st, 0, &encode_record(0, esi, &[esi as u8; 256]))
                    .expect("ajout");
                accepted += 1;
            }
            s.append(st, 1, &encode_record(1, 0, &[7; 256]))
                .expect("ajout");
            let mut esis = Vec::new();
            s.read_block(st, 0, &mut |e, d| {
                assert_eq!(d[0], e as u8);
                esis.push(e)
            })
            .expect("lecture");
            assert_eq!(esis, (0..accepted).collect::<Vec<_>>());
            s.sync(st).expect("fsync");
            drop(s);
            let mut s = SymbolStore::open(st, dir, [1; 8], 1, 1).expect("réouverture");
            let stats = s.scan(st, 0, 8, &mut |_, _, _| {}).expect("scan");
            assert_eq!(stats.records, u64::from(accepted));
            assert_eq!((stats.corrupt, stats.truncated_bytes), (0, 0));
        });
    }

    /// Un fsync en échec ne fait sortir aucun groupe de l'ensemble à rendre durable.
    #[test]
    fn failed_sync_keeps_groups_dirty() {
        on_both("d", |st, dir| {
            let mut s = SymbolStore::open(st, dir, [1; 8], 1, 4).expect("ouverture");
            for b in 0..3u32 {
                s.append(st, b, &encode_record(b, 0, &[1; 256]))
                    .expect("ajout");
            }
            fault::fail_next_syncs(1);
            assert!(s.sync(st).is_err());
            assert!(
                s.has_unsynced(),
                "les groupes non traités restent à synchroniser"
            );
            assert_eq!(s.dirty.len(), 3);
            assert_eq!(s.sync(st).expect("fsync"), 3);
            assert!(!s.has_unsynced());
            // Un groupe dont le tampon a été fermé est tout de même synchronisé.
            s.append(st, 0, &encode_record(0, 1, &[1; 256]))
                .expect("ajout");
            s.close_writer(0).expect("fermeture");
            assert!(s.has_unsynced());
            assert_eq!(s.sync(st).expect("fsync"), 1);
        });
    }
}
