//! The Viewer's state: the Open score and the page shown.

use std::num::NonZeroU16;

use super::{Page, Zoom};
use crate::library::ScoreId;

/// What the Viewer knows of a Score's PDF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Contents {
    /// How many pages it has.
    Pages(NonZeroU16),
    /// Why it cannot be shown. The Score stays open all the same.
    Unreadable(String),
}

/// The Score the Viewer shows, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenScore {
    pub id: ScoreId,
    /// Always within the pages, if they are known.
    pub page: Page,
    pub contents: Contents,
    /// How large its pages are shown.
    pub zoom: Zoom,
}

/// The Viewer: at most one Open score.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Viewer {
    open: Option<OpenScore>,
}

impl Viewer {
    pub fn open_score(&self) -> Option<&OpenScore> {
        self.open.as_ref()
    }

    /// Opens a Score from the Library at the `zoom` it keeps: the Open score
    /// again keeps its page, another Score starts at its first page.
    pub fn open(&mut self, id: ScoreId, contents: Contents, zoom: Zoom) {
        let page = match &self.open {
            Some(open) if open.id == id => open.page,
            _ => Page::FIRST,
        };
        self.restore(id, page, contents, zoom);
    }

    /// Shows a Score at a saved page and zoom, as when myguitar starts: the
    /// page stays within the pages, if they are known.
    pub fn restore(&mut self, id: ScoreId, page: Page, contents: Contents, zoom: Zoom) {
        self.open = Some(OpenScore {
            id,
            page,
            contents,
            zoom,
        });
        self.turn(|page, _| page);
    }

    /// Reads the Open score's PDF again, after a Reimport: the page stays
    /// within the new pages.
    pub fn refresh(&mut self, contents: Contents) {
        if let Some(open) = &mut self.open {
            open.contents = contents;
            self.turn(|page, _| page);
        }
    }

    /// Empties the Viewer, when the Open score leaves the Library.
    pub fn close(&mut self) {
        self.open = None;
    }

    pub fn first(&mut self) {
        self.turn(|_, _| 1);
    }

    pub fn previous(&mut self) {
        self.turn(|page, _| page - 1);
    }

    pub fn next(&mut self) {
        self.turn(|page, _| page + 1);
    }

    pub fn last(&mut self) {
        self.turn(|_, last| last);
    }

    pub fn zoom_in(&mut self) {
        self.set_zoom_with(Zoom::larger);
    }

    pub fn zoom_out(&mut self) {
        self.set_zoom_with(Zoom::smaller);
    }

    pub fn set_zoom(&mut self, zoom: Zoom) {
        self.set_zoom_with(|_| zoom);
    }

    fn set_zoom_with(&mut self, to: impl FnOnce(Zoom) -> Zoom) {
        if let Some(open) = &mut self.open {
            open.zoom = to(open.zoom);
        }
    }

    /// Moves to the page `to` computes from the current page and the last
    /// one, kept within the pages. Does nothing without pages.
    fn turn(&mut self, to: impl FnOnce(i32, i32) -> i32) {
        let Some(open) = &mut self.open else { return };
        let Contents::Pages(count) = open.contents else {
            return;
        };
        let last = i32::from(count.get());
        let number = to(i32::from(open.page.number()), last).clamp(1, last);
        open.page = Page::new(number as u16).expect("clamped from 1");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAYLA: ScoreId = ScoreId(1);

    fn pages(count: u16) -> Contents {
        Contents::Pages(NonZeroU16::new(count).unwrap())
    }

    fn page(number: u16) -> Page {
        Page::new(number).unwrap()
    }

    /// The page shown, or `None` when no Score is open.
    fn shown(viewer: &Viewer) -> Option<(ScoreId, u16)> {
        viewer
            .open_score()
            .map(|open| (open.id, open.page.number()))
    }

    #[test]
    fn a_new_viewer_shows_nothing() {
        assert_eq!(Viewer::default().open_score(), None);
    }

    #[test]
    fn opening_a_score_shows_its_first_page() {
        let mut viewer = Viewer::default();
        viewer.open(LAYLA, pages(7), Zoom::WholePage);
        let open = viewer.open_score().unwrap();
        assert_eq!((open.id, open.page), (LAYLA, page(1)));
        assert_eq!(open.contents, pages(7));
    }

    #[test]
    fn navigation_stays_within_the_pages() {
        let mut viewer = Viewer::default();
        viewer.open(LAYLA, pages(3), Zoom::WholePage);
        viewer.previous();
        assert_eq!(shown(&viewer), Some((LAYLA, 1)));
        viewer.next();
        assert_eq!(shown(&viewer), Some((LAYLA, 2)));
        viewer.last();
        assert_eq!(shown(&viewer), Some((LAYLA, 3)));
        viewer.next();
        assert_eq!(shown(&viewer), Some((LAYLA, 3)));
        viewer.previous();
        assert_eq!(shown(&viewer), Some((LAYLA, 2)));
        viewer.first();
        assert_eq!(shown(&viewer), Some((LAYLA, 1)));
    }

    #[test]
    fn navigation_does_nothing_without_pages() {
        let mut viewer = Viewer::default();
        viewer.next();
        viewer.last();
        assert_eq!(viewer.open_score(), None);
        viewer.open(
            LAYLA,
            Contents::Unreadable("damaged".into()),
            Zoom::WholePage,
        );
        viewer.next();
        viewer.last();
        assert_eq!(shown(&viewer), Some((LAYLA, 1)));
    }

    const TEARS: ScoreId = ScoreId(2);

    #[test]
    fn opening_the_open_score_again_keeps_its_page() {
        let mut viewer = Viewer::default();
        viewer.open(LAYLA, pages(7), Zoom::WholePage);
        viewer.last();
        viewer.open(LAYLA, pages(7), Zoom::WholePage);
        assert_eq!(shown(&viewer), Some((LAYLA, 7)));
        viewer.open(LAYLA, pages(4), Zoom::WholePage);
        assert_eq!(shown(&viewer), Some((LAYLA, 4)));
    }

    #[test]
    fn opening_another_score_starts_at_its_first_page() {
        let mut viewer = Viewer::default();
        viewer.open(LAYLA, pages(7), Zoom::WholePage);
        viewer.last();
        viewer.open(TEARS, pages(7), Zoom::WholePage);
        assert_eq!(shown(&viewer), Some((TEARS, 1)));
    }

    #[test]
    fn a_reimport_keeps_the_page_within_the_new_pages() {
        let mut viewer = Viewer::default();
        viewer.open(LAYLA, pages(7), Zoom::WholePage);
        viewer.last();
        viewer.refresh(pages(4));
        assert_eq!(shown(&viewer), Some((LAYLA, 4)));
        viewer.refresh(Contents::Unreadable("damaged".into()));
        let open = viewer.open_score().unwrap();
        assert_eq!(open.contents, Contents::Unreadable("damaged".into()));
        viewer.refresh(pages(9));
        assert_eq!(shown(&viewer), Some((LAYLA, 4)));
    }

    #[test]
    fn refreshing_without_an_open_score_opens_nothing() {
        let mut viewer = Viewer::default();
        viewer.refresh(pages(4));
        assert_eq!(viewer.open_score(), None);
    }

    #[test]
    fn closing_empties_the_viewer() {
        let mut viewer = Viewer::default();
        viewer.open(LAYLA, pages(7), Zoom::WholePage);
        viewer.close();
        assert_eq!(viewer.open_score(), None);
    }

    #[test]
    fn a_restored_score_comes_back_at_its_saved_page() {
        let mut viewer = Viewer::default();
        viewer.restore(LAYLA, page(5), pages(7), Zoom::WholePage);
        assert_eq!(shown(&viewer), Some((LAYLA, 5)));
        viewer.restore(TEARS, page(5), pages(3), Zoom::WholePage);
        assert_eq!(shown(&viewer), Some((TEARS, 3)));
    }

    #[test]
    fn an_unreadable_restored_score_keeps_its_saved_page() {
        let mut viewer = Viewer::default();
        viewer.restore(
            LAYLA,
            page(5),
            Contents::Unreadable("gone".into()),
            Zoom::WholePage,
        );
        assert_eq!(shown(&viewer), Some((LAYLA, 5)));
    }

    #[test]
    fn a_score_opens_at_its_own_zoom() {
        let mut viewer = Viewer::default();
        viewer.open(LAYLA, pages(7), Zoom::Width(150));
        assert_eq!(viewer.open_score().unwrap().zoom, Zoom::Width(150));
        viewer.restore(TEARS, page(2), pages(3), Zoom::FULL_WIDTH);
        assert_eq!(viewer.open_score().unwrap().zoom, Zoom::FULL_WIDTH);
    }

    /// The zoom of the Open score.
    fn zoom(viewer: &Viewer) -> Option<Zoom> {
        viewer.open_score().map(|open| open.zoom)
    }

    #[test]
    fn the_open_score_zooms_along_the_ladder() {
        let mut viewer = Viewer::default();
        viewer.open(LAYLA, pages(7), Zoom::WholePage);
        viewer.zoom_in();
        assert_eq!(zoom(&viewer), Some(Zoom::FULL_WIDTH));
        viewer.zoom_in();
        assert_eq!(zoom(&viewer), Some(Zoom::Width(125)));
        viewer.zoom_out();
        assert_eq!(zoom(&viewer), Some(Zoom::FULL_WIDTH));
        viewer.set_zoom(Zoom::Width(300));
        assert_eq!(zoom(&viewer), Some(Zoom::Width(300)));
        viewer.next();
        assert_eq!(zoom(&viewer), Some(Zoom::Width(300)), "turning keeps it");
    }

    #[test]
    fn zooming_does_nothing_without_an_open_score() {
        let mut viewer = Viewer::default();
        viewer.zoom_in();
        viewer.zoom_out();
        viewer.set_zoom(Zoom::FULL_WIDTH);
        assert_eq!(viewer.open_score(), None);
    }
}
