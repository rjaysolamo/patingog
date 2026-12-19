# PATINGOG Agent Guide

> **Purpose:** Establish consistent engineering, security, and delivery standards
> for AI agents and automated contributors working in this repository.

This guide supplements `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, and
`SECURITY.md`. If guidance conflicts, follow the repository's formal policies
and the task-specific direction from maintainers.

## 1. Repository Orientation

Review the relevant project context before making changes.

| Step | Required action |
| --- | --- |
| Project overview | Read `README.md` and this guide. |
| Contribution rules | Read `CONTRIBUTING.md` and `CODE_OF_CONDUCT.md`. |
| Security-sensitive work | Read `SECURITY.md` before changing security behavior or reporting a vulnerability. |
| Architecture | Review the relevant design and platform documentation under `docs/`. |
| Implementation | Inspect the target crate, callers, tests, and related code paths. |
| Existing work | Check current issues, pull requests, branches, and CI configuration for duplicates or existing fixes. |

Do not accept an issue report as proof of a defect. Reproduce or trace the
reported behavior through the implementation and tests before proposing a fix.

## 2. Engineering Principles

| Principle | Expected practice |
| --- | --- |
| Focused scope | Make the smallest complete change that solves the stated problem. |
| Simplicity | Prefer clear, idiomatic Rust over clever or over-engineered abstractions. |
| Compatibility | Preserve existing public APIs unless the task requires a documented change. |
| Architecture | Keep shared behavior in shared Rust crates and operating-system APIs in platform adapters. |
| Evidence | Do not claim a feature or platform is supported without implementation and relevant CI coverage. |
| Documentation | Update documentation when behavior, configuration, permissions, or setup changes. |
| Dependencies | Add dependencies only when necessary; explain the need and evaluate maintenance and licensing. |
| Reviewability | Avoid unrelated formatting, refactoring, renaming, and generated-file churn. |

## 3. Privacy and Input Security

PATINGOG is an audio application, not a keyboard logger. Privacy requirements
are architectural constraints, not optional implementation details.

| Area | Mandatory requirement |
| --- | --- |
| Typed text | Never capture or reconstruct characters or typed text. |
| Data collection | Do not collect application context, typing telemetry, or key history. |
| Persistence | Do not store or log keyboard input data. |
| Network | Never transmit keyboard input data. |
| Event content | Process only the minimum input signal required to trigger audio playback. |
| Queues | Keep event queues bounded and input callbacks non-blocking. |
| Lifecycle | Preserve explicit monitoring start and stop behavior; release resources and queued events on stop. |
| Validation | Validate platform input before forwarding it to shared runtime code; fail closed for unknown or invalid data. |

Any proposal that changes the input privacy boundary requires explicit
documentation, focused tests, and maintainer review before implementation.

## 4. Rust Development Standards

### 4.1 Toolchain and language baseline

| Setting | Repository standard |
| --- | --- |
| Toolchain | Rust stable, selected by `rust-toolchain.toml`. |
| Edition | Rust 2024. |
| MSRV | Rust 1.88, declared in the root `Cargo.toml`. |
| Formatting | `rustfmt`, configured by `rustfmt.toml`. |
| Linting | `clippy`, installed through the repository toolchain configuration. |

Do not raise the MSRV or change the toolchain policy without a task-specific
reason and corresponding CI consideration.

### 4.2 Error handling

| Situation | Required approach |
| --- | --- |
| Fallible functions | Use `anyhow::Result<T>`, consistent with the current project convention. |
| Error context | Add actionable context with `anyhow::Context`. |
| Validation failures | Use `anyhow::bail!` and `anyhow::ensure!` where appropriate. |
| Propagation | Use `?`; handle errors explicitly at application boundaries. |
| Production failures | Avoid `unwrap()`, `expect()`, and panic-based control flow. |
| Lost errors | Do not silently discard errors. |
| Error frameworks | Do not introduce custom error frameworks, custom `Result` aliases, or `Box<dyn Error>` without an approved design reason. |

### 4.3 Safety and maintainability

| Area | Required approach |
| --- | --- |
| Unsafe Rust | Respect the workspace lint that forbids unsafe Rust in workspace crates. |
| Platform FFI | If unavoidable, isolate the smallest possible unsafe boundary, document safety invariants, and test it where practical. |
| Lint suppressions | Do not add blanket suppressions such as `allow(dead_code)`. |
| Code hygiene | Remove unused variables, imports, dependencies, and unreachable code. |
| Validation | Prefer explicit validation, bounded resource use, and fail-closed behavior. |
| Platform boundaries | Keep operating-system-specific behavior inside the existing adapter boundaries. |

## 5. Rust Tooling and Verification

The root `Cargo.toml` defines the workspace. The repository also has standalone
manifests for platform adapters and application frontends. Root workspace
commands do not replace checks for those standalone packages.

### 5.1 Toolchain setup

The repository's `rust-toolchain.toml` selects stable Rust and installs
`rustfmt` and `clippy`.

Inspect the active toolchain:

```sh
rustup show
rustup component list --installed
```

Install the required components if they are missing:

```sh
rustup component add rustfmt clippy
```

### 5.2 Root workspace checks

Run from the repository root:

| Check | Command |
| --- | --- |
| Formatting | `cargo fmt --all -- --check` |
| Compile workspace | `cargo check --workspace --locked` |
| Clippy | `cargo clippy --workspace --all-targets --locked -- -D warnings` |
| Tests | `cargo test --workspace --locked` |

Equivalent command sequence:

```sh
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

### 5.3 Standalone manifests

CI checks these packages independently. Run the relevant group when changing
a package; run all groups for broad platform or integration changes.

| Package | Manifest |
| --- | --- |
| macOS input adapter | `platforms/macos-input/Cargo.toml` |
| Windows input adapter | `platforms/windows-input/Cargo.toml` |
| Linux input adapter | `platforms/linux-input/Cargo.toml` |
| Unified input manager | `platforms/input-manager/Cargo.toml` |
| Live listener | `apps/patingog-listener/Cargo.toml` |
| Desktop application | `apps/patingog-desktop/Cargo.toml` |

For each relevant manifest, run formatting, compilation, Clippy, and tests:

```sh
cargo fmt --manifest-path <MANIFEST> -- --check
cargo check --manifest-path <MANIFEST>
cargo clippy --manifest-path <MANIFEST> --all-targets -- -D warnings
cargo test --manifest-path <MANIFEST>
```

Replace `<MANIFEST>` with the exact path from the table above. Run
platform-specific checks on their matching operating systems. Linux audio
and desktop builds may require native development packages documented in
the CI workflow.

### 5.4 Security and repository checks

| Change type | Verification |
| --- | --- |
| Dependency changes | Review `Cargo.lock` and run `cargo audit` when available. |
| JSON changes | Validate changed JSON files with `python -m json.tool`. |
| Markdown changes | Follow `.markdownlint-cli2.jsonc` and the repository Markdown CI job. |
| Platform changes | Run the matching platform CI jobs and document unavailable hardware tests. |

Dependency audit command:

```sh
cargo audit
```

Validate JSON files repository-wide when appropriate:

```sh
find . -type f -name '*.json' -not -path './.git/*' -print0 |
  while IFS= read -r -d '' file; do
    python -m json.tool "$file" >/dev/null || exit 1
  done
```

Do not claim a check passed unless it was actually run and its result was
observed. If a platform cannot be tested locally, state that limitation and
identify the corresponding CI job as pending verification.

## 6. Testing Standards

| Test concern | Expectation |
| --- | --- |
| Behavior changes | Add or update focused tests for each behavior change. |
| Invalid inputs | Cover validation failures and malformed or unsupported input. |
| Boundaries | Test limits, edge cases, and resource constraints. |
| Failure paths | Verify error propagation and cleanup behavior. |
| Regression | Add a regression test for each confirmed bug when practical. |
| Determinism | Keep tests independent of real hardware where possible. |
| Test integrity | Never weaken or delete tests merely to make CI pass. |
| Evidence | Distinguish unit-test results from native hardware and permission testing. |

## 7. Platform and Audio Engineering

| Area | Required practice |
| --- | --- |
| OS integration | Keep operating-system APIs inside the matching platform adapter. |
| Lifecycle | Preserve consistent start, stop, error, and device-disconnect behavior. |
| Input callbacks | Do not block callbacks on audio work or unbounded operations. |
| Resource limits | Keep audio queues and voice allocation bounded. |
| Device recovery | Handle device loss and recovery explicitly; do not silently change behavior. |
| Permissions | Document required operating-system permissions and native dependencies. |
| Performance claims | Do not claim hardware latency or device compatibility without measurements on the relevant hardware and operating system. |

## 8. Dependencies, Licensing, and Assets

| Area | Required practice |
| --- | --- |
| Existing dependencies | Prefer current dependencies and standard-library functionality. |
| New dependencies | Explain the need and verify maintenance, compatibility, and license terms. |
| Source license | Do not assume the source-code license applies to third-party media. |
| Asset provenance | Record each asset's creator, source, exact license, attribution requirements, and redistribution permission. |
| Unclear rights | Do not add assets with unknown provenance or unclear redistribution rights. |

Refer to `docs/open-source-distribution-policy.md` and the asset provenance
documentation for the current project policy.

## 9. Git and Pull Request Workflow

| Stage | Required practice |
| --- | --- |
| Before work | Check open issues and pull requests for existing fixes and duplicates. |
| Branching | Use a focused branch with a descriptive name. |
| Scope | Keep each change reviewable and avoid unrelated edits. |
| Repository hygiene | Never commit secrets, credentials, local machine files, or generated build output. |
| Reporting | Explain what changed, why it changed, and what evidence was gathered. |
| Verification | List commands that passed and identify checks that were not run. |
| CI status | Do not call CI green until all required checks have completed successfully. |
| Merging | Do not merge while required checks are failing or pending. |

Every pull request description should include:

| Section | Content |
| --- | --- |
| **What and why** | The problem and the focused solution. |
| **Verified** | Tests and checks actually completed. |
| **Not verified** | Platform, hardware, or other checks not performed. |
| **Checklist** | Documentation, tests, privacy, and compatibility review. |

## 10. Definition of Done

A task is ready for review only when the applicable criteria below are met.

| Criterion | Completion evidence |
| --- | --- |
| Scope | The change solves the stated problem without unrelated modifications. |
| Tests and docs | Relevant tests and documentation are updated. |
| Quality checks | Formatting, compilation, Clippy, and tests have been run where applicable. |
| Privacy and safety | Input privacy and platform boundaries remain intact. |
| Transparency | Limitations and unverified behavior are stated honestly. |
| Review readiness | The diff is focused, understandable, and ready for maintainer review. |
