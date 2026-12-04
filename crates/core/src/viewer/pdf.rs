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

/// No PDF reader: every PDF is unreadable, for `reason`. Keeps the app
/// usable when the real reader cannot start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NullPdf {
    pub reason: String,
}

impl Pdf for NullPdf {
    fn page_count(&self, _: &Path) -> Result<NonZeroU16, PdfError> {
        Err(PdfError::Unreadable(self.reason.clone()))
    }

    fn render(&self, _: &Path, _: Page, _: Size) -> Result<Image, PdfError> {
        Err(PdfError::Unreadable(self.reason.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_reader_every_pdf_is_unreadable() {
        let pdf = NullPdf {
            reason: "pdfium.dll is missing".into(),
        };
        let unreadable = PdfError::Unreadable("pdfium.dll is missing".into());
        assert_eq!(pdf.page_count(Path::new("a.pdf")), Err(unreadable.clone()));
        let size = Size::new(10, 10).unwrap();
        assert_eq!(
            pdf.render(Path::new("a.pdf"), Page::FIRST, size),
            Err(unreadable)
        );
    }
}
