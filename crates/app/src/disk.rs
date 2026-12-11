//! The library's files on disk: `<folder>/library.json`, `<folder>/<id>.pdf`
//! and `<folder>/<id>.annotations.json`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use myguitar_core::library::{Files, ScoreId, Walk};

const INDEX: &str = "library.json";

/// The library folder, and read access to the rest of the computer.
#[derive(Debug, Clone)]
pub struct DiskFiles {
    folder: PathBuf,
}

impl DiskFiles {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    fn annotations_path(&self, id: ScoreId) -> PathBuf {
        self.folder.join(format!("{id}.annotations.json"))
    }

    /// Writes a temporary file then renames it over `path`: a crash while
    /// writing leaves the previous content intact.
    fn replace(&self, path: &Path, content: &[u8]) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let mut temporary = path.as_os_str().to_owned();
        temporary.push(".tmp");
        fs::write(&temporary, content)?;
        fs::rename(&temporary, path)
    }
}

impl Files for DiskFiles {
    fn is_folder(&self, path: &Path) -> bool {
        path.is_dir()
    }

    /// Does not follow links to folders, which could loop.
    fn walk(&self, folder: &Path, found: &mut dyn FnMut(&Path)) -> Walk {
        let mut walk = Walk::default();
        let mut pending = vec![folder.to_path_buf()];
        while let Some(current) = pending.pop() {
            let Ok(entries) = fs::read_dir(&current) else {
                walk.unreadable += 1;
                continue;
            };
            for entry in entries {
                match entry.and_then(|entry| Ok((entry.path(), entry.file_type()?))) {
                    Ok((path, kind)) if kind.is_dir() => pending.push(path),
                    Ok((path, kind)) if kind.is_file() => {
                        found(&path);
                        walk.files.push(path);
                    }
                    Ok(_) => {}
                    Err(_) => walk.unreadable += 1,
                }
            }
        }
        walk
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        fs::read(path)
    }

    fn read_index(&self) -> io::Result<Option<String>> {
        match fs::read_to_string(self.folder.join(INDEX)) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn write_index(&mut self, text: &str) -> io::Result<()> {
        self.replace(&self.folder.join(INDEX), text.as_bytes())
    }

    fn write_score(&mut self, id: ScoreId, content: &[u8]) -> io::Result<()> {
        self.replace(&self.score_path(id), content)
    }

    fn remove_score(&mut self, id: ScoreId) -> io::Result<()> {
        fs::remove_file(self.score_path(id))
    }

    fn has_score(&self, id: ScoreId) -> bool {
        self.score_path(id).is_file()
    }

    fn score_path(&self, id: ScoreId) -> PathBuf {
        self.folder.join(format!("{id}.pdf"))
    }

    fn read_annotations(&self, id: ScoreId) -> io::Result<Option<String>> {
        match fs::read_to_string(self.annotations_path(id)) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn write_annotations(&mut self, id: ScoreId, text: &str) -> io::Result<()> {
        self.replace(&self.annotations_path(id), text.as_bytes())
    }

    fn remove_annotations(&mut self, id: ScoreId) -> io::Result<()> {
        match fs::remove_file(self.annotations_path(id)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh folder unique to the calling test.
    fn temp_folder(test: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("myguitar-disk-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn the_index_is_created_then_replaced() {
        let root = temp_folder("index");
        let mut files = DiskFiles::new(root.join("Library"));
        assert_eq!(files.folder(), root.join("Library"));
        assert_eq!(files.read_index().unwrap(), None);
        files.write_index("one").unwrap();
        files.write_index("two").unwrap();
        assert_eq!(files.read_index().unwrap().as_deref(), Some("two"));
        assert!(!root.join("Library/library.json.tmp").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_unreadable_index_is_an_error() {
        let root = temp_folder("bad-index");
        fs::create_dir_all(root.join("library.json")).unwrap();
        assert!(DiskFiles::new(root.clone()).read_index().is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn scores_are_stored_by_id() {
        let root = temp_folder("scores");
        let mut files = DiskFiles::new(root.clone());
        let id = ScoreId(7);
        assert!(!files.has_score(id));
        files.write_score(id, b"%PDF-1.7").unwrap();
        assert!(files.has_score(id));
        assert_eq!(files.score_path(id), root.join("7.pdf"));
        assert_eq!(files.read(&root.join("7.pdf")).unwrap(), b"%PDF-1.7");
        files.remove_score(id).unwrap();
        assert!(!files.has_score(id));
        assert!(files.remove_score(id).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn annotations_are_stored_by_id() {
        let root = temp_folder("annotations");
        let mut files = DiskFiles::new(root.clone());
        let id = ScoreId(7);
        assert_eq!(files.read_annotations(id).unwrap(), None);
        files.remove_annotations(id).unwrap();
        files.write_annotations(id, "one").unwrap();
        files.write_annotations(id, "two").unwrap();
        assert_eq!(files.read_annotations(id).unwrap().as_deref(), Some("two"));
        assert!(root.join("7.annotations.json").is_file());
        assert!(!root.join("7.annotations.json.tmp").exists());
        files.remove_annotations(id).unwrap();
        assert_eq!(files.read_annotations(id).unwrap(), None);
        // A folder in its place can be neither read nor removed.
        fs::create_dir_all(root.join("8.annotations.json/inside")).unwrap();
        assert!(files.read_annotations(ScoreId(8)).is_err());
        assert!(files.remove_annotations(ScoreId(8)).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn walking_finds_files_at_any_depth() {
        let root = temp_folder("walk");
        fs::create_dir_all(root.join("Blues/Clapton")).unwrap();
        fs::write(root.join("top.pdf"), "").unwrap();
        fs::write(root.join("Blues/Clapton/Layla.pdf"), "").unwrap();
        let files = DiskFiles::new(root.join("unused"));
        assert!(files.is_folder(&root));
        assert!(!files.is_folder(&root.join("top.pdf")));
        let mut found = Vec::new();
        let mut walk = files.walk(&root, &mut |file| found.push(file.to_path_buf()));
        assert_eq!(found, walk.files);
        walk.files.sort();
        assert_eq!(
            walk.files,
            [root.join("Blues/Clapton/Layla.pdf"), root.join("top.pdf")]
        );
        assert_eq!(walk.unreadable, 0);
        assert_eq!(files.walk(&root.join("nowhere"), &mut |_| {}).unreadable, 1);
        fs::remove_dir_all(root).unwrap();
    }
}
