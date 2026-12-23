//! Journal des commits (`commits.log`) : append-only, chaque entrée protégée par CRC32C.
//!
//! Ordre de durabilité d'un chunk (docs/ARCHITECTURE.md §3.7) : octets réels écrits dans
//! `file.part` → fsync → entrée `Verified` ajoutée ici → fsync. Une entrée présente et valide
//! garantit donc que les octets du chunk sont durables. L'entrée conserve la preuve Merkle du
//! chunk jusqu'à la finalisation, ce qui permet de revérifier `file.part` sans rien d'autre que
//! la racine du manifeste.
//!
//! # Format (version 1, entiers big-endian)
//!
//! En-tête, 52 octets :
//!
//! | Offset | Taille | Champ |
//! |---|---:|---|
//! | 0 | 8 | magic ASCII `VQRXLOG1` |
//! | 8 | 1 | version = 1 |
//! | 9 | 3 | réservé = 0 |
//! | 12 | 4 | B, blocs par segment du magasin de symboles (figé par session) |
//! | 16 | 32 | manifest_id |
//! | 48 | 4 | CRC32C des octets 0..47 |
//!
//! Entrées : `len` (u32, longueur du corps, 1..=2048) | corps | CRC32C(len ‖ corps) (u32).
//!
//! | Corps | Contenu |
//! |---|---|
//! | 1 Verified | kind, 3 réservés, block u32, chunk_len u32, preuve (32·d octets) |
//! | 2 Revoked | kind, 3 réservés, block u32 : le chunk n'est plus considéré vérifié |
//! | 3 Finalized | kind, 3 réservés, SHA-256 du fichier (32 octets) |
//!
//! Relecture : la première entrée incomplète, de longueur aberrante, de CRC invalide ou
//! refusée par l'appelant marque la fin du journal ; le reste (queue déchirée) est tronqué.

use std::io::{self, BufReader, Seek, SeekFrom, Write};

use vq_wire::crc32c;

use crate::storage::{OpenMode, Storage, StorageFile, StorePath};
use crate::util::read_full;

pub(crate) const LOG_MAGIC: [u8; 8] = *b"VQRXLOG1";
pub(crate) const LOG_VERSION: u8 = 1;
pub(crate) const LOG_HEADER_LEN: usize = 52;
const MAX_BODY: usize = 2048;

const KIND_VERIFIED: u8 = 1;
const KIND_REVOKED: u8 = 2;
const KIND_FINALIZED: u8 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CommitEntry {
    Verified {
        block: u32,
        chunk_len: u32,
        proof: Vec<[u8; 32]>,
    },
    Revoked {
        block: u32,
    },
    Finalized {
        sha256: [u8; 32],
    },
}

impl CommitEntry {
    fn body(&self) -> Vec<u8> {
        let mut b = Vec::new();
        match self {
            CommitEntry::Verified {
                block,
                chunk_len,
                proof,
            } => {
                b.extend_from_slice(&[KIND_VERIFIED, 0, 0, 0]);
                b.extend_from_slice(&block.to_be_bytes());
                b.extend_from_slice(&chunk_len.to_be_bytes());
                for h in proof {
                    b.extend_from_slice(h);
                }
            }
            CommitEntry::Revoked { block } => {
                b.extend_from_slice(&[KIND_REVOKED, 0, 0, 0]);
                b.extend_from_slice(&block.to_be_bytes());
            }
            CommitEntry::Finalized { sha256 } => {
                b.extend_from_slice(&[KIND_FINALIZED, 0, 0, 0]);
                b.extend_from_slice(sha256);
            }
        }
        b
    }

    /// Entrée complète : longueur, corps, CRC.
    pub(crate) fn encode(&self) -> Vec<u8> {
        let body = self.body();
        // Corps borné par construction (preuve ≤ 32 empreintes) : la longueur tient en u32.
        let len = (body.len() as u32).to_be_bytes();
        let mut out = Vec::with_capacity(body.len() + 8);
        out.extend_from_slice(&len);
        out.extend_from_slice(&body);
        let crc = crc32c(&out);
        out.extend_from_slice(&crc.to_be_bytes());
        out
    }

    fn decode(body: &[u8]) -> Option<CommitEntry> {
        if body.len() < 4 || body[1..4] != [0, 0, 0] {
            return None;
        }
        let u32_at = |o: usize| -> Option<u32> {
            Some(u32::from_be_bytes(body.get(o..o + 4)?.try_into().ok()?))
        };
        match body[0] {
            KIND_VERIFIED => {
                let block = u32_at(4)?;
                let chunk_len = u32_at(8)?;
                let rest = body.get(12..)?;
                if rest.len() % 32 != 0 || rest.len() > 32 * 32 {
                    return None;
                }
                let proof = rest
                    .chunks_exact(32)
                    .map(|c| {
                        let mut h = [0u8; 32];
                        h.copy_from_slice(c);
                        h
                    })
                    .collect();
                Some(CommitEntry::Verified {
                    block,
                    chunk_len,
                    proof,
                })
            }
            KIND_REVOKED if body.len() == 8 => Some(CommitEntry::Revoked { block: u32_at(4)? }),
            KIND_FINALIZED if body.len() == 36 => {
                let mut sha256 = [0u8; 32];
                sha256.copy_from_slice(&body[4..36]);
                Some(CommitEntry::Finalized { sha256 })
            }
            _ => None,
        }
    }
}

fn header(group_blocks: u32, manifest_id: &[u8; 32]) -> [u8; LOG_HEADER_LEN] {
    let mut h = [0u8; LOG_HEADER_LEN];
    h[0..8].copy_from_slice(&LOG_MAGIC);
    h[8] = LOG_VERSION;
    h[12..16].copy_from_slice(&group_blocks.to_be_bytes());
    h[16..48].copy_from_slice(manifest_id);
    let crc = crc32c(&h[..48]);
    h[48..52].copy_from_slice(&crc.to_be_bytes());
    h
}

/// Bilan de la relecture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ReplayStats {
    pub entries: u64,
    pub truncated_bytes: u64,
}

pub(crate) struct CommitLog {
    file: Box<dyn StorageFile>,
    len: u64,
    group_blocks: u32,
}

impl CommitLog {
    /// Crée un journal vide (en-tête seul) et le rend durable.
    pub(crate) fn create(
        st: &mut dyn Storage,
        path: &StorePath,
        manifest_id: &[u8; 32],
        group_blocks: u32,
    ) -> io::Result<CommitLog> {
        let mut file = st.open(path, OpenMode::READ_WRITE_TRUNCATE)?;
        file.write_all(&header(group_blocks, manifest_id))?;
        file.sync_all()?;
        Ok(CommitLog {
            file,
            len: LOG_HEADER_LEN as u64,
            group_blocks,
        })
    }

    /// Ouvre et rejoue le journal. `visit` peut refuser une entrée (incohérente avec le
    /// manifeste) : elle est alors traitée comme le début d'une queue corrompue.
    ///
    /// Erreur `InvalidData` si l'en-tête est invalide ou appartient à un autre manifeste.
    pub(crate) fn open(
        st: &mut dyn Storage,
        path: &StorePath,
        manifest_id: &[u8; 32],
        visit: &mut dyn FnMut(CommitEntry) -> bool,
    ) -> io::Result<(CommitLog, ReplayStats)> {
        let mut file = st.open(path, OpenMode::READ_WRITE)?;
        let file_len = file.size()?;
        let mut stats = ReplayStats::default();
        let (group_blocks, valid_end) = {
            let mut reader = BufReader::with_capacity(256 * 1024, &mut *file);
            let mut h = [0u8; LOG_HEADER_LEN];
            if read_full(&mut reader, &mut h)? != LOG_HEADER_LEN {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "en-tête tronqué",
                ));
            }
            let group_blocks = u32::from_be_bytes([h[12], h[13], h[14], h[15]]);
            if h != header(group_blocks, manifest_id) || group_blocks == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "en-tête invalide",
                ));
            }
            let mut pos = LOG_HEADER_LEN as u64;
            let mut body = vec![0u8; MAX_BODY + 4];
            loop {
                let mut len_bytes = [0u8; 4];
                if read_full(&mut reader, &mut len_bytes)? != 4 {
                    break;
                }
                let len = u32::from_be_bytes(len_bytes) as usize;
                if len == 0 || len > MAX_BODY {
                    break;
                }
                let buf = &mut body[..len + 4];
                if read_full(&mut reader, buf)? != len + 4 {
                    break;
                }
                let mut crc_input = Vec::with_capacity(len + 4);
                crc_input.extend_from_slice(&len_bytes);
                crc_input.extend_from_slice(&buf[..len]);
                let stored =
                    u32::from_be_bytes([buf[len], buf[len + 1], buf[len + 2], buf[len + 3]]);
                if crc32c(&crc_input) != stored {
                    break;
                }
                let Some(entry) = CommitEntry::decode(&buf[..len]) else {
                    break;
                };
                if !visit(entry) {
                    break;
                }
                stats.entries += 1;
                pos += 8 + len as u64;
            }
            (group_blocks, pos)
        };
        if file_len > valid_end {
            file.set_len(valid_end)?;
            file.sync_all()?;
            stats.truncated_bytes = file_len - valid_end;
        }
        file.seek(SeekFrom::Start(valid_end))?;
        Ok((
            CommitLog {
                file,
                len: valid_end,
                group_blocks,
            },
            stats,
        ))
    }

    /// Ajoute des entrées (une seule écriture, sans fsync).
    pub(crate) fn append(&mut self, entries: &[CommitEntry]) -> io::Result<()> {
        let mut buf = Vec::new();
        for e in entries {
            buf.extend_from_slice(&e.encode());
        }
        self.file.seek(SeekFrom::Start(self.len))?;
        self.file.write_all(&buf)?;
        self.len += buf.len() as u64;
        Ok(())
    }

    /// Oublie les entrées ajoutées depuis que le journal faisait `len` octets : le prochain ajout
    /// les recouvre. Sert à une écriture abandonnée ; si le récepteur s'arrête avant, elles sont
    /// relues à l'ouverture (elles sont vraies : leurs octets ont été rendus durables d'abord).
    pub(crate) fn rewind(&mut self, len: u64) {
        self.len = self.len.min(len.max(LOG_HEADER_LEN as u64));
    }

    /// Relit les entrées valides du journal, dans l'ordre (réévaluation des preuves). Lecture
    /// seule par un descripteur dupliqué : `append` se repositionne avant chaque écriture.
    pub(crate) fn entries(&self, visit: &mut dyn FnMut(CommitEntry)) -> io::Result<()> {
        let mut f = self.file.try_clone()?;
        f.seek(SeekFrom::Start(LOG_HEADER_LEN as u64))?;
        let mut reader = BufReader::with_capacity(256 * 1024, f);
        let mut pos = LOG_HEADER_LEN as u64;
        let mut body = vec![0u8; MAX_BODY + 4];
        while pos < self.len {
            let mut len_bytes = [0u8; 4];
            if read_full(&mut reader, &mut len_bytes)? != 4 {
                break;
            }
            let len = u32::from_be_bytes(len_bytes) as usize;
            if len == 0 || len > MAX_BODY {
                break;
            }
            let buf = &mut body[..len + 4];
            if read_full(&mut reader, buf)? != len + 4 {
                break;
            }
            let mut crc_input = Vec::with_capacity(len + 4);
            crc_input.extend_from_slice(&len_bytes);
            crc_input.extend_from_slice(&buf[..len]);
            let stored = u32::from_be_bytes([buf[len], buf[len + 1], buf[len + 2], buf[len + 3]]);
            if crc32c(&crc_input) != stored {
                break;
            }
            let Some(entry) = CommitEntry::decode(&buf[..len]) else {
                break;
            };
            visit(entry);
            pos += 8 + len as u64;
        }
        Ok(())
    }

    pub(crate) fn sync(&mut self) -> io::Result<()> {
        self.file.sync_data()
    }

    pub(crate) fn len(&self) -> u64 {
        self.len
    }

    pub(crate) fn group_blocks(&self) -> u32 {
        self.group_blocks
    }
}

/// Taille d'une entrée `Verified` pour une profondeur d (tests de troncature).
pub fn verified_entry_len(depth: u32) -> u64 {
    8 + 12 + 32 * u64::from(depth)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::MemoryStorage;

    #[test]
    fn replay_truncates_torn_tail() {
        let mut st = MemoryStorage::new();
        let path = StorePath::root().join("commits.log");
        let id = [5u8; 32];
        let mut log = CommitLog::create(&mut st, &path, &id, 8).expect("création");
        let entries = vec![
            CommitEntry::Verified {
                block: 0,
                chunk_len: 10,
                proof: vec![[1; 32], [2; 32]],
            },
            CommitEntry::Revoked { block: 0 },
            CommitEntry::Finalized { sha256: [3; 32] },
        ];
        log.append(&entries).expect("ajout");
        log.sync().expect("fsync");
        let full = log.len();
        assert_eq!(full, 52 + verified_entry_len(2) + 16 + 44);
        drop(log);

        // Relecture complète.
        let mut seen = Vec::new();
        let (log, st2) = CommitLog::open(&mut st, &path, &id, &mut |e| {
            seen.push(e);
            true
        })
        .expect("ouverture");
        assert_eq!(seen, entries);
        assert_eq!(
            (st2.entries, st2.truncated_bytes, log.group_blocks()),
            (3, 0, 8)
        );
        drop(log);

        // Troncature au milieu de la troisième entrée.
        let mut bytes = st.read_file(&path).expect("journal");
        bytes.truncate((full - 5) as usize);
        st.write_file(&path, &bytes).expect("troncature");
        let mut n = 0;
        let (mut log, st2) = CommitLog::open(&mut st, &path, &id, &mut |_| {
            n += 1;
            true
        })
        .expect("ouverture");
        assert_eq!((n, st2.truncated_bytes), (2, 44 - 5));
        log.append(&[CommitEntry::Revoked { block: 1 }])
            .expect("ajout");
        drop(log);
        assert_eq!(
            st.read_file(&path).expect("lecture").len() as u64,
            full - 44 + 16
        );

        // Autre manifeste : refus.
        assert!(CommitLog::open(&mut st, &path, &[6; 32], &mut |_| true).is_err());
    }
}
