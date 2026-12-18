//! Native macOS keyboard input adapter.
//!
//! This adapter observes key-down/key-up event types only. It never reads
//! keycodes, characters, Unicode strings, or application contents.

#[cfg(target_os = "macos")]
mod platform {
    use std::process::Command;
    use std::sync::mpsc::{self, SyncSender};
    use std::thread::{self, JoinHandle};

    use anyhow::{Context, Result, anyhow, bail, ensure};
    use core_foundation::runloop::CFRunLoop;
    use core_graphics::event::{
        CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType,
        CallbackResult,
    };
    use patingog_core::KeyAction;
    use patingog_input::mouse::{
        MouseAction, MouseButton, MouseInputBackend, MouseInputEventSender,
    };
    use patingog_input::{InputBackend, InputEventSender};

    const INPUT_MONITORING_SETTINGS: &str =
        "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent";

    /// macOS global keyboard listener using a passive, listen-only event tap.
    pub struct MacOsInputBackend {
        run_loop: Option<CFRunLoop>,
        worker: Option<JoinHandle<Result<()>>>,
    }

    impl MacOsInputBackend {
        /// Creates a stopped backend. No permission prompt or listener starts.
        #[must_use]
        pub const fn new() -> Self {
            Self {
                run_loop: None,
                worker: None,
            }
        }

        /// Opens the macOS Input Monitoring settings when access is missing.
        ///
        /// The user must enable PATINGOG in System Settings, then press Start again.
        /// This deliberately uses the system settings UI instead of a Swift bridge.
        pub fn request_permission() -> Result<bool> {
            if Self::has_permission() {
                return Ok(true);
            }

            Command::new("open")
                .arg(INPUT_MONITORING_SETTINGS)
                .spawn()
                .context("could not open macOS Input Monitoring settings")?;

            Ok(false)
        }

        /// Checks whether macOS permits creation of a listen-only keyboard event tap.
        #[must_use]
        pub fn has_permission() -> bool {
            CGEventTap::new(
                CGEventTapLocation::Session,
                CGEventTapPlacement::HeadInsertEventTap,
                CGEventTapOptions::ListenOnly,
                vec![CGEventType::KeyDown, CGEventType::KeyUp],
                |_proxy, _event_type, _event| CallbackResult::Keep,
            )
            .is_ok()
        }

        fn stop_worker(&mut self) -> Result<()> {
            if let Some(run_loop) = self.run_loop.take() {
                run_loop.stop();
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
                "Input Monitoring permission is required; enable PATINGOG in System Settings > Privacy & Security > Input Monitoring, then press Start again"
            );

            let (ready_sender, ready_receiver) = mpsc::sync_channel(1);
            let error_sender = ready_sender.clone();
            let worker = thread::Builder::new()
                .name("patingog-macos-input".to_owned())
                .spawn(move || run_keyboard_tap(events, ready_sender, error_sender))
                .context("failed to start macOS keyboard listener thread")?;

            let run_loop = match ready_receiver.recv() {
                Ok(Ok(run_loop)) => run_loop,
                Ok(Err(message)) => {
                    let _worker_result = worker
                        .join()
                        .map_err(|_| anyhow!("macOS keyboard listener thread panicked"))?;
                    bail!("{message}");
                }
                Err(error) => {
                    let worker_result = worker
                        .join()
                        .map_err(|_| anyhow!("macOS keyboard listener thread panicked"))?;
                    worker_result?;
                    return Err(error).context("macOS keyboard listener failed during startup");
                }
            };

            self.run_loop = Some(run_loop);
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

    fn run_keyboard_tap(
        events: InputEventSender,
        ready_sender: SyncSender<Result<CFRunLoop, String>>,
        error_sender: SyncSender<Result<CFRunLoop, String>>,
    ) -> Result<()> {
        let result = CGEventTap::with_enabled(
            CGEventTapLocation::Session,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::ListenOnly,
            vec![CGEventType::KeyDown, CGEventType::KeyUp],
            move |_proxy, event_type, _event| {
                if let Some(action) = action_for_type(event_type) {
                    // A full bounded queue drops this event instead of blocking Core Graphics.
                    let _ = events.try_send(action);
                }
                CallbackResult::Keep
            },
            || {
                ready_sender
                    .send(Ok(CFRunLoop::get_current()))
                    .map_err(|_| anyhow!("macOS input startup receiver disconnected"))?;
                CFRunLoop::run_current();
                Ok::<(), anyhow::Error>(())
            },
        );

        match result {
            Ok(run_loop_result) => run_loop_result,
            Err(()) => {
                let message = "failed to create listen-only macOS keyboard event tap; check Input Monitoring permission";
                let _ = error_sender.send(Err(message.to_owned()));
                bail!("{message}");
            }
        }
    }

    fn action_for_type(event_type: CGEventType) -> Option<KeyAction> {
        match event_type {
            CGEventType::KeyDown => Some(KeyAction::Press),
            CGEventType::KeyUp => Some(KeyAction::Release),
            _ => None,
        }
    }

    fn mouse_action_for_type(event_type: CGEventType) -> Option<MouseAction> {
        let (button, action) = match event_type {
            CGEventType::LeftMouseDown => (MouseButton::Primary, KeyAction::Press),
            CGEventType::LeftMouseUp => (MouseButton::Primary, KeyAction::Release),
            CGEventType::RightMouseDown => (MouseButton::Secondary, KeyAction::Press),
            CGEventType::RightMouseUp => (MouseButton::Secondary, KeyAction::Release),
            _ => return None,
        };

        Some(MouseAction { button, action })
    }


    #[cfg(test)]
    mod tests {
        use super::{action_for_type, mouse_action_for_type};
        use core_graphics::event::CGEventType;
        use patingog_core::KeyAction;
        use patingog_input::mouse::{MouseAction, MouseButton};

        #[test]
        fn maps_only_primary_and_secondary_mouse_button_events() {
            assert_eq!(
                mouse_action_for_type(CGEventType::LeftMouseDown),
                Some(MouseAction {
                    button: MouseButton::Primary,
                    action: KeyAction::Press
                })
            );
            assert_eq!(
                mouse_action_for_type(CGEventType::LeftMouseUp),
                Some(MouseAction {
                    button: MouseButton::Primary,
                    action: KeyAction::Release
                })
            );
            assert_eq!(
                mouse_action_for_type(CGEventType::RightMouseDown),
                Some(MouseAction {
                    button: MouseButton::Secondary,
                    action: KeyAction::Press
                })
            );
            assert_eq!(
                mouse_action_for_type(CGEventType::RightMouseUp),
                Some(MouseAction {
                    button: MouseButton::Secondary,
                    action: KeyAction::Release
                })
            );
        }

        #[test]
        fn ignores_motion_scroll_and_other_mouse_events() {
            assert_eq!(mouse_action_for_type(CGEventType::MouseMoved), None);
            assert_eq!(mouse_action_for_type(CGEventType::ScrollWheel), None);
            assert_eq!(mouse_action_for_type(CGEventType::OtherMouseDown), None);
            assert_eq!(mouse_action_for_type(CGEventType::OtherMouseUp), None);
        }

        #[test]
        fn maps_only_key_down_and_key_up() {
            assert_eq!(
                action_for_type(CGEventType::KeyDown),
                Some(KeyAction::Press)
            );
            assert_eq!(
                action_for_type(CGEventType::KeyUp),
                Some(KeyAction::Release)
            );
            assert_eq!(action_for_type(CGEventType::FlagsChanged), None);
            assert_eq!(action_for_type(CGEventType::MouseMoved), None);
        }
    }
    /// macOS passive mouse-button listener with an independent lifecycle.
    ///
    /// The callback classifies only the four primary/secondary button event
    /// types and never reads the native event object.
    pub struct MacOsMouseInputBackend {
        run_loop: Option<CFRunLoop>,
        worker: Option<JoinHandle<Result<()>>>,
    }

    impl MacOsMouseInputBackend {
        /// Creates a stopped backend without requesting permission.
        #[must_use]
        pub const fn new() -> Self {
            Self {
                run_loop: None,
                worker: None,
            }
        }

        /// Opens Input Monitoring settings when the application lacks permission.
        ///
        /// The user must enable PATINGOG and then explicitly press Start again.
        pub fn request_permission() -> Result<bool> {
            MacOsInputBackend::request_permission()
        }

        /// Checks whether macOS permits a listen-only mouse event tap.
        #[must_use]
        pub fn has_permission() -> bool {
            CGEventTap::new(
                CGEventTapLocation::Session,
                CGEventTapPlacement::HeadInsertEventTap,
                CGEventTapOptions::ListenOnly,
                vec![
                    CGEventType::LeftMouseDown,
                    CGEventType::LeftMouseUp,
                    CGEventType::RightMouseDown,
                    CGEventType::RightMouseUp,
                ],
                |_proxy, _event_type, _event| CallbackResult::Keep,
            )
            .is_ok()
        }

        fn stop_worker(&mut self) -> Result<()> {
            if let Some(run_loop) = self.run_loop.take() {
                run_loop.stop();
            }
            if let Some(worker) = self.worker.take() {
                worker
                    .join()
                    .map_err(|_| anyhow!("macOS mouse listener thread panicked"))??;
            }
            Ok(())
        }
    }

    impl Default for MacOsMouseInputBackend {
        fn default() -> Self {
            Self::new()
        }
    }

    impl MouseInputBackend for MacOsMouseInputBackend {
        fn start(&mut self, events: MouseInputEventSender) -> Result<()> {
            ensure!(
                self.worker.is_none(),
                "macOS mouse listener is already running"
            );
            ensure!(
                Self::has_permission(),
                "Input Monitoring permission is required; enable PATINGOG in System Settings > Privacy & Security > Input Monitoring"
            );

            let (ready_sender, ready_receiver) = mpsc::sync_channel(1);
            let error_sender = ready_sender.clone();
            let worker = thread::Builder::new()
                .name("patingog-macos-mouse-input".to_owned())
                .spawn(move || run_mouse_tap(events, ready_sender, error_sender))
                .context("failed to start macOS mouse listener thread")?;

            let run_loop = match ready_receiver.recv() {
                Ok(Ok(run_loop)) => run_loop,
                Ok(Err(message)) => {
                    let _worker_result = worker
                        .join()
                        .map_err(|_| anyhow!("macOS mouse listener thread panicked"))?;
                    bail!("{message}");
                }
                Err(error) => {
                    let worker_result = worker
                        .join()
                        .map_err(|_| anyhow!("macOS mouse listener thread panicked"))?;
                    worker_result?;
                    return Err(error).context("macOS mouse listener failed during startup");
                }
            };

            self.run_loop = Some(run_loop);
            self.worker = Some(worker);
            Ok(())
        }

        fn stop(&mut self) -> Result<()> {
            self.stop_worker()
        }
    }

    impl Drop for MacOsMouseInputBackend {
        fn drop(&mut self) {
            if let Err(error) = self.stop_worker() {
                eprintln!("patingog: failed to stop macOS mouse listener: {error:#}");
            }
        }
    }

    fn run_mouse_tap(
        events: MouseInputEventSender,
        ready_sender: SyncSender<Result<CFRunLoop, String>>,
        error_sender: SyncSender<Result<CFRunLoop, String>>,
    ) -> Result<()> {
        let result = CGEventTap::with_enabled(
            CGEventTapLocation::Session,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::ListenOnly,
            vec![
                CGEventType::LeftMouseDown,
                CGEventType::LeftMouseUp,
                CGEventType::RightMouseDown,
                CGEventType::RightMouseUp,
            ],
            move |_proxy, event_type, _event| {
                if let Some(action) = mouse_action_for_type(event_type) {
                    let _ = events.try_send(action);
                }
                CallbackResult::Keep
            },
            || {
                ready_sender
                    .send(Ok(CFRunLoop::get_current()))
                    .map_err(|_| anyhow!("macOS mouse startup receiver disconnected"))?;
                CFRunLoop::run_current();
                Ok::<(), anyhow::Error>(())
            },
        );

        match result {
            Ok(run_loop_result) => run_loop_result,
            Err(()) => {
                let message = "failed to create listen-only macOS mouse event tap; check Input Monitoring permission";
                let _ = error_sender.send(Err(message.to_owned()));
                bail!("{message}");
            }
        }
    }

    fn mouse_action_for_type(event_type: CGEventType) -> Option<MouseAction> {
        let (button, action) = match event_type {
            CGEventType::LeftMouseDown => (MouseButton::Primary, KeyAction::Press),
            CGEventType::LeftMouseUp => (MouseButton::Primary, KeyAction::Release),
            CGEventType::RightMouseDown => (MouseButton::Secondary, KeyAction::Press),
            CGEventType::RightMouseUp => (MouseButton::Secondary, KeyAction::Release),
            _ => return None,
        };

        Some(MouseAction { button, action })
    }

    #[cfg(test)]
    mod tests {
        use super::{action_for_type, mouse_action_for_type};
        use core_graphics::event::CGEventType;
        use patingog_core::KeyAction;
        use patingog_input::mouse::{MouseAction, MouseButton};

        #[test]
        fn maps_only_primary_and_secondary_mouse_button_events() {
            assert_eq!(
                mouse_action_for_type(CGEventType::LeftMouseDown),
                Some(MouseAction {
                    button: MouseButton::Primary,
                    action: KeyAction::Press
                })
            );
            assert_eq!(
                mouse_action_for_type(CGEventType::LeftMouseUp),
                Some(MouseAction {
                    button: MouseButton::Primary,
                    action: KeyAction::Release
                })
            );
            assert_eq!(
                mouse_action_for_type(CGEventType::RightMouseDown),
                Some(MouseAction {
                    button: MouseButton::Secondary,
                    action: KeyAction::Press
                })
            );
            assert_eq!(
                mouse_action_for_type(CGEventType::RightMouseUp),
                Some(MouseAction {
                    button: MouseButton::Secondary,
                    action: KeyAction::Release
                })
            );
        }

        #[test]
        fn ignores_motion_scroll_and_other_mouse_events() {
            assert_eq!(mouse_action_for_type(CGEventType::MouseMoved), None);
            assert_eq!(mouse_action_for_type(CGEventType::ScrollWheel), None);
            assert_eq!(mouse_action_for_type(CGEventType::OtherMouseDown), None);
            assert_eq!(mouse_action_for_type(CGEventType::OtherMouseUp), None);
        }

        #[test]
        fn maps_only_key_down_and_key_up() {
            assert_eq!(
                action_for_type(CGEventType::KeyDown),
                Some(KeyAction::Press)
            );
            assert_eq!(
                action_for_type(CGEventType::KeyUp),
                Some(KeyAction::Release)
            );
            assert_eq!(action_for_type(CGEventType::FlagsChanged), None);
            assert_eq!(action_for_type(CGEventType::MouseMoved), None);
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use anyhow::{Result, bail};
    use patingog_input::mouse::{MouseInputBackend, MouseInputEventSender};
    use patingog_input::{InputBackend, InputEventSender};

    /// macOS-only keyboard input adapter.
    pub struct MacOsInputBackend;

    /// macOS-only mouse input adapter.
    pub struct MacOsMouseInputBackend;

    impl MacOsMouseInputBackend {
        /// Creates a stopped backend.
        #[must_use]
        pub const fn new() -> Self {
            Self
        }

        /// macOS Input Monitoring is unavailable on this operating system.
        pub fn request_permission() -> Result<bool> {
            bail!("macOS Input Monitoring permission is available only on macOS")
        }

        /// Returns false because macOS mouse monitoring is unavailable here.
        #[must_use]
        pub const fn has_permission() -> bool {
            false
        }
    }

    impl Default for MacOsMouseInputBackend {
        fn default() -> Self {
            Self::new()
        }
    }

    impl MouseInputBackend for MacOsMouseInputBackend {
        fn start(&mut self, _events: MouseInputEventSender) -> Result<()> {
            bail!("the PATINGOG macOS mouse input adapter can run only on macOS")
        }

        fn stop(&mut self) -> Result<()> {
            Ok(())
        }
    }

    impl MacOsInputBackend {
        /// Creates a stopped backend.
        #[must_use]
        pub const fn new() -> Self {
            Self
        }

        /// macOS Input Monitoring is unavailable on this operating system.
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

pub use platform::{MacOsInputBackend, MacOsMouseInputBackend};
