//! Linux evdev keyboard input adapter.
//!
//! Reads only EV_KEY event values (press/release/repeat). Event codes, device
//! names, scan codes, and text are never inspected or forwarded.

#[cfg(target_os = "linux")]
mod platform {
    use std::io::ErrorKind;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use std::thread::{self, JoinHandle};
    use std::time::Duration;

    use anyhow::{Context, Result, bail, ensure};
    use evdev::{Device, EventType, enumerate};
    use patingog_core::KeyAction;
    use patingog_input::{InputBackend, InputEventSender};

    const POLL_INTERVAL: Duration = Duration::from_millis(5);

    /// Linux input listener backed by readable evdev devices.
    ///
    /// Access is limited to devices the current user can open. No device is
    /// grabbed, so desktop input continues to work normally.
    pub struct LinuxInputBackend {
        running: Arc<AtomicBool>,
        worker: Option<JoinHandle<Result<()>>>,
    }

    impl LinuxInputBackend {
        /// Creates a stopped backend. No device is opened.
        #[must_use]
        pub fn new() -> Self {
            Self {
                running: Arc::new(AtomicBool::new(false)),
                worker: None,
            }
        }

        fn stop_worker(&mut self) -> Result<()> {
            self.running.store(false, Ordering::Release);
            if let Some(worker) = self.worker.take() {
                worker
                    .join()
                    .map_err(|_| anyhow::anyhow!("Linux keyboard listener thread panicked"))??;
            }
            Ok(())
        }
    }

    impl Default for LinuxInputBackend {
        fn default() -> Self {
            Self::new()
        }
    }

    impl InputBackend for LinuxInputBackend {
        fn start(&mut self, events: InputEventSender) -> Result<()> {
            ensure!(
                self.worker.is_none(),
                "Linux keyboard listener is already running"
            );

            let mut devices: Vec<Device> = enumerate()
                .filter_map(|(_, device)| {
                    device
                        .supported_events()
                        .contains(EventType::KEY)
                        .then_some(device)
                })
                .collect();

            ensure!(
                !devices.is_empty(),
                "no readable Linux evdev key devices found; grant the current user access to /dev/input/event* and restart PATINGOG"
            );

            for device in &devices {
                device
                    .set_nonblocking(true)
                    .context("failed to configure a Linux input device as non-blocking")?;
            }

            let running = Arc::clone(&self.running);
            running.store(true, Ordering::Release);

            let worker = thread::Builder::new()
                .name("patingog-linux-input".to_owned())
                .spawn(move || {
                    while running.load(Ordering::Acquire) {
                        for device in &mut devices {
                            match device.fetch_events() {
                                Ok(input_events) => {
                                    for event in input_events {
                                        if event.event_type() == EventType::KEY {
                                            if let Some(action) = action_for_value(event.value()) {
                                                // Never block the input reader waiting for audio.
                                                let _ = events.try_send(action);
                                            }
                                        }
                                    }
                                }
                                Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                                Err(error) => {
                                    return Err(error)
                                        .context("failed to read a Linux evdev device");
                                }
                            }
                        }
                        thread::sleep(POLL_INTERVAL);
                    }
                    Ok(())
                })
                .context("failed to start Linux keyboard listener thread")?;

            self.worker = Some(worker);
            Ok(())
        }

        fn stop(&mut self) -> Result<()> {
            self.stop_worker()
        }
    }

    impl Drop for LinuxInputBackend {
        fn drop(&mut self) {
            if let Err(error) = self.stop_worker() {
                eprintln!("patingog: failed to stop Linux input listener: {error:#}");
            }
        }
    }

    fn action_for_value(value: i32) -> Option<KeyAction> {
        match value {
            1 => Some(KeyAction::Press),
            0 => Some(KeyAction::Release),
            _ => None,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::action_for_value;
        use patingog_core::KeyAction;

        #[test]
        fn maps_press_and_release_without_key_identity() {
            assert_eq!(action_for_value(1), Some(KeyAction::Press));
            assert_eq!(action_for_value(0), Some(KeyAction::Release));
        }

        #[test]
        fn ignores_repeat_and_unknown_values() {
            assert_eq!(action_for_value(2), None);
            assert_eq!(action_for_value(-1), None);
            assert_eq!(action_for_value(3), None);
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod platform {
    use anyhow::{Result, bail};
    use patingog_input::{InputBackend, InputEventSender};

    /// Linux-only keyboard input adapter.
    pub struct LinuxInputBackend;

    impl LinuxInputBackend {
        /// Creates a stopped backend.
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Default for LinuxInputBackend {
        fn default() -> Self {
            Self::new()
        }
    }

    impl InputBackend for LinuxInputBackend {
        fn start(&mut self, _events: InputEventSender) -> Result<()> {
            bail!("the PATINGOG Linux input adapter can run only on Linux")
        }

        fn stop(&mut self) -> Result<()> {
            Ok(())
        }
    }
}

pub use platform::LinuxInputBackend;
