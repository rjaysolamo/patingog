//! Native Windows low-level keyboard input adapter.
//!
//! The hook reads only the Windows message identifier. It never dereferences
//! the keyboard event payload or reads a virtual key, scan code, or text.

#[cfg(windows)]
mod platform {
    use std::cell::RefCell;
    use std::ptr::null_mut;
    use std::sync::mpsc::sync_channel;
    use std::thread::{self, JoinHandle};

    use anyhow::{Context, Result, anyhow, bail, ensure};
    use patingog_core::KeyAction;
    use patingog_input::mouse::{
        MouseAction, MouseButton, MouseInputBackend, MouseInputEventSender,
    };
    use patingog_input::{InputBackend, InputEventSender};
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW,
        SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT,
        WM_SYSKEYDOWN, WM_SYSKEYUP, WM_USER, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_LBUTTONUP,
        WM_RBUTTONDOWN, WM_RBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_MBUTTONDOWN,
        SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_KEYUP,
        WM_LBUTTONDOWN, WM_LBUTTONUP, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN,
        WM_SYSKEYUP, WM_USER, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_MBUTTONDOWN,
        WM_XBUTTONDOWN,
    };

    thread_local! {
        static EVENTS: RefCell<Option<InputEventSender>> = const { RefCell::new(None) };
        static MOUSE_EVENTS: RefCell<Option<MouseInputEventSender>> = const { RefCell::new(None) };
    }

    /// Windows global keyboard listener using a low-level keyboard hook.
    ///
    /// Only key-down/key-up message types are inspected. The callback ignores
    /// the event payload entirely and never suppresses input.
    pub struct WindowsInputBackend {
        thread_id: Option<u32>,
        worker: Option<JoinHandle<Result<()>>>,
    }

    impl WindowsInputBackend {
        /// Creates a stopped backend. No hook is installed.
        #[must_use]
        pub const fn new() -> Self {
            Self {
                thread_id: None,
                worker: None,
            }
        }

        fn stop_worker(&mut self) -> Result<()> {
            let stop_error = self.thread_id.take().and_then(|thread_id| {
                // SAFETY: The thread ID belongs to this adapter's message-loop thread.
                let posted = unsafe { PostThreadMessageW(thread_id, WM_QUIT, 0, 0) };
                (posted == 0).then(|| {
                    anyhow!(
                        "failed to stop Windows keyboard listener (Win32 error {})",
                        unsafe { GetLastError() }
                    )
                })
            });

            let worker_result = if let Some(worker) = self.worker.take() {
                worker
                    .join()
                    .map_err(|_| anyhow!("Windows keyboard listener thread panicked"))?
            } else {
                Ok(())
            };

            if let Some(error) = stop_error {
                return Err(error);
            }
            worker_result
        }
    }

    impl Default for WindowsInputBackend {
        fn default() -> Self {
            Self::new()
        }
    }

    impl InputBackend for WindowsInputBackend {
        fn start(&mut self, events: InputEventSender) -> Result<()> {
            ensure!(
                self.worker.is_none(),
                "Windows keyboard listener is already running"
            );

            let (ready_sender, ready_receiver) = sync_channel(1);
            let worker = thread::Builder::new()
                .name("patingog-windows-input".to_owned())
                .spawn(move || run_listener(events, ready_sender))
                .context("failed to start Windows keyboard listener thread")?;

            let thread_id = match ready_receiver.recv() {
                Ok(Ok(thread_id)) => thread_id,
                Ok(Err(message)) => {
                    let _worker_result = worker
                        .join()
                        .map_err(|_| anyhow!("Windows keyboard listener thread panicked"))?;
                    bail!("{message}");
                }
                Err(error) => {
                    let _worker_result = worker
                        .join()
                        .map_err(|_| anyhow!("Windows keyboard listener thread panicked"))?;
                    return Err(error).context("Windows keyboard listener failed during startup");
                }
            };

            self.thread_id = Some(thread_id);
            self.worker = Some(worker);
            Ok(())
        }

        fn stop(&mut self) -> Result<()> {
            self.stop_worker()
        }
    }

    impl Drop for WindowsInputBackend {
        fn drop(&mut self) {
            if let Err(error) = self.stop_worker() {
                eprintln!("patingog: failed to stop Windows input listener: {error:#}");
            }
        }
    }

    /// Windows low-level mouse listener, independent from keyboard monitoring.
    ///
    /// The callback inspects only the mouse message identifier and never
    /// dereferences the native mouse payload.
    pub struct WindowsMouseInputBackend {
        thread_id: Option<u32>,
        worker: Option<JoinHandle<Result<()>>>,
    }

    impl WindowsMouseInputBackend {
        /// Creates a stopped backend. No hook is installed.
        #[must_use]
        pub const fn new() -> Self {
            Self {
                thread_id: None,
                worker: None,
            }
        }

        fn stop_worker(&mut self) -> Result<()> {
            let stop_error = self.thread_id.take().and_then(|thread_id| {
                // SAFETY: The thread ID belongs to this adapter's message-loop thread.
                let posted = unsafe { PostThreadMessageW(thread_id, WM_QUIT, 0, 0) };
                (posted == 0).then(|| {
                    anyhow!(
                        "failed to stop Windows mouse listener (Win32 error {})",
                        unsafe { GetLastError() }
                    )
                })
            });

            let worker_result = if let Some(worker) = self.worker.take() {
                worker
                    .join()
                    .map_err(|_| anyhow!("Windows mouse listener thread panicked"))?
            } else {
                Ok(())
            };

            if let Some(error) = stop_error {
                return Err(error);
            }
            worker_result
        }
    }

    impl Default for WindowsMouseInputBackend {
        fn default() -> Self {
            Self::new()
        }
    }

    impl MouseInputBackend for WindowsMouseInputBackend {
        fn start(&mut self, events: MouseInputEventSender) -> Result<()> {
            ensure!(
                self.worker.is_none(),
                "Windows mouse listener is already running"
            );

            let (ready_sender, ready_receiver) = sync_channel(1);
            let worker = thread::Builder::new()
                .name("patingog-windows-mouse-input".to_owned())
                .spawn(move || run_mouse_listener(events, ready_sender))
                .context("failed to start Windows mouse listener thread")?;

            let thread_id = match ready_receiver.recv() {
                Ok(Ok(thread_id)) => thread_id,
                Ok(Err(message)) => {
                    let _worker_result = worker
                        .join()
                        .map_err(|_| anyhow!("Windows mouse listener thread panicked"))?;
                    bail!("{message}");
                }
                Err(error) => {
                    let _worker_result = worker
                        .join()
                        .map_err(|_| anyhow!("Windows mouse listener thread panicked"))?;
                    return Err(error).context("Windows mouse listener failed during startup");
                }
            };

            self.thread_id = Some(thread_id);
            self.worker = Some(worker);
            Ok(())
        }

        fn stop(&mut self) -> Result<()> {
            self.stop_worker()
        }
    }

    impl Drop for WindowsMouseInputBackend {
        fn drop(&mut self) {
            if let Err(error) = self.stop_worker() {
                eprintln!("patingog: failed to stop Windows mouse listener: {error:#}");
            }
        }
    }

    fn run_mouse_listener(
        events: MouseInputEventSender,
        ready_sender: std::sync::mpsc::SyncSender<std::result::Result<u32, String>>,
    ) -> Result<()> {
        MOUSE_EVENTS.with(|slot| *slot.borrow_mut() = Some(events));

        let mut message = MSG::default();
        // SAFETY: message is a valid writable MSG and the null HWND requests this thread's queue.
        unsafe {
            PeekMessageW(&mut message, null_mut(), WM_USER, WM_USER, PM_NOREMOVE);
        }

        // SAFETY: The callback has the required system ABI and remains valid for this thread.
        let hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), null_mut(), 0) };
        if hook.is_null() {
            MOUSE_EVENTS.with(|slot| *slot.borrow_mut() = None);
            let error = format!(
                "failed to install Windows mouse hook (Win32 error {})",
                unsafe { GetLastError() }
            );
            let _ = ready_sender.send(Err(error.clone()));
            bail!("{error}");
        }

        let thread_id = unsafe { GetCurrentThreadId() };
        if ready_sender.send(Ok(thread_id)).is_err() {
            // SAFETY: hook was created by this thread and is no longer needed.
            unsafe {
                UnhookWindowsHookEx(hook);
            }
            MOUSE_EVENTS.with(|slot| *slot.borrow_mut() = None);
            bail!("Windows mouse listener startup receiver disconnected");
        }

        let result = message_loop(&mut message);
        // SAFETY: hook was installed by this thread and is released before it exits.
        let unhooked = unsafe { UnhookWindowsHookEx(hook) };
        MOUSE_EVENTS.with(|slot| *slot.borrow_mut() = None);
        ensure!(unhooked != 0, "failed to remove Windows mouse hook");
        result
    }

    unsafe extern "system" fn mouse_hook(code: i32, message: usize, event_payload: isize) -> isize {
        if code >= 0 {
            if let Some(action) = mouse_action_for_message(message as u32) {
                MOUSE_EVENTS.with(|slot| {
                    if let Ok(sender) = slot.try_borrow() {
                        if let Some(sender) = sender.as_ref() {
                            let _ = sender.try_send(action);
                        }
                    }
                });
            }
        }

        // SAFETY: This hook does not consume or modify physical mouse input.
        unsafe { CallNextHookEx(null_mut(), code, message, event_payload) }
    }

    fn mouse_action_for_message(message: u32) -> Option<MouseAction> {
        let (button, action) = match message {
            WM_LBUTTONDOWN => (MouseButton::Primary, KeyAction::Press),
            WM_LBUTTONUP => (MouseButton::Primary, KeyAction::Release),
            WM_RBUTTONDOWN => (MouseButton::Secondary, KeyAction::Press),
            WM_RBUTTONUP => (MouseButton::Secondary, KeyAction::Release),
            _ => return None,
        };

        Some(MouseAction { button, action })
    }

    fn run_listener(
        events: InputEventSender,
        ready_sender: std::sync::mpsc::SyncSender<std::result::Result<u32, String>>,
    ) -> Result<()> {
        EVENTS.with(|slot| *slot.borrow_mut() = Some(events));

        // Force creation of this thread's message queue before reporting readiness.
        let mut message = MSG::default();
        // SAFETY: message is a valid writable MSG and the null HWND requests this thread's queue.
        unsafe {
            PeekMessageW(&mut message, null_mut(), WM_USER, WM_USER, PM_NOREMOVE);
        }

        // SAFETY: The callback has the required system ABI and remains valid for this thread.
        let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), null_mut(), 0) };
        if hook.is_null() {
            EVENTS.with(|slot| *slot.borrow_mut() = None);
            let error = format!(
                "failed to install Windows keyboard hook (Win32 error {})",
                unsafe { GetLastError() }
            );
            let _ = ready_sender.send(Err(error.clone()));
            bail!("{error}");
        }

        let thread_id = unsafe { GetCurrentThreadId() };
        if ready_sender.send(Ok(thread_id)).is_err() {
            // SAFETY: hook was created by this thread and is no longer needed.
            unsafe {
                UnhookWindowsHookEx(hook);
            }
            EVENTS.with(|slot| *slot.borrow_mut() = None);
            bail!("Windows keyboard listener startup receiver disconnected");
        }

        let result = message_loop(&mut message);
        // SAFETY: hook was installed by this thread and is released before it exits.
        let unhooked = unsafe { UnhookWindowsHookEx(hook) };
        EVENTS.with(|slot| *slot.borrow_mut() = None);
        ensure!(unhooked != 0, "failed to remove Windows keyboard hook");
        result
    }

    fn message_loop(message: &mut MSG) -> Result<()> {
        loop {
            // SAFETY: message is valid, and null HWND with zero filters reads this thread's queue.
            let status = unsafe { GetMessageW(message, null_mut(), 0, 0) };
            if status == -1 {
                bail!(
                    "Windows keyboard message loop failed (Win32 error {})",
                    unsafe { GetLastError() }
                );
            }
            if status == 0 {
                return Ok(());
            }
        }
    }

    unsafe extern "system" fn keyboard_hook(
        code: i32,
        message: usize,
        _event_payload: isize,
    ) -> isize {
        if code >= 0 {
            if let Some(action) = action_for_message(message as u32) {
                EVENTS.with(|slot| {
                    if let Ok(sender) = slot.try_borrow() {
                        if let Some(sender) = sender.as_ref() {
                            // The bounded queue is non-blocking; a full queue drops this sound event.
                            let _ = sender.try_send(action);
                        }
                    }
                });
            }
        }

        // SAFETY: This hook does not consume or modify keyboard input.
        unsafe { CallNextHookEx(null_mut(), code, message, _event_payload) }
    }

    fn action_for_message(message: u32) -> Option<KeyAction> {
        match message {
            WM_KEYDOWN | WM_SYSKEYDOWN => Some(KeyAction::Press),
            WM_KEYUP | WM_SYSKEYUP => Some(KeyAction::Release),
            _ => None,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::{action_for_message, mouse_action_for_message};
        use patingog_core::KeyAction;
        use patingog_input::mouse::{MouseAction, MouseButton};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MOUSEMOVE,
            WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_USER,
            WM_XBUTTONDOWN,
        };

        #[test]
        fn maps_only_primary_and_secondary_mouse_button_messages() {
            assert_eq!(
                mouse_action_for_message(WM_LBUTTONDOWN),
                Some(MouseAction {
                    button: MouseButton::Primary,
                    action: KeyAction::Press
                })
            );
            assert_eq!(
                mouse_action_for_message(WM_LBUTTONUP),
                Some(MouseAction {
                    button: MouseButton::Primary,
                    action: KeyAction::Release
                })
            );
            assert_eq!(
                mouse_action_for_message(WM_RBUTTONDOWN),
                Some(MouseAction {
                    button: MouseButton::Secondary,
                    action: KeyAction::Press
                })
            );
            assert_eq!(
                mouse_action_for_message(WM_RBUTTONUP),
                Some(MouseAction {
                    button: MouseButton::Secondary,
                    action: KeyAction::Release
                })
            );
        }

        #[test]
        fn ignores_motion_wheel_middle_and_extra_button_messages() {
            assert_eq!(mouse_action_for_message(WM_MOUSEMOVE), None);
            assert_eq!(mouse_action_for_message(WM_MOUSEWHEEL), None);
            assert_eq!(mouse_action_for_message(WM_MBUTTONDOWN), None);
            assert_eq!(mouse_action_for_message(WM_XBUTTONDOWN), None);
            assert_eq!(mouse_action_for_message(WM_USER), None);
        }

        #[test]
        fn maps_only_key_down_and_key_up_messages() {
            assert_eq!(action_for_message(WM_KEYDOWN), Some(KeyAction::Press));
            assert_eq!(action_for_message(WM_SYSKEYDOWN), Some(KeyAction::Press));
            assert_eq!(action_for_message(WM_KEYUP), Some(KeyAction::Release));
            assert_eq!(action_for_message(WM_SYSKEYUP), Some(KeyAction::Release));
            assert_eq!(action_for_message(WM_USER), None);
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use anyhow::{Result, bail};
    use patingog_input::mouse::{MouseInputBackend, MouseInputEventSender};
    use patingog_input::{InputBackend, InputEventSender};

    /// Windows-only keyboard input adapter.
    pub struct WindowsInputBackend;

    /// Windows-only mouse input adapter.
    pub struct WindowsMouseInputBackend;

    impl WindowsMouseInputBackend {
        /// Creates a stopped backend.
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Default for WindowsMouseInputBackend {
        fn default() -> Self {
            Self::new()
        }
    }

    impl MouseInputBackend for WindowsMouseInputBackend {
        fn start(&mut self, _events: MouseInputEventSender) -> Result<()> {
            bail!("the PATINGOG Windows mouse input adapter can run only on Windows")
        }

        fn stop(&mut self) -> Result<()> {
            Ok(())
        }
    }

    impl WindowsInputBackend {
        /// Creates a stopped backend.
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Default for WindowsInputBackend {
        fn default() -> Self {
            Self::new()
        }
    }

    impl InputBackend for WindowsInputBackend {
        fn start(&mut self, _events: InputEventSender) -> Result<()> {
            bail!("the PATINGOG Windows input adapter can run only on Windows")
        }

        fn stop(&mut self) -> Result<()> {
            Ok(())
        }
    }
}

pub use platform::{WindowsInputBackend, WindowsMouseInputBackend};
