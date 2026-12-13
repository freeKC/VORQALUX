//! Stockage du récepteur persistant (docs/product/SDK_ARCHITECTURE.md § 10.1, décision A5) :
//! fichiers nommés dans des répertoires logiques, opérations synchrones.
//!
//! Le récepteur n'accède à ses fichiers que par le trait [`Storage`] et les descripteurs
//! [`StorageFile`] qu'il rend. Implémentations fournies : [`crate::FsStorage`] (feature `fs`,
//! active par défaut : système de fichiers, chaque opération du trait est l'appel `std::fs`
//! qu'employait le récepteur avant l'abstraction, avec les mêmes options) et [`MemoryStorage`]
//! (mémoire : tests, hôte sans système de fichiers). Le format des fichiers (noms, segments,
//! journal, `file.part`) est un détail d'implémentation du récepteur, le même quelle que soit
//! l'implémentation.
//!
//! Durabilité : le récepteur ordonne lui-même ses écritures, ses `sync_data` et `sync_all`, ses
//! renommages et ses `sync_dir` (voir `commits.rs`, `store.rs` et `session.rs`). Une
//! implémentation doit rendre durable, au retour d'une synchronisation, tout ce qui l'a précédée
//! sur ce fichier (ou ce répertoire), et un renommage doit être atomique : la cible désigne
//! l'ancien contenu ou le nouveau, jamais un mélange.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Chemin logique dans un stockage : suite de noms (répertoires puis fichier), relative à la
/// racine du stockage. Chaque composant est un nom simple, sans séparateur.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StorePath {
    parts: Vec<String>,
}

impl StorePath {
    /// Racine du stockage.
    pub fn root() -> StorePath {
        StorePath::default()
    }

    /// Chemin `self/name` ; `name` est un seul composant.
    pub fn join(&self, name: &str) -> StorePath {
        let mut parts = Vec::with_capacity(self.parts.len() + 1);
        parts.extend(self.parts.iter().cloned());
        parts.push(name.to_owned());
        StorePath { parts }
    }

    /// Composants, de la racine vers la feuille.
    pub fn parts(&self) -> &[String] {
        &self.parts
    }

    /// Dernier composant (nom du fichier ou du répertoire), sauf pour la racine.
    pub fn name(&self) -> Option<&str> {
        self.parts.last().map(String::as_str)
    }

    /// Répertoire parent, sauf pour la racine.
    pub fn parent(&self) -> Option<StorePath> {
        let (_, head) = self.parts.split_last()?;
        Some(StorePath {
            parts: head.to_vec(),
        })
    }

    /// Vrai pour la racine du stockage.
    pub fn is_root(&self) -> bool {
        self.parts.is_empty()
    }

    /// Chemin relatif de mêmes composants (séparateur de la plateforme), pour l'affichage d'un
    /// emplacement qui n'a pas d'équivalent dans le système de fichiers.
    pub fn to_path_buf(&self) -> PathBuf {
        let mut p = PathBuf::new();
        for c in &self.parts {
            p.push(c);
        }
        p
    }
}

impl fmt::Display for StorePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.parts.join("/"))
    }
}

/// Mode d'ouverture d'un fichier : mêmes drapeaux que [`std::fs::OpenOptions`], transmis tels
/// quels par [`crate::FsStorage`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct OpenMode {
    pub read: bool,
    pub write: bool,
    pub append: bool,
    pub create: bool,
    pub truncate: bool,
}

impl OpenMode {
    /// Lecture seule d'un fichier existant (`File::open`).
    pub const READ: OpenMode = OpenMode {
        read: true,
        write: false,
        append: false,
        create: false,
        truncate: false,
    };
    /// Écriture seule d'un fichier existant.
    pub const WRITE: OpenMode = OpenMode {
        read: false,
        write: true,
        append: false,
        create: false,
        truncate: false,
    };
    /// Lecture et écriture d'un fichier existant.
    pub const READ_WRITE: OpenMode = OpenMode {
        read: true,
        write: true,
        append: false,
        create: false,
        truncate: false,
    };
    /// Écriture seule, fichier créé ou vidé (`File::create`).
    pub const CREATE: OpenMode = OpenMode {
        read: false,
        write: true,
        append: false,
        create: true,
        truncate: true,
    };
    /// Lecture et écriture, fichier créé s'il manque, jamais vidé.
    pub const READ_WRITE_CREATE: OpenMode = OpenMode {
        read: true,
        write: true,
        append: false,
        create: true,
        truncate: false,
    };
    /// Lecture et écriture, fichier créé ou vidé.
    pub const READ_WRITE_TRUNCATE: OpenMode = OpenMode {
        read: true,
        write: true,
        append: false,
        create: true,
        truncate: true,
    };
    /// Ajout en fin de fichier, fichier créé s'il manque.
    pub const APPEND_CREATE: OpenMode = OpenMode {
        read: false,
        write: false,
        append: true,
        create: true,
        truncate: false,
    };

    fn writable(&self) -> bool {
        self.write || self.append
    }
}

/// Fichier ouvert d'un stockage : lecture, écriture et positionnement comme un
/// [`std::fs::File`], plus taille, dimensionnement et synchronisation.
///
/// `dyn StorageFile` implémente [`Read`], [`Write`] et [`Seek`] par ses seules méthodes `read`,
/// `write`, `flush` et `seek` : les autres méthodes de ces traits (lectures et écritures
/// vectorielles…) gardent leur forme par défaut, qui les appelle. Un descripteur n'expose donc
/// au récepteur que les opérations de l'inventaire (SDK_ARCHITECTURE.md § 10.1).
pub trait StorageFile: Send {
    /// Lit à la position courante (contrat de [`Read::read`]).
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize>;

    /// Écrit à la position courante, ou en fin de fichier en mode ajout (contrat de
    /// [`Write::write`]).
    fn write(&mut self, buf: &[u8]) -> io::Result<usize>;

    /// Vide les tampons propres au descripteur, sans synchronisation (contrat de
    /// [`Write::flush`]).
    fn flush(&mut self) -> io::Result<()>;

    /// Change la position courante (contrat de [`Seek::seek`]).
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64>;

    /// Taille actuelle en octets.
    fn size(&self) -> io::Result<u64>;

    /// Fixe la taille (troncature, ou extension par des zéros).
    fn set_len(&self, size: u64) -> io::Result<()>;

    /// Rend durables le contenu et les métadonnées du fichier.
    fn sync_all(&self) -> io::Result<()>;

    /// Rend durable le contenu du fichier (les métadonnées nécessaires à sa relecture comprises).
    fn sync_data(&self) -> io::Result<()>;

    /// Second descripteur du même fichier, de position partagée avec celui-ci (comme
    /// `File::try_clone`).
    fn try_clone(&self) -> io::Result<Box<dyn StorageFile>>;
}

impl Read for dyn StorageFile + '_ {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        StorageFile::read(self, buf)
    }
}

impl Write for dyn StorageFile + '_ {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        StorageFile::write(self, buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        StorageFile::flush(self)
    }
}

impl Seek for dyn StorageFile + '_ {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        StorageFile::seek(self, pos)
    }
}

/// Entrée d'un répertoire, présentée au visiteur de [`Storage::list`].
pub trait StorageEntry {
    /// Nom de l'entrée, s'il est représentable en UTF-8 (sinon le récepteur l'ignore).
    fn name(&self) -> Option<&str>;

    /// Taille en octets de l'entrée, lue à la demande.
    fn size(&mut self) -> io::Result<u64>;
}

/// Visiteur de [`Storage::list`] : reçoit le stockage lui-même (pour agir pendant le parcours,
/// par exemple supprimer l'entrée ou lire un fichier qu'elle contient) et l'entrée.
pub type ListVisitor<'a> =
    dyn FnMut(&mut dyn Storage, &mut dyn StorageEntry) -> io::Result<()> + 'a;

/// Stockage synchrone du récepteur persistant : fichiers nommés dans des répertoires logiques.
///
/// Les erreurs suivent les conventions de `std::io` (en particulier `NotFound` pour un fichier
/// ou un répertoire absent, `StorageFull` pour un espace épuisé : le récepteur passe alors en
/// LOW_STORAGE au lieu de suspendre la session).
pub trait Storage: Send {
    /// Crée le répertoire `dir` et ses parents manquants.
    fn create_dir_all(&mut self, dir: &StorePath) -> io::Result<()>;

    /// Parcourt les entrées (fichiers et répertoires) de `dir`, dans un ordre quelconque ; une
    /// erreur du visiteur interrompt le parcours et est rendue telle quelle.
    fn list(&mut self, dir: &StorePath, visit: &mut ListVisitor<'_>) -> io::Result<()>;

    /// Ouvre le fichier `path` selon `mode`.
    fn open(&mut self, path: &StorePath, mode: OpenMode) -> io::Result<Box<dyn StorageFile>>;

    /// Vrai si `path` désigne un fichier ou un répertoire existant.
    fn exists(&self, path: &StorePath) -> bool;

    /// Taille du fichier `path` en octets.
    fn size(&self, path: &StorePath) -> io::Result<u64>;

    /// Renomme le fichier `from` en `to`, atomiquement, en remplaçant `to` s'il existe.
    fn rename(&mut self, from: &StorePath, to: &StorePath) -> io::Result<()>;

    /// Supprime le fichier `path`.
    fn remove_file(&mut self, path: &StorePath) -> io::Result<()>;

    /// Supprime le répertoire `dir` et tout son contenu.
    fn remove_dir_all(&mut self, dir: &StorePath) -> io::Result<()>;

    /// Rend durables les créations, suppressions et renommages faits dans `dir`.
    fn sync_dir(&mut self, dir: &StorePath) -> io::Result<()>;

    /// Emplacement de `path` dans le système de fichiers de l'hôte, s'il en a un (affichage,
    /// export par l'application) ; `None` par défaut.
    fn locate(&self, path: &StorePath) -> Option<PathBuf> {
        let _ = path;
        None
    }
}

// ---------------------------------------------------------------------------------------------
// Stockage en mémoire

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn not_found(path: &StorePath) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("{path} : absent"))
}

type Node = Arc<Mutex<Vec<u8>>>;

#[derive(Default)]
struct Tree {
    /// Répertoires existants, hors racine (toujours présente).
    dirs: BTreeSet<StorePath>,
    files: BTreeMap<StorePath, Node>,
}

impl Tree {
    fn is_dir(&self, p: &StorePath) -> bool {
        p.is_root() || self.dirs.contains(p)
    }

    fn parent_is_dir(&self, p: &StorePath) -> bool {
        p.parent().is_some_and(|d| self.is_dir(&d))
    }
}

/// Stockage en mémoire, pour les tests et pour un hôte sans système de fichiers (le Web avant
/// une liaison OPFS, par exemple). Ses clones partagent le même contenu : l'hôte garde un clone
/// et retrouve ses sessions en donnant un autre clone à un nouveau récepteur (reprise après
/// fermeture). Sémantique d'un système de fichiers POSIX : ajout en fin de fichier, renommage
/// atomique qui remplace la cible, descripteurs encore valides après suppression ou
/// renommage ; les synchronisations n'ont pas d'effet (rien n'est perdu tant que l'objet vit,
/// tout l'est avec lui).
#[derive(Clone, Default)]
pub struct MemoryStorage {
    tree: Arc<Mutex<Tree>>,
}

impl MemoryStorage {
    /// Stockage vide (seule la racine existe).
    pub fn new() -> MemoryStorage {
        MemoryStorage::default()
    }

    /// Chemins de tous les fichiers, dans l'ordre des composants.
    pub fn files(&self) -> Vec<StorePath> {
        lock(&self.tree).files.keys().cloned().collect()
    }

    /// Copie du contenu du fichier `path`, s'il existe.
    pub fn read_file(&self, path: &StorePath) -> Option<Vec<u8>> {
        let node = lock(&self.tree).files.get(path).cloned()?;
        let data = lock(&node).clone();
        Some(data)
    }

    /// Remplace (ou crée) le contenu du fichier `path` ; ses répertoires parents sont créés.
    /// Les descripteurs déjà ouverts sur ce fichier voient le nouveau contenu.
    pub fn write_file(&self, path: &StorePath, bytes: &[u8]) -> io::Result<()> {
        let mut t = lock(&self.tree);
        if path.is_root() || t.dirs.contains(path) {
            return Err(io::Error::other(format!("{path} : répertoire")));
        }
        let mut dir = path.parent().unwrap_or_default();
        while !dir.is_root() {
            if t.files.contains_key(&dir) {
                return Err(io::Error::other(format!("{dir} : fichier")));
            }
            t.dirs.insert(dir.clone());
            dir = dir.parent().unwrap_or_default();
        }
        match t.files.get(path) {
            Some(node) => *lock(node) = bytes.to_vec(),
            None => {
                t.files
                    .insert(path.clone(), Arc::new(Mutex::new(bytes.to_vec())));
            }
        }
        Ok(())
    }

    /// Octets de tous les fichiers.
    pub fn total_bytes(&self) -> u64 {
        lock(&self.tree)
            .files
            .values()
            .map(|n| lock(n).len() as u64)
            .sum()
    }
}

impl fmt::Debug for MemoryStorage {
    // Le contenu peut peser des centaines de mégaoctets : on n'affiche que sa taille.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MemoryStorage")
            .field("files", &lock(&self.tree).files.len())
            .field("bytes", &self.total_bytes())
            .finish_non_exhaustive()
    }
}

struct MemEntry {
    name: String,
    size: u64,
}

impl StorageEntry for MemEntry {
    fn name(&self) -> Option<&str> {
        Some(&self.name)
    }

    fn size(&mut self) -> io::Result<u64> {
        Ok(self.size)
    }
}

impl Storage for MemoryStorage {
    fn create_dir_all(&mut self, dir: &StorePath) -> io::Result<()> {
        let mut t = lock(&self.tree);
        let mut cur = dir.clone();
        let mut missing = Vec::new();
        while !cur.is_root() && !t.dirs.contains(&cur) {
            if t.files.contains_key(&cur) {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!("{cur} : fichier"),
                ));
            }
            missing.push(cur.clone());
            cur = cur.parent().unwrap_or_default();
        }
        t.dirs.extend(missing);
        Ok(())
    }

    fn list(&mut self, dir: &StorePath, visit: &mut ListVisitor<'_>) -> io::Result<()> {
        // Instantané des entrées, verrou relâché avant les visites (le visiteur peut agir sur
        // le stockage).
        let entries: Vec<MemEntry> = {
            let t = lock(&self.tree);
            if !t.is_dir(dir) {
                return Err(not_found(dir));
            }
            let child = |p: &StorePath| {
                (p.parts.len() == dir.parts.len() + 1 && p.parts.starts_with(&dir.parts))
                    .then(|| p.name().map(str::to_owned))
                    .flatten()
            };
            let mut v: Vec<MemEntry> = t
                .dirs
                .iter()
                .filter_map(|p| child(p).map(|name| MemEntry { name, size: 0 }))
                .collect();
            v.extend(t.files.iter().filter_map(|(p, n)| {
                child(p).map(|name| MemEntry {
                    name,
                    size: lock(n).len() as u64,
                })
            }));
            v.sort_by(|a, b| a.name.cmp(&b.name));
            v
        };
        for mut e in entries {
            visit(self, &mut e)?;
        }
        Ok(())
    }

    fn open(&mut self, path: &StorePath, mode: OpenMode) -> io::Result<Box<dyn StorageFile>> {
        if mode.create && !mode.writable() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "création sans droit d'écriture",
            ));
        }
        let mut t = lock(&self.tree);
        if t.is_dir(path) {
            return Err(io::Error::other(format!("{path} : répertoire")));
        }
        let node = match t.files.get(path) {
            Some(node) => {
                if mode.truncate {
                    if !mode.write {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidInput,
                            "troncature sans droit d'écriture",
                        ));
                    }
                    lock(node).clear();
                }
                node.clone()
            }
            None => {
                if !mode.create || !t.parent_is_dir(path) {
                    return Err(not_found(path));
                }
                let node: Node = Arc::new(Mutex::new(Vec::new()));
                t.files.insert(path.clone(), node.clone());
                node
            }
        };
        Ok(Box::new(MemFile {
            node,
            pos: Arc::new(Mutex::new(0)),
            mode,
        }))
    }

    fn exists(&self, path: &StorePath) -> bool {
        let t = lock(&self.tree);
        t.is_dir(path) || t.files.contains_key(path)
    }

    fn size(&self, path: &StorePath) -> io::Result<u64> {
        let t = lock(&self.tree);
        match t.files.get(path) {
            Some(n) => Ok(lock(n).len() as u64),
            None if t.is_dir(path) => Ok(0),
            None => Err(not_found(path)),
        }
    }

    fn rename(&mut self, from: &StorePath, to: &StorePath) -> io::Result<()> {
        let mut t = lock(&self.tree);
        if !t.files.contains_key(from) {
            return Err(not_found(from));
        }
        if t.is_dir(to) {
            return Err(io::Error::other(format!("{to} : répertoire")));
        }
        if !t.parent_is_dir(to) {
            return Err(not_found(to));
        }
        if let Some(node) = t.files.remove(from) {
            t.files.insert(to.clone(), node);
        }
        Ok(())
    }

    fn remove_file(&mut self, path: &StorePath) -> io::Result<()> {
        match lock(&self.tree).files.remove(path) {
            Some(_) => Ok(()),
            None => Err(not_found(path)),
        }
    }

    fn remove_dir_all(&mut self, dir: &StorePath) -> io::Result<()> {
        let mut t = lock(&self.tree);
        if !t.is_dir(dir) {
            return Err(not_found(dir));
        }
        t.files.retain(|p, _| !p.parts.starts_with(&dir.parts));
        t.dirs.retain(|p| !p.parts.starts_with(&dir.parts));
        Ok(())
    }

    fn sync_dir(&mut self, dir: &StorePath) -> io::Result<()> {
        if lock(&self.tree).is_dir(dir) {
            Ok(())
        } else {
            Err(not_found(dir))
        }
    }
}

/// Descripteur d'un fichier en mémoire ; ses clones partagent le contenu et la position.
struct MemFile {
    node: Node,
    pos: Arc<Mutex<u64>>,
    mode: OpenMode,
}

fn denied(what: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!("{what} non permise par le mode d'ouverture"),
    )
}

fn to_usize(v: u64) -> io::Result<usize> {
    usize::try_from(v).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "position"))
}

impl StorageFile for MemFile {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if !self.mode.read {
            return Err(denied("lecture"));
        }
        let data = lock(&self.node);
        let mut pos = lock(&self.pos);
        let start = to_usize(*pos)?.min(data.len());
        let n = buf.len().min(data.len() - start);
        buf[..n].copy_from_slice(&data[start..start + n]);
        *pos += n as u64;
        Ok(n)
    }

    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if !self.mode.writable() {
            return Err(denied("écriture"));
        }
        let mut data = lock(&self.node);
        let mut pos = lock(&self.pos);
        let start = if self.mode.append {
            data.len()
        } else {
            to_usize(*pos)?
        };
        let end = start
            .checked_add(buf.len())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "position"))?;
        if data.len() < end {
            data.resize(end, 0);
        }
        data[start..end].copy_from_slice(buf);
        *pos = end as u64;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }

    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let len = lock(&self.node).len() as u64;
        let mut pos = lock(&self.pos);
        let target = match from {
            SeekFrom::Start(o) => Some(o),
            SeekFrom::End(d) => len.checked_add_signed(d),
            SeekFrom::Current(d) => pos.checked_add_signed(d),
        };
        let Some(target) = target else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "position négative",
            ));
        };
        *pos = target;
        Ok(target)
    }

    fn size(&self) -> io::Result<u64> {
        Ok(lock(&self.node).len() as u64)
    }

    fn set_len(&self, size: u64) -> io::Result<()> {
        if !self.mode.writable() {
            return Err(denied("modification de taille"));
        }
        lock(&self.node).resize(to_usize(size)?, 0);
        Ok(())
    }

    fn sync_all(&self) -> io::Result<()> {
        Ok(())
    }

    fn sync_data(&self) -> io::Result<()> {
        Ok(())
    }

    fn try_clone(&self) -> io::Result<Box<dyn StorageFile>> {
        Ok(Box::new(MemFile {
            node: self.node.clone(),
            pos: self.pos.clone(),
            mode: self.mode,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> StorePath {
        s.split('/')
            .filter(|c| !c.is_empty())
            .fold(StorePath::root(), |acc, c| acc.join(c))
    }

    #[test]
    fn store_path_basics() {
        let a = StorePath::root().join("sessions").join("ab");
        assert_eq!(a.to_string(), "sessions/ab");
        assert_eq!(a.name(), Some("ab"));
        assert_eq!(a.parent(), Some(StorePath::root().join("sessions")));
        assert!(StorePath::root().is_root());
        assert_eq!(StorePath::root().parent(), None);
        assert_eq!(a.to_path_buf(), std::path::Path::new("sessions").join("ab"));
    }

    #[test]
    fn memory_files_append_rename_remove() {
        let mut m = MemoryStorage::new();
        assert!(
            m.open(&p("d/f"), OpenMode::CREATE).is_err(),
            "parent absent"
        );
        m.create_dir_all(&p("d/e")).expect("répertoires");
        assert!(m.exists(&p("d")) && m.exists(&p("d/e")));
        let mut f = m.open(&p("d/f"), OpenMode::READ_WRITE_TRUNCATE).expect("f");
        f.write_all(b"abcdef").expect("écriture");
        f.seek(SeekFrom::Start(2)).expect("seek");
        let mut b = [0u8; 3];
        f.read_exact(&mut b).expect("lecture");
        assert_eq!(&b, b"cde");
        let mut a = m.open(&p("d/f"), OpenMode::APPEND_CREATE).expect("ajout");
        a.write_all(b"gh").expect("ajout");
        assert_eq!(m.size(&p("d/f")).expect("taille"), 8);
        f.set_len(3).expect("troncature");
        assert_eq!(m.read_file(&p("d/f")).expect("contenu"), b"abc");
        // Renommage atomique remplaçant la cible ; le descripteur suit le fichier.
        m.write_file(&p("d/g"), b"ancien").expect("g");
        m.rename(&p("d/f"), &p("d/g")).expect("renommage");
        assert!(!m.exists(&p("d/f")));
        // Position 5 (lecture de 3 octets depuis 2) au-delà de la fin : comblée de zéros.
        f.write_all(b"Z").expect("écriture après renommage");
        assert_eq!(m.read_file(&p("d/g")).expect("g"), b"abc\0\0Z");
        assert_eq!(f.seek(SeekFrom::End(-1)).expect("seek"), 5);
        // Clone partagé : même contenu.
        let clone = m.clone();
        assert_eq!(clone.files(), vec![p("d/g")]);
        let mut names = Vec::new();
        m.list(&p("d"), &mut |_, e| {
            names.push(e.name().map(str::to_owned));
            Ok(())
        })
        .expect("liste");
        assert_eq!(names, vec![Some("e".to_owned()), Some("g".to_owned())]);
        m.remove_file(&p("d/g")).expect("suppression");
        assert_eq!(
            m.remove_file(&p("d/g")).map_err(|e| e.kind()),
            Err(io::ErrorKind::NotFound)
        );
        m.remove_dir_all(&p("d")).expect("arborescence");
        assert!(!m.exists(&p("d/e")));
        assert_eq!(
            m.open(&p("x"), OpenMode::READ_WRITE)
                .map(|_| ())
                .map_err(|e| e.kind()),
            Err(io::ErrorKind::NotFound)
        );
    }

    #[test]
    fn memory_list_lets_the_visitor_act() {
        let mut m = MemoryStorage::new();
        m.write_file(&p("s/a.tmp"), b"x").expect("a");
        m.write_file(&p("s/b.seg"), b"yy").expect("b");
        let mut sizes = Vec::new();
        m.list(&p("s"), &mut |st, e| {
            let name = e.name().unwrap_or_default().to_owned();
            if name.ends_with(".tmp") {
                st.remove_file(&p("s").join(&name))?;
            } else {
                sizes.push((name, e.size()?));
            }
            Ok(())
        })
        .expect("liste");
        assert_eq!(sizes, vec![("b.seg".to_owned(), 2)]);
        assert_eq!(m.files(), vec![p("s/b.seg")]);
    }
}
