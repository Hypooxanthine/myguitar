//! What an import will do, shown to the user for confirmation.
//!
//! Each file found becomes an [`Item`]. Tags come from the subfolders it was
//! found in, plus tags added to all items, plus the [`Suggestion`]s read
//! from its Score header that the user accepts. A new tag close to another
//! one gets a [`Proposal`] to use that other tag instead.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use myguitar_score_header::{Category, Header};
use serde::{Deserialize, Serialize};

use super::name::{TagName, Title};
use super::score::{Fingerprint, Score};
use super::suggestion::{Suggestion, rank, suggest};
use crate::viewer::Page;

/// How far a long step of an import or a reimport has gone, reported as it
/// goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Progress {
    /// Looking through folders: PDF files found so far.
    Searching { found: usize },
    /// Import review: files examined so far, out of `total`.
    Reviewing { done: usize, total: usize },
    /// Confirmed import: selected items handled so far, out of `total`.
    Importing { done: usize, total: usize },
    /// Reimport of several scores: scores handled so far, out of `total`.
    Reimporting { done: usize, total: usize },
}

/// Why a file cannot be imported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    Unreadable(String),
    NotPdf,
}

/// A file offered for import.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub source: PathBuf,
    /// The subfolders between the chosen folder and the file, outermost first.
    pub folders: Vec<String>,
    pub content: Result<Fingerprint, Problem>,
    /// Its Score header: empty when it has no text or cannot be read.
    pub header: Header,
    /// Its First page of music, detected: page 1 when it cannot be read.
    pub first_page_of_music: Page,
}

/// What importing an item would do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    New,
    /// The library, or an earlier item, already holds this content.
    Duplicate {
        of: Title,
    },
    /// A score was imported from the same file, whose content changed since.
    SameSource {
        of: Title,
    },
    Invalid(Problem),
}

/// A file of the import.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub source: PathBuf,
    /// The title made from its file name.
    pub title: Title,
    /// The title printed in its Score header, when it differs.
    pub suggested_title: Option<Title>,
    /// Whether it is imported under its suggested title.
    pub title_used: bool,
    /// The tags taken from its subfolders.
    pub tags: Vec<TagName>,
    /// Tags read from its Score header, but those it already gets.
    pub suggestions: Vec<Suggestion>,
    pub status: Status,
    pub selected: bool,
    pub fingerprint: Option<Fingerprint>,
    pub first_page_of_music: Page,
    header: Header,
}

impl Item {
    /// Duplicates and invalid files can never be imported.
    pub fn can_be_selected(&self) -> bool {
        matches!(self.status, Status::New | Status::SameSource { .. })
    }

    /// The title it will be imported under.
    pub fn final_title(&self) -> &Title {
        match &self.suggested_title {
            Some(title) if self.title_used => title,
            _ => &self.title,
        }
    }

    /// Its folder tags and the suggestions accepted.
    fn own_tags(&self) -> impl Iterator<Item = &TagName> {
        let accepted = self.suggestions.iter().filter(|s| s.accepted);
        self.tags.iter().chain(accepted.map(|s| &s.tag))
    }
}

/// A new tag close to other tags, and the one chosen in its place, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub tag: TagName,
    /// Existing tags first, then other new tags; the closest first.
    pub candidates: Vec<TagName>,
    /// `None`, the default, keeps the tag as it is.
    pub choice: Option<TagName>,
}

/// A new tag of the import and how many selected items carry it.
#[derive(Debug, Clone)]
struct NewTag {
    tag: TagName,
    uses: usize,
}

/// How many Tag suggestions an import shows: those its reader is sure
/// enough of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Relevance {
    /// Markers ("Arranged by", "From"), tunings, capo.
    Few,
    /// Also names found by their place in the layout.
    #[default]
    Balanced,
    /// Also names found loose, and existing tags printed in the title.
    Many,
}

impl Relevance {
    /// The least confidence of a suggestion shown. Values from the R&D
    /// (ADR 0008), to revisit once used on real imports.
    fn threshold(self) -> f32 {
        match self {
            Relevance::Few => 0.8,
            Relevance::Balanced => 0.5,
            Relevance::Many => 0.3,
        }
    }

    /// Whether `suggestion` is shown at this level: sure enough, or
    /// accepted, which the user chose.
    fn shows(self, suggestion: &Suggestion) -> bool {
        suggestion.accepted || suggestion.confidence >= self.threshold()
    }
}

/// A tag suggested for some items of an import, to accept for all of them.
#[derive(Debug, Clone, PartialEq)]
pub struct SuggestedTag {
    pub tag: TagName,
    /// What the tag names, as the first item that knows it tells.
    pub category: Option<Category>,
    /// How many items it is suggested for.
    pub items: usize,
    /// How many of them accepted it.
    pub accepted: usize,
}

/// An import waiting for confirmation.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    items: Vec<Item>,
    extra: Vec<TagName>,
    /// The tags of the library when the import was prepared.
    existing: Vec<TagName>,
    proposals: Vec<Proposal>,
    relevance: Relevance,
    /// Folders or files found but that could not be listed.
    pub unreadable: usize,
}

impl Plan {
    /// Duplicates are found through hash tables built once, so a large
    /// import against a large library stays fast: no score is read again.
    pub fn new(candidates: Vec<Candidate>, scores: &[Score], unreadable: usize) -> Self {
        let known: HashMap<&Fingerprint, &Title> =
            scores.iter().map(|s| (&s.fingerprint, &s.title)).collect();
        let sources: HashMap<String, &Title> = scores
            .iter()
            .map(|s| (same_file_key(&s.source), &s.title))
            .collect();
        let mut earlier: HashMap<Fingerprint, Title> = HashMap::new();
        let mut items: Vec<Item> = Vec::new();
        for candidate in candidates {
            let stem = candidate
                .source
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default();
            let title = Title::from_file_name(&stem);
            let status = match &candidate.content {
                Err(problem) => Status::Invalid(problem.clone()),
                Ok(fingerprint) => {
                    if let Some(of) = known.get(fingerprint) {
                        Status::Duplicate { of: (*of).clone() }
                    } else if let Some(of) = earlier.get(fingerprint) {
                        Status::Duplicate { of: of.clone() }
                    } else {
                        earlier.insert(fingerprint.clone(), title.clone());
                        match sources.get(&same_file_key(&candidate.source)) {
                            Some(of) => Status::SameSource { of: (*of).clone() },
                            None => Status::New,
                        }
                    }
                }
            };
            let mut tags: Vec<TagName> = Vec::new();
            for tag in candidate
                .folders
                .iter()
                .filter_map(|f| TagName::new(f).ok())
            {
                if !tags.iter().any(|kept| kept.same_as(&tag)) {
                    tags.push(tag);
                }
            }
            let suggested_title = match &status {
                Status::New | Status::SameSource { .. } => header_title(&candidate.header, &title),
                _ => None,
            };
            items.push(Item {
                selected: status == Status::New,
                source: candidate.source,
                title,
                suggested_title,
                title_used: false,
                tags,
                suggestions: Vec::new(),
                status,
                fingerprint: candidate.content.ok(),
                first_page_of_music: candidate.first_page_of_music,
                header: candidate.header,
            });
        }
        let mut existing: Vec<TagName> = Vec::new();
        for tag in scores.iter().flat_map(|score| &score.tags) {
            if !existing.iter().any(|known| known.same_as(tag)) {
                existing.push(tag.clone());
            }
        }
        let mut plan = Self {
            items,
            extra: Vec::new(),
            existing,
            proposals: Vec::new(),
            relevance: Relevance::default(),
            unreadable,
        };
        plan.suggest();
        plan.propose();
        plan
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// The tags added to every imported item.
    pub fn extra(&self) -> &[TagName] {
        &self.extra
    }

    pub fn proposals(&self) -> &[Proposal] {
        &self.proposals
    }

    /// The items that will be imported.
    pub fn selected(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(|item| item.selected)
    }

    /// Selects or deselects an item; false if it cannot be selected.
    pub fn toggle(&mut self, index: usize) -> bool {
        match self.items.get_mut(index) {
            Some(item) if item.can_be_selected() => {
                item.selected = !item.selected;
                self.propose();
                true
            }
            _ => false,
        }
    }

    pub fn set_extra(&mut self, tags: Vec<TagName>) {
        self.extra.clear();
        for tag in tags {
            if !self.extra.iter().any(|kept| kept.same_as(&tag)) {
                self.extra.push(tag);
            }
        }
        self.suggest();
        self.propose();
    }

    pub fn relevance(&self) -> Relevance {
        self.relevance
    }

    /// Shows the suggestions of this level: nothing is read again.
    pub fn set_relevance(&mut self, relevance: Relevance) {
        self.relevance = relevance;
    }

    /// Whether some item has Tag suggestions, shown or not.
    pub fn has_suggestions(&self) -> bool {
        self.items.iter().any(|item| !item.suggestions.is_empty())
    }

    /// The suggestions of `item` shown at the relevance level: those sure
    /// enough, and those accepted, which the user chose.
    pub fn suggestions<'a>(&self, item: &'a Item) -> impl Iterator<Item = &'a Suggestion> {
        let relevance = self.relevance;
        item.suggestions.iter().filter(move |s| relevance.shows(s))
    }

    /// Imports item `index` under its suggested title, or under the one
    /// from its file name. False if it has no suggested title.
    pub fn use_title(&mut self, index: usize, used: bool) -> bool {
        match self.items.get_mut(index) {
            Some(item) if item.suggested_title.is_some() => {
                item.title_used = used;
                true
            }
            _ => false,
        }
    }

    /// Imports every item that has a suggested title under it. False if
    /// none has one.
    pub fn use_titles_for_all(&mut self) -> bool {
        let mut found = false;
        for item in &mut self.items {
            if item.suggested_title.is_some() {
                item.title_used = true;
                found = true;
            }
        }
        found
    }

    /// Each tag suggested, once: by category (as an item's suggestions),
    /// then the most suggested first, then by name.
    pub fn suggested_tags(&self) -> Vec<SuggestedTag> {
        let mut out: Vec<SuggestedTag> = Vec::new();
        for suggestion in self.items.iter().flat_map(|item| self.suggestions(item)) {
            let accepted = usize::from(suggestion.accepted);
            match out.iter_mut().find(|s| s.tag.same_as(&suggestion.tag)) {
                Some(kept) => {
                    kept.items += 1;
                    kept.accepted += accepted;
                    kept.category = kept.category.or(suggestion.category);
                }
                None => out.push(SuggestedTag {
                    tag: suggestion.tag.clone(),
                    category: suggestion.category,
                    items: 1,
                    accepted,
                }),
            }
        }
        out.sort_by(|a, b| {
            (rank(a.category), b.items, &a.tag).cmp(&(rank(b.category), a.items, &b.tag))
        });
        out
    }

    /// Accepts or refuses the suggestion `tag` for item `index`. False if
    /// the item has no such suggestion.
    pub fn accept(&mut self, index: usize, tag: &TagName, accepted: bool) -> bool {
        let relevance = self.relevance;
        let suggestion = self.items.get_mut(index).and_then(|item| {
            item.suggestions
                .iter_mut()
                .find(|s| relevance.shows(s) && s.tag.same_as(tag))
        });
        let Some(suggestion) = suggestion else {
            return false;
        };
        suggestion.accepted = accepted;
        self.propose();
        true
    }

    /// Accepts the suggestion `tag` for every item that has it. False if
    /// none has it.
    pub fn accept_for_all(&mut self, tag: &TagName) -> bool {
        let mut found = false;
        let relevance = self.relevance;
        for suggestion in self.items.iter_mut().flat_map(|item| &mut item.suggestions) {
            if relevance.shows(suggestion) && suggestion.tag.same_as(tag) {
                suggestion.accepted = true;
                found = true;
            }
        }
        self.propose();
        found
    }

    /// Reads again the suggestions of the items that can be imported,
    /// against the library's tags and the import's own (folders, extra),
    /// keeping those accepted.
    fn suggest(&mut self) {
        let mut existing = self.existing.clone();
        let own = self.items.iter().flat_map(|item| &item.tags);
        for tag in own.chain(&self.extra) {
            if !existing.iter().any(|known| known.same_as(tag)) {
                existing.push(tag.clone());
            }
        }
        for item in &mut self.items {
            if !item.can_be_selected() {
                continue;
            }
            let gets = |tag: &TagName| item.tags.iter().chain(&self.extra).any(|t| t.same_as(tag));
            let accepted: Vec<TagName> = item
                .suggestions
                .iter()
                .filter(|s| s.accepted)
                .map(|s| s.tag.clone())
                .collect();
            let mut suggestions = suggest(&item.header, &existing);
            suggestions.retain(|s| !gets(&s.tag));
            for suggestion in &mut suggestions {
                suggestion.accepted = accepted.iter().any(|tag| tag.same_as(&suggestion.tag));
            }
            item.suggestions = suggestions;
        }
    }

    /// Uses `choice` in place of `tag`, or keeps `tag` with `None`.
    /// False if `tag` has no proposal or `choice` is not one of its candidates.
    pub fn choose(&mut self, tag: &TagName, choice: Option<TagName>) -> bool {
        let Some(proposal) = self.proposals.iter_mut().find(|p| p.tag.same_as(tag)) else {
            return false;
        };
        let choice = match choice {
            None => None,
            Some(choice) => match proposal.candidates.iter().find(|c| c.same_as(&choice)) {
                Some(candidate) => Some(candidate.clone()),
                None => return false,
            },
        };
        proposal.choice = choice;
        true
    }

    /// The tags `item` will get: its own, the suggestions accepted and the
    /// extra ones, after the proposals chosen, as the library already spells
    /// them.
    pub fn final_tags(&self, item: &Item) -> Vec<TagName> {
        let mut tags: Vec<TagName> = Vec::new();
        for tag in item.own_tags().chain(&self.extra) {
            let tag = self.resolve(tag);
            if !tags.iter().any(|kept| kept.same_as(&tag)) {
                tags.push(tag);
            }
        }
        tags.sort();
        tags
    }

    /// Follows the chosen proposals from `tag`. They only lead to an
    /// existing tag or to a more used new one, so they never loop; the
    /// bound is a safety net.
    fn resolve(&self, tag: &TagName) -> TagName {
        let mut current = tag.clone();
        for _ in 0..=self.proposals.len() {
            let next = self
                .proposals
                .iter()
                .find(|p| p.tag.same_as(&current))
                .and_then(|p| p.choice.clone());
            match next {
                Some(next) => current = next,
                None => break,
            }
        }
        let spelled = self
            .existing
            .iter()
            .chain(self.new_tags().iter().map(|new| &new.tag))
            .find(|known| known.same_as(&current))
            .cloned();
        spelled.unwrap_or(current)
    }

    /// Tags of the selected items and extra tags that the library lacks.
    fn new_tags(&self) -> Vec<NewTag> {
        let selected = self.selected().count();
        let mut new: Vec<NewTag> = Vec::new();
        let uses = self
            .selected()
            .flat_map(|item| item.own_tags().map(|tag| (tag, 1)))
            .chain(self.extra.iter().map(|tag| (tag, selected)));
        for (tag, count) in uses {
            if self.existing.iter().any(|known| known.same_as(tag)) {
                continue;
            }
            match new.iter_mut().find(|known| known.tag.same_as(tag)) {
                Some(known) => known.uses += count,
                None => new.push(NewTag {
                    tag: tag.clone(),
                    uses: count,
                }),
            }
        }
        new.sort_by(|a, b| a.tag.cmp(&b.tag));
        new
    }

    /// Recomputes the proposals, keeping the choices still possible.
    fn propose(&mut self) {
        let previous = std::mem::take(&mut self.proposals);
        let new = self.new_tags();
        for tag in &new {
            let closest = |candidates: &mut Vec<TagName>| {
                candidates.sort_by(|a, b| {
                    let (da, db) = (tag.tag.distance(a), tag.tag.distance(b));
                    da.cmp(&db).then_with(|| a.cmp(b))
                });
            };
            let mut existing: Vec<TagName> = self
                .existing
                .iter()
                .filter(|known| tag.tag.is_similar_to(known))
                .cloned()
                .collect();
            closest(&mut existing);
            // Between two new tags, the less used one gives way.
            let mut others: Vec<TagName> = new
                .iter()
                .filter(|other| {
                    tag.tag.is_similar_to(&other.tag)
                        && (other.uses > tag.uses
                            || (other.uses == tag.uses && other.tag < tag.tag))
                })
                .map(|other| other.tag.clone())
                .collect();
            closest(&mut others);
            existing.extend(others);
            let candidates = existing;
            if candidates.is_empty() {
                continue;
            }
            // A new proposal keeps the tag: the user may have typed it on purpose.
            let choice = previous
                .iter()
                .find(|p| p.tag.same_as(&tag.tag))
                .and_then(|old| old.choice.as_ref())
                .and_then(|chosen| candidates.iter().find(|c| c.same_as(chosen)))
                .cloned();
            self.proposals.push(Proposal {
                tag: tag.tag.clone(),
                candidates,
                choice,
            });
        }
    }
}

/// Windows paths ignore case: two spellings of a path are the same file.
fn same_file_key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

/// The title printed in `header`, unless it is `from_file` with another
/// case, accents or punctuation.
fn header_title(header: &Header, from_file: &Title) -> Option<Title> {
    let printed = Title::new(&header.title.as_ref()?.text).ok()?;
    let key = |title: &Title| -> String {
        super::name::fold(title.as_str())
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect()
    };
    (key(&printed) != key(from_file)).then_some(printed)
}

#[cfg(test)]
mod tests {
    use myguitar_score_header::Unit;

    use super::super::score::tests::score;
    use super::*;
    use Category::*;

    fn tag(name: &str) -> TagName {
        TagName::new(name).unwrap()
    }

    fn tags(names: &[&str]) -> Vec<TagName> {
        names.iter().map(|name| tag(name)).collect()
    }

    fn file(path: &str, folders: &[&str], content: &str) -> Candidate {
        Candidate {
            source: PathBuf::from(path),
            folders: folders.iter().map(|f| f.to_string()).collect(),
            content: Ok(Fingerprint::of(content.as_bytes())),
            header: Header::default(),
            first_page_of_music: Page::FIRST,
        }
    }

    /// A file whose Score header holds these units, as (text, category).
    fn headed(
        path: &str,
        folders: &[&str],
        content: &str,
        units: &[(&str, Option<Category>)],
    ) -> Candidate {
        let units = units
            .iter()
            .map(|&(text, category)| Unit {
                text: text.to_owned(),
                category,
                confidence: 0.9,
            })
            .collect();
        Candidate {
            header: Header { title: None, units },
            first_page_of_music: Page::FIRST,
            ..file(path, folders, content)
        }
    }

    /// The suggestions of item `index`, as (tag, accepted).
    fn suggested(plan: &Plan, index: usize) -> Vec<(String, bool)> {
        plan.items()[index]
            .suggestions
            .iter()
            .map(|s| (s.tag.to_string(), s.accepted))
            .collect()
    }

    fn library() -> Vec<Score> {
        let mut layla = score(1, "Layla", &["Blues", "Clapton", "Folk"]);
        layla.source = PathBuf::from("C:/Old/Layla.pdf");
        vec![layla]
    }

    fn statuses(plan: &Plan) -> Vec<(String, Status, bool)> {
        plan.items()
            .iter()
            .map(|i| (i.title.to_string(), i.status.clone(), i.selected))
            .collect()
    }

    #[test]
    fn each_file_gets_a_status_and_only_new_ones_are_selected() {
        let layla_content = library()[0].fingerprint.clone();
        let candidates = vec![
            file("C:/In/Wonderful Tonight.pdf", &[], "a"),
            Candidate {
                content: Ok(layla_content),
                ..file("C:/In/Layla copy.pdf", &[], "")
            },
            file("C:/In/Again.pdf", &[], "a"),
            file("c:/old/LAYLA.pdf", &[], "changed"),
            Candidate {
                content: Err(Problem::NotPdf),
                ..file("C:/In/notes.pdf", &[], "")
            },
        ];
        let plan = Plan::new(candidates, &library(), 2);
        let title = |name: &str| Title::new(name).unwrap();
        assert_eq!(
            statuses(&plan),
            [
                ("Wonderful Tonight".into(), Status::New, true),
                (
                    "Layla copy".into(),
                    Status::Duplicate { of: title("Layla") },
                    false
                ),
                (
                    "Again".into(),
                    Status::Duplicate {
                        of: title("Wonderful Tonight")
                    },
                    false
                ),
                (
                    "LAYLA".into(),
                    Status::SameSource { of: title("Layla") },
                    false
                ),
                ("notes".into(), Status::Invalid(Problem::NotPdf), false),
            ]
        );
        assert_eq!(plan.unreadable, 2);
    }

    #[test]
    fn only_new_and_same_source_items_can_be_toggled() {
        let mut plan = Plan::new(
            vec![
                file("C:/a.pdf", &[], "a"),
                file("C:/b.pdf", &[], "a"),
                file("C:/Old/Layla.pdf", &[], "b"),
            ],
            &library(),
            0,
        );
        assert!(plan.toggle(0));
        assert!(!plan.items()[0].selected);
        assert!(!plan.toggle(1), "duplicate");
        assert!(plan.toggle(2), "same source");
        assert!(!plan.toggle(9), "no such item");
        let selected: Vec<String> = plan.selected().map(|i| i.title.to_string()).collect();
        assert_eq!(selected, ["Layla"]);
    }

    #[test]
    fn subfolders_give_tags_once_and_bad_folder_names_none() {
        let long = "x".repeat(60);
        let plan = Plan::new(
            vec![file(
                "C:/In/a.pdf",
                &["Blues", long.as_str(), "blues", "Delta"],
                "a",
            )],
            &[],
            0,
        );
        assert_eq!(plan.items()[0].tags, tags(&["Blues", "Delta"]));
    }

    #[test]
    fn final_tags_use_the_library_spelling_and_add_extra_tags() {
        let mut plan = Plan::new(
            vec![file("C:/In/a.pdf", &["BLUES", "Delta"], "a")],
            &library(),
            0,
        );
        plan.set_extra(tags(&["clapton", "Acoustic", "acoustic"]));
        assert_eq!(plan.extra(), tags(&["clapton", "Acoustic"]));
        assert_eq!(
            plan.final_tags(&plan.items()[0]),
            tags(&["Acoustic", "Blues", "Clapton", "Delta"])
        );
    }

    #[test]
    fn new_tags_close_to_existing_ones_are_proposed_closest_first_and_kept() {
        let mut existing = library();
        existing.push(score(2, "Other", &["Folky"]));
        let plan = Plan::new(
            vec![file("C:/In/a.pdf", &["Folks", "Bules", "Jazz"], "a")],
            &existing,
            0,
        );
        assert_eq!(
            plan.proposals(),
            [
                Proposal {
                    tag: tag("Bules"),
                    candidates: tags(&["Blues"]),
                    choice: None,
                },
                Proposal {
                    tag: tag("Folks"),
                    candidates: tags(&["Folk", "Folky"]),
                    choice: None,
                },
            ]
        );
        assert_eq!(
            plan.final_tags(&plan.items()[0]),
            tags(&["Bules", "Folks", "Jazz"])
        );
    }

    #[test]
    fn a_proposal_can_be_declined_or_changed() {
        let mut existing = library();
        existing.push(score(2, "Other", &["Folky"]));
        let mut plan = Plan::new(vec![file("C:/In/a.pdf", &["Folks"], "a")], &existing, 0);
        assert!(plan.choose(&tag("folks"), Some(tag("folky"))));
        assert_eq!(plan.final_tags(&plan.items()[0]), tags(&["Folky"]));
        assert!(plan.choose(&tag("Folks"), None));
        assert_eq!(plan.final_tags(&plan.items()[0]), tags(&["Folks"]));
        assert!(
            !plan.choose(&tag("Folks"), Some(tag("Blues"))),
            "not a candidate"
        );
        assert!(!plan.choose(&tag("Jazz"), None), "no proposal");
        // Choices survive a change of the extra tags.
        assert!(plan.choose(&tag("Folks"), Some(tag("Folk"))));
        plan.set_extra(tags(&["Live"]));
        assert_eq!(plan.proposals()[0].choice, Some(tag("Folk")));
    }

    #[test]
    fn the_less_used_of_two_close_new_tags_gives_way() {
        let mut plan = Plan::new(
            vec![
                file("C:/In/Blues/a.pdf", &["Blues"], "a"),
                file("C:/In/Blues/b.pdf", &["Blues"], "b"),
                file("C:/In/Bules/c.pdf", &["Bules"], "c"),
            ],
            &[],
            0,
        );
        assert_eq!(plan.proposals().len(), 1);
        assert_eq!(plan.proposals()[0].tag, tag("Bules"));
        assert_eq!(plan.final_tags(&plan.items()[2]), tags(&["Bules"]));
        // Equal use: the first by name stays.
        plan.toggle(0);
        assert_eq!(plan.proposals()[0].tag, tag("Bules"));
        plan.toggle(1);
        assert!(plan.proposals().is_empty(), "Blues is no longer used");
    }

    #[test]
    fn extra_tags_are_compared_too_and_count_for_every_item() {
        let mut plan = Plan::new(
            vec![
                file(
                    "C:/In/Folks/Fingerstyle/a.pdf",
                    &["Folks", "Fingerstyle"],
                    "a",
                ),
                file("C:/In/b.pdf", &[], "b"),
            ],
            &library(),
            0,
        );
        // Fingerstyle: 1 use + 2 as an extra tag; Fingerstyl: 2.
        plan.set_extra(tags(&["Fingerstyl", "Fingerstyle"]));
        let proposed: Vec<(String, Vec<TagName>)> = plan
            .proposals()
            .iter()
            .map(|p| (p.tag.to_string(), p.candidates.clone()))
            .collect();
        assert_eq!(
            proposed,
            [
                ("Fingerstyl".into(), tags(&["Fingerstyle"])),
                ("Folks".into(), tags(&["Folk"])),
            ]
        );
        assert_eq!(
            plan.final_tags(&plan.items()[1]),
            tags(&["Fingerstyl", "Fingerstyle"])
        );
    }

    #[test]
    fn new_tags_differing_by_case_share_the_first_spelling() {
        let plan = Plan::new(
            vec![
                file("C:/In/a.pdf", &["Delta"], "a"),
                file("C:/In/b.pdf", &["DELTA"], "b"),
            ],
            &[],
            0,
        );
        assert!(plan.proposals().is_empty());
        assert_eq!(plan.final_tags(&plan.items()[1]), tags(&["Delta"]));
    }

    #[test]
    fn suggestions_prefer_the_library_and_the_import_own_tags_and_start_unaccepted() {
        let mut plan = Plan::new(
            vec![
                headed(
                    "C:/In/a.pdf",
                    &[],
                    "a",
                    &[
                        ("clapton", Some(Composer)),
                        ("Live", None),
                        ("Corin Ashby", Some(Arranger)),
                    ],
                ),
                file("C:/In/Delta/b.pdf", &["Delta"], "b"),
                headed("C:/In/c.pdf", &[], "c", &[("delta", None)]),
            ],
            &library(),
            0,
        );
        assert_eq!(
            suggested(&plan, 0),
            [
                ("Clapton".into(), false),
                ("Corin Ashby".into(), false),
                ("Live".into(), false)
            ]
        );
        assert_eq!(suggested(&plan, 2), [("Delta".into(), false)]);
        // Tags added to all are existing tags too, and the choices are kept.
        assert!(plan.accept(0, &tag("corin ashby"), true));
        plan.set_extra(tags(&["LIVE"]));
        assert_eq!(
            suggested(&plan, 0),
            [("Clapton".into(), false), ("Corin Ashby".into(), true)]
        );
    }

    #[test]
    fn a_suggestion_the_item_already_gets_is_not_shown() {
        let mut plan = Plan::new(
            vec![headed(
                "C:/In/Blues/a.pdf",
                &["Blues"],
                "a",
                &[("BLUES", None), ("Acoustic", None)],
            )],
            &[],
            0,
        );
        assert_eq!(suggested(&plan, 0), [("Acoustic".into(), false)]);
        plan.set_extra(tags(&["acoustic"]));
        assert!(suggested(&plan, 0).is_empty());
    }

    #[test]
    fn items_that_cannot_be_imported_get_no_suggestion() {
        let plan = Plan::new(
            vec![
                headed("C:/In/a.pdf", &[], "a", &[("Acoustic", None)]),
                headed("C:/In/b.pdf", &[], "a", &[("Acoustic", None)]),
            ],
            &[],
            0,
        );
        assert_eq!(suggested(&plan, 0).len(), 1);
        assert!(suggested(&plan, 1).is_empty(), "duplicate");
    }

    #[test]
    fn an_accepted_suggestion_is_a_tag_of_its_item_only() {
        let units = [("Corin Ashby", Some(Arranger)), ("Drop D", Some(Tuning))];
        let mut plan = Plan::new(
            vec![
                headed("C:/In/a.pdf", &[], "a", &units),
                headed("C:/In/b.pdf", &[], "b", &units),
            ],
            &library(),
            0,
        );
        assert!(plan.final_tags(&plan.items()[0]).is_empty());
        assert!(plan.accept(0, &tag("drop d"), true));
        assert_eq!(plan.final_tags(&plan.items()[0]), tags(&["Drop D"]));
        assert!(plan.final_tags(&plan.items()[1]).is_empty());
        assert!(plan.accept(0, &tag("Drop D"), false));
        assert!(plan.final_tags(&plan.items()[0]).is_empty());
        assert!(!plan.accept(0, &tag("Blues"), true), "not suggested");
        assert!(!plan.accept(9, &tag("Drop D"), true), "no such item");
    }

    #[test]
    fn a_suggestion_is_accepted_for_all_the_items_that_have_it() {
        let mut plan = Plan::new(
            vec![
                headed("C:/In/a.pdf", &[], "a", &[("Drop D", Some(Tuning))]),
                headed("C:/In/b.pdf", &[], "b", &[("Capo 2", Some(Capo))]),
                headed("C:/In/c.pdf", &[], "c", &[("drop d", Some(Tuning))]),
            ],
            &[],
            0,
        );
        assert!(plan.accept_for_all(&tag("DROP D")));
        assert_eq!(suggested(&plan, 0), [("Drop D".into(), true)]);
        assert_eq!(suggested(&plan, 1), [("Capo 2".into(), false)]);
        assert_eq!(suggested(&plan, 2), [("drop d".into(), true)]);
        assert!(!plan.accept_for_all(&tag("Blues")), "not suggested");
    }

    #[test]
    fn the_suggested_tags_count_their_items_in_the_order_of_their_categories() {
        let mut plan = Plan::new(
            vec![
                headed(
                    "C:/In/a.pdf",
                    &[],
                    "a",
                    &[("Live", None), ("Drop D", Some(Tuning))],
                ),
                headed(
                    "C:/In/b.pdf",
                    &[],
                    "b",
                    &[("drop d", None), ("Acoustic", None)],
                ),
                headed(
                    "C:/In/c.pdf",
                    &[],
                    "c",
                    &[("Acoustic", None), ("Corin Ashby", Some(Arranger))],
                ),
            ],
            &[],
            0,
        );
        plan.accept(0, &tag("Drop D"), true);
        plan.accept_for_all(&tag("Corin Ashby"));
        let suggested = |plan: &Plan| -> Vec<(String, Option<Category>, usize, usize)> {
            plan.suggested_tags()
                .into_iter()
                .map(|s| (s.tag.to_string(), s.category, s.items, s.accepted))
                .collect()
        };
        assert_eq!(
            suggested(&plan),
            [
                ("Corin Ashby".into(), Some(Arranger), 1, 1),
                ("Drop D".into(), Some(Tuning), 2, 1),
                ("Acoustic".into(), None, 2, 0),
                ("Live".into(), None, 1, 0),
            ]
        );
    }

    /// The tags shown for item `index`, as (tag, accepted).
    fn shown(plan: &Plan, index: usize) -> Vec<(String, bool)> {
        plan.suggestions(&plan.items()[index])
            .map(|s| (s.tag.to_string(), s.accepted))
            .collect()
    }

    #[test]
    fn the_relevance_level_hides_the_suggestions_below_its_confidence() {
        let unit = |text: &str, confidence| Unit {
            text: text.to_owned(),
            category: None,
            confidence,
        };
        let header = Header {
            title: None,
            units: vec![unit("Sure", 0.8), unit("Likely", 0.5), unit("Loose", 0.3)],
        };
        let candidates = vec![
            Candidate {
                header: header.clone(),
                ..file("C:/In/a.pdf", &[], "a")
            },
            Candidate {
                header,
                ..file("C:/In/b.pdf", &[], "b")
            },
        ];
        let mut plan = Plan::new(candidates, &[], 0);
        assert_eq!(plan.relevance(), Relevance::Balanced);
        let names = |plan: &Plan| -> Vec<String> {
            shown(plan, 0).into_iter().map(|(tag, _)| tag).collect()
        };
        assert_eq!(names(&plan), ["Sure", "Likely"]);
        plan.set_relevance(Relevance::Many);
        assert_eq!(names(&plan), ["Sure", "Likely", "Loose"]);
        assert!(plan.accept(0, &tag("Loose"), true));
        plan.set_relevance(Relevance::Few);
        // An accepted suggestion stays, as the user chose it.
        assert_eq!(
            shown(&plan, 0),
            [("Sure".into(), false), ("Loose".into(), true)]
        );
        assert_eq!(plan.final_tags(&plan.items()[0]), tags(&["Loose"]));
        assert_eq!(shown(&plan, 1), [("Sure".into(), false)]);
        // Hidden suggestions are neither counted nor accepted.
        let counted: Vec<(String, usize)> = plan
            .suggested_tags()
            .into_iter()
            .map(|s| (s.tag.to_string(), s.items))
            .collect();
        assert_eq!(counted, [("Sure".into(), 2), ("Loose".into(), 1)]);
        assert!(!plan.accept(1, &tag("Likely"), true));
        assert!(plan.accept_for_all(&tag("Loose")));
        assert_eq!(shown(&plan, 1), [("Sure".into(), false)]);
        assert!(plan.final_tags(&plan.items()[1]).is_empty());
        assert!(!plan.accept_for_all(&tag("Likely")));
        assert!(plan.has_suggestions());
        assert!(!Plan::new(vec![file("C:/In/c.pdf", &[], "c")], &[], 0).has_suggestions());
    }

    /// A file whose Score header prints `title`.
    fn titled(path: &str, content: &str, title: &str) -> Candidate {
        let title = myguitar_score_header::Title {
            text: title.to_owned(),
            confidence: 0.9,
        };
        Candidate {
            header: Header {
                title: Some(title),
                units: Vec::new(),
            },
            ..file(path, &[], content)
        }
    }

    /// The suggested title of each item, as (title, suggestion, used).
    fn titles(plan: &Plan) -> Vec<(String, Option<String>, bool)> {
        plan.items()
            .iter()
            .map(|item| {
                let suggested = item.suggested_title.as_ref().map(ToString::to_string);
                (item.final_title().to_string(), suggested, item.title_used)
            })
            .collect()
    }

    #[test]
    fn the_title_printed_in_the_header_is_suggested_unless_it_is_the_file_name() {
        let plan = Plan::new(
            vec![
                titled("C:/In/lanterns.pdf", "a", "Lanterns of Avel"),
                titled("C:/In/Etude No 2.pdf", "b", "ÉTUDE no. 2"),
                file("C:/In/c.pdf", &[], "c"),
                titled("C:/In/d.pdf", "a", "Duplicate"),
            ],
            &[],
            0,
        );
        assert_eq!(
            titles(&plan),
            [
                ("lanterns".into(), Some("Lanterns of Avel".into()), false),
                ("Etude No 2".into(), None, false),
                ("c".into(), None, false),
                ("d".into(), None, false),
            ]
        );
    }

    #[test]
    fn a_suggested_title_is_used_per_item_or_for_all() {
        let mut plan = Plan::new(
            vec![
                titled("C:/In/a.pdf", "a", "Lanterns of Avel"),
                file("C:/In/b.pdf", &[], "b"),
                titled("C:/In/c.pdf", "c", "Quiet  Harbour"),
            ],
            &[],
            0,
        );
        assert!(plan.use_title(2, true));
        assert_eq!(plan.items()[2].final_title().as_str(), "Quiet Harbour");
        assert!(!plan.use_title(1, true), "no suggestion");
        assert!(!plan.use_title(9, true), "no such item");
        assert!(plan.use_titles_for_all());
        assert_eq!(
            titles(&plan),
            [
                (
                    "Lanterns of Avel".into(),
                    Some("Lanterns of Avel".into()),
                    true
                ),
                ("b".into(), None, false),
                ("Quiet Harbour".into(), Some("Quiet Harbour".into()), true),
            ]
        );
        assert!(plan.use_title(0, false));
        assert_eq!(plan.items()[0].final_title().as_str(), "a");
        let mut none = Plan::new(vec![file("C:/In/b.pdf", &[], "b")], &[], 0);
        assert!(!none.use_titles_for_all());
    }

    #[test]
    fn an_accepted_new_tag_goes_through_similar_tags() {
        let ashby = [("Corin Ashby", Some(Arranger))];
        let mut plan = Plan::new(
            vec![
                headed("C:/In/a.pdf", &[], "a", &[("Corin Ashbey", Some(Arranger))]),
                headed("C:/In/b.pdf", &[], "b", &ashby),
                headed("C:/In/c.pdf", &[], "c", &ashby),
            ],
            &[],
            0,
        );
        assert!(plan.accept_for_all(&tag("Corin Ashby")));
        assert!(plan.proposals().is_empty());
        assert!(plan.accept(0, &tag("Corin Ashbey"), true));
        assert_eq!(
            plan.proposals(),
            [Proposal {
                tag: tag("Corin Ashbey"),
                candidates: tags(&["Corin Ashby"]),
                choice: None,
            }]
        );
        assert!(plan.choose(&tag("Corin Ashbey"), Some(tag("Corin Ashby"))));
        assert_eq!(plan.final_tags(&plan.items()[0]), tags(&["Corin Ashby"]));
    }
}
