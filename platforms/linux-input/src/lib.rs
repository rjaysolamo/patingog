//! Linux evdev keyboard input adapter.
//!
//! Reads only EV_KEY event values (press/release/repeat). Event codes, device
//! names, scan codes, and text are never inspected or forwarded.

#[cfg(target_os = "linux")]
mod platform {
    use std::io::ErrorKind;
    use std::path::PathBuf;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    use anyhow::{Context, Result, ensure};
    use evdev::{AttributeSetRef, Device, EventType, KeyCode, RelativeAxisCode, enumerate};
    use patingog_core::KeyAction;
    use patingog_input::mouse::{
        MouseAction, MouseButton, MouseInputBackend, MouseInputEventSender,
    };
    use patingog_input::{InputBackend, InputEventSender};

    const POLL_INTERVAL: Duration = Duration::from_millis(5);
    const DISCOVERY_INTERVAL: Duration = Duration::from_millis(500);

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

            let mut devices = discover_devices(Vec::new())?;
            ensure!(
                !devices.is_empty(),
                "no readable Linux evdev key devices found; grant the current user access to /dev/input/event* and restart PATINGOG"
            );

            let running = Arc::clone(&self.running);
            running.store(true, Ordering::Release);

            let worker = thread::Builder::new()
                .name("patingog-linux-input".to_owned())
                .spawn(move || {
                    let mut next_discovery = Instant::now() + DISCOVERY_INTERVAL;

                    while running.load(Ordering::Acquire) {
                        let mut index = 0;
                        while index < devices.len() {
                            let disconnected = {
                                match devices[index].1.fetch_events() {
                                    Ok(input_events) => {
                                        for event in input_events {
                                            if event.event_type() == EventType::KEY {
                                                if let Some(action) =
                                                    action_for_value(event.value())
                                                {
                                                    // Never block the input reader waiting for audio.
                                                    let _ = events.try_send(action);
                                                }
                                            }
                                        }
                                        false
                                    }
                                    Err(error) if error.kind() == ErrorKind::WouldBlock => false,
                                    Err(_) => true,
                                }
                            };

                            if disconnected {
                                // A disconnected or no-longer-readable device is
                                // removed; periodic discovery can add it again.
                                devices.remove(index);
                            } else {
                                index += 1;
                            }
                        }

                        if Instant::now() >= next_discovery {
                            devices = discover_devices(devices)?;
                            next_discovery = Instant::now() + DISCOVERY_INTERVAL;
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

    /// Linux evdev mouse-button listener, independent from keyboard monitoring.
    ///
    /// It recognizes only BTN_LEFT/BTN_RIGHT press and release values. It never
    /// reads pointer axes, wheel events, device names, or device identifiers.
    pub struct LinuxMouseInputBackend {
        running: Arc<AtomicBool>,
        worker: Option<JoinHandle<Result<()>>>,
    }

    impl LinuxMouseInputBackend {
        /// Creates a stopped backend without opening or enumerating devices.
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
                    .map_err(|_| anyhow::anyhow!("Linux mouse listener thread panicked"))??;
            }
            Ok(())
        }
    }

    impl Default for LinuxMouseInputBackend {
        fn default() -> Self {
            Self::new()
        }
    }

    impl MouseInputBackend for LinuxMouseInputBackend {
        fn start(&mut self, events: MouseInputEventSender) -> Result<()> {
            ensure!(
                self.worker.is_none(),
                "Linux mouse listener is already running"
            );

            let mut devices = discover_mouse_devices(Vec::new())?;
            ensure!(
                !devices.is_empty(),
                "no readable Linux evdev mouse-button devices found; grant the current user access to /dev/input/event*"
            );

            let running = Arc::clone(&self.running);
            running.store(true, Ordering::Release);
            let worker = match thread::Builder::new()
                .name("patingog-linux-mouse-input".to_owned())
                .spawn(move || {
                    let mut next_discovery = Instant::now() + DISCOVERY_INTERVAL;

                    while running.load(Ordering::Acquire) {
                        let mut index = 0;
                        while index < devices.len() {
                            let disconnected = match devices[index].1.fetch_events() {
                                Ok(input_events) => {
                                    for event in input_events {
                                        if let Some(action) = mouse_action_for_event(
                                            event.event_type(),
                                            event.code(),
                                            event.value(),
                                        ) {
                                            let _ = events.try_send(action);
                                        }
                                    }
                                    false
                                }
                                Err(error) if error.kind() == ErrorKind::WouldBlock => false,
                                Err(_) => true,
                            };

                            if disconnected {
                                devices.remove(index);
                            } else {
                                index += 1;
                            }
                        }

                        if Instant::now() >= next_discovery {
                            devices = discover_mouse_devices(devices)?;
                            next_discovery = Instant::now() + DISCOVERY_INTERVAL;
                        }

                        thread::sleep(POLL_INTERVAL);
                    }
                    Ok(())
                }) {
                Ok(worker) => worker,
                Err(error) => {
                    self.running.store(false, Ordering::Release);
                    return Err(error).context("failed to start Linux mouse listener thread");
                }
            };

            self.worker = Some(worker);
            Ok(())
        }

        fn stop(&mut self) -> Result<()> {
            self.stop_worker()
        }
    }

    impl Drop for LinuxMouseInputBackend {
        fn drop(&mut self) {
            if let Err(error) = self.stop_worker() {
                eprintln!("patingog: failed to stop Linux mouse listener: {error:#}");
            }
        }
    }

    fn discover_mouse_devices(
        mut devices: Vec<(PathBuf, Device)>,
    ) -> Result<Vec<(PathBuf, Device)>> {
        for (path, mut device) in enumerate() {
            let has_mouse_buttons = device.supported_keys().is_some_and(|keys| {
                keys.contains(KeyCode::BTN_LEFT) || keys.contains(KeyCode::BTN_RIGHT)
            });
            if devices.iter().any(|(known, _)| known == &path)
                || !device.supported_events().contains(EventType::KEY)
                || !has_mouse_buttons
            {
                continue;
            }

            device.set_nonblocking(true).with_context(|| {
                format!("failed to configure {} as non-blocking", path.display())
            })?;
            devices.push((path, device));
        }

        Ok(devices)
    }

    fn mouse_action_for_event(event_type: EventType, code: u16, value: i32) -> Option<MouseAction> {
        if event_type != EventType::KEY {
            return None;
        }

        let button = match code {
            code if code == KeyCode::BTN_LEFT.code() => MouseButton::Primary,
            code if code == KeyCode::BTN_RIGHT.code() => MouseButton::Secondary,
            _ => return None,
        };
        let action = match value {
            1 => KeyAction::Press,
            0 => KeyAction::Release,
            _ => return None,
        };

        Some(MouseAction { button, action })
    }

    fn discover_devices(mut devices: Vec<(PathBuf, Device)>) -> Result<Vec<(PathBuf, Device)>> {
        for (path, device) in enumerate() {
            let has_pointer_axes = device.supported_relative_axes().is_some_and(|axes| {
                axes.contains(RelativeAxisCode::REL_X) || axes.contains(RelativeAxisCode::REL_Y)
            });
            if devices.iter().any(|(known, _)| known == &path)
                || !device.supported_events().contains(EventType::KEY)
                || !is_keyboard_device(device.supported_keys(), has_pointer_axes)
            {
                continue;
            }

            device.set_nonblocking(true).with_context(|| {
                format!("failed to configure {} as non-blocking", path.display())
            })?;
            devices.push((path, device));
        }

        Ok(devices)
    }

    fn is_keyboard_device(keys: Option<&AttributeSetRef<KeyCode>>, has_pointer_axes: bool) -> bool {
        let Some(keys) = keys else {
            return false;
        };

        !has_pointer_axes
            && keys.contains(KeyCode::KEY_A)
            && keys.contains(KeyCode::KEY_Z)
            && keys.contains(KeyCode::KEY_SPACE)
            && !keys.contains(KeyCode::BTN_LEFT)
            && !keys.contains(KeyCode::BTN_RIGHT)
            && !keys.contains(KeyCode::BTN_MIDDLE)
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
        use super::{action_for_value, is_keyboard_device, mouse_action_for_event};
        use evdev::{AttributeSet, EventType, KeyCode};
        use patingog_core::KeyAction;
        use patingog_input::mouse::{MouseAction, MouseButton};

        #[test]
        fn accepts_keyboard_capabilities_without_pointer_controls() {
            let mut keys = AttributeSet::<KeyCode>::new();
            keys.insert(KeyCode::KEY_A);
            keys.insert(KeyCode::KEY_Z);
            keys.insert(KeyCode::KEY_SPACE);

            assert!(is_keyboard_device(Some(&keys), false));
        }

        #[test]
        fn rejects_mouse_and_mixed_pointer_devices() {
            let mut mouse = AttributeSet::<KeyCode>::new();
            mouse.insert(KeyCode::BTN_LEFT);
            mouse.insert(KeyCode::BTN_RIGHT);
            assert!(!is_keyboard_device(Some(&mouse), true));

            let mut mixed = AttributeSet::<KeyCode>::new();
            mixed.insert(KeyCode::KEY_A);
            mixed.insert(KeyCode::KEY_Z);
            mixed.insert(KeyCode::KEY_SPACE);
            mixed.insert(KeyCode::BTN_LEFT);
            assert!(!is_keyboard_device(Some(&mixed), false));
            assert!(!is_keyboard_device(Some(&mixed), true));
        }

        #[test]
        fn rejects_incomplete_or_unknown_device_capabilities() {
            assert!(!is_keyboard_device(None, false));
            let mut partial = AttributeSet::<KeyCode>::new();
            partial.insert(KeyCode::KEY_A);
            assert!(!is_keyboard_device(Some(&partial), false));
        }

        #[test]
        fn maps_only_primary_secondary_button_press_and_release() {
            assert_eq!(
                mouse_action_for_event(EventType::KEY, KeyCode::BTN_LEFT.code(), 1),
                Some(MouseAction {
                    button: MouseButton::Primary,
                    action: KeyAction::Press
                })
            );
            assert_eq!(
                mouse_action_for_event(EventType::KEY, KeyCode::BTN_LEFT.code(), 0),
                Some(MouseAction {
                    button: MouseButton::Primary,
                    action: KeyAction::Release
                })
            );
            assert_eq!(
                mouse_action_for_event(EventType::KEY, KeyCode::BTN_RIGHT.code(), 1),
                Some(MouseAction {
                    button: MouseButton::Secondary,
                    action: KeyAction::Press
                })
            );
            assert_eq!(
                mouse_action_for_event(EventType::KEY, KeyCode::BTN_RIGHT.code(), 0),
                Some(MouseAction {
                    button: MouseButton::Secondary,
                    action: KeyAction::Release
                })
            );
        }

        #[test]
        fn ignores_pointer_motion_wheel_other_buttons_and_repeats() {
            assert_eq!(
                mouse_action_for_event(EventType::RELATIVE, KeyCode::BTN_LEFT.code(), 1),
                None
            );
            assert_eq!(
                mouse_action_for_event(EventType::KEY, KeyCode::BTN_MIDDLE.code(), 1),
                None
            );
            assert_eq!(
                mouse_action_for_event(EventType::KEY, KeyCode::BTN_LEFT.code(), 2),
                None
            );
            assert_eq!(
                mouse_action_for_event(EventType::KEY, KeyCode::BTN_RIGHT.code(), -1),
                None
            );
            assert_eq!(mouse_action_for_event(EventType::KEY, u16::MAX, 1), None);
        }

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
    use patingog_input::mouse::{MouseInputBackend, MouseInputEventSender};
    use patingog_input::{InputBackend, InputEventSender};

    /// Linux-only keyboard input adapter.
    pub struct LinuxInputBackend;

    /// Linux-only mouse input adapter.
    pub struct LinuxMouseInputBackend;

    impl LinuxMouseInputBackend {
        /// Creates a stopped backend.
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Default for LinuxMouseInputBackend {
        fn default() -> Self {
            Self::new()
        }
    }

    impl MouseInputBackend for LinuxMouseInputBackend {
        fn start(&mut self, _events: MouseInputEventSender) -> Result<()> {
            bail!("the PATINGOG Linux mouse input adapter can run only on Linux")
        }

        fn stop(&mut self) -> Result<()> {
            Ok(())
        }
    }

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

pub use platform::{LinuxInputBackend, LinuxMouseInputBackend};
