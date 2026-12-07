# PATINGOG Desktop

The first desktop application milestone uses Dioxus Desktop to provide a native cross-platform preferences window.

## Run

```sh
cargo run --manifest-path apps/patingog-desktop/Cargo.toml
```

## Current scope

- Seven selectable sound packs: Linear, Brown Switch, Blue Switch, Creamy, Thock, Typewriter, and Silent.
- Click any sound card to preview it without starting keyboard monitoring.
- Profile changes apply immediately to an active session and are saved with local preferences.
- Local volume preference and mute setting.
- Explicit save to the operating system's application configuration directory.
- Explicit Start and Stop controls for native keyboard monitoring.
- Selected sound profile is applied at session start and can be changed live; volume and mute changes are applied live.
- The audio runtime and native input manager are owned by a dedicated worker thread. The audio stream is created and used on that same thread, keeping the Dioxus window responsive and respecting CPAL's platform thread-affinity constraints.
- Monitoring is never started automatically. On macOS, the application requests Input Monitoring permission only after Start is selected. Windows and Linux follow their platform-specific access requirements.
- No network requests. Input adapters forward only key press/release actions; they do not read typed characters, key identities, scan codes, or text.

## System tray

PATINGOG creates a native system-tray menu on macOS, Windows, and Linux with Open PATINGOG, Start keyboard sounds, Stop keyboard sounds, and Quit actions. Closing the control-panel window hides it instead of stopping the app; use the tray menu to reopen it or quit. Quit closes the application, which drops the runtime command channel so the input worker exits and releases its native listener.

The tray menu does not start monitoring automatically. Start keyboard sounds still follows the same explicit permission and runtime startup path as the control-panel button. If the operating system does not provide a usable tray backend, the app reports the tray initialization error in its status area.

Packaging and installer integration remain follow-up milestones.

## Linux build requirements

Install the Dioxus Desktop WebView dependencies before building:

```sh
sudo apt-get install --yes build-essential pkg-config libgtk-3-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev
```

See the [Dioxus Desktop guide](https://dioxuslabs.com/learn/0.7/guides/platforms/desktop/) for platform-specific requirements.
