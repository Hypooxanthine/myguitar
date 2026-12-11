//! myguitar desktop application: the state behind the web UI, and its saving.
//!
//! The UI (in `ui/`) only sends user gestures as [`Action`]s and shows the
//! returned [`View`]; every rule lives in `myguitar-core`.

mod annotations;
mod backend;
mod disk;
mod library;
mod pages;
mod storage;
mod viewer;
mod window;

pub use backend::{
    APP_NAME, Action, ActionError, Backend, Layout, LibrarySetup, MetronomeView, ToolId, View,
    window_title,
};
pub use disk::DiskFiles;
pub use library::{Desktop, LibraryAction, LibraryView};
pub use pages::serve_page;
pub use storage::Saved;
pub use window::{Change, Frame, Placement, Seen, Tracker};
