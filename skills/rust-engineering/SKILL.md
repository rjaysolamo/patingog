---
name: rust-engineering
description: Guidance for implementing or reviewing PATINGOG Rust code.
---

# Rust engineering skill

Use this skill when adding or reviewing Rust crates, APIs, tests, or internal architecture in PATINGOG.

## Principles

- Use `anyhow::Result<T>` as the standard return type for every fallible function.
- Use `anyhow::Context`, `anyhow::bail!`, and `anyhow::ensure!` to add context and report failures.
- Do not create custom error types, `Box<dyn Error>`, custom `Result` aliases, or use alternative error frameworks.
- Propagate failures with `?`; handle them explicitly at application boundaries.
- Avoid `unwrap()`, `expect()`, panic-based control flow, ignored errors, and unnecessary abstractions.
- Keep ownership, concurrency, and shutdown behavior explicit.
- Keep real-time audio callbacks bounded and free of blocking I/O.

## Validation

Run formatting, workspace check, Clippy with warnings denied, and workspace tests. Add focused tests for normal behavior, invalid input, failure paths, and regressions.

## Privacy

Never capture or reconstruct typed text. Do not log key characters or persist raw keyboard input. Expose only the minimum event data needed to trigger sound playback.
