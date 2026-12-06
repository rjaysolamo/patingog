# Development setup

## Requirements

- Git.
- Rust stable toolchain with `rustfmt` and `clippy`.
- A supported desktop operating system for platform-specific work.
- Native build tools required by the target platform.

The repository currently contains project and tooling documentation. The Rust workspace and executable targets will be added as implementation begins.

## Local setup

```sh
git clone https://github.com/rjaysolamo/patingog.git
cd patingog
rustup show
```

The repository includes a `rust-toolchain.toml` so rustup can select the stable toolchain and required components.

## Devcontainer

Open the repository in Visual Studio Code and choose **Dev Containers: Reopen in Container**. The container provides a consistent Rust development environment. Access to host keyboard devices and native audio devices is not automatically granted inside a container; test global input capture and real audio playback on the host operating system.

## Quality checks

Once the Rust workspace is added:

```sh
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

See [CI/CD](ci-cd.md) for the automated pipeline.
