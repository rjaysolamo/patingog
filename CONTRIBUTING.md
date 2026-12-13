# Contributing to PATINGOG

Thanks for helping make PATINGOG useful to keyboard users and Rust developers.

## Before you start

1. Read the [Code of Conduct](CODE_OF_CONDUCT.md).
2. Check existing issues and pull requests before starting substantial work.
3. For a large change, open an issue first so the design can be discussed.
4. Keep changes focused and explain the problem they solve.

## Development workflow

1. Fork the repository and create a focused branch from `main`.
2. Make the smallest complete change that solves the problem.
3. Add or update tests and documentation.
4. Run the checks listed below.
5. Open a pull request using the repository template.

Use descriptive branch names such as `feat/audio-profiles`, `fix/input-cleanup`, or `docs/linux-setup`.

## Required checks

When the Rust workspace is present, run:

```sh
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

For documentation-only changes, check Markdown formatting and verify links and code examples where practical. CI is the final source of truth for required checks.

## Rust contribution expectations

- Use `anyhow::Result<T>` as the standard return type for fallible functions across workspace crates.
- Use `anyhow::Context`, `anyhow::bail!`, and `anyhow::ensure!` to add useful context and report failures.
- Do not introduce custom error types, `Box<dyn Error>`, alternate error frameworks, or custom `Result` aliases.
- Propagate errors with `?`; handle errors explicitly at application boundaries.
- Avoid `unwrap()`, `expect()`, and panic-based control flow in production code.
- Do not add unused code, blanket lint suppressions, or unnecessary dependencies.
- Keep platform-specific code behind clear platform boundaries.
- Add tests for behavior, edge cases, and regressions.
- Never capture, log, persist, or transmit the characters users type. PATINGOG should process only the minimum key-event data needed to trigger audio.

## Accessibility review

For desktop UI changes, verify keyboard-only navigation, visible focus, meaningful accessible names for controls, text-based status feedback, and reduced-motion behavior. Prefer native buttons, inputs, labels, and selects over clickable generic elements. Keep Stop and Mute controls clearly named and easy to reach. Do not rely on color or animation alone to communicate state.

The desktop app respects the operating system's `prefers-reduced-motion` setting and suppresses nonessential CSS animation and transitions when reduced motion is requested.

## Licensing and third-party assets

PATINGOG-authored source code is dual-licensed under MIT OR Apache-2.0. By intentionally submitting a contribution for inclusion, you agree that the contribution is offered under those same terms, unless you clearly state otherwise at the time of submission.

Do not assume that the source-code license covers recordings, images, fonts, or other media. Before proposing a bundled asset, include its creator, source, exact license, attribution requirements, and confirmation that redistribution is permitted. Do not submit assets with unclear provenance or rights. See the [open-source licensing and distribution policy](docs/open-source-distribution-policy.md).

## Pull requests

A pull request should include a concise problem statement, implementation summary, tests and commands run, documentation updates, and platform-specific behavior or permissions.

Keep pull requests reviewable. Do not combine unrelated refactors with feature work.

## Reporting vulnerabilities

Do not report security vulnerabilities in public issues. Follow [SECURITY.md](SECURITY.md).
