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
- `katang-style` supplies semantic color tokens and the typed style-transition API. The desktop control center supports persistent light and dark appearances; the selected theme is saved with local preferences, and existing settings default to dark.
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

## First-run permissions and troubleshooting

The desktop app displays a keyboard-monitoring privacy explanation before the
user can enable monitoring. The user must acknowledge that explanation before
the Start action or the tray Start action can begin a session. This
acknowledgement is session-only and does not grant an operating-system
permission. Monitoring remains stopped at launch.

- **macOS:** choose Start only after reviewing the rationale. If Input
  Monitoring is denied or later revoked, open System Settings > Privacy &
  Security > Input Monitoring, enable PATINGOG, then quit and reopen the app.
  macOS may require restarting the application before the permission change
  takes effect.
- **Windows:** there is no equivalent Input Monitoring permission prompt.
  Run PATINGOG in a normal interactive desktop session. Secure desktop
  surfaces are unsupported. If monitoring fails, check whether endpoint
  security software is blocking the low-level keyboard hook.
- **Linux:** the current user needs access to the relevant
  `/dev/input/event*` devices. Configure access using the distribution's
  documented input group or udev policy, then sign out and back in. Never make
  input devices world-writable with broad `chmod` permissions.

If no sound plays, open Audio output, choose the intended device or System
default, refresh the device list, and verify the operating-system output
volume. Use the Audio diagnostics panel to check device availability and
runtime failures. Test sound checks the output path without enabling keyboard
monitoring.

The privacy explanation describes the implemented adapter contract: only
press/release actions are forwarded to the sound runtime; characters, key
identities, scan codes, and typed text are not read by these adapters. This is
not a claim that operating-system permissions are limited to only one
application or that other software on the device cannot observe keyboard
input.

## Optional mouse click sounds

Mouse click sounds have a separate privacy acknowledgement and Start/Stop control. They are disabled by default; enabling keyboard sounds never starts mouse monitoring. The desktop app uses the same selected sound profile and output volume for primary and secondary mouse button press/release actions.

The mouse input adapters expose only normalized primary/secondary press/release actions. They do not read pointer coordinates, movement, scrolling, middle/extra buttons, window information, or native event payloads. Mouse events are transient and are not saved or sent over the network. Monitoring is stopped independently from keyboard input.

- macOS uses a passive listen-only Core Graphics event tap and the existing Input Monitoring permission boundary.
- Windows uses a low-level mouse hook in an interactive desktop session and always forwards physical input.
- Linux reads only BTN_LEFT/BTN_RIGHT key events from accessible evdev devices without grabbing devices or elevating permissions.

Native adapter code and CI coverage do not replace physical-device and permission-denied testing. Mouse click sounds should not be advertised as fully supported until those manual checks pass on macOS, Windows, and Linux.
