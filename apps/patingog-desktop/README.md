# PATINGOG Desktop

The Dioxus Desktop application provides a native cross-platform control panel for PATINGOG.

## Run

```sh
cargo run --manifest-path apps/patingog-desktop/Cargo.toml
```

## Native installers

The release workflow uses the Dioxus 0.7.11 CLI bundler to create native packages on their respective operating systems:

- macOS: DMG disk image
- Windows: MSI installer
- Linux: Debian package (.deb)

Dioxus builds desktop bundles on the native operating system, so each package is built on its matching GitHub Actions runner. See the [Dioxus bundling guide](https://dioxuslabs.com/learn/0.7/tutorial/bundle/) and [desktop deployment guide](https://dioxuslabs.com/learn/0.7/guides/deploy/).

These initial packages are unsigned. macOS packages are not notarized and Windows packages are not code-signed. Users may see operating-system security warnings. Signing and notarization will be added after release credentials and distribution policy are configured.

Linux users need the GTK/WebKit runtime dependencies used by Dioxus Desktop. Test the generated Debian package on a clean supported distribution before public distribution.

## Runtime and privacy

- Monitoring starts only after an explicit Start action.
- macOS Input Monitoring permission is requested only after the user chooses Start.
- The application does not capture typed text, key identities, scan codes, or keyboard history.
- The system tray does not start monitoring automatically.
