# Agent Guide

This file defines the working rules for AI agents and automated contributors
in the PATINGOG repository. Follow it together with
`CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, and `SECURITY.md`.

## 1. Start Here

Before changing code:

1. Read `README.md` and this guide.
2. Read `CONTRIBUTING.md` and `CODE_OF_CONDUCT.md`.
3. Read `SECURITY.md` before touching security-sensitive behavior.
4. Read the relevant architecture and platform documentation under `docs/`.
5. Inspect the target crate, its callers, tests, and related issues or pull
   requests.
6. Check the repository state and current CI configuration.

Do not assume an issue report is correct until the implementation and tests
have been inspected. Check for existing fixes and duplicate issues or pull
requests before proposing new work.

## 2. Project Principles

- Keep changes small, focused, and directly related to the task.
- Prefer clear, idiomatic Rust over clever or over-engineered abstractions.
- Preserve existing public APIs unless the task explicitly requires a change.
- Keep shared behavior in shared Rust crates and operating-system APIs in
  their platform adapters.
- Do not claim a platform or feature is supported without implementation and
  relevant CI coverage.
- Update documentation when behavior, configuration, permissions, or setup
  changes.
- Do not add dependencies without a concrete need and a clear explanation.
- Avoid unrelated formatting, refactoring, renaming, and generated-file churn.

## 3. Privacy and Input Safety

PATINGOG is an audio application, not a keyboard logger.

- Never capture, reconstruct, store, log, or transmit typed text.
- Process only the minimum input signal required to trigger audio playback.
- Do not add key history, text content, application context, or user-typing
  telemetry.
- Keep queues bounded and callbacks non-blocking.
- Preserve explicit monitoring start and stop behavior.
- Stop monitoring cleanly and release resources and queued events.
- Validate platform input before forwarding it to shared runtime code.
- Fail closed for unknown or invalid input data.

Any proposal that changes the input privacy boundary requires explicit
documentation, tests, and review before implementation.

## 4. Rust Standards

### Language and toolchain

The repository uses:

- Rust stable, selected by `rust-toolchain.toml`.
- Rust edition 2024.
- Minimum supported Rust version (MSRV): 1.88, as declared in the root
  `Cargo.toml`.
- `rustfmt` and `clippy`, installed by the toolchain configuration.

Do not raise the MSRV or change the toolchain policy without a task-specific
reason and corresponding CI consideration.

### Errors and control flow

- Use `anyhow::Result<T>` for fallible project functions, consistent with
  the repository's current convention.
- Add useful context with `anyhow::Context`.
- Use `anyhow::bail!` and `anyhow::ensure!` for clear failure paths.
- Propagate errors with `?`; handle them explicitly at application
  boundaries.
- Avoid production `unwrap()`, `expect()`, and panic-based control flow.
- Do not silently discard errors.
- Do not introduce custom error frameworks, custom `Result` aliases, or
  `Box<dyn Error>` without an approved design reason.

### Safety and maintainability

- Respect the workspace lint that forbids unsafe Rust in workspace crates.
- Do not add `unsafe` to shared code. If platform FFI makes it unavoidable,
  isolate the smallest possible unsafe boundary, document its safety
  invariants, and add tests where practical.
- Do not add blanket lint suppressions such as `allow(dead_code)`.
- Remove unused variables, imports, dependencies, and unreachable code.
- Prefer explicit validation and bounded resource use.
- Keep platform-specific behavior behind the existing adapter boundaries.

## 5. Rust Workspace and Tooling

The root workspace is declared in `Cargo.toml`. The repository also contains
standalone manifests for platform adapters and application frontends. The root
workspace commands do not replace checks for those standalone manifests.

### Toolchain setup

The repository toolchain file installs the required components:

```sh
rustup show
rustup component list --installed
```

If needed, install the components with:

```sh
rustup component add rustfmt clippy
```

### Root workspace checks

Run these commands from the repository root:

```sh
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

### Standalone manifest checks

CI separately checks these manifests. Run the relevant set when changing one
of them; run all of them for broad platform or integration changes.

```sh
cargo fmt --manifest-path platforms/macos-input/Cargo.toml -- --check
cargo check --manifest-path platforms/macos-input/Cargo.toml
cargo clippy --manifest-path platforms/macos-input/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path platforms/macos-input/Cargo.toml

cargo fmt --manifest-path platforms/windows-input/Cargo.toml -- --check
cargo check --manifest-path platforms/windows-input/Cargo.toml
cargo clippy --manifest-path platforms/windows-input/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path platforms/windows-input/Cargo.toml

cargo fmt --manifest-path platforms/linux-input/Cargo.toml -- --check
cargo check --manifest-path platforms/linux-input/Cargo.toml
cargo clippy --manifest-path platforms/linux-input/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path platforms/linux-input/Cargo.toml

cargo fmt --manifest-path platforms/input-manager/Cargo.toml -- --check
cargo check --manifest-path platforms/input-manager/Cargo.toml
cargo clippy --manifest-path platforms/input-manager/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path platforms/input-manager/Cargo.toml

cargo fmt --manifest-path apps/patingog-listener/Cargo.toml -- --check
cargo check --manifest-path apps/patingog-listener/Cargo.toml
cargo clippy --manifest-path apps/patingog-listener/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path apps/patingog-listener/Cargo.toml

cargo fmt --manifest-path apps/patingog-desktop/Cargo.toml -- --check
cargo check --manifest-path apps/patingog-desktop/Cargo.toml
cargo clippy --manifest-path apps/patingog-desktop/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path apps/patingog-desktop/Cargo.toml
```

Platform-specific checks should run on their matching operating systems.
Linux audio and desktop builds may require the native development packages
documented in the CI workflow.

### Security and repository checks

When changing dependencies, review the lockfile and run the dependency audit
when the tool is available:

```sh
cargo audit
```

For repository-wide changes, also validate JSON and Markdown using the same
configuration as CI:

```sh
find . -type f -name '*.json' -not -path './.git/*' -print0 |
  while IFS= read -r -d '' file; do
    python -m json.tool "$file" >/dev/null || exit 1
  done
```

Markdown is checked in CI with `.markdownlint-cli2.jsonc`. Follow the
repository's configured rules rather than introducing a separate style.

Do not claim a check passed unless it was actually run and its result was
observed. If a platform cannot be tested locally, state that clearly and rely
on the corresponding CI job for verification.

## 6. Tests

- Add or update focused tests for every behavior change.
- Cover invalid input, boundary conditions, failure paths, and cleanup.
- Add regression tests for confirmed bugs.
- Keep tests deterministic and independent of real hardware where possible.
- Do not weaken or delete tests merely to make CI pass.
- Separate unit-test evidence from native hardware or permission testing.

## 7. Platform and Audio Changes

- Keep OS-specific APIs inside the matching platform adapter.
- Preserve a consistent lifecycle across start, stop, errors, and device
  disconnects.
- Do not block input callbacks on audio work or unbounded operations.
- Keep audio queues and voice allocation bounded.
- Handle device loss and recovery explicitly; do not silently switch behavior.
- Document required permissions and native system dependencies.
- Do not report hardware latency or device compatibility without actual
  measurements on the relevant hardware and operating system.

## 8. Dependencies and Assets

- Prefer existing dependencies and standard-library functionality.
- Explain new direct dependencies and verify that they are maintained and
  compatible with the project license policy.
- Do not assume the source-code license covers audio, images, fonts, icons,
  screenshots, or recordings.
- Before adding an asset, record its creator, source, exact license,
  attribution requirements, and redistribution permission.
- Do not add assets with unknown provenance or unclear rights.

See `docs/open-source-distribution-policy.md` and the asset provenance
documentation for the current project policy.

## 9. Git and Pull Request Workflow

- Check open issues and pull requests before starting substantial work.
- Use a focused branch with a descriptive name.
- Keep each change reviewable and avoid unrelated edits.
- Never commit secrets, credentials, local machine files, or generated build
  output.
- Describe what changed, why it changed, and the evidence gathered.
- List commands that passed and identify checks that were not run.
- Do not state that CI is green until all required checks have completed
  successfully.
- Do not merge while required checks are failing or pending.

A pull request description should include:

- **What and why:** the problem and the focused solution.
- **Verified:** tests and checks actually completed.
- **Not verified:** platform, hardware, or other checks not performed.
- **Checklist:** documentation, tests, privacy, and compatibility review.

## 10. Completion Standard

A task is ready for review when:

- The change addresses the stated issue without unrelated scope.
- Relevant tests and documentation are updated.
- Formatting, checks, Clippy, and tests have been run where applicable.
- Privacy and platform boundaries remain intact.
- Limitations and unverified behavior are stated honestly.
