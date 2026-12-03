//! Which scores are shown: a title search and a selection of tags.

use serde::{Deserialize, Serialize};

use super::name::{TagName, fold};
use super::score::Score;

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
    fn matches_search(&self, score: &Score) -> bool {
        fold(score.title.as_str()).contains(fold(self.search.trim()).as_str())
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
mod tests {
    use super::super::score::tests::score;
    use super::*;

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
        assert_eq!(titles(&search("in")), ["Tears in Heaven"]);
        assert!(titles(&search("zzz")).is_empty());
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
