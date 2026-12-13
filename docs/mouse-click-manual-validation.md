# Mouse click input manual validation

This checklist is required before PATINGOG advertises mouse click sounds as fully supported. Automated CI and adapter unit tests do not prove behavior on physical devices or under real operating-system permission settings.

**Current status:** test procedure only. No physical-device results are claimed by this document.

## Test record

Record only the test environment and pass/fail outcome. Do not capture or attach pointer coordinates, raw native events, device serial numbers, screenshots containing private content, or input histories.

| Field | Value |
| --- | --- |
| PATINGOG version / commit | |
| OS version and build | |
| CPU architecture | |
| Mouse class (built-in / USB / Bluetooth) | |
| Audio output class (built-in / external) | |
| Sample rate / selected profile | |
| Test date | |
| Tester | |

## Common checks on every platform

- [ ] Fresh launch leaves mouse monitoring stopped.
- [ ] Starting keyboard sounds alone does not start mouse monitoring.
- [ ] Mouse monitoring requires its own privacy acknowledgement and explicit Start action.
- [ ] Primary-button press and release produce the selected profile's press/release sounds.
- [ ] Secondary-button press and release produce the selected profile's press/release sounds.
- [ ] Pointer movement, scrolling, middle/extra buttons, and unrelated events produce no mouse sound.
- [ ] Stopping mouse monitoring immediately stops new mouse-triggered sounds.
- [ ] Keyboard monitoring continues when mouse monitoring is stopped.
- [ ] Mouse monitoring continues when keyboard monitoring is stopped.
- [ ] Starting/stopping either source repeatedly does not duplicate listeners or leave stale hooks.
- [ ] Closing the app using its documented quit action stops both input sources.
- [ ] No coordinates, raw codes, device identifiers, application/window information, or event history appear in logs or diagnostics.
- [ ] Existing keyboard sound behavior remains unchanged.

## macOS

Use a standard user account and test with a built-in pointing device plus an external mouse where available.

- [ ] With PATINGOG disabled in **System Settings → Privacy & Security → Input Monitoring**, Start fails closed and does not begin monitoring.
- [ ] The permission handoff opens the expected system settings location; it does not silently enable permission.
- [ ] After enabling PATINGOG, pressing Start again starts mouse monitoring without requiring a second keyboard opt-in.
- [ ] Left/right click down/up are recognized; movement, scroll, and other-button events are ignored.
- [ ] Physical clicks continue to reach the foreground application normally.
- [ ] Stop and restart release/recreate the listen-only event tap without duplicate callbacks.
- [ ] Removing Input Monitoring permission while the app is stopped prevents the next start.

## Windows

Use a standard interactive desktop session. Do not use the secure desktop for this test.

- [ ] Start installs the low-level mouse hook only after explicit opt-in.
- [ ] Left/right click down/up are recognized; movement, wheel, middle/extra buttons, and unknown messages are ignored.
- [ ] Physical clicks continue to reach the foreground application normally.
- [ ] Stop removes the hook and exits its message-loop thread.
- [ ] Repeated start/stop does not leave a hook or worker thread active.
- [ ] The app fails cleanly if hook installation is denied or unavailable.

## Linux

Use a standard user account. Do not make input device nodes world-writable and do not run PATINGOG with elevated privileges to make the test pass.

- [ ] Without read access to the relevant evdev device, Start fails closed with actionable permission guidance.
- [ ] With normal distribution-managed input-group or udev access, supported pointer devices are discovered.
- [ ] Only EV_KEY BTN_LEFT/BTN_RIGHT press/release values produce actions.
- [ ] Pointer axes, wheel events, middle/extra buttons, repeats, unknown codes, and malformed values are ignored.
- [ ] Keyboard-capable devices are not accidentally treated as mouse-only devices unless they advertise supported mouse buttons.
- [ ] Stop exits the listener thread and releases opened devices.
- [ ] Device removal and reattachment do not leave stale event delivery or duplicate readers.

## Automated checks

The CI suite must remain green for formatting, Clippy, tests, dependency audit, and all platform-specific input jobs. Automated tests should cover:

- [ ] normalized action mapping for all four supported button actions;
- [ ] rejection of motion, wheel, middle/extra buttons, repeats, and unknown values;
- [ ] bounded queue saturation without blocking native callbacks;
- [ ] disconnected consumers and failed startup;
- [ ] duplicate start rejection, stop idempotency, retryable stop failure, and drop cleanup;
- [ ] keyboard and mouse lifecycle independence.

## Release gate

Do not mark E-006 complete until the common checks and the native checks above are signed off on macOS, Windows, and Linux. If a platform cannot pass a permission or event-filtering check, keep mouse sounds unavailable on that platform rather than weakening the privacy boundary.
