# Architecture

PATINGOG is a local-first, cross-platform mechanical keyboard sound engine. The current workspace includes procedural sound synthesis, WAV preview export, persistent system audio output, and a privacy-safe input event contract.

## Current workspace

```text
Platform input adapter (planned)
          |
     KeyAction only
          |
   patingog-input
          |
   bounded event queue
          |
  patingog-runtime
          |
    patingog-audio (CPAL output stream)
          |
       Voice pool
          |
     patingog-core
```

- crates/patingog-core: platform-independent key-action model, switch profiles, and procedural sound synthesis.
- crates/patingog-audio: default output-device selection, persistent audio stream, and fixed-size overlapping voice pool.
- crates/patingog-input: bounded, non-blocking press/release event transport and the backend lifecycle contract.
- crates/patingog-runtime: consumes input actions, triggers matching audio playback, and exits cleanly when the input sender disconnects.
- apps/patingog-cli: WAV preview generation and direct audio playback commands.

The input crate defines the contract only. No global keyboard listener is enabled yet.

## Platform adapter strategy

- macOS: a dedicated event-tap adapter with explicit Accessibility/Input Monitoring permission guidance and clear permission-denied behavior.
- Windows: a dedicated low-level keyboard hook with a minimal callback that forwards only press/release actions.
- Linux X11: an explicitly scoped X11 adapter.
- Linux Wayland: no claim of universal global monitoring. Support must use a compositor-approved portal or documented desktop-specific mechanism where available.

OS-specific dependencies and any required unsafe code must remain isolated from the platform-neutral workspace crates. The core, audio, and input abstraction crates continue to forbid unsafe code.

## Audio callback rules

The CPAL callback must not allocate, lock, block, or perform file/network I/O. Sound buffers are rendered before stream startup. A fixed-size voice pool uses atomic state to trigger and mix short press/release sounds. The stream is kept alive by AudioOutput and playback errors are surfaced to the caller.

## Input queue rules

Input adapters receive a bounded InputEventSender and must use its non-blocking try_send method from OS callbacks. A full queue drops the newest event rather than blocking the operating-system event loop. The patingog-runtime event loop owns the receiver and drains it independently. Channel disconnection is treated as normal shutdown; audio playback failures are returned to the caller.

## Input privacy and permissions

Input backends expose only KeyAction::Press and KeyAction::Release. They must not forward characters, scan codes, key names, typed text, or key histories. They must not log key contents or transmit input events over a network. Platform permissions must be explained to users, requested only when necessary, and handled with clear failure messages.

## Stability

Platform-specific code must be isolated and tested independently. Unsupported platforms or permission states must fail clearly rather than silently claiming global input monitoring is active.
