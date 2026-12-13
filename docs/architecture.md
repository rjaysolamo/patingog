# Architecture

PATINGOG is a local-first, cross-platform mechanical keyboard sound engine. The current workspace includes procedural sound synthesis, WAV preview export, persistent system audio output, and a privacy-safe input event contract.

## Runtime flow

```text
macOS / Windows / Linux native adapters
                 |
          patingog-input-manager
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

- `crates/patingog-core`: platform-independent key-action model, switch profiles, and procedural sound synthesis.
- `crates/patingog-audio`: output-device enumeration and selection, persistent audio stream, fixed-size overlapping voice pool, and pre-rendering of all built-in profiles with a validated `SoundDesign`. The selected design is retained across bounded stream recovery. Desktop previews use the same selected output device and design as live sessions.
- `crates/patingog-input`: bounded, non-blocking press/release event transport and the backend lifecycle contract.
- `crates/patingog-runtime`: consumes input actions, triggers matching audio playback, exits cleanly when the input sender disconnects, and can report bounded audio recovery updates to the desktop diagnostics view.
- `platforms/input-manager`: standalone cross-platform facade that selects and controls the native adapter for the current OS.
- `platforms/macos-input`, `platforms/windows-input`, and `platforms/linux-input`: isolated operating-system adapters.
- `apps/patingog-cli`: WAV preview generation and direct audio playback commands.

## Input manager lifecycle

The input manager is a standalone package so platform-specific dependencies and native code remain outside the platform-neutral workspace. Its constructor creates a stopped adapter only; it never requests permissions or starts monitoring.

The application explicitly calls `request_permission` after the user opts in. This opens the Input Monitoring prompt on macOS. Windows has no equivalent application-level prompt. Linux access is validated when the evdev adapter starts and depends on the current user's device permissions.

The application then calls `start` to receive a bounded `InputEventReceiver`, connects that receiver to the audio runtime, and calls `stop` during shutdown. A repeated start is rejected. A failed start does not mark the manager as running. The application must coordinate shutdown so the audio consumer exits before stopping the producer.

## Platform adapter strategy

- macOS: listen-only Core Graphics event tap, explicit Input Monitoring permission request, preflight checks, and stoppable lifecycle. It observes only key-down/key-up event types and passes all events through unchanged.
- Windows: low-level keyboard hook. The callback checks only key-down/key-up message identifiers, ignores the event payload, and always passes input to the next hook. Secure desktop surfaces are outside the supported scope.
- Linux: kernel evdev interface. It reads only EV_KEY event values (press/release/repeat), never event codes or device names, and never grabs devices. It works independently of X11/Wayland if the user can open the relevant `/dev/input/event*` nodes. The adapter checks for newly connected devices every 500 ms and drops devices that become unreadable, allowing disconnect/reconnect without restarting PATINGOG. Device discovery requires common keyboard capabilities and excludes devices reporting pointer axes or mouse buttons. Devices that do not meet this conservative check are ignored.

OS-specific dependencies and any required unsafe code remain isolated from the platform-neutral workspace crates. The macOS adapter uses safe bindings and forbids unsafe code. The Windows adapter contains a small, isolated Win32 FFI boundary. The Linux adapter uses the safe evdev crate and forbids unsafe code.

## Audio callback rules

The CPAL callback must not allocate, lock, block, or perform file/network I/O. Sound buffers, including selected pitch and ADSR settings, are rendered before stream startup. A fixed-size voice pool uses atomic state to trigger and mix short press/release sounds. The stream is kept alive by AudioOutput and playback errors are surfaced to the caller. When CPAL reports a stream error, the runtime recreates the stream for the same selected device, preserving the active profile, volume, and mute state. Recovery uses five bounded attempts with a capped delay; if the selected device remains unavailable, the runtime stops with an actionable error and does not silently switch devices.

## Input queue rules

Input adapters receive a bounded InputEventSender and must use its non-blocking try_send method from OS callbacks. A full queue drops the newest event rather than blocking the operating-system event loop. The patingog-runtime event loop owns the receiver and drains it independently. Channel disconnection is treated as normal shutdown; audio playback failures are returned to the caller.

## Input privacy and permissions

Input backends expose only KeyAction::Press and KeyAction::Release. The macOS adapter checks only the event type and never reads keycodes or Unicode strings. The Windows adapter checks only the message type and does not dereference the keyboard event payload. The Linux adapter checks only the EV_KEY event type and its value; it never reads the event code. Backends must not forward characters, scan codes, key names, typed text, or key histories. They must not log key contents or transmit input events over a network. Platform permissions and limitations must be explained to users, requested only when necessary, and handled with clear failure messages.

## Stability

Platform-specific code must be isolated and tested independently. Unsupported platforms or permission states must fail clearly rather than silently claiming global input monitoring is active.

## Custom sound packs

The `patingog-sounds` crate defines a versioned, bounded JSON manifest for user-named synthesis presets. Version 1 references only an existing built-in `SwitchProfile`; it does not load arbitrary audio files, scripts, remote URLs, or filesystem asset paths. Manifest IDs and metadata are validated, unknown fields are rejected, and file writes refuse to overwrite existing destinations. Custom presets continue to use the same generic press/release input contract and cannot define per-key mappings.
