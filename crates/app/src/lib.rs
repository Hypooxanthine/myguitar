//! myguitar desktop application: the state behind the web UI, and its saving.
//!
//! The UI (in `ui/`) only sends user gestures as [`Action`]s and shows the
//! returned [`View`]; every rule lives in `myguitar-core`.

mod backend;
mod storage;

pub use backend::{APP_NAME, Action, Backend, Layout, MetronomeView, ToolId, View, window_title};
pub use storage::Saved;
