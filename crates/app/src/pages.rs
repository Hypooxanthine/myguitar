//! Serves the pages of Scores to the UI as PNG images, through the
//! `score://` protocol: `score://localhost/<id>/<page>?width=<px>&height=<px>`
//! (`http://score.localhost/...` in the WebView on Windows). See ADR 0005.

use std::path::PathBuf;

use myguitar_core::library::ScoreId;
use myguitar_core::viewer::{Image, Page, Pdf, PdfError, Size};
use tauri::http::{Response, StatusCode, Uri, header};

/// A page asked for by the UI, with every value validated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PageRequest {
    id: ScoreId,
    page: Page,
    size: Size,
}

impl PageRequest {
    /// Reads `/<id>/<page>?width=<px>&height=<px>`; `None` if anything
    /// else is there.
    fn parse(uri: &Uri) -> Option<Self> {
        let mut path = uri.path().strip_prefix('/')?.split('/');
        let id = ScoreId(path.next()?.parse().ok()?);
        let page = Page::new(path.next()?.parse().ok()?).ok()?;
        if path.next().is_some() {
            return None;
        }
        let (mut width, mut height) = (None, None);
        for pair in uri.query()?.split('&') {
            let (key, value) = pair.split_once('=')?;
            let slot = match key {
                "width" => &mut width,
                "height" => &mut height,
                _ => return None,
            };
            if slot.replace(value.parse().ok()?).is_some() {
                return None;
            }
        }
        let size = Size::new(width?, height?).ok()?;
        Some(Self { id, page, size })
    }
}

/// Answers a request for a page. `find` gives the PDF of a Score of the
/// Library; it is the only part that needs the backend, so that rendering
/// runs without holding it.
pub fn serve_page(
    uri: &Uri,
    find: impl FnOnce(ScoreId) -> Option<PathBuf>,
    pdf: &dyn Pdf,
) -> Response<Vec<u8>> {
    let Some(request) = PageRequest::parse(uri) else {
        return failure(
            StatusCode::BAD_REQUEST,
            "expected /<id>/<page>?width=<px>&height=<px>",
        );
    };
    let Some(file) = find(request.id) else {
        return failure(StatusCode::NOT_FOUND, "no such score");
    };
    match pdf.render(&file, request.page, request.size) {
        Ok(image) => match encode(&image) {
            Ok(png) => response(StatusCode::OK, "image/png", png),
            Err(error) => failure(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
        },
        Err(error @ PdfError::NoSuchPage(_)) => failure(StatusCode::NOT_FOUND, &error.to_string()),
        Err(error @ PdfError::Unreadable(_)) => {
            failure(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string())
        }
    }
}

fn encode(image: &Image) -> Result<Vec<u8>, png::EncodingError> {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    // Speed over size: the image never leaves the computer.
    encoder.set_compression(png::Compression::Fast);
    encoder.write_header()?.write_image_data(&image.rgba)?;
    Ok(png)
}

fn failure(status: StatusCode, reason: &str) -> Response<Vec<u8>> {
    response(
        status,
        "text/plain; charset=utf-8",
        reason.as_bytes().to_vec(),
    )
}

fn response(status: StatusCode, content_type: &str, body: Vec<u8>) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type)
        // A Reimport changes a page behind the same address.
        .header(header::CACHE_CONTROL, "no-store")
        .body(body)
        .expect("valid status and headers")
}

#[cfg(test)]
mod tests {
    use myguitar_core::viewer::testing::FakePdf;

    use super::*;

    /// Layla (id 1) has 3 pages; Blackbird (id 2) is damaged.
    fn pdf() -> FakePdf {
        let pdf = FakePdf::default();
        pdf.set_pages("Library/1.pdf", 3);
        pdf.set_unreadable("Library/2.pdf", "damaged");
        pdf
    }

    fn find(id: ScoreId) -> Option<PathBuf> {
        (id.0 <= 2).then(|| PathBuf::from(format!("Library/{}.pdf", id.0)))
    }

    fn get(uri: &str) -> Response<Vec<u8>> {
        serve_page(&uri.parse().unwrap(), find, &pdf())
    }

    #[test]
    fn a_page_is_served_as_a_png_of_the_asked_size() {
        let response = get("http://score.localhost/1/3?width=40&height=60");
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["content-type"], "image/png");
        assert_eq!(response.headers()["cache-control"], "no-store");
        let decoder = png::Decoder::new(std::io::Cursor::new(response.body()));
        let info = decoder.read_info().unwrap().info().clone();
        assert_eq!((info.width, info.height), (40, 60));
        assert_eq!(info.color_type, png::ColorType::Rgba);
    }

    fn failure_of(uri: &str) -> (StatusCode, String) {
        let response = get(uri);
        assert_eq!(
            response.headers()["content-type"],
            "text/plain; charset=utf-8"
        );
        let reason = String::from_utf8(response.body().clone()).unwrap();
        (response.status(), reason)
    }

    #[test]
    fn a_malformed_request_is_refused() {
        for uri in [
            "http://score.localhost/1/3",
            "http://score.localhost/1/3?width=40",
            "http://score.localhost/1/3?width=40&height=60&depth=2",
            "http://score.localhost/1/3?width=40&width=50&height=60",
            "http://score.localhost/1/3?width=40&height",
            "http://score.localhost/1/3?width=-4&height=60",
            "http://score.localhost/1/3?width=0&height=60",
            "http://score.localhost/1/3?width=4097&height=60",
            "http://score.localhost/1/0?width=40&height=60",
            "http://score.localhost/x/3?width=40&height=60",
            "http://score.localhost/1?width=40&height=60",
            "http://score.localhost/1/3/4?width=40&height=60",
            "http://score.localhost/../1/3?width=40&height=60",
        ] {
            assert_eq!(failure_of(uri).0, StatusCode::BAD_REQUEST, "{uri}");
        }
    }

    #[test]
    fn an_unknown_score_or_page_is_not_found() {
        assert_eq!(
            failure_of("http://score.localhost/9/1?width=40&height=60"),
            (StatusCode::NOT_FOUND, "no such score".to_owned())
        );
        assert_eq!(
            failure_of("http://score.localhost/1/4?width=40&height=60"),
            (StatusCode::NOT_FOUND, "there is no page 4".to_owned())
        );
    }

    #[test]
    fn an_unreadable_pdf_is_a_server_error() {
        assert_eq!(
            failure_of("http://score.localhost/2/1?width=40&height=60"),
            (StatusCode::INTERNAL_SERVER_ERROR, "damaged".to_owned())
        );
    }
}
