//! Validated page numbers and render sizes, as the UI asks for them.

use std::num::NonZeroU16;

/// A page of a Score, numbered from 1 as printed in "3 / 7".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_are_numbered_from_one() {
        assert_eq!(Page::new(0), Err(InvalidPage));
        assert_eq!(Page::new(3).map(Page::number), Ok(3));
        assert_eq!(Page::FIRST.number(), 1);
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
