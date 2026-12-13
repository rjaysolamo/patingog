# Desktop release installation smoke test

Use this checklist for every published macOS, Windows, and Linux installer.
A successful CI build or GitHub artifact attestation is not proof that an
installer works on a clean machine.

## Record the test environment

For each run, record:

- Release tag and exact artifact filename.
- SHA-256 checksum and whether it matches `SHA256SUMS`.
- OS edition/version and patch level.
- CPU architecture.
- Whether the machine is a clean VM or a machine with a previous PATINGOG install.
- Audio output device and whether the device was selected by default or by name.
- Test date and tester.

Do not upload logs that contain usernames, home-directory paths, device serial
numbers, or unrelated machine identifiers.

## Linux DEB

On a clean supported Ubuntu/Debian test machine:

1. Verify the checksum:

   ```sh
   sha256sum --check SHA256SUMS
   ```

2. Install the package:

   ```sh
   sudo apt install ./patingog_*.deb
   ```

3. Launch PATINGOG from the desktop launcher.
4. Confirm the first-run permission and audio-device guidance is readable.
5. Select an available output device, play each built-in profile, mute/unmute,
   change volume, and switch output devices.
6. Close the application and confirm it exits without leaving a background
   process.
7. Install the next release over the existing package and verify preferences
   remain intact.
8. Uninstall and confirm the application package is removed. Record whether
   user preferences are intentionally retained; do not delete user data
   without an explicit user action.

Also test on a machine without the development toolchain installed.

## Windows MSI

On a clean supported Windows test machine:

1. Verify the downloaded artifact against `SHA256SUMS` using
   `Get-FileHash -Algorithm SHA256`.
2. Run the MSI installer using the normal interactive flow.
3. Record whether SmartScreen or publisher warnings appear. An unsigned MSI
   must not be described as publisher-verified.
4. Launch PATINGOG from the Start menu.
5. Confirm output-device selection, all built-in profiles, mute, volume, and
   recovery after an output-device disconnect/reconnect.
6. Close the application and confirm its process exits.
7. Install the next release over the current installation and verify user
   preferences remain intact.
8. Uninstall through Windows Settings and record the behavior of user data.

## macOS DMG

On a clean supported macOS test machine:

1. Verify the downloaded artifact against `SHA256SUMS`.
2. Mount the DMG and inspect the application bundle.
3. Attempt to open the app using the normal Finder flow. Record the exact
   Gatekeeper message and whether the app is signed and notarized.
4. Do not instruct users to bypass Gatekeeper or remove quarantine attributes
   as a substitute for signing and notarization.
5. If the build is unsigned or unnotarized, label it clearly as an
   unsigned/unnotarized developer build and document the limitation.
6. Launch PATINGOG and verify Input Monitoring guidance, audio output
   selection, built-in profiles, mute, volume, and stream recovery.
7. Quit the application and confirm it exits.
8. Install a newer build over the previous one and verify preferences remain
   intact.
9. Remove the application and record whether preferences are retained.

## Results and release gate

Use one result record per OS and architecture:

| Check | Result | Evidence / notes |
| --- | --- | --- |
| Checksum verified | Not run | |
| Clean install | Not run | |
| First launch | Not run | |
| Audio playback | Not run | |
| Device disconnect/recovery | Not run | |
| Preferences survive upgrade | Not run | |
| Uninstall behavior | Not run | |
| Signing / platform trust | Not run | |

A release is not installation-verified for a platform until its complete test
record is filled in on a clean machine. Keep unsupported platforms and
architectures clearly labeled rather than implying universal compatibility.

## Signing and credentials

GitHub artifact attestations and SHA-256 checksums establish artifact
provenance/integrity; they do not sign a macOS application with Developer ID,
notarize it with Apple, or Authenticode-sign a Windows installer.

Native signing must be added only after the maintainer provisions credentials
outside the repository:

- macOS: Developer ID Application certificate, certificate password,
  App Store Connect API key material, issuer ID, and key ID. Store them as
  protected GitHub Actions secrets; import the certificate only in a temporary
  keychain and remove it during job cleanup.
- Windows: a code-signing certificate or approved signing-service identity
  and its protected credentials. Prefer a managed signing service where
  available; never commit a PFX file or password.
- Restrict signing to trusted release events on protected branches/tags.
  Never expose signing secrets to pull-request workflows or fork builds.
- Verify the final packaged artifact's signature after packaging and before
  publishing. A signed binary inside an unsigned installer is not sufficient.

Until credentials and the signing jobs are configured and tested, release
notes must state that native signing/notarization is not provided.
