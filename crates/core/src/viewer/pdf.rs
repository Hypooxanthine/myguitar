//! The port to read a Score's PDF, implemented outside `core` (ADR 0005).

use std::path::Path;

use myguitar_score_header::PageChars;

use super::{Link, Page, PageSizes, Region, Size};

/// Reads and renders PDF files.
pub trait Pdf {
    /// The size of every page of `file`, without rendering any. A PDF
    /// without pages is an error.
    fn page_sizes(&self, file: &Path) -> Result<PageSizes, PdfError>;

    /// The Links of `file` that lead to a page of the same file, page by
    /// page. Links that lead elsewhere, or nowhere, are left out.
    fn links(&self, file: &Path) -> Result<Vec<Link>, PdfError>;

    /// Renders a page of `file` as large as fits in `size`, keeping its
    /// proportions.
    fn render(&self, file: &Path, page: Page, size: Size) -> Result<Image, PdfError>;

    /// Renders `region` of a page of `file`, the page scaled to the region's
    /// page width, keeping its proportions. What lies past the page is
    /// white.
    fn render_region(&self, file: &Path, page: Page, region: Region) -> Result<Image, PdfError>;

    /// The First page of music of `file` and its characters, where its
    /// Score header is read (ADR 0008): the first of its first three pages
    /// that holds music, else page 1. A PDF without text has none.
    fn first_page_of_music(&self, file: &Path) -> Result<(Page, PageChars), PdfError>;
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
    fn page_sizes(&self, _: &Path) -> Result<PageSizes, PdfError> {
        Err(PdfError::Unreadable(self.reason.clone()))
    }

    fn links(&self, _: &Path) -> Result<Vec<Link>, PdfError> {
        Err(PdfError::Unreadable(self.reason.clone()))
    }

    fn render(&self, _: &Path, _: Page, _: Size) -> Result<Image, PdfError> {
        Err(PdfError::Unreadable(self.reason.clone()))
    }

    fn render_region(&self, _: &Path, _: Page, _: Region) -> Result<Image, PdfError> {
        Err(PdfError::Unreadable(self.reason.clone()))
    }

    fn first_page_of_music(&self, _: &Path) -> Result<(Page, PageChars), PdfError> {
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
        assert_eq!(pdf.page_sizes(Path::new("a.pdf")), Err(unreadable.clone()));
        assert_eq!(pdf.links(Path::new("a.pdf")), Err(unreadable.clone()));
        let size = Size::new(10, 10).unwrap();
        assert_eq!(
            pdf.render(Path::new("a.pdf"), Page::FIRST, size),
            Err(unreadable.clone())
        );
        let region = Region::new(10, 0, 0, size).unwrap();
        assert_eq!(
            pdf.render_region(Path::new("a.pdf"), Page::FIRST, region),
            Err(unreadable.clone())
        );
        assert_eq!(pdf.first_page_of_music(Path::new("a.pdf")), Err(unreadable));
    }

    #[test]
    fn a_fake_pdf_has_no_text_until_given_a_page() {
        let pdf = super::super::testing::FakePdf::default();
        pdf.set_sizes("a.pdf", &[(600.0, 800.0), (595.0, 842.0)]);
        assert_eq!(
            pdf.first_page_of_music(Path::new("a.pdf")),
            Ok((
                Page::FIRST,
                PageChars {
                    width: 600.0,
                    height: 800.0,
                    chars: Vec::new()
                }
            ))
        );
        assert!(pdf.first_page_of_music(Path::new("b.pdf")).is_err());
        let page = PageChars {
            width: 1.0,
            ..PageChars::default()
        };
        let third = Page::new(3).unwrap();
        pdf.set_first_page("a.pdf", third, page.clone());
        assert_eq!(
            pdf.first_page_of_music(Path::new("a.pdf")),
            Ok((third, page))
        );
    }
}
