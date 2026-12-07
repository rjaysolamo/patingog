//! Connects privacy-safe keyboard actions to the audio output engine.

use std::sync::mpsc::{Receiver, RecvError, RecvTimeoutError, TryRecvError};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};
use patingog_audio::AudioOutput;
use patingog_core::{KeyAction, SwitchProfile};
use patingog_input::InputEventReceiver;

/// Commands that control an active keyboard sound session.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuntimeCommand {
    SetVolume(u8),
    SetMuted(bool),
    SetProfile(SwitchProfile),
    TestSound,
    Shutdown,
}

/// Plays a short sound preview without starting keyboard monitoring.
pub fn preview_sound(profile: SwitchProfile, volume: u8) -> Result<()> {
    preview_sound_on_device(profile, volume, None)
}

/// Plays a short sound preview through the selected output device.
pub fn preview_sound_on_device(
    profile: SwitchProfile,
    volume: u8,
    device_name: Option<&str>,
) -> Result<()> {
    let output = AudioOutput::new_for_device(profile, device_name)
        .context("failed to initialize sound preview")?;
    output.set_volume(volume)?;
    output
        .trigger(KeyAction::Press)
        .context("failed to play sound preview")?;
    thread::sleep(Duration::from_millis(110));
    Ok(())
}

/// Consumes input actions and schedules their matching sounds.
pub struct AudioEventLoop {
    receiver: InputEventReceiver,
    output: AudioOutput,
}

impl AudioEventLoop {
    /// Initializes audio playback for the selected switch profile.
    pub fn new(receiver: InputEventReceiver, profile: SwitchProfile) -> Result<Self> {
        Self::new_with_output_device(receiver, profile, None)
    }

    /// Initializes audio playback using a selected output device, if provided.
    pub fn new_with_output_device(
        receiver: InputEventReceiver,
        profile: SwitchProfile,
        device_name: Option<&str>,
    ) -> Result<Self> {
        let output = AudioOutput::new_for_device(profile, device_name)
            .context("failed to initialize PATINGOG audio")?;
        Ok(Self { receiver, output })
    }

    /// Plays input actions until the input channel is disconnected.
    pub fn run(self) -> Result<()> {
        consume_events(self.receiver, |action| self.output.trigger(action))
    }

    /// Applies live controls and plays input actions until shutdown is requested.
    pub fn run_with_commands(self, commands: Receiver<RuntimeCommand>) -> Result<()> {
        let Self { receiver, output } = self;
        consume_events_with_commands(
            receiver,
            commands,
            |action| output.trigger(action),
            |command| match command {
                RuntimeCommand::SetVolume(volume) => output.set_volume(volume),
                RuntimeCommand::SetMuted(muted) => {
                    output.set_muted(muted);
                    Ok(())
                }
                RuntimeCommand::SetProfile(profile) => {
                    output.set_profile(profile);
                    Ok(())
                }
                RuntimeCommand::TestSound => output.trigger(KeyAction::Press),
                RuntimeCommand::Shutdown => Ok(()),
            },
        )
    }

    /// Plays input actions on the calling thread until shutdown is requested.
    ///
    /// Keeping this loop on the thread that creates the audio stream is
    /// required by CoreAudio, whose CPAL stream is not Send on macOS.
    pub fn run_until_shutdown(self, shutdown: Receiver<()>) -> Result<()> {
        consume_events_until(self.receiver, shutdown, |action| {
            self.output.trigger(action)
        })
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

fn consume_events_with_commands(
    receiver: InputEventReceiver,
    commands: Receiver<RuntimeCommand>,
    mut trigger: impl FnMut(KeyAction) -> Result<()>,
    mut update: impl FnMut(RuntimeCommand) -> Result<()>,
) -> Result<()> {
    loop {
        match commands.try_recv() {
            Ok(RuntimeCommand::Shutdown) | Err(TryRecvError::Disconnected) => return Ok(()),
            Ok(command) => update(command).context("failed to update audio settings")?,
            Err(TryRecvError::Empty) => {}
        }

        match receiver.recv_timeout(Duration::from_millis(25)) {
            Ok(action) => trigger(action).context("failed to play keyboard action")?,
            Err(error)
                if error
                    .downcast_ref::<RecvTimeoutError>()
                    .is_some_and(|kind| *kind == RecvTimeoutError::Timeout) => {}
            Err(error)
                if error
                    .downcast_ref::<RecvTimeoutError>()
                    .is_some_and(|kind| *kind == RecvTimeoutError::Disconnected) =>
            {
                return Ok(());
            }
            Err(error) => return Err(error).context("failed to receive keyboard action"),
        }
    }
}

fn consume_events_until(
    receiver: InputEventReceiver,
    shutdown: Receiver<()>,
    mut trigger: impl FnMut(KeyAction) -> Result<()>,
) -> Result<()> {
    loop {
        match shutdown.try_recv() {
            Ok(()) | Err(TryRecvError::Disconnected) => return Ok(()),
            Err(TryRecvError::Empty) => {}
        }

        match receiver.recv_timeout(Duration::from_millis(25)) {
            Ok(action) => trigger(action).context("failed to play keyboard action")?,
            Err(error)
                if error
                    .downcast_ref::<RecvTimeoutError>()
                    .is_some_and(|kind| *kind == RecvTimeoutError::Timeout) => {}
            Err(error)
                if error
                    .downcast_ref::<RecvTimeoutError>()
                    .is_some_and(|kind| *kind == RecvTimeoutError::Disconnected) =>
            {
                return Ok(());
            }
            Err(error) => return Err(error).context("failed to receive keyboard action"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        RuntimeCommand, consume_events, consume_events_until, consume_events_with_commands,
    };
    use anyhow::{Context, Result, bail};
    use patingog_core::KeyAction;
    use patingog_input::event_channel;
    use std::sync::mpsc;
    use std::time::Duration;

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
    fn exits_when_shutdown_is_requested() -> Result<()> {
        let (_sender, receiver) = event_channel(1);
        let (shutdown_sender, shutdown_receiver) = mpsc::channel();
        shutdown_sender.send(())?;

        consume_events_until(receiver, shutdown_receiver, |_| {
            bail!("no action should be received")
        })
    }

    #[test]
    fn waits_for_shutdown_without_moving_the_audio_output() -> Result<()> {
        let (_sender, receiver) = event_channel(1);
        let (shutdown_sender, shutdown_receiver) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            shutdown_sender.send(())
        });

        consume_events_until(receiver, shutdown_receiver, |_| Ok(()))?;
        worker
            .join()
            .map_err(|_| anyhow::anyhow!("shutdown test thread panicked"))??;
        Ok(())
    }

    #[test]
    fn applies_live_audio_commands_until_shutdown() -> Result<()> {
        let (_sender, receiver) = event_channel(1);
        let (command_sender, command_receiver) = mpsc::channel();
        command_sender.send(RuntimeCommand::SetVolume(45))?;
        command_sender.send(RuntimeCommand::SetMuted(true))?;
        command_sender.send(RuntimeCommand::Shutdown)?;

        let mut applied = Vec::new();
        consume_events_with_commands(
            receiver,
            command_receiver,
            |_| Ok(()),
            |command| {
                applied.push(command);
                Ok(())
            },
        )?;

        assert_eq!(
            applied,
            [
                RuntimeCommand::SetVolume(45),
                RuntimeCommand::SetMuted(true),
            ]
        );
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
