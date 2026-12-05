//! The library as the UI sees it: its actions and its view.

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use myguitar_core::library::{
    Category, Files, Library, LibraryError, Order, Problem, Progress, Relevance, ScoreId,
    SelectMode, Status, Suggestion, TagName, TagOrder,
};
use myguitar_core::viewer::Pdf;
use serde::{Deserialize, Serialize};

/// What the computer's desktop does for the library.
pub trait Desktop {
    /// Opens a file with its default application.
    fn open(&self, path: &Path) -> Result<(), String>;
    /// Shows a file selected in the file explorer.
    fn reveal(&self, path: &Path) -> Result<(), String>;
}

/// A library request from the UI.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum LibraryAction {
    SetSearch {
        text: String,
    },
    ToggleTag {
        tag: String,
    },
    ClearTags,
    SetOrder {
        order: Order,
    },
    SetTagOrder {
        order: TagOrder,
    },
    /// A click on a score, with or without Ctrl and Shift.
    Select {
        id: u64,
        mode: SelectMode,
    },
    SelectAll,
    ClearSelection,
    /// Opens the stored PDF of a score with its default application.
    OpenInDefaultApp {
        id: u64,
    },
    RevealSource {
        id: u64,
    },
    RenameScore {
        id: u64,
        title: String,
    },
    SetScoreTags {
        id: u64,
        tags: Vec<String>,
    },
    DeleteSelected,
    RemoveAllTagsSelected,
    AddTagsSelected {
        tags: Vec<String>,
    },
    ReimportSelected,
    RenameTag {
        from: String,
        to: String,
    },
    ConfirmMerge,
    CancelMerge,
    DeleteTag {
        tag: String,
    },
    /// Files and folders picked or dropped by the user.
    PrepareImport {
        paths: Vec<String>,
    },
    ToggleImportItem {
        index: usize,
    },
    SetImportTags {
        tags: Vec<String>,
    },
    /// Uses `choice` in place of the new tag `tag`; `None` keeps it.
    ChooseTag {
        tag: String,
        choice: Option<String>,
    },
    /// Accepts or refuses the Tag suggestion `tag` of item `index`.
    AcceptSuggestion {
        index: usize,
        tag: String,
        accepted: bool,
    },
    /// Accepts the Tag suggestion `tag` for every item that has it.
    AcceptSuggestionForAll {
        tag: String,
    },
    /// Imports item `index` under the title printed in its Score header,
    /// or under the one from its file name.
    UseImportTitle {
        index: usize,
        used: bool,
    },
    /// Imports every item under the title printed in its header, if any.
    UseImportTitles,
    /// Shows the Tag suggestions of this relevance level.
    SetRelevance {
        relevance: Relevance,
    },
    ConfirmImport,
    CancelImport,
    DismissNotice,
}

/// Why a library action failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LibraryFailure {
    #[error(transparent)]
    Library(#[from] LibraryError),
    #[error("{0}")]
    Desktop(String),
}

/// Applies `action` to the library; an import reads Score headers through
/// `pdf`. An import or a reimport reports through `progress`.
pub fn apply<F: Files>(
    library: &mut Library<F>,
    desktop: &dyn Desktop,
    pdf: &dyn Pdf,
    action: LibraryAction,
    progress: &mut dyn FnMut(Progress),
) -> Result<(), LibraryFailure> {
    use LibraryAction as A;
    match action {
        A::SetSearch { text } => library.set_search(text),
        A::ToggleTag { tag } => library.toggle_tag(&tag)?,
        A::ClearTags => library.clear_tags(),
        A::SetOrder { order } => library.set_order(order),
        A::SetTagOrder { order } => library.set_tag_order(order),
        A::Select { id, mode } => library.select(ScoreId(id), mode)?,
        A::SelectAll => library.select_all(),
        A::ClearSelection => library.clear_selection(),
        A::OpenInDefaultApp { id } => {
            let path = library.path_of(ScoreId(id))?;
            desktop.open(&path).map_err(LibraryFailure::Desktop)?;
            library.opened(ScoreId(id), unix_now())?;
        }
        A::RevealSource { id } => {
            let source = library.source_of(ScoreId(id))?;
            if !source.exists() {
                return Err(LibraryFailure::Desktop(format!(
                    "The source file is gone: {}",
                    source.display()
                )));
            }
            desktop.reveal(source).map_err(LibraryFailure::Desktop)?;
        }
        A::RenameScore { id, title } => library.rename(ScoreId(id), &title)?,
        A::SetScoreTags { id, tags } => library.set_tags(ScoreId(id), &tags)?,
        A::DeleteSelected => library.delete_selected()?,
        A::RemoveAllTagsSelected => library.remove_all_tags_selected()?,
        A::AddTagsSelected { tags } => library.add_tags_selected(&tags)?,
        A::ReimportSelected => library.reimport_selected(pdf, progress)?,
        A::RenameTag { from, to } => library.rename_tag(&from, &to)?,
        A::ConfirmMerge => library.confirm_merge()?,
        A::CancelMerge => library.cancel_merge(),
        A::DeleteTag { tag } => library.delete_tag(&tag)?,
        A::PrepareImport { paths } => {
            let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
            library.prepare_import(&paths, pdf, progress)?;
        }
        A::ToggleImportItem { index } => library.toggle_import(index)?,
        A::SetImportTags { tags } => library.set_import_tags(&tags)?,
        A::ChooseTag { tag, choice } => library.choose_tag(&tag, choice.as_deref())?,
        A::AcceptSuggestion {
            index,
            tag,
            accepted,
        } => library.accept_suggestion(index, &tag, accepted)?,
        A::AcceptSuggestionForAll { tag } => library.accept_suggestion_for_all(&tag)?,
        A::UseImportTitle { index, used } => library.use_import_title(index, used)?,
        A::UseImportTitles => library.use_import_titles()?,
        A::SetRelevance { relevance } => library.set_import_relevance(relevance)?,
        A::ConfirmImport => library.confirm_import(unix_now(), progress)?,
        A::CancelImport => library.cancel_import(),
        A::DismissNotice => library.dismiss_notice(),
    }
    Ok(())
}

/// Seconds since 1970-01-01 UTC; 0 if the clock is set before.
pub(crate) fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// Everything the library shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryView {
    /// Where the library is stored.
    pub location: String,
    /// Why the library is read-only, if it is.
    pub broken: Option<String>,
    pub search: String,
    pub order: Order,
    pub tag_order: TagOrder,
    /// Every tag, sorted by the tag order.
    pub tags: Vec<TagView>,
    /// How many scores the library holds.
    pub total: usize,
    /// The scores the filter lets through, sorted by the order.
    pub scores: Vec<ScoreView>,
    /// The outcome of the last import or reimport.
    pub notice: Option<String>,
    pub merge: Option<MergeView>,
    pub import: Option<ImportView>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TagView {
    pub name: String,
    pub count: usize,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreView {
    pub id: u64,
    pub title: String,
    pub tags: Vec<String>,
    /// The title, cut where the search is found.
    pub marked_title: Vec<PartView>,
    /// The tags cut the same way, those where the search is found first.
    pub marked_tags: Vec<Vec<PartView>>,
    pub source: String,
    /// Its stored PDF is gone.
    pub missing: bool,
    pub selected: bool,
}

/// A piece of a text, marked if the search is found there.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartView {
    pub text: String,
    pub marked: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeView {
    pub from: String,
    pub into: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportView {
    pub items: Vec<ImportItemView>,
    /// Tags added to every imported score.
    pub extra: Vec<String>,
    pub proposals: Vec<ProposalView>,
    /// Each tag suggested, in the order to show them.
    pub suggested: Vec<SuggestedTagView>,
    /// Which Tag suggestions are shown.
    pub relevance: Relevance,
    /// Whether some item has Tag suggestions, shown or not.
    pub has_suggestions: bool,
    /// How many items have a Title suggestion, and how many use it.
    pub suggested_titles: usize,
    pub titles_used: usize,
    /// How many items will be imported.
    pub selected: usize,
    /// Folders or files that could not be listed.
    pub unreadable: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportItemView {
    /// The title it will be imported under.
    pub title: String,
    /// The title printed in its Score header, when it differs from the
    /// file name.
    pub suggested_title: Option<String>,
    pub title_used: bool,
    pub source: String,
    /// The tags it will get, after the chosen proposals.
    pub tags: Vec<String>,
    /// Tags read from its Score header, in the order to show them.
    pub suggestions: Vec<SuggestionView>,
    pub selected: bool,
    pub selectable: bool,
    /// Why it is not a plain new score, if so.
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestionView {
    pub tag: String,
    /// What the tag names, when known: a hint only.
    pub category: Option<String>,
    pub accepted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestedTagView {
    pub tag: String,
    pub category: Option<String>,
    /// How many items it is suggested for.
    pub items: usize,
    /// How many of them accepted it.
    pub accepted: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposalView {
    pub tag: String,
    pub candidates: Vec<String>,
    /// `None` keeps the tag as it is.
    pub choice: Option<String>,
}

/// `text` cut at the edges of `marks`, sorted and apart, with no empty
/// part.
fn parts(text: &str, marks: &[Range<usize>]) -> Vec<PartView> {
    let mut parts = Vec::new();
    let mut push = |range: Range<usize>, marked| {
        if !range.is_empty() {
            parts.push(PartView {
                text: text[range].to_owned(),
                marked,
            });
        }
    };
    let mut done = 0;
    for mark in marks {
        push(done..mark.start, false);
        push(mark.clone(), true);
        done = mark.end;
    }
    push(done..text.len(), false);
    parts
}

fn names(tags: &[TagName]) -> Vec<String> {
    tags.iter().map(ToString::to_string).collect()
}

fn category(category: Category) -> &'static str {
    match category {
        Category::Work => "work",
        Category::Composer => "composer",
        Category::Arranger => "arranger",
        Category::Lyricist => "lyricist",
        Category::Transcriber => "transcriber",
        Category::Tuning => "tuning",
        Category::Capo => "capo",
    }
}

fn suggestion(suggestion: &Suggestion) -> SuggestionView {
    SuggestionView {
        tag: suggestion.tag.to_string(),
        category: suggestion.category.map(|c| category(c).to_owned()),
        accepted: suggestion.accepted,
    }
}

fn note(status: &Status) -> Option<String> {
    match status {
        Status::New => None,
        Status::Duplicate { of } => Some(format!("Duplicate of “{of}”")),
        Status::SameSource { of } => {
            Some(format!("Already imported as “{of}”: use Reimport instead"))
        }
        Status::Invalid(Problem::NotPdf) => Some("Not a valid PDF".to_owned()),
        Status::Invalid(Problem::Unreadable(reason)) => Some(format!("Cannot be read: {reason}")),
    }
}

pub fn view<F: Files>(library: &Library<F>, location: &str) -> LibraryView {
    let filter = library.filter();
    LibraryView {
        location: location.to_owned(),
        broken: library.broken().map(str::to_owned),
        search: filter.search.clone(),
        order: library.order(),
        tag_order: library.tag_order(),
        tags: library
            .tag_counts()
            .into_iter()
            .map(|count| TagView {
                name: count.tag.to_string(),
                count: count.count,
                selected: count.selected,
            })
            .collect(),
        total: library.scores().len(),
        scores: library
            .shown()
            .into_iter()
            .map(|score| ScoreView {
                id: score.id.0,
                title: score.title.to_string(),
                tags: names(&score.tags),
                marked_title: parts(score.title.as_str(), &filter.marks(score.title.as_str())),
                marked_tags: filter
                    .marked_tags(&score.tags)
                    .into_iter()
                    .map(|(tag, marks)| parts(tag.as_str(), &marks))
                    .collect(),
                source: score.source.display().to_string(),
                missing: library.is_missing(score.id),
                selected: library.selection().contains(score.id),
            })
            .collect(),
        notice: library.notice().map(str::to_owned),
        merge: library.merge().map(|merge| MergeView {
            from: merge.from.to_string(),
            into: merge.into.to_string(),
        }),
        import: library.plan().map(|plan| ImportView {
            items: plan
                .items()
                .iter()
                .map(|item| ImportItemView {
                    title: item.final_title().to_string(),
                    suggested_title: item.suggested_title.as_ref().map(ToString::to_string),
                    title_used: item.title_used,
                    source: item.source.display().to_string(),
                    tags: names(&plan.final_tags(item)),
                    suggestions: plan.suggestions(item).map(suggestion).collect(),
                    selected: item.selected,
                    selectable: item.can_be_selected(),
                    note: note(&item.status),
                })
                .collect(),
            extra: names(plan.extra()),
            proposals: plan
                .proposals()
                .iter()
                .map(|proposal| ProposalView {
                    tag: proposal.tag.to_string(),
                    candidates: names(&proposal.candidates),
                    choice: proposal.choice.as_ref().map(ToString::to_string),
                })
                .collect(),
            suggested: plan
                .suggested_tags()
                .into_iter()
                .map(|s| SuggestedTagView {
                    tag: s.tag.to_string(),
                    category: s.category.map(|c| category(c).to_owned()),
                    items: s.items,
                    accepted: s.accepted,
                })
                .collect(),
            relevance: plan.relevance(),
            has_suggestions: plan.has_suggestions(),
            suggested_titles: plan
                .items()
                .iter()
                .filter(|item| item.suggested_title.is_some())
                .count(),
            titles_used: plan
                .items()
                .iter()
                .filter(|item| item.suggested_title.is_some() && item.title_used)
                .count(),
            selected: plan.selected().count(),
            unreadable: plan.unreadable,
        }),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::RefCell;

    use myguitar_core::library::testing::MemoryFiles;
    use myguitar_core::viewer::testing::FakePdf;
    use myguitar_score_header::PageChars;
    use myguitar_score_header::testing::write;
    use serde_json::json;

    use super::*;

    /// A desktop that records what it was asked, and can refuse.
    #[derive(Debug, Default)]
    pub(crate) struct RecordingDesktop {
        pub calls: RefCell<Vec<String>>,
        pub refuse: bool,
    }

    impl RecordingDesktop {
        fn record(&self, call: String) -> Result<(), String> {
            if self.refuse {
                return Err("no application for PDF files".to_owned());
            }
            self.calls.borrow_mut().push(call);
            Ok(())
        }
    }

    impl Desktop for RecordingDesktop {
        fn open(&self, path: &Path) -> Result<(), String> {
            self.record(format!("open {}", path.display()))
        }
        fn reveal(&self, path: &Path) -> Result<(), String> {
            self.record(format!("reveal {}", path.display()))
        }
    }

    fn action(value: serde_json::Value) -> LibraryAction {
        serde_json::from_value(value).unwrap()
    }

    fn act(
        library: &mut Library<MemoryFiles>,
        value: serde_json::Value,
    ) -> Result<(), LibraryFailure> {
        act_reading(library, &FakePdf::default(), value)
    }

    /// Applies an action, the PDFs read through `pdf`.
    fn act_reading(
        library: &mut Library<MemoryFiles>,
        pdf: &FakePdf,
        value: serde_json::Value,
    ) -> Result<(), LibraryFailure> {
        apply(
            library,
            &RecordingDesktop::default(),
            pdf,
            action(value),
            &mut |_| {},
        )
    }

    /// A library with Layla (Blues, Clapton) and Blackbird (Folk), stored.
    pub(crate) fn sample() -> Library<MemoryFiles> {
        let mut files = MemoryFiles::default();
        files.add("C:/In/Blues/Layla.pdf", b"%PDF-1.7 layla");
        files.add("C:/In/Folk/Blackbird.pdf", b"%PDF-1.7 blackbird");
        let mut library = Library::open(files, &FakePdf::default());
        act(
            &mut library,
            json!({ "type": "prepareImport", "paths": ["C:/In"] }),
        )
        .unwrap();
        act(&mut library, json!({ "type": "confirmImport" })).unwrap();
        act(
            &mut library,
            json!({ "type": "setScoreTags", "id": 1, "tags": ["Blues", "Clapton"] }),
        )
        .unwrap();
        library
    }

    #[test]
    fn the_view_shows_the_filtered_scores_and_every_tag() {
        let mut library = sample();
        act(
            &mut library,
            json!({ "type": "toggleTag", "tag": "clapton" }),
        )
        .unwrap();
        act(&mut library, json!({ "type": "setSearch", "text": "lay" })).unwrap();
        let value = serde_json::to_value(view(&library, "D:/Library")).unwrap();
        assert_eq!(
            value,
            json!({
                "location": "D:/Library",
                "broken": null,
                "search": "lay",
                "order": "title",
                "tagOrder": "name",
                "tags": [
                    { "name": "Clapton", "count": 1, "selected": true },
                    { "name": "Blues", "count": 1, "selected": false },
                    { "name": "Folk", "count": 0, "selected": false },
                ],
                "total": 2,
                "scores": [{
                    "id": 1, "title": "Layla", "tags": ["Blues", "Clapton"],
                    "markedTitle": [
                        { "text": "Lay", "marked": true },
                        { "text": "la", "marked": false },
                    ],
                    "markedTags": [
                        [{ "text": "Blues", "marked": false }],
                        [{ "text": "Clapton", "marked": false }],
                    ],
                    "source": "C:/In/Blues/Layla.pdf", "missing": false,
                    "selected": false,
                }],
                "notice": null,
                "merge": null,
                "import": null,
            })
        );
        act(&mut library, json!({ "type": "clearTags" })).unwrap();
        assert!(library.filter().tags.is_empty());
    }

    #[test]
    fn the_search_marks_tags_and_puts_those_found_first() {
        let mut library = sample();
        act(&mut library, json!({ "type": "setSearch", "text": "LAP" })).unwrap();
        let shown = view(&library, "").scores;
        assert_eq!(shown.len(), 1);
        let part = |text: &str, marked| PartView {
            text: text.into(),
            marked,
        };
        assert_eq!(shown[0].tags, ["Blues", "Clapton"]);
        assert_eq!(
            shown[0].marked_tags,
            [
                vec![part("C", false), part("lap", true), part("ton", false)],
                vec![part("Blues", false)],
            ]
        );
    }

    #[test]
    fn scores_are_selected_with_the_modes_of_a_click() {
        let mut library = sample();
        let selected = |library: &Library<MemoryFiles>| -> Vec<u64> {
            view(library, "")
                .scores
                .iter()
                .filter(|score| score.selected)
                .map(|score| score.id)
                .collect()
        };
        act(
            &mut library,
            json!({ "type": "select", "id": 2, "mode": "replace" }),
        )
        .unwrap();
        assert_eq!(selected(&library), [2]);
        for (id, mode, expected) in [
            (1, "toggle", &[2, 1][..]),
            (1, "range", &[1]),
            (2, "addRange", &[2, 1]),
        ] {
            act(
                &mut library,
                json!({ "type": "select", "id": id, "mode": mode }),
            )
            .unwrap();
            assert_eq!(selected(&library), expected, "{mode}");
        }
        act(&mut library, json!({ "type": "clearSelection" })).unwrap();
        assert_eq!(selected(&library), [0u64; 0]);
        act(&mut library, json!({ "type": "selectAll" })).unwrap();
        assert_eq!(selected(&library), [2, 1]);
        assert_eq!(
            act(
                &mut library,
                json!({ "type": "select", "id": 9, "mode": "replace" })
            ),
            Err(LibraryError::UnknownScore.into())
        );
    }

    #[test]
    fn the_import_dialog_shows_each_item_and_the_proposals() {
        let mut library = sample();
        library
            .files_mut()
            .add("C:/New/Bules/Again.pdf", b"%PDF-1.7 layla");
        library
            .files_mut()
            .add("C:/New/Bules/Fresh.pdf", b"%PDF-1.7 fresh");
        library.files_mut().add("C:/New/Bules/Text.pdf", b"text");
        library
            .files_mut()
            .add("C:/In/Folk/Blackbird.pdf", b"%PDF-1.7 v2");
        act(
            &mut library,
            json!({ "type": "prepareImport", "paths": ["C:/New", "C:/In/Folk/Blackbird.pdf"] }),
        )
        .unwrap();
        act(
            &mut library,
            json!({ "type": "setImportTags", "tags": ["Live"] }),
        )
        .unwrap();
        let import = view(&library, "").import.unwrap();
        let notes: Vec<Option<&str>> = import.items.iter().map(|i| i.note.as_deref()).collect();
        assert_eq!(
            notes,
            [
                Some("Duplicate of “Layla”"),
                None,
                Some("Not a valid PDF"),
                Some("Already imported as “Blackbird”: use Reimport instead"),
            ]
        );
        assert_eq!(import.items[1].tags, ["Bules", "Live"]);
        assert!(import.items[1].selected && import.items[1].selectable);
        assert!(!import.items[0].selectable);
        assert_eq!(import.extra, ["Live"]);
        assert_eq!(
            import.proposals,
            [ProposalView {
                tag: "Bules".into(),
                candidates: vec!["Blues".into()],
                choice: None,
            }]
        );
        assert_eq!((import.selected, import.unreadable), (1, 0));

        act(
            &mut library,
            json!({ "type": "chooseTag", "tag": "Bules", "choice": "Blues" }),
        )
        .unwrap();
        act(
            &mut library,
            json!({ "type": "toggleImportItem", "index": 3 }),
        )
        .unwrap();
        assert_eq!(view(&library, "").import.unwrap().selected, 2);
        act(&mut library, json!({ "type": "cancelImport" })).unwrap();
        assert_eq!(view(&library, "").import, None);
    }

    #[test]
    fn the_import_dialog_shows_the_tag_suggestions_and_accepts_them() {
        let mut library = sample();
        let reader = FakePdf::default();
        let mut header = write("Lanterns of Avel", 150.0, 760.0, 24.0, "Serif");
        header.extend(write("Drop D", 50.0, 720.0, 10.0, "Serif"));
        header.extend(write("Capo 2", 50.0, 700.0, 10.0, "Serif"));
        for (file, content) in [("C:/New/a.pdf", "a"), ("C:/New/b.pdf", "b")] {
            library
                .files_mut()
                .add(file, format!("%PDF-1.7 {content}").as_bytes());
            reader.set_pages(file, 1);
            let page = PageChars {
                width: 595.0,
                height: 842.0,
                chars: header.clone(),
            };
            reader.set_first_page(file, myguitar_core::viewer::Page::FIRST, page);
        }
        let mut act = |value| act_reading(&mut library, &reader, value);
        act(json!({ "type": "prepareImport", "paths": ["C:/New"] })).unwrap();
        act(json!({ "type": "acceptSuggestion", "index": 0, "tag": "Capo 2", "accepted": true }))
            .unwrap();
        act(json!({ "type": "acceptSuggestionForAll", "tag": "Drop D" })).unwrap();
        act(json!({ "type": "acceptSuggestion", "index": 1, "tag": "Drop D", "accepted": false }))
            .unwrap();
        let error = act(json!({ "type": "acceptSuggestionForAll", "tag": "Blues" })).unwrap_err();
        assert_eq!(error.to_string(), "No tag is named “Blues”");
        let import = view(&library, "").import.unwrap();
        let suggestion = |tag: &str, category: &str, accepted| SuggestionView {
            tag: tag.into(),
            category: Some(category.into()),
            accepted,
        };
        assert_eq!(
            import.items[0].suggestions,
            [
                suggestion("Drop D", "tuning", true),
                suggestion("Capo 2", "capo", true)
            ]
        );
        assert_eq!(import.items[0].tags, ["Capo 2", "Drop D"]);
        assert_eq!(
            import.items[1].suggestions,
            [
                suggestion("Drop D", "tuning", false),
                suggestion("Capo 2", "capo", false)
            ]
        );
        assert!(import.items[1].tags.is_empty());
        let titles = |import: &ImportView| -> Vec<(String, Option<String>, bool)> {
            import
                .items
                .iter()
                .map(|i| (i.title.clone(), i.suggested_title.clone(), i.title_used))
                .collect()
        };
        let printed = || Some("Lanterns of Avel".to_owned());
        assert_eq!(
            titles(&import),
            [
                ("a".into(), printed(), false),
                ("b".into(), printed(), false)
            ]
        );
        assert_eq!((import.suggested_titles, import.titles_used), (2, 0));

        act_reading(&mut library, &reader, json!({ "type": "useImportTitles" })).unwrap();
        act_reading(
            &mut library,
            &reader,
            json!({ "type": "useImportTitle", "index": 1, "used": false }),
        )
        .unwrap();
        let import = view(&library, "").import.unwrap();
        assert_eq!(
            titles(&import),
            [
                ("Lanterns of Avel".into(), printed(), true),
                ("b".into(), printed(), false)
            ]
        );
        assert_eq!((import.suggested_titles, import.titles_used), (2, 1));
        let suggested = |tag: &str, category: &str, accepted| SuggestedTagView {
            tag: tag.into(),
            category: Some(category.into()),
            items: 2,
            accepted,
        };
        assert_eq!(
            import.suggested,
            [
                suggested("Drop D", "tuning", 1),
                suggested("Capo 2", "capo", 1)
            ]
        );
    }

    #[test]
    fn the_relevance_level_chooses_the_tag_suggestions_shown() {
        let mut library = sample();
        let reader = FakePdf::default();
        let mut chars = write("Lanterns of Avel", 150.0, 760.0, 24.0, "Serif");
        chars.extend(write("Drop D", 50.0, 720.0, 10.0, "Serif"));
        // A name found by its place only: less sure than a tuning.
        chars.extend(write("Corin Ashby", 450.0, 720.0, 10.0, "Serif"));
        library.files_mut().add("C:/New/a.pdf", b"%PDF-1.7 a");
        reader.set_pages("C:/New/a.pdf", 1);
        let page = PageChars {
            width: 595.0,
            height: 842.0,
            chars,
        };
        reader.set_first_page("C:/New/a.pdf", myguitar_core::viewer::Page::FIRST, page);
        let mut act = |value| act_reading(&mut library, &reader, value).unwrap();
        act(json!({ "type": "prepareImport", "paths": ["C:/New"] }));
        let shown = |library: &Library<MemoryFiles>| {
            let import = view(library, "").import.unwrap();
            let tags: Vec<String> = import.items[0]
                .suggestions
                .iter()
                .map(|s| s.tag.clone())
                .collect();
            assert!(import.has_suggestions);
            (import.relevance, tags, import.suggested.len())
        };
        assert_eq!(
            shown(&library),
            (
                Relevance::Balanced,
                vec!["Corin Ashby".into(), "Drop D".into()],
                2
            )
        );
        let mut act = |value| act_reading(&mut library, &reader, value).unwrap();
        act(json!({ "type": "setRelevance", "relevance": "few" }));
        assert_eq!(shown(&library), (Relevance::Few, vec!["Drop D".into()], 1));
    }

    #[test]
    fn every_category_has_a_name_for_the_ui() {
        use Category::*;
        let names = [
            Work,
            Composer,
            Arranger,
            Lyricist,
            Transcriber,
            Tuning,
            Capo,
        ]
        .map(category);
        assert_eq!(
            names,
            [
                "work",
                "composer",
                "arranger",
                "lyricist",
                "transcriber",
                "tuning",
                "capo"
            ]
        );
    }

    #[test]
    fn an_unreadable_file_explains_why() {
        assert_eq!(
            note(&Status::Invalid(Problem::Unreadable(
                "access denied".into()
            )))
            .as_deref(),
            Some("Cannot be read: access denied")
        );
    }

    #[test]
    fn scores_can_be_renamed_retagged_reimported_and_deleted() {
        let mut library = sample();
        act(
            &mut library,
            json!({ "type": "renameScore", "id": 1, "title": "Layla (live)" }),
        )
        .unwrap();
        act(
            &mut library,
            json!({ "type": "setScoreTags", "id": 1, "tags": ["Rock"] }),
        )
        .unwrap();
        act(
            &mut library,
            json!({ "type": "select", "id": 1, "mode": "replace" }),
        )
        .unwrap();
        act(&mut library, json!({ "type": "reimportSelected" })).unwrap();
        let shown = view(&library, "");
        assert_eq!(
            shown.notice.as_deref(),
            Some("“Layla (live)” is already up to date")
        );
        act(&mut library, json!({ "type": "dismissNotice" })).unwrap();
        assert_eq!(view(&library, "").notice, None);
        let layla = &view(&library, "").scores[1];
        assert_eq!(
            (layla.title.as_str(), layla.tags.clone()),
            ("Layla (live)", vec!["Rock".to_owned()])
        );
        act(&mut library, json!({ "type": "selectAll" })).unwrap();
        act(
            &mut library,
            json!({ "type": "addTagsSelected", "tags": ["Live"] }),
        )
        .unwrap();
        assert_eq!(
            view(&library, "").notice.as_deref(),
            Some("Live added to 2 scores.")
        );
        act(&mut library, json!({ "type": "removeAllTagsSelected" })).unwrap();
        assert!(view(&library, "").tags.is_empty());
        act(&mut library, json!({ "type": "deleteSelected" })).unwrap();
        assert_eq!(view(&library, "").total, 0);
        assert_eq!(
            act(&mut library, json!({ "type": "deleteSelected" })),
            Err(LibraryError::NothingSelected.into())
        );
    }

    #[test]
    fn tags_can_be_renamed_merged_and_deleted() {
        let mut library = sample();
        act(
            &mut library,
            json!({ "type": "renameTag", "from": "Blues", "to": "folk" }),
        )
        .unwrap();
        assert_eq!(
            view(&library, "").merge,
            Some(MergeView {
                from: "Blues".into(),
                into: "Folk".into()
            })
        );
        act(&mut library, json!({ "type": "cancelMerge" })).unwrap();
        assert_eq!(view(&library, "").merge, None);
        act(
            &mut library,
            json!({ "type": "renameTag", "from": "Blues", "to": "folk" }),
        )
        .unwrap();
        act(&mut library, json!({ "type": "confirmMerge" })).unwrap();
        act(
            &mut library,
            json!({ "type": "deleteTag", "tag": "Clapton" }),
        )
        .unwrap();
        let tags: Vec<String> = view(&library, "")
            .tags
            .into_iter()
            .map(|t| t.name)
            .collect();
        assert_eq!(tags, ["Folk"]);
    }

    #[test]
    fn opening_a_score_opens_its_stored_copy() {
        let mut library = sample();
        let desktop = RecordingDesktop::default();
        apply(
            &mut library,
            &desktop,
            &FakePdf::default(),
            LibraryAction::OpenInDefaultApp { id: 1 },
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(*desktop.calls.borrow(), ["open Library/1.pdf"]);
        let refusing = RecordingDesktop {
            refuse: true,
            ..RecordingDesktop::default()
        };
        assert_eq!(
            apply(
                &mut library,
                &refusing,
                &FakePdf::default(),
                LibraryAction::OpenInDefaultApp { id: 1 },
                &mut |_| {}
            ),
            Err(LibraryFailure::Desktop(
                "no application for PDF files".into()
            ))
        );
        assert_eq!(
            apply(
                &mut library,
                &desktop,
                &FakePdf::default(),
                LibraryAction::OpenInDefaultApp { id: 9 },
                &mut |_| {}
            ),
            Err(LibraryError::UnknownScore.into())
        );
    }

    #[test]
    fn a_score_opened_comes_first_in_the_last_opened_order() {
        let mut library = sample();
        let ids = |library: &Library<MemoryFiles>| -> Vec<u64> {
            view(library, "").scores.iter().map(|s| s.id).collect()
        };
        act(
            &mut library,
            json!({ "type": "setOrder", "order": "lastOpened" }),
        )
        .unwrap();
        assert_eq!(view(&library, "").order, Order::LastOpened);
        assert_eq!(ids(&library), [2, 1], "never opened: by title");
        let refusing = RecordingDesktop {
            refuse: true,
            ..RecordingDesktop::default()
        };
        let open = |id| LibraryAction::OpenInDefaultApp { id };
        assert!(
            apply(
                &mut library,
                &refusing,
                &FakePdf::default(),
                open(1),
                &mut |_| {}
            )
            .is_err()
        );
        assert_eq!(ids(&library), [2, 1], "a failed opening does not count");
        act(&mut library, json!({ "type": "openInDefaultApp", "id": 1 })).unwrap();
        assert_eq!(ids(&library), [1, 2]);
        act(
            &mut library,
            json!({ "type": "setOrder", "order": "title" }),
        )
        .unwrap();
        assert_eq!(ids(&library), [2, 1]);
    }

    #[test]
    fn the_tag_order_sorts_the_tags_not_selected() {
        let mut library = sample();
        act(
            &mut library,
            json!({ "type": "setTagOrder", "order": "scores" }),
        )
        .unwrap();
        let shown = view(&library, "");
        assert_eq!(shown.tag_order, TagOrder::Scores);
        let names: Vec<&str> = shown.tags.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Blues", "Clapton", "Folk"], "ties by name");
        act(
            &mut library,
            json!({ "type": "setTagOrder", "order": "name" }),
        )
        .unwrap();
        assert_eq!(view(&library, "").tag_order, TagOrder::Name);
    }

    #[test]
    fn revealing_a_source_needs_it_to_exist() {
        let mut library = sample();
        let desktop = RecordingDesktop::default();
        let error = apply(
            &mut library,
            &desktop,
            &FakePdf::default(),
            LibraryAction::RevealSource { id: 1 },
            &mut |_| {},
        )
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "The source file is gone: C:/In/Blues/Layla.pdf"
        );
        assert_eq!(
            apply(
                &mut library,
                &desktop,
                &FakePdf::default(),
                LibraryAction::RevealSource { id: 9 },
                &mut |_| {}
            ),
            Err(LibraryError::UnknownScore.into())
        );
        // A source that exists on disk.
        let folder = std::env::temp_dir().join(format!("myguitar-reveal-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let source = folder.join("Layla.pdf");
        std::fs::write(&source, "").unwrap();
        let mut files = MemoryFiles::default();
        files.add(source.to_str().unwrap(), b"%PDF-1.7 x");
        let mut library = Library::open(files, &FakePdf::default());
        library
            .prepare_import(
                std::slice::from_ref(&source),
                &FakePdf::default(),
                &mut |_| {},
            )
            .unwrap();
        library.confirm_import(0, &mut |_| {}).unwrap();
        apply(
            &mut library,
            &desktop,
            &FakePdf::default(),
            LibraryAction::RevealSource { id: 1 },
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(
            *desktop.calls.borrow(),
            [format!("reveal {}", source.display())]
        );
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_clock_gives_the_import_date() {
        assert!(unix_now() > 1_700_000_000);
    }
}
