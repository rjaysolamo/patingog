//! Privacy-preserving input contracts for PATINGOG.
//!
//! Backends communicate only press/release actions. They must never forward
//! characters, scan codes, key names, or typed text to the audio engine.

pub mod mouse;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError};
use std::time::Duration;

use anyhow::{Context, Result};
use patingog_core::KeyAction;

/// A bounded event sender supplied to an input backend.
#[derive(Clone, Debug)]
pub struct InputEventSender {
    sender: SyncSender<KeyAction>,
    dropped_events: Arc<AtomicUsize>,
}

impl InputEventSender {
    /// Sends one action without blocking the platform event callback.
    ///
    /// A full queue drops the new event. Backends should not block an OS
    /// keyboard callback while waiting for the audio consumer.
    pub fn try_send(&self, action: KeyAction) -> Result<()> {
        match self.sender.try_send(action) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => {
                self.dropped_events.fetch_add(1, Ordering::Relaxed);
                anyhow::bail!("keyboard event queue is full; action was dropped")
            }
            Err(TrySendError::Disconnected(_)) => {
                anyhow::bail!("keyboard event consumer is disconnected")
            }
        }
    }
}

/// Receives privacy-safe key actions from an input backend.
#[derive(Debug)]
pub struct InputEventReceiver {
    receiver: Receiver<KeyAction>,
    dropped_events: Arc<AtomicUsize>,
}

impl InputEventReceiver {
    /// Returns the aggregate number of actions dropped because the queue was full.
    ///
    /// This counter contains no event identities or input history.
    #[must_use]
    pub fn dropped_count(&self) -> usize {
        self.dropped_events.load(Ordering::Relaxed)
    }

    /// Waits for the next action.
    pub fn recv(&self) -> Result<KeyAction> {
        self.receiver
            .recv()
            .context("input event channel disconnected")
    }

    /// Waits up to the supplied duration for the next action.
    pub fn recv_timeout(&self, timeout: Duration) -> Result<KeyAction> {
        self.receiver
            .recv_timeout(timeout)
            .context("input event receive timed out or disconnected")
    }

    /// Receives an action only when one is immediately available.
    pub fn try_recv(&self) -> Result<KeyAction> {
        self.receiver
            .try_recv()
            .context("no input event is currently available")
    }
}

/// Creates a bounded event channel for one backend and one consumer.
#[must_use]
pub fn event_channel(capacity: usize) -> (InputEventSender, InputEventReceiver) {
    let (sender, receiver) = std::sync::mpsc::sync_channel(capacity.max(1));
    let dropped_events = Arc::new(AtomicUsize::new(0));
    (
        InputEventSender {
            sender,
            dropped_events: Arc::clone(&dropped_events),
        },
        InputEventReceiver {
            receiver,
            dropped_events,
        },
    )
}

/// Lifecycle contract implemented by an operating-system input adapter.
///
/// Implementations must emit only KeyAction values. Platform adapters,
/// permission prompts, and global keyboard hooks are intentionally kept out
/// of this platform-neutral crate.
pub trait InputBackend {
    /// Starts monitoring and sends actions to the supplied bounded queue.
    fn start(&mut self, events: InputEventSender) -> Result<()>;

    /// Stops monitoring and releases platform resources.
    fn stop(&mut self) -> Result<()>;
}

#[cfg(test)]
mod tests {
    use super::event_channel;
    use anyhow::Result;
    use patingog_core::KeyAction;
    use std::time::Duration;

    #[test]
    fn transports_press_and_release_actions() -> Result<()> {
        let (sender, receiver) = event_channel(2);
        sender.try_send(KeyAction::Press)?;
        sender.try_send(KeyAction::Release)?;
        assert_eq!(receiver.try_recv()?, KeyAction::Press);
        assert_eq!(receiver.try_recv()?, KeyAction::Release);
        Ok(())
    }

    #[test]
    fn full_queue_is_reported_without_blocking() -> Result<()> {
        let (sender, receiver) = event_channel(1);
        sender.try_send(KeyAction::Press)?;
        assert!(sender.try_send(KeyAction::Release).is_err());
        assert_eq!(receiver.dropped_count(), 1);
        assert_eq!(receiver.try_recv()?, KeyAction::Press);
        Ok(())
    }

    #[test]
    fn burst_does_not_exceed_the_configured_queue_capacity() -> Result<()> {
        const CAPACITY: usize = 64;
        const OFFERED: usize = 10_000;
        let (sender, receiver) = event_channel(CAPACITY);
        let mut accepted = 0;
        let mut dropped = 0;

        for index in 0..OFFERED {
            let action = if index % 2 == 0 {
                KeyAction::Press
            } else {
                KeyAction::Release
            };
            if sender.try_send(action).is_ok() {
                accepted += 1;
            } else {
                dropped += 1;
            }
        }

        let mut received = 0;
        while receiver.try_recv().is_ok() {
            received += 1;
        }

        assert_eq!(accepted, CAPACITY);
        assert_eq!(receiver.dropped_count(), dropped);
        assert_eq!(received, CAPACITY);
        assert_eq!(accepted + dropped, OFFERED);
        Ok(())
    }

    #[test]
    fn disconnected_consumer_is_reported() {
        let (sender, receiver) = event_channel(1);
        drop(receiver);
        assert!(sender.try_send(KeyAction::Press).is_err());
    }

    #[test]
    fn timeout_is_reported() {
        let (_sender, receiver) = event_channel(1);
        assert!(receiver.recv_timeout(Duration::from_millis(1)).is_err());
    }
}
