# CI/CD

## Pull requests and pushes

The CI workflow validates JSON and Markdown on Ubuntu. It runs Rust formatting, compilation, Clippy with warnings denied, and tests on Linux, Windows, and macOS. Standalone platform adapters and the Dioxus desktop app have their own OS-specific checks.

Pull requests into `main` and pushes to `main` run the same checks. Workflow permissions are read-only unless a job needs more.

## Security checks

The security workflow runs on a schedule and on relevant pushes. It runs `cargo-audit` against the dependency graph. Dependabot proposes Cargo and GitHub Actions dependency updates weekly.

## Releases

The release workflow runs on pushes to `main` when application, crate, platform-adapter, asset, workspace, or release-workflow files change, and it can also be started manually with `workflow_dispatch`. Each run verifies and builds the Rust workspace on Linux, Windows, and macOS. A separate native-platform matrix uses the Dioxus CLI bundler to produce a Linux Debian package, Windows MSI installer, and macOS DMG disk image. Once every build and installer job succeeds, a least-privilege publish job creates a GitHub Release named with the workflow run number, attaches the build and installer artifacts, and publishes a `SHA256SUMS` manifest.

The publish job also generates signed GitHub artifact attestations for the release files using Sigstore-backed short-lived signing. This provides verifiable build provenance; it is **not** macOS application code signing, Apple notarization, or Windows Authenticode signing. No long-lived signing private key is stored in the repository. Artifact attestations are available for public repositories on current GitHub plans.

Verify a downloaded artifact's checksum on macOS or Linux from the directory containing `SHA256SUMS`:

```sh
shasum -a 256 -c SHA256SUMS
```

On Windows PowerShell, compare the output of `Get-FileHash -Algorithm SHA256 <file>` with the matching entry in `SHA256SUMS`. Verify provenance with the GitHub CLI:

```sh
gh attestation verify <artifact-path> --repo rjaysolamo/patingog
```

The first installer builds remain unsigned at the operating-system level: macOS is not notarized and Windows is not code-signed, so users may see security warnings. AppImage/RPM packages, OS-level signing/notarization, and clean-machine install/upgrade/uninstall smoke tests remain future work. Test packages on clean machines before recommending public installation.

## Required repository settings

For a protected default branch, configure GitHub branch rules to require CI checks, require pull requests, dismiss stale approvals when appropriate, and prevent force pushes. Do not make a workflow a required check until its name and first successful run are confirmed in GitHub.
