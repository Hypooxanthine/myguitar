//! The [`Pdf`] port implemented with PDFium (ADR 0005).
//!
//! PDFium lives in `pdfium.dll`, fetched by `scripts/fetch-pdfium.ps1`.

mod binding;

use std::path::Path;

use myguitar_core::viewer::{
    Area, Destination, Image, Link, Page, PageSize, PageSizes, Pdf, PdfError, Region, Size,
};
use myguitar_score_header::{Char, PageChars, holds_music};
use pdfium_render::prelude::{
    PdfActionType, PdfBitmap, PdfBitmapFormat, PdfDestinationViewSettings, PdfDocument, PdfLink,
    PdfPage, PdfPoints, PdfRenderConfig, Pdfium, PdfiumError,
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

/// Why PDFium cannot read a PDF, in words the user can act on: the error's
/// own text is a Rust debug dump.
fn unreadable(error: PdfiumError) -> PdfError {
    use std::io::ErrorKind;

    use pdfium_render::prelude::PdfiumInternalError as Internal;

    let reason = match &error {
        PdfiumError::IoError(io) if io.kind() == ErrorKind::NotFound => "its file is missing",
        PdfiumError::IoError(_) | PdfiumError::PdfiumLibraryInternalError(Internal::FileError) => {
            "its file cannot be read"
        }
        PdfiumError::PdfiumLibraryInternalError(Internal::FormatError) => {
            "it is not a valid PDF, or it is damaged"
        }
        PdfiumError::PdfiumLibraryInternalError(Internal::PasswordError) => {
            "it is protected by a password"
        }
        PdfiumError::PdfiumLibraryInternalError(Internal::SecurityError) => {
            "its security settings forbid reading it"
        }
        PdfiumError::PdfiumLibraryInternalError(Internal::PageError) => {
            "one of its pages is damaged"
        }
        _ => return PdfError::Unreadable(format!("PDFium cannot read it ({error:?})")),
    };
    PdfError::Unreadable(reason.to_owned())
}

/// A page of `document`, if it has it.
fn page_of<'a>(document: &PdfDocument<'a>, page: Page) -> Result<PdfPage<'a>, PdfError> {
    let index = i32::from(page.number()) - 1;
    if index >= document.pages().len() {
        return Err(PdfError::NoSuchPage(page));
    }
    document.pages().get(index).map_err(unreadable)
}

/// The side of the square a page is mapped onto to read shares of it:
/// finer than the shares are used.
const SHARES: i32 = 10_000;

/// The point (`x`, `y`) of `page`, in points, as shares of the page from
/// its top left corner, as it is shown: rotation and crop box included.
fn shares_of(page: &PdfPage, x: PdfPoints, y: PdfPoints) -> Option<(f32, f32)> {
    let config = PdfRenderConfig::new().set_fixed_size(SHARES, SHARES);
    let (x, y) = page.points_to_pixels(x, y, &config).ok()?;
    let share = |pixels: i32| pixels as f32 / SHARES as f32;
    Some((share(x), share(y)))
}

/// `link` of `page`, if it leads to a page of `document`.
fn link_of(document: &PdfDocument, pdf_page: &PdfPage, page: Page, link: &PdfLink) -> Option<Link> {
    // PDFium falls back on the action's destination, even in another file.
    if let Some(action) = link.action()
        && action.action_type() != PdfActionType::GoToDestinationInSameDocument
    {
        return None;
    }
    let destination = link.destination()?;
    let index = destination.page_index().ok()?;
    let to = Page::new(u16::try_from(index).ok()?.checked_add(1)?).ok()?;
    let (x, y) = match destination.view_settings().ok()? {
        PdfDestinationViewSettings::SpecificCoordinatesAndZoom(x, y, _) => (x, y),
        PdfDestinationViewSettings::FitPageHorizontallyToWindow(y)
        | PdfDestinationViewSettings::FitBoundsHorizontallyToWindow(y) => (None, y),
        PdfDestinationViewSettings::FitPageVerticallyToWindow(x)
        | PdfDestinationViewSettings::FitBoundsVerticallyToWindow(x) => (x, None),
        PdfDestinationViewSettings::FitPageToRectangle(rect) => {
            (Some(rect.left()), Some(rect.top()))
        }
        // The whole page: from its top.
        _ => (None, None),
    };
    let target = document.pages().get(index).ok()?;
    let point = shares_of(
        &target,
        x.unwrap_or(PdfPoints::ZERO),
        y.unwrap_or(PdfPoints::ZERO),
    )?;
    let y = match y {
        Some(_) => Some(point.1),
        None if x.is_none() => Some(0.0),
        None => None,
    };
    let to = Destination::new(to, x.map(|_| point.0), y);
    let rect = link.rect().ok()?;
    let corner = shares_of(pdf_page, rect.left(), rect.top())?;
    let other = shares_of(pdf_page, rect.right(), rect.bottom())?;
    let area = Area::new(corner.0, corner.1, other.0, other.1).ok()?;
    Some(Link { page, area, to })
}

/// The characters of `page`, without those PDFium adds of its own (spaces
/// and line breaks it infers): the Score header reader infers spaces from
/// gaps.
fn chars_of(page: &PdfPage) -> Result<PageChars, PdfError> {
    let text = page.text().map_err(unreadable)?;
    let chars = text
        .chars()
        .iter()
        .filter(|c| matches!(c.is_generated(), Ok(false)))
        .filter_map(|c| {
            let bounds = c.loose_bounds().ok()?;
            let font = c.font_name();
            Some(Char {
                text: c.unicode_char()?,
                left: bounds.left().value,
                bottom: bounds.bottom().value,
                right: bounds.right().value,
                top: bounds.top().value,
                size: c.scaled_font_size().value,
                font: (!font.is_empty()).then_some(font),
            })
        })
        .collect();
    Ok(PageChars {
        width: page.width().value,
        height: page.height().value,
        chars,
    })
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

    /// Reads every page's links. A link is kept only if it leads to a page
    /// of this file: a `GoTo` action or a destination of its own.
    fn links(&self, file: &Path) -> Result<Vec<Link>, PdfError> {
        let document = self.open(file)?;
        let mut links = Vec::new();
        for (index, pdf_page) in document.pages().iter().enumerate() {
            let Some(page) = u16::try_from(index + 1)
                .ok()
                .and_then(|n| Page::new(n).ok())
            else {
                break;
            };
            links.extend(
                pdf_page
                    .links()
                    .iter()
                    .filter_map(|link| link_of(&document, &pdf_page, page, &link)),
            );
        }
        Ok(links)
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

    fn first_page_of_music(&self, file: &Path) -> Result<(Page, PageChars), PdfError> {
        let document = self.open(file)?;
        let pages = document.pages();
        let mut first = None;
        for (number, index) in (1..).zip(0..pages.len().min(3)) {
            let page = chars_of(&pages.get(index).map_err(unreadable)?)?;
            if holds_music(&page.chars) {
                return Ok((Page::new(number).expect("from page 1"), page));
            }
            first.get_or_insert(page);
        }
        first
            .map(|page| (Page::FIRST, page))
            .ok_or_else(|| PdfError::Unreadable("it has no page".to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use tempfile::TempDir;

    use pdfium_render::prelude::{PdfColor, PdfPageObjectsCommon, PdfPagePaperSize, PdfRect};

    use myguitar_score_header::PageChars;

    use super::*;

    #[test]
    fn says_why_a_pdf_is_unreadable_in_words() {
        use std::io::{Error, ErrorKind};

        use pdfium_render::prelude::PdfiumInternalError as Internal;

        let reason = |error| match unreadable(error) {
            PdfError::Unreadable(reason) => reason,
            other => panic!("{other:?}"),
        };
        let internal = |error| reason(PdfiumError::PdfiumLibraryInternalError(error));
        assert_eq!(
            reason(PdfiumError::IoError(Error::from(ErrorKind::NotFound))),
            "its file is missing"
        );
        assert_eq!(
            reason(PdfiumError::IoError(Error::from(
                ErrorKind::PermissionDenied
            ))),
            "its file cannot be read"
        );
        assert_eq!(internal(Internal::FileError), "its file cannot be read");
        assert_eq!(
            internal(Internal::FormatError),
            "it is not a valid PDF, or it is damaged"
        );
        assert_eq!(
            internal(Internal::PasswordError),
            "it is protected by a password"
        );
        assert_eq!(
            internal(Internal::SecurityError),
            "its security settings forbid reading it"
        );
        assert_eq!(internal(Internal::PageError), "one of its pages is damaged");
        assert_eq!(
            internal(Internal::Unknown),
            "PDFium cannot read it (PdfiumLibraryInternalError(Unknown))"
        );
    }

    /// The DLL fetched by `scripts/fetch-pdfium.ps1`.
    fn dll() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../pdfium/pdfium.dll")
    }

    /// A new empty folder for the calling test's files, deleted with it.
    fn folder() -> TempDir {
        tempfile::tempdir().unwrap()
    }

    /// A new PDF of `pages` A4 portrait pages, in `folder`.
    fn sample(reader: &PdfiumReader, folder: &Path, pages: u16) -> PathBuf {
        sample_of(
            reader,
            folder,
            &vec![PdfPagePaperSize::a4(); usize::from(pages)],
        )
    }

    /// A new PDF of pages of these sizes, in `folder`.
    fn sample_of(reader: &PdfiumReader, folder: &Path, pages: &[PdfPagePaperSize]) -> PathBuf {
        let file = folder.join("sample.pdf");
        let mut document = reader.pdfium.create_new_pdf().unwrap();
        for &page in pages {
            document.pages_mut().create_page_at_end(page).unwrap();
        }
        document.save_to_file(&file).unwrap();
        file
    }

    /// A PDF of three 600 × 800 point pages, written by hand: PDFium only
    /// creates links to web pages. Page 1 has a Link to page 2 at its
    /// three quarters, one to page 3 at a point, one to the top of page 2,
    /// then a web link, a link to another file and one that leads nowhere.
    /// In `folder`.
    fn linked(folder: &Path) -> PathBuf {
        let link =
            |rect: &str, to: &str| format!("<< /Type /Annot /Subtype /Link /Rect [{rect}] {to} >>");
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Annots [6 0 R 7 0 R 8 0 R 9 0 R 10 0 R 11 0 R] >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] >>".to_owned(),
            link("60 700 300 720", "/Dest [4 0 R /FitH 200]"),
            link("300 620 60 600", "/A << /S /GoTo /D [5 0 R /XYZ 150 400 2] >>"),
            link("60 500 300 520", "/Dest [4 0 R /Fit]"),
            link("60 400 300 420", "/A << /S /URI /URI (https://example.com) >>"),
            link("60 300 300 320", "/A << /S /GoToR /F (other.pdf) /D [0 /Fit] >>"),
            link("60 200 300 220", "/Dest (nowhere)"),
        ];
        let mut pdf = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            pdf.extend(format!("{} 0 obj\n{object}\nendobj\n", index + 1).bytes());
        }
        let xref = pdf.len();
        pdf.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
        for offset in offsets {
            pdf.extend(format!("{offset:010} 00000 n \n").bytes());
        }
        pdf.extend(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .bytes(),
        );
        let file = folder.join("linked.pdf");
        std::fs::write(&file, pdf).unwrap();
        file
    }

    fn page(number: u16) -> Page {
        Page::new(number).unwrap()
    }

    #[test]
    fn links_to_pages_of_the_same_pdf_are_read() {
        let reader = reader();
        let folder = folder();
        let links = reader.links(&linked(folder.path())).unwrap();
        let area = |left, top, right, bottom| Area::new(left, top, right, bottom).unwrap();
        assert_eq!(
            links,
            [
                Link {
                    page: page(1),
                    area: area(0.1, 0.1, 0.5, 0.125),
                    to: Destination::new(page(2), None, Some(0.75)),
                },
                Link {
                    page: page(1),
                    area: area(0.1, 0.225, 0.5, 0.25),
                    to: Destination::new(page(3), Some(0.25), Some(0.5)),
                },
                Link {
                    page: page(1),
                    area: area(0.1, 0.35, 0.5, 0.375),
                    to: Destination::new(page(2), None, Some(0.0)),
                },
            ]
        );
    }

    #[test]
    fn a_pdf_without_links_has_none() {
        let reader = reader();
        let folder = folder();
        assert_eq!(
            reader.links(&sample(&reader, folder.path(), 2)),
            Ok(Vec::new())
        );
        let error = reader.links(&folder.path().join("gone.pdf")).unwrap_err();
        assert!(matches!(error, PdfError::Unreadable(_)), "{error:?}");
    }

    /// A one page A4 PDF with a black rectangle near its top left, in
    /// `folder`.
    fn drawn(reader: &PdfiumReader, folder: &Path) -> PathBuf {
        let file = sample(reader, folder, 1);
        let document = reader.pdfium.load_pdf_from_file(&file, None).unwrap();
        let mut page = document.pages().first().unwrap();
        // In points from the bottom left; A4 is 595 × 842 points.
        let rect = PdfRect::new_from_values(400.0, 100.0, 600.0, 300.0);
        page.objects_mut()
            .create_path_object_rect(rect, None, None, Some(PdfColor::BLACK))
            .unwrap();
        let drawn = folder.join("drawn.pdf");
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
        let folder = folder();
        let file = sample_of(&reader, folder.path(), &[a4, a4.landscape(), a4]);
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
        let temp = folder();
        let folder = temp.path();
        let text = folder.join("text.pdf");
        std::fs::write(&text, "not a PDF").unwrap();
        let reason = |text: &str| Err(PdfError::Unreadable(text.to_owned()));
        assert_eq!(
            reader.page_sizes(&text),
            reason("it is not a valid PDF, or it is damaged")
        );
        assert_eq!(
            reader.page_sizes(&folder.join("gone.pdf")),
            reason("its file is missing")
        );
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
        let folder = folder();
        let file = sample(&reader, folder.path(), 2);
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
        let folder = folder();
        let file = sample(&reader, folder.path(), 2);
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
        let folder = folder();
        let file = drawn(&reader, folder.path());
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
        let folder = folder();
        let file = drawn(&reader, folder.path());
        // The page is 849 pixels high at 600 wide.
        let region = Region::new(600, 500, 800, size(100, 100)).unwrap();
        let part = reader.render_region(&file, Page::FIRST, region).unwrap();
        assert_eq!(part.rgba.len(), 100 * 100 * 4);
        assert!(part.rgba.iter().all(|&byte| byte == 255));
    }

    /// Words or notes in a built-in font at a point of a page, in points
    /// from its bottom left.
    struct Text(&'static str, f32, f32, Font);

    #[derive(Clone, Copy)]
    enum Font {
        Words,
        Notes,
    }

    /// A new PDF of A4 pages, each with these texts at 20 points, in
    /// `folder`.
    fn written(reader: &PdfiumReader, folder: &Path, pages: &[&[Text]]) -> PathBuf {
        let file = sample(reader, folder, pages.len() as u16);
        let mut document = reader.pdfium.load_pdf_from_file(&file, None).unwrap();
        let words = document.fonts_mut().helvetica();
        let notes = document.fonts_mut().courier();
        for (index, texts) in pages.iter().enumerate() {
            let mut page = document.pages().get(index as i32).unwrap();
            for &Text(text, x, y, font) in texts.iter() {
                let font = match font {
                    Font::Words => words,
                    Font::Notes => notes,
                };
                page.objects_mut()
                    .create_text_object(
                        PdfPoints::new(x),
                        PdfPoints::new(y),
                        text,
                        font,
                        PdfPoints::new(20.0),
                    )
                    .unwrap();
            }
        }
        let written = folder.join("written.pdf");
        document.save_to_file(&written).unwrap();
        written
    }

    /// The text of these characters.
    fn text_of(page: &PageChars) -> String {
        page.chars.iter().map(|c| c.text).collect()
    }

    #[test]
    fn the_characters_of_a_page_are_read_with_their_size_box_and_font() {
        let reader = reader();
        let folder = folder();
        let file = written(
            &reader,
            folder.path(),
            &[&[
                Text("Ab", 100.0, 700.0, Font::Words),
                Text("Cd", 400.0, 700.0, Font::Words),
                Text("Ef", 100.0, 600.0, Font::Words),
            ]],
        );
        let (_, page) = reader.first_page_of_music(&file).unwrap();
        assert_eq!((page.width.round(), page.height.round()), (595.0, 842.0));
        // Without the space and line breaks PDFium adds between them.
        assert_eq!(text_of(&page), "AbCdEf");
        let a = &page.chars[0];
        assert_eq!(a.font.as_deref(), Some("Helvetica"));
        assert!((a.size - 20.0).abs() < 0.1, "{a:?}");
        assert!((a.left - 100.0).abs() < 1.0, "{a:?}");
        assert!(a.bottom <= 700.0 && a.bottom > 690.0, "{a:?}");
        assert!(a.top > 712.0 && a.top < 725.0, "{a:?}");
        assert!(
            a.right > a.left + 10.0 && a.right < page.chars[1].right,
            "{a:?}"
        );
        let e = &page.chars[4];
        assert!((e.left - 100.0).abs() < 1.0 && e.top < 625.0, "{e:?}");
    }

    #[test]
    fn cover_pages_without_music_are_skipped() {
        let reader = reader();
        let cover = Text("Made Up Title", 100.0, 500.0, Font::Words);
        let music = Text("q e q h w", 100.0, 500.0, Font::Notes);
        let folder = folder();
        let file = written(&reader, folder.path(), &[&[cover], &[], &[music]]);
        let (number, page) = reader.first_page_of_music(&file).unwrap();
        assert_eq!(number.number(), 3);
        assert_eq!(text_of(&page), "q e q h w");
    }

    #[test]
    fn page_1_is_read_when_none_of_the_first_three_holds_music() {
        let reader = reader();
        let words = Text("Made Up Title", 100.0, 500.0, Font::Words);
        let music = Text("q e q h w", 100.0, 500.0, Font::Notes);
        let folder = folder();
        let file = written(&reader, folder.path(), &[&[words], &[], &[], &[music]]);
        let (number, page) = reader.first_page_of_music(&file).unwrap();
        assert_eq!(number, Page::FIRST);
        assert_eq!(text_of(&page), "Made Up Title");
    }

    #[test]
    fn a_pdf_without_text_has_no_characters() {
        let reader = reader();
        let folder = folder();
        let file = sample(&reader, folder.path(), 2);
        let (_, page) = reader.first_page_of_music(&file).unwrap();
        assert_eq!(page.chars, []);
        let error = reader
            .first_page_of_music(&folder.path().join("gone.pdf"))
            .unwrap_err();
        assert!(matches!(error, PdfError::Unreadable(_)), "{error:?}");
    }

    #[test]
    fn a_pdf_without_pages_is_unreadable() {
        let reader = reader();
        let folder = folder();
        let file = sample(&reader, folder.path(), 0);
        let reason = PdfError::Unreadable("it has no page".to_owned());
        assert_eq!(reader.first_page_of_music(&file), Err(reason.clone()));
        assert_eq!(reader.page_sizes(&file), Err(reason));
    }

    #[test]
    fn one_reader_serves_every_thread() {
        fn shareable<T: Send + Sync>() {}
        shareable::<PdfiumReader>();
    }
}
