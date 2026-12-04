//! The viewer: which Score is open and which of its pages is shown.
//!
//! Its PDF is read through the [`Pdf`] port, implemented outside `core`.

mod page;
mod pdf;
mod state;

pub use page::{InvalidPage, InvalidSize, Page, Size};
pub use pdf::{Image, Pdf, PdfError};
pub use state::{Contents, OpenScore, Viewer};
