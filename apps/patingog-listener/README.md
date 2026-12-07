# PATINGOG Live Listener

An interactive cross-platform keyboard-to-audio runner for macOS, Windows,
and Linux. It connects the native input manager to the audio runtime.

## Run

From the repository root:

```sh
cargo run --manifest-path apps/patingog-listener/Cargo.toml
cargo run --manifest-path apps/patingog-listener/Cargo.toml -- --profile linear
cargo run --manifest-path apps/patingog-listener/Cargo.toml -- --profile tactile
cargo run --manifest-path apps/patingog-listener/Cargo.toml -- --profile clicky
```

Monitoring starts only when this command is explicitly launched. Press Enter
in the terminal to stop the native listener and let the audio event loop drain
and shut down.

## Platform requirements

- macOS: grant PATINGOG Input Monitoring permission when prompted. If access
  was previously denied, enable it in System Settings > Privacy & Security >
  Input Monitoring, then restart the listener.
- Windows: run in an interactive desktop session. Secure desktop surfaces
  are not monitored.
- Linux: the current user needs permission to read the relevant
  `/dev/input/event*` devices. The adapter enumerates devices at startup;
  reconnect or restart after connecting a new device.

## Privacy

The native adapters expose only press/release actions. The listener does not
read key identities, scan codes, characters, device names, or typed text. It
does not store or transmit keyboard input. The input queue is bounded and
never blocks native keyboard callbacks.
