//! Test doubles, available with the `test-support` feature.

use std::collections::HashMap;
use std::num::NonZeroU16;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use myguitar_score_header::PageChars;

use super::{Image, Link, Page, PageSize, PageSizes, Pdf, PdfError, Region, Size};

/// PDFs known by their path: the sizes of their pages and their Links, or
/// why they cannot be read.
/// Any other path is unreadable. Safe to share between threads, as the real
/// one is.
#[derive(Debug, Default)]
pub struct FakePdf {
    files: Mutex<HashMap<PathBuf, Result<PageSizes, PdfError>>>,
    links: Mutex<HashMap<PathBuf, Vec<Link>>>,
    first_pages: Mutex<HashMap<PathBuf, (Page, PageChars)>>,
}

impl FakePdf {
    /// Makes `file` a PDF of `pages` A4 pages.
    pub fn set_pages(&self, file: impl Into<PathBuf>, pages: u16) {
        let pages = NonZeroU16::new(pages).expect("a PDF has pages");
        self.set(file.into(), Ok(PageSizes::a4(pages)));
    }

    /// Makes `file` a PDF of pages of these sizes, in points.
    pub fn set_sizes(&self, file: impl Into<PathBuf>, sizes: &[(f32, f32)]) {
        let sizes = sizes
            .iter()
            .map(|&(width, height)| PageSize::new(width, height).expect("a page size"))
            .collect();
        self.set(
            file.into(),
            Ok(PageSizes::new(sizes).expect("a PDF has pages")),
        );
    }

    /// Gives `file` these Links; a PDF has none until then.
    pub fn set_links(&self, file: impl Into<PathBuf>, links: Vec<Link>) {
        self.links.lock().unwrap().insert(file.into(), links);
    }

    /// Gives `file` this First page of music, with these characters; until
    /// then it is page 1, without text.
    pub fn set_first_page(&self, file: impl Into<PathBuf>, number: Page, page: PageChars) {
        let first_pages = &mut self.first_pages.lock().unwrap();
        first_pages.insert(file.into(), (number, page));
    }

    /// Makes `file` unreadable, for `reason`.
    pub fn set_unreadable(&self, file: impl Into<PathBuf>, reason: &str) {
        self.set(file.into(), Err(PdfError::Unreadable(reason.to_owned())));
    }

    fn set(&self, file: PathBuf, contents: Result<PageSizes, PdfError>) {
        self.files.lock().unwrap().insert(file, contents);
    }
}

impl Pdf for FakePdf {
    fn page_sizes(&self, file: &Path) -> Result<PageSizes, PdfError> {
        self.files
            .lock()
            .unwrap()
            .get(file)
            .cloned()
            .unwrap_or_else(|| Err(PdfError::Unreadable("no such file".to_owned())))
    }

    fn links(&self, file: &Path) -> Result<Vec<Link>, PdfError> {
        self.page_sizes(file)?;
        let links = self.links.lock().unwrap();
        Ok(links.get(file).cloned().unwrap_or_default())
    }

    /// A white page filling `size`, as if every page had its proportions.
    fn render(&self, file: &Path, page: Page, size: Size) -> Result<Image, PdfError> {
        if page.number() > self.page_sizes(file)?.count().get() {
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

    /// The page given, else page 1 without text.
    fn first_page_of_music(&self, file: &Path) -> Result<(Page, PageChars), PdfError> {
        let first = self.page_sizes(file)?.all()[0];
        if let Some(page) = self.first_pages.lock().unwrap().get(file) {
            return Ok(page.clone());
        }
        let chars = PageChars {
            width: first.width(),
            height: first.height(),
            chars: Vec::new(),
        };
        Ok((Page::FIRST, chars))
    }
}
