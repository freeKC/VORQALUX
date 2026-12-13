//! Stockage sur le système de fichiers (feature `fs`, active par défaut).
//!
//! Chaque opération du trait [`Storage`] est l'appel `std::fs` qu'employait le récepteur avant
//! l'abstraction (MIG-9c), sur le chemin `racine/composant/…` construit par ajouts successifs
//! comme l'étaient ses `Path::join`, avec les mêmes drapeaux d'ouverture : mêmes appels système,
//! dans le même ordre, mêmes fichiers octet pour octet.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::storage::{ListVisitor, OpenMode, Storage, StorageEntry, StorageFile, StorePath};

/// Stockage dans un répertoire racine du système de fichiers (celui de [`crate::Receiver::open`]).
#[derive(Debug, Clone)]
pub struct FsStorage {
    root: PathBuf,
}

impl FsStorage {
    /// Stockage enraciné en `root` ; rien n'est créé ni lu avant la première opération.
    pub fn new(root: impl Into<PathBuf>) -> FsStorage {
        FsStorage { root: root.into() }
    }

    /// Répertoire racine.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Chemin du système de fichiers de `p` : la racine suivie de ses composants.
    pub fn resolve(&self, p: &StorePath) -> PathBuf {
        let mut out = self.root.clone();
        for c in p.parts() {
            out.push(c);
        }
        out
    }
}

/// Entrée de `fs::read_dir` : nom lu une fois, métadonnées à la demande (`DirEntry::metadata`).
struct FsEntry {
    entry: fs::DirEntry,
    name: Option<String>,
}

impl StorageEntry for FsEntry {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn size(&mut self) -> io::Result<u64> {
        Ok(self.entry.metadata()?.len())
    }
}

impl Storage for FsStorage {
    fn create_dir_all(&mut self, dir: &StorePath) -> io::Result<()> {
        fs::create_dir_all(self.resolve(dir))
    }

    fn list(&mut self, dir: &StorePath, visit: &mut ListVisitor<'_>) -> io::Result<()> {
        for entry in fs::read_dir(self.resolve(dir))? {
            let entry = entry?;
            let name = entry.file_name().into_string().ok();
            visit(self, &mut FsEntry { entry, name })?;
        }
        Ok(())
    }

    fn open(&mut self, path: &StorePath, mode: OpenMode) -> io::Result<Box<dyn StorageFile>> {
        let file = OpenOptions::new()
            .read(mode.read)
            .write(mode.write)
            .append(mode.append)
            .create(mode.create)
            .truncate(mode.truncate)
            .open(self.resolve(path))?;
        Ok(Box::new(file))
    }

    fn exists(&self, path: &StorePath) -> bool {
        self.resolve(path).exists()
    }

    fn size(&self, path: &StorePath) -> io::Result<u64> {
        Ok(fs::metadata(self.resolve(path))?.len())
    }

    fn rename(&mut self, from: &StorePath, to: &StorePath) -> io::Result<()> {
        fs::rename(self.resolve(from), self.resolve(to))
    }

    fn remove_file(&mut self, path: &StorePath) -> io::Result<()> {
        fs::remove_file(self.resolve(path))
    }

    fn remove_dir_all(&mut self, dir: &StorePath) -> io::Result<()> {
        fs::remove_dir_all(self.resolve(dir))
    }

    /// Sous Unix, ouverture du répertoire puis `sync_all`. Sous Windows, std ne permet pas
    /// d'ouvrir un répertoire : NTFS journalise de toute façon les métadonnées, rien n'est fait.
    fn sync_dir(&mut self, dir: &StorePath) -> io::Result<()> {
        #[cfg(unix)]
        {
            File::open(self.resolve(dir))?.sync_all()?;
        }
        #[cfg(not(unix))]
        {
            let _ = dir;
        }
        Ok(())
    }

    fn locate(&self, path: &StorePath) -> Option<PathBuf> {
        Some(self.resolve(path))
    }
}

/// Un fichier du système de fichiers est un fichier de stockage : appels directs (les mêmes
/// `File::read`, `File::write`, `File::flush` et `File::seek` qu'avant l'abstraction).
impl StorageFile for File {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        Read::read(self, buf)
    }

    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        Write::write(self, buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Write::flush(self)
    }

    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        Seek::seek(self, pos)
    }

    fn size(&self) -> io::Result<u64> {
        Ok(self.metadata()?.len())
    }

    fn set_len(&self, size: u64) -> io::Result<()> {
        File::set_len(self, size)
    }

    fn sync_all(&self) -> io::Result<()> {
        File::sync_all(self)
    }

    fn sync_data(&self) -> io::Result<()> {
        File::sync_data(self)
    }

    fn try_clone(&self) -> io::Result<Box<dyn StorageFile>> {
        Ok(Box::new(File::try_clone(self)?))
    }
}
