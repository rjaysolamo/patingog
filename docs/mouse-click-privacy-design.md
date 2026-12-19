# Mouse click input privacy and platform design

## Status

Implementation in progress for E-006. PR #118 adds the normalized event contract, PR #119 adds the independent lifecycle manager, and PRs #120-#122 add the Linux, macOS, and Windows adapter implementations. These changes are not yet integrated into the desktop UI or verified on physical hardware. Mouse monitoring remains disabled unless explicitly started by the user.

## User-visible behavior

- Mouse click sounds are disabled by default.
- Mouse monitoring has its own setting and lifecycle; enabling keyboard sounds never enables mouse monitoring.
- The user can stop mouse monitoring independently and immediately.
- Unsupported platforms or unavailable permissions fail closed. PATINGOG must not silently fall back to broader input capture.

## Data boundary

The mouse adapter may recognize only these normalized actions:

- primary button pressed
- primary button released
- secondary button pressed
- secondary button released

The adapter must discard every other native event at the platform boundary. In particular, it must not read, retain, log, queue, persist, or transmit:

- pointer coordinates or movement deltas
- scroll-wheel events
- middle, auxiliary, or extra buttons
- window handles, titles, application/process identity, or foreground-window state
- raw native event structures or device-specific identifiers

The audio-facing API receives a small enum, never a native event payload. No pointer history or click history is retained. Queue overflow drops the new sound event and never blocks an operating-system callback.

## Proposed architecture

Keep mouse input separate from the existing keyboard `InputBackend` and `InputEventSender` contract.

- Add a platform-neutral `MouseAction` enum with button class and press/release state.
- Add a dedicated bounded mouse event channel and `MouseInputBackend` lifecycle contract.
- Add a separate `PlatformMouseInput` manager. Its constructor must not request permission, enumerate/open devices, or start a listener.
- The desktop setting defaults to false. Start/stop mouse monitoring only from an explicit user action and keep its enabled state independent of keyboard monitoring.
- Feed normalized mouse actions into the existing audio runtime through a separate receiver. Do not merge native keyboard and mouse payloads into a generic raw-event structure.
- Use non-blocking queue sends. A full queue drops sound events; it must not delay or suppress the physical click.

## Platform adapter boundaries

These are implementation directions, not claims of completed platform validation.

### macOS

Use a passive listen-only Core Graphics event tap for primary and secondary mouse button down/up event types. The callback may inspect only the event type and must ignore the event object. Do not request or use event location, button-state payloads, window information, or scroll events. Document and manually verify the applicable Input Monitoring permission on supported macOS versions.

### Windows

Use a low-level mouse hook and inspect only the hook message identifier for primary/secondary button down/up. Do not dereference the native mouse payload. Always call the next hook and never suppress physical input. Document secure-desktop and platform limitations; no broader UI or process inspection is permitted.

### Linux

Use readable evdev devices that advertise supported key/button events. Inspect only EV_KEY events whose codes are BTN_LEFT or BTN_RIGHT and map values 1/0 to press/release. Ignore EV_REL, EV_ABS, wheel codes, all other buttons, and repeat value 2. Do not grab devices. Document that access to `/dev/input/event*` is controlled by system permissions and that PATINGOG cannot elevate privileges.

## Required tests before enabling the feature

- Mapping accepts only the four normalized primary/secondary press/release actions.
- Movement, coordinates, scroll, middle/extra buttons, repeat, unknown codes, and malformed values are ignored.
- The mouse manager is stopped after construction and rejects duplicate starts.
- Stop and drop release the listener; disabling mouse sounds stops mouse monitoring without stopping keyboard monitoring.
- A full bounded queue drops events without blocking.
- Unsupported platforms and permission failures return errors and leave the manager stopped.
- Tests verify no raw native payload or pointer data can enter the audio-facing channel.

## Verification still required

- Review this data boundary before implementation.
- Implement and test the separate cross-platform adapter and lifecycle.
- Run formatting, workspace checks, Clippy with warnings denied, and all workspace tests.
- Run native manual tests on macOS, Windows, and Linux, including permission denial and stop/restart.
- Confirm keyboard monitoring remains unchanged when mouse monitoring is off.

E-006 remains open until its acceptance criteria are implemented and verified.

## Validation checklist

The native manual test procedure is maintained in [mouse-click-manual-validation.md](mouse-click-manual-validation.md). CI and unit tests are necessary but do not replace physical-device and permission-denied verification on each operating system.
