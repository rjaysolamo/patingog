# Sound designer

PATINGOG's sound designer adds bounded pitch and ADSR controls to the existing procedural synthesis engine.

## Controls

The `patingog-core::SoundDesign` configuration supports:

- Pitch: 50–200% of the original pitch. Pitch changes playback duration proportionally.
- Attack: 0–100 ms.
- Decay: 0–100 ms.
- Sustain: 0–100% of peak amplitude.
- Release: 0–100 ms.

The combined attack, decay, and release durations must fit inside the rendered buffer. Invalid settings are rejected before sample processing.

## Rust API

Use `render_key_sound_with_design(profile, action, sample_rate, design)` to render a built-in profile with the selected controls. The existing `render_key_sound` API remains unchanged. `SoundDesign::default()` is neutral and preserves the exact existing sample buffer.

All rendering and interpolation happen before playback. Do not move synthesis, allocation, or file access into the real-time audio callback.

## Scope and privacy

This API changes only the sound generated for the existing generic press/release actions. It does not inspect keyboard events, add per-key mappings, load arbitrary audio files, or transmit settings. Desktop controls and active-session command integration are separate follow-up work.
