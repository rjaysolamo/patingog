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
use patingog_input_manager::PlatformInput;

fn start_keyboard_sounds() -> Result<()> {
    let mut input = PlatformInput::new();
    input.request_permission()?;
    let receiver = input.start(128)?;

    // Hand receiver to the audio runtime on its consumer thread.
    // Keep input alive while sounds are enabled.
    let _receiver = receiver;

    // When the user disables keyboard sounds, call input.stop().
    input.stop()
}
```

In the desktop application, run the audio consumer independently. When the
user disables sounds, stop the input manager; this closes the event producer
so the audio consumer can finish after draining queued actions. Join the audio
consumer before discarding its runtime state.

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
