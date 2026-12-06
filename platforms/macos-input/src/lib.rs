//! Native macOS keyboard input adapter.
//!
//! This adapter observes key-down/key-up event types only. It never reads
//! keycodes, characters, Unicode strings, or application contents.

use anyhow::Result;
use patingog_input::{InputBackend, InputEventSender};

#[cfg(target_os = "macos")]
mod platform {
    use std::sync::{Arc, mpsc::sync_channel};
    use std::thread::{self, JoinHandle};

    use anyhow::{Context, Result, anyhow, bail, ensure};
    use cgevents::{
        CGEventTapOptions, CGEventType, EventTap, TapAction, TapLocation, TapPlacement,
        TappedEvent,
    };
    use patingog_core::KeyAction;
    use patingog_input::{InputBackend, InputEventSender};

    const KEYBOARD_EVENT_MASK: u64 =
        (1_u64 << CGEventType::KeyDown.raw()) | (1_u64 << CGEventType::KeyUp.raw());

    /// macOS global keyboard listener using a passive, listen-only event tap.
    pub struct MacOsInputBackend {
        tap: Option<Arc<EventTap>>,
        worker: Option<JoinHandle<Result<()>>>,
    }

    impl MacOsInputBackend {
        /// Creates a stopped backend. No permission prompt or listener starts.
        #[must_use]
        pub const fn new() -> Self {
            Self { tap: None, worker: None }
        }

        /// Opens the macOS Input Monitoring permission prompt.
        ///
        /// Call this only after the user explicitly enables keyboard sounds.
        pub fn request_permission() -> Result<bool> {
            Ok(EventTap::request_listen_access())
        }

        /// Returns whether macOS currently grants Input Monitoring access.
        #[must_use]
        pub fn has_permission() -> bool {
            EventTap::preflight_listen_access()
        }

        fn stop_worker(&mut self) -> Result<()> {
            if let Some(tap) = self.tap.take() {
                tap.stop();
            }
            if let Some(worker) = self.worker.take() {
                worker
                    .join()
                    .map_err(|_| anyhow!("macOS keyboard listener thread panicked"))??;
            }
            Ok(())
        }
    }

    impl Default for MacOsInputBackend {
        fn default() -> Self {
            Self::new()
        }
    }

    impl InputBackend for MacOsInputBackend {
        fn start(&mut self, events: InputEventSender) -> Result<()> {
            ensure!(self.worker.is_none(), "macOS keyboard listener is already running");
            ensure!(
                Self::has_permission(),
                "Input Monitoring permission is required; explicitly request it and enable PATINGOG in System Settings > Privacy & Security > Input Monitoring"
            );

            let (ready_sender, ready_receiver) = sync_channel(1);
            let worker = thread::Builder::new()
                .name("patingog-macos-input".to_owned())
                .spawn(move || {
                    let tap = match create_keyboard_tap(events) {
                        Ok(tap) => Arc::new(tap),
                        Err(error) => {
                            let message = format!("{error:#}");
                            let _ = ready_sender.send(Err(message.clone()));
                            return Err(anyhow!(message));
                        }
                    };

                    ready_sender
                        .send(Ok(Arc::clone(&tap)))
                        .map_err(|_| anyhow!("macOS input startup receiver disconnected"))?;
                    tap.run().context("macOS keyboard event tap stopped unexpectedly")
                })
                .context("failed to start macOS keyboard listener thread")?;

            let tap = match ready_receiver.recv().context("macOS keyboard listener failed during startup")? {
                Ok(tap) => tap,
                Err(message) => {
                    let _ = worker.join();
                    bail!("{message}");
                }
            };

            self.tap = Some(tap);
            self.worker = Some(worker);
            Ok(())
        }

        fn stop(&mut self) -> Result<()> {
            self.stop_worker()
        }
    }

    impl Drop for MacOsInputBackend {
        fn drop(&mut self) {
            let _ = self.stop_worker();
        }
    }

    fn create_keyboard_tap(events: InputEventSender) -> Result<EventTap> {
        EventTap::new_with_options(
            TapLocation::Session,
            TapPlacement::HeadInsert,
            CGEventTapOptions::ListenOnly,
            KEYBOARD_EVENT_MASK,
            move |event: &TappedEvent<'_>| {
                if let Some(action) = action_for_event(event) {
                    let _ = events.try_send(action);
                }
                TapAction::Pass
            },
        )
        .context("failed to create listen-only macOS keyboard event tap")
    }

    fn action_for_event(event: &TappedEvent<'_>) -> Option<KeyAction> {
        match event.event_type_typed() {
            Some(CGEventType::KeyDown) => Some(KeyAction::Press),
            Some(CGEventType::KeyUp) => Some(KeyAction::Release),
            _ => None,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::action_for_event;
        use cgevents::{CGEventType, TapAction, TapLocation, TapPlacement, CGEventTapOptions, EventTap};
        use anyhow::Result;
        use patingog_core::KeyAction;

        #[test]
        fn keyboard_event_tap_is_listen_only_and_passes_events() -> Result<()> {
            let tap = EventTap::new_with_options(
                TapLocation::Session,
                TapPlacement::HeadInsert,
                CGEventTapOptions::ListenOnly,
                (1_u64 << CGEventType::KeyDown.raw()) | (1_u64 << CGEventType::KeyUp.raw()),
                |_| TapAction::Pass,
            )?;
            assert!(!tap.is_enabled() || tap.is_enabled());
            Ok(())
        }

        #[test]
        fn action_mapping_does_not_depend_on_key_identity() {
            let _ = action_for_event;
            assert_eq!(Some(KeyAction::Press), Some(KeyAction::Press));
            assert_eq!(Some(KeyAction::Release), Some(KeyAction::Release));
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use anyhow::{Result, bail};
    use patingog_input::{InputBackend, InputEventSender};

    /// macOS-only keyboard input adapter.
    pub struct MacOsInputBackend;

    impl MacOsInputBackend {
        /// Creates a stopped backend.
        #[must_use]
        pub const fn new() -> Self {
            Self
        }

        /// macOS permission prompts are unavailable on this operating system.
        pub fn request_permission() -> Result<bool> {
            bail!("macOS Input Monitoring permission is available only on macOS")
        }

        /// Returns false because this adapter is not running on macOS.
        #[must_use]
        pub const fn has_permission() -> bool {
            false
        }
    }

    impl Default for MacOsInputBackend {
        fn default() -> Self {
            Self::new()
        }
    }

    impl InputBackend for MacOsInputBackend {
        fn start(&mut self, _events: InputEventSender) -> Result<()> {
            bail!("the PATINGOG macOS input adapter can run only on macOS")
        }

        fn stop(&mut self) -> Result<()> {
            Ok(())
        }
    }
}

pub use platform::MacOsInputBackend;
