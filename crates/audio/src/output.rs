//! Opens the default audio output with cpal.
//!
//! Hardware glue only, kept as thin as possible: everything it calls is
//! tested elsewhere, and this file is excluded from coverage.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
// `Sample` brings `T::from_sample` into scope.
use cpal::{Device, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig};
use thiserror::Error;

use crate::player::AudioPlayer;
use crate::renderer::Renderer;

/// Why the audio output could not be opened.
#[derive(Debug, Error)]
pub enum AudioError {
    #[error("no audio output device found")]
    NoDevice,
    #[error("unsupported sample format: {0}")]
    UnsupportedFormat(SampleFormat),
    #[error("audio output error: {0}")]
    Device(#[from] cpal::Error),
}

/// Opens the system's default output and returns a player that plays on it.
pub fn open_default_output() -> Result<AudioPlayer, AudioError> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or(AudioError::NoDevice)?;
    let supported = device.default_output_config()?;
    let format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let (mut player, renderer) = AudioPlayer::new(config.sample_rate);
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, config, renderer),
        SampleFormat::I16 => build::<i16>(&device, config, renderer),
        SampleFormat::U16 => build::<u16>(&device, config, renderer),
        SampleFormat::I32 => build::<i32>(&device, config, renderer),
        other => return Err(AudioError::UnsupportedFormat(other)),
    }?;
    stream.play()?;
    player.keep_alive(stream);
    Ok(player)
}

fn build<T>(device: &Device, config: StreamConfig, mut renderer: Renderer) -> Result<Stream, AudioError>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = usize::from(config.channels);
    let mut scratch: Vec<f32> = Vec::new();
    let stream = device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            // Grows only when the device asks for a bigger buffer than before.
            scratch.resize(data.len(), 0.0);
            renderer.render(&mut scratch, channels);
            for (out, &sample) in data.iter_mut().zip(&scratch) {
                *out = T::from_sample(sample);
            }
        },
        |error| eprintln!("audio stream error: {error}"),
        None,
    )?;
    Ok(stream)
}
