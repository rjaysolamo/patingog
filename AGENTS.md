# Repository guidance

- Read `README.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, and relevant files under `docs/` before making changes.
- Keep the architecture cross-platform: shared behavior belongs in Rust crates; OS APIs belong in platform adapters.
- Do not collect, store, log, or transmit typed text. Handle only the minimum key-event information required to trigger sound playback.
- Use `anyhow::Result<T>` as the only project-level error return type for fallible Rust functions.
- Use `anyhow::Context`, `anyhow::bail!`, and `anyhow::ensure!` for error context and validation.
- Do not introduce custom error types, `Box<dyn Error>`, alternate error frameworks, or custom `Result` aliases.
- Propagate errors with `?`; avoid `unwrap()`, `expect()`, panic-based control flow, and silently discarded errors.
- Add tests for new behavior and regressions; update documentation when behavior or setup changes.
- Do not add dependencies without explaining why they are needed.
- Run formatting, check, Clippy with warnings denied, and tests before proposing a change whenever a Cargo workspace exists.
- Never claim a platform is supported until its implementation and CI coverage exist.
- Follow the contribution and security policies.
