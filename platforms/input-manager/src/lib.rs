//! Unified lifecycle for PATINGOG's native keyboard input adapters.
//!
//! This crate starts only when the application explicitly calls start. Its
//! event receiver carries only KeyAction::Press and KeyAction::Release.

use anyhow::{Context, Result, ensure};
use patingog_input::{InputBackend, InputEventReceiver, event_channel};

/// Owns the native input adapter selected for the current operating system.
pub struct PlatformInput {
    backend: Box<dyn InputBackend>,
    active: bool,
}

impl PlatformInput {
    /// Creates a stopped manager for the current operating system.
    ///
    /// No permissions are requested and no keyboard listener is started.
    #[must_use]
    pub fn new() -> Self {
        Self {
            backend: platform_backend(),
            active: false,
        }
    }

    /// Requests any operating-system permission that has an explicit prompt.
    ///
    /// On macOS this opens the Input Monitoring prompt. Windows and Linux do
    /// not provide an equivalent application-level prompt; Linux device access
    /// is checked when monitoring starts.
    pub fn request_permission(&self) -> Result<()> {
        #[cfg(target_os = "macos")]
        {
            ensure!(
                patingog_macos_input::MacOsInputBackend::request_permission()
                    .context("failed to request macOS Input Monitoring permission")?,
                "macOS Input Monitoring permission was not granted"
            );
        }

        Ok(())
    }

    /// Starts the native listener and returns its privacy-safe event receiver.
    ///
    /// Call this only after the user explicitly enables keyboard sounds.
    /// The queue is bounded; events are dropped rather than blocking native
    /// input callbacks when it is full.
    pub fn start(&mut self, queue_capacity: usize) -> Result<InputEventReceiver> {
        ensure!(!self.active, "PATINGOG keyboard input is already running");

        let (sender, receiver) = event_channel(queue_capacity);
        self.backend
            .start(sender)
            .context("failed to start the native keyboard input adapter")?;
        self.active = true;

        Ok(receiver)
    }

    /// Stops the native listener and releases its operating-system resources.
    pub fn stop(&mut self) -> Result<()> {
        if !self.active {
            return Ok(());
        }

        self.backend
            .stop()
            .context("failed to stop the native keyboard input adapter")?;
        self.active = false;
        Ok(())
    }

    /// Returns whether the native listener has been started successfully.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.active
    }
}

impl Default for PlatformInput {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_os = "macos")]
fn platform_backend() -> Box<dyn InputBackend> {
    Box::new(patingog_macos_input::MacOsInputBackend::new())
}

#[cfg(target_os = "windows")]
fn platform_backend() -> Box<dyn InputBackend> {
    Box::new(patingog_windows_input::WindowsInputBackend::new())
}

#[cfg(target_os = "linux")]
fn platform_backend() -> Box<dyn InputBackend> {
    Box::new(patingog_linux_input::LinuxInputBackend::new())
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
fn platform_backend() -> Box<dyn InputBackend> {
    Box::new(UnsupportedInputBackend)
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
struct UnsupportedInputBackend;

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
impl InputBackend for UnsupportedInputBackend {
    fn start(&mut self, _events: patingog_input::InputEventSender) -> Result<()> {
        anyhow::bail!("PATINGOG keyboard input is unsupported on this operating system")
    }

    fn stop(&mut self) -> Result<()> {
        Ok(())
    }
}

impl Drop for PlatformInput {
    fn drop(&mut self) {
        if self.active {
            let _ = self.backend.stop();
            self.active = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PlatformInput;
    use anyhow::{Result, bail};
    use patingog_core::KeyAction;
    use patingog_input::{InputBackend, InputEventSender};
    use std::sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    };

    struct TestBackend {
        running: Arc<AtomicBool>,
        stop_calls: Arc<AtomicUsize>,
        fail_first_stop: bool,
    }

    impl InputBackend for TestBackend {
        fn start(&mut self, events: InputEventSender) -> Result<()> {
            if self.running.swap(true, Ordering::AcqRel) {
                bail!("backend already running");
            }
            events.try_send(KeyAction::Press)?;
            Ok(())
        }

        fn stop(&mut self) -> Result<()> {
            let call = self.stop_calls.fetch_add(1, Ordering::AcqRel);
            if self.fail_first_stop && call == 0 {
                bail!("temporary stop failure");
            }
            self.running.store(false, Ordering::Release);
            Ok(())
        }
    }

    fn test_manager() -> (PlatformInput, Arc<AtomicBool>, Arc<AtomicUsize>) {
        let running = Arc::new(AtomicBool::new(false));
        let stop_calls = Arc::new(AtomicUsize::new(0));
        let backend = TestBackend {
            running: Arc::clone(&running),
            stop_calls: Arc::clone(&stop_calls),
            fail_first_stop: false,
        };

        (
            PlatformInput {
                backend: Box::new(backend),
                active: false,
            },
            running,
            stop_calls,
        )
    }

    #[test]
    fn starts_receives_and_stops_backend() -> Result<()> {
        let (mut manager, running, _) = test_manager();
        let receiver = manager.start(2)?;

        assert!(manager.is_running());
        assert!(running.load(Ordering::Acquire));
        assert_eq!(receiver.try_recv()?, KeyAction::Press);

        manager.stop()?;
        assert!(!manager.is_running());
        assert!(!running.load(Ordering::Acquire));
        manager.stop()?;
        Ok(())
    }

    #[test]
    fn rejects_a_second_start() -> Result<()> {
        let (mut manager, _, _) = test_manager();
        let _receiver = manager.start(2)?;

        assert!(manager.start(2).is_err());
        manager.stop()
    }

    #[test]
    fn failed_start_does_not_mark_manager_running() {
        struct FailedBackend;

        impl InputBackend for FailedBackend {
            fn start(&mut self, _events: InputEventSender) -> Result<()> {
                bail!("permission denied");
            }

            fn stop(&mut self) -> Result<()> {
                Ok(())
            }
        }

        let mut manager = PlatformInput {
            backend: Box::new(FailedBackend),
            active: false,
        };

        assert!(manager.start(2).is_err());
        assert!(!manager.is_running());
    }

    #[test]
    fn drop_stops_a_running_backend() -> Result<()> {
        let (manager, running, stop_calls) = test_manager();
        let _receiver = manager_start_for_drop(manager)?;

        assert!(running.load(Ordering::Acquire));
        drop(_receiver);
        assert!(!running.load(Ordering::Acquire));
        assert_eq!(stop_calls.load(Ordering::Acquire), 1);
        Ok(())
    }

    fn manager_start_for_drop(mut manager: PlatformInput) -> Result<InputEventReceiverForTest> {
        manager.start(2)?;
        Ok(InputEventReceiverForTest(manager))
    }

    struct InputEventReceiverForTest(PlatformInput);

    impl Drop for InputEventReceiverForTest {
        fn drop(&mut self) {
            let _ = &self.0;
        }
    }

    #[test]
    fn failed_stop_keeps_manager_active_and_can_be_retried() -> Result<()> {
        let running = Arc::new(AtomicBool::new(false));
        let stop_calls = Arc::new(AtomicUsize::new(0));
        let backend = TestBackend {
            running: Arc::clone(&running),
            stop_calls: Arc::clone(&stop_calls),
            fail_first_stop: true,
        };
        let mut manager = PlatformInput {
            backend: Box::new(backend),
            active: false,
        };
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
