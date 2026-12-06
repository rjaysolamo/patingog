# PATINGOG

**Mechanical sounds. Software freedom.**

PATINGOG is a free, open-source, Rust-powered mechanical keyboard sound engine for macOS, Windows, and Linux. It aims to bring customizable mechanical typing sounds to ordinary keyboards.

> **Early development:** Sound synthesis, WAV export, real-time audio playback, the privacy-safe input contract, and isolated macOS and Windows keyboard adapters are implemented. The macOS adapter requires explicit Input Monitoring permission. The Windows adapter uses a low-level keyboard hook in an interactive desktop session. Linux adapters and the desktop application are not implemented yet.

## Current implementation

- Pure Rust sound synthesis in patingog-core.
- Linear, tactile, and clicky sound profiles.
- Press and release sound generation.
- CLI for exporting 16-bit PCM WAV previews.
- Persistent low-latency audio output through CPAL.
- Eight overlapping playback voices for quick repeated triggers.
- patingog-input bounded event queue carrying press/release actions only.
- patingog-runtime event loop connecting input actions to matching audio playback, with clean channel-disconnect shutdown.
- macOS 10.15+ listen-only keyboard event tap; forwards only press/release actions after explicit Input Monitoring permission.
- Windows low-level keyboard hook; checks only key-down/key-up message types and never reads the event payload.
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
```

Export a WAV preview:

```sh
cargo run -p patingog-cli -- preview --profile clicky
cargo run -p patingog-cli -- preview --profile linear --output linear.wav
cargo run -p patingog-cli -- preview --profile tactile --output tactile.wav
```

## Workspace

```text
.
├── apps/
│   └── patingog-cli/       # Playback and WAV preview commands
├── crates/
│   ├── patingog-core/      # Platform-independent sound synthesis
│   ├── patingog-audio/     # CPAL audio-device output
│   ├── patingog-input/     # Privacy-safe keyboard event contract
│   └── patingog-runtime/   # Input-to-audio event loop
├── platforms/
│   ├── macos-input/        # Isolated macOS Core Graphics event-tap adapter
│   └── windows-input/     # Isolated Windows low-level keyboard hook
├── docs/
├── skills/
├── .github/
└── .devcontainer/
```

## Project direction

1. **Sound engine:** synthesis primitives and switch profiles.
2. **Audio output:** low-latency playback and device handling.
3. **Input contract:** bounded press/release event transport, with no key identity or text.
4. **Platform adapters:** macOS and Windows adapters implemented; supported Linux sessions planned.
5. **Desktop app:** profile selection, sound settings, and system-tray controls.

Linux input support will distinguish X11 from Wayland. We will not claim universal Wayland support where the desktop security model does not provide global keyboard monitoring.

## Privacy

PATINGOG must never capture or reconstruct typed text. Input adapters emit only the minimum key-action signal needed to trigger sound playback. No key history, text content, or keystrokes should be logged, stored, or transmitted.

## Documentation

- [Architecture](docs/architecture.md)
- [Development setup](docs/development.md)
- [CI/CD and releases](docs/ci-cd.md)
- [Contributing](CONTRIBUTING.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Security policy](SECURITY.md)

## License

The project license will be finalized before the first public source-code release.
