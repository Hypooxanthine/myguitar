//! Validated page numbers and render sizes, as the UI asks for them.

use std::num::NonZeroU16;

use serde::{Deserialize, Serialize};

/// A page of a Score, numbered from 1 as printed in "3 / 7".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct Page(NonZeroU16);

/// A page number of 0: pages are numbered from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("pages are numbered from 1")]
pub struct InvalidPage;

impl Page {
    pub const FIRST: Self = Self(NonZeroU16::MIN);

    pub fn new(number: u16) -> Result<Self, InvalidPage> {
        NonZeroU16::new(number).map(Self).ok_or(InvalidPage)
    }

    pub fn number(self) -> u16 {
        self.0.get()
    }
}

/// Page 1.
impl Default for Page {
    fn default() -> Self {
        Self::FIRST
    }
}

impl From<Page> for u16 {
    fn from(page: Page) -> Self {
        page.number()
    }
}

impl TryFrom<u16> for Page {
    type Error = InvalidPage;

    fn try_from(number: u16) -> Result<Self, InvalidPage> {
        Self::new(number)
    }
}

/// The size in pixels to render a page at, within its bounding box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Size {
    width: u32,
    height: u32,
}

/// An empty size, or one larger than [`Size::MAX`] on a side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a render size must be from 1 to {} pixels a side", Size::MAX)]
pub struct InvalidSize;

impl Size {
    /// The largest side, in pixels: a 4K screen, which keeps an RGBA page
    /// under 64 MB.
    pub const MAX: u32 = 4096;

    pub fn new(width: u32, height: u32) -> Result<Self, InvalidSize> {
        let valid = 1..=Self::MAX;
        if valid.contains(&width) && valid.contains(&height) {
            Ok(Self { width, height })
        } else {
            Err(InvalidSize)
        }
    }

    pub fn width(self) -> u32 {
        self.width
    }

    pub fn height(self) -> u32 {
        self.height
    }
}

/// A part of a page rendered `page_width` pixels wide: `size` pixels from
/// (`left`, `top`), so that a page too large to render whole can be
/// rendered where it is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Region {
    page_width: u32,
    left: u32,
    top: u32,
    size: Size,
}

/// A region wider than its page, or past [`Region::MAX_PAGE_SIDE`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "a region lies within its page, at most {} pixels a side",
    Region::MAX_PAGE_SIDE
)]
pub struct InvalidRegion;

impl Region {
    /// The largest page width, and how far down a region may reach, in
    /// pixels: 800 % of Whole page on an 8K screen. Only the region is
    /// rendered, so this bounds coordinates, not memory.
    pub const MAX_PAGE_SIDE: u32 = 32_768;

    pub fn new(page_width: u32, left: u32, top: u32, size: Size) -> Result<Self, InvalidRegion> {
        let right = left.checked_add(size.width()).ok_or(InvalidRegion)?;
        let bottom = top.checked_add(size.height()).ok_or(InvalidRegion)?;
        if page_width > Self::MAX_PAGE_SIDE || right > page_width || bottom > Self::MAX_PAGE_SIDE {
            return Err(InvalidRegion);
        }
        Ok(Self {
            page_width,
            left,
            top,
            size,
        })
    }

    pub fn page_width(self) -> u32 {
        self.page_width
    }

    pub fn left(self) -> u32 {
        self.left
    }

    pub fn top(self) -> u32 {
        self.top
    }

    pub fn size(self) -> Size {
        self.size
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_are_numbered_from_one() {
        assert_eq!(Page::new(0), Err(InvalidPage));
        assert_eq!(Page::new(3).map(Page::number), Ok(3));
        assert_eq!(Page::FIRST.number(), 1);
        let read: Page = serde_json::from_value(serde_json::json!(4)).unwrap();
        assert_eq!(read.number(), 4);
        for value in [
            serde_json::json!(0),
            serde_json::json!(-1),
            serde_json::json!("1"),
        ] {
            assert!(
                serde_json::from_value::<Page>(value.clone()).is_err(),
                "{value}"
            );
        }
    }

    #[test]
    fn a_size_is_neither_empty_nor_huge() {
        assert_eq!(Size::new(0, 100), Err(InvalidSize));
        assert_eq!(Size::new(100, 0), Err(InvalidSize));
        assert_eq!(Size::new(Size::MAX + 1, 100), Err(InvalidSize));
        assert_eq!(Size::new(100, Size::MAX + 1), Err(InvalidSize));
        let size = Size::new(Size::MAX, 1).unwrap();
        assert_eq!((size.width(), size.height()), (4096, 1));
    }
}

#[cfg(test)]
mod region_tests {
    use super::*;

    fn size(width: u32, height: u32) -> Size {
        Size::new(width, height).unwrap()
    }

    #[test]
    fn a_region_lies_within_its_page() {
        let region = Region::new(9000, 5000, 20_000, size(4000, 3000)).unwrap();
        assert_eq!(
            (
                region.page_width(),
                region.left(),
                region.top(),
                region.size()
            ),
            (9000, 5000, 20_000, size(4000, 3000))
        );
        assert_eq!(
            Region::new(9000, 5001, 0, size(4000, 10)),
            Err(InvalidRegion)
        );
        let max = Region::MAX_PAGE_SIDE;
        assert!(Region::new(max, max - 10, max - 10, size(10, 10)).is_ok());
        assert_eq!(Region::new(max + 1, 0, 0, size(10, 10)), Err(InvalidRegion));
        assert_eq!(
            Region::new(max, 0, max - 9, size(10, 10)),
            Err(InvalidRegion)
        );
        assert_eq!(
            Region::new(max, u32::MAX, u32::MAX, size(10, 10)),
            Err(InvalidRegion)
        );
    }
}
