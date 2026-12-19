# Privacy design proposal: position-aware input events

**Status: maintainer-approved v1 scope and opt-in boundary; native mapping review and implementation gates remain open. No position-aware input code is implemented.**

PATINGOG currently forwards only `KeyAction::Press` and
`KeyAction::Release`. Platform adapters intentionally discard key identity.
This document proposes a narrow design for future per-position and spatial
features; it does not authorize those features to ship before review.

## Security and privacy goals

- Preserve the existing no-typed-text contract.
- Never read or derive Unicode characters, text strings, keyboard layout
  characters, application content, window titles, or clipboard contents.
- Never keep a key-event history.
- Never log, transmit, or include event positions in crash reports or telemetry.
- Keep event transport bounded and non-blocking.
- Keep position-aware behavior disabled by default until explicitly enabled.
- Preserve the existing action-only path when advanced features are disabled.

## Proposed event boundary

If the maintainer approves position-aware features, the only new event field
should be a closed, validated physical-position enum. It must not be a raw
character, virtual-key value, scan code, or platform-specific keycode.

A conceptual event shape is:

```rust
enum PhysicalKeyPosition {
    // Explicit, finite positions defined by a reviewed versioned table.
}

struct PositionEvent {
    action: KeyAction,
    position: PhysicalKeyPosition,
}
```

This is illustrative only; it is not an API commitment or implementation.

The adapter may inspect the minimum platform-native identifier required to
map an event to the approved enum, but it must discard the native identifier
immediately after mapping. The mapping must not consult keyboard layout text
or character translation APIs. Unknown, malformed, unmappable, or unsupported
positions must fail closed and produce no position-aware event. The ordinary
action-only behavior may continue only if that fallback is explicitly enabled.

The enum must be finite, versioned, and validated before it enters the bounded
queue. Do not use strings supplied by the operating system or user as event
identifiers. Do not include an event timestamp unless a reviewed audio feature
demonstrates it is strictly necessary.

## Platform constraints to review

| Platform | Existing behavior | Additional review required |
| --- | --- | --- |
| macOS | Listen-only event tap; current callback ignores event payload | Confirm the exact native field needed for physical mapping, Input Monitoring implications, and that no character translation is invoked |
| Windows | Low-level hook; current callback ignores keyboard payload | Review the minimum hook field needed, ensure no text APIs or payload logging, and keep the hook non-suppressing |
| Linux | evdev; current adapter ignores event codes and forwards press/release values | Review a stable physical-position mapping without retaining device identity, key history, or device metadata |

Do not implement one platform by silently weakening another platform's privacy
contract. If a platform cannot provide the approved mapping safely, it must
remain action-only.

## Storage and lifecycle boundary

Runtime position-event occurrences must exist only long enough to select and
trigger the current sound. Event occurrences, native identifiers, timestamps,
counts, and event history must never be written to disk, logs, telemetry,
network requests, diagnostic reports, or analytics. Clear transient event
state on stop, disconnect, application shutdown, and permission loss.

**Resolved configuration boundary:** as recorded in PR #105, local
configuration may store a bounded, user-authored mapping from an approved
physical-position enum value to sound settings. This static configuration is
not an event occurrence or event history. It must not contain raw scan codes,
native keycodes, typed text, timestamps, observed key sequences, or learned
behavior. Runtime events remain transient and must never be serialized. The
position enum and its version must be explicitly approved before this mapping
is implemented or enabled.

## Threat model and failure behavior

| Threat | Required mitigation |
| --- | --- |
| Typed text accidentally enters the event API | Use a closed enum only; no strings, characters, text fields, or layout translation |
| Native key identity leaks beyond adapter | Convert once to the approved enum and discard native values |
| Unknown or malformed identifier | Reject; never coerce to a nearby position |
| Event queue saturation | Drop the new optional position event; never block the OS callback |
| Position data leaks through diagnostics | Do not log, serialize, persist, or transmit runtime events |
| Platform behavior differs | Keep unsupported platform behavior action-only |
| Advanced feature is enabled unexpectedly | Disabled by default; explicit user opt-in and visible status |
| Stop or device disconnect leaves stale state | Clear transient state and stop forwarding immediately |

## Required tests before implementation

- Prove the event type cannot carry a character, string, text, or raw platform
  keycode.
- Test every valid enum value and reject unknown numeric or serialized values.
- Test that malformed and unsupported native identifiers produce no event.
- Test that queue saturation is non-blocking and bounded.
- Test stop, restart, permission loss, and device disconnect behavior.
- Test that diagnostics and persistence code cannot serialize runtime events.
- Retain regression tests proving the action-only path remains unchanged.
- Review each platform adapter independently.

## Maintainer decisions required

- [x] Resolve the conflict between transient runtime positions and local
  per-position configuration: static user-authored mappings may be stored
  locally; runtime event occurrences may not.
- [x] Approve the finite `ansi-104-v1` physical-position vocabulary proposed in the companion design. The identifiers describe physical slots, not characters; ISO/JIS/vendor-specific positions remain unsupported and are dropped.
- [x] Approve explicit opt-in with position-aware mode disabled by default. Action-only mode remains the default and fallback; unknown profile versions or identifiers fail closed.
- [ ] Review platform-specific permission and native-field behavior.
- [ ] Approve the threat model and tests before implementation begins.

Native mapping review and the required tests below remain mandatory before any runtime position-aware API is implemented. Issues #58 and #59 remain blocked until each platform mapping is reviewed and tested; the existing action-only event API remains unchanged in the meantime.
