# Audio regression testing

PATINGOG's audio regression suite is designed to run without a physical audio
device. It exercises deterministic synthesis, sample limiting, voice mixing,
channel fan-out, rapid event triggers, bounded queue overload, and runtime
shutdown using offline buffers and channels.

## Required checks

Run from the repository root:

```sh
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

The Rust CI workflow runs these checks on Ubuntu, Windows, and macOS. The
workspace tests must not require an audio device, microphone, keyboard hook,
desktop session, or permission prompt.

## Covered regression cases

- Core synthesis emits finite samples within the normalized `[-1.0, 1.0]`
  range for every built-in profile and both press/release actions.
- The audio output limiter keeps mixed samples finite and within the
  `OUTPUT_CEILING`.
- The audio mixer duplicates mono output consistently to every channel in a
  multi-channel frame.
- Rapid press/release triggers exercise the fixed voice pool and verify
  rendered samples remain finite and bounded.
- Input tests cover bounded-queue saturation and disconnected consumers.
- Runtime tests cover explicit shutdown, channel disconnection, and audio sink
  failures.

## Performance measurement policy

Do not use wall-clock timing assertions as ordinary CI pass/fail conditions.
Shared CI runners are noisy and do not provide stable audio hardware latency.
Record OS, architecture, Rust version, build profile, sample rate, and workload
when comparing measurements. Compare only matching environments.

A software render benchmark measures event-to-buffer processing, not physical
keyboard-to-speaker latency. End-to-end latency requires a repeatable external
loopback measurement on the target machine and audio device. Keep those results
separate from offline test results.
