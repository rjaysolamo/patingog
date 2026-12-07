# PATINGOG Input Manager

A small cross-platform lifecycle facade over the native PATINGOG input
adapters. It selects macOS, Windows, or Linux at compile time and exposes one
consistent Rust API to the application.

## Usage

Add the path dependency to the application:

```toml
[dependencies]
patingog-input-manager = { path = "../../platforms/input-manager" }
```

Start monitoring only after the user explicitly enables keyboard sounds:

```rust
use anyhow::Result;
use patingog_core::SwitchProfile;
use patingog_input_manager::PlatformInput;
use patingog_runtime::AudioEventLoop;

fn run_keyboard_sounds() -> Result<()> {
    let mut input = PlatformInput::new();

    // On macOS, call this only after explicit user opt-in. It opens the
    // Input Monitoring permission prompt. Other platforms need no prompt.
    input.request_permission()?;

    let receiver = input.start(128)?;
    let audio = AudioEventLoop::new(receiver, SwitchProfile::Tactile)?;
    audio.run()?;

    input.stop()
}
```

The application must own shutdown coordination so the audio consumer exits
before it stops the input backend. A future desktop shell will provide that
coordination and the user-facing enable/disable controls.

## Platform behavior

- macOS: requests Input Monitoring permission only when
  `request_permission` is explicitly called.
- Windows: uses the existing low-level keyboard hook in an interactive
  desktop session; secure desktop surfaces are not supported.
- Linux: reads accessible evdev devices. The current user needs access to
  the relevant `/dev/input/event*` nodes. Newly connected devices require
  restarting the adapter.

The manager does not inspect or expose key identities, characters, scan codes,
device names, or typed text. Its receiver transports only press/release
actions. It does not start monitoring in its constructor.
