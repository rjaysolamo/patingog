---
name: rust-engineering
description: Guidance for implementing and reviewing PATINGOG Rust code.
---

# Rust engineering skill

Use this skill when adding or reviewing Rust crates, APIs, tests, or internal architecture in PATINGOG.

## Principles

- Prefer small, explicit, idiomatic Rust APIs.
- Use typed errors and propagate failures; do not use `unwrap()`, `expect()`, or panic-based control flow in production paths.
- Avoid unused items, unnecessary abstractions, blanket lint suppressions, and dependencies without a clear need.
- Keep ownership, concurrency, and shutdown behavior explicit.
- Keep real-time audio callbacks bounded and free of blocking I/O.

## Validation

Run formatting, workspace check, Clippy with warnings denied, and workspace tests. Add focused tests for normal behavior, invalid input, failure paths, and regressions.

## Privacy

Never capture or reconstruct typed text. Do not log key characters or persist raw keyboard input. Expose only the minimum event data needed to trigger sound playback.
