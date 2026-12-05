//! How many pages the Viewer shows at once, and which pages make a Spread.

use serde::{Deserialize, Serialize};

/// One page, or two side by side as Spreads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PageCount {
    One,
    #[default]
    Two,
}

/// Which pages sit on the left of a Spread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LeftPages {
    /// (1–2), (3–4)…
    #[default]
    Odd,
    /// 1 alone on the right, then (2–3), (4–5)…
    Even,
}

/// Whether the Viewer shows One page or Two pages, and with Two pages
/// which pages sit on the left. The side is kept even with One page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PagesShown {
    pub count: PageCount,
    pub left: LeftPages,
}

impl PagesShown {
    /// The first page shown with `page`: itself with One page, the first
    /// page of its Spread with Two pages. Pages are numbered from 1.
    pub fn first_of(self, page: u16) -> u16 {
        match (self.count, self.left) {
            (PageCount::One, _) => page,
            (PageCount::Two, LeftPages::Odd) => page - (1 - page % 2),
            (PageCount::Two, LeftPages::Even) if page == 1 => 1,
            (PageCount::Two, LeftPages::Even) => page - page % 2,
        }
    }

    /// How many pages the Spread of `first` holds, past the last page or
    /// not.
    fn width(self, first: u16) -> u16 {
        match (self.count, self.left) {
            (PageCount::One, _) => 1,
            (PageCount::Two, LeftPages::Even) if first == 1 => 1,
            (PageCount::Two, _) => 2,
        }
    }

    /// The first page shown after the pages shown with `page`.
    pub fn after(self, page: u16) -> u32 {
        let first = self.first_of(page);
        u32::from(first) + u32::from(self.width(first))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const ONE: PagesShown = PagesShown {
        count: PageCount::One,
        left: LeftPages::Odd,
    };
    const ODD: PagesShown = PagesShown {
        count: PageCount::Two,
        left: LeftPages::Odd,
    };
    const EVEN: PagesShown = PagesShown {
        count: PageCount::Two,
        left: LeftPages::Even,
    };

    /// The first page shown with each page from 1 to 6.
    fn firsts(shown: PagesShown) -> Vec<u16> {
        (1..=6).map(|page| shown.first_of(page)).collect()
    }

    #[test]
    fn a_score_never_set_shows_two_pages_odd_on_the_left() {
        assert_eq!(PagesShown::default(), ODD);
    }

    #[test]
    fn spreads_pair_the_pages() {
        assert_eq!(firsts(ONE), [1, 2, 3, 4, 5, 6]);
        assert_eq!(firsts(ODD), [1, 1, 3, 3, 5, 5]);
        assert_eq!(firsts(EVEN), [1, 2, 2, 4, 4, 6]);
        let one_even = PagesShown {
            left: LeftPages::Even,
            ..ONE
        };
        assert_eq!(firsts(one_even), [1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn the_pages_after_a_spread() {
        assert_eq!([ONE.after(1), ONE.after(4)], [2, 5]);
        assert_eq!([ODD.after(1), ODD.after(2), ODD.after(3)], [3, 3, 5]);
        assert_eq!([EVEN.after(1), EVEN.after(2), EVEN.after(3)], [2, 4, 4]);
        assert_eq!(ODD.after(u16::MAX), 65_537);
    }

    #[test]
    fn pages_shown_read_and_write_as_the_ui_spells_them() {
        let value = json!({ "count": "two", "left": "even" });
        assert_eq!(serde_json::to_value(EVEN).unwrap(), value);
        assert_eq!(serde_json::from_value::<PagesShown>(value).unwrap(), EVEN);
        for value in [
            json!({ "count": "three", "left": "odd" }),
            json!({ "count": "two" }),
            json!({ "count": "two", "left": "odd", "more": 1 }),
            json!("two"),
        ] {
            assert!(
                serde_json::from_value::<PagesShown>(value.clone()).is_err(),
                "{value}"
            );
        }
    }
}
