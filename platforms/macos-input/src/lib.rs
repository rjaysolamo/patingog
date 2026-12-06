//! Native macOS keyboard input adapter.
//!
//! This adapter observes key-down/key-up event types only. It never reads
//! keycodes, characters, Unicode strings, or application contents.

#[cfg(target_os = "macos")]
mod platform {
    use std::sync::{Arc, mpsc::sync_channel};
    use std::thread::{self, JoinHandle};

    use anyhow::{Context, Result, anyhow, bail, ensure};
    use cgevents::{
        CGEventTapOptions, CGEventType, EventTap, TapAction, TapLocation, TapPlacement, TappedEvent,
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
            Self {
                tap: None,
                worker: None,
            }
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
            ensure!(
                self.worker.is_none(),
                "macOS keyboard listener is already running"
            );
            ensure!(
                Self::has_permission(),
                "Input Monitoring permission is required; explicitly request it and enable PATINGOG in System Settings > Privacy & Security > Input Monitoring"
            );

            let (ready_sender, ready_receiver) = sync_channel(1);
            let worker = thread::Builder::new()
                .name("patingog-macos-input".to_owned())
                .spawn(move || {
                    let startup = create_keyboard_tap(events)
                        .map(Arc::new)
                        .map_err(|error| format!("{error:#}"));
                    ready_sender
                        .send(startup.as_ref().map(Arc::clone).map_err(Clone::clone))
                        .map_err(|_| anyhow!("macOS input startup receiver disconnected"))?;
                    let tap = startup.map_err(anyhow::Error::msg)?;
                    tap.run()
                        .context("macOS keyboard event tap stopped unexpectedly")
                })
                .context("failed to start macOS keyboard listener thread")?;

            let startup = match ready_receiver.recv() {
                Ok(startup) => startup,
                Err(error) => {
                    let _worker_result = worker
                        .join()
                        .map_err(|_| anyhow!("macOS keyboard listener thread panicked"))?;
                    return Err(error).context("macOS keyboard listener failed during startup");
                }
            };
            let tap = match startup {
                Ok(tap) => tap,
                Err(message) => {
                    let _worker_result = worker
                        .join()
                        .map_err(|_| anyhow!("macOS keyboard listener thread panicked"))?;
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
            if let Err(error) = self.stop_worker() {
                eprintln!("patingog: failed to stop macOS input listener: {error:#}");
            }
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
                    // A full bounded queue drops this event instead of blocking Core Graphics.
                    match events.try_send(action) {
                        Ok(()) | Err(_) => {}
                    }
                }
                TapAction::Pass
            },
        )
        .context("failed to create listen-only macOS keyboard event tap")
    }

    fn action_for_event(event: &TappedEvent<'_>) -> Option<KeyAction> {
        action_for_type(event.event_type_typed())
    }

    fn action_for_type(event_type: Option<CGEventType>) -> Option<KeyAction> {
        match event_type {
            Some(CGEventType::KeyDown) => Some(KeyAction::Press),
            Some(CGEventType::KeyUp) => Some(KeyAction::Release),
            _ => None,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::action_for_type;
        use cgevents::CGEventType;
        use patingog_core::KeyAction;

        #[test]
        fn maps_only_key_down_and_key_up() {
            assert_eq!(
                action_for_type(Some(CGEventType::KeyDown)),
                Some(KeyAction::Press)
            );
            assert_eq!(
                action_for_type(Some(CGEventType::KeyUp)),
                Some(KeyAction::Release)
            );
            assert_eq!(action_for_type(Some(CGEventType::FlagsChanged)), None);
            assert_eq!(action_for_type(None), None);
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
