//! Privacy-preserving mouse input contract for PATINGOG.
//!
//! Mouse backends may emit only primary/secondary button press and release
//! actions. Coordinates, movement, wheel events, device identifiers, and
//! native event payloads must never cross this boundary.

use std::sync::mpsc::{Receiver, SyncSender};
use std::time::Duration;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError};

use anyhow::{Context, Result};
use patingog_core::KeyAction;

/// A supported mouse button class.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MouseButton {
    Primary,
    Secondary,
}

/// A normalized mouse action with no native event or pointer data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MouseAction {
    pub button: MouseButton,
    pub action: KeyAction,
}

/// A bounded sender supplied to a mouse input backend.
#[derive(Clone, Debug)]
pub struct MouseInputEventSender {
    sender: SyncSender<MouseAction>,
    dropped_events: Arc<AtomicUsize>,
}

impl MouseInputEventSender {
    /// Sends one normalized action without blocking the platform callback.
    ///
    /// A full queue drops the new event. Backends must not block an operating
    /// system callback while waiting for the audio consumer.
    pub fn try_send(&self, action: MouseAction) -> Result<()> {
        match self.sender.try_send(action) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => {
                self.dropped_events.fetch_add(1, Ordering::Relaxed);
                anyhow::bail!("mouse event queue is full; action was dropped")
            }
            Err(TrySendError::Disconnected(_)) => {
                anyhow::bail!("mouse event consumer is disconnected")
            }
        }
    }
}

/// Receives normalized mouse actions from a backend.
#[derive(Debug)]
pub struct MouseInputEventReceiver {
    receiver: Receiver<MouseAction>,
    dropped_events: Arc<AtomicUsize>,
}

impl MouseInputEventReceiver {
    /// Returns the aggregate number of actions dropped because the queue was full.
    ///
    /// This counter contains no button identities or event history.
    #[must_use]
    pub fn dropped_count(&self) -> usize {
        self.dropped_events.load(Ordering::Relaxed)
    }

    /// Receives an action only when one is immediately available.
    pub fn try_recv(&self) -> Result<MouseAction> {
        self.receiver
            .try_recv()
            .context("no mouse action is currently available")
    }

    /// Waits briefly for a mouse action without blocking shutdown indefinitely.
    pub fn recv_timeout(&self, timeout: Duration) -> Result<MouseAction> {
        self.receiver
            .recv_timeout(timeout)
            .context("failed to receive mouse action")
    }
}

/// Creates a bounded channel for one mouse backend and one consumer.
#[must_use]
pub fn mouse_event_channel(capacity: usize) -> (MouseInputEventSender, MouseInputEventReceiver) {
    let (sender, receiver) = std::sync::mpsc::sync_channel(capacity.max(1));
    let dropped_events = Arc::new(AtomicUsize::new(0));
    (
        MouseInputEventSender {
            sender,
            dropped_events: Arc::clone(&dropped_events),
        },
        MouseInputEventReceiver {
            receiver,
            dropped_events,
        },
    )
}

/// Lifecycle contract for an explicitly enabled mouse input adapter.
///
/// Implementations must remain stopped after construction. They must not
/// request permissions, enumerate devices, or install hooks until start.
pub trait MouseInputBackend {
    /// Starts monitoring and sends normalized actions to the bounded queue.
    fn start(&mut self, events: MouseInputEventSender) -> Result<()>;

    /// Stops monitoring and releases platform resources.
    fn stop(&mut self) -> Result<()>;
}

#[cfg(test)]
mod tests {
    use super::{MouseAction, MouseButton, mouse_event_channel};
    use anyhow::Result;
    use patingog_core::KeyAction;
    use std::time::Duration;

    #[test]
    fn transports_only_normalized_primary_and_secondary_actions() -> Result<()> {
        let (sender, receiver) = mouse_event_channel(4);
        let actions = [
            MouseAction {
                button: MouseButton::Primary,
                action: KeyAction::Press,
            },
            MouseAction {
                button: MouseButton::Primary,
                action: KeyAction::Release,
            },
            MouseAction {
                button: MouseButton::Secondary,
                action: KeyAction::Press,
            },
            MouseAction {
                button: MouseButton::Secondary,
                action: KeyAction::Release,
            },
        ];

        for action in actions {
            sender.try_send(action)?;
        }
        for action in actions {
            assert_eq!(receiver.try_recv()?, action);
        }
        Ok(())
    }

    #[test]
    fn full_queue_drops_new_mouse_action_without_blocking() -> Result<()> {
        let (sender, receiver) = mouse_event_channel(1);
        let first = MouseAction {
            button: MouseButton::Primary,
            action: KeyAction::Press,
        };
        let second = MouseAction {
            button: MouseButton::Secondary,
            action: KeyAction::Press,
        };

        sender.try_send(first)?;
        assert!(sender.try_send(second).is_err());
        assert_eq!(receiver.dropped_count(), 1);
        assert_eq!(receiver.try_recv()?, first);
        Ok(())
    }

    #[test]
    fn zero_capacity_is_normalized_to_a_bounded_queue() -> Result<()> {
        let (sender, receiver) = mouse_event_channel(0);
        let action = MouseAction {
            button: MouseButton::Secondary,
            action: KeyAction::Release,
        };

        sender.try_send(action)?;
        assert_eq!(receiver.try_recv()?, action);
        Ok(())
    }

    #[test]
    fn timed_receive_reports_empty_and_disconnected_channels() -> Result<()> {
        let (sender, receiver) = mouse_event_channel(1);
        assert!(receiver.recv_timeout(Duration::from_millis(1)).is_err());

        drop(sender);
        assert!(receiver.recv_timeout(Duration::from_millis(1)).is_err());
        Ok(())
    }

    #[test]
    fn disconnected_consumer_is_reported() {
        let (sender, receiver) = mouse_event_channel(1);
        drop(receiver);
        assert!(
            sender
                .try_send(MouseAction {
                    button: MouseButton::Primary,
                    action: KeyAction::Press,
                })
                .is_err()
        );
    }
}
