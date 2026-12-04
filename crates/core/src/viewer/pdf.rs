//! The port to read a Score's PDF, implemented outside `core` (ADR 0005).

use std::num::NonZeroU16;
use std::path::Path;

use super::{Page, Size};

/// Reads and renders PDF files.
pub trait Pdf {
    /// How many pages `file` has. A PDF without pages is an error.
    fn page_count(&self, file: &Path) -> Result<NonZeroU16, PdfError>;

    /// Renders a page of `file` as large as fits in `size`, keeping its
    /// proportions.
    fn render(&self, file: &Path, page: Page, size: Size) -> Result<Image, PdfError>;
}

/// Why a PDF cannot be read or rendered.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PdfError {
    #[error("{0}")]
    Unreadable(String),
    #[error("there is no page {}", .0.number())]
    NoSuchPage(Page),
}

/// A rendered page: `width` × `height` pixels, row by row from the top
/// left, 4 bytes each (red, green, blue, alpha).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
