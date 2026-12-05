//! How many pages the Viewer shows side by side, and which pages make a
//! Spread.

use serde::{Deserialize, Serialize};

use super::Page;

/// How many pages, from 1 to [`PagesPerSpread::MAX`], the Viewer shows
/// side by side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct PagesPerSpread(u8);

/// A number of pages per spread off the choices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a spread holds from 1 to {} pages", PagesPerSpread::MAX)]
pub struct InvalidPagesPerSpread;

impl PagesPerSpread {
    pub const MAX: u8 = 4;

    pub fn new(count: u8) -> Result<Self, InvalidPagesPerSpread> {
        (1..=Self::MAX)
            .contains(&count)
            .then_some(Self(count))
            .ok_or(InvalidPagesPerSpread)
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// A Score never set shows 2 pages per spread.
impl Default for PagesPerSpread {
    fn default() -> Self {
        Self(2)
    }
}

impl TryFrom<u8> for PagesPerSpread {
    type Error = InvalidPagesPerSpread;

    fn try_from(count: u8) -> Result<Self, InvalidPagesPerSpread> {
        Self::new(count)
    }
}

impl From<PagesPerSpread> for u8 {
    fn from(count: PagesPerSpread) -> Self {
        count.0
    }
}

/// The Spreads of a Score: `per` pages side by side, the First page of
/// music `music` starting one, the Cover pages grouped back from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spreads {
    pub per: PagesPerSpread,
    pub music: Page,
}

impl Spreads {
    /// Where the Spread of `page` starts: before page 1 for a first Spread
    /// that lacks pages, its left side then empty.
    pub fn start(self, page: u16) -> i32 {
        let (per, music) = (i32::from(self.per.get()), i32::from(self.music.number()));
        music + (i32::from(page) - music).div_euclid(per) * per
    }

    /// The first page shown with `page`: the first of its Spread. Pages are
    /// numbered from 1.
    pub fn first_of(self, page: u16) -> u16 {
        u16::try_from(self.start(page).max(1)).expect("a Spread starts at most at its page")
    }

    /// The first page shown after the Spread of `page`, past the last page
    /// or not.
    pub fn after(self, page: u16) -> u32 {
        let after = self.start(page) + i32::from(self.per.get());
        u32::try_from(after).expect("a Spread ends after its page")
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn spreads(per: u8, music: u16) -> Spreads {
        Spreads {
            per: PagesPerSpread::new(per).unwrap(),
            music: Page::new(music).unwrap(),
        }
    }

    /// The first page shown with each page from 1 to 7.
    fn firsts(spreads: Spreads) -> Vec<u16> {
        (1..=7).map(|page| spreads.first_of(page)).collect()
    }

    #[test]
    fn a_score_never_set_shows_two_pages_per_spread() {
        assert_eq!(PagesPerSpread::default().get(), 2);
    }

    #[test]
    fn pages_per_spread_go_from_one_to_four() {
        assert_eq!(PagesPerSpread::new(1).map(PagesPerSpread::get), Ok(1));
        assert_eq!(PagesPerSpread::new(4).map(PagesPerSpread::get), Ok(4));
        assert_eq!(PagesPerSpread::new(0), Err(InvalidPagesPerSpread));
        assert_eq!(PagesPerSpread::new(5), Err(InvalidPagesPerSpread));
    }

    #[test]
    fn the_first_page_of_music_starts_a_spread() {
        assert_eq!(firsts(spreads(1, 3)), [1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(firsts(spreads(2, 1)), [1, 1, 3, 3, 5, 5, 7]);
        assert_eq!(firsts(spreads(2, 2)), [1, 2, 2, 4, 4, 6, 6]);
        assert_eq!(firsts(spreads(2, 4)), [1, 2, 2, 4, 4, 6, 6]);
        assert_eq!(firsts(spreads(3, 3)), [1, 1, 3, 3, 3, 6, 6]);
        assert_eq!(firsts(spreads(4, 2)), [1, 2, 2, 2, 2, 6, 6]);
    }

    #[test]
    fn a_first_spread_lacking_pages_starts_before_page_one() {
        assert_eq!(spreads(2, 2).start(1), 0);
        assert_eq!(spreads(3, 3).start(1), 0);
        assert_eq!(spreads(4, 2).start(1), -2);
        assert_eq!(spreads(2, 3).start(1), 1);
    }

    #[test]
    fn the_pages_after_a_spread() {
        let one = spreads(1, 1);
        assert_eq!([one.after(1), one.after(4)], [2, 5]);
        let odd = spreads(2, 1);
        assert_eq!([odd.after(1), odd.after(2), odd.after(3)], [3, 3, 5]);
        let even = spreads(2, 2);
        assert_eq!([even.after(1), even.after(2), even.after(3)], [2, 4, 4]);
        let four = spreads(4, 2);
        assert_eq!([four.after(1), four.after(5)], [2, 6]);
        assert_eq!(odd.after(u16::MAX), 65_537);
    }

    #[test]
    fn pages_per_spread_read_and_write_as_a_number() {
        let three = PagesPerSpread::new(3).unwrap();
        assert_eq!(serde_json::to_value(three).unwrap(), json!(3));
        assert_eq!(
            serde_json::from_value::<PagesPerSpread>(json!(3)).unwrap(),
            three
        );
        for value in [json!(0), json!(5), json!("two"), json!(2.5)] {
            assert!(
                serde_json::from_value::<PagesPerSpread>(value.clone()).is_err(),
                "{value}"
            );
        }
    }
}
