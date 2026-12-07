# CI/CD

## Pull requests and pushes

The CI workflow validates JSON and Markdown on Ubuntu. It runs Rust formatting, compilation, Clippy with warnings denied, and tests on Linux, Windows, and macOS. Standalone platform adapters and the Dioxus desktop app have their own OS-specific checks.

Pull requests into `main` and pushes to `main` run the same checks. Workflow permissions are read-only unless a job needs more.

## Security checks

The security workflow runs on a schedule and on relevant pushes. It runs `cargo-audit` against the dependency graph. Dependabot proposes Cargo and GitHub Actions dependency updates weekly.

## Releases

Pushing a version tag matching `v*` starts the release workflow. It verifies and builds the Rust workspace on Linux, Windows, and macOS. A separate native-platform matrix uses the Dioxus CLI bundler to produce a Linux Debian package, Windows MSI installer, and macOS DMG disk image. Each package is uploaded as a GitHub Actions artifact. Once every workspace build and installer job succeeds for a version tag, a least-privilege publish job creates a GitHub Release with generated release notes and attaches all build and installer artifacts. It also publishes a `SHA256SUMS` manifest so downloaded files can be integrity-checked.

The first installer builds are unsigned: macOS is not notarized and Windows is not code-signed. Users may see operating-system security warnings. Signing, notarization, AppImage/RPM packages, checksums, and publishing assets directly to GitHub Releases remain future work. Test packages on clean machines before recommending public installation.

## Required repository settings

For a protected default branch, configure GitHub branch rules to require CI checks, require pull requests, dismiss stale approvals when appropriate, and prevent force pushes. Do not make a workflow a required check until its name and first successful run are confirmed in GitHub.
