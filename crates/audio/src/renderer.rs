//! Fills audio buffers with metronome clicks. Runs on the audio thread.

use std::sync::mpsc::Receiver;

use myguitar_core::metronome::{Click, Sequencer};

use crate::click::ClickVoice;
use crate::player::{Command, SharedBeat};

/// Most clicks expected in one buffer; reserved up front so the audio
/// thread does not allocate.
const CLICKS_PER_BUFFER: usize = 64;

/// Turns commands into sound, one buffer at a time.
pub struct Renderer {
    sample_rate: u32,
    commands: Receiver<Command>,
    beat: SharedBeat,
    sequencer: Option<Sequencer>,
    voice: ClickVoice,
    gain: f32,
    clicks: Vec<(usize, Click)>,
}

impl Renderer {
    pub(crate) fn new(sample_rate: u32, commands: Receiver<Command>, beat: SharedBeat) -> Self {
        Self {
            sample_rate,
            commands,
            beat,
            sequencer: None,
            voice: ClickVoice::new(sample_rate),
            gain: 0.0,
            clicks: Vec::with_capacity(CLICKS_PER_BUFFER),
        }
    }

    /// Fills `out`, an interleaved buffer of `channels` channels, with the
    /// same signal on every channel.
    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        if channels == 0 {
            return;
        }
        self.handle_commands();
        let frames = out.len() / channels;
        self.clicks.clear();
        if let Some(sequencer) = &mut self.sequencer {
            let clicks = &mut self.clicks;
            sequencer.advance(frames, |offset, click| clicks.push((offset, click)));
        }
        let mut pending = self.clicks.iter().peekable();
        let mut frames_out = out.chunks_exact_mut(channels);
        for (index, frame) in frames_out.by_ref().enumerate() {
            while let Some((_, click)) = pending.next_if(|(offset, _)| *offset == index) {
                self.voice.trigger(click.kind);
                self.beat.set(click.beat);
            }
            frame.fill(self.voice.next_sample() * self.gain);
        }
        frames_out.into_remainder().fill(0.0);
    }

    fn handle_commands(&mut self) {
        while let Ok(command) = self.commands.try_recv() {
            match command {
                Command::Start(settings) => {
                    self.sequencer = Some(Sequencer::new(self.sample_rate, &settings));
                    self.gain = settings.volume.gain();
                }
                Command::Stop => {
                    self.sequencer = None;
                    self.voice = ClickVoice::new(self.sample_rate);
                    self.beat.clear();
                }
                Command::Update(settings) => {
                    if let Some(sequencer) = &mut self.sequencer {
                        sequencer.update(&settings);
                    }
                    self.gain = settings.volume.gain();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use myguitar_core::metronome::{Player, Settings, Tempo, Volume};

    use super::*;
    use crate::player::AudioPlayer;

    const RATE: u32 = 8000;

    /// Frames in `ms` milliseconds.
    const fn ms(ms: usize) -> usize {
        ms * RATE as usize / 1000
    }

    fn settings(bpm: u16) -> Settings {
        Settings {
            tempo: Tempo::new(bpm).unwrap(),
            volume: Volume::MAX,
            ..Settings::default()
        }
    }

    /// Renders `frames` mono frames in blocks of 100.
    fn render(renderer: &mut Renderer, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames];
        for block in out.chunks_mut(100) {
            renderer.render(block, 1);
        }
        out
    }

    fn is_silent(samples: &[f32]) -> bool {
        samples.iter().all(|&s| s == 0.0)
    }

    #[test]
    fn is_silent_until_started() {
        let (_player, mut renderer) = AudioPlayer::new(RATE);
        assert!(is_silent(&render(&mut renderer, ms(2000))));
    }

    #[test]
    fn clicks_on_every_beat_once_started() {
        let (mut player, mut renderer) = AudioPlayer::new(RATE);
        player.start(&settings(60));
        let out = render(&mut renderer, ms(2100));
        assert!(!is_silent(&out[..ms(20)]));
        assert!(is_silent(&out[ms(20)..ms(1000)]));
        assert!(!is_silent(&out[ms(1000)..ms(1020)]));
        assert!(is_silent(&out[ms(1020)..ms(2000)]));
    }

    #[test]
    fn reports_the_beat_being_played_and_clears_it_on_stop() {
        let (mut player, mut renderer) = AudioPlayer::new(RATE);
        player.start(&settings(60));
        render(&mut renderer, ms(100));
        assert_eq!(player.current_beat(), Some(0));
        render(&mut renderer, ms(1000));
        assert_eq!(player.current_beat(), Some(1));
        player.stop();
        render(&mut renderer, ms(100));
        assert_eq!(player.current_beat(), None);
    }

    #[test]
    fn stays_silent_after_stop() {
        let (mut player, mut renderer) = AudioPlayer::new(RATE);
        player.start(&settings(60));
        render(&mut renderer, ms(100));
        player.stop();
        assert!(is_silent(&render(&mut renderer, ms(3000))));
    }

    #[test]
    fn restarting_begins_a_new_bar() {
        let (mut player, mut renderer) = AudioPlayer::new(RATE);
        player.start(&settings(60));
        render(&mut renderer, ms(1500));
        player.stop();
        player.start(&settings(60));
        render(&mut renderer, ms(100));
        assert_eq!(player.current_beat(), Some(0));
    }

    #[test]
    fn updates_reach_the_sequencer() {
        let (mut player, mut renderer) = AudioPlayer::new(RATE);
        player.start(&settings(60));
        render(&mut renderer, ms(100));
        player.update(&settings(120));
        let out = render(&mut renderer, ms(1600));
        assert!(
            !is_silent(&out[ms(1400)..ms(1420)]),
            "second beat at 120 BPM"
        );
    }

    #[test]
    fn volume_applies_immediately() {
        let (mut player, mut renderer) = AudioPlayer::new(RATE);
        player.start(&settings(60));
        render(&mut renderer, ms(100));
        player.update(&Settings {
            volume: Volume::new(0).unwrap(),
            ..settings(60)
        });
        assert!(is_silent(&render(&mut renderer, ms(2000))));
    }

    #[test]
    fn writes_the_same_signal_on_every_channel() {
        let (mut player, mut renderer) = AudioPlayer::new(RATE);
        player.start(&settings(60));
        let mut out = vec![0.0; 40];
        renderer.render(&mut out, 2);
        assert!(out.chunks(2).all(|frame| frame[0] == frame[1]));
        assert!(!is_silent(&out));
    }

    #[test]
    fn tolerates_odd_buffers() {
        let (mut player, mut renderer) = AudioPlayer::new(RATE);
        player.start(&settings(60));
        let mut out = vec![1.0; 5];
        renderer.render(&mut out, 0);
        renderer.render(&mut out, 2);
        assert_eq!(out[4], 0.0, "incomplete trailing frame is silenced");
    }
}
