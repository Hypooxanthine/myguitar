//! Names given by the user: score titles and tags.
//!
//! Both are cleaned the same way (trimmed, inner spaces collapsed) and
//! refuse empty text, control characters and excessive length.

use std::cmp::Ordering;
use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// Why a name was refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum InvalidName {
    #[error("the name is empty")]
    Empty,
    #[error("the name is longer than {0} characters")]
    TooLong(usize),
    #[error("the name contains a control character")]
    Control,
}

/// `text` trimmed, with each run of spaces turned into one space.
fn clean(text: &str, max: usize) -> Result<String, InvalidName> {
    if text.chars().any(char::is_control) {
        return Err(InvalidName::Control);
    }
    let cleaned = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match cleaned.chars().count() {
        0 => Err(InvalidName::Empty),
        length if length > max => Err(InvalidName::TooLong(max)),
        _ => Ok(cleaned),
    }
}

/// `text` without case nor accents, to sort and search: "Éric" gives "eric".
pub fn fold(text: &str) -> String {
    text.nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase()
}

/// Compares names as a person would: case and accents second.
fn compare(a: &str, b: &str) -> Ordering {
    fold(a).cmp(&fold(b)).then_with(|| a.cmp(b))
}

/// The title of a score.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Title(String);

impl Title {
    pub const MAX_LENGTH: usize = 200;

    pub fn new(text: &str) -> Result<Self, InvalidName> {
        clean(text, Self::MAX_LENGTH).map(Self)
    }

    /// A title made from a file name, shortened if too long.
    pub fn from_file_name(stem: &str) -> Self {
        let printable: String = stem
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        let short: String = printable
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(Self::MAX_LENGTH)
            .collect();
        Self::new(&short).unwrap_or_else(|_| Self("Untitled".to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Title {
    type Error = InvalidName;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl From<Title> for String {
    fn from(title: Title) -> Self {
        title.0
    }
}

impl fmt::Display for Title {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl PartialOrd for Title {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Title {
    fn cmp(&self, other: &Self) -> Ordering {
        compare(&self.0, &other.0)
    }
}

/// The name of a tag, kept as typed. Two tags are the same tag when their
/// names differ only by case: see [`TagName::key`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TagName(String);

impl TagName {
    pub const MAX_LENGTH: usize = 40;

    pub fn new(text: &str) -> Result<Self, InvalidName> {
        clean(text, Self::MAX_LENGTH).map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// What identifies the tag: its name in lower case. Accents count.
    pub fn key(&self) -> String {
        self.0.to_lowercase()
    }

    /// Whether both names designate the same tag.
    pub fn same_as(&self, other: &Self) -> bool {
        self.key() == other.key()
    }

    /// How many letter changes turn one name into the other, ignoring case.
    /// Swapping two neighbouring letters counts as one change.
    pub fn distance(&self, other: &Self) -> usize {
        strsim::osa_distance(&self.key(), &other.key())
    }

    /// Whether `other` is close enough to be proposed as the same tag,
    /// without being it: short names allow fewer differences.
    pub fn is_similar_to(&self, other: &Self) -> bool {
        let shortest = self.0.chars().count().min(other.0.chars().count());
        let tolerance = match shortest {
            0..=2 => 0,
            3 | 4 => 1,
            _ => 2,
        };
        let distance = self.distance(other);
        distance > 0 && distance <= tolerance && without_numbers(self) != without_numbers(other)
    }
}

/// The name in lower case without its numbers: digits, and Roman numerals in
/// capitals ending a word (FFIV, FF IV). Spaces are collapsed again after.
fn without_numbers(tag: &TagName) -> String {
    const ROMAN: &[char] = &['I', 'V', 'X', 'L', 'C', 'D', 'M'];
    tag.0
        .split(' ')
        .map(|word| {
            let letters: String = word.chars().filter(|c| !c.is_ascii_digit()).collect();
            letters.trim_end_matches(ROMAN).to_lowercase()
        })
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

impl TryFrom<String> for TagName {
    type Error = InvalidName;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl From<TagName> for String {
    fn from(tag: TagName) -> Self {
        tag.0
    }
}

impl fmt::Display for TagName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl PartialOrd for TagName {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for TagName {
    fn cmp(&self, other: &Self) -> Ordering {
        compare(&self.0, &other.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(name: &str) -> TagName {
        TagName::new(name).unwrap()
    }

    #[test]
    fn names_are_trimmed_and_their_spaces_collapsed() {
        assert_eq!(
            Title::new("  Layla   (live) ").unwrap().as_str(),
            "Layla (live)"
        );
        assert_eq!(tag(" Delta  blues ").as_str(), "Delta blues");
    }

    #[test]
    fn bad_names_are_refused() {
        assert_eq!(Title::new("   "), Err(InvalidName::Empty));
        assert_eq!(TagName::new(""), Err(InvalidName::Empty));
        assert_eq!(TagName::new("a\tb"), Err(InvalidName::Control));
        assert_eq!(Title::new("a\u{7}"), Err(InvalidName::Control));
        assert_eq!(TagName::new(&"x".repeat(41)), Err(InvalidName::TooLong(40)));
        assert!(TagName::new(&"é".repeat(40)).is_ok(), "counts characters");
        assert_eq!(Title::new(&"x".repeat(201)), Err(InvalidName::TooLong(200)));
        assert_eq!(
            InvalidName::TooLong(40).to_string(),
            "the name is longer than 40 characters"
        );
    }

    #[test]
    fn file_names_always_give_a_title() {
        assert_eq!(
            Title::from_file_name("Layla  - Clapton").as_str(),
            "Layla - Clapton"
        );
        assert_eq!(Title::from_file_name("a\u{1}b").as_str(), "a b");
        assert_eq!(Title::from_file_name("   ").as_str(), "Untitled");
        assert_eq!(Title::from_file_name(&"x".repeat(300)).as_str().len(), 200);
    }

    #[test]
    fn folding_ignores_case_and_accents() {
        assert_eq!(fold("Éric Çà"), "eric ca");
    }

    #[test]
    fn names_sort_without_case_nor_accents() {
        let mut titles: Vec<Title> = ["eric", "Zappa", "Éric", "abba"]
            .map(|t| Title::new(t).unwrap())
            .to_vec();
        titles.sort();
        let names: Vec<&str> = titles.iter().map(Title::as_str).collect();
        assert_eq!(names, ["abba", "eric", "Éric", "Zappa"]);
        let mut tags = vec![tag("rock"), tag("Blues")];
        tags.sort();
        assert_eq!(tags, [tag("Blues"), tag("rock")]);
    }

    #[test]
    fn tags_differing_by_case_are_the_same() {
        assert!(tag("Blues").same_as(&tag("bLUES")));
        assert!(!tag("Eric").same_as(&tag("Éric")), "accents count");
    }

    #[test]
    fn a_swap_of_two_letters_is_one_change() {
        assert_eq!(tag("Bules").distance(&tag("blues")), 1);
        assert_eq!(tag("Folk").distance(&tag("Rock")), 2);
    }

    #[test]
    fn short_names_tolerate_fewer_differences() {
        let similar = |a: &str, b: &str| tag(a).is_similar_to(&tag(b));
        // Two letters or fewer: only the same tag, which is not "similar".
        assert!(!similar("DA", "da"));
        assert!(!similar("DA", "DB"));
        // Three or four letters: one difference.
        assert!(similar("Pop", "Pops"));
        assert!(similar("Folk", "Folks"));
        assert!(!similar("Folk", "Rock"));
        assert!(!similar("Jazz", "Jam"));
        // Five letters or more: two differences.
        assert!(similar("Fingerstyl", "Fingerstyle"));
        assert!(similar("Bules", "Blues"));
        assert!(similar("Clapton", "Klaptun"));
        assert!(!similar("Clapton", "Klaptin!"));
        // The shorter name decides.
        assert!(!similar("Jaz", "Jazzy"));
        assert!(similar("Eric", "Éric"), "accents are a difference");
    }

    #[test]
    fn names_differing_only_by_a_number_are_not_similar() {
        let similar = |a: &str, b: &str| tag(a).is_similar_to(&tag(b));
        // Roman numerals in capitals at the end of a word.
        assert!(!similar("FF II", "FF III"));
        assert!(!similar("FFIV", "FFV"));
        assert!(!similar("Final Fantasy VII", "final fantasy VIII"));
        assert!(!similar("Zelda X", "Zelda"));
        // Digits.
        assert!(!similar("Vol 1", "Vol 2"));
        assert!(!similar("Opus 10", "Opus 11"));
        assert!(!similar("Op9 Live", "Op10 Live"));
        // The same number written two ways is not detected either.
        assert!(!similar("FF 2", "FF II"));
        // A difference in the words still counts.
        assert!(similar("Final Fantsy VII", "Final Fantasy VII"));
        assert!(similar("Vol. 1", "Vol 1"));
        // Lower case letters are words, not numerals.
        assert!(similar("Mixx", "Mix"));
        assert!(similar("Folk", "Folks"));
    }

    #[test]
    fn names_are_saved_as_text_and_checked_when_read() {
        let json = serde_json::to_string(&tag("Blues")).unwrap();
        assert_eq!(json, r#""Blues""#);
        assert_eq!(
            serde_json::from_str::<TagName>(&json).unwrap(),
            tag("Blues")
        );
        assert!(serde_json::from_str::<Title>(r#""  ""#).is_err());
        assert_eq!(Title::new("Layla").unwrap().to_string(), "Layla");
        assert_eq!(tag("Blues").to_string(), "Blues");
    }
}
