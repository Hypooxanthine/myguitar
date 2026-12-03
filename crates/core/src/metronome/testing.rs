//! Test doubles, available with the `test-support` feature.

use std::cell::Cell;

use super::{Player, Settings};

/// A call received by a [`RecordingPlayer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerCall {
    Start(Settings),
    Stop,
    Update(Settings),
}

/// A player that records its calls and reports a beat set by the test.
#[derive(Debug, Default)]
pub struct RecordingPlayer {
    pub calls: Vec<PlayerCall>,
    beat: Cell<Option<u8>>,
}

impl RecordingPlayer {
    pub fn set_beat(&self, beat: Option<u8>) {
        self.beat.set(beat);
    }
}

impl Player for RecordingPlayer {
    fn start(&mut self, settings: &Settings) {
        self.calls.push(PlayerCall::Start(*settings));
    }

    fn stop(&mut self) {
        self.calls.push(PlayerCall::Stop);
    }

    fn update(&mut self, settings: &Settings) {
        self.calls.push(PlayerCall::Update(*settings));
    }

    fn current_beat(&self) -> Option<u8> {
        self.beat.get()
    }
}
