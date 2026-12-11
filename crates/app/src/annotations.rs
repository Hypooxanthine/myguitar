//! The Annotations of the Open score: read from the Library's files when
//! it opens, saved at every change.

use myguitar_core::annotation::{Annotations, InvalidText, Mark, Step};
use myguitar_core::library::{Files, Library, ScoreId};
use myguitar_core::viewer::{Page, Place};
use serde::Serialize;

/// An Annotation as the UI shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnotationView {
    pub id: u64,
    pub page: Page,
    /// Where it sits on its page, in shares of the page.
    pub place: Place,
    /// `"kind": "text"` and its `"text"`.
    #[serde(flatten)]
    pub mark: Mark,
}

/// Why the Annotations could not change. Nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AnnotationFailure {
    #[error("No score is open.")]
    NoScore,
    #[error("This score has no page {0}.")]
    NoPage(u16),
    #[error(transparent)]
    Text(#[from] InvalidText),
    #[error("This annotation no longer exists.")]
    NoAnnotation,
    #[error("The annotations of this score cannot be changed: {0}.")]
    Unreadable(String),
    #[error("The annotations could not be saved ({0}).")]
    Save(String),
}

/// The Annotations of the Open score, as read from its file.
#[derive(Debug, Default)]
pub struct Notes {
    /// The Score they belong to, and them or why they cannot be read.
    loaded: Option<(ScoreId, Result<Annotations, String>)>,
}

impl Notes {
    /// Reads the Annotations of `open`, the Open score, when it is not the
    /// one read already.
    pub fn follow<F: Files>(&mut self, open: Option<ScoreId>, files: &F) {
        let Some(id) = open else {
            self.loaded = None;
            return;
        };
        if self
            .loaded
            .as_ref()
            .is_some_and(|(loaded, _)| *loaded == id)
        {
            return;
        }
        let read = match files.read_annotations(id) {
            Ok(None) => Ok(Annotations::default()),
            Ok(Some(text)) => Annotations::read(&text).map_err(|error| error.to_string()),
            Err(error) => Err(format!("they cannot be read ({error})")),
        };
        self.loaded = Some((id, read));
    }

    /// Changes the Annotations of the Open score `id` and saves them, the
    /// change only if it saves. `None` when it changes nothing.
    pub fn change<F: Files>(
        &mut self,
        id: ScoreId,
        library: &mut Library<F>,
        change: impl FnOnce(&mut Annotations) -> Option<Step>,
    ) -> Result<Option<Step>, AnnotationFailure> {
        let annotations = match &mut self.loaded {
            Some((loaded, Ok(annotations))) if *loaded == id => annotations,
            Some((loaded, Err(reason))) if *loaded == id => {
                return Err(AnnotationFailure::Unreadable(reason.clone()));
            }
            _ => return Err(AnnotationFailure::NoScore),
        };
        let mut changed = annotations.clone();
        let Some(step) = change(&mut changed) else {
            return Ok(None);
        };
        library
            .write_annotations(id, &changed.write())
            .map_err(|error| AnnotationFailure::Save(error.to_string()))?;
        *annotations = changed;
        Ok(Some(step))
    }

    /// The Annotations of the Open score `id` on its first `pages`, and
    /// why they cannot be read, if so. Those past the last page are kept
    /// but not shown.
    pub fn view(&self, id: ScoreId, pages: u16) -> (Vec<AnnotationView>, Option<String>) {
        match &self.loaded {
            Some((loaded, Ok(annotations))) if *loaded == id => {
                let shown = annotations
                    .all()
                    .filter(|(_, annotation)| annotation.page.number() <= pages)
                    .map(|(id, annotation)| AnnotationView {
                        id: id.0,
                        page: annotation.page,
                        place: annotation.place,
                        mark: annotation.mark.clone(),
                    })
                    .collect();
                (shown, None)
            }
            Some((loaded, Err(reason))) if *loaded == id => (
                Vec::new(),
                Some(format!(
                    "The annotations of this score cannot be shown: {reason}."
                )),
            ),
            _ => (Vec::new(), None),
        }
    }
}

#[cfg(test)]
mod tests {
    use myguitar_core::annotation::{Annotation, Text};
    use myguitar_core::library::testing::MemoryFiles;
    use myguitar_core::viewer::testing::FakePdf;
    use serde_json::json;

    use super::*;

    const LAYLA: ScoreId = ScoreId(1);
    const TEARS: ScoreId = ScoreId(2);

    fn library() -> Library<MemoryFiles> {
        Library::open(MemoryFiles::default(), &FakePdf::default())
    }

    fn note(page: u16, words: &str) -> Annotation {
        Annotation {
            page: Page::new(page).unwrap(),
            place: Place::new(0.25, 0.5).unwrap(),
            mark: Mark::Text {
                text: Text::new(words).unwrap().unwrap(),
            },
        }
    }

    fn add(annotation: Annotation) -> impl FnOnce(&mut Annotations) -> Option<Step> {
        move |annotations| Some(annotations.add(annotation))
    }

    fn texts(notes: &Notes, id: ScoreId, pages: u16) -> Vec<String> {
        let (shown, _) = notes.view(id, pages);
        shown
            .into_iter()
            .map(|view| {
                let Mark::Text { text } = view.mark;
                text.as_str().to_owned()
            })
            .collect()
    }

    #[test]
    fn each_change_is_saved_and_read_back_for_its_score() {
        let mut files = library();
        let mut notes = Notes::default();
        notes.follow(Some(LAYLA), files.files());
        let step = notes.change(LAYLA, &mut files, add(note(2, "palm mute")));
        assert!(step.unwrap().is_some());
        assert!(files.files().annotations[&LAYLA].contains("palm mute"));
        assert_eq!(notes.change(LAYLA, &mut files, |_| None), Ok(None));
        notes.follow(Some(TEARS), files.files());
        assert_eq!(texts(&notes, TEARS, 7), Vec::<String>::new());
        assert_eq!(texts(&notes, LAYLA, 7), Vec::<String>::new());
        notes.follow(Some(LAYLA), files.files());
        assert_eq!(texts(&notes, LAYLA, 7), ["palm mute"]);
        // Annotations past the last page are kept but not shown.
        assert_eq!(texts(&notes, LAYLA, 1), Vec::<String>::new());
        assert_eq!(
            serde_json::to_value(&notes.view(LAYLA, 7).0[0]).unwrap(),
            json!({ "id": 0, "page": 2, "place": { "x": 0.25, "y": 0.5 },
                "kind": "text", "text": "palm mute" })
        );
        notes.follow(None, files.files());
        assert_eq!(
            notes.change(LAYLA, &mut files, add(note(1, "x"))),
            Err(AnnotationFailure::NoScore)
        );
    }

    #[test]
    fn a_failed_save_changes_nothing() {
        let mut files = library();
        let mut notes = Notes::default();
        notes.follow(Some(LAYLA), files.files());
        files.files_mut().full = true;
        assert_eq!(
            notes.change(LAYLA, &mut files, add(note(2, "palm mute"))),
            Err(AnnotationFailure::Save("disk full".into()))
        );
        assert_eq!(texts(&notes, LAYLA, 7), Vec::<String>::new());
        assert_eq!(
            AnnotationFailure::Save("disk full".into()).to_string(),
            "The annotations could not be saved (disk full)."
        );
    }

    #[test]
    fn unreadable_annotations_are_told_and_never_written_over() {
        let mut files = library();
        let memory = files.files_mut();
        memory.annotations.insert(LAYLA, "{ damaged".into());
        let mut notes = Notes::default();
        notes.follow(Some(LAYLA), files.files());
        let (shown, problem) = notes.view(LAYLA, 7);
        assert!(shown.is_empty());
        let problem = problem.unwrap();
        assert!(
            problem.starts_with("The annotations of this score cannot be shown: they are damaged"),
            "{problem}"
        );
        let refused = notes.change(LAYLA, &mut files, add(note(1, "x")));
        assert!(matches!(refused, Err(AnnotationFailure::Unreadable(_))));
        assert_eq!(files.files().annotations[&LAYLA], "{ damaged");

        files.files_mut().annotations_unreadable = true;
        notes.follow(Some(TEARS), files.files());
        assert_eq!(
            notes.view(TEARS, 7).1.as_deref(),
            Some(
                "The annotations of this score cannot be shown: they cannot be read (bad sector)."
            )
        );
    }
}
