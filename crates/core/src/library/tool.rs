//! The library tool: its scores, its filter, imports and every change,
//! each saved at once through [`Files`].

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::files::Files;
use super::filter::{Filter, TagCount};
use super::import::{Candidate, Plan, Problem, Progress, Relevance, Status};
use super::name::{InvalidName, TagName, Title};
use super::order::{Order, TagOrder};
use super::score::{Fingerprint, Score, ScoreId, is_pdf};
use super::selection::{SelectMode, Selection};
use crate::saved::{self, Step};
use crate::viewer::{Page, Pdf, Settings};

/// Why a change of the library was refused. Nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LibraryError {
    #[error("The library cannot be changed: {0}")]
    ReadOnly(String),
    #[error("Invalid name: {0}")]
    InvalidName(#[from] InvalidName),
    #[error("This score is no longer in the library")]
    UnknownScore,
    #[error("No score is selected")]
    NothingSelected,
    #[error("No tag is named “{0}”")]
    UnknownTag(String),
    #[error("No import is waiting for confirmation")]
    NoImport,
    #[error("No tag to add")]
    NoTagToAdd,
    #[error("No tag merge is waiting for confirmation")]
    NoMerge,
    #[error("The file of “{0}” is missing: reimport it or delete it")]
    MissingFile(Title),
    #[error("The source of “{title}” cannot be read ({reason}): {path}")]
    Source {
        title: Title,
        path: String,
        reason: String,
    },
    #[error("The source of “{0}” is not a PDF anymore")]
    SourceNotPdf(Title),
    #[error("The source of “{0}” now holds the same content as “{1}”")]
    SameContent(Title, Title),
    #[error("The library could not be saved: {0}")]
    Save(String),
}

type Result<T> = std::result::Result<T, LibraryError>;

/// The version of `library.json` this myguitar writes.
const INDEX_VERSION: u32 = 2;

/// Brings `library.json` to [`INDEX_VERSION`] (ADR 0009), finding the
/// First page of music of a Score with `detect`.
fn upgrade_index(
    index: serde_json::Value,
    detect: &dyn Fn(ScoreId) -> Page,
) -> std::result::Result<serde_json::Value, saved::VersionError> {
    let to_2 = |index| spreads_from_pages_shown(index, detect);
    let steps: [Step; INDEX_VERSION as usize - 1] = [&to_2];
    saved::upgrade(index, &steps)
}

/// Version 1 to 2: the Pages shown of each Score, One or Two pages with odd
/// or even pages on the left, becomes its Pages per spread, 1 or 2, and its
/// First page of music, 1 or 2. Pages shown never set, which reads as Two
/// pages odd on the left, or corrupt, keeps 2 pages per spread and has its
/// First page of music detected.
fn spreads_from_pages_shown(
    mut index: serde_json::Value,
    detect: &dyn Fn(ScoreId) -> Page,
) -> serde_json::Value {
    let scores = index
        .get_mut("scores")
        .and_then(serde_json::Value::as_array_mut);
    for score in scores.into_iter().flatten() {
        let Some(score) = score.as_object_mut() else {
            continue;
        };
        let Some(id) = score.get("id").and_then(serde_json::Value::as_u64) else {
            continue;
        };
        let shown = score.remove("pagesShown").unwrap_or_default();
        let (per, music) = match (shown["count"].as_str(), shown["left"].as_str()) {
            (Some("two"), Some("even")) => (2, 2),
            (Some("one"), Some("odd")) => (1, 1),
            (Some("one"), Some("even")) => (1, 2),
            _ => (2, detect(ScoreId(id)).number()),
        };
        score.insert("pagesPerSpread".into(), per.into());
        score.insert("firstPageOfMusic".into(), music.into());
    }
    index
}

/// What `library.json` holds.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Index {
    version: u32,
    next_id: u64,
    scores: Vec<Score>,
}

/// Tag rename that would merge two tags, waiting for confirmation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merge {
    pub from: TagName,
    pub into: TagName,
}

/// The collection of scores myguitar owns.
#[derive(Debug)]
pub struct Library<F> {
    files: F,
    scores: Vec<Score>,
    next_id: u64,
    /// Why the library is read-only, if it is.
    broken: Option<String>,
    missing: HashSet<ScoreId>,
    filter: Filter,
    order: Order,
    tag_order: TagOrder,
    selection: Selection,
    plan: Option<Plan>,
    merge: Option<Merge>,
    notice: Option<String>,
}

impl<F: Files> Library<F> {
    /// Loads the library. An unreadable index makes it read-only rather
    /// than replace it: the user's data is never overwritten. An index of
    /// an older version is migrated, reading the PDFs it needs through
    /// `pdf`, and written back at once, so that it migrates only once.
    pub fn open(files: F, pdf: &dyn Pdf) -> Self {
        let mut library = Self {
            files,
            scores: Vec::new(),
            next_id: 1,
            broken: None,
            missing: HashSet::new(),
            filter: Filter::default(),
            order: Order::default(),
            tag_order: TagOrder::default(),
            selection: Selection::default(),
            plan: None,
            merge: None,
            notice: None,
        };
        let files = &library.files;
        let detect = |id| detect_first_page_of_music(pdf, &files.score_path(id));
        match files.read_index() {
            Ok(None) => {}
            Ok(Some(text)) => match parse_index(&text, &detect) {
                Ok((scores, next_id, migrated)) => {
                    if migrated && let Err(error) = library.save(scores.clone(), next_id) {
                        library.notice = Some(error.to_string());
                    }
                    library.scores = scores;
                    library.next_id = next_id;
                }
                Err(reason) => library.broken = Some(reason),
            },
            Err(error) => library.broken = Some(format!("its index cannot be read ({error})")),
        }
        library.missing = library
            .scores
            .iter()
            .map(|score| score.id)
            .filter(|id| !library.files.has_score(*id))
            .collect();
        library
    }

    pub fn files(&self) -> &F {
        &self.files
    }

    /// Saves the Annotations of a score, replacing them all at once.
    pub fn write_annotations(&mut self, id: ScoreId, text: &str) -> std::io::Result<()> {
        self.files.write_annotations(id, text)
    }

    /// Lets tests change the files behind the library's back.
    #[cfg(any(test, feature = "test-support"))]
    pub fn files_mut(&mut self) -> &mut F {
        &mut self.files
    }

    pub fn scores(&self) -> &[Score] {
        &self.scores
    }

    /// Why the library is read-only, if it is.
    pub fn broken(&self) -> Option<&str> {
        self.broken.as_deref()
    }

    pub fn is_missing(&self, id: ScoreId) -> bool {
        self.missing.contains(&id)
    }

    pub fn filter(&self) -> &Filter {
        &self.filter
    }

    pub fn order(&self) -> Order {
        self.order
    }

    pub fn tag_order(&self) -> TagOrder {
        self.tag_order
    }

    /// The scores the filter lets through, sorted by the order.
    pub fn shown(&self) -> Vec<&Score> {
        let mut shown = self.filter.apply(&self.scores);
        self.order.sort(&mut shown);
        shown
    }

    fn shown_ids(&self) -> Vec<ScoreId> {
        self.shown().iter().map(|score| score.id).collect()
    }

    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    /// The selected scores, in the order shown.
    pub fn selected(&self) -> Vec<ScoreId> {
        self.selection.in_order(&self.shown_ids())
    }

    pub fn tag_counts(&self) -> Vec<TagCount> {
        self.filter.tag_counts(&self.scores, self.tag_order)
    }

    pub fn plan(&self) -> Option<&Plan> {
        self.plan.as_ref()
    }

    pub fn merge(&self) -> Option<&Merge> {
        self.merge.as_ref()
    }

    /// The outcome of the last import or reimport, until the next change.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    pub fn dismiss_notice(&mut self) {
        self.notice = None;
    }

    pub fn score(&self, id: ScoreId) -> Result<&Score> {
        self.scores
            .iter()
            .find(|score| score.id == id)
            .ok_or(LibraryError::UnknownScore)
    }

    /// The stored PDF of a score, to open it.
    pub fn path_of(&self, id: ScoreId) -> Result<PathBuf> {
        let score = self.score(id)?;
        if self.is_missing(id) {
            return Err(LibraryError::MissingFile(score.title.clone()));
        }
        Ok(self.files.score_path(id))
    }

    /// The file a score was imported from.
    pub fn source_of(&self, id: ScoreId) -> Result<&Path> {
        Ok(&self.score(id)?.source)
    }

    fn writable(&self) -> Result<()> {
        match &self.broken {
            Some(reason) => Err(LibraryError::ReadOnly(reason.clone())),
            None => Ok(()),
        }
    }

    /// Writes the index for `scores`, then makes them the library's.
    fn save(&mut self, scores: Vec<Score>, next_id: u64) -> Result<()> {
        self.writable()?;
        let index = Index {
            version: INDEX_VERSION,
            next_id,
            scores,
        };
        let text = serde_json::to_string_pretty(&index).expect("scores always serialize");
        self.files
            .write_index(&text)
            .map_err(|error| LibraryError::Save(error.to_string()))?;
        self.scores = index.scores;
        self.next_id = next_id;
        self.notice = None;
        // A tag no score carries anymore disappears, also from the filter.
        let scores = &self.scores;
        self.filter
            .tags
            .retain(|tag| scores.iter().any(|score| score.has_tag(tag)));
        self.keep_shown();
        Ok(())
    }

    /// The library's spelling of `tag`, or `tag` if it is new.
    fn spelled(&self, tag: TagName) -> TagName {
        self.scores
            .iter()
            .flat_map(|score| &score.tags)
            .find(|known| known.same_as(&tag))
            .cloned()
            .unwrap_or(tag)
    }

    /// The library's tag named `name`, ignoring case.
    fn existing_tag(&self, name: &str) -> Result<TagName> {
        TagName::new(name)
            .ok()
            .and_then(|tag| {
                self.scores
                    .iter()
                    .flat_map(|score| &score.tags)
                    .find(|known| known.same_as(&tag))
                    .cloned()
            })
            .ok_or_else(|| LibraryError::UnknownTag(name.to_owned()))
    }

    // Filter.

    pub fn set_search(&mut self, text: String) {
        self.filter.search = text;
        self.keep_shown();
    }

    pub fn toggle_tag(&mut self, name: &str) -> Result<()> {
        let tag = self.existing_tag(name)?;
        self.filter.toggle(tag);
        self.keep_shown();
        Ok(())
    }

    pub fn clear_tags(&mut self) {
        self.filter.tags.clear();
        self.keep_shown();
    }

    // Order.

    /// Never hides a score: the selection stays as it is.
    pub fn set_order(&mut self, order: Order) {
        self.order = order;
    }

    pub fn set_tag_order(&mut self, order: TagOrder) {
        self.tag_order = order;
    }

    // Selection.

    /// A hidden score is never selected: the user acts only on what they see.
    fn keep_shown(&mut self) {
        let shown = self.shown_ids();
        self.selection.keep(&shown);
    }

    /// Picks a shown score, as a click with or without Ctrl and Shift does.
    pub fn select(&mut self, id: ScoreId, mode: SelectMode) -> Result<()> {
        let shown = self.shown_ids();
        if !shown.contains(&id) {
            return Err(LibraryError::UnknownScore);
        }
        self.selection.pick(&shown, id, mode);
        Ok(())
    }

    pub fn select_all(&mut self) {
        let shown = self.shown_ids();
        self.selection.all(&shown);
    }

    pub fn clear_selection(&mut self) {
        self.selection.clear();
    }

    // Scores.

    fn change_score(&mut self, id: ScoreId, change: impl FnOnce(&mut Score)) -> Result<()> {
        self.score(id)?;
        let mut scores = self.scores.clone();
        if let Some(score) = scores.iter_mut().find(|score| score.id == id) {
            change(score);
        }
        self.save(scores, self.next_id)
    }

    /// Records that a score was just opened from myguitar, at `now`. A
    /// read-only library still opens scores, without recording them.
    pub fn opened(&mut self, id: ScoreId, now: u64) -> Result<()> {
        if self.broken.is_some() {
            return self.score(id).map(|_| ());
        }
        self.change_score(id, |score| score.last_opened = Some(now))
    }

    /// Records how the Viewer shows a score. A read-only library shows it
    /// so without recording; unchanged settings are not written again.
    pub fn set_settings(&mut self, id: ScoreId, settings: Settings) -> Result<()> {
        if self.broken.is_some() || self.score(id)?.settings == settings {
            return self.score(id).map(|_| ());
        }
        self.change_score(id, |score| score.settings = settings)
    }

    pub fn rename(&mut self, id: ScoreId, title: &str) -> Result<()> {
        let title = Title::new(title)?;
        self.change_score(id, |score| score.title = title)
    }

    /// Gives a score exactly these tags, spelled as the library already does.
    pub fn set_tags(&mut self, id: ScoreId, names: &[String]) -> Result<()> {
        let tags = names
            .iter()
            .map(|name| TagName::new(name).map(|tag| self.spelled(tag)))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        self.change_score(id, |score| score.set_tags(tags))
    }

    /// Removes every tag from the selected scores, in one save.
    pub fn remove_all_tags_selected(&mut self) -> Result<()> {
        let ids = self.selected();
        if ids.is_empty() {
            return Err(LibraryError::NothingSelected);
        }
        let mut scores = self.scores.clone();
        for score in scores.iter_mut().filter(|score| ids.contains(&score.id)) {
            score.set_tags(Vec::new());
        }
        self.save(scores, self.next_id)
    }

    /// Adds these tags, spelled as the library already does, to the selected
    /// scores in one save. A score that already has one of them is skipped
    /// for it. Ends with a notice: how many scores got each tag, then every
    /// skipped score.
    pub fn add_tags_selected(&mut self, names: &[String]) -> Result<()> {
        self.writable()?;
        let ids = self.selected();
        if ids.is_empty() {
            return Err(LibraryError::NothingSelected);
        }
        let mut tags: Vec<TagName> = Vec::new();
        for name in names {
            let tag = self.spelled(TagName::new(name)?);
            if !tags.iter().any(|kept| kept.same_as(&tag)) {
                tags.push(tag);
            }
        }
        if tags.is_empty() {
            return Err(LibraryError::NoTagToAdd);
        }
        let mut scores = self.scores.clone();
        let mut added = vec![0; tags.len()];
        let mut skipped = Vec::new();
        // Selected ids are in the order shown, so skips are told in it too.
        for id in &ids {
            let score = scores
                .iter_mut()
                .find(|score| score.id == *id)
                .expect("selected scores are in the library");
            let mut had = Vec::new();
            for (index, tag) in tags.iter().enumerate() {
                if score.has_tag(tag) {
                    had.push(tag.to_string());
                } else {
                    added[index] += 1;
                }
            }
            if !had.is_empty() {
                skipped.push(format!("“{}” already has {}", score.title, listed(&had)));
            }
            // A tag the score has keeps its spelling: `set_tags` keeps the first.
            let all: Vec<TagName> = score.tags.iter().chain(&tags).cloned().collect();
            score.set_tags(all);
        }
        let done: Vec<String> = tags
            .iter()
            .zip(&added)
            .filter(|(_, count)| **count > 0)
            .map(|(tag, count)| format!("{tag} added to {}", scores_count(*count)))
            .collect();
        if !done.is_empty() {
            self.save(scores, self.next_id)?;
        }
        let mut notice = if done.is_empty() {
            "Nothing added.".to_owned()
        } else {
            format!("{}.", done.join(", "))
        };
        if !skipped.is_empty() {
            notice.push_str(&format!(" Skipped: {}.", skipped.join("; ")));
        }
        self.notice = Some(notice);
        Ok(())
    }

    /// Removes the selected scores with their stored PDFs and Annotations,
    /// all or none, in one save; their sources are never touched.
    pub fn delete_selected(&mut self) -> Result<()> {
        let ids = self.selected();
        if ids.is_empty() {
            return Err(LibraryError::NothingSelected);
        }
        let scores = self
            .scores
            .iter()
            .filter(|score| !ids.contains(&score.id))
            .cloned()
            .collect();
        self.save(scores, self.next_id)?;
        for id in ids {
            // The index no longer knows it: a leftover file is harmless.
            let _ = self.files.remove_score(id);
            let _ = self.files.remove_annotations(id);
            self.missing.remove(&id);
        }
        self.selection.clear();
        Ok(())
    }

    /// Replaces the PDF of each selected score with the current content
    /// of its source. One score fails with its reason. Several go on past
    /// failures and end with a notice telling what happened to them,
    /// reporting `Reimporting` as each one is handled. A score whose content
    /// changed gets its First page of music detected again, through `pdf`.
    pub fn reimport_selected(
        &mut self,
        pdf: &dyn Pdf,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<()> {
        self.writable()?;
        let ids = self.selected();
        if let [id] = ids[..] {
            let title = self.score(id)?.title.clone();
            self.notice = Some(if self.reimport(id, pdf)? {
                format!("“{title}” reimported")
            } else {
                format!("“{title}” is already up to date")
            });
            return Ok(());
        }
        if ids.is_empty() {
            return Err(LibraryError::NothingSelected);
        }
        let total = ids.len();
        let (mut reimported, mut current, mut failed) = (0, 0, Vec::new());
        for (done, id) in ids.into_iter().enumerate() {
            progress(Progress::Reimporting { done, total });
            let title = self.score(id)?.title.clone();
            match self.reimport(id, pdf) {
                Ok(true) => reimported += 1,
                Ok(false) => current += 1,
                Err(error) => failed.push(format!("“{title}” ({})", why(&error))),
            }
        }
        progress(Progress::Reimporting { done: total, total });
        let mut parts = vec![format!("{reimported} reimported")];
        if current > 0 {
            parts.push(format!("{current} already up to date"));
        }
        if !failed.is_empty() {
            parts.push(format!("{} failed: {}", failed.len(), failed.join(", ")));
        }
        self.notice = Some(parts.join(", "));
        Ok(())
    }

    /// Reimports one score: `false` if it was already up to date.
    fn reimport(&mut self, id: ScoreId, pdf: &dyn Pdf) -> Result<bool> {
        let score = self.score(id)?.clone();
        let content = self
            .files
            .read(&score.source)
            .map_err(|error| LibraryError::Source {
                title: score.title.clone(),
                path: score.source.display().to_string(),
                reason: error.to_string(),
            })?;
        if !is_pdf(&content) {
            return Err(LibraryError::SourceNotPdf(score.title));
        }
        let fingerprint = Fingerprint::of(&content);
        if fingerprint == score.fingerprint && !self.is_missing(id) {
            return Ok(false);
        }
        if let Some(other) = self
            .scores
            .iter()
            .find(|other| other.id != id && other.fingerprint == fingerprint)
        {
            return Err(LibraryError::SameContent(score.title, other.title.clone()));
        }
        self.files
            .write_score(id, &content)
            .map_err(|error| LibraryError::Save(error.to_string()))?;
        self.missing.remove(&id);
        let music = detect_first_page_of_music(pdf, &self.files.score_path(id));
        self.change_score(id, |score| {
            score.fingerprint = fingerprint;
            score.settings.first_page_of_music = music;
        })?;
        Ok(true)
    }

    // Tags.

    /// Renames a tag on every score. Renaming it to another existing tag
    /// waits for [`Library::confirm_merge`].
    pub fn rename_tag(&mut self, from: &str, to: &str) -> Result<()> {
        self.writable()?;
        let from = self.existing_tag(from)?;
        let to = TagName::new(to)?;
        if !to.same_as(&from) && self.scores.iter().any(|score| score.has_tag(&to)) {
            let into = self.spelled(to);
            self.merge = Some(Merge { from, into });
            return Ok(());
        }
        self.replace_tag(&from, Some(&to))
    }

    pub fn confirm_merge(&mut self) -> Result<()> {
        let merge = self.merge.take().ok_or(LibraryError::NoMerge)?;
        self.replace_tag(&merge.from, Some(&merge.into))
    }

    pub fn cancel_merge(&mut self) {
        self.merge = None;
    }

    /// Removes a tag from every score; no score is deleted.
    pub fn delete_tag(&mut self, name: &str) -> Result<()> {
        self.writable()?;
        let tag = self.existing_tag(name)?;
        self.replace_tag(&tag, None)
    }

    fn replace_tag(&mut self, from: &TagName, to: Option<&TagName>) -> Result<()> {
        let was_selected = self.filter.is_selected(from);
        let mut scores = self.scores.clone();
        for score in scores.iter_mut().filter(|score| score.has_tag(from)) {
            let kept = score.tags.iter().filter(|tag| !tag.same_as(from)).cloned();
            let tags: Vec<TagName> = to.cloned().into_iter().chain(kept).collect();
            score.set_tags(tags);
        }
        self.save(scores, self.next_id)?;
        if let (true, Some(to)) = (was_selected, to)
            && !self.filter.is_selected(to)
        {
            self.filter.toggle(to.clone());
        }
        Ok(())
    }

    // Import.

    /// Lists what importing these files and folders would do, for the user
    /// to confirm. Only `.pdf` files are considered. Reports `Searching`
    /// while walking folders, then `Reviewing` as each file is read, its
    /// Score header through `pdf`.
    pub fn prepare_import(
        &mut self,
        paths: &[PathBuf],
        pdf: &dyn Pdf,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<()> {
        self.writable()?;
        let mut sources: Vec<(PathBuf, Vec<String>)> = Vec::new();
        let mut unreadable = 0;
        for path in paths {
            if self.files.is_folder(path) {
                progress(Progress::Searching {
                    found: sources.len(),
                });
                let mut found = sources.len();
                let walk = self.files.walk(path, &mut |file| {
                    if has_pdf_name(file) {
                        found += 1;
                        progress(Progress::Searching { found });
                    }
                });
                unreadable += walk.unreadable;
                let mut pdfs: Vec<PathBuf> =
                    walk.files.into_iter().filter(|f| has_pdf_name(f)).collect();
                pdfs.sort();
                for file in pdfs {
                    let folders = file
                        .parent()
                        .and_then(|parent| parent.strip_prefix(path).ok())
                        .map(|inner| {
                            inner
                                .iter()
                                .map(|part| part.to_string_lossy().into_owned())
                                .collect()
                        })
                        .unwrap_or_default();
                    sources.push((file, folders));
                }
            } else if has_pdf_name(path) {
                sources.push((path.clone(), Vec::new()));
            }
        }
        let total = sources.len();
        progress(Progress::Reviewing { done: 0, total });
        let mut candidates = Vec::with_capacity(total);
        for (source, folders) in sources {
            candidates.push(self.candidate(source, folders, pdf));
            let done = candidates.len();
            progress(Progress::Reviewing { done, total });
        }
        self.notice = None;
        self.plan = Some(Plan::new(candidates, &self.scores, unreadable));
        Ok(())
    }

    /// A PDF that cannot be read has no Score header: its import does not
    /// depend on it.
    fn candidate(&self, source: PathBuf, folders: Vec<String>, pdf: &dyn Pdf) -> Candidate {
        let content = match self.files.read(&source) {
            Ok(content) if is_pdf(&content) => Ok(Fingerprint::of(&content)),
            Ok(_) => Err(Problem::NotPdf),
            Err(error) => Err(Problem::Unreadable(error.to_string())),
        };
        let (first_page_of_music, header) = match content {
            Ok(_) => pdf
                .first_page_of_music(&source)
                .map(|(page, chars)| (page, myguitar_score_header::read(&chars)))
                .unwrap_or_default(),
            Err(_) => Default::default(),
        };
        Candidate {
            source,
            folders,
            content,
            header,
            first_page_of_music,
        }
    }

    fn plan_mut(&mut self) -> Result<&mut Plan> {
        self.plan.as_mut().ok_or(LibraryError::NoImport)
    }

    pub fn toggle_import(&mut self, index: usize) -> Result<()> {
        self.plan_mut()?.toggle(index);
        Ok(())
    }

    /// Shows the Tag suggestions of this relevance level.
    pub fn set_import_relevance(&mut self, relevance: Relevance) -> Result<()> {
        self.plan_mut()?.set_relevance(relevance);
        Ok(())
    }

    /// Imports item `index` under the title printed in its Score header,
    /// or under the one from its file name.
    pub fn use_import_title(&mut self, index: usize, used: bool) -> Result<()> {
        self.plan_mut()?.use_title(index, used);
        Ok(())
    }

    /// Imports every item under the title printed in its Score header, if
    /// it has one.
    pub fn use_import_titles(&mut self) -> Result<()> {
        self.plan_mut()?.use_titles_for_all();
        Ok(())
    }

    pub fn set_import_tags(&mut self, names: &[String]) -> Result<()> {
        let tags = names
            .iter()
            .map(|name| TagName::new(name))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        self.plan_mut()?.set_extra(tags);
        Ok(())
    }

    /// Uses `choice` in place of the new tag `tag`, or keeps it with `None`.
    pub fn choose_tag(&mut self, tag: &str, choice: Option<&str>) -> Result<()> {
        let unknown = |name: &str| LibraryError::UnknownTag(name.to_owned());
        let tag = TagName::new(tag).map_err(|_| unknown(tag))?;
        let choice = match choice {
            Some(name) => Some(TagName::new(name).map_err(|_| unknown(name))?),
            None => None,
        };
        let shown = choice.as_ref().unwrap_or(&tag).to_string();
        if self.plan_mut()?.choose(&tag, choice) {
            Ok(())
        } else {
            Err(unknown(&shown))
        }
    }

    /// Accepts or refuses the Tag suggestion `tag` for item `index`.
    pub fn accept_suggestion(&mut self, index: usize, tag: &str, accepted: bool) -> Result<()> {
        let unknown = || LibraryError::UnknownTag(tag.to_owned());
        let plan = self.plan_mut()?;
        let name = TagName::new(tag).map_err(|_| unknown())?;
        match plan.accept(index, &name, accepted) {
            true => Ok(()),
            false => Err(unknown()),
        }
    }

    /// Accepts the Tag suggestion `tag` for every item that has it.
    pub fn accept_suggestion_for_all(&mut self, tag: &str) -> Result<()> {
        let unknown = || LibraryError::UnknownTag(tag.to_owned());
        let plan = self.plan_mut()?;
        let name = TagName::new(tag).map_err(|_| unknown())?;
        match plan.accept_for_all(&name) {
            true => Ok(()),
            false => Err(unknown()),
        }
    }

    pub fn cancel_import(&mut self) {
        self.plan = None;
    }

    /// Copies the selected files into the library, all or none: on failure
    /// the import stays waiting and the library is unchanged. Reports
    /// `Importing` as each selected item is handled.
    pub fn confirm_import(&mut self, now: u64, progress: &mut dyn FnMut(Progress)) -> Result<()> {
        let plan = self.plan.take().ok_or(LibraryError::NoImport)?;
        let total = plan.selected().count();
        let mut scores = self.scores.clone();
        let mut next_id = self.next_id;
        let mut written = Vec::new();
        let mut changed = 0;
        let mut failure = None;
        for (done, item) in plan.selected().enumerate() {
            progress(Progress::Importing { done, total });
            let content = match self.files.read(&item.source) {
                Ok(content) => content,
                Err(_) => {
                    changed += 1;
                    continue;
                }
            };
            let fingerprint = Fingerprint::of(&content);
            if item.fingerprint.as_ref() != Some(&fingerprint) {
                changed += 1;
                continue;
            }
            let id = ScoreId(next_id);
            if let Err(error) = self.files.write_score(id, &content) {
                failure = Some(LibraryError::Save(error.to_string()));
                break;
            }
            next_id += 1;
            written.push(id);
            let mut score = Score {
                id,
                title: item.final_title().clone(),
                tags: Vec::new(),
                imported: now,
                last_opened: None,
                settings: Settings {
                    first_page_of_music: item.first_page_of_music,
                    ..Settings::default()
                },
                source: item.source.clone(),
                fingerprint,
            };
            score.set_tags(plan.final_tags(item));
            scores.push(score);
        }
        let result = match failure {
            Some(error) => Err(error),
            None => {
                progress(Progress::Importing { done: total, total });
                self.save(scores, next_id)
            }
        };
        if let Err(error) = result {
            for id in written {
                let _ = self.files.remove_score(id);
            }
            self.plan = Some(plan);
            return Err(error);
        }
        self.notice = Some(summary(&plan, written.len(), changed));
        Ok(())
    }
}

/// The First page of music of `file`: page 1 if it cannot be read.
fn detect_first_page_of_music(pdf: &dyn Pdf, file: &Path) -> Page {
    pdf.first_page_of_music(file)
        .map_or(Page::FIRST, |(page, _)| page)
}

fn has_pdf_name(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
}

/// Reads `library.json`, refusing anything doubtful: its scores, the next
/// id, and whether it was migrated from an older version.
fn parse_index(
    text: &str,
    detect: &dyn Fn(ScoreId) -> Page,
) -> std::result::Result<(Vec<Score>, u64, bool), String> {
    let damaged = |error: &dyn std::fmt::Display| format!("its index is damaged ({error})");
    let value: serde_json::Value = serde_json::from_str(text).map_err(|e| damaged(&e))?;
    let current = value.get(saved::VERSION_KEY) == Some(&INDEX_VERSION.into());
    let value = upgrade_index(value, detect).map_err(|error| format!("its index {error}"))?;
    let index: Index = serde_json::from_value(value).map_err(|e| damaged(&e))?;
    let mut ids = HashSet::new();
    let mut scores = index.scores;
    for score in &mut scores {
        if !ids.insert(score.id) {
            return Err(format!("its index lists score {} twice", score.id));
        }
        let tags = std::mem::take(&mut score.tags);
        score.set_tags(tags);
    }
    let after_last = scores.iter().map(|score| score.id.0 + 1).max().unwrap_or(1);
    Ok((scores, index.next_id.max(after_last), !current))
}

/// Why a score could not be reimported, after its title.
fn why(error: &LibraryError) -> String {
    match error {
        LibraryError::Source { reason, .. } => format!("source cannot be read: {reason}"),
        LibraryError::SourceNotPdf(_) => "source is not a PDF".to_owned(),
        LibraryError::SameContent(_, other) => format!("same content as “{other}”"),
        other => other.to_string(),
    }
}

/// “1 score” or “N scores”.
fn scores_count(count: usize) -> String {
    format!("{count} {}", if count == 1 { "score" } else { "scores" })
}

/// “A”, “A and B”, “A, B and C”.
fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// One line telling what an import did.
fn summary(plan: &Plan, imported: usize, changed: usize) -> String {
    let count =
        |status: fn(&Status) -> bool| plan.items().iter().filter(|i| status(&i.status)).count();
    let duplicates = count(|s| matches!(s, Status::Duplicate { .. }));
    let invalid = count(|s| matches!(s, Status::Invalid(_)));
    let plural =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let mut parts = vec![plural(imported, "score imported", "scores imported")];
    if duplicates > 0 {
        parts.push(plural(
            duplicates,
            "duplicate skipped",
            "duplicates skipped",
        ));
    }
    if invalid > 0 {
        parts.push(format!("{invalid} invalid"));
    }
    if changed > 0 {
        parts.push(format!(
            "{changed} changed or gone while importing, skipped"
        ));
    }
    if plan.unreadable > 0 {
        parts.push(plural(
            plan.unreadable,
            "item could not be read",
            "items could not be read",
        ));
    }
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::super::testing::MemoryFiles;
    use super::*;
    use crate::viewer::testing::FakePdf;
    use crate::viewer::{PagesPerSpread, Scrolling, SpreadTime, Zoom};
    use myguitar_score_header::PageChars;
    use myguitar_score_header::testing::write;

    const PDF: &[u8] = b"%PDF-1.7 layla";
    const NOW: u64 = 1_750_000_000;

    fn tag(name: &str) -> TagName {
        TagName::new(name).unwrap()
    }

    fn names(tags: &[TagName]) -> Vec<&str> {
        tags.iter().map(TagName::as_str).collect()
    }

    fn pdf(text: &str) -> Vec<u8> {
        format!("%PDF-1.7 {text}").into_bytes()
    }

    fn paths(list: &[&str]) -> Vec<PathBuf> {
        list.iter().map(PathBuf::from).collect()
    }

    /// A library holding what importing `files` (path, content, tags) gives.
    fn library_with(files: &[(&str, &str, &[&str])]) -> Library<MemoryFiles> {
        let mut disk = MemoryFiles::default();
        for (path, content, _) in files {
            disk.add(path, &pdf(content));
        }
        let mut library = Library::open(disk, &FakePdf::default());
        for (path, _, tags) in files {
            library
                .prepare_import(&paths(&[path]), &FakePdf::default(), &mut |_| {})
                .unwrap();
            let tags: Vec<String> = tags.iter().map(|t| t.to_string()).collect();
            library.set_import_tags(&tags).unwrap();
            for proposal in library.plan().unwrap().proposals().to_vec() {
                library.choose_tag(proposal.tag.as_str(), None).unwrap();
            }
            library.confirm_import(NOW, &mut |_| {}).unwrap();
        }
        library
    }

    fn sample() -> Library<MemoryFiles> {
        library_with(&[
            ("C:/In/Layla.pdf", "layla", &["Blues", "Clapton"]),
            ("C:/In/Tears.pdf", "tears", &["Clapton", "Folk"]),
            ("C:/In/Blackbird.pdf", "blackbird", &["Folk"]),
        ])
    }

    fn titles(library: &Library<MemoryFiles>) -> Vec<String> {
        library
            .shown()
            .iter()
            .map(|s| s.title.to_string())
            .collect()
    }

    fn id_of(library: &Library<MemoryFiles>, title: &str) -> ScoreId {
        library
            .scores()
            .iter()
            .find(|s| s.title.as_str() == title)
            .unwrap()
            .id
    }

    /// Selects the scores with these titles, and only them.
    fn select(library: &mut Library<MemoryFiles>, titles: &[&str]) {
        library.clear_selection();
        for title in titles {
            let id = id_of(library, title);
            library.select(id, SelectMode::Toggle).unwrap();
        }
    }

    fn reopened(library: Library<MemoryFiles>) -> Library<MemoryFiles> {
        Library::open(library.files().clone(), &FakePdf::default())
    }

    #[test]
    fn a_new_library_is_empty_and_writable() {
        let library = Library::open(MemoryFiles::default(), &FakePdf::default());
        assert!(library.scores().is_empty());
        assert_eq!(library.broken(), None);
        assert_eq!(library.plan(), None);
        assert_eq!(library.notice(), None);
    }

    #[test]
    fn imported_scores_are_saved_and_loaded_back() {
        let library = sample();
        assert_eq!(titles(&library), ["Blackbird", "Layla", "Tears"]);
        let layla = library.score(id_of(&library, "Layla")).unwrap().clone();
        assert_eq!(names(&layla.tags), ["Blues", "Clapton"]);
        assert_eq!(layla.imported, NOW);
        assert_eq!(layla.source, PathBuf::from("C:/In/Layla.pdf"));
        assert_eq!(library.files().scores[&layla.id], pdf("layla"));
        let reopened = reopened(library);
        assert_eq!(reopened.scores().len(), 3);
        assert_eq!(reopened.score(layla.id).unwrap(), &layla);
    }

    #[test]
    fn ids_are_never_reused() {
        let mut library = sample();
        select(&mut library, &["Tears"]);
        library.delete_selected().unwrap();
        let mut library = reopened(library);
        library.files.add("C:/In/New.pdf", &pdf("new"));
        library
            .prepare_import(&paths(&["C:/In/New.pdf"]), &FakePdf::default(), &mut |_| {})
            .unwrap();
        library.confirm_import(NOW, &mut |_| {}).unwrap();
        assert_eq!(id_of(&library, "New"), ScoreId(4));
    }

    #[test]
    fn a_damaged_index_makes_the_library_read_only_and_is_kept() {
        for (text, reason) in [
            ("{oops", "its index is damaged"),
            (
                r#"{"version": 3, "nextId": 1, "scores": []}"#,
                "its index has version 3, this myguitar reads up to version 2",
            ),
            (
                r#"{"version": "1", "nextId": 1, "scores": []}"#,
                "its index has a version that is not a whole number",
            ),
            ("[]", "its index holds no fields"),
            (r#"{"version": 1, "scores": []}"#, "its index is damaged"),
        ] {
            let files = MemoryFiles {
                index: Some(text.into()),
                ..MemoryFiles::default()
            };
            let mut library = Library::open(files, &FakePdf::default());
            assert!(library.broken().unwrap().contains(reason), "{text}");
            let error = library
                .prepare_import(&[], &FakePdf::default(), &mut |_| {})
                .unwrap_err();
            assert!(matches!(error, LibraryError::ReadOnly(_)));
            let error = library.add_tags_selected(&["Jazz".into()]).unwrap_err();
            assert!(matches!(error, LibraryError::ReadOnly(_)));
            assert_eq!(library.files().index.as_deref(), Some(text));
        }
        let unreadable = MemoryFiles {
            index_unreadable: true,
            ..MemoryFiles::default()
        };
        assert!(
            Library::open(unreadable, &FakePdf::default())
                .broken()
                .unwrap()
                .contains("bad sector")
        );
    }

    #[test]
    fn the_index_is_written_at_the_version_its_migrations_reach() {
        let library = sample();
        let index: serde_json::Value =
            serde_json::from_str(library.files().index.as_ref().unwrap()).unwrap();
        assert_eq!(index["version"], INDEX_VERSION);
    }

    #[test]
    fn an_index_without_version_reads_as_version_one() {
        let mut library = sample();
        let mut index: serde_json::Value =
            serde_json::from_str(library.files().index.as_ref().unwrap()).unwrap();
        index.as_object_mut().unwrap().remove("version");
        library.files.index = Some(index.to_string());
        let reopened = reopened(library);
        assert_eq!(reopened.broken(), None);
        assert_eq!(id_of(&reopened, "Layla"), ScoreId(1));
    }

    #[test]
    fn an_index_listing_a_score_twice_is_refused() {
        let mut library = sample();
        let mut index: serde_json::Value =
            serde_json::from_str(library.files().index.as_ref().unwrap()).unwrap();
        let first = index["scores"][0].clone();
        index["scores"].as_array_mut().unwrap().push(first);
        library.files.index = Some(index.to_string());
        let reopened = reopened(library);
        assert!(reopened.broken().unwrap().contains("twice"));
    }

    #[test]
    fn a_score_whose_file_is_gone_is_marked_missing() {
        let mut library = sample();
        let layla = id_of(&library, "Layla");
        library.files.scores.remove(&layla);
        let library = reopened(library);
        assert!(library.is_missing(layla));
        assert!(!library.is_missing(id_of(&library, "Tears")));
        assert_eq!(
            library.path_of(layla),
            Err(LibraryError::MissingFile(Title::new("Layla").unwrap()))
        );
        let tears = id_of(&library, "Tears");
        assert_eq!(
            library.path_of(tears),
            Ok(PathBuf::from(format!("Library/{tears}.pdf")))
        );
        assert_eq!(library.source_of(tears), Ok(Path::new("C:/In/Tears.pdf")));
        assert_eq!(
            library.path_of(ScoreId(99)),
            Err(LibraryError::UnknownScore)
        );
    }

    #[test]
    fn opening_a_score_is_saved_as_its_last_opened() {
        let mut library = sample();
        let layla = id_of(&library, "Layla");
        assert_eq!(library.score(layla).unwrap().last_opened, None);
        library.opened(layla, NOW + 5).unwrap();
        let library = reopened(library);
        assert_eq!(library.score(layla).unwrap().last_opened, Some(NOW + 5));
        let mut library = library;
        assert_eq!(
            library.opened(ScoreId(99), NOW),
            Err(LibraryError::UnknownScore)
        );
    }

    #[test]
    fn an_index_without_last_opened_still_loads() {
        let files = MemoryFiles {
            index: Some(
                r#"{"version": 1, "nextId": 2, "scores": [{"id": 1, "title": "Layla",
                "tags": [], "imported": 1, "source": "C:/In/Layla.pdf",
                "fingerprint": "ab"}]}"#
                    .into(),
            ),
            ..MemoryFiles::default()
        };
        let library = Library::open(files, &FakePdf::default());
        assert_eq!(library.broken(), None);
        assert_eq!(library.scores()[0].last_opened, None);
    }

    #[test]
    fn a_read_only_library_opens_scores_without_recording_them() {
        let mut library = sample();
        let layla = id_of(&library, "Layla");
        library.broken = Some("damaged".into());
        assert_eq!(library.opened(layla, NOW), Ok(()));
        assert_eq!(library.score(layla).unwrap().last_opened, None);
    }

    /// The settings of a Score shown at `zoom`, 3 pages per spread, its
    /// music from page 2, scrolling vertically at 45 s per Spread.
    fn settings(zoom: Zoom) -> Settings {
        Settings {
            zoom,
            pages_per_spread: PagesPerSpread::new(3).unwrap(),
            first_page_of_music: Page::new(2).unwrap(),
            scrolling: Scrolling::Vertical,
            spread_time: SpreadTime::new(45).unwrap(),
            annotations_hidden: true,
        }
    }

    /// The settings `library.json` gives a Score with these `fields`, at
    /// `version`, its PDF holding music from page 3.
    fn settings_read(version: u32, fields: &str) -> Settings {
        let files = MemoryFiles {
            index: Some(format!(
                r#"{{"version": {version}, "nextId": 2, "scores": [{{"id": 1, "title": "Layla",
                "tags": [], "imported": 1, {fields} "source": "C:/In/Layla.pdf",
                "fingerprint": "ab"}}]}}"#
            )),
            ..MemoryFiles::default()
        };
        let library = Library::open(files, &music_from_page_3());
        assert_eq!(library.broken(), None, "{fields}");
        library.scores()[0].settings
    }

    /// A reader of Score 1 of the library, holding music from page 3.
    fn music_from_page_3() -> FakePdf {
        let reader = FakePdf::default();
        reader.set_pages("Library/1.pdf", 4);
        let third = Page::new(3).unwrap();
        reader.set_first_page("Library/1.pdf", third, PageChars::default());
        reader
    }

    #[test]
    fn pages_shown_become_pages_per_spread_and_a_first_page_of_music() {
        let spread = |per, music| Settings {
            pages_per_spread: PagesPerSpread::new(per).unwrap(),
            first_page_of_music: Page::new(music).unwrap(),
            ..Settings::default()
        };
        // Never set, which reads as Two pages odd on the left, or corrupt:
        // the First page of music is detected.
        for (shown, expected) in [
            ("", spread(2, 3)),
            (r#"{"count": "two", "left": "odd"}"#, spread(2, 3)),
            (r#"{"count": "two", "left": "even"}"#, spread(2, 2)),
            (r#"{"count": "one", "left": "odd"}"#, spread(1, 1)),
            (r#"{"count": "one", "left": "even"}"#, spread(1, 2)),
            (r#"{"count": "three", "left": "odd"}"#, spread(2, 3)),
            (r#"{"count": "one", "left": "up"}"#, spread(2, 3)),
            (r#""two""#, spread(2, 3)),
        ] {
            let fields = if shown.is_empty() {
                String::new()
            } else {
                format!(r#""zoom": "fullWidth", "pagesShown": {shown},"#)
            };
            let read = settings_read(1, &fields);
            assert_eq!(read.pages_per_spread, expected.pages_per_spread, "{shown}");
            assert_eq!(
                read.first_page_of_music, expected.first_page_of_music,
                "{shown}"
            );
        }
        assert_eq!(
            settings_read(1, r#""zoom": "fullWidth","#).zoom,
            Zoom::FullWidth
        );
        let current = settings_read(2, "");
        assert_eq!(current.first_page_of_music, Page::FIRST, "no detection");
    }

    #[test]
    fn the_migration_skips_what_is_not_a_score() {
        let detect = |_| unreachable!("nothing to detect");
        let index = serde_json::json!({ "version": 1, "scores": [7, { "pagesShown": null }] });
        assert_eq!(spreads_from_pages_shown(index.clone(), &detect), index);
        let no_scores = serde_json::json!({ "version": 1 });
        assert_eq!(
            spreads_from_pages_shown(no_scores.clone(), &detect),
            no_scores
        );
    }

    #[test]
    fn a_migrated_index_is_written_at_once_at_the_new_version() {
        let text = r#"{"version": 1, "nextId": 2, "scores": [{"id": 1, "title": "Layla",
            "tags": [], "imported": 1, "pagesShown": {"count": "one", "left": "even"},
            "source": "C:/In/Layla.pdf", "fingerprint": "ab"}]}"#;
        let files = MemoryFiles {
            index: Some(text.into()),
            ..MemoryFiles::default()
        };
        let library = Library::open(files, &FakePdf::default());
        assert_eq!(library.files().index_writes, 1);
        let index: serde_json::Value =
            serde_json::from_str(library.files().index.as_ref().unwrap()).unwrap();
        assert_eq!(index["version"], 2);
        assert_eq!(index["scores"][0].get("pagesShown"), None);
        assert_eq!(index["scores"][0]["firstPageOfMusic"], 2);
        let library = reopened(library);
        assert_eq!(library.files().index_writes, 1, "a current index is kept");
        let full = MemoryFiles {
            index: Some(text.into()),
            full: true,
            ..MemoryFiles::default()
        };
        let library = Library::open(full, &FakePdf::default());
        assert_eq!(library.broken(), None);
        assert!(library.notice().unwrap().contains("could not be saved"));
        assert_eq!(library.scores()[0].settings.first_page_of_music.number(), 2);
    }

    #[test]
    fn the_viewer_settings_of_a_score_are_saved() {
        let mut library = sample();
        let layla = id_of(&library, "Layla");
        assert_eq!(library.score(layla).unwrap().settings, Settings::default());
        let index = library.files().index.clone().unwrap();
        assert!(!index.contains("zoom") && !index.contains("pagesPerSpread"));
        assert!(!index.contains("firstPageOfMusic"));
        library
            .set_settings(layla, settings(Zoom::Percent(150)))
            .unwrap();
        let mut library = reopened(library);
        assert_eq!(
            library.score(layla).unwrap().settings,
            settings(Zoom::Percent(150))
        );
        let writes = library.files().index_writes;
        library
            .set_settings(layla, settings(Zoom::Percent(150)))
            .unwrap();
        assert_eq!(library.files().index_writes, writes, "unchanged");
        assert_eq!(
            library.set_settings(ScoreId(99), Settings::default()),
            Err(LibraryError::UnknownScore)
        );
    }

    #[test]
    fn missing_or_corrupt_settings_read_as_the_defaults() {
        for fields in [
            r#""#,
            r#""zoom": 100,"#,
            r#""zoom": 110,"#,
            r#""zoom": "huge","#,
            r#""zoom": null,"#,
            r#""scrolling": "diagonal","#,
            r#""pagesPerSpread": 5,"#,
            r#""pagesPerSpread": "two","#,
            r#""firstPageOfMusic": 0,"#,
            r#""firstPageOfMusic": "3","#,
            r#""spreadTime": 0,"#,
            r#""spreadTime": 601,"#,
            r#""spreadTime": "slow","#,
        ] {
            assert_eq!(settings_read(2, fields), Settings::default(), "{fields}");
        }
    }

    #[test]
    fn a_read_only_library_zooms_without_recording() {
        let mut library = sample();
        let layla = id_of(&library, "Layla");
        library.broken = Some("damaged".into());
        assert_eq!(
            library.set_settings(layla, settings(Zoom::FullWidth)),
            Ok(())
        );
        assert_eq!(library.score(layla).unwrap().settings, Settings::default());
    }

    #[test]
    fn the_order_sorts_the_shown_scores() {
        let mut library = sample();
        assert_eq!(library.order(), Order::Title);
        library.opened(id_of(&library, "Tears"), NOW + 1).unwrap();
        library.opened(id_of(&library, "Layla"), NOW + 2).unwrap();
        library.set_order(Order::LastOpened);
        assert_eq!(titles(&library), ["Layla", "Tears", "Blackbird"]);
        library.opened(id_of(&library, "Tears"), NOW + 3).unwrap();
        assert_eq!(titles(&library), ["Tears", "Layla", "Blackbird"]);
        library.toggle_tag("Folk").unwrap();
        assert_eq!(titles(&library), ["Tears", "Blackbird"]);
        select(&mut library, &["Blackbird", "Tears"]);
        assert_eq!(
            library.selected(),
            [id_of(&library, "Tears"), id_of(&library, "Blackbird")]
        );
        library.set_order(Order::Title);
        assert_eq!(titles(&library), ["Blackbird", "Tears"]);
    }

    #[test]
    fn the_tag_order_sorts_the_tags() {
        let mut library = sample();
        let names = |library: &Library<MemoryFiles>| -> Vec<String> {
            library
                .tag_counts()
                .into_iter()
                .map(|c| c.tag.to_string())
                .collect()
        };
        assert_eq!(library.tag_order(), TagOrder::Name);
        assert_eq!(names(&library), ["Blues", "Clapton", "Folk"]);
        library.set_tag_order(TagOrder::Scores);
        assert_eq!(library.tag_order(), TagOrder::Scores);
        assert_eq!(names(&library), ["Clapton", "Folk", "Blues"]);
    }

    #[test]
    fn the_filter_selects_by_search_and_tags() {
        let mut library = sample();
        library.toggle_tag("clapton").unwrap();
        assert_eq!(titles(&library), ["Layla", "Tears"]);
        library.toggle_tag("Folk").unwrap();
        assert_eq!(titles(&library), ["Tears"]);
        library.toggle_tag("Folk").unwrap();
        library.set_search("LAY".into());
        assert_eq!(titles(&library), ["Layla"]);
        library.clear_tags();
        library.set_search(String::new());
        assert_eq!(library.shown().len(), 3);
        assert_eq!(library.tag_counts().len(), 3);
        assert_eq!(
            library.toggle_tag("Jazz"),
            Err(LibraryError::UnknownTag("Jazz".into()))
        );
        assert_eq!(
            library.toggle_tag(""),
            Err(LibraryError::UnknownTag("".into()))
        );
    }

    #[test]
    fn a_score_can_be_renamed() {
        let mut library = sample();
        let layla = id_of(&library, "Layla");
        library.rename(layla, "  Layla (unplugged) ").unwrap();
        assert_eq!(
            library.score(layla).unwrap().title.as_str(),
            "Layla (unplugged)"
        );
        assert_eq!(library.rename(layla, " "), Err(InvalidName::Empty.into()));
        assert_eq!(
            library.rename(ScoreId(99), "x"),
            Err(LibraryError::UnknownScore)
        );
        assert!(
            reopened(library)
                .score(layla)
                .unwrap()
                .title
                .as_str()
                .ends_with("(unplugged)")
        );
    }

    #[test]
    fn tags_set_on_a_score_take_the_library_spelling() {
        let mut library = sample();
        let blackbird = id_of(&library, "Blackbird");
        library
            .set_tags(
                blackbird,
                &["beatles".into(), "FOLK".into(), "Beatles".into()],
            )
            .unwrap();
        assert_eq!(
            names(&library.score(blackbird).unwrap().tags),
            ["beatles", "Folk"]
        );
        let error = library.set_tags(blackbird, &["a\nb".into()]).unwrap_err();
        assert_eq!(error, InvalidName::Control.into());
    }

    #[test]
    fn a_tag_no_score_carries_disappears_from_the_filter() {
        let mut library = sample();
        library.toggle_tag("Blues").unwrap();
        let layla = id_of(&library, "Layla");
        library.set_tags(layla, &[]).unwrap();
        assert!(library.filter().tags.is_empty());
        assert_eq!(library.shown().len(), 3);
    }

    fn selected_titles(library: &Library<MemoryFiles>) -> Vec<String> {
        library
            .selected()
            .into_iter()
            .map(|id| library.score(id).unwrap().title.to_string())
            .collect()
    }

    #[test]
    fn shown_scores_are_selected_in_the_order_shown() {
        let mut library = sample();
        library
            .select(id_of(&library, "Tears"), SelectMode::Replace)
            .unwrap();
        library
            .select(id_of(&library, "Blackbird"), SelectMode::Range)
            .unwrap();
        assert_eq!(selected_titles(&library), ["Blackbird", "Layla", "Tears"]);
        library.clear_selection();
        assert!(library.selection().is_empty());
        library.select_all();
        assert_eq!(library.selection().len(), 3);
        assert_eq!(
            library.select(ScoreId(99), SelectMode::Replace),
            Err(LibraryError::UnknownScore)
        );
    }

    #[test]
    fn a_hidden_score_cannot_be_selected() {
        let mut library = sample();
        library.set_search("lay".into());
        let tears = id_of(&library, "Tears");
        assert_eq!(
            library.select(tears, SelectMode::Toggle),
            Err(LibraryError::UnknownScore)
        );
        library.select_all();
        assert_eq!(selected_titles(&library), ["Layla"]);
    }

    #[test]
    fn changing_the_filter_forgets_the_scores_it_hides() {
        let mut library = sample();
        library.select_all();
        library.toggle_tag("Folk").unwrap();
        assert_eq!(selected_titles(&library), ["Blackbird", "Tears"]);
        library.clear_tags();
        assert_eq!(
            selected_titles(&library),
            ["Blackbird", "Tears"],
            "showing scores again does not select them"
        );
        library.set_search("black".into());
        assert_eq!(selected_titles(&library), ["Blackbird"]);
    }

    #[test]
    fn a_change_that_hides_a_score_unselects_it() {
        let mut library = sample();
        library.toggle_tag("Clapton").unwrap();
        library.select_all();
        library
            .set_tags(id_of(&library, "Layla"), &["Rock".into()])
            .unwrap();
        assert_eq!(selected_titles(&library), ["Tears"]);
    }

    #[test]
    fn deleting_the_selection_removes_the_copies_only() {
        let mut library = sample();
        let (layla, tears) = (id_of(&library, "Layla"), id_of(&library, "Tears"));
        let blackbird = id_of(&library, "Blackbird");
        for id in [layla, blackbird] {
            library.files_mut().write_annotations(id, "{}").unwrap();
        }
        select(&mut library, &["Layla", "Tears"]);
        library.delete_selected().unwrap();
        assert_eq!(titles(&library), ["Blackbird"]);
        assert!(library.selection().is_empty());
        assert!(!library.files().has_score(layla) && !library.files().has_score(tears));
        // Their Annotations go with them.
        let annotated: Vec<_> = library.files().annotations.keys().copied().collect();
        assert_eq!(annotated, [blackbird]);
        assert!(
            library
                .files()
                .disk
                .contains_key(Path::new("C:/In/Layla.pdf"))
        );
        assert_eq!(library.scores().len(), reopened(library).scores().len());
    }

    #[test]
    fn all_tags_are_removed_from_the_selection_only() {
        let mut library = sample();
        library.toggle_tag("Clapton").unwrap();
        select(&mut library, &["Layla", "Tears"]);
        library.remove_all_tags_selected().unwrap();
        for title in ["Layla", "Tears"] {
            assert!(
                library
                    .score(id_of(&library, title))
                    .unwrap()
                    .tags
                    .is_empty()
            );
        }
        let blackbird = library.score(id_of(&library, "Blackbird")).unwrap();
        assert_eq!(names(&blackbird.tags), ["Folk"]);
        assert!(library.filter().tags.is_empty(), "Clapton is gone");
        assert_eq!(selected_titles(&library), ["Layla", "Tears"]);
        library.clear_selection();
        assert_eq!(
            library.remove_all_tags_selected(),
            Err(LibraryError::NothingSelected)
        );
    }

    #[test]
    fn tags_are_added_to_the_selection_only() {
        let mut library = sample();
        select(&mut library, &["Blackbird", "Tears"]);
        library
            .add_tags_selected(&["jazz".into(), "Live".into()])
            .unwrap();
        let tags_of = |library: &Library<MemoryFiles>, title| {
            names(&library.score(id_of(library, title)).unwrap().tags)
                .join(" ")
                .to_owned()
        };
        assert_eq!(tags_of(&library, "Blackbird"), "Folk jazz Live");
        assert_eq!(tags_of(&library, "Tears"), "Clapton Folk jazz Live");
        assert_eq!(tags_of(&library, "Layla"), "Blues Clapton");
        assert_eq!(
            library.notice(),
            Some("jazz added to 2 scores, Live added to 2 scores.")
        );
        assert_eq!(selected_titles(&library), ["Blackbird", "Tears"]);
        let library = reopened(library);
        assert_eq!(tags_of(&library, "Tears"), "Clapton Folk jazz Live");
    }

    #[test]
    fn added_tags_keep_the_library_spelling_and_skip_scores_having_them() {
        let mut library = sample();
        select(&mut library, &["Layla", "Tears", "Blackbird"]);
        library
            .add_tags_selected(&["blues".into(), "CLAPTON".into(), "Blues".into()])
            .unwrap();
        let layla = library.score(id_of(&library, "Layla")).unwrap();
        assert_eq!(names(&layla.tags), ["Blues", "Clapton"]);
        let blackbird = library.score(id_of(&library, "Blackbird")).unwrap();
        assert_eq!(names(&blackbird.tags), ["Blues", "Clapton", "Folk"]);
        assert_eq!(
            library.notice(),
            Some(
                "Blues added to 2 scores, Clapton added to 1 score. \
                 Skipped: “Layla” already has Blues and Clapton; \
                 “Tears” already has Clapton."
            )
        );
    }

    #[test]
    fn adding_tags_every_score_has_saves_nothing() {
        let mut library = sample();
        select(&mut library, &["Layla", "Tears"]);
        let writes = library.files().index_writes;
        library.add_tags_selected(&["Clapton".into()]).unwrap();
        assert_eq!(library.files().index_writes, writes);
        assert_eq!(
            library.notice(),
            Some(
                "Nothing added. Skipped: “Layla” already has Clapton; \
                 “Tears” already has Clapton."
            )
        );
    }

    #[test]
    fn adding_tags_needs_a_selection_and_valid_names() {
        let mut library = sample();
        assert_eq!(
            library.add_tags_selected(&["Jazz".into()]),
            Err(LibraryError::NothingSelected)
        );
        select(&mut library, &["Layla"]);
        assert_eq!(
            library.add_tags_selected(&[]),
            Err(LibraryError::NoTagToAdd)
        );
        assert!(matches!(
            library.add_tags_selected(&["Jazz".into(), " ".into()]),
            Err(LibraryError::InvalidName(_))
        ));
        let layla = library.score(id_of(&library, "Layla")).unwrap();
        assert_eq!(names(&layla.tags), ["Blues", "Clapton"]);
    }

    #[test]
    fn deleting_needs_a_selection() {
        let mut library = sample();
        assert_eq!(
            library.delete_selected(),
            Err(LibraryError::NothingSelected)
        );
        assert_eq!(library.scores().len(), 3);
    }

    #[test]
    fn a_failed_save_changes_nothing() {
        let mut library = sample();
        library.files.full = true;
        let layla = id_of(&library, "Layla");
        assert_eq!(
            library.rename(layla, "Other"),
            Err(LibraryError::Save("disk full".into()))
        );
        assert_eq!(library.score(layla).unwrap().title.as_str(), "Layla");
        select(&mut library, &["Layla", "Tears"]);
        assert!(library.delete_selected().is_err());
        assert_eq!(library.scores().len(), 3);
        assert_eq!(library.selection().len(), 2);
    }

    #[test]
    fn renaming_a_tag_renames_it_everywhere_and_keeps_it_selected() {
        let mut library = sample();
        library.toggle_tag("Clapton").unwrap();
        library.rename_tag("clapton", "Eric Clapton").unwrap();
        assert_eq!(library.merge(), None);
        assert_eq!(titles(&library), ["Layla", "Tears"]);
        assert_eq!(names(&library.filter().tags), ["Eric Clapton"]);
        let tears = library.score(id_of(&library, "Tears")).unwrap();
        assert_eq!(names(&tears.tags), ["Eric Clapton", "Folk"]);
        // Only the case changes: no merge.
        library.rename_tag("folk", "FOLK").unwrap();
        assert_eq!(library.merge(), None);
        assert_eq!(library.tag_counts()[2].tag.as_str(), "FOLK");
        assert_eq!(
            library.rename_tag("Jazz", "x"),
            Err(LibraryError::UnknownTag("Jazz".into()))
        );
        assert_eq!(
            library.rename_tag("FOLK", ""),
            Err(InvalidName::Empty.into())
        );
    }

    #[test]
    fn renaming_a_tag_into_another_waits_for_the_merge_confirmation() {
        let mut library = sample();
        library.rename_tag("Blues", "folk").unwrap();
        assert_eq!(
            library.merge(),
            Some(&Merge {
                from: tag("Blues"),
                into: tag("Folk"),
            })
        );
        assert_eq!(library.tag_counts().len(), 3, "nothing changed yet");
        library.cancel_merge();
        assert_eq!(library.confirm_merge(), Err(LibraryError::NoMerge));
        library.rename_tag("Blues", "folk").unwrap();
        library.confirm_merge().unwrap();
        assert_eq!(library.merge(), None);
        let counts: Vec<(String, usize)> = library
            .tag_counts()
            .into_iter()
            .map(|c| (c.tag.to_string(), c.count))
            .collect();
        assert_eq!(counts, [("Clapton".into(), 2), ("Folk".into(), 3)]);
    }

    #[test]
    fn deleting_a_tag_keeps_the_scores() {
        let mut library = sample();
        library.toggle_tag("Folk").unwrap();
        library.delete_tag("folk").unwrap();
        assert_eq!(library.scores().len(), 3);
        assert!(library.filter().tags.is_empty());
        assert_eq!(library.tag_counts().len(), 2);
        assert_eq!(
            library.delete_tag("Folk"),
            Err(LibraryError::UnknownTag("Folk".into()))
        );
    }

    #[test]
    fn folders_are_imported_with_their_subfolders_as_tags() {
        let mut files = MemoryFiles::default();
        files.add("C:/Scores/Blues/Clapton/Layla.pdf", PDF);
        files.add("C:/Scores/Blues/Clapton/notes.txt", b"not a score");
        files.add("C:/Scores/Folk/Blackbird.PDF", &pdf("blackbird"));
        files.add("C:/Scores/Folk/broken.pdf", b"garbage");
        files.add("C:/Single/Tears.pdf", &pdf("tears"));
        files.add("C:/Single/readme.md", b"#");
        files.locked.insert(PathBuf::from("C:/Scores/Private"));
        let mut library = Library::open(files, &FakePdf::default());
        library
            .prepare_import(
                &paths(&["C:/Scores", "C:/Single/Tears.pdf", "C:/Single/readme.md"]),
                &FakePdf::default(),
                &mut |_| {},
            )
            .unwrap();
        let plan = library.plan().unwrap();
        let items: Vec<(String, Vec<&str>, bool)> = plan
            .items()
            .iter()
            .map(|i| (i.title.to_string(), names(&i.tags), i.selected))
            .collect();
        assert_eq!(
            items,
            [
                ("Layla".into(), vec!["Blues", "Clapton"], true),
                ("Blackbird".into(), vec!["Folk"], true),
                ("broken".into(), vec!["Folk"], false),
                ("Tears".into(), vec![], true),
            ]
        );
        assert_eq!(plan.items()[2].status, Status::Invalid(Problem::NotPdf));
        assert_eq!(plan.unreadable, 1);
        library.confirm_import(NOW, &mut |_| {}).unwrap();
        assert_eq!(
            library.notice(),
            Some("3 scores imported, 1 invalid, 1 item could not be read")
        );
        assert_eq!(titles(&library), ["Blackbird", "Layla", "Tears"]);
        assert_eq!(library.plan(), None);
    }

    #[test]
    fn unreadable_files_are_invalid() {
        let mut files = MemoryFiles::default();
        files.add("C:/In/a.pdf", PDF);
        files.locked.insert(PathBuf::from("C:/In/a.pdf"));
        let mut library = Library::open(files, &FakePdf::default());
        library
            .prepare_import(&paths(&["C:/In/a.pdf"]), &FakePdf::default(), &mut |_| {})
            .unwrap();
        let status = &library.plan().unwrap().items()[0].status;
        assert_eq!(
            status,
            &Status::Invalid(Problem::Unreadable("access denied".into()))
        );
    }

    #[test]
    fn duplicates_are_skipped_and_counted() {
        let mut library = sample();
        library.files.add("C:/Other/Layla again.pdf", &pdf("layla"));
        library.files.add("C:/Other/New.pdf", &pdf("new"));
        library
            .prepare_import(&paths(&["C:/Other"]), &FakePdf::default(), &mut |_| {})
            .unwrap();
        library.confirm_import(NOW, &mut |_| {}).unwrap();
        assert_eq!(
            library.notice(),
            Some("1 score imported, 1 duplicate skipped")
        );
        library.dismiss_notice();
        assert_eq!(library.notice(), None);
    }

    #[test]
    fn the_import_dialog_choices_reach_the_scores() {
        let mut library = sample();
        library.files.add("C:/New/Bules/a.pdf", &pdf("a"));
        library.files.add("C:/New/Bules/b.pdf", &pdf("b"));
        library
            .prepare_import(&paths(&["C:/New"]), &FakePdf::default(), &mut |_| {})
            .unwrap();
        library.toggle_import(1).unwrap();
        library.set_import_tags(&["Live".into()]).unwrap();
        assert_eq!(
            library.set_import_tags(&["".into()]),
            Err(InvalidName::Empty.into())
        );
        let proposal = &library.plan().unwrap().proposals()[0];
        assert_eq!(proposal.choice, None);
        assert_eq!(
            library.choose_tag("Bules", Some("Jazz")),
            Err(LibraryError::UnknownTag("Jazz".into()))
        );
        assert_eq!(
            library.choose_tag("", None),
            Err(LibraryError::UnknownTag("".into()))
        );
        assert_eq!(
            library.choose_tag("Bules", Some("")),
            Err(LibraryError::UnknownTag("".into()))
        );
        library.choose_tag("Bules", Some("blues")).unwrap();
        library.confirm_import(NOW, &mut |_| {}).unwrap();
        let a = library.score(id_of(&library, "a")).unwrap();
        assert_eq!(names(&a.tags), ["Blues", "Live"]);
        assert!(library.scores().iter().all(|s| s.title.as_str() != "b"));
    }

    #[test]
    fn import_actions_need_a_waiting_import() {
        let mut library = sample();
        assert_eq!(library.toggle_import(0), Err(LibraryError::NoImport));
        assert_eq!(library.set_import_tags(&[]), Err(LibraryError::NoImport));
        assert_eq!(
            library.choose_tag("Blues", None),
            Err(LibraryError::NoImport)
        );
        assert_eq!(
            library.confirm_import(NOW, &mut |_| {}),
            Err(LibraryError::NoImport)
        );
        library
            .prepare_import(&[], &FakePdf::default(), &mut |_| {})
            .unwrap();
        library.cancel_import();
        assert_eq!(library.plan(), None);
    }

    #[test]
    fn files_changed_since_the_preparation_are_skipped() {
        let mut library = Library::open(MemoryFiles::default(), &FakePdf::default());
        library.files.add("C:/In/a.pdf", &pdf("a"));
        library.files.add("C:/In/b.pdf", &pdf("b"));
        library.files.add("C:/In/c.pdf", &pdf("c"));
        library
            .prepare_import(&paths(&["C:/In"]), &FakePdf::default(), &mut |_| {})
            .unwrap();
        library.files.add("C:/In/a.pdf", &pdf("edited"));
        library.files.disk.remove(Path::new("C:/In/b.pdf"));
        library.confirm_import(NOW, &mut |_| {}).unwrap();
        assert_eq!(
            library.notice(),
            Some("1 score imported, 2 changed or gone while importing, skipped")
        );
        assert_eq!(titles(&library), ["c"]);
    }

    #[test]
    fn a_failed_import_keeps_it_waiting_and_leaves_no_file() {
        let mut library = Library::open(MemoryFiles::default(), &FakePdf::default());
        library.files.add("C:/In/a.pdf", &pdf("a"));
        library
            .prepare_import(&paths(&["C:/In/a.pdf"]), &FakePdf::default(), &mut |_| {})
            .unwrap();
        library.files.full = true;
        assert_eq!(
            library.confirm_import(NOW, &mut |_| {}),
            Err(LibraryError::Save("disk full".into()))
        );
        assert!(library.plan().is_some());
        assert!(library.files().scores.is_empty());
        assert!(library.scores().is_empty());
    }

    #[test]
    fn the_import_review_reports_its_progress() {
        let mut files = MemoryFiles::default();
        files.add("C:/In/a.pdf", &pdf("a"));
        files.add("C:/In/notes.txt", b"not a score");
        files.add("C:/In/Sub/b.pdf", &pdf("b"));
        files.add("C:/Single/c.pdf", &pdf("c"));
        let mut library = Library::open(files, &FakePdf::default());
        let mut seen = Vec::new();
        library
            .prepare_import(
                &paths(&["C:/In", "C:/Single/c.pdf"]),
                &FakePdf::default(),
                &mut |p| seen.push(p),
            )
            .unwrap();
        use Progress::{Reviewing, Searching};
        assert_eq!(
            seen,
            [
                Searching { found: 0 },
                Searching { found: 1 },
                Searching { found: 2 },
                Reviewing { done: 0, total: 3 },
                Reviewing { done: 1, total: 3 },
                Reviewing { done: 2, total: 3 },
                Reviewing { done: 3, total: 3 },
            ]
        );
    }

    #[test]
    fn picked_files_are_reviewed_without_searching() {
        let mut library = Library::open(MemoryFiles::default(), &FakePdf::default());
        library.files.add("C:/In/a.pdf", &pdf("a"));
        let mut seen = Vec::new();
        library
            .prepare_import(&paths(&["C:/In/a.pdf"]), &FakePdf::default(), &mut |p| {
                seen.push(p)
            })
            .unwrap();
        assert_eq!(
            seen,
            [
                Progress::Reviewing { done: 0, total: 1 },
                Progress::Reviewing { done: 1, total: 1 },
            ]
        );
    }

    #[test]
    fn a_confirmed_import_reports_its_progress_over_the_selected_items() {
        let mut library = Library::open(MemoryFiles::default(), &FakePdf::default());
        library.files.add("C:/In/a.pdf", &pdf("a"));
        library.files.add("C:/In/b.pdf", &pdf("b"));
        library.files.add("C:/In/c.pdf", &pdf("c"));
        library
            .prepare_import(&paths(&["C:/In"]), &FakePdf::default(), &mut |_| {})
            .unwrap();
        library.toggle_import(1).unwrap();
        library.files.disk.remove(Path::new("C:/In/c.pdf"));
        let mut seen = Vec::new();
        library.confirm_import(NOW, &mut |p| seen.push(p)).unwrap();
        assert_eq!(
            seen,
            [
                Progress::Importing { done: 0, total: 2 },
                Progress::Importing { done: 1, total: 2 },
                Progress::Importing { done: 2, total: 2 },
            ]
        );
    }

    /// Writes scores, then fails on the index.
    #[derive(Debug, Default, Clone)]
    struct NoIndex(MemoryFiles);

    impl Files for NoIndex {
        fn is_folder(&self, path: &Path) -> bool {
            self.0.is_folder(path)
        }
        fn walk(&self, folder: &Path, found: &mut dyn FnMut(&Path)) -> super::super::Walk {
            self.0.walk(folder, found)
        }
        fn read(&self, path: &Path) -> std::io::Result<Vec<u8>> {
            self.0.read(path)
        }
        fn read_index(&self) -> std::io::Result<Option<String>> {
            self.0.read_index()
        }
        fn write_index(&mut self, _: &str) -> std::io::Result<()> {
            Err(std::io::Error::other("index locked"))
        }
        fn write_score(&mut self, id: ScoreId, content: &[u8]) -> std::io::Result<()> {
            self.0.write_score(id, content)
        }
        fn remove_score(&mut self, id: ScoreId) -> std::io::Result<()> {
            self.0.remove_score(id)
        }
        fn has_score(&self, id: ScoreId) -> bool {
            self.0.has_score(id)
        }
        fn score_path(&self, id: ScoreId) -> PathBuf {
            self.0.score_path(id)
        }
        fn read_annotations(&self, id: ScoreId) -> std::io::Result<Option<String>> {
            self.0.read_annotations(id)
        }
        fn write_annotations(&mut self, id: ScoreId, text: &str) -> std::io::Result<()> {
            self.0.write_annotations(id, text)
        }
        fn remove_annotations(&mut self, id: ScoreId) -> std::io::Result<()> {
            self.0.remove_annotations(id)
        }
    }

    #[test]
    fn copies_are_removed_when_the_index_cannot_be_saved() {
        let mut files = NoIndex::default();
        files.0.add("C:/In/a.pdf", &pdf("a"));
        let mut library = Library::open(files, &FakePdf::default());
        library
            .prepare_import(&paths(&["C:/In/a.pdf"]), &FakePdf::default(), &mut |_| {})
            .unwrap();
        assert_eq!(
            library.confirm_import(NOW, &mut |_| {}),
            Err(LibraryError::Save("index locked".into()))
        );
        assert!(library.files().0.scores.is_empty());
        assert!(library.plan().is_some());
    }

    /// Reimports the scores with these titles, selected alone.
    fn reimport(library: &mut Library<MemoryFiles>, titles: &[&str]) -> Result<()> {
        reimport_with(library, titles, &FakePdf::default())
    }

    fn reimport_with(
        library: &mut Library<MemoryFiles>,
        titles: &[&str],
        pdf: &FakePdf,
    ) -> Result<()> {
        select(library, titles);
        library.reimport_selected(pdf, &mut |_| {})
    }

    #[test]
    fn reimport_replaces_the_content_and_keeps_the_rest() {
        let mut library = sample();
        let layla = id_of(&library, "Layla");
        library
            .set_settings(layla, settings(Zoom::Percent(200)))
            .unwrap();
        library.files.add("C:/In/Layla.pdf", &pdf("layla v2"));
        let reader = FakePdf::default();
        let copy = library.files().score_path(layla);
        reader.set_pages(&copy, 4);
        let third = Page::new(3).unwrap();
        reader.set_first_page(copy, third, PageChars::default());
        reimport_with(&mut library, &["Layla"], &reader).unwrap();
        assert_eq!(library.notice(), Some("“Layla” reimported"));
        assert_eq!(library.files().scores[&layla], pdf("layla v2"));
        let score = library.score(layla).unwrap();
        assert_eq!(score.fingerprint, Fingerprint::of(&pdf("layla v2")));
        assert_eq!(names(&score.tags), ["Blues", "Clapton"]);
        let detected = Settings {
            first_page_of_music: third,
            ..settings(Zoom::Percent(200))
        };
        assert_eq!(
            score.settings, detected,
            "the First page of music found again"
        );
        reimport(&mut library, &["Layla"]).unwrap();
        assert_eq!(library.notice(), Some("“Layla” is already up to date"));
        assert_eq!(selected_titles(&library), ["Layla"]);
    }

    #[test]
    fn reimport_repairs_a_missing_file() {
        let mut library = sample();
        let layla = id_of(&library, "Layla");
        library.files.scores.remove(&layla);
        let mut library = reopened(library);
        reimport(&mut library, &["Layla"]).unwrap();
        assert!(!library.is_missing(layla));
        assert_eq!(library.files().scores[&layla], pdf("layla"));
    }

    #[test]
    fn reimport_refuses_a_bad_source() {
        let mut library = sample();
        let layla = id_of(&library, "Layla");
        let title = Title::new("Layla").unwrap();
        library.files.add("C:/In/Layla.pdf", &pdf("tears"));
        assert_eq!(
            reimport(&mut library, &["Layla"]),
            Err(LibraryError::SameContent(
                title.clone(),
                Title::new("Tears").unwrap()
            ))
        );
        library.files.add("C:/In/Layla.pdf", b"text");
        assert_eq!(
            reimport(&mut library, &["Layla"]),
            Err(LibraryError::SourceNotPdf(title.clone()))
        );
        library.files.disk.remove(Path::new("C:/In/Layla.pdf"));
        let error = reimport(&mut library, &["Layla"]).unwrap_err();
        assert_eq!(
            error.to_string(),
            "The source of “Layla” cannot be read (file not found): C:/In/Layla.pdf"
        );
        library.files.add("C:/In/Layla.pdf", &pdf("v3"));
        library.files.full = true;
        assert_eq!(
            reimport(&mut library, &["Layla"]),
            Err(LibraryError::Save("disk full".into()))
        );
        assert_eq!(library.files().scores[&layla], pdf("layla"));
        assert_eq!(
            reimport(&mut library, &[]),
            Err(LibraryError::NothingSelected)
        );
    }

    #[test]
    fn reimporting_several_scores_goes_on_past_failures_and_tells_each() {
        let mut library = library_with(&[
            ("C:/In/A.pdf", "a", &[]),
            ("C:/In/B.pdf", "b", &[]),
            ("C:/In/C.pdf", "c", &[]),
            ("C:/In/D.pdf", "d", &[]),
            ("C:/In/E.pdf", "e", &[]),
        ]);
        library.files.add("C:/In/A.pdf", &pdf("a v2"));
        library.files.add("C:/In/C.pdf", b"text");
        library.files.disk.remove(Path::new("C:/In/D.pdf"));
        library.files.add("C:/In/E.pdf", &pdf("b"));
        library.select_all();
        let mut steps = Vec::new();
        library
            .reimport_selected(&FakePdf::default(), &mut |step| steps.push(step))
            .unwrap();
        assert_eq!(
            library.notice(),
            Some(
                "1 reimported, 1 already up to date, 3 failed: \
                 “C” (source is not a PDF), \
                 “D” (source cannot be read: file not found), \
                 “E” (same content as “B”)"
            )
        );
        assert_eq!(library.files().scores[&id_of(&library, "A")], pdf("a v2"));
        assert_eq!(library.selection().len(), 5);
        let total = 5;
        let expected: Vec<Progress> = (0..=total)
            .map(|done| Progress::Reimporting { done, total })
            .collect();
        assert_eq!(steps, expected);
    }

    #[test]
    fn a_read_only_library_reimports_nothing() {
        let files = MemoryFiles {
            index: Some("{oops".into()),
            ..MemoryFiles::default()
        };
        let mut library = Library::open(files, &FakePdf::default());
        assert!(matches!(
            library.reimport_selected(&FakePdf::default(), &mut |_| {}),
            Err(LibraryError::ReadOnly(_))
        ));
    }

    #[test]
    fn a_failure_is_explained_after_the_title() {
        assert_eq!(
            why(&LibraryError::Save("disk full".into())),
            "The library could not be saved: disk full"
        );
    }

    /// An A4 page whose Score header prints a title and `line` under it.
    fn header_page(line: &str) -> PageChars {
        let mut chars = write("Lanterns of Avel", 150.0, 760.0, 24.0, "Serif");
        chars.extend(write(line, 50.0, 720.0, 10.0, "Serif"));
        PageChars {
            width: 595.0,
            height: 842.0,
            chars,
        }
    }

    #[test]
    fn an_import_suggests_the_tags_read_from_each_score_header() {
        let mut files = MemoryFiles::default();
        let reader = FakePdf::default();
        for (file, content) in [
            ("C:/In/a.pdf", "a"),
            ("C:/In/b.pdf", "b"),
            ("C:/In/c.pdf", "c"),
        ] {
            files.add(file, &pdf(content));
            reader.set_pages(file, 1);
        }
        reader.set_first_page("C:/In/a.pdf", Page::FIRST, header_page("Drop D"));
        // b.pdf has no text; the reader cannot read c.pdf.
        reader.set_unreadable("C:/In/c.pdf", "damaged");
        files.add("C:/In/d.pdf", &pdf("d"));
        reader.set_first_page("C:/In/d.pdf", Page::FIRST, header_page("Capo 2"));
        reader.set_pages("C:/In/d.pdf", 1);
        let mut library = Library::open(files, &FakePdf::default());
        library
            .prepare_import(&paths(&["C:/In"]), &reader, &mut |_| {})
            .unwrap();
        let suggested = |library: &Library<MemoryFiles>| -> Vec<Vec<(String, bool)>> {
            let plan = library.plan().unwrap();
            plan.items()
                .iter()
                .map(|item| {
                    item.suggestions
                        .iter()
                        .map(|s| (s.tag.to_string(), s.accepted))
                        .collect()
                })
                .collect()
        };
        let none = Vec::<(String, bool)>::new;
        assert_eq!(
            suggested(&library),
            [
                vec![("Drop D".into(), false)],
                none(),
                none(),
                vec![("Capo 2".into(), false)]
            ]
        );
        let unknown = |name: &str| Err(LibraryError::UnknownTag(name.to_owned()));
        assert_eq!(
            library.accept_suggestion(1, "Drop D", true),
            unknown("Drop D")
        );
        assert_eq!(library.accept_suggestion(0, "", true), unknown(""));
        assert_eq!(library.accept_suggestion_for_all("Blues"), unknown("Blues"));
        assert_eq!(library.accept_suggestion_for_all(""), unknown(""));
        library.accept_suggestion(3, "capo 2", true).unwrap();
        library.accept_suggestion_for_all("drop d").unwrap();
        library.accept_suggestion(3, "Capo 2", false).unwrap();
        assert_eq!(
            suggested(&library),
            [
                vec![("Drop D".into(), true)],
                none(),
                none(),
                vec![("Capo 2".into(), false)]
            ]
        );
        library.confirm_import(NOW, &mut |_| {}).unwrap();
        let tags: Vec<Vec<&str>> = library.scores().iter().map(|s| names(&s.tags)).collect();
        assert_eq!(tags, [vec!["Drop D"], vec![], vec![], vec![]]);
        library.cancel_import();
        assert_eq!(
            library.accept_suggestion(0, "Drop D", true),
            Err(LibraryError::NoImport)
        );
        assert_eq!(
            library.accept_suggestion_for_all("Drop D"),
            Err(LibraryError::NoImport)
        );
    }

    #[test]
    fn an_import_detects_the_first_page_of_music_of_each_score() {
        let mut files = MemoryFiles::default();
        let reader = FakePdf::default();
        for (file, content) in [
            ("C:/In/a.pdf", "a"),
            ("C:/In/b.pdf", "b"),
            ("C:/In/c.pdf", "c"),
        ] {
            files.add(file, &pdf(content));
            reader.set_pages(file, 4);
        }
        let third = Page::new(3).unwrap();
        reader.set_first_page("C:/In/a.pdf", third, header_page("Drop D"));
        // b.pdf holds no music; the reader cannot read c.pdf.
        reader.set_unreadable("C:/In/c.pdf", "damaged");
        let mut library = Library::open(files, &FakePdf::default());
        library
            .prepare_import(&paths(&["C:/In"]), &reader, &mut |_| {})
            .unwrap();
        library.confirm_import(NOW, &mut |_| {}).unwrap();
        let music: Vec<Page> = library
            .scores()
            .iter()
            .map(|score| score.settings.first_page_of_music)
            .collect();
        assert_eq!(music, [third, Page::FIRST, Page::FIRST]);
    }

    #[test]
    fn an_import_can_use_the_titles_printed_in_the_score_headers() {
        let mut files = MemoryFiles::default();
        let reader = FakePdf::default();
        for (file, content) in [("C:/In/a.pdf", "a"), ("C:/In/b.pdf", "b")] {
            files.add(file, &pdf(content));
            reader.set_pages(file, 1);
            reader.set_first_page(file, Page::FIRST, header_page("Drop D"));
        }
        let mut library = Library::open(files, &FakePdf::default());
        library
            .prepare_import(&paths(&["C:/In"]), &reader, &mut |_| {})
            .unwrap();
        library.use_import_titles().unwrap();
        library.use_import_title(1, false).unwrap();
        library.set_import_relevance(Relevance::Many).unwrap();
        assert_eq!(library.plan().unwrap().relevance(), Relevance::Many);
        library.confirm_import(NOW, &mut |_| {}).unwrap();
        let titles: Vec<&str> = library.scores().iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["Lanterns of Avel", "b"]);
        assert_eq!(library.use_import_titles(), Err(LibraryError::NoImport));
        assert_eq!(
            library.set_import_relevance(Relevance::Few),
            Err(LibraryError::NoImport)
        );
        assert_eq!(
            library.use_import_title(0, true),
            Err(LibraryError::NoImport)
        );
    }
}
