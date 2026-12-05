//! Which scores are shown: a search over titles and tag names, and a
//! selection of tags.

use std::ops::Range;

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use super::name::TagName;
use super::score::Score;

/// `text` without case nor accents, and for each of its bytes, the
/// character of `text` it comes from. Folds character by character, so
/// that every place found in the folded text leads back to `text`.
fn folded(text: &str) -> (String, Vec<Range<usize>>) {
    let mut folded = String::new();
    let mut origins = Vec::new();
    for (start, c) in text.char_indices() {
        let origin = start..start + c.len_utf8();
        for d in c
            .nfd()
            .filter(|d| !is_combining_mark(*d))
            .flat_map(char::to_lowercase)
        {
            folded.push(d);
            origins.extend(std::iter::repeat_n(origin.clone(), d.len_utf8()));
        }
    }
    (folded, origins)
}

/// How the selected tags combine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Match {
    /// A score must carry every selected tag.
    #[default]
    All,
    /// A score must carry at least one selected tag.
    Any,
}

/// A tag of the library, as offered in the filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagCount {
    pub tag: TagName,
    pub selected: bool,
    /// The scores shown if this tag alone were added to the selection
    /// (with [`Match::All`]) or that carry it (with [`Match::Any`]),
    /// among those matching the search.
    pub count: usize,
}

/// The filter of the library. With no tag selected, tags filter nothing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Filter {
    pub search: String,
    /// Sorted, each tag once.
    pub tags: Vec<TagName>,
    pub mode: Match,
}

impl Filter {
    /// The byte ranges of `text` where the search is found, ignoring case
    /// and accents. None without a search.
    pub fn marks(&self, text: &str) -> Vec<Range<usize>> {
        let (needle, _) = folded(self.search.trim());
        if needle.is_empty() {
            return Vec::new();
        }
        let (haystack, origins) = folded(text);
        haystack
            .match_indices(&needle)
            .map(|(at, found)| {
                let after = at + found.len();
                // Up to the next character that folds to something, to take
                // along what folds to nothing, such as a decomposed accent.
                let end = origins.get(after).map_or(text.len(), |next| next.start);
                origins[at].start..end
            })
            .collect()
    }

    /// `tags` with their marks, those where the search is found first.
    pub fn marked_tags<'a>(&self, tags: &'a [TagName]) -> Vec<(&'a TagName, Vec<Range<usize>>)> {
        let mut marked: Vec<_> = tags
            .iter()
            .map(|tag| (tag, self.marks(tag.as_str())))
            .collect();
        // Stable: each group keeps the order of `tags` (`false < true`).
        marked.sort_by_key(|(_, marks)| marks.is_empty());
        marked
    }

    fn matches_search(&self, score: &Score) -> bool {
        let found = |text: &str| !self.marks(text).is_empty();
        self.search.trim().is_empty()
            || found(score.title.as_str())
            || score.tags.iter().any(|tag| found(tag.as_str()))
    }

    fn matches_tags(&self, score: &Score) -> bool {
        if self.tags.is_empty() {
            return true;
        }
        match self.mode {
            Match::All => self.tags.iter().all(|tag| score.has_tag(tag)),
            Match::Any => self.tags.iter().any(|tag| score.has_tag(tag)),
        }
    }

    pub fn matches(&self, score: &Score) -> bool {
        self.matches_search(score) && self.matches_tags(score)
    }

    pub fn is_selected(&self, tag: &TagName) -> bool {
        self.tags.iter().any(|selected| selected.same_as(tag))
    }

    /// Selects `tag`, or deselects it if selected.
    pub fn toggle(&mut self, tag: TagName) {
        if self.is_selected(&tag) {
            self.tags.retain(|selected| !selected.same_as(&tag));
        } else {
            self.tags.push(tag);
            self.tags.sort();
        }
    }

    /// The scores shown, sorted by title.
    pub fn apply<'a>(&self, scores: &'a [Score]) -> Vec<&'a Score> {
        let mut shown: Vec<&Score> = scores.iter().filter(|score| self.matches(score)).collect();
        shown.sort_by(|a, b| a.title.cmp(&b.title).then(a.id.cmp(&b.id)));
        shown
    }

    /// Every tag carried by a score, with its count: those counting at
    /// least one score first, then the others, each group sorted by name.
    pub fn tag_counts(&self, scores: &[Score]) -> Vec<TagCount> {
        let mut tags: Vec<TagName> = Vec::new();
        for tag in scores.iter().flat_map(|score| &score.tags) {
            if !tags.iter().any(|known| known.same_as(tag)) {
                tags.push(tag.clone());
            }
        }
        tags.sort();
        let searched: Vec<&Score> = scores.iter().filter(|s| self.matches_search(s)).collect();
        let mut counts: Vec<TagCount> = tags
            .into_iter()
            .map(|tag| {
                let count = searched
                    .iter()
                    .filter(|score| match self.mode {
                        Match::All => score.has_tag(&tag) && self.matches_tags(score),
                        Match::Any => score.has_tag(&tag),
                    })
                    .count();
                TagCount {
                    selected: self.is_selected(&tag),
                    tag,
                    count,
                }
            })
            .collect();
        // Stable: each group stays sorted by name (`false < true`).
        counts.sort_by_key(|tag| tag.count == 0);
        counts
    }
}

#[cfg(test)]
#[allow(
    clippy::single_range_in_vec_init,
    reason = "marks are lists of ranges, some of one range"
)]
mod tests {
    use super::super::score::tests::score;
    use super::*;
    use std::ops::Range;

    fn tag(name: &str) -> TagName {
        TagName::new(name).unwrap()
    }

    fn library() -> Vec<Score> {
        vec![
            score(1, "Tears in Heaven", &["Clapton", "Folk", "Fingerstyle"]),
            score(2, "Layla", &["Blues", "Clapton"]),
            score(3, "Blackbird", &["Fingerstyle", "Folk"]),
            score(4, "Éléanor", &[]),
        ]
    }

    fn titles(filter: &Filter) -> Vec<String> {
        let scores = library();
        filter
            .apply(&scores)
            .iter()
            .map(|s| s.title.to_string())
            .collect()
    }

    fn filter(tags: &[&str], mode: Match) -> Filter {
        let mut filter = Filter {
            mode,
            ..Filter::default()
        };
        for name in tags {
            filter.toggle(tag(name));
        }
        filter
    }

    #[test]
    fn without_filter_every_score_shows_sorted_by_title() {
        assert_eq!(
            titles(&Filter::default()),
            ["Blackbird", "Éléanor", "Layla", "Tears in Heaven"]
        );
    }

    #[test]
    fn the_search_ignores_case_accents_and_outer_spaces() {
        let search = |text: &str| Filter {
            search: text.into(),
            ..Filter::default()
        };
        assert_eq!(titles(&search(" ELEA ")), ["Éléanor"]);
        assert!(titles(&search("zzz")).is_empty());
    }

    #[test]
    fn the_search_finds_titles_and_tag_names() {
        let search = |text: &str| Filter {
            search: text.into(),
            ..Filter::default()
        };
        assert_eq!(titles(&search("in")), ["Blackbird", "Tears in Heaven"]);
        assert_eq!(titles(&search("CLAP")), ["Layla", "Tears in Heaven"]);
        // The whole text must be in one title or one tag.
        assert!(titles(&search("blues clapton")).is_empty());
    }

    #[test]
    fn all_needs_every_tag_and_any_needs_one() {
        assert_eq!(
            titles(&filter(&["clapton", "Folk"], Match::All)),
            ["Tears in Heaven"]
        );
        assert_eq!(
            titles(&filter(&["Clapton", "folk"], Match::Any)),
            ["Blackbird", "Layla", "Tears in Heaven"]
        );
    }

    #[test]
    fn the_search_and_the_tags_combine() {
        let mut both = filter(&["Folk"], Match::Any);
        both.search = "black".into();
        assert_eq!(titles(&both), ["Blackbird"]);
        let mut by_tag = filter(&["Fingerstyle"], Match::All);
        by_tag.search = "clapton".into();
        assert_eq!(titles(&by_tag), ["Tears in Heaven"]);
    }

    fn marks(search: &str, text: &str) -> Vec<Range<usize>> {
        Filter {
            search: search.into(),
            ..Filter::default()
        }
        .marks(text)
    }

    #[test]
    fn marks_are_every_place_the_search_is_found() {
        assert_eq!(marks("a", "Banana"), [1..2, 3..4, 5..6]);
        assert_eq!(marks(" NA ", "Banana"), [2..4, 4..6]);
        assert!(marks("zzz", "Banana").is_empty());
    }

    #[test]
    fn nothing_is_marked_without_a_search() {
        assert!(marks("", "Banana").is_empty());
        assert!(marks("  ", "Banana").is_empty());
    }

    #[test]
    fn marks_cover_the_original_text_accents_included() {
        // "É" and "é" take two bytes.
        assert_eq!(marks("ele", "Éléanor"), [0..5]);
        // A decomposed accent goes with its letter.
        assert_eq!(marks("e", "Cafe\u{301}!"), [3..6]);
        assert_eq!(marks("É", "e\u{301}e"), [0..3, 3..4]);
    }

    #[test]
    fn marked_tags_put_those_the_search_finds_first() {
        let mut filter = Filter {
            search: "f".into(),
            ..Filter::default()
        };
        let tags = [tag("Clapton"), tag("Fingerstyle"), tag("Folk")];
        let marked = |filter: &Filter| -> Vec<(String, Vec<Range<usize>>)> {
            filter
                .marked_tags(&tags)
                .into_iter()
                .map(|(tag, marks)| (tag.to_string(), marks))
                .collect()
        };
        assert_eq!(
            marked(&filter),
            [
                ("Fingerstyle".into(), vec![0..1]),
                ("Folk".into(), vec![0..1]),
                ("Clapton".into(), vec![]),
            ]
        );
        filter.search.clear();
        assert_eq!(
            marked(&filter),
            [
                ("Clapton".into(), vec![]),
                ("Fingerstyle".into(), vec![]),
                ("Folk".into(), vec![]),
            ]
        );
    }

    #[test]
    fn toggling_selects_then_deselects() {
        let mut filter = filter(&["Folk", "Blues"], Match::All);
        assert_eq!(filter.tags, [tag("Blues"), tag("Folk")]);
        filter.toggle(tag("FOLK"));
        assert_eq!(filter.tags, [tag("Blues")]);
        assert!(!filter.is_selected(&tag("Folk")));
    }

    fn counts(filter: &Filter) -> Vec<(String, usize, bool)> {
        filter
            .tag_counts(&library())
            .into_iter()
            .map(|c| (c.tag.to_string(), c.count, c.selected))
            .collect()
    }

    #[test]
    fn counts_show_what_adding_a_tag_would_leave_in_all_mode() {
        assert_eq!(
            counts(&filter(&["Clapton"], Match::All)),
            [
                ("Blues".into(), 1, false),
                ("Clapton".into(), 2, true),
                ("Fingerstyle".into(), 1, false),
                ("Folk".into(), 1, false),
            ]
        );
    }

    #[test]
    fn counts_show_each_tag_alone_in_any_mode_within_the_search() {
        let mut any = filter(&["Clapton"], Match::Any);
        any.search = "a".into();
        assert_eq!(
            counts(&any),
            [
                ("Blues".into(), 1, false),
                ("Clapton".into(), 2, true),
                ("Fingerstyle".into(), 2, false),
                ("Folk".into(), 2, false),
            ]
        );
    }

    #[test]
    fn tags_counting_no_score_come_last_in_all_mode() {
        assert_eq!(
            counts(&filter(&["Folk"], Match::All)),
            [
                ("Clapton".into(), 1, false),
                ("Fingerstyle".into(), 2, false),
                ("Folk".into(), 2, true),
                ("Blues".into(), 0, false),
            ]
        );
    }

    #[test]
    fn tags_counting_no_score_come_last_in_any_mode_even_selected() {
        let mut any = filter(&["Blues"], Match::Any);
        any.search = "black".into();
        assert_eq!(
            counts(&any),
            [
                ("Fingerstyle".into(), 1, false),
                ("Folk".into(), 1, false),
                ("Blues".into(), 0, true),
                ("Clapton".into(), 0, false),
            ]
        );
    }
}
