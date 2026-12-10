//! Magasin du récepteur : exclusivité d'ouverture, liste des sessions persistées (lecture
//! seule), suppression d'une session.
//!
//! La liste lit `sessions/<manifest_id>/manifest.bin` (SHA-256 égal au nom du répertoire,
//! parseur strict de vq-wire) et rejoue `commits.log` en lecture seule (format v1 documenté
//! dans vq-rx : en-tête de 52 octets, entrées `len | corps | CRC32C`, arrêt à la première
//! entrée invalide) sans rien tronquer ni réécrire. Le test d'intégration
//! `session_list_matches_receiver` vérifie l'accord avec le récepteur lui-même.

use std::collections::HashSet;
use std::fs;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use serde::Serialize;
use sha2::{Digest, Sha256};
use vq_wire::{crc32c, ManifestV1};

use super::error::FfiError;
use super::util::{hex, lock, parse_hex32};

/// Magasins ouverts par un handle vivant (chemins canoniques).
static OPEN_STORES: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Réservation exclusive d'un magasin ; libérée à la destruction.
#[derive(Debug)]
pub struct StoreLease {
    path: PathBuf,
}

impl StoreLease {
    /// Crée le répertoire si besoin et le réserve ; refuse s'il est déjà ouvert (deux
    /// récepteurs sur un même magasin se corrompraient mutuellement).
    pub fn acquire(store: &Path) -> Result<StoreLease, FfiError> {
        fs::create_dir_all(store).map_err(|e| FfiError::io("création du magasin", e))?;
        let path = fs::canonicalize(store).map_err(|e| FfiError::io("chemin du magasin", e))?;
        let mut open = lock(&OPEN_STORES);
        if open.contains(&path) {
            return Err(FfiError::StoreInUse(path));
        }
        open.push(path.clone());
        Ok(StoreLease { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for StoreLease {
    fn drop(&mut self) {
        let mut open = lock(&OPEN_STORES);
        if let Some(i) = open.iter().position(|p| p == &self.path) {
            open.swap_remove(i);
        }
    }
}

/// Vrai si un handle vivant a ouvert ce magasin.
pub fn is_open(store: &Path) -> bool {
    let Ok(path) = fs::canonicalize(store) else {
        return false;
    };
    lock(&OPEN_STORES).contains(&path)
}

/// Résumé d'une session persistée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionSummary {
    pub manifest_id: String,
    /// Nom assaini (celui du fichier final).
    pub safe_name: String,
    pub file_size: u64,
    pub chunk_count: u32,
    pub verified_chunks: u32,
    /// Somme exacte des longueurs des chunks vérifiés.
    pub verified_bytes: u64,
    /// Fichier final publié (entrée `Finalized` du journal et fichier présent).
    pub finalized: bool,
    pub final_path: Option<String>,
    /// Dernière écriture du journal des commits (ms depuis l'époque Unix), si disponible.
    pub last_modified_unix_ms: Option<u64>,
    /// Octets occupés par le répertoire de session.
    pub disk_bytes: u64,
    /// Journal illisible (en-tête invalide) : progression inconnue, reprise à vérifier.
    pub journal_unreadable: bool,
}

/// Liste des sessions persistées (ordre des manifest_id). Magasin absent → liste vide.
pub fn list_sessions(store: &Path) -> Result<Vec<SessionSummary>, FfiError> {
    let dir = store.join("sessions");
    let entries = match fs::read_dir(&dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(FfiError::io("lecture de sessions/", e)),
    };
    let mut out = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| FfiError::io("lecture de sessions/", e))?;
        let Some(id) = entry.file_name().to_str().and_then(parse_hex32) else {
            continue;
        };
        if let Some(s) = summarize(&entry.path(), &id) {
            out.push(s);
        }
    }
    out.sort_by(|a, b| a.manifest_id.cmp(&b.manifest_id));
    Ok(out)
}

/// Supprime `sessions/<manifest_id>` (fichier final compris). Refusé si un handle a ouvert le
/// magasin. Retourne `false` si la session n'existait pas.
pub fn delete_session(store: &Path, manifest_id_hex: &str) -> Result<bool, FfiError> {
    let id = parse_hex32(manifest_id_hex).ok_or_else(|| {
        FfiError::InvalidArgument("manifest_id : 64 chiffres hexadécimaux attendus".into())
    })?;
    if is_open(store) {
        return Err(FfiError::StoreInUse(store.to_path_buf()));
    }
    // Nom reconstruit depuis les octets : jamais un chemin fourni par l'appelant.
    let dir = store.join("sessions").join(hex(&id));
    match fs::symlink_metadata(&dir) {
        Ok(m) if m.is_dir() => {
            fs::remove_dir_all(&dir).map_err(|e| FfiError::io("suppression de la session", e))?;
            Ok(true)
        }
        Ok(_) => Err(FfiError::InvalidState(
            "l'entrée de session n'est pas un répertoire".into(),
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(FfiError::io("accès à la session", e)),
    }
}

fn read_manifest(dir: &Path, id: &[u8; 32]) -> Option<ManifestV1> {
    let mut f = fs::File::open(dir.join("manifest.bin")).ok()?;
    let mut bytes = [0u8; 256];
    f.read_exact(&mut bytes).ok()?;
    let mut extra = [0u8; 1];
    if f.read(&mut extra).ok()? != 0 {
        return None;
    }
    let digest: [u8; 32] = Sha256::digest(bytes).into();
    if &digest != id {
        return None;
    }
    ManifestV1::parse(&bytes).ok()
}

fn summarize(dir: &Path, id: &[u8; 32]) -> Option<SessionSummary> {
    let manifest = read_manifest(dir, id)?;
    let log_path = dir.join("commits.log");
    let safe_name = vq_content::sanitize_name(&manifest.name);
    let final_path = dir.join("final").join(&safe_name);
    let data_len = fs::metadata(dir.join("file.part"))
        .or_else(|_| fs::metadata(&final_path))
        .map(|m| m.len())
        .unwrap_or(0);
    let replay = replay_commits(&log_path, id, &manifest, data_len);
    let (verified_chunks, verified_bytes, finalized_entry, unreadable) = match &replay {
        Some(r) => (r.verified_chunks, r.verified_bytes, r.finalized, false),
        None => (0, 0, false, true),
    };
    let final_ok = finalized_entry
        && fs::metadata(&final_path).is_ok_and(|m| m.is_file() && m.len() == manifest.file_size);
    Some(SessionSummary {
        manifest_id: hex(id),
        safe_name,
        file_size: manifest.file_size,
        chunk_count: manifest.chunk_count,
        verified_chunks,
        verified_bytes,
        finalized: final_ok,
        final_path: final_ok.then(|| final_path.to_string_lossy().into_owned()),
        last_modified_unix_ms: fs::metadata(&log_path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .and_then(|d| u64::try_from(d.as_millis()).ok()),
        disk_bytes: dir_bytes(dir, 3),
        journal_unreadable: unreadable,
    })
}

/// Taille cumulée des fichiers (profondeur bornée, liens non suivis).
fn dir_bytes(dir: &Path, depth: u32) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut total = 0u64;
    for e in entries.flatten() {
        let Ok(m) = e.metadata() else { continue };
        if m.is_file() {
            total = total.saturating_add(m.len());
        } else if m.is_dir() && depth > 0 {
            total = total.saturating_add(dir_bytes(&e.path(), depth - 1));
        }
    }
    total
}

struct Replay {
    verified_chunks: u32,
    verified_bytes: u64,
    finalized: bool,
}

const LOG_HEADER_LEN: usize = 52;
const MAX_BODY: usize = 2048;

/// Relecture du journal v1, sans écriture. `None` si l'en-tête est absent ou invalide.
/// `data_len` : longueur du fichier de données (file.part, ou fichier final publié).
fn replay_commits(path: &Path, id: &[u8; 32], m: &ManifestV1, data_len: u64) -> Option<Replay> {
    let file = fs::File::open(path).ok()?;
    let mut r = BufReader::with_capacity(64 * 1024, file);
    let mut h = [0u8; LOG_HEADER_LEN];
    r.read_exact(&mut h).ok()?;
    let group_blocks = u32::from_be_bytes([h[12], h[13], h[14], h[15]]);
    let header_ok = &h[0..8] == b"VQRXLOG1"
        && h[8] == 1
        && h[9..12] == [0, 0, 0]
        && &h[16..48] == id
        && u32::from_be_bytes([h[48], h[49], h[50], h[51]]) == crc32c(&h[..48])
        && group_blocks > 0;
    if !header_ok {
        return None;
    }
    let mut verified: HashSet<u32> = HashSet::new();
    let mut finalized = false;
    let mut buf = vec![0u8; 4 + MAX_BODY + 4];
    loop {
        if r.read_exact(&mut buf[..4]).is_err() {
            break;
        }
        let len = u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
        if len == 0 || len > MAX_BODY {
            break;
        }
        if r.read_exact(&mut buf[4..8 + len]).is_err() {
            break;
        }
        let stored = u32::from_be_bytes([buf[4 + len], buf[5 + len], buf[6 + len], buf[7 + len]]);
        if crc32c(&buf[..4 + len]) != stored {
            break;
        }
        let body = &buf[4..4 + len];
        if body.len() < 4 || body[1..4] != [0, 0, 0] {
            break;
        }
        let block =
            || -> Option<u32> { Some(u32::from_be_bytes(body.get(4..8)?.try_into().ok()?)) };
        match body[0] {
            1 => {
                let (Some(b), Some(cl)) = (
                    block(),
                    body.get(8..12)
                        .and_then(|s| s.try_into().ok())
                        .map(u32::from_be_bytes),
                ) else {
                    break;
                };
                // Mêmes contrôles que vq-rx : entrée incohérente avec le manifeste = fin du
                // journal ; octets absents du fichier de données = chunk non vérifié.
                let depth = m.merkle_depth() as usize;
                if b >= m.chunk_count
                    || m.chunk_len(b) != Some(cl)
                    || (len - 12) % 32 != 0
                    || (len - 12) / 32 != depth
                {
                    break;
                }
                let end = u64::from(b)
                    .checked_mul(u64::from(ManifestV1::CHUNK_SIZE))
                    .and_then(|o| o.checked_add(u64::from(cl)));
                if end.is_some_and(|e| e <= data_len) {
                    verified.insert(b);
                } else {
                    verified.remove(&b);
                }
            }
            2 if len == 8 => {
                let Some(b) = block() else { break };
                if b >= m.chunk_count {
                    break;
                }
                verified.remove(&b);
            }
            3 if len == 36 => {
                if body[4..36] != m.file_sha256 {
                    break;
                }
                finalized = true;
            }
            _ => break,
        }
    }
    // Un `Finalized` sans tous les chunks vérifiés est incohérent : ignoré (comme vq-rx).
    let finalized = finalized && verified.len() as u64 == u64::from(m.chunk_count);
    let verified_bytes = verified
        .iter()
        .filter_map(|&b| m.chunk_len(b))
        .map(u64::from)
        .sum();
    Some(Replay {
        verified_chunks: verified.len() as u32,
        verified_bytes,
        finalized,
    })
}
