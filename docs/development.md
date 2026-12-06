# Development setup

## Requirements

- Git.
- Rust stable toolchain with rustfmt and clippy.
- A supported desktop operating system for platform-specific work.
- Native build tools required by the target platform.
- Linux builds require ALSA development headers (libasound2-dev on Debian/Ubuntu).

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
```

The play command opens the default audio output, triggers one press and one release sound, and exits after playback. The audio crate itself keeps a persistent stream alive and exposes non-blocking trigger calls for future keyboard adapters.

## Export a WAV preview

```sh
cargo run -p patingog-cli -- preview --profile clicky
cargo run -p patingog-cli -- preview --profile tactile --output tactile.wav
cargo run -p patingog-cli -- preview --profile linear --output linear.wav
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

## Current limitations

PATINGOG can now synthesize and play a sound preview through the default audio device. Global keyboard event capture, OS permissions, sound configuration, and the desktop application remain future milestones.

See [CI/CD](ci-cd.md) for the automated pipeline.
