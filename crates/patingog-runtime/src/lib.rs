//! Connects privacy-safe keyboard actions to the audio output engine.

#[cfg(test)]
use std::sync::mpsc::RecvError;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use patingog_audio::{AudioOutput, ProfileSampleOverride};
use patingog_core::{KeyAction, SoundDesign, SwitchProfile};
use patingog_input::InputEventReceiver;

/// Commands that control an active keyboard sound session.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuntimeCommand {
    SetVolume(u8),
    SetMuted(bool),
    SetProfile(SwitchProfile),
    TestSound,
    /// Plays one normalized action supplied by an additional input source.
    TriggerAction(KeyAction),
    Shutdown,
}

/// Maximum number of pending runtime commands. Input workers may wait for
/// capacity, but native input callbacks only write to their separate bounded,
/// non-blocking event channels.
pub const RUNTIME_COMMAND_CAPACITY: usize = 256;
/// Maximum commands processed before the runtime checks recovery and input state.
pub const RUNTIME_COMMAND_BATCH_LIMIT: usize = 64;

/// Creates the bounded command queue shared by independent input workers.
pub fn runtime_command_channel() -> (SyncSender<RuntimeCommand>, Receiver<RuntimeCommand>) {
    mpsc::sync_channel(RUNTIME_COMMAND_CAPACITY)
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
    preview_sound_on_device_with_design(profile, volume, device_name, SoundDesign::default())
}

/// Pre-renders and plays a profile preview using the selected sound design.
pub fn preview_sound_on_device_with_design(
    profile: SwitchProfile,
    volume: u8,
    device_name: Option<&str>,
    sound_design: SoundDesign,
) -> Result<()> {
    let output = AudioOutput::new_for_device_with_design(profile, device_name, sound_design)
        .context("failed to initialize sound preview")?;
    output.set_volume(volume)?;
    output
        .trigger(KeyAction::Press)
        .context("failed to play sound preview")?;
    thread::sleep(Duration::from_millis(200));
    Ok(())
}

/// Pre-renders and plays a profile preview using one preloaded press/release pair.
pub fn preview_sound_on_device_with_profile_sample(
    profile: SwitchProfile,
    volume: u8,
    device_name: Option<&str>,
    sound_design: SoundDesign,
    sample_override: ProfileSampleOverride,
) -> Result<()> {
    let output = AudioOutput::new_for_device_with_profile_sample(
        profile,
        device_name,
        sound_design,
        sample_override,
    )
    .context("failed to initialize sound-pack preview")?;
    output.set_volume(volume)?;
    output
        .trigger(KeyAction::Press)
        .context("failed to play sound-pack preview")?;
    thread::sleep(Duration::from_millis(300));
    Ok(())
}

/// Consumes input actions and schedules their matching sounds.
pub struct AudioEventLoop {
    receiver: Option<InputEventReceiver>,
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
        Self::new_with_output_device_and_design(
            receiver,
            profile,
            device_name,
            SoundDesign::default(),
        )
    }

    /// Initializes audio playback with a pre-rendered sound design.
    pub fn new_with_output_device_and_design(
        receiver: InputEventReceiver,
        profile: SwitchProfile,
        device_name: Option<&str>,
        sound_design: SoundDesign,
    ) -> Result<Self> {
        let output = AudioOutput::new_for_device_with_design(profile, device_name, sound_design)
            .context("failed to initialize PATINGOG audio")?;
        Ok(Self {
            receiver: Some(receiver),
            output,
        })
    }

    /// Initializes an audio engine that accepts actions through runtime commands only.
    ///
    /// This is used when a non-keyboard input source, such as mouse clicks, is
    /// active without keyboard monitoring.
    pub fn new_command_only_with_output_device_and_design(
        profile: SwitchProfile,
        device_name: Option<&str>,
        sound_design: SoundDesign,
    ) -> Result<Self> {
        let output = AudioOutput::new_for_device_with_design(profile, device_name, sound_design)
            .context("failed to initialize PATINGOG audio")?;
        Ok(Self {
            receiver: None,
            output,
        })
    }

    /// Initializes keyboard playback with a preloaded sample pair for one profile.
    pub fn new_with_profile_sample(
        receiver: InputEventReceiver,
        profile: SwitchProfile,
        device_name: Option<&str>,
        sound_design: SoundDesign,
        sample_override: ProfileSampleOverride,
    ) -> Result<Self> {
        let output = AudioOutput::new_for_device_with_profile_sample(
            profile,
            device_name,
            sound_design,
            sample_override,
        )
        .context("failed to initialize PATINGOG audio with a sound-pack sample")?;
        Ok(Self {
            receiver: Some(receiver),
            output,
        })
    }

    /// Initializes a command-only audio runtime with one profile-scoped sample pair.
    pub fn new_command_only_with_profile_sample(
        profile: SwitchProfile,
        device_name: Option<&str>,
        sound_design: SoundDesign,
        sample_override: ProfileSampleOverride,
    ) -> Result<Self> {
        let output = AudioOutput::new_for_device_with_profile_sample(
            profile,
            device_name,
            sound_design,
            sample_override,
        )
        .context("failed to initialize PATINGOG audio with a sound-pack sample")?;
        Ok(Self {
            receiver: None,
            output,
        })
    }

    /// Plays input actions until the input channel is disconnected.
    pub fn run(self) -> Result<()> {
        let Some(receiver) = self.receiver else {
            bail!("command-only audio runtime requires run_with_commands")
        };
        consume_events_with_recovery(receiver, self.output)
    }

    /// Applies live controls and plays input actions until shutdown is requested.
    pub fn run_with_commands(self, commands: Receiver<RuntimeCommand>) -> Result<()> {
        let Self { receiver, output } = self;
        consume_audio_events_with_commands(receiver, commands, output, None)
    }

    /// Applies live controls and reports audio recovery updates to the caller.
    pub fn run_with_commands_and_status(
        self,
        commands: Receiver<RuntimeCommand>,
        status: Sender<(String, bool)>,
    ) -> Result<()> {
        let Self { receiver, output } = self;
        consume_audio_events_with_commands(receiver, commands, output, Some(status))
    }

    /// Plays input actions on the calling thread until shutdown is requested.
    ///
    /// Keeping this loop on the thread that creates the audio stream is
    /// required by CoreAudio, whose CPAL stream is not Send on macOS.
    pub fn run_until_shutdown(self, shutdown: Receiver<()>) -> Result<()> {
        let receiver = self
            .receiver
            .context("keyboard input receiver is unavailable for this runtime")?;
        consume_events_until_with_recovery(receiver, shutdown, self.output)
    }
}

const MAX_RECOVERY_ATTEMPTS: u8 = 5;

fn recovery_delay(attempt: u8) -> Duration {
    let multiplier = 1_u64 << u32::from(attempt.saturating_sub(1).min(3));
    Duration::from_millis(100 * multiplier)
}

fn recover_if_needed(
    output: &mut AudioOutput,
    attempts: &mut u8,
    retry_at: &mut Option<Instant>,
    status: Option<&Sender<(String, bool)>>,
) -> Result<()> {
    if !output.needs_recovery() {
        *attempts = 0;
        *retry_at = None;
        return Ok(());
    }

    let now = Instant::now();
    if retry_at.is_some_and(|deadline| now < deadline) {
        return Ok(());
    }

    match output.recover() {
        Ok(()) => {
            if *attempts > 0
                && let Some(status) = status
            {
                let _ = status.send(("Audio output recovered.".to_string(), true));
            }
            *attempts = 0;
            *retry_at = None;
        }
        Err(error) => {
            *attempts += 1;
            if let Some(status) = status {
                let _ = status.send((
                    format!(
                        "Recovering audio output (attempt {}/{MAX_RECOVERY_ATTEMPTS})...",
                        *attempts
                    ),
                    true,
                ));
            }
            if *attempts >= MAX_RECOVERY_ATTEMPTS {
                bail!(
                    "audio output recovery failed after {MAX_RECOVERY_ATTEMPTS} attempts: {error:#}"
                );
            }
            *retry_at = Some(Instant::now() + recovery_delay(*attempts));
        }
    }
    Ok(())
}

fn trigger_or_recover(
    output: &mut AudioOutput,
    action: KeyAction,
    attempts: &mut u8,
    retry_at: &mut Option<Instant>,
    status: Option<&Sender<(String, bool)>>,
) -> Result<()> {
    recover_if_needed(output, attempts, retry_at, status)?;
    if output.needs_recovery() {
        return Ok(());
    }
    match output.trigger(action) {
        Ok(()) => Ok(()),
        Err(_) if output.needs_recovery() => {
            recover_if_needed(output, attempts, retry_at, status)?;
            Ok(())
        }
        Err(error) => Err(error).context("failed to play keyboard action"),
    }
}

fn consume_events_with_recovery(
    receiver: InputEventReceiver,
    mut output: AudioOutput,
) -> Result<()> {
    let mut attempts = 0;
    let mut retry_at = None;
    loop {
        recover_if_needed(&mut output, &mut attempts, &mut retry_at, None)?;
        match receiver.recv_timeout(Duration::from_millis(25)) {
            Ok(action) => {
                trigger_or_recover(&mut output, action, &mut attempts, &mut retry_at, None)?
            }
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

fn consume_events_until_with_recovery(
    receiver: InputEventReceiver,
    shutdown: Receiver<()>,
    mut output: AudioOutput,
) -> Result<()> {
    let mut attempts = 0;
    let mut retry_at = None;
    loop {
        match shutdown.try_recv() {
            Ok(()) | Err(TryRecvError::Disconnected) => return Ok(()),
            Err(TryRecvError::Empty) => {}
        }
        recover_if_needed(&mut output, &mut attempts, &mut retry_at, None)?;
        match receiver.recv_timeout(Duration::from_millis(25)) {
            Ok(action) => {
                trigger_or_recover(&mut output, action, &mut attempts, &mut retry_at, None)?
            }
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

fn consume_audio_events_with_commands(
    receiver: Option<InputEventReceiver>,
    commands: Receiver<RuntimeCommand>,
    mut output: AudioOutput,
    status: Option<Sender<(String, bool)>>,
) -> Result<()> {
    let mut attempts = 0;
    let mut retry_at = None;
    loop {
        for _ in 0..RUNTIME_COMMAND_BATCH_LIMIT {
            let command = match commands.try_recv() {
                Ok(command) => command,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(()),
            };
            match command {
                RuntimeCommand::Shutdown => return Ok(()),
                RuntimeCommand::SetVolume(volume) => output.set_volume(volume)?,
                RuntimeCommand::SetMuted(muted) => output.set_muted(muted),
                RuntimeCommand::SetProfile(profile) => output.set_profile(profile),
                RuntimeCommand::TriggerAction(action) => trigger_or_recover(
                    &mut output,
                    action,
                    &mut attempts,
                    &mut retry_at,
                    status.as_ref(),
                )?,
                RuntimeCommand::TestSound => trigger_or_recover(
                    &mut output,
                    KeyAction::Press,
                    &mut attempts,
                    &mut retry_at,
                    status.as_ref(),
                )?,
            }
        }
        recover_if_needed(&mut output, &mut attempts, &mut retry_at, status.as_ref())?;
        if let Some(receiver) = receiver.as_ref() {
            match receiver.recv_timeout(Duration::from_millis(5)) {
                Ok(action) => trigger_or_recover(
                    &mut output,
                    action,
                    &mut attempts,
                    &mut retry_at,
                    status.as_ref(),
                )?,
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
        } else {
            thread::sleep(Duration::from_millis(5));
        }
    }
}

#[cfg(test)]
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
fn consume_events_with_commands(
    receiver: InputEventReceiver,
    commands: Receiver<RuntimeCommand>,
    mut trigger: impl FnMut(KeyAction) -> Result<()>,
    mut update: impl FnMut(RuntimeCommand) -> Result<()>,
) -> Result<()> {
    loop {
        match commands.try_recv() {
            Ok(RuntimeCommand::Shutdown) | Err(TryRecvError::Disconnected) => return Ok(()),
            Ok(RuntimeCommand::TriggerAction(action)) => {
                trigger(action).context("failed to play additional input action")?
            }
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

#[cfg(test)]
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
        MAX_RECOVERY_ATTEMPTS, RuntimeCommand, consume_events, consume_events_until,
        consume_events_with_commands, recovery_delay,
    };
    use anyhow::{Context, Result, bail};
    use patingog_core::KeyAction;
    use patingog_input::event_channel;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn runtime_command_channel_is_bounded() -> Result<()> {
        let (sender, receiver) = super::runtime_command_channel();
        for _ in 0..super::RUNTIME_COMMAND_CAPACITY {
            sender.try_send(RuntimeCommand::TestSound)?;
        }
        assert!(matches!(
            sender.try_send(RuntimeCommand::Shutdown),
            Err(std::sync::mpsc::TrySendError::Full(
                RuntimeCommand::Shutdown
            ))
        ));
        assert_eq!(receiver.try_recv()?, RuntimeCommand::TestSound);
        Ok(())
    }

    #[test]
    fn recovery_backoff_is_bounded_and_attempt_count_is_limited() {
        assert_eq!(recovery_delay(1), Duration::from_millis(100));
        assert_eq!(recovery_delay(2), Duration::from_millis(200));
        assert_eq!(recovery_delay(3), Duration::from_millis(400));
        assert_eq!(recovery_delay(4), Duration::from_millis(800));
        assert_eq!(
            recovery_delay(MAX_RECOVERY_ATTEMPTS),
            Duration::from_millis(800)
        );
        assert_eq!(MAX_RECOVERY_ATTEMPTS, 5);
    }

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
    fn forwards_additional_input_action_commands_to_audio() -> Result<()> {
        let (_sender, receiver) = event_channel(1);
        let (command_sender, command_receiver) = mpsc::channel();
        command_sender.send(RuntimeCommand::TriggerAction(KeyAction::Press))?;
        command_sender.send(RuntimeCommand::TriggerAction(KeyAction::Release))?;
        command_sender.send(RuntimeCommand::Shutdown)?;

        let mut actions = Vec::new();
        consume_events_with_commands(
            receiver,
            command_receiver,
            |action| {
                actions.push(action);
                Ok(())
            },
            |_| Ok(()),
        )?;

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
