//! Low-latency audio output for PATINGOG.

use std::error::Error;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig};
use patingog_core::{AudioBuffer, KeyAction, RenderError, SwitchProfile, render_key_sound};

const VOICE_COUNT: usize = 8;

/// Audio output initialization or playback failure.
#[derive(Debug)]
pub struct AudioOutputError(String);

impl fmt::Display for AudioOutputError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for AudioOutputError {}

impl From<RenderError> for AudioOutputError {
    fn from(error: RenderError) -> Self {
        Self(error.to_string())
    }
}

struct Voice {
    // Zero means idle; upper bits encode cursor + 1 and bit zero selects release.
    state: AtomicUsize,
}

struct VoiceBank {
    press: Arc<[f32]>,
    release: Arc<[f32]>,
    voices: [Voice; VOICE_COUNT],
    next_voice: AtomicUsize,
}

impl VoiceBank {
    fn new(press: &AudioBuffer, release: &AudioBuffer) -> Self {
        Self {
            press: Arc::from(press.samples()),
            release: Arc::from(release.samples()),
            voices: std::array::from_fn(|_| Voice {
                state: AtomicUsize::new(0),
            }),
            next_voice: AtomicUsize::new(0),
        }
    }

    fn trigger(&self, action: KeyAction) {
        let index = self.next_voice.fetch_add(1, Ordering::Relaxed) % VOICE_COUNT;
        let action_bit = usize::from(action == KeyAction::Release);
        self.voices[index]
            .state
            .store(2 | action_bit, Ordering::Release);
    }
}

/// Persistent system audio output with a small lock-free sound voice pool.
///
/// Construct this once and call trigger for key press/release events. The audio
/// callback performs no allocation, locking, file I/O, or blocking.
pub struct AudioOutput {
    _stream: Stream,
    voices: Arc<VoiceBank>,
    stream_error: Arc<AtomicBool>,
}

impl AudioOutput {
    /// Opens the default output device and prepares both sounds for a profile.
    pub fn new(profile: SwitchProfile) -> Result<Self, AudioOutputError> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or_else(|| {
            AudioOutputError("no default audio output device is available".into())
        })?;
        let supported = device.default_output_config().map_err(|error| {
            AudioOutputError(format!("cannot read audio device configuration: {error}"))
        })?;
        let config: StreamConfig = supported.clone().into();
        let sample_rate = config.sample_rate.0;
        let press = render_key_sound(profile, KeyAction::Press, sample_rate)?;
        let release = render_key_sound(profile, KeyAction::Release, sample_rate)?;
        let voices = Arc::new(VoiceBank::new(&press, &release));
        let stream_error = Arc::new(AtomicBool::new(false));
        let channels = usize::from(config.channels).max(1);
        let stream = match supported.sample_format() {
            SampleFormat::F32 => build_stream::<f32>(
                &device,
                &config,
                channels,
                Arc::clone(&voices),
                Arc::clone(&stream_error),
            )?,
            SampleFormat::I16 => build_stream::<i16>(
                &device,
                &config,
                channels,
                Arc::clone(&voices),
                Arc::clone(&stream_error),
            )?,
            SampleFormat::U16 => build_stream::<u16>(
                &device,
                &config,
                channels,
                Arc::clone(&voices),
                Arc::clone(&stream_error),
            )?,
            format => {
                return Err(AudioOutputError(format!(
                    "unsupported audio sample format: {format:?}"
                )));
            }
        };
        stream
            .play()
            .map_err(|error| AudioOutputError(format!("cannot start audio output: {error}")))?;

        Ok(Self {
            _stream: stream,
            voices,
            stream_error,
        })
    }

    /// Schedules a press or release sound without waiting for playback.
    pub fn trigger(&self, action: KeyAction) -> Result<(), AudioOutputError> {
        if self.stream_error.load(Ordering::Acquire) {
            return Err(AudioOutputError(
                "audio output stream reported an error".into(),
            ));
        }
        self.voices.trigger(action);
        Ok(())
    }
}

fn build_stream<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    channels: usize,
    voices: Arc<VoiceBank>,
    stream_error: Arc<AtomicBool>,
) -> Result<Stream, AudioOutputError>
where
    T: SizedSample + FromSample<f32>,
{
    device
        .build_output_stream(
            config,
            move |output: &mut [T], _| write_output(output, channels, &voices),
            move |_| stream_error.store(true, Ordering::Release),
            None,
        )
        .map_err(|error| AudioOutputError(format!("cannot build audio output stream: {error}")))
}

fn write_output<T>(output: &mut [T], channels: usize, voices: &VoiceBank)
where
    T: Sample + FromSample<f32>,
{
    for frame in output.chunks_mut(channels) {
        let mut mixed = 0.0_f32;
        for voice in &voices.voices {
            let state = voice.state.load(Ordering::Acquire);
            if state == 0 {
                continue;
            }

            let action_bit = state & 1;
            let sample_index = (state >> 1) - 1;
            let samples = if action_bit == 1 {
                &voices.release
            } else {
                &voices.press
            };
            if let Some(sample) = samples.get(sample_index) {
                mixed += sample;
                let next_state = if sample_index + 1 == samples.len() {
                    0
                } else {
                    ((sample_index + 2) << 1) | action_bit
                };
                let _ = voice.state.compare_exchange(
                    state,
                    next_state,
                    Ordering::AcqRel,
                    Ordering::Relaxed,
                );
            } else {
                let _ = voice
                    .state
                    .compare_exchange(state, 0, Ordering::AcqRel, Ordering::Relaxed);
            }
        }

        let sample = T::from_sample(mixed.clamp(-1.0, 1.0));
        for channel in frame {
            *channel = sample;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{VOICE_COUNT, VoiceBank};
    use patingog_core::{KeyAction, SwitchProfile, render_key_sound};

    #[test]
    fn triggers_use_the_fixed_voice_pool() {
        let press = render_key_sound(SwitchProfile::Clicky, KeyAction::Press, 44_100);
        let release = render_key_sound(SwitchProfile::Clicky, KeyAction::Release, 44_100);
        assert!(press.is_ok());
        assert!(release.is_ok());
        if let (Ok(press), Ok(release)) = (press, release) {
            let bank = VoiceBank::new(&press, &release);
            for _ in 0..VOICE_COUNT {
                bank.trigger(KeyAction::Press);
            }
            assert!(
                bank.voices
                    .iter()
                    .all(|voice| voice.state.load(std::sync::atomic::Ordering::Acquire) == 2)
            );
            bank.trigger(KeyAction::Release);
            assert_eq!(
                bank.voices[0]
                    .state
                    .load(std::sync::atomic::Ordering::Acquire),
                3
            );
        }
    }
}
