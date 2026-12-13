# Release process

PATINGOG now has an automatic GitHub Actions release workflow. A push to
`main` that changes one of the configured release paths builds the workspace
on Linux, Windows, and macOS, packages desktop installers, and publishes a
versioned GitHub Release. The workflow can also be started manually.

## What the workflow currently publishes

- CLI binaries with distinct names: `patingog-cli-linux`, `patingog-cli-macos`, and `patingog-cli-windows.exe`.
- Desktop installer artifacts: Linux DEB, Windows MSI, and macOS DMG.
- Six platform artifacts total, plus a `SHA256SUMS` file covering all six.
- GitHub artifact attestations for build provenance.
- An automatically generated release tag and notes.

The automatic tag currently uses the workflow run number
(`v0.1.<run_number>`). Do not create a competing tag for the same run.

The release workflow runs formatting, locked workspace check, Clippy with
warnings denied, and workspace tests before building the Rust artifacts.
The repository CI and Security workflows are separate checks; review their
results on the triggering commit as part of release review.

## What is not yet complete

A successful build, checksum, or artifact attestation does not prove that an
installer works on a clean machine and does not provide native OS publisher
trust. Current release artifacts are not guaranteed to be signed or
notarized.

Still outstanding:

- macOS Developer ID signing and notarization.
- Windows Authenticode signing.
- Clean-machine install, upgrade, audio playback, device recovery, and
  uninstall verification for each supported platform.
- Explicitly tested supported OS versions and CPU architectures.
- Maintainer review of bundled asset provenance and third-party dependency
  license compatibility.

Do not tell users to bypass Gatekeeper or SmartScreen as a substitute for
native signing. Until signing is configured, describe macOS and Windows
artifacts accurately as unsigned/unverified by the respective platform
publisher systems.

## Release review

Before treating an automatic release as ready for broad distribution:

1. Open the triggering commit and verify the repository CI and Security
   workflows passed.
2. Open the generated GitHub Release and verify the three distinct CLI
   binaries, DEB, MSI, DMG, and `SHA256SUMS` are present.
3. Run `sha256sum --check SHA256SUMS` in the downloaded release directory.
4. Verify the artifact attestation and its source commit.
5. Complete the platform-specific [clean-machine installation smoke test](release-installation-smoke-test.md).
6. Confirm that asset provenance and dependency-license review do not have
   unresolved distribution blockers.
7. Publish release notes only with accurate platform, signing, and testing
   status.

## Signing credentials

Native signing must be configured only after the maintainer provisions
credentials outside the repository:

- macOS: Developer ID Application certificate and notarization credentials.
  Store protected material as GitHub Actions secrets, use a temporary
  keychain, and clean it up after signing.
- Windows: a code-signing certificate or approved signing-service identity.
  Never commit a PFX file or password.
- Restrict signing to trusted release events on protected branches/tags.
  Never expose signing secrets to pull-request workflows or fork builds.
- Verify the final packaged installer after signing; signing only an
  executable inside an unsigned installer is insufficient.

Until credentials and signing jobs are configured and tested, release notes
must state that native signing/notarization is not provided.
