//! myguitar desktop application: an app shell and one view per tool.
//!
//! Views only translate user input into calls on the core and show its
//! state; every rule lives in `myguitar-core`.

mod app;
mod metronome_view;

pub use app::{APP_NAME, Layout, MyGuitarApp, ToolId, load_layout, load_settings, window_title};
