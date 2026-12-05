//! The [`Pdf`] port implemented with PDFium (ADR 0005).
//!
//! PDFium lives in `pdfium.dll`, fetched by `scripts/fetch-pdfium.ps1`.

mod binding;

use std::path::Path;

use myguitar_core::viewer::{Image, Page, PageSize, PageSizes, Pdf, PdfError, Region, Size};
use pdfium_render::prelude::{
    PdfBitmap, PdfBitmapFormat, PdfDocument, PdfPage, PdfRenderConfig, Pdfium, PdfiumError,
};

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

/// A page of `document`, if it has it.
fn page_of<'a>(document: &PdfDocument<'a>, page: Page) -> Result<PdfPage<'a>, PdfError> {
    let index = i32::from(page.number()) - 1;
    if index >= document.pages().len() {
        return Err(PdfError::NoSuchPage(page));
    }
    document.pages().get(index).map_err(unreadable)
}

impl Pdf for PdfiumReader {
    /// Reads the sizes from the page dictionaries, without loading the
    /// pages. Pages past the last that can be numbered are left out.
    fn page_sizes(&self, file: &Path) -> Result<PageSizes, PdfError> {
        let document = self.open(file)?;
        let pages = document.pages();
        let count = u16::try_from(pages.len()).unwrap_or(u16::MAX);
        if count == 0 {
            return Err(PdfError::Unreadable("it has no page".to_owned()));
        }
        let sizes = (0..count)
            .map(|index| {
                let rect = pages.page_size(index.into()).map_err(unreadable)?;
                PageSize::new(rect.width().value, rect.height().value)
                    .map_err(|_| PdfError::Unreadable(format!("page {} has no size", index + 1)))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(PageSizes::new(sizes).expect("from 1 to u16::MAX pages"))
    }

    fn render(&self, file: &Path, page: Page, size: Size) -> Result<Image, PdfError> {
        let document = self.open(file)?;
        let pdf_page = page_of(&document, page)?;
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

    /// Renders the whole page `page_width` pixels wide, offset so that the
    /// region's corner falls on the corner of a bitmap of the region's
    /// size: PDFium only draws what lands in that bitmap.
    fn render_region(&self, file: &Path, page: Page, region: Region) -> Result<Image, PdfError> {
        let document = self.open(file)?;
        let pdf_page = page_of(&document, page)?;
        let size = region.size();
        // Within Region::MAX_PAGE_SIDE, so they fit in an i32.
        let (width, height) = (size.width() as i32, size.height() as i32);
        // White where the page does not reach: PDFium only clears the page.
        let mut buffer = vec![u8::MAX; size.width() as usize * size.height() as usize * 4];
        let mut bitmap = PdfBitmap::from_bytes(width, height, PdfBitmapFormat::BGRA, &mut buffer)
            .map_err(unreadable)?;
        let config = PdfRenderConfig::new()
            .set_target_width(region.page_width() as i32)
            .set_origin(-(region.left() as i32), -(region.top() as i32));
        pdf_page
            .render_into_bitmap_with_config(&mut bitmap, &config)
            .map_err(unreadable)?;
        Ok(Image {
            width: size.width(),
            height: size.height(),
            rgba: bitmap.as_rgba_bytes(),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use pdfium_render::prelude::{PdfColor, PdfPageObjectsCommon, PdfPagePaperSize, PdfRect};

    use super::*;

    /// The DLL fetched by `scripts/fetch-pdfium.ps1`.
    fn dll() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../pdfium/pdfium.dll")
    }

    /// A new PDF of `pages` A4 portrait pages, in a file unique to `test`.
    fn sample(reader: &PdfiumReader, test: &str, pages: u16) -> PathBuf {
        sample_of(
            reader,
            test,
            &vec![PdfPagePaperSize::a4(); usize::from(pages)],
        )
    }

    /// A new PDF of pages of these sizes, in a file unique to `test`.
    fn sample_of(reader: &PdfiumReader, test: &str, pages: &[PdfPagePaperSize]) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("myguitar-pdf-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join(format!("{test}.pdf"));
        let mut document = reader.pdfium.create_new_pdf().unwrap();
        for &page in pages {
            document.pages_mut().create_page_at_end(page).unwrap();
        }
        document.save_to_file(&file).unwrap();
        file
    }

    /// A one page A4 PDF with a black rectangle near its top left, in a
    /// file unique to `test`.
    fn drawn(reader: &PdfiumReader, test: &str) -> PathBuf {
        let file = sample(reader, test, 1);
        let document = reader.pdfium.load_pdf_from_file(&file, None).unwrap();
        let mut page = document.pages().first().unwrap();
        // In points from the bottom left; A4 is 595 × 842 points.
        let rect = PdfRect::new_from_values(400.0, 100.0, 600.0, 300.0);
        page.objects_mut()
            .create_path_object_rect(rect, None, None, Some(PdfColor::BLACK))
            .unwrap();
        let drawn = file.with_file_name(format!("{test}-drawn.pdf"));
        document.save_to_file(&drawn).unwrap();
        drawn
    }

    fn reader() -> PdfiumReader {
        PdfiumReader::load(&dll()).expect("run scripts/fetch-pdfium.ps1 first")
    }

    #[test]
    fn reads_the_size_of_every_page() {
        let reader = reader();
        let a4 = PdfPagePaperSize::a4();
        let file = sample_of(&reader, "sizes", &[a4, a4.landscape(), a4]);
        let sizes = reader.page_sizes(&file).unwrap();
        let points: Vec<_> = sizes
            .all()
            .iter()
            .map(|size| (size.width().round(), size.height().round()))
            .collect();
        assert_eq!(points, [(595.0, 842.0), (842.0, 595.0), (595.0, 842.0)]);
    }

    #[test]
    fn a_file_that_is_not_a_readable_pdf_is_unreadable() {
        let reader = reader();
        let folder = sample(&reader, "unreadable", 1).with_file_name("");
        let text = folder.join("text.pdf");
        std::fs::write(&text, "not a PDF").unwrap();
        for file in [text, folder.join("gone.pdf")] {
            let error = reader.page_sizes(&file).unwrap_err();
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
            let region = Region::new(100, 0, 0, size(100, 100)).unwrap();
            let error = reader
                .render_region(&file, Page::FIRST, region)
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
        let region = Region::new(100, 0, 0, size(100, 100)).unwrap();
        assert_eq!(
            reader.render_region(&file, past, region),
            Err(PdfError::NoSuchPage(past))
        );
    }

    #[test]
    fn a_region_is_that_part_of_the_whole_page() {
        let reader = reader();
        let file = drawn(&reader, "region");
        let whole = reader
            .render(&file, Page::FIRST, size(600, Size::MAX))
            .unwrap();
        let region = Region::new(600, 50, 200, size(300, 250)).unwrap();
        let part = reader.render_region(&file, Page::FIRST, region).unwrap();
        assert_eq!((part.width, part.height), (300, 250));
        assert!(
            part.rgba.iter().any(|&byte| byte < 128),
            "it shows the rectangle"
        );
        let row_bytes = 300 * 4;
        for row in 0..250 {
            let start = ((200 + row) * 600 + 50) * 4;
            assert_eq!(
                part.rgba[row * row_bytes..(row + 1) * row_bytes],
                whole.rgba[start..start + row_bytes],
                "row {row}"
            );
        }
    }

    #[test]
    fn a_region_past_the_page_is_white() {
        let reader = reader();
        let file = drawn(&reader, "past-region");
        // The page is 849 pixels high at 600 wide.
        let region = Region::new(600, 500, 800, size(100, 100)).unwrap();
        let part = reader.render_region(&file, Page::FIRST, region).unwrap();
        assert_eq!(part.rgba.len(), 100 * 100 * 4);
        assert!(part.rgba.iter().all(|&byte| byte == 255));
    }

    #[test]
    fn one_reader_serves_every_thread() {
        fn shareable<T: Send + Sync>() {}
        shareable::<PdfiumReader>();
    }
}
