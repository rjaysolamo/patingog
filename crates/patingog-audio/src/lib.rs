//! Low-latency audio output for PATINGOG.

pub mod sample;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use anyhow::{Context, Result, bail, ensure};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig};
use patingog_core::{
    AudioBuffer, KeyAction, SoundDesign, SwitchProfile, render_key_sound_with_design,
};

const VOICE_COUNT: usize = 8;
const OUTPUT_CEILING: f32 = 0.5;
const GAIN_SMOOTHING: f32 = 0.02;

/// Maximum in-app volume. This is a digital output limit, not an SPL guarantee.
pub const MAX_VOLUME: u8 = 40;

/// Conservative volume selected for a new installation.
pub const DEFAULT_VOLUME: u8 = 20;

struct Voice {
    // Zero means idle; upper bits encode cursor and profile, and bit zero selects release.
    state: AtomicUsize,
}

struct VoiceBank {
    press: Vec<Arc<[f32]>>,
    release: Vec<Arc<[f32]>>,
    active_profile: AtomicUsize,
    voices: [Voice; VOICE_COUNT],
    next_voice: AtomicUsize,
    volume: AtomicUsize,
    muted: AtomicBool,
    trigger_count: AtomicUsize,
    dropped_trigger_count: AtomicUsize,
    callback_count: AtomicUsize,
    rendered_frames: AtomicUsize,
}

impl VoiceBank {
    fn new(profiles: &[(AudioBuffer, AudioBuffer)], active_profile: SwitchProfile) -> Self {
        let press = profiles
            .iter()
            .map(|(press, _)| Arc::from(press.samples()))
            .collect();
        let release = profiles
            .iter()
            .map(|(_, release)| Arc::from(release.samples()))
            .collect();
        Self::from_samples(press, release, active_profile)
    }

    fn with_sample_overrides(
        samples: &[(AudioBuffer, AudioBuffer)],
        active_profile: SwitchProfile,
        sample_rate: u32,
    ) -> Result<Self> {
        ensure!(
            samples.len() == SwitchProfile::ALL.len(),
            "sample overrides must provide press and release audio for every switch profile"
        );
        for (index, (press, release)) in samples.iter().enumerate() {
            ensure!(
                !press.is_empty() && !release.is_empty(),
                "sample override for {:?} contains empty audio",
                SwitchProfile::ALL[index]
            );
            ensure!(
                press.sample_rate() == sample_rate && release.sample_rate() == sample_rate,
                "sample override for {:?} must use the output sample rate ({sample_rate} Hz)",
                SwitchProfile::ALL[index]
            );
            ensure!(
                press
                    .samples()
                    .iter()
                    .chain(release.samples())
                    .all(|sample| sample.is_finite() && (-1.0..=1.0).contains(sample)),
                "sample override for {:?} contains invalid audio values",
                SwitchProfile::ALL[index]
            );
        }
        let press = samples
            .iter()
            .map(|(press, _)| Arc::from(press.samples()))
            .collect();
        let release = samples
            .iter()
            .map(|(_, release)| Arc::from(release.samples()))
            .collect();
        Ok(Self::from_samples(press, release, active_profile))
    }

    fn from_samples(
        press: Vec<Arc<[f32]>>,
        release: Vec<Arc<[f32]>>,
        active_profile: SwitchProfile,
    ) -> Self {
        Self {
            press,
            release,
            active_profile: AtomicUsize::new(active_profile.index()),
            voices: std::array::from_fn(|_| Voice {
                state: AtomicUsize::new(0),
            }),
            next_voice: AtomicUsize::new(0),
            volume: AtomicUsize::new(usize::from(DEFAULT_VOLUME)),
            muted: AtomicBool::new(false),
            trigger_count: AtomicUsize::new(0),
            dropped_trigger_count: AtomicUsize::new(0),
            callback_count: AtomicUsize::new(0),
            rendered_frames: AtomicUsize::new(0),
        }
    }

    fn trigger(&self, action: KeyAction) {
        let index = self.next_voice.fetch_add(1, Ordering::Relaxed) % VOICE_COUNT;
        let action_bit = usize::from(action == KeyAction::Release);
        let profile = self.active_profile.load(Ordering::Acquire);
        let voice = &self.voices[index];
        if voice.state.load(Ordering::Acquire) != 0 {
            self.dropped_trigger_count.fetch_add(1, Ordering::Relaxed);
        }
        self.trigger_count.fetch_add(1, Ordering::Relaxed);
        voice
            .state
            .store((1 << 6) | (profile << 1) | action_bit, Ordering::Release);
    }
}

/// Returns the available audio output device names.
pub fn output_devices() -> Result<Vec<String>> {
    let host = cpal::default_host();
    let mut names = host
        .output_devices()
        .context("cannot enumerate audio output devices")?
        .map(|device| device.to_string())
        .collect::<Vec<_>>();
    names.sort();
    names.dedup();
    Ok(names)
}

fn render_profiles(
    sample_rate: u32,
    sound_design: SoundDesign,
) -> Result<Vec<(AudioBuffer, AudioBuffer)>> {
    let mut profiles = Vec::with_capacity(SwitchProfile::ALL.len());
    for profile in SwitchProfile::ALL {
        let press =
            render_key_sound_with_design(profile, KeyAction::Press, sample_rate, sound_design)
                .with_context(|| {
                    format!("failed to render {profile:?} designed key press sound")
                })?;
        let release =
            render_key_sound_with_design(profile, KeyAction::Release, sample_rate, sound_design)
                .with_context(|| {
                    format!("failed to render {profile:?} designed key release sound")
                })?;
        profiles.push((press, release));
    }
    Ok(profiles)
}

/// A local snapshot of lock-free audio runtime counters.
///
/// Counters do not contain input identities or event history. `dropped_triggers`
/// counts voice-pool overwrites, not operating-system or input-queue drops.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AudioDiagnostics {
    /// Number of accepted calls to the audio trigger method.
    pub trigger_count: usize,
    /// Number of triggers that replaced a voice which was still active.
    pub dropped_triggers: usize,
    /// Number of audio callback invocations observed by the stream.
    pub callback_count: usize,
    /// Total output frames rendered by the callback.
    pub rendered_frames: usize,
    /// Whether CPAL has reported a stream error.
    pub stream_error: bool,
}

/// A press/release override for one built-in switch profile.
#[derive(Clone, Debug, PartialEq)]
pub struct ProfileSampleOverride {
    profile: SwitchProfile,
    press: AudioBuffer,
    release: AudioBuffer,
}

impl ProfileSampleOverride {
    /// Creates a profile-scoped override from decoded press and release samples.
    #[must_use]
    pub fn new(profile: SwitchProfile, press: AudioBuffer, release: AudioBuffer) -> Self {
        Self {
            profile,
            press,
            release,
        }
    }

    /// Returns the profile whose synthesized samples will be replaced.
    #[must_use]
    pub const fn profile(&self) -> SwitchProfile {
        self.profile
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
    selected_device: Option<String>,
    sound_design: SoundDesign,
    sample_overrides: Option<Arc<[(AudioBuffer, AudioBuffer)]>>,
    profile_sample_override: Option<Arc<ProfileSampleOverride>>,
}

impl AudioOutput {
    /// Opens the default output device and prepares both sounds for a profile.
    pub fn new(profile: SwitchProfile) -> Result<Self> {
        Self::new_for_device(profile, None)
    }

    /// Opens a named output device, or the system default when no name is selected.
    pub fn new_for_device(profile: SwitchProfile, device_name: Option<&str>) -> Result<Self> {
        Self::new_for_device_with_design(profile, device_name, SoundDesign::default())
    }

    /// Opens an output device and pre-renders every profile with bounded sound design.
    pub fn new_for_device_with_design(
        profile: SwitchProfile,
        device_name: Option<&str>,
        sound_design: SoundDesign,
    ) -> Result<Self> {
        Self::new_for_device_internal(profile, device_name, sound_design, None, None)
    }

    /// Opens an output device using preloaded press/release sample pairs for every profile.
    ///
    /// Samples must already be decoded at the device's output sample rate. This method
    /// copies them into shared playback storage before the stream starts; no decoding,
    /// allocation, or file access occurs in the audio callback.
    pub fn new_for_device_with_samples(
        profile: SwitchProfile,
        device_name: Option<&str>,
        sound_design: SoundDesign,
        samples: &[(AudioBuffer, AudioBuffer)],
    ) -> Result<Self> {
        Self::new_for_device_internal(profile, device_name, sound_design, Some(samples), None)
    }

    /// Opens an output device with a preloaded sample override for one profile.
    ///
    /// Other profiles retain their synthesized press/release sounds. Samples must
    /// already be decoded at the device sample rate before the stream is created.
    pub fn new_for_device_with_profile_sample(
        profile: SwitchProfile,
        device_name: Option<&str>,
        sound_design: SoundDesign,
        sample_override: ProfileSampleOverride,
    ) -> Result<Self> {
        Self::new_for_device_internal(
            profile,
            device_name,
            sound_design,
            None,
            Some(sample_override),
        )
    }

    fn new_for_device_internal(
        profile: SwitchProfile,
        device_name: Option<&str>,
        sound_design: SoundDesign,
        sample_overrides: Option<&[(AudioBuffer, AudioBuffer)]>,
        profile_sample_override: Option<ProfileSampleOverride>,
    ) -> Result<Self> {
        sound_design.validate()?;
        let host = cpal::default_host();
        let device = match device_name {
            Some(name) => host
                .output_devices()
                .context("cannot enumerate audio output devices")?
                .find(|device| device.to_string() == name)
                .with_context(|| format!("audio output device '{name}' is unavailable"))?,
            None => host
                .default_output_device()
                .context("no default audio output device is available")?,
        };
        let supported = device
            .default_output_config()
            .context("cannot read audio device configuration")?;
        let config: StreamConfig = supported.into();
        let sample_rate = config.sample_rate;
        let mut profiles = render_profiles(sample_rate, sound_design)?;
        let sample_overrides = sample_overrides.map(|samples| Arc::from(samples.to_vec()));
        let profile_sample_override = match profile_sample_override {
            Some(sample_override) => {
                let prepared = ProfileSampleOverride::new(
                    sample_override.profile(),
                    resample_audio_buffer(&sample_override.press, sample_rate)?,
                    resample_audio_buffer(&sample_override.release, sample_rate)?,
                );
                validate_profile_sample_override(&prepared, sample_rate)?;
                let index = prepared.profile().index();
                let pair = profiles
                    .get_mut(index)
                    .context("sample override profile index is invalid")?;
                *pair = (prepared.press.clone(), prepared.release.clone());
                Some(Arc::new(prepared))
            }
            None => None,
        };
        let voices = Arc::new(match sample_overrides.as_deref() {
            Some(samples) => VoiceBank::with_sample_overrides(samples, profile, sample_rate)?,
            None => VoiceBank::new(&profiles, profile),
        });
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
            format => bail!("unsupported audio sample format: {format:?}"),
        };
        stream.play().context("cannot start audio output")?;

        Ok(Self {
            _stream: stream,
            voices,
            stream_error,
            selected_device: device_name.map(str::to_owned),
            sound_design,
            sample_overrides,
            profile_sample_override,
        })
    }

    /// Sets playback volume from 0 (silent) through MAX_VOLUME.
    pub fn set_volume(&self, volume: u8) -> Result<()> {
        ensure!(
            volume <= MAX_VOLUME,
            "volume must be between 0 and {MAX_VOLUME}"
        );
        self.voices
            .volume
            .store(usize::from(volume), Ordering::Release);
        Ok(())
    }

    /// Changes the active sound profile without restarting the audio stream.
    pub fn set_profile(&self, profile: SwitchProfile) {
        self.voices
            .active_profile
            .store(profile.index(), Ordering::Release);
    }

    /// Enables or disables audio output without stopping keyboard monitoring.
    pub fn set_muted(&self, muted: bool) {
        self.voices.muted.store(muted, Ordering::Release);
    }

    /// Returns a local snapshot of trigger, voice-overwrite, and callback counters.
    #[must_use]
    pub fn diagnostics(&self) -> AudioDiagnostics {
        AudioDiagnostics {
            trigger_count: self.voices.trigger_count.load(Ordering::Relaxed),
            dropped_triggers: self.voices.dropped_trigger_count.load(Ordering::Relaxed),
            callback_count: self.voices.callback_count.load(Ordering::Relaxed),
            rendered_frames: self.voices.rendered_frames.load(Ordering::Relaxed),
            stream_error: self.stream_error.load(Ordering::Acquire),
        }
    }

    /// Returns whether CPAL has reported a failure for the active stream.
    pub fn needs_recovery(&self) -> bool {
        self.stream_error.load(Ordering::Acquire)
    }

    /// Recreates the stream for the same selected device without changing controls.
    ///
    /// A named device is never replaced with the system default when unavailable.
    pub fn recover(&mut self) -> Result<()> {
        let profile_index = self.voices.active_profile.load(Ordering::Acquire);
        let profile = *SwitchProfile::ALL
            .get(profile_index)
            .context("active audio profile is invalid")?;
        let volume = self.voices.volume.load(Ordering::Acquire) as u8;
        let muted = self.voices.muted.load(Ordering::Acquire);
        let sample_overrides = clone_sample_overrides(self.sample_overrides.as_deref());
        let profile_sample_override = self.profile_sample_override.as_deref().map(|sample| {
            ProfileSampleOverride::new(
                sample.profile(),
                sample.press.clone(),
                sample.release.clone(),
            )
        });
        let replacement = Self::new_for_device_internal(
            profile,
            self.selected_device.as_deref(),
            self.sound_design,
            sample_overrides.as_deref(),
            profile_sample_override,
        )
        .context("could not recreate the selected audio output")?;
        replacement.set_volume(volume)?;
        replacement.set_muted(muted);
        *self = replacement;
        Ok(())
    }

    /// Schedules a press or release sound without waiting for playback.
    pub fn trigger(&self, action: KeyAction) -> Result<()> {
        ensure!(
            !self.stream_error.load(Ordering::Acquire),
            "audio output stream reported an error"
        );
        self.voices.trigger(action);
        Ok(())
    }
}

fn clone_sample_overrides(
    samples: Option<&[(AudioBuffer, AudioBuffer)]>,
) -> Option<Vec<(AudioBuffer, AudioBuffer)>> {
    samples.map(|samples| samples.to_vec())
}

fn resample_audio_buffer(buffer: &AudioBuffer, target_rate: u32) -> Result<AudioBuffer> {
    const MAX_PREPARED_SAMPLES: usize = 48_000;
    ensure!(!buffer.is_empty(), "cannot resample an empty audio buffer");
    ensure!(
        (8_000..=192_000).contains(&buffer.sample_rate())
            && (8_000..=192_000).contains(&target_rate),
        "sample rates must be between 8 kHz and 192 kHz"
    );
    let duration_numerator = (buffer.samples().len() as u64)
        .checked_mul(u64::from(target_rate))
        .context("resampled audio length overflowed")?;
    let output_len = usize::try_from(duration_numerator.div_ceil(u64::from(buffer.sample_rate())))
        .context("resampled audio length does not fit this platform")?;
    ensure!(
        output_len > 0 && output_len <= MAX_PREPARED_SAMPLES,
        "resampled audio exceeds the prepared sample limit"
    );
    if buffer.sample_rate() == target_rate {
        return Ok(buffer.clone());
    }

    let input = buffer.samples();
    let last_index = input.len().saturating_sub(1);
    let output = (0..output_len)
        .map(|index| {
            let source_position =
                (index as f64) * f64::from(buffer.sample_rate()) / f64::from(target_rate);
            let left = (source_position.floor() as usize).min(last_index);
            let right = left.saturating_add(1).min(last_index);
            let fraction = (source_position - left as f64) as f32;
            input[left] + (input[right] - input[left]) * fraction
        })
        .collect::<Vec<_>>();
    ensure!(
        output
            .iter()
            .all(|sample| sample.is_finite() && (-1.0..=1.0).contains(sample)),
        "resampled audio contains invalid samples"
    );
    Ok(AudioBuffer::new(target_rate, output))
}

fn validate_profile_sample_override(
    sample_override: &ProfileSampleOverride,
    sample_rate: u32,
) -> Result<()> {
    ensure!(
        !sample_override.press.is_empty() && !sample_override.release.is_empty(),
        "profile sample override contains empty audio"
    );
    ensure!(
        sample_override.press.sample_rate() == sample_rate
            && sample_override.release.sample_rate() == sample_rate,
        "profile sample override must use the output sample rate ({sample_rate} Hz)"
    );
    ensure!(
        sample_override
            .press
            .samples()
            .iter()
            .chain(sample_override.release.samples())
            .all(|sample| sample.is_finite() && (-1.0..=1.0).contains(sample)),
        "profile sample override contains invalid audio values"
    );
    Ok(())
}

fn build_stream<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    channels: usize,
    voices: Arc<VoiceBank>,
    stream_error: Arc<AtomicBool>,
) -> Result<Stream>
where
    T: SizedSample + FromSample<f32>,
{
    let mut current_gain = 0.0_f32;
    device
        .build_output_stream(
            *config,
            move |output: &mut [T], _| {
                write_output(output, channels, &voices, &mut current_gain);
            },
            move |_| stream_error.store(true, Ordering::Release),
            None,
        )
        .context("cannot build audio output stream")
}

fn apply_volume(sample: f32, gain: f32) -> f32 {
    (sample * gain).tanh() * OUTPUT_CEILING
}

fn write_output<T>(output: &mut [T], channels: usize, voices: &VoiceBank, current_gain: &mut f32)
where
    T: Sample + FromSample<f32>,
{
    voices.callback_count.fetch_add(1, Ordering::Relaxed);
    voices
        .rendered_frames
        .fetch_add(output.len() / channels, Ordering::Relaxed);
    for frame in output.chunks_mut(channels) {
        let mut mixed = 0.0_f32;
        for voice in &voices.voices {
            let state = voice.state.load(Ordering::Acquire);
            if state == 0 {
                continue;
            }

            let action_bit = state & 1;
            let profile = (state >> 1) & 0b1_1111;
            let sample_index = (state >> 6) - 1;
            let samples = if action_bit == 1 {
                &voices.release[profile]
            } else {
                &voices.press[profile]
            };
            if let Some(sample) = samples.get(sample_index) {
                mixed += sample;
                let next_state = if sample_index + 1 == samples.len() {
                    0
                } else {
                    ((sample_index + 2) << 6) | (profile << 1) | action_bit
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

        let muted = voices.muted.load(Ordering::Acquire);
        let volume = voices.volume.load(Ordering::Acquire) as f32 / f32::from(MAX_VOLUME);
        let target_gain = if muted { 0.0 } else { volume };
        *current_gain += (target_gain - *current_gain) * GAIN_SMOOTHING;
        let sample = T::from_sample(apply_volume(mixed, *current_gain));
        for channel in frame {
            *channel = sample;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DEFAULT_VOLUME, MAX_VOLUME, OUTPUT_CEILING, VOICE_COUNT, VoiceBank, render_profiles,
    };
    use anyhow::Result;
    use patingog_core::{AudioBuffer, KeyAction, SoundDesign, SwitchProfile, render_key_sound};
    use std::sync::atomic::Ordering;

    fn sample_pairs(sample_rate: u32) -> Vec<(AudioBuffer, AudioBuffer)> {
        SwitchProfile::ALL
            .into_iter()
            .map(|_| {
                (
                    AudioBuffer::new(sample_rate, vec![0.25, 0.0, -0.25]),
                    AudioBuffer::new(sample_rate, vec![-0.25, 0.0, 0.25]),
                )
            })
            .collect()
    }

    #[test]
    fn recovery_preserves_custom_sample_overrides() -> Result<()> {
        let samples = sample_pairs(44_100);
        let recovered = super::clone_sample_overrides(Some(&samples))
            .ok_or_else(|| anyhow::anyhow!("custom samples should be retained for recovery"))?;
        let bank = VoiceBank::with_sample_overrides(&recovered, SwitchProfile::Clicky, 44_100)?;

        assert_eq!(bank.press[0].as_ref(), &[0.25, 0.0, -0.25]);
        assert_eq!(bank.release[0].as_ref(), &[-0.25, 0.0, 0.25]);
        assert_eq!(bank.press.len(), SwitchProfile::ALL.len());
        assert_eq!(bank.release.len(), SwitchProfile::ALL.len());
        Ok(())
    }

    #[test]
    fn diagnostics_count_triggered_actions_and_voice_pool_overwrites() -> Result<()> {
        let profiles = render_profiles(44_100, SoundDesign::default())?;
        let bank = VoiceBank::new(&profiles, SwitchProfile::Clicky);

        for index in 0..(VOICE_COUNT + 2) {
            bank.trigger(if index % 2 == 0 {
                KeyAction::Press
            } else {
                KeyAction::Release
            });
        }

        assert_eq!(bank.trigger_count.load(Ordering::Relaxed), VOICE_COUNT + 2);
        assert_eq!(bank.dropped_trigger_count.load(Ordering::Relaxed), 2);
        Ok(())
    }

    #[test]
    fn diagnostics_count_rendered_callbacks_and_frames() -> Result<()> {
        let profiles = render_profiles(44_100, SoundDesign::default())?;
        let bank = VoiceBank::new(&profiles, SwitchProfile::Clicky);
        let mut output = [0.0_f32; 16];
        let mut gain = 0.0_f32;

        super::write_output(&mut output, 2, &bank, &mut gain);
        super::write_output(&mut output, 2, &bank, &mut gain);

        assert_eq!(bank.callback_count.load(Ordering::Relaxed), 2);
        assert_eq!(bank.rendered_frames.load(Ordering::Relaxed), 16);
        Ok(())
    }

    #[test]
    fn resamples_supported_wav_buffers_before_playback() -> Result<()> {
        let original = AudioBuffer::new(8_000, vec![0.0, 0.5, -0.5, 0.0]);
        let resampled = super::resample_audio_buffer(&original, 48_000)?;
        assert_eq!(resampled.sample_rate(), 48_000);
        assert_eq!(resampled.samples().len(), 24);
        assert_eq!(resampled.samples()[0], 0.0);
        assert_eq!(resampled.samples()[6], 0.5);
        assert_eq!(resampled.samples()[18], -0.5);
        Ok(())
    }

    #[test]
    fn resampler_rejects_empty_or_excessively_long_buffers() {
        let empty = AudioBuffer::new(8_000, Vec::new());
        assert!(super::resample_audio_buffer(&empty, 48_000).is_err());

        let oversized = AudioBuffer::new(192_000, vec![0.0; 96_001]);
        assert!(super::resample_audio_buffer(&oversized, 192_000).is_err());
    }

    #[test]
    fn resampled_profile_sample_override_replaces_only_its_profile() -> Result<()> {
        let mut profiles = render_profiles(48_000, SoundDesign::default())?;
        let replacement = super::ProfileSampleOverride::new(
            SwitchProfile::Thock,
            AudioBuffer::new(8_000, vec![0.0, 0.5, -0.5, 0.0]),
            AudioBuffer::new(8_000, vec![0.0, -0.5, 0.5, 0.0]),
        );
        let press = super::resample_audio_buffer(&replacement.press, 48_000)?;
        let release = super::resample_audio_buffer(&replacement.release, 48_000)?;
        let prepared = super::ProfileSampleOverride::new(replacement.profile(), press, release);
        super::validate_profile_sample_override(&prepared, 48_000)?;

        let index = prepared.profile().index();
        profiles[index] = (prepared.press.clone(), prepared.release.clone());
        let bank = VoiceBank::new(&profiles, SwitchProfile::Thock);

        assert_eq!(bank.press[index].len(), 24);
        assert_eq!(bank.release[index].len(), 24);
        assert_eq!(bank.press[index][6], 0.5);
        assert_eq!(bank.release[index][6], -0.5);
        Ok(())
    }

    #[test]
    fn profile_sample_override_replaces_only_the_selected_synthesized_pair() -> Result<()> {
        let mut profiles = render_profiles(44_100, SoundDesign::default())?;
        let before: Vec<_> = profiles
            .iter()
            .map(|(press, release)| (press.samples().to_vec(), release.samples().to_vec()))
            .collect();
        let replacement = super::ProfileSampleOverride::new(
            SwitchProfile::Thock,
            AudioBuffer::new(44_100, vec![0.1, 0.2, 0.3]),
            AudioBuffer::new(44_100, vec![-0.1, -0.2, -0.3]),
        );
        super::validate_profile_sample_override(&replacement, 44_100)?;
        let index = replacement.profile().index();
        profiles[index] = (replacement.press.clone(), replacement.release.clone());
        let bank = VoiceBank::new(&profiles, SwitchProfile::Thock);

        assert_eq!(bank.press[index].as_ref(), &[0.1, 0.2, 0.3]);
        assert_eq!(bank.release[index].as_ref(), &[-0.1, -0.2, -0.3]);
        for other in 0..SwitchProfile::ALL.len() {
            if other != index {
                assert_eq!(bank.press[other].as_ref(), before[other].0.as_slice());
                assert_eq!(bank.release[other].as_ref(), before[other].1.as_slice());
            }
        }
        Ok(())
    }

    #[test]
    fn profile_sample_override_rejects_empty_wrong_rate_and_non_finite_samples() {
        let empty = super::ProfileSampleOverride::new(
            SwitchProfile::Thock,
            AudioBuffer::new(44_100, Vec::new()),
            AudioBuffer::new(44_100, vec![0.2]),
        );
        assert!(super::validate_profile_sample_override(&empty, 44_100).is_err());

        let wrong_rate = super::ProfileSampleOverride::new(
            SwitchProfile::Thock,
            AudioBuffer::new(48_000, vec![0.2]),
            AudioBuffer::new(48_000, vec![0.3]),
        );
        assert!(super::validate_profile_sample_override(&wrong_rate, 44_100).is_err());

        let non_finite = super::ProfileSampleOverride::new(
            SwitchProfile::Thock,
            AudioBuffer::new(44_100, vec![f32::NAN]),
            AudioBuffer::new(44_100, vec![0.3]),
        );
        assert!(super::validate_profile_sample_override(&non_finite, 44_100).is_err());
    }

    #[test]
    fn accepts_complete_normalized_sample_overrides() -> anyhow::Result<()> {
        let samples = sample_pairs(44_100);
        let bank = VoiceBank::with_sample_overrides(&samples, SwitchProfile::Clicky, 44_100)?;
        assert_eq!(bank.press.len(), SwitchProfile::ALL.len());
        assert_eq!(bank.release.len(), SwitchProfile::ALL.len());
        assert_eq!(
            bank.press[SwitchProfile::Clicky.index()].as_ref(),
            &[0.25, 0.0, -0.25]
        );
        assert_eq!(
            bank.release[SwitchProfile::Clicky.index()].as_ref(),
            &[-0.25, 0.0, 0.25]
        );
        Ok(())
    }

    #[test]
    fn rejects_incomplete_sample_overrides() {
        let mut samples = sample_pairs(44_100);
        samples.pop();
        assert!(VoiceBank::with_sample_overrides(&samples, SwitchProfile::Clicky, 44_100).is_err());
    }

    #[test]
    fn rejects_sample_overrides_with_wrong_rate_or_invalid_values() {
        let mut wrong_rate = sample_pairs(48_000);
        assert!(
            VoiceBank::with_sample_overrides(&wrong_rate, SwitchProfile::Clicky, 44_100).is_err()
        );

        wrong_rate = sample_pairs(44_100);
        wrong_rate[0].0 = AudioBuffer::new(44_100, vec![f32::NAN]);
        assert!(
            VoiceBank::with_sample_overrides(&wrong_rate, SwitchProfile::Clicky, 44_100).is_err()
        );

        wrong_rate[0].0 = AudioBuffer::new(44_100, vec![1.5]);
        assert!(
            VoiceBank::with_sample_overrides(&wrong_rate, SwitchProfile::Clicky, 44_100).is_err()
        );

        wrong_rate[0].0 = AudioBuffer::new(44_100, Vec::new());
        assert!(
            VoiceBank::with_sample_overrides(&wrong_rate, SwitchProfile::Clicky, 44_100).is_err()
        );
    }

    #[test]
    fn pre_renders_all_profiles_with_a_valid_sound_design() -> anyhow::Result<()> {
        let design = SoundDesign {
            pitch_percent: 125,
            attack_ms: 1,
            decay_ms: 1,
            sustain_percent: 70,
            release_ms: 1,
        };
        let profiles = render_profiles(44_100, design)?;
        assert_eq!(profiles.len(), SwitchProfile::ALL.len());
        assert!(profiles.iter().all(|(press, release)| {
            press.sample_rate() == 44_100
                && release.sample_rate() == 44_100
                && !press.is_empty()
                && !release.is_empty()
        }));
        Ok(())
    }

    #[test]
    fn rejects_a_sound_design_that_cannot_fit_every_profile() {
        let design = SoundDesign {
            attack_ms: 100,
            ..SoundDesign::default()
        };
        assert!(render_profiles(44_100, design).is_err());
    }

    #[test]
    fn limiter_keeps_extreme_mixed_samples_inside_the_output_ceiling() {
        for sample in [-100.0_f32, -2.0, -1.0, 0.0, 1.0, 2.0, 100.0] {
            let output = super::apply_volume(sample, 1.0);
            assert!(output.is_finite());
            assert!(output.abs() <= OUTPUT_CEILING);
        }
    }

    #[test]
    fn volume_gain_is_bounded_and_silent_at_zero() {
        assert_eq!(super::apply_volume(1.0, 0.0), 0.0);
        assert!(super::apply_volume(0.5, 0.5).abs() < OUTPUT_CEILING);
    }

    #[test]
    fn voice_bank_starts_at_a_conservative_volume() -> anyhow::Result<()> {
        let profiles = SwitchProfile::ALL
            .into_iter()
            .map(|profile| {
                Ok((
                    render_key_sound(profile, KeyAction::Press, 44_100)?,
                    render_key_sound(profile, KeyAction::Release, 44_100)?,
                ))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let bank = VoiceBank::new(&profiles, SwitchProfile::Clicky);
        assert_eq!(
            bank.volume.load(Ordering::Acquire),
            usize::from(DEFAULT_VOLUME)
        );
        assert!(!bank.muted.load(Ordering::Acquire));
        Ok(())
    }

    #[test]
    fn volume_and_mute_targets_are_smoothed() -> anyhow::Result<()> {
        let profiles = SwitchProfile::ALL
            .into_iter()
            .map(|profile| {
                Ok((
                    render_key_sound(profile, KeyAction::Press, 44_100)?,
                    render_key_sound(profile, KeyAction::Release, 44_100)?,
                ))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let bank = VoiceBank::new(&profiles, SwitchProfile::Clicky);
        bank.volume
            .store(usize::from(MAX_VOLUME), Ordering::Release);
        let mut gain = 0.0_f32;
        let mut output = [0.0_f32; 1];
        super::write_output(&mut output, 1, &bank, &mut gain);
        assert!(gain > 0.0 && gain < 1.0);
        let previous_gain = gain;
        bank.muted.store(true, Ordering::Release);
        super::write_output(&mut output, 1, &bank, &mut gain);
        assert!(gain > 0.0 && gain < previous_gain);
        Ok(())
    }

    #[test]
    fn playback_cursor_preserves_high_profile_indices_and_advances() -> anyhow::Result<()> {
        let profile = SwitchProfile::Spacebar;
        let profiles = SwitchProfile::ALL
            .into_iter()
            .map(|selected| {
                Ok((
                    render_key_sound(selected, KeyAction::Press, 44_100)?,
                    render_key_sound(selected, KeyAction::Release, 44_100)?,
                ))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let bank = VoiceBank::new(&profiles, profile);
        bank.trigger(KeyAction::Press);

        let mut output = [0.0_f32; 1];
        let mut gain = 0.0_f32;
        super::write_output(&mut output, 1, &bank, &mut gain);
        assert_eq!(
            bank.voices[0].state.load(Ordering::Acquire),
            (2 << 6) | (profile.index() << 1)
        );

        super::write_output(&mut output, 1, &bank, &mut gain);
        assert_eq!(
            bank.voices[0].state.load(Ordering::Acquire),
            (3 << 6) | (profile.index() << 1)
        );

        Ok(())
    }

    #[test]
    fn triggers_use_the_fixed_voice_pool() -> anyhow::Result<()> {
        let profiles = SwitchProfile::ALL
            .into_iter()
            .map(|profile| {
                Ok((
                    render_key_sound(profile, KeyAction::Press, 44_100)?,
                    render_key_sound(profile, KeyAction::Release, 44_100)?,
                ))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let bank = VoiceBank::new(&profiles, SwitchProfile::Clicky);
        assert_eq!(
            bank.volume.load(Ordering::Acquire),
            usize::from(DEFAULT_VOLUME)
        );
        assert!(!bank.muted.load(Ordering::Acquire));

        for _ in 0..VOICE_COUNT {
            bank.trigger(KeyAction::Press);
        }
        assert!(bank.voices.iter().all(|voice| {
            voice.state.load(std::sync::atomic::Ordering::Acquire)
                == ((1 << 6) | (SwitchProfile::Clicky.index() << 1))
        }));
        bank.trigger(KeyAction::Release);
        assert_eq!(
            bank.voices[0]
                .state
                .load(std::sync::atomic::Ordering::Acquire),
            ((1 << 6) | (SwitchProfile::Clicky.index() << 1) | 1)
        );

        Ok(())
    }

    #[test]
    fn duplicates_mono_audio_across_every_output_channel() -> anyhow::Result<()> {
        let profiles = SwitchProfile::ALL
            .into_iter()
            .map(|profile| {
                Ok((
                    render_key_sound(profile, KeyAction::Press, 44_100)?,
                    render_key_sound(profile, KeyAction::Release, 44_100)?,
                ))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let bank = VoiceBank::new(&profiles, SwitchProfile::Clicky);
        bank.trigger(KeyAction::Press);

        let mut output = [0.0_f32; 8];
        let mut gain = 0.0_f32;
        super::write_output(&mut output, 2, &bank, &mut gain);

        for frame in output.as_chunks::<2>().0 {
            assert_eq!(frame[0], frame[1]);
            assert!(frame[0].is_finite());
            assert!(frame[0].abs() <= OUTPUT_CEILING);
        }
        assert!(output.iter().any(|sample| *sample != 0.0));
        Ok(())
    }

    #[test]
    fn rapid_triggers_keep_rendered_samples_finite_and_bounded() -> anyhow::Result<()> {
        let profiles = SwitchProfile::ALL
            .into_iter()
            .map(|profile| {
                Ok((
                    render_key_sound(profile, KeyAction::Press, 44_100)?,
                    render_key_sound(profile, KeyAction::Release, 44_100)?,
                ))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let bank = VoiceBank::new(&profiles, SwitchProfile::TakTaTak);
        let mut output = [0.0_f32; 512];
        let mut gain = 0.0_f32;

        for index in 0..10_000 {
            bank.trigger(if index % 2 == 0 {
                KeyAction::Press
            } else {
                KeyAction::Release
            });
            super::write_output(&mut output, 2, &bank, &mut gain);
            assert!(
                output
                    .iter()
                    .all(|sample| { sample.is_finite() && sample.abs() <= OUTPUT_CEILING })
            );
        }
        Ok(())
    }

    #[test]
    #[ignore = "manual offline benchmark; run in release mode with --ignored --nocapture"]
    fn benchmark_trigger_to_offline_audio_buffer() -> anyhow::Result<()> {
        use std::hint::black_box;
        use std::time::Instant;

        const WARMUP_EVENTS: usize = 1_000;
        const MEASURED_EVENTS: usize = 20_000;
        const FRAMES_PER_BUFFER: usize = 128;
        const CHANNELS: usize = 2;

        let profiles = SwitchProfile::ALL
            .into_iter()
            .map(|profile| {
                Ok((
                    render_key_sound(profile, KeyAction::Press, 44_100)?,
                    render_key_sound(profile, KeyAction::Release, 44_100)?,
                ))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let bank = VoiceBank::new(&profiles, SwitchProfile::Clicky);
        let mut output = [0.0_f32; FRAMES_PER_BUFFER * CHANNELS];
        let mut gain = 0.0_f32;

        for index in 0..WARMUP_EVENTS {
            bank.trigger(if index % 2 == 0 {
                KeyAction::Press
            } else {
                KeyAction::Release
            });
            super::write_output(&mut output, CHANNELS, &bank, &mut gain);
        }

        let mut elapsed_ns = Vec::with_capacity(MEASURED_EVENTS);
        for index in 0..MEASURED_EVENTS {
            let action = if index % 2 == 0 {
                KeyAction::Press
            } else {
                KeyAction::Release
            };
            let started = Instant::now();
            bank.trigger(action);
            super::write_output(&mut output, CHANNELS, &bank, &mut gain);
            elapsed_ns.push(started.elapsed().as_nanos());
            black_box(&output);
        }

        assert!(
            output
                .iter()
                .all(|sample| sample.is_finite() && sample.abs() <= OUTPUT_CEILING)
        );

        elapsed_ns.sort_unstable();
        let median = elapsed_ns[MEASURED_EVENTS / 2];
        let p95 = elapsed_ns[(MEASURED_EVENTS * 95) / 100];
        let maximum = elapsed_ns[MEASURED_EVENTS - 1];

        println!(
            "offline event-to-buffer benchmark: os={} arch={} profile=release sample_rate_hz=44100 channels={} frames={} events={} median_ns={} p95_ns={} max_ns={}",
            std::env::consts::OS,
            std::env::consts::ARCH,
            CHANNELS,
            FRAMES_PER_BUFFER,
            MEASURED_EVENTS,
            median,
            p95,
            maximum
        );
        println!(
            "audio counters: triggers={} voice_overwrites={} callbacks={} rendered_frames={}",
            bank.trigger_count.load(Ordering::Relaxed),
            bank.dropped_trigger_count.load(Ordering::Relaxed),
            bank.callback_count.load(Ordering::Relaxed),
            bank.rendered_frames.load(Ordering::Relaxed)
        );

        Ok(())
    }

    #[test]
    #[ignore = "manual offline burst benchmark; run in release mode with --ignored --nocapture"]
    fn benchmark_burst_triggers_to_offline_audio_buffer() -> anyhow::Result<()> {
        use std::hint::black_box;
        use std::time::Instant;

        const WARMUP_BUFFERS: usize = 250;
        const MEASURED_BUFFERS: usize = 2_500;
        const EVENTS_PER_BUFFER: usize = 8;
        const FRAMES_PER_BUFFER: usize = 128;
        const CHANNELS: usize = 2;

        let profiles = SwitchProfile::ALL
            .into_iter()
            .map(|profile| {
                Ok((
                    render_key_sound(profile, KeyAction::Press, 44_100)?,
                    render_key_sound(profile, KeyAction::Release, 44_100)?,
                ))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let bank = VoiceBank::new(&profiles, SwitchProfile::Clicky);
        let mut output = [0.0_f32; FRAMES_PER_BUFFER * CHANNELS];
        let mut gain = 0.0_f32;

        for buffer_index in 0..WARMUP_BUFFERS {
            for event_index in 0..EVENTS_PER_BUFFER {
                bank.trigger(
                    if (buffer_index * EVENTS_PER_BUFFER + event_index).is_multiple_of(2) {
                        KeyAction::Press
                    } else {
                        KeyAction::Release
                    },
                );
            }
            super::write_output(&mut output, CHANNELS, &bank, &mut gain);
        }

        let mut elapsed_ns = Vec::with_capacity(MEASURED_BUFFERS);
        for buffer_index in 0..MEASURED_BUFFERS {
            let started = Instant::now();
            for event_index in 0..EVENTS_PER_BUFFER {
                bank.trigger(
                    if (buffer_index * EVENTS_PER_BUFFER + event_index).is_multiple_of(2) {
                        KeyAction::Press
                    } else {
                        KeyAction::Release
                    },
                );
            }
            super::write_output(&mut output, CHANNELS, &bank, &mut gain);
            elapsed_ns.push(started.elapsed().as_nanos());
            black_box(&output);
        }

        assert!(
            output
                .iter()
                .all(|sample| sample.is_finite() && sample.abs() <= OUTPUT_CEILING)
        );

        elapsed_ns.sort_unstable();
        let median = elapsed_ns[MEASURED_BUFFERS / 2];
        let p95 = elapsed_ns[(MEASURED_BUFFERS * 95) / 100];
        let maximum = elapsed_ns[MEASURED_BUFFERS - 1];

        println!(
            "offline burst event-to-buffer benchmark: os={} arch={} profile=release sample_rate_hz=44100 channels={} frames={} events_per_buffer={} buffers={} median_ns={} p95_ns={} max_ns={}",
            std::env::consts::OS,
            std::env::consts::ARCH,
            CHANNELS,
            FRAMES_PER_BUFFER,
            EVENTS_PER_BUFFER,
            MEASURED_BUFFERS,
            median,
            p95,
            maximum
        );

        Ok(())
    }
}
