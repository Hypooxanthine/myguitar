//! A score of the library and what identifies its content.

use std::fmt;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::name::{TagName, Title};
use crate::viewer::Zoom;

/// Identifies a score for its whole life, even when its content is
/// reimported. Never reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ScoreId(pub u64);

impl fmt::Display for ScoreId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// The SHA-256 of a file's content, in hexadecimal: two files with the
/// same fingerprint hold the same content.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Fingerprint(String);

impl Fingerprint {
    pub fn of(content: &[u8]) -> Self {
        let digest = Sha256::digest(content);
        Self(digest.iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

/// How far into a file the PDF header may start, as readers allow.
const HEADER_WINDOW: usize = 1024;

/// Whether `content` looks like a PDF document: it has the PDF header.
pub fn is_pdf(content: &[u8]) -> bool {
    content[..content.len().min(HEADER_WINDOW)]
        .windows(5)
        .any(|window| window == b"%PDF-")
}

/// A piece of written music kept in the library as a PDF.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Score {
    pub id: ScoreId,
    pub title: Title,
    /// Sorted, each tag once.
    pub tags: Vec<TagName>,
    /// When it was imported, in seconds since 1970-01-01 UTC.
    pub imported: u64,
    /// When it was last opened from myguitar, in seconds since 1970-01-01
    /// UTC; `None` if never. Absent from indexes written before it existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_opened: Option<u64>,
    /// How large the Viewer shows it. Absent from the index at Whole page;
    /// a corrupt value reads as Whole page rather than spoil the index.
    #[serde(
        default,
        skip_serializing_if = "is_whole_page",
        deserialize_with = "zoom_or_whole_page"
    )]
    pub zoom: Zoom,
    /// The file it was imported from.
    pub source: PathBuf,
    pub fingerprint: Fingerprint,
}

fn is_whole_page(zoom: &Zoom) -> bool {
    *zoom == Zoom::WholePage
}

fn zoom_or_whole_page<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Zoom, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(Zoom::deserialize(value).unwrap_or_default())
}

impl Score {
    pub fn has_tag(&self, tag: &TagName) -> bool {
        self.tags.iter().any(|own| own.same_as(tag))
    }

    /// Sets the tags, sorted and each once (the first spelling wins).
    pub fn set_tags(&mut self, tags: impl IntoIterator<Item = TagName>) {
        let mut unique: Vec<TagName> = Vec::new();
        for tag in tags {
            if !unique.iter().any(|kept| kept.same_as(&tag)) {
                unique.push(tag);
            }
        }
        unique.sort();
        self.tags = unique;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A score with the given title and tags, its id and content from `id`.
    pub(crate) fn score(id: u64, title: &str, tags: &[&str]) -> Score {
        let mut score = Score {
            id: ScoreId(id),
            title: Title::new(title).unwrap(),
            tags: Vec::new(),
            imported: 1_700_000_000,
            last_opened: None,
            zoom: Zoom::WholePage,
            source: PathBuf::from(format!("C:/scores/{title}.pdf")),
            fingerprint: Fingerprint::of(&id.to_le_bytes()),
        };
        score.set_tags(tags.iter().map(|tag| TagName::new(tag).unwrap()));
        score
    }

    #[test]
    fn fingerprints_are_sha256_in_hexadecimal() {
        let fingerprint = Fingerprint::of(b"abc");
        assert_eq!(
            fingerprint,
            Fingerprint("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into())
        );
        assert_ne!(Fingerprint::of(b"abd"), fingerprint);
    }

    #[test]
    fn recognizes_the_pdf_header() {
        assert!(is_pdf(b"%PDF-1.7\n..."));
        assert!(is_pdf(b"\xef\xbb\xbf junk %PDF-1.4"), "a little junk first");
        assert!(!is_pdf(b"%PDF"));
        assert!(!is_pdf(b""));
        let mut late = vec![b' '; 1024];
        late.extend_from_slice(b"%PDF-1.7");
        assert!(!is_pdf(&late), "too far");
    }

    #[test]
    fn tags_are_kept_sorted_and_unique() {
        let layla = score(1, "Layla", &["rock", "Blues", "blues"]);
        let names: Vec<&str> = layla.tags.iter().map(TagName::as_str).collect();
        assert_eq!(names, ["Blues", "rock"]);
        assert!(layla.has_tag(&TagName::new("ROCK").unwrap()));
        assert!(!layla.has_tag(&TagName::new("Folk").unwrap()));
        assert_eq!(ScoreId(7).to_string(), "7");
    }
}
