//! The viewer: which Score is open and which of its pages is shown.
//!
//! Its PDF is read through the [`Pdf`] port, implemented outside `core`.

mod link;
mod page;
mod pdf;
mod place;
mod settings;
mod size;
mod spread;
mod spread_time;
mod state;
mod zoom;

#[cfg(any(test, feature = "test-support"))]
pub mod testing;

pub use link::{Area, Destination, EmptyArea, Link};
pub use page::{InvalidPage, InvalidRegion, InvalidSize, Page, Region, Size};
pub use pdf::{Image, NullPdf, Pdf, PdfError};
pub use place::{InvalidPlace, Place};
pub use settings::{Scrolling, Settings};
pub use size::{InvalidPageCount, InvalidPageSize, PageSize, PageSizes};
pub use spread::{InvalidPagesPerSpread, PagesPerSpread, Spreads};
pub use spread_time::{InvalidSpreadTime, SpreadTime};
pub use state::{Contents, OpenScore, Viewer};
pub use zoom::{InvalidZoom, Zoom};
