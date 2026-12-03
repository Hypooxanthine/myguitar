//! myguitar sound output.
//!
//! [`AudioPlayer`] implements the core [`Player`](myguitar_core::metronome::Player)
//! port: it sends commands to a renderer running on the audio thread, which
//! schedules clicks with the core sequencer and synthesizes them.

mod click;
mod output;
mod player;
mod renderer;

pub use output::{AudioError, open_default_output};
pub use player::AudioPlayer;
