//! What an import will do, shown to the user for confirmation.
//!
//! Each file found becomes an [`Item`]. Tags come from the subfolders it was
//! found in, plus tags added to all items. A new tag close to another one
//! gets a [`Proposal`] to use that other tag instead.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::name::{TagName, Title};
use super::score::{Fingerprint, Score};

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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub source: PathBuf,
    /// The subfolders between the chosen folder and the file, outermost first.
    pub folders: Vec<String>,
    pub content: Result<Fingerprint, Problem>,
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub source: PathBuf,
    pub title: Title,
    /// The tags taken from its subfolders.
    pub tags: Vec<TagName>,
    pub status: Status,
    pub selected: bool,
    pub fingerprint: Option<Fingerprint>,
}

impl Item {
    /// Duplicates and invalid files can never be imported.
    pub fn can_be_selected(&self) -> bool {
        matches!(self.status, Status::New | Status::SameSource { .. })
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

/// An import waiting for confirmation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    items: Vec<Item>,
    extra: Vec<TagName>,
    /// The tags of the library when the import was prepared.
    existing: Vec<TagName>,
    proposals: Vec<Proposal>,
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
            items.push(Item {
                selected: status == Status::New,
                source: candidate.source,
                title,
                tags,
                status,
                fingerprint: candidate.content.ok(),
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
            unreadable,
        };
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
        self.propose();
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

    /// The tags `item` will get: its own and the extra ones, after the
    /// proposals chosen, as the library already spells them.
    pub fn final_tags(&self, item: &Item) -> Vec<TagName> {
        let mut tags: Vec<TagName> = Vec::new();
        for tag in item.tags.iter().chain(&self.extra) {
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
            .flat_map(|item| item.tags.iter().map(|tag| (tag, 1)))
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

#[cfg(test)]
mod tests {
    use super::super::score::tests::score;
    use super::*;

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
        }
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
}
