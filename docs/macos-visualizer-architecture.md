# macOS notch and menu-bar visualizer: compatibility and technical design

## Status

**Design proposal only.** No native macOS UI code or platform dependency is introduced by this document. The feature must remain independently optional and must not change keyboard monitoring behavior.

## Goals and non-goals

Goals:

- Offer a compact macOS menu-bar status item showing monitoring state and selected sound profile.
- Explore a notch-adjacent visual treatment only where public AppKit screen geometry says a safe, unobscured region exists.
- Keep the ordinary cross-platform Dioxus desktop window fully usable whether the native feature is disabled, unavailable, hidden, or fails to initialize.
- Keep all display state limited to monitoring lifecycle and the selected sound profile.

Non-goals:

- Recreating Apple's Dynamic Island or drawing over the camera housing.
- Displaying key identities, physical key positions, typed characters, application/window names, or any other input content.
- Installing input hooks, requesting new permissions, or changing the input privacy model.
- Depending on private APIs, undocumented window levels, hard-coded notch dimensions, screen-coordinate guesses, or third-party injection.

## Apple APIs and compatibility

The recommended public APIs are:

| Capability | Public API | Compatibility behavior |
| --- | --- | --- |
| Discover display geometry | AppKit `NSScreen` | Query the active screen at runtime; do not cache geometry across display or space changes. |
| Respect camera housing | `NSScreen.safeAreaInsets` | Treat the safe area as the guaranteed unobscured region. If unavailable or zero, do not infer that a notch exists. |
| Find unobscured areas beside housing | `NSScreen.auxiliaryTopLeftArea` and `auxiliaryTopRightArea` | Use only non-null rectangles returned by AppKit. Never calculate notch width or position manually. |
| Respect Dock/menu bar visibility | `NSScreen.visibleFrame` | Use the current value; Apple documents that it changes with system UI settings. |
| Create a menu-bar item | `NSStatusBar.system` and `NSStatusItem` | Public AppKit status item; allow user hide/disable control because menu-bar space is limited. |
| Show the compact menu | `NSStatusItem.menu` / `NSStatusItem.button` | Display only monitoring state, profile name, and explicit controls such as Open PATINGOG or Quit. |

Apple documents `safeAreaInsets` and the auxiliary top rectangles as the supported way to identify the camera-housing safe region. The notch itself is not a drawing surface. A future notch-adjacent design may use only the returned unobscured rectangles and must still fall back if the OS or display does not expose them.

The menu-bar status item is the baseline native macOS experience and does not depend on a notched display. Apple notes that status items may not always be visible due to limited menu-bar space, so the main window must remain a complete fallback and users must be able to hide the item.

### Compatibility matrix

This matrix is based on runtime API availability, not a claim that every Mac model or OS release has been physically tested.

| Environment | Menu-bar status item | Notch-adjacent presentation | Required fallback |
| --- | --- | --- | --- |
| macOS with AppKit status-item support | Supported using public `NSStatusItem` APIs | Only if the screen reports safe-area and auxiliary-region geometry and the native presentation passes validation | Main Dioxus window |
| macOS without a camera housing | Supported | Not applicable; do not synthesize a notch region | Main Dioxus window |
| Mac with camera housing but no usable auxiliary rectangles | Supported | Disabled | Menu-bar item and main window |
| External display or display without notch geometry | Supported | Disabled for that display | Menu-bar item and main window |
| Non-macOS platform | Not applicable | Not applicable | Existing Dioxus desktop UI |
| Native feature disabled or initialization fails | Disabled | Disabled | Existing Dioxus desktop UI remains fully functional |

Minimum supported macOS version and exact API availability annotations must be checked against the project's actual deployment target before implementation. The current desktop package does not declare a native AppKit deployment target, so this proposal intentionally avoids inventing one.

## Proposed architecture

Keep the integration behind a small macOS-only adapter boundary:

1. **Cross-platform runtime state:** expose a read-only snapshot containing only `monitoring: bool` and the selected profile's stable display name. Do not pass raw keyboard events or key positions to the visualizer.
2. **macOS adapter:** own creation and teardown of the optional status item and any future notch-adjacent surface. Keep AppKit calls on the main thread.
3. **UI preference:** persist an independent `macos_visualizer_enabled` preference. Default to enabled only after the user explicitly opts in; disabling it must not stop or change keyboard monitoring.
4. **Failure handling:** if adapter initialization fails, report a non-fatal diagnostic and continue with the Dioxus window. Do not fail application startup.
5. **Lifecycle:** create the native item after the desktop application and main-thread event loop are available; update it from bounded/coalesced state snapshots; remove it cleanly on shutdown.
6. **Display changes:** re-query `NSScreen` geometry when the active display changes. If geometry is missing or ambiguous, disable the notch-adjacent surface rather than guessing.

The current desktop package sets `unsafe_code = "forbid"`. Preserve that policy. Before choosing a Rust AppKit binding, verify that the required calls can be made through safe public wrappers. Do not weaken the lint or add a direct Objective-C/FFI escape hatch merely to ship the effect. If no suitable safe integration exists, ship the menu-bar feature only after a separately reviewed boundary is approved; otherwise keep the feature deferred.

## UI and privacy contract

The native surface may show:

- Monitoring: Stopped / Starting / Monitoring.
- Selected sound profile name.
- A click target to open the full PATINGOG window.
- An explicit Quit action.

It must never show:

- Physical key names, key positions, pressed-key animation, or key history.
- Typed characters, Unicode values, clipboard content, or inferred text.
- Foreground application, window title, document name, or user activity.
- Device identifiers, raw OS events, or permission details beyond a generic status message.

The visualizer is presentation-only. It must not subscribe to the native keyboard event stream. State updates must be bounded/coalesced and must never block the audio callback.

## Rollout plan

1. Review this design and approve the platform boundary.
2. Confirm the minimum supported macOS deployment target and the selected Rust AppKit binding's safe API surface.
3. Implement only the menu-bar status item first, behind the independent preference.
4. Add lifecycle, hide/show, startup-failure, shutdown, and state-update tests.
5. Validate on a Mac with a camera housing, a Mac without one, and an external display. Confirm the regular Dioxus window remains usable in every case.
6. Only then prototype a notch-adjacent surface using AppKit-provided safe rectangles. Keep it optional and remove it if it requires undocumented APIs or hard-coded geometry.
7. Run macOS CI and manual UI/accessibility checks before closing the roadmap issue.

## Acceptance checklist

- [ ] Maintainer reviews and approves this technical design.
- [ ] Minimum macOS deployment target and API availability are verified.
- [ ] Selected Rust binding exposes the needed AppKit calls safely without weakening `unsafe_code = "forbid"`.
- [ ] Menu-bar item is independently optional and can be hidden.
- [ ] Unsupported displays and initialization failures retain the full Dioxus window.
- [ ] Notch-adjacent UI uses only AppKit-reported safe geometry; no private APIs or guessed coordinates.
- [ ] Visualizer shows lifecycle/profile only and receives no keyboard events or text.
- [ ] Main-thread lifecycle and state updates are tested.
- [ ] macOS CI and manual hardware/display checks pass.

## References

- [Apple: NSScreen](https://developer.apple.com/documentation/appkit/nsscreen)
- [Apple: NSScreen.safeAreaInsets](https://developer.apple.com/documentation/appkit/nsscreen/safeareainsets)
- [Apple: NSScreen.auxiliaryTopLeftArea](https://developer.apple.com/documentation/appkit/nsscreen/auxiliarytopleftarea-uglc)
- [Apple: NSScreen.visibleFrame](https://developer.apple.com/documentation/appkit/nsscreen/visibleframe)
- [Apple: NSStatusBar](https://developer.apple.com/documentation/appkit/nsstatusbar)
- [Apple: NSStatusItem](https://developer.apple.com/documentation/appkit/nsstatusitem)

This is an engineering design proposal, not a guarantee of support on every macOS release or Mac model. Confirm availability and behavior on the project's declared deployment target and actual hardware before implementation.
