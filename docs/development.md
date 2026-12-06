# Development setup

## Requirements

- Git.
- Rust stable toolchain with `rustfmt` and `clippy`.
- A supported desktop operating system for platform-specific work.
- Native build tools required by the target platform.

## Local setup

```sh
git clone https://github.com/rjaysolamo/patingog.git
cd patingog
rustup show
```

## Generate a sound preview

```sh
cargo run -p patingog-cli -- preview --profile clicky
cargo run -p patingog-cli -- preview --profile tactile --output tactile.wav
cargo run -p patingog-cli -- preview --profile linear --output linear.wav
```

The CLI writes a 44.1 kHz, mono, 16-bit PCM WAV file. Open the generated file with your operating system's audio player.

## Devcontainer

Open the repository in Visual Studio Code and choose **Dev Containers: Reopen in Container**. The container provides a consistent Rust development environment. Access to host keyboard devices and native audio devices is not automatically granted inside a container; test global input capture and real audio playback on the host operating system.

## Quality checks

Run these commands before opening a pull request:

```sh
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

## Current limitations

The first milestone synthesizes sound samples and exports WAV previews. It does not yet provide real-time audio output or global keyboard event capture. Those are separate milestones so the shared engine stays independent of operating-system APIs.

See [CI/CD](ci-cd.md) for the automated pipeline.
