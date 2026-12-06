# CI/CD

## Pull requests and pushes

The CI workflow validates JSON and Markdown on Ubuntu. When a Cargo workspace exists, it runs Rust formatting, workspace compilation, Clippy across all targets with warnings denied, and workspace tests on Linux, Windows, and macOS runners.

Pull requests into `main` and pushes to `main` run the same checks. Workflow permissions are read-only unless a job needs more.

## Security checks

The security workflow runs on a schedule and on relevant pushes. Once a Cargo lockfile exists, it installs and runs `cargo-audit` against the dependency graph. Dependabot proposes Cargo and GitHub Actions dependency updates weekly.

## Releases

Pushing a version tag matching `v*` starts the release workflow. It verifies and builds the Rust workspace on Linux, Windows, and macOS, then uploads one build artifact per operating system. This initial pipeline does not yet produce signed platform installers; packaging, notarization, code signing, checksums, and release assets will be added when application targets are defined.

## Required repository settings

For a protected default branch, configure GitHub branch rules to require the CI workflow checks, require pull requests, dismiss stale approvals when appropriate, and prevent force pushes. Do not make a workflow a required check until its name and first successful run are confirmed in GitHub.
