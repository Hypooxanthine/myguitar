//! The metronome: settings, tap tempo, click scheduling and driving a [`Player`].

mod controller;
mod player;
mod sequencer;
mod settings;
mod tap;

#[cfg(any(test, feature = "test-support"))]
pub mod testing;

pub use controller::Metronome;
pub use player::{NullPlayer, Player};
pub use sequencer::{Click, ClickKind, Sequencer};
pub use settings::{BeatUnit, InvalidSetting, Settings, Subdivision, Tempo, TimeSignature, Volume};
pub use tap::TapTempo;
