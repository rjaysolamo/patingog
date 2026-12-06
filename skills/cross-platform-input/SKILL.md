---
name: cross-platform-input
description: Design and review keyboard event adapters for macOS, Windows, and Linux.
---

# Cross-platform input skill

Use this skill when implementing keyboard event capture, permissions, device handling, or platform-specific input behavior.

## Architecture

- Keep shared event types and policy in platform-independent Rust crates.
- Put operating-system APIs in isolated platform adapters.
- Define explicit capability and permission states; do not silently claim global monitoring is active.
- Make listener startup, cancellation, errors, and shutdown deterministic.

## Platform constraints

- macOS: document and handle the relevant Input Monitoring / Accessibility permission requirements for the selected API.
- Windows: use a supported low-level input mechanism with a clear install/uninstall lifecycle and avoid blocking the hook callback.
- Linux: treat X11 and Wayland separately. Do not assume global key observation is available to ordinary Wayland clients; document supported backends and limitations.

## Privacy and safety

- Process key-down/key-up signals only when possible.
- Never collect typed characters, text fields, clipboard contents, or application content.
- Do not persist or transmit keyboard events.
- Request only the permissions necessary for the selected backend.
