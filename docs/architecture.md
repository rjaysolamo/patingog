# Architecture

PATINGOG is a local-first, cross-platform mechanical keyboard sound engine. The current workspace includes procedural sound synthesis, WAV preview export, persistent system audio output, and a privacy-safe input event contract.

## Current workspace

```text
macOS / Windows / Linux keyboard input adapters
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

The input crate defines the platform-neutral contract. Platform adapters are implemented separately and are never started automatically; the application must explicitly enable keyboard sounds before starting one.

## Platform adapter strategy

- macOS: implemented in `platforms/macos-input` with a listen-only Core Graphics event tap, explicit Input Monitoring permission request, preflight checks, and stoppable lifecycle. It observes only key-down/key-up event types and passes all events through unchanged.
- Windows: implemented in `platforms/windows-input` with a low-level keyboard hook. The callback checks only key-down/key-up message identifiers, ignores the event payload, and always passes input to the next hook. Secure desktop surfaces are outside the supported scope.
- Linux: implemented in `platforms/linux-input` using the kernel evdev interface. It reads only EV_KEY event values (press/release/repeat), never event codes or device names, and never grabs devices. It works independently of X11/Wayland if the user can open the relevant `/dev/input/event*` nodes. Devices are enumerated at startup; hot-plug discovery requires a restart. Some non-keyboard devices also emit EV_KEY events and may trigger sounds.

OS-specific dependencies and any required unsafe code must remain isolated from the platform-neutral workspace crates. The macOS adapter uses the safe `cgevents` binding and keeps `unsafe_code = forbid`. The Windows adapter contains a small, audited Win32 FFI boundary in its standalone package. The Linux adapter uses the safe `evdev` crate and keeps `unsafe_code = forbid`. The core, audio, and input abstraction crates continue to forbid unsafe code.

## Audio callback rules

The CPAL callback must not allocate, lock, block, or perform file/network I/O. Sound buffers are rendered before stream startup. A fixed-size voice pool uses atomic state to trigger and mix short press/release sounds. The stream is kept alive by AudioOutput and playback errors are surfaced to the caller.

## Input queue rules

Input adapters receive a bounded InputEventSender and must use its non-blocking try_send method from OS callbacks. A full queue drops the newest event rather than blocking the operating-system event loop. The patingog-runtime event loop owns the receiver and drains it independently. Channel disconnection is treated as normal shutdown; audio playback failures are returned to the caller.

## Input privacy and permissions

Input backends expose only KeyAction::Press and KeyAction::Release. The macOS adapter checks only the event type and never reads keycodes or Unicode strings. The Windows adapter checks only the message type and does not dereference the keyboard event payload. The Linux adapter checks only the EV_KEY event type and its value; it never reads the event code. Backends must not forward characters, scan codes, key names, typed text, or key histories. They must not log key contents or transmit input events over a network. Platform permissions and limitations must be explained to users, requested only when necessary, and handled with clear failure messages.

## Stability

Platform-specific code must be isolated and tested independently. Unsupported platforms or permission states must fail clearly rather than silently claiming global input monitoring is active.
