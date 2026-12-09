# PATINGOG Desktop

The Dioxus Desktop application provides a native cross-platform control panel for PATINGOG. The interface is written in Rust and uses Katang's typed styling and deterministic motion primitives.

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

## Interface and motion

- Sound profiles can be marked as favorites; the Favorites-only filter and selections persist in the local settings file across restarts. Existing settings files without a favorites field remain compatible.
- Sound designer pitch and ADSR values are converted to the shared `patingog-core::SoundDesign` type. The Preview design action renders and plays the current selection without keyboard monitoring; profile-card previews use the same settings.
- Starting keyboard monitoring pre-renders all built-in profiles with the selected sound design before the CPAL callback starts. The callback still only reads prepared sample buffers; it does not synthesize, allocate, lock, or perform I/O. Edits made during an active session take effect after stopping and starting the session again.
- A sound design must fit every built-in press and release buffer because profiles can be switched while monitoring is active. Invalid envelope combinations return an actionable rendering error rather than being silently truncated.
- The Custom sound packs panel imports validated JSON manifests into the app-owned `sound-packs/` directory, lists installed packs, previews/selects their referenced synthesis profile, exports to a new path, and removes local manifests. Duplicate IDs and export overwrites are rejected. Import/export paths are entered as absolute paths.
- `katang-style` supplies the semantic dark theme and typed style-transition API.
- `katang-easing` supplies the InOutCubic curve for a 3D flip when selecting a sound; Katang owns deterministic transition sampling while Dioxus renders each frame.
- The desktop window title is explicitly set to `PATINGOG`, including when launched without the Dioxus CLI.
- The control center uses staggered entrance motion, lifted hover states, responsive sound cards, animated waveforms, and a creator credit in the bottom-right footer.
- Reduced-motion preferences disable decorative animation.
- No JavaScript application layer or external animation framework is added.

## Runtime and privacy

- Sound-card and Sound Designer previews play through the currently selected output device, without starting keyboard monitoring. Both use the current bounded pitch and ADSR settings.
- The Audio output panel can refresh the available device list after headphones, Bluetooth devices, or USB audio interfaces are connected or disconnected.
- The Audio diagnostics panel shows engine state, selected output device availability, and the latest audio recovery or failure event; diagnostics remain local.
- When automatic recovery exhausts its retry budget, the failure is shown with a retry action rather than silently switching output devices.
- A saved output device that is no longer present remains visible as unavailable instead of silently changing the user's selection.
- Monitoring starts only after an explicit Start action.
- macOS Input Monitoring permission is requested only after the user chooses Start.
- The application does not capture typed text, key identities, scan codes, or keyboard history.
- The system tray does not start monitoring automatically.

## Audio output safety

- New installations start at 20% in-app volume.
- The desktop volume control is capped at 40%; previously saved values above the new cap are reduced when loaded.
- The audio callback applies a smoothed gain ramp and a soft output ceiling of -6 dBFS after mixing overlapping voices.
- This limits digital sample peaks; it cannot guarantee a particular acoustic loudness or protect speakers from every hardware, operating-system, or user-volume condition. Start with a low macOS system volume and raise it gradually.
