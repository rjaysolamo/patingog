# Architecture

PATINGOG is a local-first, cross-platform mechanical keyboard sound engine. The first implementation milestone establishes a pure Rust sound synthesis core and a command-line WAV preview tool.

## Current workspace

```text
CLI preview
    |
patingog-core
    |
AudioBuffer (mono f32 samples)
    |
WAV writer (16-bit PCM)
```

- `crates/patingog-core`: platform-independent key-action model, switch profiles, and procedural sound synthesis.
- `apps/patingog-cli`: command-line preview generation and WAV file output.

The current engine does not listen to the keyboard or play audio directly through the system audio device.

## Planned layers

```text
Desktop application
       |
Configuration and profile management
       |
PATINGOG core / key-action model
       |
Input adapters ---- Audio output
       |                 |
macOS / Windows / Linux  Local sound assets and synthesis
```

## Planned components

- `crates/patingog-audio`: playback, mixing, and audio-device handling.
- `crates/patingog-input`: input abstraction and lifecycle.
- `crates/patingog-profiles`: switch profiles and sound-pack metadata.
- `crates/patingog-config`: configuration loading and validation.
- `platforms/macos`: macOS-specific event capture and permissions.
- `platforms/windows`: Windows-specific event capture and permissions.
- `platforms/linux`: separate X11 and Wayland input strategies.
- `apps/desktop`: settings and tray/menu-bar experience.

Crate boundaries may change as implementation and platform constraints become clearer.

## Input privacy and permissions

Input backends must expose only the minimum key-action signal needed to trigger sound playback. They must not expose typed characters to the sound engine, log key contents, or retain key histories. Platform permissions must be explained to users, requested only when necessary, and handled with clear failure messages.

Wayland does not provide a universal global-keyboard-listening API to ordinary desktop applications. Linux support therefore needs an explicit supported-backend strategy rather than assuming X11 behavior works on Wayland.

## Audio behavior

Input callbacks must not perform blocking file I/O or expensive processing. Sound assets should be loaded or prepared outside the real-time callback path. Playback must degrade gracefully when no output device is available.

## Stability

Platform-specific code must be isolated and tested independently. Unsupported platforms or permission states must fail clearly rather than silently claiming global input monitoring is active.
