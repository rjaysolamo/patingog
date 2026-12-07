# CI/CD

## Pull requests and pushes

The CI workflow validates JSON and Markdown on Ubuntu. It runs Rust formatting, compilation, Clippy with warnings denied, and tests on Linux, Windows, and macOS. Standalone platform adapters and the Dioxus desktop app have their own OS-specific checks.

Pull requests into `main` and pushes to `main` run the same checks. Workflow permissions are read-only unless a job needs more.

## Security checks

The security workflow runs on a schedule and on relevant pushes. It runs `cargo-audit` against the dependency graph. Dependabot proposes Cargo and GitHub Actions dependency updates weekly.

## Releases

Pushing a version tag matching `v*` starts the release workflow. It verifies and builds the Rust workspace on Linux, Windows, and macOS, then uploads build artifacts. A separate matrix builds the standalone Dioxus desktop app and uploads a compressed executable archive for each operating system.

The desktop archives are **unsigned build artifacts, not installers**. Linux builds require the documented GTK/WebKit runtime libraries. macOS builds are not signed or notarized, and Windows builds are not code-signed. Native app bundles/installers, signing, notarization, checksums, and GitHub Release asset publication remain future milestones.

## Required repository settings

For a protected default branch, configure GitHub branch rules to require CI checks, require pull requests, dismiss stale approvals when appropriate, and prevent force pushes. Do not make a workflow a required check until its name and first successful run are confirmed in GitHub.
