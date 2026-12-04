//! The [`Pdf`] port implemented with PDFium (ADR 0005).
//!
//! PDFium lives in `pdfium.dll`, fetched by `scripts/fetch-pdfium.ps1`.

mod binding;

use std::num::NonZeroU16;
use std::path::Path;

use myguitar_core::viewer::{Image, Page, Pdf, PdfError, Size};
use pdfium_render::prelude::{PdfDocument, PdfRenderConfig, Pdfium, PdfiumError};

/// Reads PDFs with PDFium. PDFium is not thread-safe: `pdfium-render`
/// serializes every call, so one reader serves every thread.
pub struct PdfiumReader {
    pdfium: Pdfium,
}

impl PdfiumReader {
    /// Loads PDFium from `dll`.
    pub fn load(dll: &Path) -> Result<Self, String> {
        binding::load(dll).map(|pdfium| Self { pdfium })
    }

    fn open(&self, file: &Path) -> Result<PdfDocument<'_>, PdfError> {
        self.pdfium
            .load_pdf_from_file(file, None)
            .map_err(unreadable)
    }
}

fn unreadable(error: PdfiumError) -> PdfError {
    PdfError::Unreadable(error.to_string())
}

impl Pdf for PdfiumReader {
    fn page_count(&self, file: &Path) -> Result<NonZeroU16, PdfError> {
        let document = self.open(file)?;
        let count = u16::try_from(document.pages().len()).unwrap_or(u16::MAX);
        NonZeroU16::new(count).ok_or_else(|| PdfError::Unreadable("it has no page".to_owned()))
    }

    fn render(&self, file: &Path, page: Page, size: Size) -> Result<Image, PdfError> {
        let document = self.open(file)?;
        let index = i32::from(page.number()) - 1;
        if index >= document.pages().len() {
            return Err(PdfError::NoSuchPage(page));
        }
        let pdf_page = document.pages().get(index).map_err(unreadable)?;
        // Within Size::MAX, so they fit in an i32.
        let config = PdfRenderConfig::new()
            .set_target_width(size.width() as i32)
            .set_maximum_height(size.height() as i32);
        let bitmap = pdf_page.render_with_config(&config).map_err(unreadable)?;
        Ok(Image {
            width: bitmap.width().unsigned_abs(),
            height: bitmap.height().unsigned_abs(),
            rgba: bitmap.as_rgba_bytes(),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use pdfium_render::prelude::PdfPagePaperSize;

    use super::*;

    /// The DLL fetched by `scripts/fetch-pdfium.ps1`.
    fn dll() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../pdfium/pdfium.dll")
    }

    /// A new PDF of `pages` A4 portrait pages, in a file unique to `test`.
    fn sample(reader: &PdfiumReader, test: &str, pages: u16) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("myguitar-pdf-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join(format!("{test}.pdf"));
        let mut document = reader.pdfium.create_new_pdf().unwrap();
        for _ in 0..pages {
            document
                .pages_mut()
                .create_page_at_end(PdfPagePaperSize::a4())
                .unwrap();
        }
        document.save_to_file(&file).unwrap();
        file
    }

    fn reader() -> PdfiumReader {
        PdfiumReader::load(&dll()).expect("run scripts/fetch-pdfium.ps1 first")
    }

    #[test]
    fn counts_the_pages_of_a_pdf() {
        let reader = reader();
        let file = sample(&reader, "count", 3);
        assert_eq!(reader.page_count(&file).map(|count| count.get()), Ok(3));
    }

    #[test]
    fn a_file_that_is_not_a_readable_pdf_is_unreadable() {
        let reader = reader();
        let folder = sample(&reader, "unreadable", 1).with_file_name("");
        let text = folder.join("text.pdf");
        std::fs::write(&text, "not a PDF").unwrap();
        for file in [text, folder.join("gone.pdf")] {
            let error = reader.page_count(&file).unwrap_err();
            assert!(
                matches!(error, PdfError::Unreadable(_)),
                "{file:?}: {error:?}"
            );
            let error = reader
                .render(&file, Page::FIRST, size(100, 100))
                .unwrap_err();
            assert!(
                matches!(error, PdfError::Unreadable(_)),
                "{file:?}: {error:?}"
            );
        }
    }

    fn size(width: u32, height: u32) -> Size {
        Size::new(width, height).unwrap()
    }

    #[test]
    fn a_page_is_rendered_as_large_as_fits_keeping_its_proportions() {
        let reader = reader();
        let file = sample(&reader, "render", 2);
        // A4 is 210 × 297 mm.
        for (within, expected) in [
            (size(1000, 1000), (707, 1000)),
            (size(300, 1000), (300, 424)),
        ] {
            let image = reader.render(&file, Page::new(2).unwrap(), within).unwrap();
            assert_eq!((image.width, image.height), expected, "{within:?}");
            assert_eq!(image.rgba.len(), (expected.0 * expected.1 * 4) as usize);
            assert!(
                image.rgba.iter().all(|&byte| byte == 255),
                "a blank page is white"
            );
        }
    }

    #[test]
    fn rendering_a_page_past_the_last_is_an_error() {
        let reader = reader();
        let file = sample(&reader, "past", 2);
        let past = Page::new(3).unwrap();
        assert_eq!(
            reader.render(&file, past, size(100, 100)),
            Err(PdfError::NoSuchPage(past))
        );
    }

    #[test]
    fn one_reader_serves_every_thread() {
        fn shareable<T: Send + Sync>() {}
        shareable::<PdfiumReader>();
    }
}
