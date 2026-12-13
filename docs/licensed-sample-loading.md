# Bounded WAV sample loading

PATINGOG's audio crate exposes an offline WAV loader for future licensed switch recordings:

- `patingog_audio::sample::load_wav(path)` reads a regular file and rejects symbolic links.
- `patingog_audio::sample::decode_wav(bytes)` decodes in-memory data.
- Only mono, uncompressed PCM16 WAV is accepted, at 8–192 kHz.
- Encoded files are limited to 128 KiB and decoded duration to 250 ms.
- WAV parsing, file I/O, and allocation happen before playback. Never call the loader from CPAL's real-time callback.
- Decoded samples are normalized to `f32` and returned as a `patingog_core::AudioBuffer`.

This loader does not bundle recordings, assert their provenance, or replace synthesized profiles. Every future bundled sample still needs a verified license, redistribution permission, attribution, and provenance record. The loader is not yet wired into the voice bank; playback integration and curated rights-cleared samples remain outstanding.

## Preloaded playback integration

`AudioOutput::new_for_device_with_samples` accepts one press/release `AudioBuffer` pair for every `SwitchProfile::ALL` entry. Buffers must be non-empty, finite, normalized to [-1.0, 1.0], and already match the selected device's output sample rate. Validation and shared-buffer preparation happen before CPAL starts. The existing synthesized constructor remains unchanged and is still the default. The sample API currently replaces all profiles as a set; per-profile fallback and asset provenance remain future work.
