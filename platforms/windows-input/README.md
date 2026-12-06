# PATINGOG Windows Input Adapter

Native Windows keyboard input for PATINGOG, implemented as an isolated Rust package.

## Requirements

- Windows 10 or later.
- An interactive desktop session.
- User explicitly enables keyboard sounds before the application starts this adapter.

## Privacy

The low-level hook checks only the Windows keyboard message type. It does not read the keyboard event payload, virtual-key values, scan codes, characters, or typed text. It emits only `KeyAction::Press` and `KeyAction::Release` through the bounded PATINGOG input queue.

The hook always passes events to the next hook and never suppresses or changes keyboard input. A full event queue drops the sound event instead of blocking the Windows callback.

The adapter does not install itself automatically and does not request a permission prompt. Windows does not provide a macOS-style Input Monitoring permission prompt for this hook. Secure desktop surfaces such as the sign-in screen and UAC secure desktop are outside the adapter's supported scope. Availability can also be affected by desktop/session policy and other system restrictions.

## Development

Run on Windows:

```sh
cargo fmt --manifest-path platforms/windows-input/Cargo.toml -- --check
cargo check --manifest-path platforms/windows-input/Cargo.toml
cargo clippy --manifest-path platforms/windows-input/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path platforms/windows-input/Cargo.toml
```

The package is intentionally isolated from the root workspace because the Windows API boundary requires a small, audited unsafe FFI surface. The root workspace keeps `unsafe_code = "forbid"`.
