//! The library's access to files: the computer's, and its own folder.

use std::io;
use std::path::{Path, PathBuf};

use super::score::ScoreId;

/// The files found in a folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Walk {
    /// Every file, at any depth.
    pub files: Vec<PathBuf>,
    /// Entries that could not be listed.
    pub unreadable: usize,
}

/// Files on disk. Implemented by the application; tests use
/// `testing::MemoryFiles`.
pub trait Files {
    fn is_folder(&self, path: &Path) -> bool;
    /// Lists a folder's files, calling `found` with each one as it goes.
    fn walk(&self, folder: &Path, found: &mut dyn FnMut(&Path)) -> Walk;
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;

    /// The library index, `None` if there is none yet.
    fn read_index(&self) -> io::Result<Option<String>>;
    /// Replaces the index all at once: a failure leaves the previous one.
    fn write_index(&mut self, text: &str) -> io::Result<()>;
    /// Stores a score's PDF, replacing any previous content.
    fn write_score(&mut self, id: ScoreId, content: &[u8]) -> io::Result<()>;
    fn remove_score(&mut self, id: ScoreId) -> io::Result<()>;
    fn has_score(&self, id: ScoreId) -> bool;
    /// Where a score's PDF is stored.
    fn score_path(&self, id: ScoreId) -> PathBuf;

    /// The saved Annotations of a score, `None` if it has none yet.
    fn read_annotations(&self, id: ScoreId) -> io::Result<Option<String>>;
    /// Replaces a score's Annotations all at once: a failure leaves the
    /// previous ones.
    fn write_annotations(&mut self, id: ScoreId, text: &str) -> io::Result<()>;
    /// Removes a score's Annotations; having none is no error.
    fn remove_annotations(&mut self, id: ScoreId) -> io::Result<()>;
}
