# Bounded WAV sample loading

PATINGOG's audio crate exposes an offline WAV loader for future licensed switch recordings:

- `patingog_audio::sample::load_wav(path)` reads a regular file and rejects symbolic links.
- `patingog_audio::sample::decode_wav(bytes)` decodes in-memory data.
- Only mono, uncompressed PCM16 WAV is accepted, at 8–192 kHz.
- Encoded files are limited to 128 KiB and decoded duration to 250 ms.
- WAV parsing, file I/O, and allocation happen before playback. Never call the loader from CPAL's real-time callback.
- Decoded samples are normalized to `f32` and returned as a `patingog_core::AudioBuffer`.

This loader does not bundle recordings, assert their provenance, or replace synthesized profiles. Every future bundled sample still needs a verified license, redistribution permission, attribution, and provenance record. The desktop runtime can load a complete local sample library before starting keyboard monitoring. Curated rights-cleared samples remain outstanding.

## Preloaded playback integration

`AudioOutput::new_for_device_with_samples` accepts one press/release `AudioBuffer` pair for every `SwitchProfile::ALL` entry. Buffers must be non-empty, finite, normalized to [-1.0, 1.0], and already match the selected device's output sample rate. Validation and shared-buffer preparation happen before CPAL starts. The existing synthesized constructor remains unchanged and is still the default. The sample API currently replaces all profiles as a set; per-profile fallback and asset provenance remain future work.


## Desktop sample library

The desktop app looks for an optional `samples/` directory in the PATINGOG application configuration directory. It expects a complete press/release pair for every built-in profile, using the stable profile names from `SwitchProfile::as_str()`:

```text
samples/
  linear-press.wav
  linear-release.wav
  tactile-press.wav
  tactile-release.wav
  clicky-press.wav
  clicky-release.wav
  ... (all 18 built-in profiles)
```

All 36 files must be present when any sample file is installed. An absent directory or an empty directory keeps the synthesized engine active. A partial library fails closed with a clear startup error rather than silently mixing incomplete assets. Every file is decoded and validated before the audio runtime starts, and each WAV sample rate must match the selected output device. No recordings are bundled by this change; users must supply recordings they have permission to use. The synthesized profiles remain available by removing the local sample files.
