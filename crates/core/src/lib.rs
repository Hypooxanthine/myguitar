//! myguitar domain logic, independent of audio and UI.
//!
//! Each tool is a module. Side effects (sound, storage, window) go through
//! traits defined here and implemented by the other crates.

pub mod annotation;
pub mod history;
pub mod library;
pub mod metronome;
pub mod saved;
pub mod viewer;
