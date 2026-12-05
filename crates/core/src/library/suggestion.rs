//! Tag suggestions: the units of a Score header, as tags, the existing
//! tags preferred (ADR 0008).
//!
//! A unit equal or similar to an existing tag becomes that tag. A work, or
//! a name without category, that contains existing tags gives those tags
//! instead. Existing tags of several words printed in the title are
//! suggested too. Otherwise the unit is a new tag.

use myguitar_score_header::{Category, Header};

use super::name::TagName;

/// A tag suggested for an item of an import.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    pub tag: TagName,
    /// What the tag names, when the reader can tell: a hint, never part of
    /// the tag.
    pub category: Option<Category>,
    /// From 0 to 1: how sure the reader is.
    pub confidence: f32,
    /// Whether the item gets the tag. False until the user accepts it.
    pub accepted: bool,
}

/// The tag suggestions of `header`, against `existing` tags: each tag once,
/// at its highest confidence, sorted by category (work, composer, arranger,
/// lyricist, transcriber, tuning, capo, then those without category).
pub(super) fn suggest(header: &Header, existing: &[TagName]) -> Vec<Suggestion> {
    let mut known: Vec<Known> = existing.iter().map(Known::new).collect();
    known.retain(|k| !k.lower.is_empty());
    known.sort_by(|a, b| a.tag.cmp(b.tag));
    let mut out: Vec<Suggestion> = Vec::new();
    let mut put = |tag: TagName, category: Option<Category>, confidence: f32| match out
        .iter_mut()
        .find(|kept| kept.tag.same_as(&tag))
    {
        Some(kept) if confidence > kept.confidence => {
            (kept.tag, kept.category, kept.confidence) = (tag, category, confidence);
        }
        Some(_) => {}
        None => out.push(Suggestion {
            tag,
            category,
            confidence,
            accepted: false,
        }),
    };
    if let Some(title) = &header.title {
        for tag in within(&known, &title.text, false) {
            if tag.as_str().split(' ').count() >= 2 {
                put(tag.clone(), None, TITLE_CONFIDENCE);
            }
        }
    }
    for unit in &header.units {
        let (category, confidence) = (unit.category, unit.confidence);
        if let Some(tag) = closest(&known, &unit.text) {
            put(tag.clone(), category, confidence);
            continue;
        }
        if matches!(category, Some(Category::Work) | None) {
            let inside = within(&known, &unit.text, true);
            if !inside.is_empty() {
                for tag in inside {
                    put(tag.clone(), category, confidence);
                }
                continue;
            }
        }
        if let Ok(tag) = TagName::new(&unit.text) {
            put(tag, category, confidence);
        }
    }
    out.sort_by_key(|s| rank(s.category));
    out
}

/// How sure an existing tag found in the title is: little, the title
/// being made of other words too.
const TITLE_CONFIDENCE: f32 = 0.4;

/// Where suggestions of `category` come in the list.
pub(super) fn rank(category: Option<Category>) -> usize {
    use Category::*;
    match category {
        Some(Work) => 0,
        Some(Composer) => 1,
        Some(Arranger) => 2,
        Some(Lyricist) => 3,
        Some(Transcriber) => 4,
        Some(Tuning) => 5,
        Some(Capo) => 6,
        None => 7,
    }
}

/// The words of `text`, letters and digits, accents dropped, case kept.
fn words(text: &str) -> Vec<String> {
    fold_accents(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

fn fold_accents(text: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    use unicode_normalization::char::is_combining_mark;
    text.nfd().filter(|c| !is_combining_mark(*c)).collect()
}

fn lower(words: &[String]) -> Vec<String> {
    words.iter().map(|word| word.to_lowercase()).collect()
}

/// A word of a tag, as looked for in a text.
enum Piece {
    /// The word itself, in lower case.
    Word(String),
    /// Capitals standing for initials: as many words in a row, all
    /// letters, each starting with its initial (lower case).
    Initials(Vec<char>),
}

/// An existing tag, with what finding it in a text needs.
struct Known<'a> {
    tag: &'a TagName,
    /// Its words, case kept.
    words: Vec<String>,
    /// Its words in lower case.
    lower: Vec<String>,
    /// Its words with initials, if some word is in capitals.
    pieces: Option<Vec<Piece>>,
}

impl<'a> Known<'a> {
    fn new(tag: &'a TagName) -> Self {
        let words = words(tag.as_str());
        let initials = |word: &String| {
            word.chars().count() >= 2
                && word.chars().all(|c| c.is_alphabetic() && c.is_uppercase())
                && !word.chars().all(|c| "IVXLC".contains(c))
        };
        let pieces = words.iter().any(initials).then(|| {
            words
                .iter()
                .map(|word| match initials(word) {
                    true => Piece::Initials(word.to_lowercase().chars().collect()),
                    false => Piece::Word(word.to_lowercase()),
                })
                .collect()
        });
        Self {
            tag,
            lower: lower(&words),
            words,
            pieces,
        }
    }

    /// Where the tag is printed in `text` (its words, `lower` their lower
    /// case), as a span of words: the first place found.
    fn exactly_in(&self, text: &[String], lower: &[String]) -> Option<(usize, usize)> {
        let n = self.lower.len();
        let one_word = n == 1 && self.lower[0].chars().all(char::is_alphabetic);
        (0..=lower.len().checked_sub(n)?)
            .find(|&at| {
                lower[at..at + n] == self.lower[..]
                    && (!one_word || capitalised(&self.words[0], &text[at]))
            })
            .map(|at| (at, at + n))
    }

    /// Where the tag is printed in `lower` with its capitals as initials.
    fn by_initials_in(&self, lower: &[String]) -> Option<(usize, usize)> {
        let pieces = self.pieces.as_ref()?;
        let n: usize = pieces
            .iter()
            .map(|piece| match piece {
                Piece::Word(_) => 1,
                Piece::Initials(initials) => initials.len(),
            })
            .sum();
        let fits = |at: usize| {
            let mut word = lower[at..at + n].iter();
            pieces.iter().all(|piece| match piece {
                Piece::Word(expected) => word.next() == Some(expected),
                Piece::Initials(initials) => initials.iter().all(|&initial| {
                    word.next().is_some_and(|w| {
                        w.starts_with(initial) && w.chars().all(char::is_alphabetic)
                    })
                }),
            })
        };
        (0..=lower.len().checked_sub(n)?)
            .find(|&at| fits(at))
            .map(|at| (at, at + n))
    }
}

/// A one-word tag must be printed with its capital: as written, in
/// capitals, or capitalised.
fn capitalised(tag: &str, printed: &str) -> bool {
    let mut chars = tag.chars();
    let capitalised: String = chars
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .chain(chars.flat_map(char::to_lowercase))
        .collect();
    printed == tag || printed == tag.to_uppercase() || printed == capitalised
}

/// The existing tag equal to `text` but for case, accents and punctuation,
/// else the most similar one, by the Similar tags rule.
fn closest<'a>(known: &[Known<'a>], text: &str) -> Option<&'a TagName> {
    let lower = lower(&words(text));
    if let Some(same) = known.iter().find(|k| k.lower == lower) {
        return Some(same.tag);
    }
    let name = TagName::new(text).ok()?;
    known
        .iter()
        .filter(|k| name.is_similar_to(k.tag))
        .min_by_key(|k| name.distance(k.tag))
        .map(|k| k.tag)
}

/// The existing tags printed in `text`, by initials too with `initials`.
/// A tag found inside a longer one found is left out, unless the shorter is
/// printed and the longer by initials ("Silver Harbor" in "SH XIV").
fn within<'a>(known: &[Known<'a>], text: &str, initials: bool) -> Vec<&'a TagName> {
    let printed = words(text);
    let lower = lower(&printed);
    let found: Vec<(&TagName, (usize, usize), bool)> = known
        .iter()
        .filter_map(|k| match k.exactly_in(&printed, &lower) {
            Some(span) => Some((k.tag, span, true)),
            None if initials => k.by_initials_in(&lower).map(|span| (k.tag, span, false)),
            None => None,
        })
        .collect();
    let inside = |(start, end): (usize, usize), (s, e): (usize, usize)| {
        s <= start && end <= e && e - s > end - start
    };
    found
        .iter()
        .filter(|&&(_, span, exact)| {
            !found
                .iter()
                .any(|&(_, other, other_exact)| inside(span, other) && (!exact || other_exact))
        })
        .map(|&(tag, ..)| tag)
        .collect()
}

#[cfg(test)]
mod tests {
    use myguitar_score_header::{Title, Unit};

    use super::*;
    use Category::*;

    fn unit(text: &str, category: impl Into<Option<Category>>, confidence: f32) -> Unit {
        Unit {
            text: text.to_owned(),
            category: category.into(),
            confidence,
        }
    }

    fn header(units: Vec<Unit>) -> Header {
        Header { title: None, units }
    }

    fn tags(names: &[&str]) -> Vec<TagName> {
        names
            .iter()
            .map(|name| TagName::new(name).unwrap())
            .collect()
    }

    /// The suggestions as (tag, category, confidence).
    fn suggested(header: &Header, existing: &[&str]) -> Vec<(String, Option<Category>, f32)> {
        suggest(header, &tags(existing))
            .into_iter()
            .inspect(|s| assert!(!s.accepted))
            .map(|s| (s.tag.to_string(), s.category, s.confidence))
            .collect()
    }

    fn names(header: &Header, existing: &[&str]) -> Vec<String> {
        suggested(header, existing)
            .into_iter()
            .map(|(tag, ..)| tag)
            .collect()
    }

    #[test]
    fn a_unit_without_close_tag_is_a_new_tag() {
        let header = header(vec![unit("Corin Ashby", Arranger, 0.9)]);
        assert_eq!(
            suggested(&header, &["Blues"]),
            [("Corin Ashby".into(), Some(Arranger), 0.9)]
        );
    }

    #[test]
    fn a_unit_equal_to_a_tag_but_for_case_accents_and_punctuation_is_that_tag() {
        let header = header(vec![
            unit("drop d", Tuning, 0.9),
            unit("Eric Vanel", Composer, 0.6),
            unit("Lanterns Of Avel", Work, 0.5),
        ]);
        assert_eq!(
            suggested(&header, &["Drop-D", "Éric Vanel", "Lanterns of Avel"]),
            [
                ("Lanterns of Avel".into(), Some(Work), 0.5),
                ("Éric Vanel".into(), Some(Composer), 0.6),
                ("Drop-D".into(), Some(Tuning), 0.9),
            ]
        );
    }

    #[test]
    fn a_unit_similar_to_tags_is_the_closest() {
        let header = header(vec![unit("Corin Ashbey", Composer, 0.6)]);
        assert_eq!(
            names(&header, &["Corin Ashbyyy", "Corin Ashby"]),
            ["Corin Ashby"]
        );
    }

    #[test]
    fn a_work_containing_tags_gives_those_tags() {
        let header = header(vec![unit("Silver Harbor XIV: Endless Tide", Work, 0.85)]);
        assert_eq!(
            suggested(&header, &["Silver Harbor", "SH XIV", "SH", "Tide"]),
            [
                ("SH XIV".into(), Some(Work), 0.85),
                ("Silver Harbor".into(), Some(Work), 0.85),
                ("Tide".into(), Some(Work), 0.85),
            ]
        );
    }

    #[test]
    fn capitals_stand_for_initials_of_whole_words_in_a_row() {
        let work = |text: &str| header(vec![unit(text, Work, 0.85)]);
        assert_eq!(names(&work("Silver Harbor IV"), &["SH IV"]), ["SH IV"]);
        assert_eq!(names(&work("Silver Harbor"), &["SH"]), ["SH"]);
        // Not in a row, a digit in a word, Roman numerals: no initials.
        assert_eq!(
            names(&work("Silver Old Harbor"), &["SH"]),
            ["Silver Old Harbor"]
        );
        assert_eq!(
            names(&work("Silver H2 Tales"), &["SH"]),
            ["Silver H2 Tales"]
        );
        assert_eq!(names(&work("Ice Valley"), &["IV"]), ["Ice Valley"]);
    }

    #[test]
    fn a_one_word_tag_must_be_printed_with_its_capital() {
        let work = |text: &str| header(vec![unit(text, None, 0.35)]);
        assert_eq!(names(&work("Songs of the Harbor"), &["Harbor"]), ["Harbor"]);
        assert_eq!(names(&work("Songs of the HARBOR"), &["Harbor"]), ["Harbor"]);
        assert_eq!(
            names(&work("Songs of the harbor"), &["Harbor"]),
            ["Songs of the harbor"]
        );
        assert_eq!(names(&work("Songs of the harbor"), &["harbor"]), ["harbor"]);
    }

    #[test]
    fn only_a_work_or_a_name_without_category_is_looked_into() {
        let header = header(vec![unit("Corin Ashby Trio", Composer, 0.6)]);
        assert_eq!(names(&header, &["Corin Ashby"]), ["Corin Ashby Trio"]);
    }

    #[test]
    fn a_shorter_tag_inside_a_longer_one_found_is_left_out() {
        let header = header(vec![unit("Super Harbor Tales", Work, 0.85)]);
        assert_eq!(
            names(&header, &["Harbor", "Super Harbor"]),
            ["Super Harbor"]
        );
    }

    #[test]
    fn tags_of_several_words_printed_in_the_title_are_suggested_unsure() {
        let header = Header {
            title: Some(Title {
                text: "Breeze Song of Silver Harbor".to_owned(),
                confidence: 0.9,
            }),
            units: vec![unit("Corin Ashby", Composer, 0.6)],
        };
        // Neither one word tags nor initials.
        assert_eq!(
            suggested(&header, &["Silver Harbor", "Breeze", "BS"]),
            [
                ("Corin Ashby".into(), Some(Composer), 0.6),
                ("Silver Harbor".into(), None, 0.4),
            ]
        );
    }

    #[test]
    fn a_tag_suggested_twice_is_kept_once_at_its_highest_confidence() {
        let header = header(vec![
            unit("Corin Ashby", None, 0.35),
            unit("corin ashby", Arranger, 0.9),
            unit("Corin Ashbey", Composer, 0.6),
        ]);
        assert_eq!(
            suggested(&header, &[]),
            [
                ("Corin Ashbey".into(), Some(Composer), 0.6),
                ("corin ashby".into(), Some(Arranger), 0.9),
            ]
        );
    }

    #[test]
    fn a_unit_too_long_for_a_tag_gives_only_the_tags_it_contains() {
        let long = format!("Silver Harbor {}", "Endless ".repeat(5));
        let header = header(vec![unit(&long, Work, 0.85)]);
        assert_eq!(names(&header, &[]), Vec::<String>::new());
        assert_eq!(names(&header, &["Silver Harbor"]), ["Silver Harbor"]);
    }

    #[test]
    fn categories_come_in_order_and_unsure_ones_last() {
        let header = header(vec![
            unit("Loose", None, 0.35),
            unit("Capo 2", Capo, 0.9),
            unit("Drop D", Tuning, 0.9),
            unit("Tess", Transcriber, 0.9),
            unit("Lyr", Lyricist, 0.9),
            unit("Arr", Arranger, 0.9),
            unit("Comp", Composer, 0.9),
            unit("Opus", Work, 0.9),
        ]);
        assert_eq!(
            names(&header, &[]),
            [
                "Opus", "Comp", "Arr", "Lyr", "Tess", "Drop D", "Capo 2", "Loose"
            ]
        );
    }

    #[test]
    fn a_header_without_units_suggests_nothing() {
        assert!(suggest(&Header::default(), &tags(&["Blues"])).is_empty());
    }
}
