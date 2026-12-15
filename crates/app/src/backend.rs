//! What the UI can ask for ([`Action`]) and what it shows ([`View`]).
//!
//! The web UI sends one action per user gesture and renders the view it
//! gets back. Every value coming from the UI is validated here.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use myguitar_core::annotation::{
    self, Annotation, AnnotationId, Annotations, Color, Mark, Points, Text, Thickness,
};
use myguitar_core::history::History;
use myguitar_core::library::{Files, Library, Progress, ScoreId};
use myguitar_core::metronome::{
    BeatUnit, InvalidSetting, Metronome, Player, Subdivision, Tempo, TimeSignature, Volume,
};
use myguitar_core::viewer::{
    Contents, Page, PagesPerSpread, Pdf, Place, Scrolling, SpreadTime, Viewer, Zoom,
};
use serde::{Deserialize, Serialize};

use crate::annotations::{AnnotationFailure, Notes};
use crate::library::{self, Desktop, LibraryAction, LibraryFailure, LibraryView};
use crate::storage::Saved;
use crate::viewer::{self, ViewerView};

pub const APP_NAME: &str = "myguitar";

/// The tools of myguitar. Serialized names are stable: they are saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolId {
    Metronome,
    Library,
    Viewer,
}

impl ToolId {
    /// The name shown to the user.
    pub fn name(self) -> &'static str {
        match self {
            Self::Metronome => "Metronome",
            Self::Library => "Library",
            Self::Viewer => "Viewer",
        }
    }
}

/// What the shell shows: the open tool and whether the tools panel is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    /// `None` only until the user chooses a tool: a tool cannot be closed.
    pub tool: Option<ToolId>,
    /// Ignored while no tool is open: the panel is then the only way forward.
    pub panel_open: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            tool: None,
            panel_open: true,
        }
    }
}

/// A step of the History: a Tool, and for the Viewer where it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Step {
    tool: ToolId,
    /// The Open score, its page and where on it, in the Viewer only.
    spot: Option<(ScoreId, Page, Option<Place>)>,
}

/// The window title: the application name, then the open tool and the
/// Score it shows, if any.
pub fn window_title(tool: Option<ToolId>, score: Option<&str>) -> String {
    [Some(APP_NAME), tool.map(ToolId::name), score]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" — ")
}

/// A request from the UI, one per user gesture.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Action {
    /// Changes nothing: returns the current view.
    Refresh,
    ChooseTool {
        tool: ToolId,
    },
    TogglePanel,
    /// Shows the step before the present one in the History, if any.
    Back,
    /// Shows the step left by Back, if any.
    Forward,
    /// Starts or stops the metronome.
    Toggle,
    /// Adds `delta` BPM, staying within bounds.
    Nudge {
        delta: i32,
    },
    SetTempo {
        bpm: u16,
    },
    Tap,
    SetSignature {
        beats: u8,
        unit: u8,
    },
    SetSubdivision {
        subdivision: Subdivision,
    },
    SetVolume {
        percent: u8,
    },
    /// Opens a Score of the Library in the Viewer.
    OpenScore {
        id: u64,
    },
    FirstPage,
    PreviousPage,
    NextPage,
    LastPage,
    /// Shows the Open score at `zoom`, which it keeps.
    SetZoom {
        zoom: Zoom,
    },
    /// Shows the Open score with this many pages per spread, which it
    /// keeps.
    SetPagesPerSpread {
        pages_per_spread: PagesPerSpread,
    },
    /// Makes `page` the First page of music of the Open score, which it
    /// keeps, and shows the Spread it starts.
    SetFirstPageOfMusic {
        page: Page,
    },
    /// Shows the Open score's pages in another Scrolling, which it keeps.
    SetScrolling {
        scrolling: Scrolling,
    },
    /// Sets the seconds the Open score's Autoscroll takes per Spread, which
    /// it keeps.
    SetSpreadTime {
        spread_time: SpreadTime,
    },
    /// Hides or shows the Annotations of the Open score, which keeps it.
    SetAnnotationsHidden {
        hidden: bool,
    },
    /// Tells where the Viewer is looking once scrolling settles: the page
    /// at the centre of the view, which becomes the Open score's page, and
    /// the point of its page or Spread there.
    SetPlace {
        page: Page,
        place: Place,
    },
    /// Follows a Link of the Open score: shows `page` with `place` at the
    /// centre of the view, the Link's destination at its top as far as it
    /// scrolls, as a new step of the History.
    FollowLink {
        page: Page,
        place: Place,
    },
    /// Places a text Annotation on `page` of the Open score, its top left
    /// corner at `place`. A text left empty places nothing.
    AddAnnotation {
        page: Page,
        place: Place,
        text: String,
    },
    /// Changes the text of an Annotation of the Open score; an empty text
    /// removes it.
    SetAnnotationText {
        id: u64,
        text: String,
    },
    /// Moves an Annotation of the Open score within its page.
    MoveAnnotation {
        id: u64,
        place: Place,
    },
    RemoveAnnotation {
        id: u64,
    },
    /// Draws a Stroke on `page` of the Open score, from `place` through
    /// `points`, which are simplified, in `color` and `thickness`.
    AddStroke {
        page: Page,
        place: Place,
        points: Vec<Place>,
        color: Color,
        thickness: Thickness,
    },
    /// Removes, as one step, the Annotations of the Open score a pass of
    /// the Eraser went over. Those already gone are left out.
    EraseAnnotations {
        ids: Vec<u64>,
    },
    /// Takes back the last change of the Open score's Annotations.
    Undo,
    /// Does again the last change taken back by Undo.
    Redo,
    /// Any other type: a library action.
    #[serde(untagged)]
    Library(LibraryAction),
}

/// Why an action failed. Nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ActionError {
    #[error(transparent)]
    Setting(#[from] InvalidSetting),
    #[error(transparent)]
    Library(#[from] LibraryFailure),
    #[error(transparent)]
    Annotation(#[from] AnnotationFailure),
}

/// Everything the UI shows, sent back after every action.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub tool: Option<ToolId>,
    /// Whether the tools panel is visible.
    pub panel_shown: bool,
    /// Why there is no sound, if so.
    pub audio_error: Option<String>,
    pub metronome: MetronomeView,
    /// Only while the library is open: it can be large.
    pub library: Option<LibraryView>,
    /// Only while the Viewer is open.
    pub viewer: Option<ViewerView>,
}

/// The metronome's state, with the bounds of each control.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetronomeView {
    pub bpm: u16,
    pub min_bpm: u16,
    pub max_bpm: u16,
    pub beats: u8,
    pub max_beats: u8,
    pub beat_unit: u8,
    pub beat_units: Vec<u8>,
    pub subdivision: Subdivision,
    pub volume: u8,
    pub max_volume: u8,
    pub running: bool,
    pub can_tap: bool,
    /// Index of the beat being played, from 0, while running.
    pub current_beat: Option<u8>,
}

/// The library and what it needs from the computer.
pub struct LibrarySetup<F> {
    pub library: Library<F>,
    /// Where the library is stored, as shown to the user.
    pub location: String,
    pub desktop: Box<dyn Desktop + Send>,
}

/// The application state behind the UI.
pub struct Backend<P, F> {
    metronome: Metronome<P>,
    library: LibrarySetup<F>,
    viewer: Viewer,
    /// The Annotations of the Open score.
    notes: Notes,
    /// Shared with the page renderer, which runs outside the backend.
    pdf: Arc<dyn Pdf + Send + Sync>,
    layout: Layout,
    /// What was shown during this run: it is never saved.
    history: History<Step>,
    audio_error: Option<String>,
    /// The title last given to the window, to change it only when needed.
    shown_title: Option<String>,
}

impl<P: Player, F: Files> Backend<P, F> {
    /// Starts from what was `saved`; `audio_error` explains why there is
    /// no sound, if so.
    pub fn new(
        saved: Saved,
        player: P,
        audio_error: Option<String>,
        mut library: LibrarySetup<F>,
        pdf: Arc<dyn Pdf + Send + Sync>,
    ) -> Self {
        library.library.set_order(saved.order);
        library.library.set_tag_order(saved.tag_order);
        let mut viewer = Viewer::default();
        if let Some((id, page)) = saved.open_score {
            viewer::restore(&mut viewer, &library.library, pdf.as_ref(), id, page);
        }
        let mut backend = Self {
            metronome: Metronome::new(saved.settings, player),
            library,
            viewer,
            notes: Notes::default(),
            pdf,
            layout: saved.layout,
            history: History::default(),
            audio_error,
            shown_title: None,
        };
        // Back from the Tool shown at launch leads to the Library.
        if let Some(start) = backend.step() {
            let library = Step {
                tool: ToolId::Library,
                spot: None,
            };
            backend.history = History::starting_at(library);
            backend.history.visit(None, start);
        }
        backend.follow_notes();
        backend
    }

    pub fn metronome(&self) -> &Metronome<P> {
        &self.metronome
    }

    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// The stored PDF of a Score of the Library, to render its pages.
    pub fn score_file(&self, id: ScoreId) -> Option<PathBuf> {
        self.library.library.path_of(id).ok()
    }

    /// What to keep for the next run.
    pub fn saved(&self) -> Saved {
        Saved {
            settings: *self.metronome.settings(),
            layout: self.layout,
            open_score: self.viewer.open_score().map(|open| (open.id, open.page)),
            order: self.library.library.order(),
            tag_order: self.library.library.tag_order(),
        }
    }

    /// Applies `action`, which happened at `now`, and returns the new view.
    /// An invalid value changes nothing. A long action reports how far it
    /// has gone through `progress`.
    pub fn dispatch(
        &mut self,
        action: Action,
        now: Instant,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<View, ActionError> {
        let metronome = &mut self.metronome;
        match action {
            Action::Refresh => {}
            Action::ChooseTool { tool } => {
                let now = self.step();
                self.show_tool(tool);
                self.visited(now);
            }
            Action::TogglePanel => self.layout.panel_open = !self.layout.panel_open,
            Action::Back => self.walk(true)?,
            Action::Forward => self.walk(false)?,
            Action::Toggle => metronome.toggle(),
            Action::Nudge { delta } => metronome.change_tempo(delta),
            Action::SetTempo { bpm } => metronome.set_tempo(Tempo::new(bpm)?),
            Action::Tap => {
                metronome.tap(now);
            }
            Action::SetSignature { beats, unit } => {
                metronome.set_signature(TimeSignature::new(beats, BeatUnit::try_from(unit)?)?);
            }
            Action::SetSubdivision { subdivision } => metronome.set_subdivision(subdivision),
            Action::SetVolume { percent } => metronome.set_volume(Volume::new(percent)?),
            Action::OpenScore { id } => self.open_score(ScoreId(id))?,
            Action::FirstPage => self.viewer.first(),
            Action::PreviousPage => self.viewer.previous(),
            Action::NextPage => self.viewer.next(),
            Action::LastPage => self.viewer.last(),
            Action::SetZoom { zoom } => self.change_settings(|viewer| viewer.set_zoom(zoom))?,
            Action::SetPagesPerSpread { pages_per_spread } => {
                self.change_settings(|viewer| viewer.set_pages_per_spread(pages_per_spread))?;
            }
            Action::SetFirstPageOfMusic { page } => {
                self.change_settings(|viewer| viewer.set_first_page_of_music(page))?;
            }
            Action::SetScrolling { scrolling } => {
                self.change_settings(|viewer| viewer.set_scrolling(scrolling))?;
            }
            Action::SetSpreadTime { spread_time } => {
                self.change_settings(|viewer| viewer.set_spread_time(spread_time))?;
            }
            Action::SetAnnotationsHidden { hidden } => {
                self.change_settings(|viewer| viewer.set_annotations_hidden(hidden))?;
            }
            Action::SetPlace { page, place } => self.viewer.set_place(page, place),
            Action::FollowLink { page, place } => {
                let now = self.step();
                self.viewer.set_place(page, place);
                self.visited(now);
            }
            Action::AddAnnotation { page, place, text } => {
                let Some(text) = Text::new(&text).map_err(AnnotationFailure::from)? else {
                    return Ok(self.view());
                };
                self.within(page)?;
                let annotation = Annotation {
                    page,
                    place,
                    mark: Mark::Text { text },
                };
                self.annotate(|annotations| Some(annotations.add(annotation)))?;
            }
            Action::SetAnnotationText { id, text } => {
                let text = Text::new(&text).map_err(AnnotationFailure::from)?;
                self.annotate_existing(id, AnnotationFailure::NoText, |annotations, id| {
                    annotations.set_text(id, text)
                })?;
            }
            Action::MoveAnnotation { id, place } => {
                self.annotate_existing(id, AnnotationFailure::Unmovable, |annotations, id| {
                    annotations.move_to(id, place)
                })?;
            }
            Action::RemoveAnnotation { id } => {
                self.annotate_existing(id, AnnotationFailure::NoAnnotation, |annotations, id| {
                    annotations.remove(id)
                })?;
            }
            Action::AddStroke {
                page,
                place,
                points,
                color,
                thickness,
            } => {
                let points = Points::drawn(place, &points).map_err(AnnotationFailure::from)?;
                self.within(page)?;
                let annotation = Annotation {
                    page,
                    place,
                    mark: Mark::Stroke {
                        points,
                        color,
                        thickness,
                    },
                };
                self.annotate(|annotations| Some(annotations.add(annotation)))?;
            }
            Action::EraseAnnotations { ids } => {
                let ids: Vec<_> = ids.into_iter().map(AnnotationId).collect();
                self.annotate(|annotations| annotations.erase(&ids))?;
            }
            Action::Undo => {
                let id = self.open_id()?;
                self.notes.undo(id, &mut self.library.library)?;
            }
            Action::Redo => {
                let id = self.open_id()?;
                self.notes.redo(id, &mut self.library.library)?;
            }
            Action::Library(action) => {
                let reimport = action == LibraryAction::ReimportSelected;
                let LibrarySetup {
                    library, desktop, ..
                } = &mut self.library;
                let pdf = self.pdf.as_ref();
                let applied = library::apply(library, desktop.as_ref(), pdf, action, progress);
                // Even a failed action may have changed some scores.
                viewer::follow(&mut self.viewer, library, self.pdf.as_ref(), reimport);
                self.follow_notes();
                applied?;
            }
        }
        self.follow_notes();
        Ok(self.view())
    }

    /// Reads the Annotations of the Open score when another one opens.
    fn follow_notes(&mut self) {
        let open = self.viewer.open_score().map(|open| open.id);
        self.notes.follow(open, self.library.library.files());
    }

    /// Checks that `page` is a page of the Open score.
    fn within(&self, page: Page) -> Result<(), AnnotationFailure> {
        let open = self.viewer.open_score().ok_or(AnnotationFailure::NoScore)?;
        match &open.contents {
            Contents::Pages { sizes, .. } if page.number() <= sizes.count().get() => Ok(()),
            _ => Err(AnnotationFailure::NoPage(page.number())),
        }
    }

    /// Changes the Annotations of the Open score, and saves them.
    fn annotate(
        &mut self,
        change: impl FnOnce(&mut Annotations) -> Option<annotation::Step>,
    ) -> Result<(), AnnotationFailure> {
        let id = self.open_id()?;
        self.notes.change(id, &mut self.library.library, change)
    }

    /// The Open score, whose Annotations change.
    fn open_id(&self) -> Result<ScoreId, AnnotationFailure> {
        let open = self.viewer.open_score().ok_or(AnnotationFailure::NoScore)?;
        Ok(open.id)
    }

    /// Changes the Annotation `id` of the Open score, which must exist.
    /// A Stroke fails with `for_stroke` when `change` does nothing to it.
    fn annotate_existing(
        &mut self,
        id: u64,
        for_stroke: AnnotationFailure,
        change: impl FnOnce(&mut Annotations, AnnotationId) -> Option<annotation::Step>,
    ) -> Result<(), AnnotationFailure> {
        let id = AnnotationId(id);
        let mut failure = None;
        self.annotate(|annotations| {
            let Some(annotation) = annotations.get(id) else {
                failure = Some(AnnotationFailure::NoAnnotation);
                return None;
            };
            let stroke = matches!(annotation.mark, Mark::Stroke { .. });
            let step = change(annotations, id);
            if step.is_none() && stroke {
                failure = Some(for_stroke);
            }
            step
        })?;
        failure.map_or(Ok(()), Err)
    }

    /// Shows a Score in the Viewer, and records it as opened. A missing
    /// PDF changes nothing.
    fn open_score(&mut self, id: ScoreId) -> Result<(), LibraryFailure> {
        let library = &mut self.library.library;
        library.path_of(id)?;
        let contents = viewer::contents(library, self.pdf.as_ref(), id);
        library.opened(id, library::unix_now())?;
        let settings = library.score(id)?.settings;
        let now = self.step();
        self.viewer.open(id, contents, settings);
        self.show_tool(ToolId::Viewer);
        self.visited(now);
        Ok(())
    }

    fn show_tool(&mut self, tool: ToolId) {
        self.layout.tool = Some(tool);
        self.layout.panel_open = false;
    }

    /// The present step of the History, if a Tool is shown.
    fn step(&self) -> Option<Step> {
        let tool = self.layout.tool?;
        let spot = (tool == ToolId::Viewer)
            .then(|| {
                let open = self.viewer.open_score()?;
                Some((open.id, open.page, open.place))
            })
            .flatten();
        Some(Step { tool, spot })
    }

    /// Adds what is now shown to the History, after `before`.
    fn visited(&mut self, before: Option<Step>) {
        if let Some(next) = self.step() {
            self.history.visit(before, next);
        }
    }

    /// Moves `back` or forward through the History, skipping the steps
    /// whose Score has left the Library, and shows the step reached.
    fn walk(&mut self, back: bool) -> Result<(), LibraryFailure> {
        let Some(now) = self.step() else {
            return Ok(());
        };
        let library = &self.library.library;
        let usable = |step: &Step| step.spot.is_none_or(|(id, ..)| library.score(id).is_ok());
        let reached = if back {
            self.history.back(now, usable)
        } else {
            self.history.forward(now, usable)
        };
        let Some(&step) = reached else {
            return Ok(());
        };
        if let Some((id, page, place)) = step.spot {
            self.show_spot(id, page, place)?;
        }
        self.show_tool(step.tool);
        Ok(())
    }

    /// Shows a Score of the Library at `page` and `place` in the Viewer.
    /// Another Score than the Open score is recorded as opened.
    fn show_spot(
        &mut self,
        id: ScoreId,
        page: Page,
        place: Option<Place>,
    ) -> Result<(), LibraryFailure> {
        let library = &mut self.library.library;
        let contents = match self.viewer.open_score() {
            Some(open) if open.id == id => open.contents.clone(),
            _ => {
                library.opened(id, library::unix_now())?;
                viewer::contents(library, self.pdf.as_ref(), id)
            }
        };
        let settings = library.score(id)?.settings;
        self.viewer.restore(id, page, contents, settings);
        if let Some(place) = place {
            self.viewer.set_place(page, place);
        }
        Ok(())
    }

    /// Changes how the Open score, if any, is shown, and has its Score keep
    /// the settings.
    fn change_settings(&mut self, change: impl FnOnce(&mut Viewer)) -> Result<(), LibraryFailure> {
        change(&mut self.viewer);
        let Some(open) = self.viewer.open_score() else {
            return Ok(());
        };
        Ok(self.library.library.set_settings(open.id, open.settings)?)
    }

    pub fn view(&self) -> View {
        let metronome = &self.metronome;
        let settings = metronome.settings();
        View {
            tool: self.layout.tool,
            panel_shown: self.layout.tool.is_none() || self.layout.panel_open,
            audio_error: self.audio_error.clone(),
            metronome: MetronomeView {
                bpm: settings.tempo.bpm(),
                min_bpm: Tempo::MIN.bpm(),
                max_bpm: Tempo::MAX.bpm(),
                beats: settings.signature.beats(),
                max_beats: TimeSignature::MAX_BEATS,
                beat_unit: settings.signature.unit().denominator(),
                beat_units: BeatUnit::ALL.map(BeatUnit::denominator).to_vec(),
                subdivision: settings.subdivision,
                volume: settings.volume.percent(),
                max_volume: Volume::MAX.percent(),
                running: metronome.is_running(),
                can_tap: metronome.can_tap(),
                current_beat: metronome.current_beat(),
            },
            library: (self.layout.tool == Some(ToolId::Library))
                .then(|| library::view(&self.library.library, &self.library.location)),
            viewer: (self.layout.tool == Some(ToolId::Viewer))
                .then(|| viewer::view(&self.viewer, &self.library.library, &self.notes)),
        }
    }

    /// The title of the Viewer's Open score, if any.
    fn open_title(&self) -> Option<String> {
        let id = self.viewer.open_score()?.id;
        let score = self.library.library.score(id).ok()?;
        Some(score.title.to_string())
    }

    /// The window title, if it changed since the last call.
    pub fn title_change(&mut self) -> Option<String> {
        let score = match self.layout.tool {
            Some(ToolId::Viewer) => self.open_title(),
            _ => None,
        };
        let title = window_title(self.layout.tool, score.as_deref());
        if self.shown_title.as_ref() == Some(&title) {
            return None;
        }
        self.shown_title = Some(title.clone());
        Some(title)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::time::Duration;

    use myguitar_core::library::testing::MemoryFiles;
    use myguitar_core::library::{Order, TagOrder};
    use myguitar_core::metronome::Settings;
    use myguitar_core::metronome::testing::{PlayerCall, RecordingPlayer};
    use myguitar_core::viewer::testing::FakePdf;
    use serde_json::json;

    use super::*;
    use crate::library::tests::RecordingDesktop;

    type TestBackend = Backend<RecordingPlayer, MemoryFiles>;

    pub(crate) fn library_setup() -> LibrarySetup<MemoryFiles> {
        LibrarySetup {
            library: crate::library::tests::sample(),
            location: "D:/Library".to_owned(),
            desktop: Box::new(RecordingDesktop::default()),
        }
    }

    fn backend_with(layout: Layout) -> TestBackend {
        Backend::new(
            Saved {
                layout,
                ..Saved::default()
            },
            RecordingPlayer::default(),
            None,
            library_setup(),
            Arc::new(FakePdf::default()),
        )
    }

    fn backend() -> TestBackend {
        backend_with(Layout {
            tool: Some(ToolId::Metronome),
            panel_open: true,
        })
    }

    fn send(backend: &mut TestBackend, action: Action) -> View {
        backend
            .dispatch(action, Instant::now(), &mut |_| {})
            .unwrap()
    }

    /// Parses an action as the UI sends it.
    fn action(value: serde_json::Value) -> Action {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn actions_are_read_from_the_ui_json() {
        let cases = [
            (json!({ "type": "refresh" }), Action::Refresh),
            (
                json!({ "type": "chooseTool", "tool": "metronome" }),
                Action::ChooseTool {
                    tool: ToolId::Metronome,
                },
            ),
            (json!({ "type": "togglePanel" }), Action::TogglePanel),
            (json!({ "type": "back" }), Action::Back),
            (json!({ "type": "forward" }), Action::Forward),
            (json!({ "type": "toggle" }), Action::Toggle),
            (
                json!({ "type": "nudge", "delta": -5 }),
                Action::Nudge { delta: -5 },
            ),
            (
                json!({ "type": "setTempo", "bpm": 90 }),
                Action::SetTempo { bpm: 90 },
            ),
            (json!({ "type": "tap" }), Action::Tap),
            (
                json!({ "type": "setSignature", "beats": 7, "unit": 8 }),
                Action::SetSignature { beats: 7, unit: 8 },
            ),
            (
                json!({ "type": "setSubdivision", "subdivision": "Three" }),
                Action::SetSubdivision {
                    subdivision: Subdivision::Three,
                },
            ),
            (
                json!({ "type": "setVolume", "percent": 40 }),
                Action::SetVolume { percent: 40 },
            ),
        ];
        for (value, expected) in cases {
            assert_eq!(action(value.clone()), expected, "{value}");
        }
    }

    #[test]
    fn malformed_actions_are_rejected() {
        for value in [
            json!({ "type": "explode" }),
            json!({ "type": "chooseTool", "tool": "tuner" }),
            json!({ "type": "setTempo", "bpm": -3 }),
            json!({ "type": "setVolume", "percent": 1000 }),
            json!({ "type": "nudge" }),
            json!({ "type": "openScore" }),
            json!({ "type": "openScore", "id": -1 }),
            json!("toggle"),
        ] {
            assert!(
                serde_json::from_value::<Action>(value.clone()).is_err(),
                "{value}"
            );
        }
    }

    #[test]
    fn the_view_shows_the_settings_and_their_bounds() {
        let view = backend().view();
        assert_eq!(
            serde_json::to_value(&view).unwrap(),
            json!({
                "tool": "metronome",
                "panelShown": true,
                "audioError": null,
                "metronome": {
                    "bpm": 120, "minBpm": 30, "maxBpm": 300,
                    "beats": 4, "maxBeats": 16, "beatUnit": 4, "beatUnits": [4, 8],
                    "subdivision": "Off", "volume": 50, "maxVolume": 100,
                    "running": false, "canTap": true, "currentBeat": null
                },
                "library": null,
                "viewer": null
            })
        );
    }

    #[test]
    fn tempo_actions_adjust_the_tempo() {
        let mut backend = backend();
        for (delta, expected) in [(5, 125), (-1, 124), (-5, 119), (1, 120), (-1000, 30)] {
            let view = send(&mut backend, Action::Nudge { delta });
            assert_eq!(view.metronome.bpm, expected, "after {delta:+}");
        }
        assert_eq!(
            send(&mut backend, Action::SetTempo { bpm: 90 })
                .metronome
                .bpm,
            90
        );
    }

    #[test]
    fn toggle_starts_and_stops_playback() {
        let mut backend = backend();
        let view = send(&mut backend, Action::Toggle);
        assert!(view.metronome.running);
        assert!(!view.metronome.can_tap);
        assert!(!send(&mut backend, Action::Toggle).metronome.running);
        assert_eq!(
            backend.metronome().player().calls,
            [PlayerCall::Start(Settings::default()), PlayerCall::Stop]
        );
    }

    #[test]
    fn tapping_sets_the_tempo_while_stopped() {
        let mut backend = backend();
        let t0 = Instant::now();
        backend.dispatch(Action::Tap, t0, &mut |_| {}).unwrap();
        let view = backend
            .dispatch(Action::Tap, t0 + Duration::from_millis(600), &mut |_| {})
            .unwrap();
        assert_eq!(view.metronome.bpm, 100);
        assert!(backend.metronome().player().calls.is_empty());
    }

    #[test]
    fn tapping_is_ignored_while_running() {
        let mut backend = backend();
        send(&mut backend, Action::Toggle);
        let t0 = Instant::now();
        backend.dispatch(Action::Tap, t0, &mut |_| {}).unwrap();
        let view = backend
            .dispatch(Action::Tap, t0 + Duration::from_millis(600), &mut |_| {})
            .unwrap();
        assert_eq!(view.metronome.bpm, 120);
    }

    #[test]
    fn signature_subdivision_and_volume_are_set() {
        let mut backend = backend();
        send(&mut backend, Action::SetSignature { beats: 7, unit: 8 });
        send(
            &mut backend,
            Action::SetSubdivision {
                subdivision: Subdivision::Three,
            },
        );
        let view = send(&mut backend, Action::SetVolume { percent: 40 });
        let settings = backend.metronome().settings();
        assert_eq!(
            settings.signature,
            TimeSignature::new(7, BeatUnit::Eighth).unwrap()
        );
        assert_eq!(settings.subdivision, Subdivision::Three);
        assert_eq!((view.metronome.beats, view.metronome.beat_unit), (7, 8));
        assert_eq!(view.metronome.volume, 40);
    }

    #[test]
    fn out_of_range_values_change_nothing() {
        let mut backend = backend();
        let invalid = [
            (Action::SetTempo { bpm: 301 }, InvalidSetting::Tempo(301)),
            (
                Action::SetSignature { beats: 17, unit: 4 },
                InvalidSetting::Beats(17),
            ),
            (
                Action::SetSignature { beats: 3, unit: 2 },
                InvalidSetting::BeatUnit(2),
            ),
            (
                Action::SetVolume { percent: 101 },
                InvalidSetting::Volume(101),
            ),
        ];
        for (action, error) in invalid {
            assert_eq!(
                backend.dispatch(action, Instant::now(), &mut |_| {}),
                Err(error.into())
            );
        }
        assert_eq!(*backend.metronome().settings(), Settings::default());
    }

    #[test]
    fn shows_the_beat_being_played_only_while_running() {
        let mut backend = backend();
        backend.metronome().player().set_beat(Some(2));
        assert_eq!(
            send(&mut backend, Action::Refresh).metronome.current_beat,
            None
        );
        let view = send(&mut backend, Action::Toggle);
        assert_eq!(view.metronome.current_beat, Some(2));
    }

    #[test]
    fn reports_a_missing_audio_output() {
        let backend = Backend::new(
            Saved::default(),
            RecordingPlayer::default(),
            Some("no audio output device found".to_owned()),
            library_setup(),
            Arc::new(FakePdf::default()),
        );
        assert_eq!(
            backend.view().audio_error.as_deref(),
            Some("no audio output device found")
        );
    }

    #[test]
    fn the_orders_are_saved_and_restored() {
        let mut backend = backend();
        assert_eq!(backend.saved().order, Order::Title);
        assert_eq!(backend.saved().tag_order, TagOrder::Name);
        send(
            &mut backend,
            action(json!({ "type": "setOrder", "order": "lastOpened" })),
        );
        send(
            &mut backend,
            action(json!({ "type": "setTagOrder", "order": "scores" })),
        );
        let saved = backend.saved();
        assert_eq!(saved.order, Order::LastOpened);
        assert_eq!(saved.tag_order, TagOrder::Scores);
        let restored = Backend::new(
            saved,
            RecordingPlayer::default(),
            None,
            library_setup(),
            Arc::new(FakePdf::default()),
        );
        assert_eq!(restored.saved().order, Order::LastOpened);
        assert_eq!(restored.saved().tag_order, TagOrder::Scores);
    }

    #[test]
    fn without_a_tool_the_panel_shows_even_if_saved_hidden() {
        for panel_open in [true, false] {
            let backend = backend_with(Layout {
                tool: None,
                panel_open,
            });
            assert!(backend.view().panel_shown, "panel_open: {panel_open}");
        }
    }

    #[test]
    fn choosing_a_tool_opens_it_and_hides_the_panel() {
        let mut backend = backend_with(Layout::default());
        let view = send(
            &mut backend,
            Action::ChooseTool {
                tool: ToolId::Metronome,
            },
        );
        assert_eq!(view.tool, Some(ToolId::Metronome));
        assert!(!view.panel_shown);
        assert_eq!(backend.layout().tool, Some(ToolId::Metronome));
        assert!(!backend.layout().panel_open);
    }

    fn choose(backend: &mut TestBackend, tool: ToolId) -> View {
        send(backend, Action::ChooseTool { tool })
    }

    /// The Tool shown after each action, as `ToolId::name` spells it.
    fn tools_after(backend: &mut TestBackend, actions: &[Action]) -> Vec<&'static str> {
        let tool = |view: View| view.tool.map_or("none", ToolId::name);
        actions
            .iter()
            .map(|action| tool(send(backend, action.clone())))
            .collect()
    }

    #[test]
    fn back_and_forward_walk_the_tools_shown() {
        let mut backend = backend();
        choose(&mut backend, ToolId::Library);
        choose(&mut backend, ToolId::Viewer);
        use Action::{Back, Forward};
        assert_eq!(
            tools_after(
                &mut backend,
                &[Back, Back, Back, Back, Forward, Forward, Forward, Forward]
            ),
            [
                "Library",
                "Metronome",
                "Library",
                "Library",
                "Metronome",
                "Library",
                "Viewer",
                "Viewer"
            ]
        );
    }

    #[test]
    fn choosing_the_tool_shown_adds_no_step() {
        let mut backend = backend();
        choose(&mut backend, ToolId::Library);
        choose(&mut backend, ToolId::Library);
        use Action::Back;
        assert_eq!(
            tools_after(&mut backend, &[Back, Back, Back]),
            ["Metronome", "Library", "Library"]
        );
    }

    #[test]
    fn choosing_a_tool_after_back_forgets_the_later_steps() {
        let mut backend = backend();
        choose(&mut backend, ToolId::Library);
        send(&mut backend, Action::Back);
        choose(&mut backend, ToolId::Viewer);
        use Action::{Back, Forward};
        assert_eq!(
            tools_after(&mut backend, &[Forward, Back, Forward]),
            ["Viewer", "Metronome", "Viewer"]
        );
    }

    #[test]
    fn the_welcome_screen_is_no_step() {
        let mut backend = backend_with(Layout::default());
        assert_eq!(tools_after(&mut backend, &[Action::Back]), ["none"]);
        choose(&mut backend, ToolId::Library);
        use Action::{Back, Forward};
        assert_eq!(
            tools_after(&mut backend, &[Back, Forward]),
            ["Library", "Library"]
        );
    }

    #[test]
    fn the_library_lies_behind_the_tool_shown_at_launch() {
        use Action::{Back, Forward};
        let mut backend = backend();
        assert_eq!(
            tools_after(&mut backend, &[Back, Back, Forward, Forward]),
            ["Library", "Library", "Metronome", "Metronome"]
        );
        let mut backend = backend_with(Layout {
            tool: Some(ToolId::Library),
            panel_open: false,
        });
        assert_eq!(
            tools_after(&mut backend, &[Back, Forward]),
            ["Library", "Library"]
        );
    }

    #[test]
    fn back_hides_the_panel_as_choosing_a_tool_does() {
        let mut backend = backend();
        choose(&mut backend, ToolId::Library);
        send(&mut backend, Action::TogglePanel);
        let view = send(&mut backend, Action::Back);
        assert_eq!(view.tool, Some(ToolId::Metronome));
        assert!(!view.panel_shown);
    }

    #[test]
    fn the_metronome_keeps_playing_through_the_history() {
        let mut backend = backend();
        send(&mut backend, Action::Toggle);
        choose(&mut backend, ToolId::Library);
        let view = send(&mut backend, Action::Back);
        assert!(view.metronome.running);
    }

    #[test]
    fn back_to_another_score_records_it_as_opened() {
        let mut backend = backend();
        send(&mut backend, Action::OpenScore { id: 2 });
        choose(&mut backend, ToolId::Library);
        send(&mut backend, Action::OpenScore { id: 1 });
        let library = &mut backend.library.library;
        library.opened(ScoreId(2), 0).unwrap();
        send(&mut backend, Action::Back);
        send(&mut backend, Action::Back);
        let last_opened = |backend: &TestBackend, id| {
            backend
                .library
                .library
                .score(ScoreId(id))
                .unwrap()
                .last_opened
        };
        assert_ne!(last_opened(&backend, 2), Some(0));
        send(&mut backend, Action::Back);
        let library = &mut backend.library.library;
        library.opened(ScoreId(2), 0).unwrap();
        send(&mut backend, Action::Forward);
        assert_eq!(last_opened(&backend, 2), Some(0), "it is the Open score");
    }

    #[test]
    fn the_panel_can_be_hidden_and_shown_again() {
        let mut backend = backend();
        assert!(!send(&mut backend, Action::TogglePanel).panel_shown);
        assert!(!backend.layout().panel_open);
        assert!(send(&mut backend, Action::TogglePanel).panel_shown);
    }

    #[test]
    fn the_window_title_names_the_open_tool() {
        assert_eq!(window_title(None, None), "myguitar");
        assert_eq!(
            window_title(Some(ToolId::Metronome), None),
            "myguitar — Metronome"
        );
    }

    #[test]
    fn the_title_is_reported_only_when_it_changes() {
        let mut backend = backend_with(Layout::default());
        assert_eq!(backend.title_change().as_deref(), Some("myguitar"));
        assert_eq!(backend.title_change(), None);
        send(
            &mut backend,
            Action::ChooseTool {
                tool: ToolId::Metronome,
            },
        );
        assert_eq!(
            backend.title_change().as_deref(),
            Some("myguitar — Metronome")
        );
        assert_eq!(backend.title_change(), None);
    }

    #[test]
    fn library_actions_are_read_from_the_ui_json() {
        assert_eq!(
            action(json!({ "type": "chooseTool", "tool": "library" })),
            Action::ChooseTool {
                tool: ToolId::Library
            }
        );
        assert_eq!(
            action(json!({ "type": "setSearch", "text": "layla" })),
            Action::Library(LibraryAction::SetSearch {
                text: "layla".into()
            })
        );
        assert_eq!(
            action(json!({ "type": "chooseTag", "tag": "Bules", "choice": null })),
            Action::Library(LibraryAction::ChooseTag {
                tag: "Bules".into(),
                choice: None
            })
        );
        assert_eq!(
            action(
                json!({ "type": "acceptSuggestion", "index": 2, "tag": "Drop D", "accepted": true })
            ),
            Action::Library(LibraryAction::AcceptSuggestion {
                index: 2,
                tag: "Drop D".into(),
                accepted: true
            })
        );
        assert_eq!(
            action(json!({ "type": "useImportTitle", "index": 1, "used": true })),
            Action::Library(LibraryAction::UseImportTitle {
                index: 1,
                used: true
            })
        );
        assert_eq!(
            action(json!({ "type": "setRelevance", "relevance": "many" })),
            Action::Library(LibraryAction::SetRelevance {
                relevance: myguitar_core::library::Relevance::Many
            })
        );
        assert_eq!(
            action(json!({ "type": "useImportTitles" })),
            Action::Library(LibraryAction::UseImportTitles)
        );
        assert_eq!(
            action(json!({ "type": "acceptSuggestionForAll", "tag": "Drop D" })),
            Action::Library(LibraryAction::AcceptSuggestionForAll {
                tag: "Drop D".into()
            })
        );
    }

    #[test]
    fn the_library_view_is_sent_only_while_the_library_is_open() {
        let mut backend = backend();
        assert_eq!(backend.view().library, None);
        let view = send(
            &mut backend,
            Action::ChooseTool {
                tool: ToolId::Library,
            },
        );
        let library = view.library.unwrap();
        assert_eq!(library.location, "D:/Library");
        assert_eq!(library.total, 2);
        assert_eq!(
            window_title(Some(ToolId::Library), None),
            "myguitar — Library"
        );
    }

    #[test]
    fn library_actions_reach_the_library() {
        let mut backend = backend_with(Layout {
            tool: Some(ToolId::Library),
            panel_open: true,
        });
        let view = send(
            &mut backend,
            action(json!({ "type": "setSearch", "text": "black" })),
        );
        let titles: Vec<String> = view
            .library
            .unwrap()
            .scores
            .into_iter()
            .map(|s| s.title)
            .collect();
        assert_eq!(titles, ["Blackbird"]);
        let error = backend
            .dispatch(
                action(json!({ "type": "deleteSelected" })),
                Instant::now(),
                &mut |_| {},
            )
            .unwrap_err();
        assert_eq!(error.to_string(), "No score is selected");
    }

    #[test]
    fn an_import_reports_its_progress_as_the_ui_reads_it() {
        let mut backend = backend();
        let mut seen = Vec::new();
        backend
            .dispatch(
                action(json!({ "type": "prepareImport", "paths": ["C:/In/Folk/Blackbird.pdf"] })),
                Instant::now(),
                &mut |progress| seen.push(serde_json::to_value(progress).unwrap()),
            )
            .unwrap();
        assert_eq!(
            seen,
            [
                json!({ "type": "reviewing", "done": 0, "total": 1 }),
                json!({ "type": "reviewing", "done": 1, "total": 1 }),
            ]
        );
    }

    #[test]
    fn a_reimport_of_several_scores_reports_its_progress_as_the_ui_reads_it() {
        let mut backend = backend_with(Layout {
            tool: Some(ToolId::Library),
            panel_open: true,
        });
        let mut seen = Vec::new();
        for value in [
            json!({ "type": "selectAll" }),
            json!({ "type": "reimportSelected" }),
        ] {
            backend
                .dispatch(action(value), Instant::now(), &mut |progress| {
                    seen.push(serde_json::to_value(progress).unwrap())
                })
                .unwrap();
        }
        assert_eq!(
            seen.first(),
            Some(&json!({ "type": "reimporting", "done": 0, "total": 2 }))
        );
    }
}
