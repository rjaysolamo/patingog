# Architecture

PATINGOG is a local-first, cross-platform mechanical keyboard sound engine. The current workspace includes procedural sound synthesis, WAV preview export, and persistent system audio output.

## Current workspace

```text
CLI
 |-- preview --> WAV writer
 |
 |-- play -----> patingog-audio (CPAL output stream)
                    |
                 Voice pool
                    |
                 patingog-core (pre-rendered press/release buffers)
```

- crates/patingog-core: platform-independent key-action model, switch profiles, and procedural sound synthesis.
- crates/patingog-audio: default output-device selection, persistent audio stream, and fixed-size overlapping voice pool.
- apps/patingog-cli: WAV preview generation and direct audio playback commands.

The audio engine can be triggered programmatically, but the application does not yet listen to the keyboard.

## Planned layers

```text
Desktop application
       |
Configuration and profile management
       |
Input adapters -------- patingog-audio
       |                      |
macOS / Windows / Linux   CPAL output stream
       |
KeyAction only
```

## Planned components

- crates/patingog-input: input abstraction and lifecycle.
- crates/patingog-profiles: switch profiles and sound-pack metadata.
- crates/patingog-config: configuration loading and validation.
- platforms/macos: macOS-specific event capture and permissions.
- platforms/windows: Windows-specific event capture and permissions.
- platforms/linux: separate X11 and Wayland input strategies.
- apps/desktop: settings and tray/menu-bar experience.

Crate boundaries may change as implementation and platform constraints become clearer.

## Audio callback rules

The CPAL callback must not allocate, lock, block, or perform file/network I/O. Sound buffers are rendered before stream startup. A fixed-size voice pool uses atomic state to trigger and mix short press/release sounds. The stream is kept alive by AudioOutput and playback errors are surfaced to the caller.

## Input privacy and permissions

Input backends must expose only the minimum key-action signal needed to trigger sound playback. They must not expose typed characters to the sound engine, log key contents, or retain key histories. Platform permissions must be explained to users, requested only when necessary, and handled with clear failure messages.

Wayland does not provide a universal global-keyboard-listening API to ordinary desktop applications. Linux support therefore needs an explicit supported-backend strategy rather than assuming X11 behavior works on Wayland.

## Stability

Platform-specific code must be isolated and tested independently. Unsupported platforms or permission states must fail clearly rather than silently claiming global input monitoring is active.
