//! The Viewer as the UI sees it: its view.

use myguitar_core::library::{Files, Library, ScoreId};
use myguitar_core::viewer::{
    Contents, Link, Page, PageSize, PagesPerSpread, Pdf, Place, Scrolling, SpreadTime, Viewer, Zoom,
};
use serde::Serialize;

use crate::annotations::{AnnotationView, Notes};

/// What the Viewer shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewerView {
    /// The Open score, if any.
    pub score: Option<OpenScoreView>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenScoreView {
    pub id: u64,
    pub title: String,
    /// From 1.
    pub page: u16,
    /// `None` when the PDF cannot be read.
    pub pages: Option<u16>,
    /// The size of each page, `[width, height]` in points; empty when the
    /// PDF cannot be read.
    pub sizes: Vec<PageSize>,
    /// Why the PDF cannot be shown, if so.
    pub problem: Option<String>,
    /// `"wholePage"`, `"fullWidth"`, or a percentage of Whole page.
    pub zoom: Zoom,
    /// How many pages are shown side by side, from 1 to 4.
    pub pages_per_spread: PagesPerSpread,
    /// The page that starts a Spread, its Cover pages before it: within the
    /// pages, if they are known.
    pub first_page_of_music: u16,
    /// `"pageByPage"`, `"vertical"` or `"horizontal"`.
    pub scrolling: Scrolling,
    /// The seconds the Autoscroll takes per Spread, from 1 to 600.
    pub spread_time: SpreadTime,
    /// Where on the page to show, as shares of it; `null` is its top.
    pub place: Option<Place>,
    /// The Links between its pages, page by page; empty when the PDF cannot
    /// be read.
    pub links: Vec<Link>,
    /// Its Annotations on its pages, in the order they were placed; empty
    /// when the PDF cannot be read.
    pub annotations: Vec<AnnotationView>,
    /// Why its Annotations cannot be shown or changed, if so.
    pub annotations_problem: Option<String>,
    /// Whether its Annotations are hidden.
    pub annotations_hidden: bool,
    /// Whether Undo and Redo have a change of its Annotations to take
    /// back or do again.
    pub can_undo: bool,
    pub can_redo: bool,
}

/// What the Viewer can know of a Score's PDF. A missing file or a PDF
/// that cannot be read leaves it unreadable, with the reason; Links that
/// cannot be read leave it without Links.
pub fn contents<F: Files>(library: &Library<F>, pdf: &dyn Pdf, id: ScoreId) -> Contents {
    let path = match library.path_of(id) {
        Ok(path) => path,
        Err(error) => return Contents::Unreadable(error.to_string()),
    };
    match pdf.page_sizes(&path) {
        Ok(sizes) => Contents::readable(sizes, pdf.links(&path).unwrap_or_default()),
        Err(error) => Contents::Unreadable(error.to_string()),
    }
}

/// Shows the saved Open score again, at its saved page and the zoom it
/// keeps, if it is still in the Library. It is not recorded as opened.
pub fn restore<F: Files>(
    viewer: &mut Viewer,
    library: &Library<F>,
    pdf: &dyn Pdf,
    id: ScoreId,
    page: Page,
) {
    if let Ok(score) = library.score(id) {
        viewer.restore(id, page, contents(library, pdf, id), score.settings);
    }
}

/// Keeps the Viewer in step with the Library after a Library action: the
/// Open score leaves the Viewer with the Library, and is read again after a
/// Reimport, with its new settings.
pub fn follow<F: Files>(viewer: &mut Viewer, library: &Library<F>, pdf: &dyn Pdf, reimport: bool) {
    let Some(id) = viewer.open_score().map(|open| open.id) else {
        return;
    };
    match library.score(id) {
        Err(_) => viewer.close(),
        Ok(score) if reimport => viewer.refresh(contents(library, pdf, id), score.settings),
        Ok(_) => {}
    }
}

pub fn view<F: Files>(viewer: &Viewer, library: &Library<F>, notes: &Notes) -> ViewerView {
    let score = viewer.open_score().map(|open| {
        let settings = open.settings;
        let (pages, sizes, links, problem, music) = match &open.contents {
            Contents::Pages { sizes, links } => (
                Some(sizes.count().get()),
                sizes.all().to_vec(),
                links.clone(),
                None,
                settings.spreads(sizes).music,
            ),
            Contents::Unreadable(reason) => (
                None,
                Vec::new(),
                Vec::new(),
                Some(reason.clone()),
                settings.first_page_of_music,
            ),
        };
        let (annotations, annotations_problem) = notes.view(open.id, pages.unwrap_or(0));
        let (can_undo, can_redo) = notes.can(open.id);
        OpenScoreView {
            id: open.id.0,
            title: library
                .score(open.id)
                .map(|score| score.title.to_string())
                .unwrap_or_default(),
            page: open.page.number(),
            pages,
            sizes,
            problem,
            zoom: settings.zoom,
            pages_per_spread: settings.pages_per_spread,
            first_page_of_music: music.number(),
            scrolling: settings.scrolling,
            spread_time: settings.spread_time,
            place: open.place,
            links,
            annotations,
            annotations_problem,
            annotations_hidden: settings.annotations_hidden,
            can_undo,
            can_redo,
        }
    });
    ViewerView { score }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Instant;

    use myguitar_core::metronome::testing::RecordingPlayer;
    use myguitar_core::viewer::testing::FakePdf;
    use serde_json::json;

    use crate::backend::tests::library_setup;
    use crate::{
        Action, ActionError, Backend, Layout, LibrarySetup, Saved, ToolId, View, window_title,
    };
    use myguitar_core::library::testing::MemoryFiles;
    use myguitar_core::library::{Library, ScoreId};
    use myguitar_core::viewer::{Area, Destination, Link, Page, Settings, Zoom};
    use myguitar_score_header::PageChars;

    type TestBackend = Backend<RecordingPlayer, MemoryFiles>;

    /// Layla (id 1) has 7 pages, Blackbird (id 2) is damaged. The library
    /// is open.
    fn backend_from(saved: Saved) -> (TestBackend, Arc<FakePdf>) {
        backend_over(saved, library_setup())
    }

    fn backend_over(
        saved: Saved,
        library: LibrarySetup<MemoryFiles>,
    ) -> (TestBackend, Arc<FakePdf>) {
        let pdf = Arc::new(FakePdf::default());
        pdf.set_pages("Library/1.pdf", 7);
        pdf.set_unreadable("Library/2.pdf", "damaged");
        let backend = Backend::new(
            saved,
            RecordingPlayer::default(),
            None,
            library,
            pdf.clone(),
        );
        (backend, pdf)
    }

    /// Saved with the library open.
    fn in_library() -> Saved {
        Saved {
            layout: Layout {
                tool: Some(ToolId::Library),
                panel_open: true,
            },
            ..Saved::default()
        }
    }

    fn backend() -> (TestBackend, Arc<FakePdf>) {
        backend_from(in_library())
    }

    fn act(backend: &mut TestBackend, value: serde_json::Value) -> Result<View, ActionError> {
        let action: Action = serde_json::from_value(value).unwrap();
        backend.dispatch(action, Instant::now(), &mut |_| {})
    }

    fn send(backend: &mut TestBackend, value: serde_json::Value) -> View {
        act(backend, value).unwrap()
    }

    /// The Viewer's part of the view, as the UI reads it.
    fn shown(view: &View) -> serde_json::Value {
        serde_json::to_value(&view.viewer).unwrap()
    }

    #[test]
    fn opening_a_score_shows_its_first_page_in_the_viewer() {
        let (mut backend, _) = backend();
        let view = send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        assert_eq!(view.tool, Some(ToolId::Viewer));
        assert!(!view.panel_shown);
        let a4 = json!([595.0, 842.0]);
        assert_eq!(
            shown(&view),
            json!({ "score": {
                "id": 1, "title": "Layla", "page": 1, "pages": 7, "sizes": vec![a4; 7],
                "problem": null,
                "zoom": "wholePage", "pagesPerSpread": 2, "firstPageOfMusic": 1,
                "scrolling": "pageByPage", "spreadTime": 60, "place": null, "links": [],
                "annotations": [], "annotationsProblem": null, "annotationsHidden": false,
                "canUndo": false, "canRedo": false
            } })
        );
    }

    /// The titles the library shows, in order.
    fn titles(view: &View) -> Vec<String> {
        let scores = &view.library.as_ref().unwrap().scores;
        scores.iter().map(|score| score.title.clone()).collect()
    }

    #[test]
    fn opening_a_score_records_it_as_last_opened() {
        let (mut backend, _) = backend();
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        send(
            &mut backend,
            json!({ "type": "chooseTool", "tool": "library" }),
        );
        let view = send(
            &mut backend,
            json!({ "type": "setOrder", "order": "lastOpened" }),
        );
        assert_eq!(titles(&view), ["Layla", "Blackbird"]);
    }

    #[test]
    fn a_score_without_its_pdf_does_not_open() {
        let mut library = library_setup();
        let mut files = library.library.files().clone();
        files.scores.remove(&ScoreId(1));
        library.library = Library::open(files, &FakePdf::default());
        let (mut backend, _) = backend_over(in_library(), library);
        for id in [1, 9] {
            let error = act(&mut backend, json!({ "type": "openScore", "id": id }));
            assert!(error.is_err(), "{id}");
        }
        let view = send(&mut backend, json!({ "type": "refresh" }));
        assert_eq!(view.tool, Some(ToolId::Library));
        assert_eq!(backend.saved().layout.tool, Some(ToolId::Library));
    }

    #[test]
    fn an_unreadable_score_opens_with_its_problem() {
        let (mut backend, _) = backend();
        let view = send(&mut backend, json!({ "type": "openScore", "id": 2 }));
        assert_eq!(
            shown(&view),
            json!({ "score": {
                "id": 2, "title": "Blackbird", "page": 1, "pages": null, "sizes": [],
                "problem": "damaged",
                "zoom": "wholePage", "pagesPerSpread": 2, "firstPageOfMusic": 1,
                "scrolling": "pageByPage", "spreadTime": 60, "place": null, "links": [],
                "annotations": [], "annotationsProblem": null, "annotationsHidden": false,
                "canUndo": false, "canRedo": false
            } })
        );
    }

    #[test]
    fn the_view_gives_the_size_of_each_page() {
        let (mut backend, pdf) = backend();
        pdf.set_sizes("Library/1.pdf", &[(595.0, 842.0), (842.0, 595.5)]);
        let view = send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        assert_eq!(
            shown(&view)["score"]["sizes"],
            json!([[595.0, 842.0], [842.0, 595.5]])
        );
    }

    /// The page the Viewer shows.
    fn page(view: &View) -> u16 {
        view.viewer.as_ref().unwrap().score.as_ref().unwrap().page
    }

    #[test]
    fn pages_turn_within_the_score() {
        let (mut backend, _) = backend();
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        for (action, expected) in [
            ("previousPage", 1),
            ("nextPage", 3),
            ("lastPage", 7),
            ("nextPage", 7),
            ("previousPage", 5),
            ("firstPage", 1),
        ] {
            let view = send(&mut backend, json!({ "type": action }));
            assert_eq!(page(&view), expected, "{action}");
        }
    }

    #[test]
    fn pages_turn_in_vain_without_an_open_score() {
        let (mut backend, _) = backend();
        let view = send(&mut backend, json!({ "type": "nextPage" }));
        assert_eq!(view.viewer, None);
        send(
            &mut backend,
            json!({ "type": "chooseTool", "tool": "viewer" }),
        );
        let view = send(&mut backend, json!({ "type": "lastPage" }));
        assert_eq!(shown(&view), json!({ "score": null }));
    }

    /// Opens Layla at its last page, then goes back to the library and
    /// selects it.
    fn layla_selected_at_its_last_page(backend: &mut TestBackend) {
        send(backend, json!({ "type": "openScore", "id": 1 }));
        send(backend, json!({ "type": "lastPage" }));
        send(backend, json!({ "type": "chooseTool", "tool": "library" }));
        send(
            backend,
            json!({ "type": "select", "id": 1, "mode": "replace" }),
        );
    }

    #[test]
    fn deleting_the_open_score_empties_the_viewer() {
        let (mut backend, _) = backend();
        layla_selected_at_its_last_page(&mut backend);
        send(&mut backend, json!({ "type": "deleteSelected" }));
        let view = send(
            &mut backend,
            json!({ "type": "chooseTool", "tool": "viewer" }),
        );
        assert_eq!(shown(&view), json!({ "score": null }));
    }

    #[test]
    fn reimporting_the_open_score_reads_its_pages_again() {
        let mut library = library_setup();
        let source = "C:/In/Blues/Layla.pdf";
        library
            .library
            .files_mut()
            .add(source, b"%PDF-1.7 layla v2");
        let (mut backend, pdf) = backend_over(in_library(), library);
        layla_selected_at_its_last_page(&mut backend);
        pdf.set_pages("Library/1.pdf", 4);
        let second = Page::new(2).unwrap();
        pdf.set_first_page("Library/1.pdf", second, PageChars::default());
        send(&mut backend, json!({ "type": "reimportSelected" }));
        let view = send(
            &mut backend,
            json!({ "type": "chooseTool", "tool": "viewer" }),
        );
        let score = view.viewer.unwrap().score.unwrap();
        assert_eq!(score.first_page_of_music, 2, "found again");
        assert_eq!((score.page, score.pages), (4, Some(4)), "the last Spread");
    }

    /// The Annotations of the Open score, as the UI reads them.
    fn annotations(view: &View) -> serde_json::Value {
        shown(view)["score"]["annotations"].clone()
    }

    fn annotation(id: u64, page: u16, x: f64, text: &str) -> serde_json::Value {
        json!({ "id": id, "page": page, "place": { "x": x, "y": 0.5 },
            "kind": "text", "text": text })
    }

    #[test]
    fn annotations_are_placed_edited_moved_and_removed() {
        let (mut backend, _) = backend();
        let view = send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        assert_eq!(annotations(&view), json!([]));
        assert_eq!(shown(&view)["score"]["annotationsProblem"], json!(null));
        let add = |page: u16, text: &str| {
            json!({ "type": "addAnnotation", "page": page,
                "place": { "x": 0.25, "y": 0.5 }, "text": text })
        };
        send(&mut backend, add(2, "  palm mute "));
        let view = send(&mut backend, add(7, "let\nring"));
        assert_eq!(
            annotations(&view),
            json!([
                annotation(0, 2, 0.25, "palm mute"),
                annotation(1, 7, 0.25, "let\nring")
            ])
        );
        // An empty text places nothing.
        let view = send(&mut backend, add(3, " \n "));
        assert_eq!(annotations(&view).as_array().unwrap().len(), 2);

        send(
            &mut backend,
            json!({ "type": "setAnnotationText", "id": 0, "text": "slide" }),
        );
        let view = send(
            &mut backend,
            json!({ "type": "moveAnnotation", "id": 0, "place": { "x": 0.75, "y": 0.5 } }),
        );
        assert_eq!(annotations(&view)[0], annotation(0, 2, 0.75, "slide"));
        // An empty text removes it, as removing does.
        send(
            &mut backend,
            json!({ "type": "setAnnotationText", "id": 0, "text": "" }),
        );
        let view = send(&mut backend, json!({ "type": "removeAnnotation", "id": 1 }));
        assert_eq!(annotations(&view), json!([]));
    }

    #[test]
    fn annotations_are_checked() {
        let (mut backend, _) = backend();
        let place = json!({ "x": 0.25, "y": 0.5 });
        let add = |page: u16, text: &str| json!({ "type": "addAnnotation", "page": page, "place": place, "text": text });
        assert_eq!(
            act(&mut backend, add(1, "x")).unwrap_err().to_string(),
            "No score is open."
        );
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        assert_eq!(
            act(&mut backend, add(8, "x")).unwrap_err().to_string(),
            "This score has no page 8."
        );
        assert_eq!(
            act(&mut backend, add(1, &"x".repeat(1001)))
                .unwrap_err()
                .to_string(),
            "an annotation holds at most 1000 characters"
        );
        for missing in [
            json!({ "type": "setAnnotationText", "id": 5, "text": "x" }),
            json!({ "type": "moveAnnotation", "id": 5, "place": place }),
            json!({ "type": "removeAnnotation", "id": 5 }),
        ] {
            assert_eq!(
                act(&mut backend, missing).unwrap_err().to_string(),
                "This annotation no longer exists."
            );
        }
        for wrong in [
            json!({ "type": "addAnnotation", "page": 0, "place": place, "text": "x" }),
            json!({ "type": "addAnnotation", "page": 1, "place": { "x": 1.5, "y": 0 }, "text": "x" }),
            json!({ "type": "addAnnotation", "page": 1, "place": place }),
            json!({ "type": "moveAnnotation", "id": -1, "place": place }),
        ] {
            assert!(
                serde_json::from_value::<Action>(wrong.clone()).is_err(),
                "{wrong}"
            );
        }
        // An unreadable PDF has no page to place one on.
        send(&mut backend, json!({ "type": "openScore", "id": 2 }));
        assert_eq!(
            act(&mut backend, add(1, "x")).unwrap_err().to_string(),
            "This score has no page 1."
        );
    }

    #[test]
    fn strokes_are_drawn_simplified_and_erased_as_one_step() {
        let (mut backend, _) = backend();
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        let view = send(
            &mut backend,
            json!({ "type": "addStroke", "page": 3, "place": { "x": 0.1, "y": 0.5 },
                "points": [{ "x": 0.2, "y": 0.5 }, { "x": 0.3, "y": 0.5 }, { "x": 0.3, "y": 0.6 }],
                "color": "green", "thickness": "fine" }),
        );
        assert_eq!(
            annotations(&view),
            json!([{ "id": 0, "page": 3, "place": { "x": 0.1, "y": 0.5 },
                "kind": "stroke", "points": [{ "x": 0.3, "y": 0.5 }, { "x": 0.3, "y": 0.6 }],
                "color": "green", "thickness": "fine" }])
        );
        // A dot.
        send(
            &mut backend,
            json!({ "type": "addStroke", "page": 1, "place": { "x": 0.1, "y": 0.5 }, "points": [],
                "color": "blue", "thickness": "medium" }),
        );
        send(
            &mut backend,
            json!({ "type": "addAnnotation", "page": 1,
                "place": { "x": 0.25, "y": 0.5 }, "text": "slide" }),
        );
        let view = send(
            &mut backend,
            json!({ "type": "eraseAnnotations", "ids": [0, 1] }),
        );
        assert_eq!(annotations(&view), json!([annotation(2, 1, 0.25, "slide")]));
        let view = send(&mut backend, json!({ "type": "undo" }));
        assert_eq!(annotations(&view).as_array().unwrap().len(), 3);
        // Nothing left to erase: no step.
        send(&mut backend, json!({ "type": "redo" }));
        let view = send(
            &mut backend,
            json!({ "type": "eraseAnnotations", "ids": [0, 1] }),
        );
        assert_eq!(shown(&view)["score"]["canRedo"], json!(false));
        send(&mut backend, json!({ "type": "undo" }));
        let view = send(&mut backend, json!({ "type": "undo" }));
        assert_eq!(
            annotations(&view).as_array().unwrap().len(),
            2,
            "the erasing taken back"
        );
    }

    #[test]
    fn strokes_are_checked() {
        let (mut backend, _) = backend();
        let place = json!({ "x": 0.25, "y": 0.5 });
        let stroke = |page: u16, points: serde_json::Value| {
            json!({ "type": "addStroke", "page": page, "place": place, "points": points,
                "color": "black", "thickness": "thick" })
        };
        assert_eq!(
            act(&mut backend, stroke(1, json!([])))
                .unwrap_err()
                .to_string(),
            "No score is open."
        );
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        assert_eq!(
            act(&mut backend, stroke(8, json!([])))
                .unwrap_err()
                .to_string(),
            "This score has no page 8."
        );
        let many = vec![place.clone(); 20_001];
        assert_eq!(
            act(&mut backend, stroke(1, json!(many)))
                .unwrap_err()
                .to_string(),
            "a stroke holds at most 20000 points"
        );
        assert!(
            serde_json::from_value::<Action>(stroke(1, json!([{ "x": 1.5, "y": 0 }]))).is_err()
        );
        for (field, value) in [("color", json!("pink")), ("thickness", json!(3))] {
            let mut off = stroke(1, json!([]));
            off[field] = value;
            assert!(serde_json::from_value::<Action>(off).is_err(), "{field}");
        }
        send(&mut backend, stroke(1, json!([])));
        assert_eq!(
            act(
                &mut backend,
                json!({ "type": "setAnnotationText", "id": 0, "text": "x" })
            )
            .unwrap_err()
            .to_string(),
            "Only a text annotation has a text."
        );
        assert_eq!(
            act(
                &mut backend,
                json!({ "type": "moveAnnotation", "id": 0, "place": { "x": 0.5, "y": 0.5 } })
            )
            .unwrap_err()
            .to_string(),
            "A stroke cannot be moved."
        );
        // Removing it is as for a text.
        let view = send(&mut backend, json!({ "type": "removeAnnotation", "id": 0 }));
        assert_eq!(annotations(&view), json!([]));
    }

    #[test]
    fn annotations_are_undone_and_redone() {
        let (mut backend, _) = backend();
        assert_eq!(
            act(&mut backend, json!({ "type": "undo" }))
                .unwrap_err()
                .to_string(),
            "No score is open."
        );
        assert!(act(&mut backend, json!({ "type": "redo" })).is_err());
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        send(
            &mut backend,
            json!({ "type": "addAnnotation", "page": 2,
                "place": { "x": 0.25, "y": 0.5 }, "text": "slide" }),
        );
        let view = send(&mut backend, json!({ "type": "removeAnnotation", "id": 0 }));
        let can = |view: &View| {
            let score = &shown(view)["score"];
            (score["canUndo"].clone(), score["canRedo"].clone())
        };
        assert_eq!(can(&view), (json!(true), json!(false)));
        let view = send(&mut backend, json!({ "type": "undo" }));
        assert_eq!(annotations(&view), json!([annotation(0, 2, 0.25, "slide")]));
        assert_eq!(can(&view), (json!(true), json!(true)));
        let view = send(&mut backend, json!({ "type": "redo" }));
        assert_eq!(annotations(&view), json!([]));
    }

    #[test]
    fn each_score_keeps_whether_its_annotations_are_hidden() {
        let (mut backend, _) = backend();
        let hide = |hidden: bool| json!({ "type": "setAnnotationsHidden", "hidden": hidden });
        let hidden = |view: &View| shown(view)["score"]["annotationsHidden"].clone();
        let view = send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        assert_eq!(hidden(&view), json!(false));
        assert_eq!(hidden(&send(&mut backend, hide(true))), json!(true));
        let view = send(&mut backend, json!({ "type": "openScore", "id": 2 }));
        assert_eq!(hidden(&view), json!(false));
        let view = send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        assert_eq!(hidden(&view), json!(true));
        assert_eq!(hidden(&send(&mut backend, hide(false))), json!(false));
        let wrong = json!({ "type": "setAnnotationsHidden", "hidden": "yes" });
        assert!(serde_json::from_value::<Action>(wrong).is_err());
    }

    #[test]
    fn each_score_shows_its_saved_annotations_on_its_pages() {
        let mut library = library_setup();
        let saved = json!({ "version": 1, "annotations": [
            annotation(3, 2, 0.5, "palm mute"), annotation(4, 9, 0.5, "past the end")
        ] });
        let files = library.library.files_mut();
        files.annotations.insert(ScoreId(1), saved.to_string());
        files.annotations.insert(ScoreId(2), "{ damaged".into());
        let (mut backend, _) = backend_over(saved_viewer(1, 1), library);
        // Kept, but not shown past the last page.
        assert_eq!(
            annotations(&backend.view()),
            json!([annotation(3, 2, 0.5, "palm mute")])
        );
        let view = send(&mut backend, json!({ "type": "openScore", "id": 2 }));
        let problem = shown(&view)["score"]["annotationsProblem"].clone();
        assert!(
            problem
                .as_str()
                .unwrap()
                .starts_with("The annotations of this score cannot be shown"),
            "{problem}"
        );
        let view = send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        assert_eq!(annotations(&view).as_array().unwrap().len(), 1);
    }

    #[test]
    fn reimport_keeps_the_annotations_past_the_last_page() {
        let mut library = library_setup();
        let source = "C:/In/Blues/Layla.pdf";
        library
            .library
            .files_mut()
            .add(source, b"%PDF-1.7 layla v2");
        let (mut backend, pdf) = backend_over(in_library(), library);
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        send(
            &mut backend,
            json!({ "type": "addAnnotation", "page": 6,
                "place": { "x": 0.5, "y": 0.5 }, "text": "coda" }),
        );
        layla_selected_at_its_last_page(&mut backend);
        pdf.set_pages("Library/1.pdf", 4);
        send(&mut backend, json!({ "type": "reimportSelected" }));
        let view = send(
            &mut backend,
            json!({ "type": "chooseTool", "tool": "viewer" }),
        );
        assert_eq!(annotations(&view), json!([]), "page 6 is gone");
        // A PDF with the page again shows it again.
        pdf.set_pages("Library/1.pdf", 7);
        let view = send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        assert_eq!(annotations(&view), json!([annotation(0, 6, 0.5, "coda")]));
    }

    fn saved_viewer(id: u64, page: u16) -> Saved {
        Saved {
            layout: Layout {
                tool: Some(ToolId::Viewer),
                panel_open: false,
            },
            open_score: Some((ScoreId(id), Page::new(page).unwrap())),
            ..Saved::default()
        }
    }

    #[test]
    fn the_open_score_and_its_page_are_saved() {
        let (mut backend, _) = backend();
        assert_eq!(backend.saved().open_score, None);
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        send(&mut backend, json!({ "type": "nextPage" }));
        assert_eq!(
            backend.saved().open_score,
            Some((ScoreId(1), Page::new(3).unwrap()))
        );
    }

    #[test]
    fn the_saved_open_score_comes_back_without_being_recorded_as_opened() {
        let (mut backend, _) = backend_from(saved_viewer(1, 5));
        assert_eq!(page(&backend.view()), 5);
        send(
            &mut backend,
            json!({ "type": "chooseTool", "tool": "library" }),
        );
        let view = send(
            &mut backend,
            json!({ "type": "setOrder", "order": "lastOpened" }),
        );
        assert_eq!(titles(&view), ["Blackbird", "Layla"]);
    }

    #[test]
    fn a_saved_open_score_gone_from_the_library_leaves_the_viewer_empty() {
        let (backend, _) = backend_from(saved_viewer(9, 2));
        assert_eq!(shown(&backend.view()), json!({ "score": null }));
        assert_eq!(backend.saved().open_score, None);
    }

    #[test]
    fn the_window_title_names_the_open_score_in_the_viewer() {
        assert_eq!(
            window_title(Some(ToolId::Viewer), Some("Layla")),
            "myguitar — Viewer — Layla"
        );
        assert_eq!(
            window_title(Some(ToolId::Viewer), None),
            "myguitar — Viewer"
        );
        let (mut backend, _) = backend();
        backend.title_change();
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        assert_eq!(
            backend.title_change().as_deref(),
            Some("myguitar — Viewer — Layla")
        );
        send(
            &mut backend,
            json!({ "type": "chooseTool", "tool": "library" }),
        );
        assert_eq!(
            backend.title_change().as_deref(),
            Some("myguitar — Library")
        );
    }

    /// The zoom the Viewer shows, as the UI reads it.
    fn view_zoom(view: &View) -> serde_json::Value {
        shown(view)["score"]["zoom"].clone()
    }

    #[test]
    fn the_open_score_zooms_to_any_step_of_the_ladder() {
        let (mut backend, _) = backend();
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        for zoom in [json!("fullWidth"), json!(800), json!("wholePage")] {
            let view = send(&mut backend, json!({ "type": "setZoom", "zoom": zoom }));
            assert_eq!(view_zoom(&view), zoom);
        }
    }

    #[test]
    fn a_zoom_off_the_ladder_is_refused() {
        for zoom in [json!(100), json!(110), json!("huge"), json!(null)] {
            let action = json!({ "type": "setZoom", "zoom": zoom });
            assert!(serde_json::from_value::<Action>(action).is_err(), "{zoom}");
        }
    }

    #[test]
    fn zooming_without_an_open_score_does_nothing() {
        let (mut backend, _) = backend_from(saved_viewer(9, 1));
        let view = send(&mut backend, json!({ "type": "setZoom", "zoom": 150 }));
        assert_eq!(shown(&view), json!({ "score": null }));
    }

    #[test]
    fn each_score_keeps_its_zoom() {
        let (mut backend, _) = backend();
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        send(&mut backend, json!({ "type": "setZoom", "zoom": 150 }));
        let view = send(&mut backend, json!({ "type": "openScore", "id": 2 }));
        assert_eq!(view_zoom(&view), json!("wholePage"));
        let view = send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        assert_eq!(view_zoom(&view), json!(150));
    }

    #[test]
    fn the_saved_open_score_comes_back_at_its_zoom() {
        let mut library = library_setup();
        let settings = Settings {
            zoom: Zoom::FullWidth,
            ..Settings::default()
        };
        library.library.set_settings(ScoreId(1), settings).unwrap();
        let (backend, _) = backend_over(saved_viewer(1, 5), library);
        assert_eq!(view_zoom(&backend.view()), json!("fullWidth"));
    }

    /// A field of the Open score's view.
    fn field(view: &View, name: &str) -> serde_json::Value {
        shown(view)["score"][name].clone()
    }

    #[test]
    fn pages_turn_by_spread_and_each_score_keeps_its_pages_per_spread() {
        let (mut backend, _) = backend();
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        let view = send(&mut backend, json!({ "type": "nextPage" }));
        assert_eq!(page(&view), 3, "2 pages per spread by default");
        let view = send(
            &mut backend,
            json!({ "type": "setPagesPerSpread", "pagesPerSpread": 4 }),
        );
        assert_eq!(field(&view, "pagesPerSpread"), 4);
        assert_eq!(page(&view), 1, "the first page of its Spread");
        let view = send(&mut backend, json!({ "type": "nextPage" }));
        assert_eq!(page(&view), 5);
        send(
            &mut backend,
            json!({ "type": "chooseTool", "tool": "library" }),
        );
        let view = send(&mut backend, json!({ "type": "openScore", "id": 2 }));
        assert_eq!(field(&view, "pagesPerSpread"), 2);
        let view = send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        assert_eq!(field(&view, "pagesPerSpread"), 4);
    }

    #[test]
    fn each_score_keeps_its_first_page_of_music() {
        let (mut backend, _) = backend();
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        let view = send(
            &mut backend,
            json!({ "type": "setFirstPageOfMusic", "page": 4 }),
        );
        assert_eq!(field(&view, "firstPageOfMusic"), 4);
        assert_eq!(page(&view), 4, "the Spread it starts");
        let view = send(&mut backend, json!({ "type": "previousPage" }));
        assert_eq!(page(&view), 2);
        send(
            &mut backend,
            json!({ "type": "chooseTool", "tool": "library" }),
        );
        let view = send(&mut backend, json!({ "type": "openScore", "id": 2 }));
        assert_eq!(field(&view, "firstPageOfMusic"), 1);
        let view = send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        assert_eq!(field(&view, "firstPageOfMusic"), 4);
        let view = send(
            &mut backend,
            json!({ "type": "setFirstPageOfMusic", "page": 70 }),
        );
        assert_eq!(field(&view, "firstPageOfMusic"), 7, "within the pages");
    }

    #[test]
    fn spread_settings_off_the_choices_are_refused() {
        for action in [
            json!({ "type": "setPagesPerSpread", "pagesPerSpread": 5 }),
            json!({ "type": "setPagesPerSpread", "pagesPerSpread": 0 }),
            json!({ "type": "setPagesPerSpread", "pagesPerSpread": "two" }),
            json!({ "type": "setFirstPageOfMusic", "page": 0 }),
            json!({ "type": "setFirstPageOfMusic", "page": -1 }),
        ] {
            assert!(
                serde_json::from_value::<Action>(action.clone()).is_err(),
                "{action}"
            );
        }
    }

    #[test]
    fn spread_settings_without_an_open_score_do_nothing() {
        let (mut backend, _) = backend_from(saved_viewer(9, 1));
        for action in [
            json!({ "type": "setPagesPerSpread", "pagesPerSpread": 3 }),
            json!({ "type": "setFirstPageOfMusic", "page": 2 }),
        ] {
            let view = send(&mut backend, action);
            assert_eq!(shown(&view), json!({ "score": null }));
        }
    }

    /// The Score the Viewer shows and its page, if the Viewer is shown.
    fn spot(view: &View) -> Option<(u64, u16)> {
        let score = view.viewer.as_ref()?.score.as_ref()?;
        Some((score.id, score.page))
    }

    #[test]
    fn back_shows_the_scores_opened_before_at_their_page() {
        let (mut backend, _) = backend();
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        send(&mut backend, json!({ "type": "nextPage" }));
        send(&mut backend, json!({ "type": "nextPage" }));
        send(
            &mut backend,
            json!({ "type": "chooseTool", "tool": "library" }),
        );
        send(&mut backend, json!({ "type": "openScore", "id": 2 }));
        let walked: Vec<_> = ["back", "back", "forward", "forward"]
            .into_iter()
            .map(|action| spot(&send(&mut backend, json!({ "type": action }))))
            .collect();
        assert_eq!(walked, [None, Some((1, 5)), None, Some((2, 1))]);
        send(&mut backend, json!({ "type": "back" }));
        send(&mut backend, json!({ "type": "back" }));
        assert_eq!(
            backend.saved().open_score,
            Some((ScoreId(1), Page::new(5).unwrap())),
            "the Open score again"
        );
    }

    #[test]
    fn back_skips_the_scores_gone_from_the_library() {
        let (mut backend, _) = backend();
        send(&mut backend, json!({ "type": "openScore", "id": 2 }));
        send(
            &mut backend,
            json!({ "type": "chooseTool", "tool": "library" }),
        );
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        send(
            &mut backend,
            json!({ "type": "chooseTool", "tool": "library" }),
        );
        send(
            &mut backend,
            json!({ "type": "select", "id": 2, "mode": "replace" }),
        );
        send(&mut backend, json!({ "type": "deleteSelected" }));
        let walked: Vec<_> = ["back", "back", "back", "back", "forward", "forward"]
            .into_iter()
            .map(|action| {
                let view = send(&mut backend, json!({ "type": action }));
                (view.tool.map(ToolId::name), spot(&view))
            })
            .collect();
        let library = (Some("Library"), None);
        let layla = (Some("Viewer"), Some((1, 1)));
        assert_eq!(walked, [layla, library, library, library, library, layla]);
    }

    #[test]
    fn the_viewer_restored_at_launch_is_the_first_step() {
        let (mut backend, _) = backend_from(saved_viewer(1, 5));
        send(
            &mut backend,
            json!({ "type": "chooseTool", "tool": "library" }),
        );
        let view = send(&mut backend, json!({ "type": "back" }));
        assert_eq!(spot(&view), Some((1, 5)));
    }

    /// Where the Viewer shows its page, as the UI reads it.
    fn place(view: &View) -> serde_json::Value {
        shown(view)["score"]["place"].clone()
    }

    #[test]
    fn the_viewer_shows_where_it_was_told_it_looks() {
        let (mut backend, _) = backend();
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        let view = send(
            &mut backend,
            json!({ "type": "setPlace", "page": 1, "place": { "x": 0.5, "y": 0.25 } }),
        );
        assert_eq!(place(&view), json!({ "x": 0.5, "y": 0.25 }));
        let view = send(&mut backend, json!({ "type": "nextPage" }));
        assert_eq!(place(&view), json!(null));
    }

    #[test]
    fn a_place_off_the_page_is_refused() {
        let action = json!({ "type": "setPlace", "page": 1, "place": { "x": 1.5, "y": 0 } });
        assert!(serde_json::from_value::<Action>(action).is_err());
    }

    #[test]
    fn the_page_at_the_centre_of_the_view_becomes_the_page() {
        let (mut backend, _) = backend();
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        let view = send(
            &mut backend,
            json!({ "type": "setPlace", "page": 5, "place": { "x": 0.5, "y": 0.25 } }),
        );
        assert_eq!(page(&view), 5);
        assert_eq!(place(&view), json!({ "x": 0.5, "y": 0.25 }));
        assert_eq!(
            backend.saved().open_score,
            Some((ScoreId(1), Page::new(5).unwrap()))
        );
        for page in [json!(0), json!(-2), json!("5"), json!(null)] {
            let action = json!({ "type": "setPlace", "page": page, "place": { "x": 0, "y": 0 } });
            assert!(serde_json::from_value::<Action>(action).is_err(), "{page}");
        }
    }

    #[test]
    fn each_score_keeps_its_scrolling() {
        let (mut backend, _) = backend();
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        let view = send(
            &mut backend,
            json!({ "type": "setScrolling", "scrolling": "vertical" }),
        );
        assert_eq!(shown(&view)["score"]["scrolling"], json!("vertical"));
        let view = send(&mut backend, json!({ "type": "openScore", "id": 2 }));
        assert_eq!(shown(&view)["score"]["scrolling"], json!("pageByPage"));
        let view = send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        assert_eq!(shown(&view)["score"]["scrolling"], json!("vertical"));
        let action = json!({ "type": "setScrolling", "scrolling": "diagonal" });
        assert!(serde_json::from_value::<Action>(action).is_err());
    }

    #[test]
    fn each_score_keeps_its_spread_time() {
        let (mut backend, _) = backend();
        let view = send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        assert_eq!(shown(&view)["score"]["spreadTime"], json!(60));
        let view = send(
            &mut backend,
            json!({ "type": "setSpreadTime", "spreadTime": 42 }),
        );
        assert_eq!(shown(&view)["score"]["spreadTime"], json!(42));
        let view = send(&mut backend, json!({ "type": "openScore", "id": 2 }));
        assert_eq!(shown(&view)["score"]["spreadTime"], json!(60));
        let view = send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        assert_eq!(shown(&view)["score"]["spreadTime"], json!(42));
        for wrong in [json!(0), json!(601), json!(2.5), json!("42"), json!(null)] {
            let action = json!({ "type": "setSpreadTime", "spreadTime": wrong });
            assert!(serde_json::from_value::<Action>(action).is_err(), "{wrong}");
        }
    }

    #[test]
    fn back_shows_each_score_where_it_was_left() {
        let (mut backend, _) = backend();
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        let middle = json!({ "x": 0.5, "y": 0.5 });
        send(
            &mut backend,
            json!({ "type": "setPlace", "page": 1, "place": middle }),
        );
        send(
            &mut backend,
            json!({ "type": "chooseTool", "tool": "library" }),
        );
        let view = send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        assert_eq!(place(&view), json!(null), "opened from the top");
        let low = json!({ "x": 0.5, "y": 0.9 });
        send(
            &mut backend,
            json!({ "type": "setPlace", "page": 1, "place": low }),
        );
        let walked: Vec<_> = ["back", "back", "forward", "forward"]
            .into_iter()
            .map(|action| {
                let view = send(&mut backend, json!({ "type": action }));
                view.viewer.is_some().then(|| place(&view))
            })
            .collect();
        assert_eq!(walked, [None, Some(middle), None, Some(low)]);
    }

    #[test]
    fn the_view_gives_the_links_between_the_pages() {
        let (mut backend, pdf) = backend();
        let link = |to: u16| Link {
            page: Page::new(2).unwrap(),
            area: Area::new(0.25, 0.5, 0.75, 0.625).unwrap(),
            to: Destination::new(Page::new(to).unwrap(), None, Some(0.0)),
        };
        pdf.set_links("Library/1.pdf", vec![link(5), link(8)]);
        let view = send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        assert_eq!(
            shown(&view)["score"]["links"],
            json!([{
                "page": 2,
                "area": { "left": 0.25, "top": 0.5, "right": 0.75, "bottom": 0.625 },
                "to": { "page": 5, "x": null, "y": 0.0 }
            }]),
            "page 8 is past the last"
        );
    }

    #[test]
    fn following_a_link_is_a_step_of_the_history() {
        let (mut backend, _) = backend();
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        let contents = json!({ "x": 0.5, "y": 0.25 });
        send(
            &mut backend,
            json!({ "type": "setPlace", "page": 2, "place": contents }),
        );
        let song = json!({ "x": 0.5, "y": 0.1 });
        let view = send(
            &mut backend,
            json!({ "type": "followLink", "page": 6, "place": song }),
        );
        assert_eq!((page(&view), place(&view)), (5, song.clone()), "its Spread");
        let view = send(&mut backend, json!({ "type": "back" }));
        assert_eq!((page(&view), place(&view)), (1, contents.clone()));
        let view = send(&mut backend, json!({ "type": "forward" }));
        assert_eq!((page(&view), place(&view)), (5, song.clone()));
        let action = json!({ "type": "followLink", "page": 0, "place": song });
        assert!(serde_json::from_value::<Action>(action).is_err());
    }

    #[test]
    fn following_a_link_to_where_the_viewer_is_adds_no_step() {
        let (mut backend, _) = backend();
        send(&mut backend, json!({ "type": "openScore", "id": 1 }));
        send(
            &mut backend,
            json!({ "type": "chooseTool", "tool": "metronome" }),
        );
        send(&mut backend, json!({ "type": "back" }));
        let here = json!({ "x": 0.5, "y": 0.5 });
        send(
            &mut backend,
            json!({ "type": "setPlace", "page": 3, "place": here }),
        );
        send(
            &mut backend,
            json!({ "type": "followLink", "page": 3, "place": here }),
        );
        let view = send(&mut backend, json!({ "type": "back" }));
        assert_eq!(view.tool, Some(ToolId::Library), "the step before");
    }

    #[test]
    fn the_pdf_of_a_score_is_found_for_its_pages() {
        let (backend, _) = backend();
        assert_eq!(
            backend.score_file(ScoreId(1)),
            Some(std::path::PathBuf::from("Library/1.pdf"))
        );
        assert_eq!(backend.score_file(ScoreId(9)), None);
    }
}
