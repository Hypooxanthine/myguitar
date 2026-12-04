//! The viewer: which Score is open and which of its pages is shown.
//!
//! Its PDF is read through the [`Pdf`] port, implemented outside `core`.

mod page;
mod pdf;
mod state;
mod zoom;

#[cfg(any(test, feature = "test-support"))]
pub mod testing;

pub use page::{InvalidPage, InvalidSize, Page, Size};
pub use pdf::{Image, NullPdf, Pdf, PdfError};
pub use state::{Contents, OpenScore, Viewer};
pub use zoom::{InvalidZoom, Zoom};
