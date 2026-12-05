//! The sizes of the pages of a Score, as its PDF gives them, so that the
//! Viewer can lay them out before any is rendered (ADR 0007).

use std::num::NonZeroU16;

use serde::Serialize;

/// The size of a page in points (1/72 inch), as it is shown: rotation
/// included.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(into = "[f32; 2]")]
pub struct PageSize {
    width: f32,
    height: f32,
}

/// Never NaN: equality is reflexive.
impl Eq for PageSize {}

/// A side that is not a positive number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a page has a positive width and height")]
pub struct InvalidPageSize;

impl PageSize {
    /// A4 portrait, the most common page.
    pub const A4: Self = Self {
        width: 595.0,
        height: 842.0,
    };

    pub fn new(width: f32, height: f32) -> Result<Self, InvalidPageSize> {
        let side = |value: f32| value.is_finite() && value > 0.0;
        if side(width) && side(height) {
            Ok(Self { width, height })
        } else {
            Err(InvalidPageSize)
        }
    }

    pub fn width(self) -> f32 {
        self.width
    }

    pub fn height(self) -> f32 {
        self.height
    }
}

/// `[width, height]`, as the UI reads it.
impl From<PageSize> for [f32; 2] {
    fn from(size: PageSize) -> Self {
        [size.width, size.height]
    }
}

/// The size of every page of a Score, in order: at least one, at most
/// [`u16::MAX`], as pages are numbered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct PageSizes(Vec<PageSize>);

/// No page, or more than pages can be numbered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a PDF has from 1 to {} pages", u16::MAX)]
pub struct InvalidPageCount;

impl PageSizes {
    pub fn new(sizes: Vec<PageSize>) -> Result<Self, InvalidPageCount> {
        if sizes.is_empty() || sizes.len() > usize::from(u16::MAX) {
            return Err(InvalidPageCount);
        }
        Ok(Self(sizes))
    }

    /// `count` A4 pages, for tests and examples.
    pub fn a4(count: NonZeroU16) -> Self {
        Self(vec![PageSize::A4; usize::from(count.get())])
    }

    pub fn count(&self) -> NonZeroU16 {
        let count = u16::try_from(self.0.len()).expect("checked by new");
        NonZeroU16::new(count).expect("checked by new")
    }

    /// The last page.
    pub fn last(&self) -> super::Page {
        super::Page::new(self.count().get()).expect("a count is from 1")
    }

    pub fn all(&self) -> &[PageSize] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_page_has_a_positive_size() {
        for (width, height) in [
            (0.0, 842.0),
            (595.0, -1.0),
            (f32::NAN, 842.0),
            (595.0, f32::INFINITY),
        ] {
            assert_eq!(PageSize::new(width, height), Err(InvalidPageSize));
        }
        let size = PageSize::new(842.0, 595.5).unwrap();
        assert_eq!((size.width(), size.height()), (842.0, 595.5));
    }

    #[test]
    fn a_score_has_from_one_to_65535_pages() {
        assert_eq!(PageSizes::new(Vec::new()), Err(InvalidPageCount));
        let most = usize::from(u16::MAX);
        assert_eq!(
            PageSizes::new(vec![PageSize::A4; most + 1]),
            Err(InvalidPageCount)
        );
        let sizes = PageSizes::new(vec![PageSize::A4; most]).unwrap();
        assert_eq!(sizes.count().get(), u16::MAX);
        let three = PageSizes::a4(NonZeroU16::new(3).unwrap());
        assert_eq!(three.count().get(), 3);
        assert_eq!(three.all(), [PageSize::A4; 3]);
    }

    #[test]
    fn sizes_read_as_pairs_of_points() {
        let sizes = PageSizes::new(vec![PageSize::A4, PageSize::new(842.0, 595.5).unwrap()]);
        assert_eq!(
            serde_json::to_value(sizes.unwrap()).unwrap(),
            json!([[595.0, 842.0], [842.0, 595.5]])
        );
    }
}
