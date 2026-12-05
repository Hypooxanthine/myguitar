//! Cleaning and judging bits of text.

use std::sync::LazyLock;

use fancy_regex::{Captures, Match, Regex};

use crate::markers::{
    CHORD, DIRECTION, LOWER_IN_TITLES, NAME_SEPARATOR, SMALL_WORDS, TEMPO, pattern,
};

/// Searches with a pattern, a failed search (past the backtracking limit)
/// finding nothing.
pub(crate) trait Search {
    fn found(&self, text: &str) -> bool;
    fn captures_in<'t>(&self, text: &'t str) -> Option<Captures<'t, str>>;
    fn every<'t>(&self, text: &'t str) -> Vec<Match<'t>>;
    /// The text of group `group` of the first match.
    fn group<'t>(&self, text: &'t str, group: usize) -> Option<&'t str> {
        self.captures_in(text)?.get(group).map(|m| m.as_str())
    }
}

impl Search for Regex {
    fn found(&self, text: &str) -> bool {
        self.is_match(text).unwrap_or(false)
    }

    fn captures_in<'t>(&self, text: &'t str) -> Option<Captures<'t, str>> {
        self.captures(text).ok().flatten()
    }

    fn every<'t>(&self, text: &'t str) -> Vec<Match<'t>> {
        self.find_iter(text).filter_map(Result::ok).collect()
    }
}

static ROMAN: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[IVXLC]+$"));
static THREE_LETTERS: LazyLock<Regex> = LazyLock::new(|| pattern(r"[^\W\d_]{3}"));
/// A handle, such as "Abc123".
static HANDLE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[^\W\d_]+\d+[^\W_]*$"));
static ASCII_HANDLE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[A-Za-z]+\d+$"));
/// A word of letters only.
static LETTERS: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[^\W\d_][^\W\d_'.\-]*$"));

pub(crate) fn has_letter(text: &str) -> bool {
    text.chars().any(char::is_alphabetic)
}

pub(crate) fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

/// `text` without the quotes, decorations and punctuation around it, its
/// apostrophes and quotes straight, its spaces single.
pub(crate) fn strip_marks(text: &str) -> String {
    let text = text.replace(['’', '‘'], "'").replace(['“', '”'], "\"");
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let marks = |marks: &'static str| move |c: char| marks.contains(c) || c.is_whitespace();
    let mut text = text.trim_matches(marks(" \"'~-–—:;,/|.·*"));
    if let Some(inside) = text.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        text = inside.trim();
    }
    text.trim_matches(marks(" \"'~-–—:;,/|·*")).to_owned()
}

/// ALL-CAPS text of several words in title case; one word (an acronym, a
/// band) is kept as it is.
pub(crate) fn title_case(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut letters = text.chars().filter(|c| c.is_alphabetic()).peekable();
    if words.len() < 2 || letters.peek().is_none() || !letters.all(char::is_uppercase) {
        return text.to_owned();
    }
    words
        .iter()
        .enumerate()
        .map(|(index, word)| {
            let lower = word.to_lowercase();
            if index > 0 && LOWER_IN_TITLES.contains(&lower.as_str()) {
                return lower;
            }
            // Capitalised at its start and after an apostrophe or a hyphen.
            let mut capital = true;
            lower
                .chars()
                .flat_map(|c| {
                    let letter: Vec<char> = if capital {
                        c.to_uppercase().collect()
                    } else {
                        vec![c]
                    };
                    capital = matches!(c, '\'' | '-');
                    letter
                })
                .collect()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_roman(word: &str) -> bool {
    ROMAN.found(word)
}

/// Whether `text` could be a name: it has a run of three letters, or is
/// a handle such as "Abc123", and is not only chords and Roman numerals.
pub(crate) fn wordy(text: &str) -> bool {
    if !THREE_LETTERS.found(text) && !HANDLE.found(text) {
        return false;
    }
    !text
        .split_whitespace()
        .all(|word| CHORD.found(word) || is_roman(word))
}

/// Whether `text` could be a person's name: two to four capitalised
/// words, nothing else.
pub(crate) fn name_like(text: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    if !(2..=4).contains(&words.len())
        || text.contains(|c: char| c.is_numeric() || ":!?".contains(c))
    {
        return false;
    }
    words.iter().all(|word| {
        !SMALL_WORDS.contains(&word.to_lowercase().as_str())
            && !is_roman(word)
            && LETTERS.found(word)
            && word.chars().next().is_some_and(char::is_uppercase)
    })
}

/// Whether `text` looks like a person's name, loosely: one to five words,
/// all but one capitalised, short.
pub(crate) fn person_like(text: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    if !(1..=5).contains(&words.len()) {
        return false;
    }
    if text.contains(char::is_numeric) && !ASCII_HANDLE.found(text) {
        return false;
    }
    let capitalised = words
        .iter()
        .filter(|word| word.chars().next().is_some_and(char::is_uppercase) || is_upper(word))
        .count();
    capitalised >= (words.len() - 1).max(1) && text.chars().count() <= 45
}

/// Whether `text` has cased letters, all in upper case.
fn is_upper(text: &str) -> bool {
    let mut cased = text
        .chars()
        .filter(|c| c.is_uppercase() || c.is_lowercase())
        .peekable();
    cased.peek().is_some() && cased.all(char::is_uppercase)
}

/// The names of a list: "A, B & C".
pub(crate) fn split_people(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut start = 0;
    for separator in NAME_SEPARATOR.every(text) {
        names.push(&text[start..separator.start()]);
        start = separator.end();
    }
    names.push(&text[start..]);
    names
        .into_iter()
        .map(strip_marks)
        .filter(|name| !name.is_empty() && has_letter(name))
        .collect()
}

/// Whether `text` is a playing direction: a tempo, an expression, a
/// section, or anything starting in lower case.
pub(crate) fn is_direction(text: &str) -> bool {
    let text = text.trim().trim_start_matches(['(', '[', '~', ' ']);
    TEMPO.found(text)
        || DIRECTION.found(text)
        || text.chars().next().is_some_and(char::is_lowercase)
}
