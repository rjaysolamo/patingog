# macOS Notch and Menu-Bar Visualizer Design

## Status

Design proposal for roadmap issue [#62](https://github.com/rjaysolamo/patingog/issues/62). This document does not add a macOS implementation or change the supported-platform baseline.

## Goals

- Offer an optional compact view of PATINGOG's monitoring state and selected sound profile.
- Use documented macOS APIs only.
- Keep the existing Dioxus desktop window and cross-platform system-tray behavior as the reliable fallback.
- Keep the feature isolated from the audio and keyboard-input pipelines.
- Display no typed characters, key identities, raw input events, or per-key history.

## Non-goals

- Drawing over, replacing, or interacting with the physical camera housing/notch.
- Using private WindowServer, CoreGraphics, or undocumented menu-bar APIs.
- Inferring notch presence from Mac model names, screen dimensions, or hard-coded coordinates.
- Adding a Swift/Objective-C application layer or relaxing the desktop crate's `unsafe_code = "forbid"` policy.
- Implementing per-key activity highlighting. That remains blocked on review and approval of the E-003 input-position privacy design.

## Existing application boundary

The desktop app is a Rust/Dioxus application. It already creates a cross-platform tray icon and menu through Dioxus's tray-icon integration. The main window and existing tray menu remain the baseline experience on every supported platform.

The macOS-specific visualizer must be an optional presentation layer. It must not own the audio engine, keyboard hooks, input permissions, or runtime lifecycle. It consumes only a small UI state snapshot:

- monitoring state: stopped, starting, running, or recovering;
- selected sound profile name;
- optional non-sensitive audio-device status.

No raw keyboard event or key-position data is required for this milestone.

## Public API assessment

### Screen safe areas

Apple documents `NSScreen.safeAreaInsets` as the distances from screen edges where content is not obscured. On Macs with a camera housing, the safe area includes the portion occupied by that housing. The property is documented as available on macOS 12 and later.

Apple also exposes `NSScreen.auxiliaryTopLeftArea` and `auxiliaryTopRightArea`, which describe unobscured regions beside the camera housing. These are preferable to guessing notch width or placing a window at a fixed x/y coordinate.

References:

- [NSScreen.safeAreaInsets](https://developer.apple.com/documentation/appkit/nsscreen/safeareainsets)
- [NSScreen](https://developer.apple.com/documentation/appkit/nsscreen)

Important limitation: safe-area values describe unobscured screen geometry; they do not grant permission to draw into the camera housing or create a special system-owned notch surface. A PATINGOG panel must remain in an ordinary app-owned window region.

### Menu-bar status

AppKit's `NSStatusItem` is the documented API for an item displayed in the system menu bar. It provides a supported status button and optional menu.

Reference:

- [NSStatusItem](https://developer.apple.com/documentation/appkit/nsstatusitem)

SwiftUI's `MenuBarExtra` is another documented option for persistent menu-bar controls and can host a richer window-style popover. It is not the current implementation choice: PATINGOG uses Dioxus, not SwiftUI, and adding a separate SwiftUI scene would introduce another UI stack and platform integration boundary.

Reference:

- [SwiftUI MenuBarExtra](https://developer.apple.com/documentation/swiftui/menubarextra)

## Compatibility matrix

- **macOS versions before 12:** Keep the existing Dioxus window and tray only. Do not use safe-area-dependent notch placement.
- **macOS 12 and later:** Keep the existing window and tray; a safe-area-aware compact panel may be evaluated. `NSScreen.safeAreaInsets` is documented for macOS 12 and later.
- **Mac with camera housing:** An optional panel may use a documented unobscured region. It must never overlap the housing or assume fixed dimensions.
- **Mac without camera housing:** Keep the existing tray/window. The compact panel remains optional; do not infer support from marketing model names.
- **External display / multiple displays:** Use the screen associated with the app window and recalculate after display changes. Never cache one screen's geometry as a global constant.
- **Non-macOS platforms:** Keep the existing Dioxus window and system tray. No macOS-specific dependency or behavior should leak into other targets.

This matrix is an API/design baseline, not a claim that hardware compatibility has been tested. The actual minimum macOS deployment target and the availability of required APIs through the current Rust/Dioxus stack must be confirmed in CI and on hardware before implementation.

## Recommended implementation direction

1. Keep the existing tray menu as the universal status entry point.
2. Add a user-controlled macOS-only compact visualizer preference, defaulting to off.
3. Prefer a normal app-owned compact window anchored using documented safe-area/auxiliary-area geometry only if the current Rust/Dioxus window APIs can provide the required behavior without unsafe code or private APIs.
4. If the current stack cannot access the documented screen geometry safely, ship the menu-bar status presentation only. Do not introduce an Objective-C bridge, private API, model-name heuristic, or coordinate hack to force a notch panel.
5. Keep the full desktop window available regardless of compact visualizer state or hardware support.
6. Expose monitoring state and selected profile only. Per-key highlighting is a separate future phase requiring E-003 approval.

## Runtime and privacy boundary

The visualizer reads a presentation snapshot from the desktop application. It does not subscribe to native keyboard hooks and does not receive key-down/key-up events.

- No characters or text content.
- No physical key identifiers or position identifiers.
- No raw native input payloads.
- No event history, telemetry, or network activity.
- No audio callback access.
- No permission prompts triggered by opening the visualizer.

UI refreshes should be state-change-driven and rate-limited. The visualizer must not poll the keyboard or increase input-event processing frequency.

## Failure and fallback behavior

- If safe-area information is unavailable, invalid, or unsupported, do not position the compact window using guessed coordinates.
- If the selected display changes or is disconnected, hide or reposition the compact window using newly queried documented geometry; keep the main window and tray usable.
- If compact-window creation fails, report a non-fatal status and leave the regular app running.
- Disabling the feature must close only the compact presentation, not stop keyboard monitoring or audio playback.
- If the tray is unavailable, the normal application window remains the primary control surface.

## Verification plan before implementation is considered complete

- [ ] Confirm the macOS minimum deployment target and API availability in the actual build configuration.
- [ ] Confirm safe-area and auxiliary-area access is possible through the existing Rust/Dioxus stack without unsafe code or Objective-C.
- [ ] Build on the oldest supported macOS version and the current macOS CI runner.
- [ ] Test on a Mac with a camera housing and a Mac without one.
- [ ] Test with an external display and after display attach/detach.
- [ ] Confirm the compact view never overlaps the camera housing or relies on hard-coded screen coordinates.
- [ ] Confirm disabling or failing the compact view leaves the normal window, tray, monitoring, and audio untouched.
- [ ] Audit the visualizer state to confirm it contains no keyboard event or typed-text data.
- [ ] Verify keyboard accessibility, VoiceOver labels, and reduced-motion behavior.

## Decision

Proceed with a design-first, optional macOS presentation. Reuse the existing cross-platform tray for baseline status. A notch-adjacent compact window is conditional on proving that the current Rust/Dioxus stack can use Apple's documented screen geometry without unsafe or private integration. No implementation should compromise the pure-Rust boundary or the existing cross-platform app.
