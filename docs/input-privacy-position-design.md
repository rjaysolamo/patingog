# Privacy design: physical keyboard positions

**Status:** proposal for review. This document does not enable position-aware input.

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
- persist position data in settings, manifests, files, databases, telemetry, or crash metadata;
- transmit keyboard events or position identifiers over a network;
- expose raw keycodes, scan codes, virtual-key values, or device-specific codes beyond the adapter boundary.

Diagnostics may report aggregate engine/device state only, never per-position counters or event samples.

## Runtime and queue rules

- Position-aware mode is opt-in and off by default.
- Action-only mode remains the compatibility baseline.
- Process events in memory and discard them after sound selection.
- Keep the queue bounded and callbacks non-blocking; saturation drops the newest event.
- Validate positions against the finite enum before enqueueing; invalid values fail closed.
- Add no event batching, persistence, retry buffers, or background uploads.
- Do not include event payloads in logs, tracing spans, metrics labels, or errors.
- Stopping monitoring must stop the producer and release queued position events; no position data survives the session.

## Platform adapter review

This is a source-level review, not proof of runtime behavior on every OS/device.

| Platform | Current behavior | Future change requiring review |
| --- | --- | --- |
| macOS | Listen-only Core Graphics tap maps key-down/up event types and ignores the event object. | Read only the minimum physical keycode inside the adapter, normalize immediately, and never expose the raw value. No Unicode or text context. |
| Windows | Low-level hook maps key-down/up message identifiers and ignores the keyboard payload. | Inspect only minimum physical scan-code/extended-position fields inside the adapter, normalize immediately, and never inspect virtual-key values or text. |
| Linux | evdev reader checks event type/value and currently ignores event codes. | Use EV_KEY code only inside the adapter to map a supported physical position. Never forward raw codes, device paths, or device identity. Ignore unmapped codes and repeats. |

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
- This proposal introduces no position-aware code and does not change runtime behavior.
- Action-only input remains the sole supported mode until all gates are met.

## Review questions

- Is the distinction between physical position and typed content clear to users?
- Is explicit opt-in acceptable, with action-only mode remaining the default?
- Should the initial mapping cover only standard keyboard positions and reject vendor-specific keys?
- Are the retention and diagnostic prohibitions sufficient for the first implementation?
