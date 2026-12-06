//! Connects privacy-safe keyboard actions to the audio output engine.

use std::sync::mpsc::RecvError;

use anyhow::{Context, Result};
use patingog_audio::AudioOutput;
use patingog_core::{KeyAction, SwitchProfile};
use patingog_input::InputEventReceiver;

/// Consumes input actions and schedules their matching sounds.
pub struct AudioEventLoop {
    receiver: InputEventReceiver,
    output: AudioOutput,
}

impl AudioEventLoop {
    /// Initializes audio playback for the selected switch profile.
    pub fn new(receiver: InputEventReceiver, profile: SwitchProfile) -> Result<Self> {
        let output = AudioOutput::new(profile).context("failed to initialize PATINGOG audio")?;
        Ok(Self { receiver, output })
    }

    /// Plays input actions until the input channel is disconnected.
    ///
    /// A disconnected channel is treated as a normal shutdown. Audio failures
    /// are returned to the caller with their original error context.
    pub fn run(self) -> Result<()> {
        consume_events(self.receiver, |action| self.output.trigger(action))
    }
}

fn consume_events(
    receiver: InputEventReceiver,
    mut trigger: impl FnMut(KeyAction) -> Result<()>,
) -> Result<()> {
    loop {
        match receiver.recv() {
            Ok(action) => trigger(action).context("failed to play keyboard action")?,
            Err(error) if error.downcast_ref::<RecvError>().is_some() => return Ok(()),
            Err(error) => return Err(error).context("failed to receive keyboard action"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::consume_events;
    use anyhow::{Context, Result, bail};
    use patingog_core::KeyAction;
    use patingog_input::event_channel;

    #[test]
    fn forwards_press_and_release_until_channel_closes() -> Result<()> {
        let (sender, receiver) = event_channel(2);
        sender.try_send(KeyAction::Press)?;
        sender.try_send(KeyAction::Release)?;
        drop(sender);

        let mut actions = Vec::new();
        consume_events(receiver, |action| {
            actions.push(action);
            Ok(())
        })?;

        assert_eq!(actions, [KeyAction::Press, KeyAction::Release]);
        Ok(())
    }

    #[test]
    fn returns_audio_sink_failures() -> Result<()> {
        let (sender, receiver) = event_channel(1);
        sender.try_send(KeyAction::Press)?;
        drop(sender);

        let result = consume_events(receiver, |_| bail!("audio output failed"));
        let error = result.err().context("expected audio sink failure")?;
        assert!(format!("{error:#}").contains("audio output failed"));
        Ok(())
    }
}
