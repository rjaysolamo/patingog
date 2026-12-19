# Performance baseline

This document defines repeatable measurements for PATINGOG. It separates
software-only measurements from end-to-end audio latency: a queue benchmark
is not a measurement of when sound reaches a speaker.

## Bounded input queue benchmark

Run from the repository root:

```sh
cargo run -p patingog-input --example queue_bench --release
```

The benchmark offers one million alternating press/release actions to the
existing bounded input channel (capacity 256), with one producer and one
consumer. It reports the operating system, architecture, accepted and dropped
events, delivered events, elapsed time, and consumer throughput.

Run it at least five times on an otherwise idle machine. Record every run,
not just the fastest one. Compare results only when the OS, CPU, power mode,
Rust toolchain, build profile, and queue capacity match. A nonzero drop count
is an overload observation, not automatically a failure: the producer is
intentionally faster than a bounded consumer can always guarantee.

## Offline event-to-audio benchmark

For the single-trigger and eight-event burst software benchmarks, see the [offline audio benchmark guide](offline-audio-benchmark.md). These measure event-to-buffer processing only; they do not replace physical loopback measurements.

## What this benchmark does not measure

- It does not measure physical keyboard-to-speaker latency.
- It does not measure CPAL callback duration or hardware underruns.
- It does not measure CPU or memory usage of the full desktop application.
- It does not provide comparable macOS, Windows, and Linux results by itself.

Do not present queue throughput as end-to-end latency or claim a latency target
without a loopback measurement.

## End-to-end audio measurement procedure

For each platform and audio device:

1. Record the OS version, CPU, RAM, Rust version, audio device, sample rate,
   channel count, and power mode.
2. Connect a physical or electrical loopback from the audio output to a
   recording input. Do not use a software-only timestamp as a substitute for
   the acoustic path.
3. Generate a repeatable input sequence with isolated taps and bursts at
   documented intervals. Record input and output through the same capture
   clock where possible.
4. Calculate input-to-output onset latency for each event. Report sample count,
   median, p95, p99, minimum, and maximum. Document missed or overlapping
   events separately.
5. Repeat with built-in speakers and a common external output device when
   available. Keep volume and audio settings fixed between runs.
6. Save raw measurement files locally; do not add typed content, key identities,
   or personal input history to benchmark data.

## Results record

No hardware measurements are committed yet. Fill in this table only after
running the procedure on the named machine. Use N/A rather than estimating
values that were not measured.

| Platform / device | CPU / RAM | Sample rate | Runs / events | Median | p95 | p99 | Drops / notes |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| macOS / built-in output | N/A | N/A | N/A | N/A | N/A | N/A | Not measured |
| Windows / output device | N/A | N/A | N/A | N/A | N/A | N/A | Not measured |
| Linux / output device | N/A | N/A | N/A | N/A | N/A | N/A | Not measured |

## Real-time safety invariants

The audio callback must remain allocation-free, lock-free, and free of blocking
I/O and logging. Input delivery remains bounded and non-blocking; a full queue
drops the new action rather than stalling an operating-system input callback.
The desktop bridges independent keyboard and mouse workers through a
separate runtime command queue with a fixed capacity of 256. Input worker
threads may wait for command-queue capacity; native input callbacks never
write to this queue and remain non-blocking. UI controls use non-blocking
`try_send` and report a full queue rather than freezing the interface;
shutdown delivery is delegated to a helper thread. If the runtime falls behind,
the worker-side bounded input channel eventually fills and drops new events
rather than allowing memory use to grow without limit. The runtime processes at
most 64 commands per cycle, checks audio recovery, and then performs its bounded
wait; a continuously busy command queue cannot starve recovery checks.

Keyboard and mouse receivers expose only an aggregate dropped-action count;
the counter contains no event identity, button identity, timestamp, or history.
Performance work must preserve the privacy contract: no characters, key
identities, or typed text are recorded or transmitted.

## Local audio runtime counters

`AudioOutput::diagnostics()` exposes a point-in-time local snapshot of:

- accepted trigger calls;
- voice-pool overwrites when a new trigger replaces an active voice;
- audio callback invocations and rendered output frames;
- whether CPAL has reported a stream error.

The counters are in-process only. They do not record key identities, input history, or typed content, and they are not transmitted. Callback counters use relaxed atomic increments; they do not allocate, lock, log, or perform I/O.

These counters do **not** measure callback execution duration or prove the absence of hardware underruns. Use an external profiler and device-specific loopback/diagnostic tooling for those measurements. Voice-pool overwrites are not the same as bounded input-queue drops; record both separately when profiling a full session.
