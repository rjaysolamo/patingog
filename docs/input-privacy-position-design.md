# Privacy design: physical keyboard positions

**Status:** maintainer-approved `ansi-104-v1` vocabulary and opt-in boundary; native mapping review and tests remain pending. This document does not enable position-aware input.

## Decision

Keep the existing input API action-only by default. Do not add physical positions to the event stream until this design has been reviewed and the platform adapters have passed native-OS tests.

If position-aware audio is approved, expose only a finite normalized physical-position enum alongside press/release. Never expose OS keycodes, scan codes, virtual-key values, Unicode, characters, key names, text, or application context to the platform-neutral runtime. The feature must be explicitly opt-in; action-only events remain the default.

## Data classification

A physical position is not typed text, but a stream of positions and actions can reveal typing patterns. Treat position identifiers as sensitive behavioral metadata, processed transiently in memory.

This design does not claim position data is harmless or anonymous. A compromised process or operating system with the same input permissions may still observe activity. Explain this limitation before opt-in.

## Allowed data

| Field | Allowed values | Purpose |
| --- | --- | --- |
| Action | `Press` or `Release` | Trigger sound envelope. |
| Physical position | Validated member of a fixed, documented enum | Select a sound or spatial location. |

The position must represent physical location, never a character. Use a finite, versioned mapping table. Unknown or unsupported identifiers must map to `Unknown` or be dropped; never forward raw integers.

Only the platform adapter may translate an OS identifier into the normalized enum. Discard the raw identifier immediately. Do not derive positions from Unicode, text-input APIs, input method editors, clipboard contents, focused application state, or accessibility text APIs.

Do not add timestamps, key durations, modifier state, combinations, device identity, application identity, window titles, or text context.

## Forbidden data and behavior

PATINGOG must not:

- collect characters, words, sentences, clipboard data, or application content;
- reconstruct text from position sequences;
- maintain key-down history, rolling buffers, heatmaps, or typing timelines;
- log positions, raw OS identifiers, or event sequences, including debug logs;
- persist runtime position-event occurrences, native identifiers, timestamps, counts, or event history in settings, manifests, files, databases, telemetry, or crash metadata; static user-authored mappings from an approved finite position enum to sound settings may be stored locally as described below;
- transmit keyboard events or position identifiers over a network;
- expose raw keycodes, scan codes, virtual-key values, or device-specific codes beyond the adapter boundary.

Diagnostics may report aggregate engine/device state only, never per-position counters or event samples.

## Runtime and queue rules

- Position-aware mode is opt-in and off by default.
- Action-only mode remains the compatibility baseline.
- Process runtime event occurrences in memory and discard them after sound selection. Static user-authored mappings are configuration, not event history.
- Keep the queue bounded and callbacks non-blocking; saturation drops the newest event.
- Validate positions against the finite enum before enqueueing; invalid values fail closed.
- Add no event batching, persistence, retry buffers, or background uploads.
- Do not include event payloads in logs, tracing spans, metrics labels, or errors.
- Stopping monitoring must stop the producer and release queued position events; no runtime event occurrence or event history survives the session. The user's static mapping remains in local configuration until the user changes or removes it.

## Platform adapter review

This is a source-level review, not proof of runtime behavior on every OS/device.

| Platform | Current behavior | Future change requiring review |
| --- | --- | --- |
| macOS | Listen-only Core Graphics tap maps key-down/up event types and ignores the event object. | Read only the minimum physical keycode inside the adapter, normalize immediately, and never expose the raw value. No Unicode or text context. |
| Windows | Low-level hook maps key-down/up message identifiers and ignores the keyboard payload. | Inspect only minimum physical scan-code/extended-position fields inside the adapter, normalize immediately, and never inspect virtual-key values or text. |
| Linux | evdev reader checks event type/value and currently ignores event codes. | Use EV_KEY code only inside the adapter to map a supported physical position. Never forward raw codes, device paths, or device identity. Ignore unmapped codes and repeats. |

### Source-level native-field review

The current adapters remain action-only. A source review identifies these candidate fields for a future, separately reviewed mapper:

- **macOS:** the keyboard callback currently ignores its `CGEvent`. A future mapper may read only the physical keycode field (`kCGKeyboardEventKeycode`) for key-down/up events. It must not call character or keyboard-layout translation APIs.
- **Windows:** the low-level hook currently ignores its payload. A future mapper may inspect only `KBDLLHOOKSTRUCT.scanCode` and the extended-key flag in `flags`, after validating the hook code and message. It must not inspect `vkCode` or use text APIs.
- **Linux:** the keyboard reader currently checks `EV_KEY` and the press/release value without reading the event code. A future mapper may use `input_event.code` only for `EV_KEY`; values other than press/release must be dropped. Device paths, names, and identity remain outside the event contract.

This is a source-level field-boundary review, not approval of numeric mapping tables and not evidence of native-device behavior. Explicit mapping tables, known/unknown/malformed tests, queue-boundary tests, and native OS verification are still required. Until those gates pass, all adapters must keep forwarding action-only events.

Permission behavior remains unchanged:

- macOS requires Input Monitoring permission, requested only after the user opts in.
- Windows requires an interactive desktop session; secure desktop surfaces are unsupported.
- Linux requires read access to relevant `/dev/input/event*` devices.

## Required implementation gates

Before any position-aware event API or dependent per-key/spatial feature is merged:

1. Review and approve this design.
2. Define a finite normalized position enum and versioned mapping table; expose no raw integer IDs.
3. Add mapping tests for known, unknown, malformed, and unsupported identifiers on each platform.
4. Prove invalid positions cannot enter the bounded queue.
5. Prove action-only mode emits no position metadata.
6. Audit logs, diagnostics, persistence, crash reporting, and network code for event exposure.
7. Test each adapter on its native OS with real keyboards, permission-denied cases, and unsupported devices.
8. Update user-facing privacy/permission text before enabling opt-in.

## Current status

- The current `patingog-input` API carries only `KeyAction`; it has no position field.
- Current adapters map events to press/release and do not forward key identities.
- PR #105 approved the configuration boundary: a bounded, user-authored static mapping may store an approved enum position and sound settings locally; runtime event occurrences remain transient and non-serializable.
- PR #142 records approval of the closed `ansi-104-v1` vocabulary and explicit opt-in disabled by default. Native mapping review, fail-closed tests, privacy copy, and native-OS verification remain required.
- PR #114 clarified the static-configuration versus transient-event distinction in the companion privacy design.
- This proposal introduces no position-aware code and does not change runtime behavior.
- Action-only input remains the sole supported mode until all implementation gates are met.

## Approved v1 physical-position vocabulary (not enabled for runtime use)

The approved first release uses a single **US ANSI 104-key geometry profile** for position-aware input. Identifiers describe physical slots, not the legends printed on keycaps and not characters produced by a layout.

The normalized vocabulary is a closed set with these groups:

| Physical row or cluster | Position identifiers |
| --- | --- |
| Function row | `Escape`, `F1`–`F12`, `PrintScreen`, `ScrollLock`, `Pause` |
| Number row | `Backquote`, `Digit1`–`Digit0`, `Minus`, `Equal`, `Backspace` |
| Q row | `Tab`, `KeyQ`–`KeyP`, `BracketLeft`, `BracketRight`, `Backslash` |
| Home row | `CapsLock`, `KeyA`–`KeyL`, `Semicolon`, `Quote`, `Enter` |
| Shift row | `ShiftLeft`, `KeyZ`–`KeyM`, `Comma`, `Period`, `Slash`, `ShiftRight` |
| Bottom row | `ControlLeft`, `MetaLeft`, `AltLeft`, `Space`, `AltRight`, `MetaRight`, `ContextMenu`, `ControlRight` |
| Navigation cluster | `Insert`, `Home`, `PageUp`, `Delete`, `End`, `PageDown` |
| Arrow cluster | `ArrowUp`, `ArrowLeft`, `ArrowDown`, `ArrowRight` |
| Numeric keypad | `NumLock`, `NumpadDivide`, `NumpadMultiply`, `NumpadSubtract`, `Numpad7`–`Numpad9`, `NumpadAdd`, `Numpad4`–`Numpad6`, `Numpad1`–`Numpad3`, `NumpadEnter`, `Numpad0`, `NumpadDecimal` |

The enum must include an explicit `Unknown` sentinel for internal mapping results, but `Unknown` is never a configurable mapping key: adapters drop it before enqueueing. No catch-all integer or string variant is permitted.

**Compatibility boundary:** v1 does not claim support for ISO extra keys, JIS-specific keys, vendor macro keys, Fn-layer keys, or non-ANSI geometry. Those positions are unmapped and dropped; they must never be guessed from a character or substituted with a nearby key. A future layout profile requires its own versioned table and tests.

**Platform mapping requirements (deliberately no numeric constants in this proposal):**

- macOS: use only the native physical keycode field inside the event-tap callback and map it through a reviewed, explicit table. Do not query characters or keyboard-layout translation APIs.
- Windows: use only the low-level hook's scan-code and extended-key flag fields inside the callback. Do not read or map the virtual-key field. Review left/right modifier and navigation/numpad distinctions explicitly.
- Linux: use only `EV_KEY` event codes inside the adapter. Map supported codes through an explicit table; do not expose device paths, names, or raw codes.

Each platform table must map every supported identifier unambiguously, reject unknown values, and have native-OS tests. This document intentionally does not publish unverified numeric mappings or enable the feature. The current action-only contract remains unchanged.

## Proposed versioning and opt-in boundary

- Name the first profile `ansi-104-v1`; its identifier vocabulary is immutable once released.
- Persist only the user's static position-to-sound assignments and the profile identifier. Never persist runtime events.
- Unknown profile versions or position identifiers invalidate the position mapping and fall back to action-only mode; do not partially guess.
- Store one explicit user setting for position-aware mode, defaulting to disabled. Disabling it immediately returns the runtime to action-only events.
- Do not silently migrate, enable, or infer a profile from the operating system's keyboard layout.

This approved vocabulary is not authorization to change the runtime API. Implementation still requires reviewed platform tables, native hardware tests, privacy copy, and all gates above.

## Review questions

- Is the distinction between physical position and typed content clear to users?
- Is explicit opt-in acceptable, with action-only mode remaining the default?
- Should the initial mapping cover only standard keyboard positions and reject vendor-specific keys?
- Are the retention and diagnostic prohibitions sufficient for the first implementation?
