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
  restarting the adapter. Configure access through the distribution's
  documented input group or udev policy; do not make device nodes
  world-writable.

The manager does not inspect or expose key identities, characters, scan codes,
device names, or typed text. Its receiver transports only press/release
actions. It does not start monitoring in its constructor.

## Permission troubleshooting

- **macOS:** if Input Monitoring is denied or revoked, open System Settings >
  Privacy & Security > Input Monitoring, enable PATINGOG, then quit and reopen
  the app. The permission request is made only after the user explicitly
  chooses Start.
- **Windows:** there is no equivalent permission prompt. The low-level hook
  requires a normal interactive desktop session and does not cover secure
  desktop surfaces. Security software may also block hooks.
- **Linux:** ensure the current user can open the relevant evdev device nodes
  using your distribution's supported group or udev configuration. Sign out
  and back in after changing group membership. Avoid broad world-writable
  permissions.


## Independent mouse click input

Mouse monitoring uses a separate manager and event receiver. It never starts
when keyboard monitoring starts, and its constructor does not enumerate
devices, install hooks, or request permissions.

Start it only after the user enables mouse click sounds:

```rust
use anyhow::Result;
use patingog_input_manager::mouse::PlatformMouseInput;

fn start_mouse_sounds() -> Result<()> {
    let mut mouse = PlatformMouseInput::new();
    mouse.request_permission()?;
    let receiver = mouse.start(32)?;

    // Hand the normalized primary/secondary press/release receiver to a
    // separate audio consumer. Keep the manager alive while enabled.
    let _receiver = receiver;

    // When the user disables mouse sounds, stop only mouse monitoring.
    mouse.stop()
}
```

The receiver contains only primary/secondary button press/release actions.
Pointer coordinates, movement, scrolling, middle/extra buttons, native event
payloads, and device identifiers are not exposed.

- **macOS:** uses a passive listen-only Core Graphics event tap. If Input
  Monitoring permission is missing, `request_permission` opens System Settings;
  the user must enable PATINGOG and press Start again.
- **Windows:** uses a low-level mouse hook in an interactive desktop session.
  It checks only left/right button message identifiers, never reads the native
  mouse payload, and always forwards physical input to the next hook.
- **Linux:** reads only EV_KEY events for BTN_LEFT and BTN_RIGHT from accessible
  evdev devices. It does not grab devices or request elevated privileges.

The native adapters and manager remain separate from keyboard monitoring.
Mouse click sounds are not enabled automatically and must not be advertised as
fully supported until native hardware and permission-denied tests have passed
on each operating system.
