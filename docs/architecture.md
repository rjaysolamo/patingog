# Architecture

PATINGOG is planned as a local-first, cross-platform mechanical keyboard sound engine. This repository is being scaffolded; the components below describe intended boundaries, not completed features.

## Design goals

- Shared Rust logic with small operating-system adapters.
- Responsive audio playback with bounded work on input callbacks.
- Configurable sound profiles and user-provided sound packs.
- No collection or transmission of typed text.
- Clear separation between the reusable engine and desktop user interface.

## Planned layers

```text
Desktop application
       |
Configuration and profile management
       |
PATINGOG core / event model
       |
Input adapters ---- Audio engine
       |                 |
macOS / Windows / Linux  Local sound assets
```

## Planned workspace

- `crates/patingog-core`: shared event types and engine orchestration.
- `crates/patingog-input`: input abstraction and lifecycle.
- `crates/patingog-audio`: playback, mixing, and audio-device handling.
- `crates/patingog-profiles`: switch profiles and sound-pack metadata.
- `crates/patingog-config`: configuration loading and validation.
- `platforms/macos`: macOS-specific event capture and permissions.
- `platforms/windows`: Windows-specific event capture and permissions.
- `platforms/linux`: Linux input backends, with X11 and Wayland constraints documented separately.
- `apps/desktop`: settings and tray/menu-bar experience.

Crate boundaries may change as implementation and platform constraints become clearer.

## Input privacy and permissions

Input backends must expose only the minimum event information needed to trigger a sound. They must not expose typed characters to the sound engine, log key contents, or retain key histories. Platform permissions must be explained to users, requested only when necessary, and handled with clear failure messages.

Wayland does not provide a universal global-keyboard-listening API to ordinary desktop applications. Linux support therefore needs an explicit supported-backend strategy rather than assuming X11 behavior works on Wayland.

## Audio behavior

Input callbacks should not perform blocking file I/O or expensive processing. Sound assets should be loaded or prepared outside the real-time callback path, and playback should degrade gracefully when no output device is available.

## Stability

Platform-specific code must be isolated and tested independently. Unsupported platforms or permission states must fail clearly rather than silently claiming global input monitoring is active.
