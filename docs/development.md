# Development setup

## Requirements

- Git.
- Rust stable toolchain with rustfmt and clippy.
- A supported desktop operating system for platform-specific work.
- Native build tools required by the target platform.
- Linux builds require ALSA development headers (libasound2-dev on Debian/Ubuntu).
- Linux input monitoring requires read access to the relevant `/dev/input/event*` devices. Do not run PATINGOG as root to bypass device permissions.

## Local setup

```sh
git clone https://github.com/rjaysolamo/patingog.git
cd patingog
rustup show
```

## Play a sound

Connect an audio output device, then run:

```sh
cargo run -p patingog-cli -- play --profile clicky
cargo run -p patingog-cli -- play --profile tactile
cargo run -p patingog-cli -- play --profile linear
cargo run -p patingog-cli -- play --profile tak-ta-tak
cargo run -p patingog-cli -- play --profile marble
cargo run -p patingog-cli -- play --profile rain
cargo run -p patingog-cli -- play --profile pop
cargo run -p patingog-cli -- play --profile ceramic
cargo run -p patingog-cli -- play --profile spacebar
```

The play command opens the default audio output, triggers one press and one release sound, and exits after playback. The audio crate itself keeps a persistent stream alive and exposes non-blocking trigger calls for future keyboard adapters.

## Export a WAV preview

```sh
cargo run -p patingog-cli -- preview --profile clicky
cargo run -p patingog-cli -- preview --profile tactile --output tactile.wav
cargo run -p patingog-cli -- preview --profile linear --output linear.wav
cargo run -p patingog-cli -- preview --profile tak-ta-tak --output tak-ta-tak.wav
cargo run -p patingog-cli -- preview --profile bubble --output bubble.wav
cargo run -p patingog-cli -- preview --profile arcade --output arcade.wav
```

The CLI writes a 44.1 kHz, mono, 16-bit PCM WAV file.

## Devcontainer

Open the repository in Visual Studio Code and choose **Dev Containers: Reopen in Container**. The container includes common audio development libraries. Access to host audio devices is not automatically granted inside a container; test real playback on the host operating system.

## Quality checks

Run these commands before opening a pull request:

```sh
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

## Linux input adapter

The standalone adapter can be checked and tested with:

```sh
cargo fmt --manifest-path platforms/linux-input/Cargo.toml -- --check
cargo check --manifest-path platforms/linux-input/Cargo.toml
cargo clippy --manifest-path platforms/linux-input/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path platforms/linux-input/Cargo.toml
```

The adapter reads kernel evdev devices available to the current user. On distributions that restrict `/dev/input`, configure an appropriate least-privilege input group or device ACL using your distribution's documented mechanism. Do not make input devices world-readable. The adapter never grabs devices. It enumerates devices only at startup, so restart it after connecting a new keyboard. Since the privacy contract intentionally avoids inspecting event codes or device names, other EV_KEY devices (for example, mouse buttons) may also trigger sounds.

## Current limitations

PATINGOG can synthesize and play sound previews through the default audio device. The desktop control panel is available as a standalone Dioxus application and connects the sound catalog to the local keyboard/audio runtime. Its keyboard visualizer currently shows a decorative layout, selected sound profile, and monitoring lifecycle only. It does not highlight individual keys or display typed characters. Position-aware highlighting remains disabled until the privacy design in the E-003 issue is reviewed and implemented. Platform permission prompts and device access still depend on the operating system and the active user's configuration.

See [CI/CD](ci-cd.md) for the automated pipeline.
