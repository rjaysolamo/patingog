# Offline event-to-audio-buffer benchmark

PATINGOG has an ignored, hardware-independent benchmark in the audio crate. It measures the time to submit one press/release trigger and mix one fixed-size stereo output buffer using the real voice bank and mixer.

Run it from the repository root in release mode:

```sh
cargo test -p patingog-audio --release benchmark_trigger_to_offline_audio_buffer -- --ignored --nocapture
```

The benchmark warms up the voice bank, then records 20,000 trigger-to-buffer durations for a 128-frame, two-channel buffer at 44.1 kHz. It prints the operating system, architecture, build profile, event count, median, p95, and maximum duration. It also verifies the final output remains finite and within the configured output ceiling.

## Interpretation

A second ignored benchmark measures an eight-event burst before each output buffer. This exercises overlapping voice activation and repeated press/release triggers under a fixed, reproducible workload:

```sh
cargo test -p patingog-audio --release benchmark_burst_triggers_to_offline_audio_buffer -- --ignored --nocapture
```

It reports the median, p95, and maximum time for each eight-event batch plus the OS, architecture, sample rate, channel count, and buffer size. The result is a per-batch processing duration; it is not a per-event latency measurement. Compare results only across like-for-like build and hardware environments.

This is a software-path benchmark, not a measurement of physical keyboard-to-speaker latency. It starts the timer immediately before the in-process voice trigger and stops after the offline mixer has filled one output buffer. It does not include OS input-hook scheduling, queue wake-up delay, CPAL callback scheduling, device buffering, DAC latency, speaker response, or acoustic propagation.

Do not use the printed numbers as a hard CI gate. Shared CI runners and different CPU architectures are not comparable. Compare only results collected with the same OS, architecture, Rust toolchain, release profile, sample rate, channel count, and buffer size.

## End-to-end measurement still required

Physical input-to-audio latency requires an external loopback setup on each target platform. Record the keyboard, audio interface/device, sample rate, buffer configuration, OS version, CPU architecture, and measurement method. Report median and tail latency from repeated trials. Do not infer a keyboard-to-speaker latency target from this offline benchmark.

No key identity, typed content, or telemetry is captured by this benchmark.


The benchmark also prints local runtime counters: total trigger calls, voice-pool overwrites, callback invocations, and rendered frames. These counters help distinguish trigger pressure from voice-pool replacement. They do not measure callback duration, CPAL hardware underruns, or end-to-end device latency.
