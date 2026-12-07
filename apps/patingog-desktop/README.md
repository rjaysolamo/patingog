# PATINGOG Desktop

The first desktop application milestone uses Dioxus Desktop to provide a native cross-platform preferences window.

## Run

```sh
cargo run --manifest-path apps/patingog-desktop/Cargo.toml
```

## Current scope

- Linear, Tactile, and Clicky profile preference.
- Local volume preference and mute setting.
- Explicit save to the operating system's application configuration directory.
- Explicit Start and Stop controls for native keyboard monitoring.
- Selected profile is applied when a session starts; volume and mute changes are applied live.
- The audio runtime and native input manager are owned by a dedicated worker thread. The audio stream is created and used on that same thread, keeping the Dioxus window responsive and respecting CPAL's platform thread-affinity constraints.
- Monitoring is never started automatically. On macOS, the application requests Input Monitoring permission only after Start is selected. Windows and Linux follow their platform-specific access requirements.
- No network requests. Input adapters forward only key press/release actions; they do not read typed characters, key identities, scan codes, or text.

System-tray integration and packaging remain follow-up milestones.

## Linux build requirements

Install the Dioxus Desktop WebView dependencies before building:

```sh
sudo apt-get install --yes build-essential pkg-config libgtk-3-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev
```

See the [Dioxus Desktop guide](https://dioxuslabs.com/learn/0.7/guides/platforms/desktop/) for platform-specific requirements.
