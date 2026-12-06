//! Privacy-preserving input contracts for PATINGOG.
//!
//! Backends communicate only press/release actions. They must never forward
//! characters, scan codes, key names, or typed text to the audio engine.

use std::fmt;
use std::sync::mpsc::{Receiver, RecvError, RecvTimeoutError, SyncSender, TrySendError};
use std::time::Duration;

use patingog_core::KeyAction;

/// A bounded event sender supplied to an input backend.
#[derive(Clone, Debug)]
pub struct InputEventSender {
    sender: SyncSender<KeyAction>,
}

impl InputEventSender {
    /// Sends one action without blocking the platform event callback.
    ///
    /// A full queue drops the new event. Backends should not block an OS
    /// keyboard callback while waiting for the audio consumer.
    pub fn try_send(&self, action: KeyAction) -> Result<(), InputQueueError> {
        self.sender.try_send(action).map_err(|error| match error {
            TrySendError::Full(_) => InputQueueError::Full,
            TrySendError::Disconnected(_) => InputQueueError::Disconnected,
        })
    }
}

/// Receives privacy-safe key actions from an input backend.
#[derive(Debug)]
pub struct InputEventReceiver {
    receiver: Receiver<KeyAction>,
}

impl InputEventReceiver {
    /// Waits for the next action.
    pub fn recv(&self) -> Result<KeyAction, RecvError> {
        self.receiver.recv()
    }

    /// Waits up to the supplied duration for the next action.
    pub fn recv_timeout(&self, timeout: Duration) -> Result<KeyAction, RecvTimeoutError> {
        self.receiver.recv_timeout(timeout)
    }

    /// Receives an action only when one is immediately available.
    pub fn try_recv(&self) -> Result<KeyAction, std::sync::mpsc::TryRecvError> {
        self.receiver.try_recv()
    }
}

/// Creates a bounded event channel for one backend and one consumer.
#[must_use]
pub fn event_channel(capacity: usize) -> (InputEventSender, InputEventReceiver) {
    let (sender, receiver) = std::sync::mpsc::sync_channel(capacity.max(1));
    (
        InputEventSender { sender },
        InputEventReceiver { receiver },
    )
}

/// Errors returned when an event cannot be queued.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputQueueError {
    Full,
    Disconnected,
}

impl fmt::Display for InputQueueError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Full => formatter.write_str("input event queue is full"),
            Self::Disconnected => formatter.write_str("input event consumer has stopped"),
        }
    }
}

impl std::error::Error for InputQueueError {}

/// Lifecycle contract implemented by an operating-system input adapter.
///
/// Implementations must emit only KeyAction values. Platform adapters,
/// permission prompts, and global keyboard hooks are intentionally kept out
/// of this platform-neutral crate.
pub trait InputBackend {
    /// Starts monitoring and sends actions to the supplied bounded queue.
    fn start(&mut self, events: InputEventSender) -> Result<(), InputBackendError>;

    /// Stops monitoring and releases platform resources.
    fn stop(&mut self) -> Result<(), InputBackendError>;
}

/// A platform adapter could not start or stop cleanly.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InputBackendError {
    message: String,
}

impl InputBackendError {
    /// Creates an error with a user-safe diagnostic message.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// Returns the diagnostic message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for InputBackendError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for InputBackendError {}

#[cfg(test)]
mod tests {
    use super::{InputQueueError, event_channel};
    use patingog_core::KeyAction;
    use std::sync::mpsc::TryRecvError;
    use std::time::Duration;

    #[test]
    fn transports_press_and_release_actions() {
        let (sender, receiver) = event_channel(2);
        assert!(sender.try_send(KeyAction::Press).is_ok());
        assert!(sender.try_send(KeyAction::Release).is_ok());
        assert_eq!(receiver.try_recv(), Ok(KeyAction::Press));
        assert_eq!(receiver.try_recv(), Ok(KeyAction::Release));
        assert_eq!(receiver.try_recv(), Err(TryRecvError::Empty));
    }

    #[test]
    fn full_queue_drops_without_blocking() {
        let (sender, receiver) = event_channel(1);
        assert!(sender.try_send(KeyAction::Press).is_ok());
        assert_eq!(
            sender.try_send(KeyAction::Release),
            Err(InputQueueError::Full)
        );
        assert_eq!(receiver.try_recv(), Ok(KeyAction::Press));
    }

    #[test]
    fn disconnected_consumer_is_reported() {
        let (sender, receiver) = event_channel(1);
        drop(receiver);
        assert_eq!(
            sender.try_send(KeyAction::Press),
            Err(InputQueueError::Disconnected)
        );
    }

    #[test]
    fn timeout_is_bounded() {
        let (_sender, receiver) = event_channel(1);
        assert!(receiver.recv_timeout(Duration::from_millis(1)).is_err());
    }
}
