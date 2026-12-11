//! Test doubles, available with the `test-support` feature.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use super::files::{Files, Walk};
use super::score::ScoreId;

/// Files kept in memory. Paths of the computer are compared as given.
#[derive(Debug, Default, Clone)]
pub struct MemoryFiles {
    /// The computer's files.
    pub disk: BTreeMap<PathBuf, Vec<u8>>,
    /// Files or folders of the computer that cannot be read.
    pub locked: BTreeSet<PathBuf>,
    pub index: Option<String>,
    /// Makes reading the index fail.
    pub index_unreadable: bool,
    pub scores: BTreeMap<ScoreId, Vec<u8>>,
    /// Makes every write to the library fail.
    pub full: bool,
    /// How many times the index was written.
    pub index_writes: usize,
    /// The saved Annotations of each score.
    pub annotations: BTreeMap<ScoreId, String>,
    /// Makes reading Annotations fail.
    pub annotations_unreadable: bool,
}

impl MemoryFiles {
    pub fn add(&mut self, path: &str, content: &[u8]) {
        self.disk.insert(PathBuf::from(path), content.to_vec());
    }

    fn check_space(&self) -> io::Result<()> {
        if self.full {
            Err(io::Error::other("disk full"))
        } else {
            Ok(())
        }
    }
}

impl Files for MemoryFiles {
    fn is_folder(&self, path: &Path) -> bool {
        self.disk
            .keys()
            .chain(&self.locked)
            .any(|file| file != path && file.starts_with(path))
    }

    fn walk(&self, folder: &Path, found: &mut dyn FnMut(&Path)) -> Walk {
        let inside = |path: &&PathBuf| path.starts_with(folder) && path.as_path() != folder;
        let files: Vec<PathBuf> = self
            .disk
            .keys()
            .filter(inside)
            .filter(|path| !self.locked.iter().any(|locked| path.starts_with(locked)))
            .cloned()
            .collect();
        files.iter().for_each(|file| found(file));
        Walk {
            files,
            unreadable: self.locked.iter().filter(inside).count(),
        }
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        if self.locked.contains(path) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "access denied",
            ));
        }
        self.disk
            .get(path)
            .cloned()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "file not found"))
    }

    fn read_index(&self) -> io::Result<Option<String>> {
        if self.index_unreadable {
            return Err(io::Error::other("bad sector"));
        }
        Ok(self.index.clone())
    }

    fn write_index(&mut self, text: &str) -> io::Result<()> {
        self.check_space()?;
        self.index = Some(text.to_owned());
        self.index_writes += 1;
        Ok(())
    }

    fn write_score(&mut self, id: ScoreId, content: &[u8]) -> io::Result<()> {
        self.check_space()?;
        self.scores.insert(id, content.to_vec());
        Ok(())
    }

    fn remove_score(&mut self, id: ScoreId) -> io::Result<()> {
        self.scores
            .remove(&id)
            .map(drop)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "file not found"))
    }

    fn has_score(&self, id: ScoreId) -> bool {
        self.scores.contains_key(&id)
    }

    fn score_path(&self, id: ScoreId) -> PathBuf {
        PathBuf::from(format!("Library/{id}.pdf"))
    }

    fn read_annotations(&self, id: ScoreId) -> io::Result<Option<String>> {
        if self.annotations_unreadable {
            return Err(io::Error::other("bad sector"));
        }
        Ok(self.annotations.get(&id).cloned())
    }

    fn write_annotations(&mut self, id: ScoreId, text: &str) -> io::Result<()> {
        self.check_space()?;
        self.annotations.insert(id, text.to_owned());
        Ok(())
    }

    fn remove_annotations(&mut self, id: ScoreId) -> io::Result<()> {
        self.annotations.remove(&id);
        Ok(())
    }
}
