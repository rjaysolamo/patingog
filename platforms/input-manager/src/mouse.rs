//! Independent lifecycle for explicitly enabled mouse input.
//!
//! Constructing this manager does not start monitoring or request permissions.
//! The application must call `start` only after a separate user opt-in.

use anyhow::{Context, Result, ensure};
use patingog_input::mouse::{MouseInputBackend, MouseInputEventReceiver, mouse_event_channel};

/// Owns one mouse backend without affecting keyboard input.
pub struct PlatformMouseInput {
    backend: Box<dyn MouseInputBackend>,
    active: bool,
}

impl PlatformMouseInput {
    /// Creates a stopped mouse manager around the selected platform backend.
    #[must_use]
    /// Creates a stopped manager for the current operating system.
    ///
    /// No device is enumerated, no hook is installed, and no permission is
    /// requested until the caller explicitly invokes `start`.
    #[must_use]
    pub fn new() -> Self {
        Self::with_backend(platform_mouse_backend())
    }

    pub fn with_backend(backend: Box<dyn MouseInputBackend>) -> Self {
        Self {
            backend,
            active: false,
        }
    }

    /// Opens the macOS Input Monitoring settings if mouse permission is missing.
    ///
    /// On other platforms, permission is checked by the native adapter at start.
    pub fn request_permission(&self) -> Result<()> {
        #[cfg(target_os = "macos")]
        ensure!(
            patingog_macos_input::MacOsMouseInputBackend::request_permission()
                .context("failed to open macOS Input Monitoring settings")?,
            "enable PATINGOG in System Settings > Privacy & Security > Input Monitoring, then press Start again"
        );

        Ok(())
    }

    /// Starts mouse monitoring after explicit user opt-in.
    ///
    /// The returned receiver contains only normalized primary/secondary
    /// button press/release actions. The queue is bounded and non-blocking.
    pub fn start(&mut self, queue_capacity: usize) -> Result<MouseInputEventReceiver> {
        ensure!(!self.active, "PATINGOG mouse input is already running");

        let (sender, receiver) = mouse_event_channel(queue_capacity);
        self.backend
            .start(sender)
            .context("failed to start the native mouse input adapter")?;
        self.active = true;

        Ok(receiver)
    }

    /// Stops mouse monitoring without changing keyboard input state.
    pub fn stop(&mut self) -> Result<()> {
        if !self.active {
            return Ok(());
        }

        self.backend
            .stop()
            .context("failed to stop the native mouse input adapter")?;
        self.active = false;
        Ok(())
    }

    /// Returns whether mouse monitoring is active.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.active
    }
}

impl Drop for PlatformMouseInput {
    fn drop(&mut self) {
        if self.active {
            let _ = self.backend.stop();
            self.active = false;
        }
    }
}

#[cfg(target_os = "macos")]
fn platform_mouse_backend() -> Box<dyn MouseInputBackend> {
    Box::new(patingog_macos_input::MacOsMouseInputBackend::new())
}

#[cfg(target_os = "windows")]
fn platform_mouse_backend() -> Box<dyn MouseInputBackend> {
    Box::new(patingog_windows_input::WindowsMouseInputBackend::new())
}

#[cfg(target_os = "linux")]
fn platform_mouse_backend() -> Box<dyn MouseInputBackend> {
    Box::new(patingog_linux_input::LinuxMouseInputBackend::new())
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
fn platform_mouse_backend() -> Box<dyn MouseInputBackend> {
    Box::new(UnsupportedMouseInputBackend)
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
struct UnsupportedMouseInputBackend;

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
impl MouseInputBackend for UnsupportedMouseInputBackend {
    fn start(&mut self, _events: MouseInputEventSender) -> Result<()> {
        anyhow::bail!("PATINGOG mouse input is unsupported on this operating system")
    }

    fn stop(&mut self) -> Result<()> {
        Ok(())
    }
}

impl Default for PlatformMouseInput {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::PlatformMouseInput;
    use anyhow::{Result, bail};
    use patingog_core::KeyAction;
    use patingog_input::mouse::{
        MouseAction, MouseButton, MouseInputBackend, MouseInputEventSender,
    };
    use std::sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    };

    struct TestBackend {
        running: Arc<AtomicBool>,
        stop_calls: Arc<AtomicUsize>,
        fail_first_stop: bool,
    }

    impl MouseInputBackend for TestBackend {
        fn start(&mut self, events: MouseInputEventSender) -> Result<()> {
            if self.running.swap(true, Ordering::AcqRel) {
                bail!("mouse backend already running");
            }
            events.try_send(MouseAction {
                button: MouseButton::Primary,
                action: KeyAction::Press,
            })?;
            Ok(())
        }

        fn stop(&mut self) -> Result<()> {
            let call = self.stop_calls.fetch_add(1, Ordering::AcqRel);
            if self.fail_first_stop && call == 0 {
                bail!("temporary mouse stop failure");
            }
            self.running.store(false, Ordering::Release);
            Ok(())
        }
    }

    fn test_manager() -> (PlatformMouseInput, Arc<AtomicBool>, Arc<AtomicUsize>) {
        let running = Arc::new(AtomicBool::new(false));
        let stop_calls = Arc::new(AtomicUsize::new(0));
        let backend = TestBackend {
            running: Arc::clone(&running),
            stop_calls: Arc::clone(&stop_calls),
            fail_first_stop: false,
        };

        (
            PlatformMouseInput::with_backend(Box::new(backend)),
            running,
            stop_calls,
        )
    }

    #[test]
    fn construction_does_not_start_mouse_monitoring() {
        let (manager, running, _) = test_manager();
        assert!(!manager.is_running());
        assert!(!running.load(Ordering::Acquire));
    }

    #[test]
    fn starts_receives_and_stops_independently() -> Result<()> {
        let (mut manager, running, _) = test_manager();
        let receiver = manager.start(2)?;

        assert!(manager.is_running());
        assert!(running.load(Ordering::Acquire));
        assert_eq!(
            receiver.try_recv()?,
            MouseAction {
                button: MouseButton::Primary,
                action: KeyAction::Press,
            }
        );

        manager.stop()?;
        assert!(!manager.is_running());
        assert!(!running.load(Ordering::Acquire));
        manager.stop()?;
        Ok(())
    }

    #[test]
    fn rejects_duplicate_start() -> Result<()> {
        let (mut manager, _, _) = test_manager();
        let _receiver = manager.start(2)?;

        assert!(manager.start(2).is_err());
        manager.stop()
    }

    #[test]
    fn failed_start_keeps_manager_stopped() {
        struct FailedBackend;

        impl MouseInputBackend for FailedBackend {
            fn start(&mut self, _events: MouseInputEventSender) -> Result<()> {
                bail!("permission denied");
            }

            fn stop(&mut self) -> Result<()> {
                Ok(())
            }
        }

        let mut manager = PlatformMouseInput::with_backend(Box::new(FailedBackend));
        assert!(manager.start(2).is_err());
        assert!(!manager.is_running());
    }

    #[test]
    fn drop_stops_a_running_backend() -> Result<()> {
        let (mut manager, running, stop_calls) = test_manager();
        let _receiver = manager.start(2)?;

        assert!(running.load(Ordering::Acquire));
        drop(manager);
        assert!(!running.load(Ordering::Acquire));
        assert_eq!(stop_calls.load(Ordering::Acquire), 1);
        Ok(())
    }

    #[test]
    fn failed_stop_can_be_retried() -> Result<()> {
        let running = Arc::new(AtomicBool::new(false));
        let stop_calls = Arc::new(AtomicUsize::new(0));
        let backend = TestBackend {
            running: Arc::clone(&running),
            stop_calls: Arc::clone(&stop_calls),
            fail_first_stop: true,
        };
        let mut manager = PlatformMouseInput::with_backend(Box::new(backend));
        let _receiver = manager.start(2)?;

        assert!(manager.stop().is_err());
        assert!(manager.is_running());
        assert!(running.load(Ordering::Acquire));

        manager.stop()?;
        assert!(!manager.is_running());
        assert!(!running.load(Ordering::Acquire));
        assert_eq!(stop_calls.load(Ordering::Acquire), 2);
        Ok(())
    }
}
