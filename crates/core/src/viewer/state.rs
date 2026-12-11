//! The Viewer's state: the Open score and the page shown.

use super::{
    Link, Page, PageSizes, PagesPerSpread, Place, Scrolling, Settings, SpreadTime, Spreads, Zoom,
};
use crate::library::ScoreId;

/// What the Viewer knows of a Score's PDF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Contents {
    /// The size of each of its pages, and its Links.
    Pages { sizes: PageSizes, links: Vec<Link> },
    /// Why it cannot be shown. The Score stays open all the same.
    Unreadable(String),
}

impl Contents {
    /// A PDF that can be shown: the Links that lead from one of its pages
    /// to another are kept, the others are ignored.
    pub fn readable(sizes: PageSizes, links: Vec<Link>) -> Self {
        let count = sizes.count().get();
        let within = |page: Page| page.number() <= count;
        let links = links
            .into_iter()
            .filter(|link| within(link.page) && within(link.to.page))
            .collect();
        Self::Pages { sizes, links }
    }
}

/// The Score the Viewer shows, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenScore {
    pub id: ScoreId,
    /// Always within the pages, if they are known.
    pub page: Page,
    pub contents: Contents,
    /// How its pages are shown.
    pub settings: Settings,
    /// Where on the page, or the Spread, the Viewer was looking, once the
    /// UI tells; `None` is its top.
    pub place: Option<Place>,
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

    /// Opens a Score from the Library with the `settings` it keeps: the
    /// Open score again keeps its page, another Score starts at its First
    /// page of music. Either shows from the top of the page.
    pub fn open(&mut self, id: ScoreId, contents: Contents, settings: Settings) {
        let page = match &self.open {
            Some(open) if open.id == id => open.page,
            _ => settings.first_page_of_music,
        };
        self.restore(id, page, contents, settings);
    }

    /// Shows a Score at a saved page with its settings, from the top of the
    /// page, as when myguitar starts: the page stays within the pages, if
    /// they are known, and is the first of its Spread.
    pub fn restore(&mut self, id: ScoreId, page: Page, contents: Contents, settings: Settings) {
        self.open = Some(OpenScore {
            id,
            page,
            contents,
            settings,
            place: None,
        });
        self.turn(|page, _| page.into());
    }

    /// Records where the Viewer is looking, if a Score is open: the page
    /// or Spread of `page`, within the pages, at `place`. Scrolling through
    /// the pages moves the Open score's page so.
    pub fn set_place(&mut self, page: Page, place: Place) {
        self.turn(|_, _| page.number().into());
        if let Some(open) = &mut self.open {
            open.place = Some(place);
        }
    }

    /// Moves through the pages in another way, from the same place.
    pub fn set_scrolling(&mut self, scrolling: Scrolling) {
        if let Some(open) = &mut self.open {
            open.settings.scrolling = scrolling;
        }
    }

    /// Sets how long the Autoscroll of the Open score takes per Spread.
    pub fn set_spread_time(&mut self, spread_time: SpreadTime) {
        if let Some(open) = &mut self.open {
            open.settings.spread_time = spread_time;
        }
    }

    /// Hides or shows the Annotations of the Open score.
    pub fn set_annotations_hidden(&mut self, hidden: bool) {
        if let Some(open) = &mut self.open {
            open.settings.annotations_hidden = hidden;
        }
    }

    /// Reads the Open score's PDF again, after a Reimport, with its new
    /// settings: the page stays within the new pages and Spreads.
    pub fn refresh(&mut self, contents: Contents, settings: Settings) {
        if let Some(open) = &mut self.open {
            open.contents = contents;
            open.settings = settings;
            self.turn(|page, _| page.into());
        }
    }

    /// Empties the Viewer, when the Open score leaves the Library.
    pub fn close(&mut self) {
        self.open = None;
    }

    pub fn first(&mut self) {
        self.turn(|_, _| 1);
    }

    /// Shows the page or Spread before.
    pub fn previous(&mut self) {
        self.turn(|page, spreads| u32::from(spreads.first_of(page)).saturating_sub(1));
    }

    /// Shows the page or Spread after.
    pub fn next(&mut self) {
        self.turn(|page, spreads| spreads.after(page));
    }

    pub fn last(&mut self) {
        self.turn(|_, _| u32::MAX);
    }

    pub fn set_zoom(&mut self, zoom: Zoom) {
        if let Some(open) = &mut self.open {
            open.settings.zoom = zoom;
        }
    }

    /// Shows another number of pages per spread: the page stays, as the
    /// first of its Spread.
    pub fn set_pages_per_spread(&mut self, per: PagesPerSpread) {
        let Some(open) = &mut self.open else { return };
        if open.settings.pages_per_spread != per {
            open.settings.pages_per_spread = per;
            // A point of the Spread before means nothing in the new one.
            open.place = None;
            self.turn(|page, _| page.into());
        }
    }

    /// Makes `page` the First page of music, and shows the Spread it now
    /// starts, from its top.
    pub fn set_first_page_of_music(&mut self, page: Page) {
        let Some(open) = &mut self.open else { return };
        open.settings.first_page_of_music = page;
        open.place = None;
        self.turn(|_, _| page.number().into());
    }

    /// Moves to the page `to` computes from the current page, kept within
    /// the pages, as the first of its Spread, from its top. Does nothing
    /// without pages.
    fn turn(&mut self, to: impl FnOnce(u16, Spreads) -> u32) {
        let Some(open) = &mut self.open else { return };
        let Contents::Pages { sizes, .. } = &open.contents else {
            return;
        };
        let spreads = open.settings.spreads(sizes);
        let last = sizes.count().get();
        let number = to(open.page.number(), spreads).clamp(1, u32::from(last));
        let number = spreads.first_of(u16::try_from(number).expect("clamped to a page"));
        let page = Page::new(number).expect("clamped from 1");
        if page != open.page {
            open.page = page;
            open.place = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAYLA: ScoreId = ScoreId(1);

    /// The page the Viewer shows, or the first.
    fn here(viewer: &Viewer) -> Page {
        viewer.open_score().map_or(Page::FIRST, |open| open.page)
    }

    /// The settings of a Score shown at `zoom`.
    fn zoomed(zoom: Zoom) -> Settings {
        Settings {
            zoom,
            ..Settings::default()
        }
    }

    fn pages(count: u16) -> Contents {
        Contents::readable(
            PageSizes::a4(std::num::NonZeroU16::new(count).unwrap()),
            Vec::new(),
        )
    }

    #[test]
    fn only_links_between_the_pages_are_kept() {
        use crate::viewer::{Area, Destination};
        let link = |from: u16, to: u16| Link {
            page: page(from),
            area: Area::new(0.1, 0.1, 0.5, 0.2).unwrap(),
            to: Destination::new(page(to), None, Some(0.0)),
        };
        let sizes = PageSizes::a4(std::num::NonZeroU16::new(3).unwrap());
        let contents = Contents::readable(sizes.clone(), vec![link(1, 3), link(4, 1), link(2, 4)]);
        assert_eq!(
            contents,
            Contents::Pages {
                sizes,
                links: vec![link(1, 3)]
            }
        );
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
        viewer.open(LAYLA, pages(7), Settings::default());
        let open = viewer.open_score().unwrap();
        assert_eq!((open.id, open.page), (LAYLA, page(1)));
        assert_eq!(open.contents, pages(7));
    }

    #[test]
    fn navigation_stays_within_the_pages() {
        let mut viewer = Viewer::default();
        viewer.open(LAYLA, pages(3), one_page());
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
            Settings::default(),
        );
        viewer.next();
        viewer.last();
        assert_eq!(shown(&viewer), Some((LAYLA, 1)));
    }

    const TEARS: ScoreId = ScoreId(2);

    #[test]
    fn opening_the_open_score_again_keeps_its_page() {
        let mut viewer = Viewer::default();
        viewer.open(LAYLA, pages(7), one_page());
        viewer.last();
        viewer.open(LAYLA, pages(7), one_page());
        assert_eq!(shown(&viewer), Some((LAYLA, 7)));
        viewer.open(LAYLA, pages(4), one_page());
        assert_eq!(shown(&viewer), Some((LAYLA, 4)));
    }

    #[test]
    fn opening_another_score_starts_at_its_first_page_of_music() {
        let mut viewer = Viewer::default();
        viewer.open(LAYLA, pages(7), Settings::default());
        viewer.last();
        viewer.open(TEARS, pages(7), Settings::default());
        assert_eq!(shown(&viewer), Some((TEARS, 1)));
        viewer.open(LAYLA, pages(7), spread(2, 3));
        assert_eq!(shown(&viewer), Some((LAYLA, 3)));
        viewer.open(TEARS, pages(2), spread(2, 3));
        assert_eq!(shown(&viewer), Some((TEARS, 2)), "past the last page");
    }

    #[test]
    fn a_reimport_keeps_the_page_within_the_new_pages() {
        let mut viewer = Viewer::default();
        viewer.open(LAYLA, pages(7), one_page());
        viewer.last();
        viewer.refresh(pages(4), one_page());
        assert_eq!(shown(&viewer), Some((LAYLA, 4)));
        viewer.refresh(Contents::Unreadable("damaged".into()), one_page());
        let open = viewer.open_score().unwrap();
        assert_eq!(open.contents, Contents::Unreadable("damaged".into()));
        viewer.refresh(pages(9), one_page());
        assert_eq!(shown(&viewer), Some((LAYLA, 4)));
    }

    #[test]
    fn a_reimport_brings_the_new_settings() {
        let mut viewer = Viewer::default();
        viewer.open(LAYLA, pages(7), one_page());
        viewer.last();
        viewer.refresh(pages(7), spread(2, 3));
        assert_eq!(viewer.open_score().unwrap().settings, spread(2, 3));
        assert_eq!(shown(&viewer), Some((LAYLA, 7)), "the Spread of 7 alone");
        viewer.previous();
        assert_eq!(shown(&viewer), Some((LAYLA, 5)));
    }

    #[test]
    fn refreshing_without_an_open_score_opens_nothing() {
        let mut viewer = Viewer::default();
        viewer.refresh(pages(4), one_page());
        assert_eq!(viewer.open_score(), None);
    }

    #[test]
    fn closing_empties_the_viewer() {
        let mut viewer = Viewer::default();
        viewer.open(LAYLA, pages(7), Settings::default());
        viewer.close();
        assert_eq!(viewer.open_score(), None);
    }

    #[test]
    fn a_restored_score_comes_back_at_its_saved_page() {
        let mut viewer = Viewer::default();
        viewer.restore(LAYLA, page(5), pages(7), Settings::default());
        assert_eq!(shown(&viewer), Some((LAYLA, 5)));
        viewer.restore(TEARS, page(5), pages(3), Settings::default());
        assert_eq!(shown(&viewer), Some((TEARS, 3)));
    }

    #[test]
    fn an_unreadable_restored_score_keeps_its_saved_page() {
        let mut viewer = Viewer::default();
        viewer.restore(
            LAYLA,
            page(5),
            Contents::Unreadable("gone".into()),
            Settings::default(),
        );
        assert_eq!(shown(&viewer), Some((LAYLA, 5)));
    }

    #[test]
    fn a_score_opens_at_its_own_zoom() {
        let mut viewer = Viewer::default();
        viewer.open(LAYLA, pages(7), zoomed(Zoom::Percent(150)));
        assert_eq!(
            viewer.open_score().unwrap().settings.zoom,
            Zoom::Percent(150)
        );
        viewer.restore(TEARS, page(2), pages(3), zoomed(Zoom::FullWidth));
        assert_eq!(viewer.open_score().unwrap().settings.zoom, Zoom::FullWidth);
    }

    /// The zoom of the Open score.
    fn zoom(viewer: &Viewer) -> Option<Zoom> {
        viewer.open_score().map(|open| open.settings.zoom)
    }

    #[test]
    fn the_open_score_keeps_its_zoom_across_pages() {
        let mut viewer = Viewer::default();
        viewer.open(LAYLA, pages(7), Settings::default());
        viewer.set_zoom(Zoom::Percent(300));
        assert_eq!(zoom(&viewer), Some(Zoom::Percent(300)));
        viewer.next();
        assert_eq!(zoom(&viewer), Some(Zoom::Percent(300)));
    }

    /// Where the Viewer looks on the Open score's page.
    fn place(viewer: &Viewer) -> Option<Place> {
        viewer.open_score().and_then(|open| open.place)
    }

    #[test]
    fn the_place_is_kept_until_the_page_changes() {
        let mut viewer = Viewer::default();
        viewer.set_place(here(&viewer), Place::new(0.5, 0.5).unwrap());
        assert_eq!(viewer.open_score(), None);
        viewer.open(LAYLA, pages(7), zoomed(Zoom::Percent(200)));
        assert_eq!(place(&viewer), None, "from the top");
        let middle = Place::new(0.5, 0.5).unwrap();
        viewer.set_place(here(&viewer), middle);
        viewer.set_zoom(Zoom::Percent(300));
        viewer.previous();
        assert_eq!(place(&viewer), Some(middle), "still on page 1");
        viewer.next();
        assert_eq!(place(&viewer), None);
    }

    #[test]
    fn opening_or_restoring_shows_the_top_of_the_page() {
        let mut viewer = Viewer::default();
        viewer.open(LAYLA, pages(7), Settings::default());
        viewer.set_place(here(&viewer), Place::new(0.5, 0.5).unwrap());
        viewer.open(LAYLA, pages(7), Settings::default());
        assert_eq!(place(&viewer), None);
        viewer.set_place(here(&viewer), Place::new(0.5, 0.5).unwrap());
        viewer.restore(LAYLA, page(1), pages(7), Settings::default());
        assert_eq!(place(&viewer), None);
    }

    /// The settings of a Score shown `per` pages per spread, its music
    /// from page `music`.
    fn spread(per: u8, music: u16) -> Settings {
        Settings {
            pages_per_spread: PagesPerSpread::new(per).unwrap(),
            first_page_of_music: page(music),
            ..Settings::default()
        }
    }

    fn one_page() -> Settings {
        spread(1, 1)
    }

    /// The pages the Viewer reaches through `turns`, from page 1.
    fn walk(viewer: &mut Viewer, turns: &[fn(&mut Viewer)]) -> Vec<u16> {
        turns
            .iter()
            .map(|turn| {
                turn(viewer);
                shown(viewer).unwrap().1
            })
            .collect()
    }

    #[test]
    fn pages_turn_by_spread() {
        let turns: [fn(&mut Viewer); 6] = [
            Viewer::next,
            Viewer::next,
            Viewer::next,
            Viewer::next,
            Viewer::previous,
            Viewer::first,
        ];
        let mut viewer = Viewer::default();
        viewer.restore(LAYLA, page(1), pages(7), spread(2, 1));
        assert_eq!(walk(&mut viewer, &turns), [3, 5, 7, 7, 5, 1]);
        viewer.restore(TEARS, page(1), pages(6), spread(2, 2));
        assert_eq!(walk(&mut viewer, &turns), [2, 4, 6, 6, 4, 1]);
        viewer.restore(LAYLA, page(1), pages(9), spread(3, 3));
        assert_eq!(walk(&mut viewer, &turns), [3, 6, 9, 9, 6, 1]);
        viewer.last();
        viewer.previous();
        viewer.previous();
        viewer.previous();
        viewer.previous();
        assert_eq!(shown(&viewer), Some((LAYLA, 1)));
    }

    #[test]
    fn a_score_opens_at_the_first_page_of_its_spread() {
        let mut viewer = Viewer::default();
        viewer.restore(LAYLA, page(4), pages(7), spread(2, 1));
        assert_eq!(shown(&viewer), Some((LAYLA, 3)));
        viewer.restore(LAYLA, page(4), pages(7), spread(2, 2));
        assert_eq!(shown(&viewer), Some((LAYLA, 4)));
        viewer.restore(LAYLA, page(7), pages(3), spread(2, 2));
        assert_eq!(shown(&viewer), Some((LAYLA, 2)));
        viewer.restore(LAYLA, page(7), pages(9), spread(4, 3));
        assert_eq!(shown(&viewer), Some((LAYLA, 7)));
    }

    #[test]
    fn changing_the_pages_per_spread_keeps_the_page() {
        let per = |count| PagesPerSpread::new(count).unwrap();
        let mut viewer = Viewer::default();
        viewer.set_pages_per_spread(per(2));
        assert_eq!(viewer.open_score(), None);
        viewer.open(LAYLA, pages(7), one_page());
        viewer.last();
        viewer.previous();
        viewer.set_place(here(&viewer), Place::new(0.5, 0.5).unwrap());
        viewer.set_pages_per_spread(per(2));
        assert_eq!(shown(&viewer), Some((LAYLA, 5)));
        assert_eq!(place(&viewer), None, "from the top of the Spread");
        viewer.set_place(here(&viewer), Place::new(0.5, 0.5).unwrap());
        viewer.set_pages_per_spread(per(2));
        assert!(place(&viewer).is_some(), "unchanged");
        viewer.set_pages_per_spread(per(4));
        assert_eq!(shown(&viewer), Some((LAYLA, 5)));
        viewer.set_pages_per_spread(per(3));
        assert_eq!(shown(&viewer), Some((LAYLA, 4)));
        let open = viewer.open_score().unwrap();
        assert_eq!(open.settings.pages_per_spread, per(3));
    }

    #[test]
    fn a_new_first_page_of_music_starts_the_spread_shown() {
        let mut viewer = Viewer::default();
        viewer.set_first_page_of_music(page(3));
        assert_eq!(viewer.open_score(), None);
        viewer.open(LAYLA, pages(7), spread(2, 1));
        viewer.set_place(here(&viewer), Place::new(0.5, 0.5).unwrap());
        viewer.set_first_page_of_music(page(4));
        assert_eq!(shown(&viewer), Some((LAYLA, 4)));
        assert_eq!(place(&viewer), None);
        let open = viewer.open_score().unwrap();
        assert_eq!(open.settings.first_page_of_music, page(4));
        viewer.previous();
        assert_eq!(shown(&viewer), Some((LAYLA, 2)));
        viewer.previous();
        assert_eq!(shown(&viewer), Some((LAYLA, 1)));
        viewer.set_first_page_of_music(page(9));
        assert_eq!(shown(&viewer), Some((LAYLA, 7)), "past the last page");
    }

    #[test]
    fn scrolling_through_the_pages_moves_the_page() {
        let mut viewer = Viewer::default();
        let middle = Place::new(0.5, 0.5).unwrap();
        viewer.set_place(page(4), middle);
        assert_eq!(viewer.open_score(), None);
        viewer.open(LAYLA, pages(7), spread(2, 1));
        viewer.set_place(page(4), middle);
        assert_eq!(shown(&viewer), Some((LAYLA, 3)), "the first of its Spread");
        assert_eq!(place(&viewer), Some(middle));
        viewer.set_place(page(70), middle);
        assert_eq!(shown(&viewer), Some((LAYLA, 7)), "within the pages");
        assert_eq!(place(&viewer), Some(middle));
    }

    #[test]
    fn another_scrolling_keeps_the_page_and_the_place() {
        let mut viewer = Viewer::default();
        viewer.set_scrolling(Scrolling::Vertical);
        assert_eq!(viewer.open_score(), None);
        viewer.open(LAYLA, pages(7), Settings::default());
        let middle = Place::new(0.5, 0.5).unwrap();
        viewer.set_place(page(5), middle);
        viewer.set_scrolling(Scrolling::Horizontal);
        let open = viewer.open_score().unwrap();
        assert_eq!(open.settings.scrolling, Scrolling::Horizontal);
        assert_eq!((open.page, open.place), (page(5), Some(middle)));
    }

    #[test]
    fn the_open_score_keeps_its_spread_time() {
        let mut viewer = Viewer::default();
        let time = SpreadTime::new(42).unwrap();
        viewer.set_spread_time(time);
        assert_eq!(viewer.open_score(), None);
        viewer.open(LAYLA, pages(7), Settings::default());
        viewer.set_spread_time(time);
        assert_eq!(viewer.open_score().unwrap().settings.spread_time, time);
    }

    #[test]
    fn the_open_score_keeps_whether_its_annotations_are_hidden() {
        let mut viewer = Viewer::default();
        viewer.set_annotations_hidden(true);
        assert_eq!(viewer.open_score(), None);
        viewer.open(LAYLA, pages(7), Settings::default());
        viewer.set_annotations_hidden(true);
        assert!(viewer.open_score().unwrap().settings.annotations_hidden);
    }

    #[test]
    fn zooming_does_nothing_without_an_open_score() {
        let mut viewer = Viewer::default();
        viewer.set_zoom(Zoom::FullWidth);
        assert_eq!(viewer.open_score(), None);
    }
}
