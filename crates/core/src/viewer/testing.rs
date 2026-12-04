//! Test doubles, available with the `test-support` feature.

use std::collections::HashMap;
use std::num::NonZeroU16;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::{Image, Page, Pdf, PdfError, Region, Size};

/// PDFs known by their path: a page count, or why they cannot be read.
/// Any other path is unreadable. Safe to share between threads, as the real
/// one is.
#[derive(Debug, Default)]
pub struct FakePdf {
    files: Mutex<HashMap<PathBuf, Result<NonZeroU16, PdfError>>>,
}

impl FakePdf {
    /// Makes `file` a PDF of `pages` pages.
    pub fn set_pages(&self, file: impl Into<PathBuf>, pages: u16) {
        let pages = NonZeroU16::new(pages).expect("a PDF has pages");
        self.set(file.into(), Ok(pages));
    }

    /// Makes `file` unreadable, for `reason`.
    pub fn set_unreadable(&self, file: impl Into<PathBuf>, reason: &str) {
        self.set(file.into(), Err(PdfError::Unreadable(reason.to_owned())));
    }

    fn set(&self, file: PathBuf, contents: Result<NonZeroU16, PdfError>) {
        self.files.lock().unwrap().insert(file, contents);
    }
}

impl Pdf for FakePdf {
    fn page_count(&self, file: &Path) -> Result<NonZeroU16, PdfError> {
        self.files
            .lock()
            .unwrap()
            .get(file)
            .cloned()
            .unwrap_or_else(|| Err(PdfError::Unreadable("no such file".to_owned())))
    }

    /// A white page filling `size`, as if every page had its proportions.
    fn render(&self, file: &Path, page: Page, size: Size) -> Result<Image, PdfError> {
        if page.number() > self.page_count(file)?.get() {
            return Err(PdfError::NoSuchPage(page));
        }
        let (width, height) = (size.width(), size.height());
        let bytes = width as usize * height as usize * 4;
        Ok(Image {
            width,
            height,
            rgba: vec![255; bytes],
        })
    }

    /// A white region of the region's size.
    fn render_region(&self, file: &Path, page: Page, region: Region) -> Result<Image, PdfError> {
        self.render(file, page, region.size())
    }
}
