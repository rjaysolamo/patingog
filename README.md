# PATINGOG

![PATINGOG application preview](assets/patingog.jpeg)

**Mechanical sounds. Software freedom.**

PATINGOG is a free, open-source, Rust-powered mechanical keyboard sound engine for macOS, Windows, and Linux. It aims to bring customizable mechanical typing sounds to ordinary keyboards.

> **Early development:** Sound synthesis, WAV export, real-time audio playback, the privacy-safe input contract, and isolated macOS, Windows, and Linux keyboard input adapters are implemented. The macOS adapter requires explicit Input Monitoring permission. The Windows adapter uses a low-level keyboard hook in an interactive desktop session. The Linux adapter reads accessible evdev devices and requires /dev/input permissions. A unified input manager now provides one lifecycle API across supported platforms.

## Current implementation

- Pure Rust sound synthesis in patingog-core, with an opt-in sound-design API for bounded pitch and ADSR envelope controls.
- Twenty-eight selectable synthesized sound packs: Linear, Brown Switch, Blue Switch, Creamy, Thock, Typewriter, Tak-Ta-Tak, Marble, Rain, Pop, Foam, Ceramic, Resonant, Crisp, Bubble, Arcade, Spacebar, Aurora, Voltage, and Silent.
- A reusable `patingog-sounds` catalog crate shared by application frontends.
- Hardware-inspired profiles for NuPhy Halo75 V2, LEOBOG HI75, and UHK 60, plus distinct PS5 and Steam Deck controller-button, toggle-switch, gadget-button, and arcade-button sounds.
- Sound previews that do not require keyboard monitoring; selected profiles can be changed live during an active session.
- Press and release sound generation.
- CLI for exporting 16-bit PCM WAV previews.
- Persistent low-latency audio output through CPAL, with bounded stream recovery for the same selected device after CPAL reports an error.
- Eight overlapping playback voices for quick repeated triggers.
- patingog-input bounded event queue carrying press/release actions only.
- patingog-runtime event loop connecting input actions to matching audio playback, with clean channel-disconnect shutdown.
- Unified patingog-input-manager facade selecting the native adapter and coordinating start/stop.
- Interactive `patingog-listener` app connecting real keyboard press/release events to the audio runtime; Enter stops monitoring cleanly.
- Dioxus Desktop control panel with native system-tray menu, window hide/reopen, explicit Start/Stop monitoring, saved switch profile, persistent favorite sound profiles with a Favorites filter, local custom sound-pack import/list/preview/export/removal, selectable audio output device, live volume/mute controls, and a local audio diagnostics panel showing engine state, device availability, and recovery/failure events. Audio uses a conservative 20% startup level, a 40% in-app maximum, a smoothed gain ramp, and a -6 dBFS digital output ceiling. Tray actions reuse the same runtime command channel; monitoring never starts automatically. The Rust-only interface uses Katang's typed dark theme and deterministic InOutCubic 3D flip transitions, with animated sound cards, a live waveform-style preview, and a PATINGOG-branded window title.
- macOS 10.15+ listen-only keyboard event tap; forwards only press/release actions after explicit Input Monitoring permission.
- Windows low-level keyboard hook; checks only key-down/key-up message types and never reads the event payload.
- Linux evdev adapter; reads only EV_KEY press/release values, does not inspect key codes, does not grab devices, and discovers connected/disconnected devices while running.
- No keyboard text capture, storage, or network transmission.

## Try PATINGOG

Requires the Rust stable toolchain and a working audio output device.

Play a sound through your default audio device:

```sh
cargo run -p patingog-cli -- play --profile clicky
```

Try another profile:

```sh
cargo run -p patingog-cli -- play --profile tactile
cargo run -p patingog-cli -- play --profile linear
cargo run -p patingog-cli -- play --profile marble
cargo run -p patingog-cli -- play --profile rain
cargo run -p patingog-cli -- play --profile pop
cargo run -p patingog-cli -- play --profile ceramic
cargo run -p patingog-cli -- play --profile spacebar
cargo run -p patingog-cli -- play --profile aurora
cargo run -p patingog-cli -- play --profile voltage
cargo run -p patingog-cli -- play --profile nuphy-halo75-v2
cargo run -p patingog-cli -- play --profile leobog-hi75
cargo run -p patingog-cli -- play --profile uhk-60
cargo run -p patingog-cli -- play --profile ps5-buttons
cargo run -p patingog-cli -- play --profile steam-deck-buttons
cargo run -p patingog-cli -- play --profile toggle-switch
cargo run -p patingog-cli -- play --profile gadget-buttons
cargo run -p patingog-cli -- play --profile arcade-buttons
```

Export a WAV preview:

```sh
cargo run -p patingog-cli -- preview --profile clicky
cargo run -p patingog-cli -- preview --profile linear --output linear.wav
cargo run -p patingog-cli -- preview --profile tactile --output tactile.wav
cargo run -p patingog-cli -- preview --profile bubble --output bubble.wav
cargo run -p patingog-cli -- preview --profile arcade --output arcade.wav
cargo run -p patingog-cli -- preview --profile aurora --output aurora.wav
cargo run -p patingog-cli -- preview --profile voltage --output voltage.wav
```

Run the live keyboard-to-audio listener (from the repository root):

```sh
cargo run --manifest-path apps/patingog-listener/Cargo.toml
cargo run --manifest-path apps/patingog-listener/Cargo.toml -- --profile tactile
```

The listener starts only when explicitly launched. Press Enter in its terminal
to stop monitoring. See [listener usage](apps/patingog-listener/README.md) for
platform permission and device-access requirements.

Launch the desktop preferences window:

```sh
cargo run --manifest-path apps/patingog-desktop/Cargo.toml
```

The desktop app saves preferences locally and connects them to the live keyboard/audio runtime. Its native tray menu can reopen the window, start or stop sounds, and quit. Closing the window hides the app in the tray. Monitoring starts only after an explicit Start action. See [desktop app setup](apps/patingog-desktop/README.md).

## Performance

See [performance baseline methodology](docs/performance.md) and run the bounded
input queue benchmark with:

```sh
cargo run -p patingog-input --example queue_bench --release
```

Queue throughput is not end-to-end keyboard-to-speaker latency. Hardware
measurements must be recorded separately using the documented loopback method.

## Project direction

1. **Sound engine:** synthesis primitives and switch profiles.
2. **Audio output:** low-latency playback and device handling.
3. **Input contract:** bounded press/release event transport, with no key identity or text.
4. **Platform adapters:** macOS, Windows, and Linux evdev adapters are integrated through the unified input manager, with device hot-plug handling and explicit monitoring lifecycle.
5. **Desktop app:** profile selection, live volume/mute, explicit monitoring lifecycle, and native system-tray controls.

The Linux adapter uses kernel evdev devices, so it is independent of X11 versus Wayland when the current user has device access. It checks for newly connected devices every 500 ms and removes devices that become unreadable. Only keyboard-like evdev devices are monitored; pointer devices and devices with mouse buttons are excluded.

## Privacy

PATINGOG must never capture or reconstruct typed text. Input adapters emit only the minimum key-action signal needed to trigger sound playback. No key history, text content, or keystrokes should be logged, stored, or transmitted.

## Documentation

- [Open-source licensing and distribution policy](docs/open-source-distribution-policy.md)
- [Architecture](docs/architecture.md)
- [Performance baseline](docs/performance.md)
- [Custom sound-pack manifests](docs/sound-packs.md)
- [Sound designer](docs/sound-designer.md)
- [Mechanical switch recording library and licensing](docs/recording-library.md)
- [Development setup](docs/development.md)
- [Offline audio benchmark](docs/offline-audio-benchmark.md)
- [Audio regression testing](docs/audio-regression-testing.md)
- [macOS notch and menu-bar visualizer design](docs/macos-visualizer-architecture.md)
- [Input manager usage](platforms/input-manager/README.md)
- [CI/CD and releases](docs/ci-cd.md)
- [Contributing](CONTRIBUTING.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Security policy](SECURITY.md)

## License

PATINGOG's original source code is dual-licensed under either the [MIT License](LICENSE-MIT) or [Apache License, Version 2.0](LICENSE-APACHE), at your option.

This source-code license does not automatically apply to sound recordings, artwork, fonts, screenshots, or other third-party assets. See the licensing policy for asset-specific requirements and current audit status.
