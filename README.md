# PATINGOG

**Mechanical sounds. Software freedom.**

PATINGOG is a free, open-source, Rust-powered mechanical keyboard sound engine for macOS, Windows, and Linux. It aims to bring customizable mechanical typing sounds to ordinary keyboards.

> **Early development:** The first Rust sound-synthesis engine and WAV preview CLI are implemented. Live audio playback, global keyboard input adapters, and the desktop application are not implemented yet.

## Current implementation

- Pure Rust sound synthesis in `patingog-core`.
- Linear, tactile, and clicky sound profiles.
- Press and release sound generation.
- CLI for exporting 16-bit PCM WAV previews.
- No keyboard text capture, storage, or network transmission.

## Try the sound generator

Requires the Rust stable toolchain.

```sh
cargo run -p patingog-cli -- preview --profile clicky
```

Choose another profile or output path:

```sh
cargo run -p patingog-cli -- preview --profile linear --output linear.wav
cargo run -p patingog-cli -- preview --profile tactile --output tactile.wav
```

The generated WAV file can be opened with your operating system's audio player.

## Workspace

```text
.
├── apps/
│   └── patingog-cli/       # Sound preview command-line application
├── crates/
│   └── patingog-core/      # Platform-independent sound synthesis
├── platforms/              # Planned OS-specific input adapters
├── docs/
├── skills/
├── .github/
└── .devcontainer/
```

## Project direction

1. **Sound engine:** synthesis primitives and switch profiles.
2. **Audio output:** low-latency playback and device handling.
3. **Input adapters:** privacy-preserving key press/release events for macOS, Windows, and supported Linux sessions.
4. **Desktop app:** profile selection, sound settings, and system-tray controls.

Linux input support will distinguish X11 from Wayland. We will not claim universal Wayland support where the desktop security model does not provide global keyboard monitoring.

## Privacy

PATINGOG must never capture or reconstruct typed text. Input adapters should emit only the minimum key-action signal needed to trigger sound playback. No key history, text content, or keystrokes should be logged, stored, or transmitted.

## Documentation

- [Architecture](docs/architecture.md)
- [Development setup](docs/development.md)
- [CI/CD and releases](docs/ci-cd.md)
- [Contributing](CONTRIBUTING.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Security policy](SECURITY.md)

## License

The project license will be finalized before the first public source-code release.
