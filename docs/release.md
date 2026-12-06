# Release process

PATINGOG is not yet at a distributable application release stage.

When release builds are implemented:

1. Ensure the default branch is green.
2. Update version metadata and user-facing release notes.
3. Run formatting, Clippy, tests, and security checks.
4. Create and push an annotated version tag such as `v0.1.0`.
5. Review the release workflow artifacts and platform test results.
6. Publish release notes only after verifying the artifacts.

Signing, macOS notarization, Windows signing, Linux package formats, checksums, and provenance should be added before distributing production binaries.
