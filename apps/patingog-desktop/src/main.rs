use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{
    self, Receiver, RecvTimeoutError, Sender, SyncSender, TryRecvError, TrySendError,
};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use dioxus::desktop::trayicon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use dioxus::desktop::trayicon::{TrayIcon, TrayIconBuilder};
use dioxus::prelude::*;
use directories::ProjectDirs;
use katang_easing::Ease;
use katang_style::{StyleTransition, Theme, TransitionSpec};
use patingog_audio::sample::decode_wav;
use patingog_audio::{DEFAULT_VOLUME, MAX_VOLUME, ProfileSampleOverride, output_devices};
use patingog_core::{SoundDesign, SwitchProfile as AudioProfile};
use patingog_input_manager::PlatformInput;
use patingog_input_manager::mouse::PlatformMouseInput;
use patingog_runtime::{AudioEventLoop, RuntimeCommand, runtime_command_channel};
use patingog_sounds::{CustomSoundPack, CustomSoundPackStore, ImportedSoundPackArchive, SoundPack};
use serde::{Deserialize, Serialize};

fn main() {
    dioxus::launch(App);
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
enum SwitchProfile {
    Linear,
    Tactile,
    #[default]
    Clicky,
    Creamy,
    Thock,
    Typewriter,
    TakTaTak,
    Marble,
    Rain,
    Pop,
    Foam,
    Ceramic,
    Resonant,
    Crisp,
    Bubble,
    Arcade,
    Spacebar,
    Aurora,
    Voltage,
    Silent,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct SoundDesignSettings {
    #[serde(default = "default_pitch")]
    pitch_percent: u16,
    #[serde(default)]
    attack_ms: u16,
    #[serde(default)]
    decay_ms: u16,
    #[serde(default = "default_sustain")]
    sustain_percent: u8,
    #[serde(default)]
    release_ms: u16,
}

const fn default_pitch() -> u16 {
    100
}

const fn default_sustain() -> u8 {
    100
}

impl From<SoundDesignSettings> for SoundDesign {
    fn from(settings: SoundDesignSettings) -> Self {
        Self {
            pitch_percent: settings.pitch_percent,
            attack_ms: settings.attack_ms,
            decay_ms: settings.decay_ms,
            sustain_percent: settings.sustain_percent,
            release_ms: settings.release_ms,
        }
    }
}

impl Default for SoundDesignSettings {
    fn default() -> Self {
        Self {
            pitch_percent: default_pitch(),
            attack_ms: 0,
            decay_ms: 0,
            sustain_percent: default_sustain(),
            release_ms: 0,
        }
    }
}

fn sound_design_for(settings: &Settings, profile: SwitchProfile) -> SoundDesignSettings {
    settings
        .profile_sound_designs
        .get(&profile)
        .copied()
        .unwrap_or(settings.sound_design)
}

fn set_profile_sound_design(
    settings: &mut Settings,
    profile: SwitchProfile,
    design: SoundDesignSettings,
) {
    settings.profile_sound_designs.insert(profile, design);
}

fn reset_sound_design(settings: &mut Settings, profile: SwitchProfile) {
    set_profile_sound_design(settings, profile, SoundDesignSettings::default());
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct SoundDesignPreset {
    version: u8,
    profile: SwitchProfile,
    design: SoundDesignSettings,
}

const MAX_SOUND_DESIGN_PRESET_BYTES: u64 = 4 * 1024;

fn validate_sound_design(design: SoundDesignSettings) -> Result<()> {
    ensure!(
        (50..=200).contains(&design.pitch_percent),
        "pitch must be between 50 and 200 percent"
    );
    ensure!(design.attack_ms <= 100, "attack must be at most 100 ms");
    ensure!(design.decay_ms <= 100, "decay must be at most 100 ms");
    ensure!(
        design.sustain_percent <= 100,
        "sustain must be at most 100 percent"
    );
    ensure!(design.release_ms <= 100, "release must be at most 100 ms");
    Ok(())
}

fn export_sound_design_preset(
    path: &Path,
    profile: SwitchProfile,
    design: SoundDesignSettings,
) -> Result<()> {
    ensure!(path.is_absolute(), "preset export path must be absolute");
    validate_sound_design(design)?;
    let parent = path
        .parent()
        .context("preset path has no parent directory")?;
    fs::create_dir_all(parent).with_context(|| format!("could not create {}", parent.display()))?;
    let preset = SoundDesignPreset {
        version: 1,
        profile,
        design,
    };
    let content =
        serde_json::to_vec_pretty(&preset).context("could not serialize sound design preset")?;
    ensure!(
        content.len() as u64 <= MAX_SOUND_DESIGN_PRESET_BYTES,
        "sound design preset is too large"
    );
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .with_context(|| {
            format!(
                "could not create {} (existing files are not overwritten)",
                path.display()
            )
        })?;
    use std::io::Write;
    file.write_all(&content)
        .with_context(|| format!("could not write {}", path.display()))
}

fn import_sound_design_preset(path: &Path) -> Result<SoundDesignPreset> {
    ensure!(path.is_absolute(), "preset import path must be absolute");
    let metadata = fs::symlink_metadata(path)
        .with_context(|| format!("could not inspect {}", path.display()))?;
    ensure!(
        metadata.file_type().is_file(),
        "preset source must be a regular, non-symlink file"
    );
    ensure!(
        metadata.len() <= MAX_SOUND_DESIGN_PRESET_BYTES,
        "sound design preset is too large"
    );
    let content = fs::read(path).with_context(|| format!("could not read {}", path.display()))?;
    ensure!(
        content.len() as u64 <= MAX_SOUND_DESIGN_PRESET_BYTES,
        "sound design preset is too large"
    );
    parse_sound_design_preset(&content)
}

fn parse_sound_design_preset(content: &[u8]) -> Result<SoundDesignPreset> {
    ensure!(
        content.len() as u64 <= MAX_SOUND_DESIGN_PRESET_BYTES,
        "sound design preset is too large"
    );
    let preset: SoundDesignPreset =
        serde_json::from_slice(content).context("invalid sound design preset JSON")?;
    ensure!(
        preset.version == 1,
        "unsupported sound design preset version"
    );
    validate_sound_design(preset.design)?;
    Ok(preset)
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
enum Appearance {
    #[default]
    Dark,
    Light,
}

impl Appearance {
    const fn toggle(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
enum VisualizerKind {
    #[default]
    Bars,
    Wave,
    Circle,
    Particles,
    Ring,
    Stars,
    Liquid,
}
impl VisualizerKind {
    const ALL: [Self; 7] = [
        Self::Bars,
        Self::Wave,
        Self::Circle,
        Self::Particles,
        Self::Ring,
        Self::Stars,
        Self::Liquid,
    ];

    const fn label(self) -> &'static str {
        match self {
            Self::Bars => "Bars",
            Self::Wave => "Wave",
            Self::Circle => "Circle",
            Self::Particles => "Particles",
            Self::Ring => "Ring",
            Self::Stars => "Stars",
            Self::Liquid => "Liquid",
        }
    }

    const fn class_name(self) -> &'static str {
        match self {
            Self::Bars => "bars",
            Self::Wave => "wave",
            Self::Circle => "circle",
            Self::Particles => "particles",
            Self::Ring => "ring",
            Self::Stars => "stars",
            Self::Liquid => "liquid",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
enum VisualizerPalette {
    #[default]
    Sunset,
    Aurora,
    Ocean,
    Mono,
}

impl VisualizerPalette {
    const ALL: [Self; 4] = [Self::Sunset, Self::Aurora, Self::Ocean, Self::Mono];

    const fn label(self) -> &'static str {
        match self {
            Self::Sunset => "Sunset",
            Self::Aurora => "Aurora",
            Self::Ocean => "Ocean",
            Self::Mono => "Mono",
        }
    }

    const fn class_name(self) -> &'static str {
        match self {
            Self::Sunset => "sunset",
            Self::Aurora => "aurora",
            Self::Ocean => "ocean",
            Self::Mono => "mono",
        }
    }
}
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct SavedVisualizerLook {
    name: String,
    kind: VisualizerKind,
    palette: VisualizerPalette,
    background_percent: u8,
    line_thickness: u8,
    sensitivity: u8,
    speed: u8,
    headphone_delay_ms: u16,
}
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct VisualizerSettings {
    #[serde(default)]
    kind: VisualizerKind,
    #[serde(default)]
    palette: VisualizerPalette,
    #[serde(default = "default_visualizer_percent")]
    background_percent: u8,
    #[serde(default = "default_visualizer_percent")]
    line_thickness: u8,
    #[serde(default = "default_visualizer_percent")]
    sensitivity: u8,
    #[serde(default = "default_visualizer_percent")]
    speed: u8,
    #[serde(default)]
    headphone_delay_ms: u16,
    #[serde(default)]
    saved_looks: Vec<SavedVisualizerLook>,
}

const fn default_visualizer_percent() -> u8 {
    100
}
impl Default for VisualizerSettings {
    fn default() -> Self {
        Self {
            kind: VisualizerKind::Bars,
            palette: VisualizerPalette::Sunset,
            background_percent: 100,
            line_thickness: 100,
            sensitivity: 100,
            speed: 100,
            headphone_delay_ms: 0,
            saved_looks: Vec::new(),
        }
    }
}
impl VisualizerSettings {
    fn apply_look(&mut self, look: &SavedVisualizerLook) {
        self.kind = look.kind;
        self.palette = look.palette;
        self.background_percent = look.background_percent;
        self.line_thickness = look.line_thickness;
        self.sensitivity = look.sensitivity;
        self.speed = look.speed;
        self.headphone_delay_ms = look.headphone_delay_ms;
    }
    fn snapshot(&self, name: String) -> SavedVisualizerLook {
        SavedVisualizerLook {
            name,
            kind: self.kind,
            palette: self.palette,
            background_percent: self.background_percent,
            line_thickness: self.line_thickness,
            sensitivity: self.sensitivity,
            speed: self.speed,
            headphone_delay_ms: self.headphone_delay_ms,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct Settings {
    #[serde(default = "current_settings_version")]
    version: u8,
    profile: SwitchProfile,
    volume: u8,
    muted: bool,
    #[serde(default)]
    appearance: Appearance,
    #[serde(default)]
    output_device: Option<String>,
    #[serde(default)]
    favorites: Vec<SwitchProfile>,
    #[serde(default)]
    sound_design: SoundDesignSettings,
    #[serde(default)]
    profile_sound_designs: BTreeMap<SwitchProfile, SoundDesignSettings>,
    #[serde(default)]
    visualizer: VisualizerSettings,
}

const fn current_settings_version() -> u8 {
    1
}

const SETTINGS_VERSION: u8 = 1;
const MAX_SETTINGS_BYTES: u64 = 64 * 1024;

fn migrate_settings(mut settings: Settings) -> Result<Settings> {
    ensure!(
        settings.version == SETTINGS_VERSION,
        "unsupported settings version {}",
        settings.version
    );
    ensure!(
        settings.volume <= 100,
        "saved volume must be between 0 and 100"
    );
    settings.volume = settings.volume.min(MAX_VOLUME);
    settings.favorites.sort_unstable();
    settings.favorites.dedup();
    ensure!(
        settings.favorites.len() <= SoundPack::ALL.len(),
        "saved favorites exceed the supported profile count"
    );
    validate_sound_design(settings.sound_design)?;
    for design in settings.profile_sound_designs.values().copied() {
        validate_sound_design(design)?;
    }
    ensure!(
        settings.visualizer.background_percent <= 100
            && settings.visualizer.line_thickness <= 100
            && settings.visualizer.sensitivity <= 100
            && settings.visualizer.speed <= 100,
        "visualizer percentages must be between 0 and 100"
    );
    ensure!(
        settings.visualizer.headphone_delay_ms <= 500,
        "headphone delay must be between 0 and 500 ms"
    );
    ensure!(
        settings.visualizer.saved_looks.len() <= 12,
        "at most 12 visualizer looks can be saved"
    );
    for look in &settings.visualizer.saved_looks {
        ensure!(
            !look.name.trim().is_empty() && look.name.len() <= 32,
            "saved look names must contain 1 to 32 bytes"
        );
        ensure!(
            look.background_percent <= 100
                && look.line_thickness <= 100
                && look.sensitivity <= 100
                && look.speed <= 100
                && look.headphone_delay_ms <= 500,
            "saved visualizer settings are outside supported ranges"
        );
    }
    Ok(settings)
}

fn parse_settings(content: &[u8]) -> Result<Settings> {
    ensure!(
        !content.is_empty() && content.len() as u64 <= MAX_SETTINGS_BYTES,
        "settings file must be between 1 byte and {MAX_SETTINGS_BYTES} bytes"
    );
    let settings: Settings = serde_json::from_slice(content).context("invalid settings JSON")?;
    migrate_settings(settings)
}

fn load_settings() -> Result<Settings> {
    let path = settings_path()?;
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Settings::default());
        }
        Err(error) => {
            return Err(error).with_context(|| format!("could not inspect {}", path.display()));
        }
    };
    ensure!(
        metadata.file_type().is_file(),
        "settings path must be a regular, non-symlink file"
    );
    ensure!(
        metadata.len() <= MAX_SETTINGS_BYTES,
        "settings file exceeds {MAX_SETTINGS_BYTES} bytes"
    );
    let content = fs::read(&path).with_context(|| format!("could not read {}", path.display()))?;
    parse_settings(&content).with_context(|| {
        format!(
            "could not load {}. The original file was left unchanged; move it aside only after backing it up.",
            path.display()
        )
    })
}

impl SwitchProfile {
    const fn sound_pack(self) -> SoundPack {
        match self {
            Self::Linear => SoundPack::Linear,
            Self::Tactile => SoundPack::Tactile,
            Self::Clicky => SoundPack::Clicky,
            Self::Creamy => SoundPack::Creamy,
            Self::Thock => SoundPack::Thock,
            Self::Typewriter => SoundPack::Typewriter,
            Self::TakTaTak => SoundPack::TakTaTak,
            Self::Marble => SoundPack::Marble,
            Self::Rain => SoundPack::Rain,
            Self::Pop => SoundPack::Pop,
            Self::Foam => SoundPack::Foam,
            Self::Ceramic => SoundPack::Ceramic,
            Self::Resonant => SoundPack::Resonant,
            Self::Crisp => SoundPack::Crisp,
            Self::Bubble => SoundPack::Bubble,
            Self::Arcade => SoundPack::Arcade,
            Self::Spacebar => SoundPack::Spacebar,
            Self::Aurora => SoundPack::Aurora,
            Self::Voltage => SoundPack::Voltage,
            Self::Silent => SoundPack::Silent,
        }
    }

    const fn audio_profile(self) -> AudioProfile {
        match self {
            Self::Linear => AudioProfile::Linear,
            Self::Tactile => AudioProfile::Tactile,
            Self::Clicky => AudioProfile::Clicky,
            Self::Creamy => AudioProfile::Creamy,
            Self::Thock => AudioProfile::Thock,
            Self::Typewriter => AudioProfile::Typewriter,
            Self::TakTaTak => AudioProfile::TakTaTak,
            Self::Marble => AudioProfile::Marble,
            Self::Rain => AudioProfile::Rain,
            Self::Pop => AudioProfile::Pop,
            Self::Foam => AudioProfile::Foam,
            Self::Ceramic => AudioProfile::Ceramic,
            Self::Resonant => AudioProfile::Resonant,
            Self::Crisp => AudioProfile::Crisp,
            Self::Bubble => AudioProfile::Bubble,
            Self::Arcade => AudioProfile::Arcade,
            Self::Spacebar => AudioProfile::Spacebar,
            Self::Aurora => AudioProfile::Aurora,
            Self::Voltage => AudioProfile::Voltage,
            Self::Silent => AudioProfile::Silent,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            profile: SwitchProfile::Clicky,
            volume: DEFAULT_VOLUME,
            muted: false,
            appearance: Appearance::Dark,
            output_device: None,
            favorites: Vec::new(),
            sound_design: SoundDesignSettings::default(),
            profile_sound_designs: BTreeMap::new(),
            visualizer: VisualizerSettings::default(),
        }
    }
}

struct TrayMenu {
    _icon: TrayIcon,
    show_id: MenuId,
    start_id: MenuId,
    stop_id: MenuId,
}

fn create_tray_menu() -> Result<TrayMenu> {
    let show = MenuItem::new("Open PATINGOG", true, None);
    let start = MenuItem::new("Start keyboard sounds", true, None);
    let stop = MenuItem::new("Stop keyboard sounds", true, None);
    let separator = PredefinedMenuItem::separator();
    let quit = PredefinedMenuItem::quit(None);
    let menu = Menu::new();

    menu.append_items(&[&show, &start, &stop, &separator, &quit])
        .context("could not create the PATINGOG tray menu")?;
    let icon =
        dioxus::desktop::default_icon().context("could not load the default PATINGOG tray icon")?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_icon(icon)
        .with_tooltip("PATINGOG")
        .build()
        .context("could not create the PATINGOG system tray icon")?;

    Ok(TrayMenu {
        _icon: tray,
        show_id: show.id().clone(),
        start_id: start.id().clone(),
        stop_id: stop.id().clone(),
    })
}

type AudioRuntimeChannels = (SyncSender<RuntimeCommand>, Sender<(String, bool)>);

fn ensure_audio_runtime(
    selected: Settings,
    sample_override: Option<ProfileSampleOverride>,
    mut command_sender: Signal<Option<SyncSender<RuntimeCommand>>>,
    mut status_receiver: Signal<Option<Receiver<(String, bool)>>>,
    mut status_sender: Signal<Option<Sender<(String, bool)>>>,
    mut status: Signal<String>,
) -> Result<AudioRuntimeChannels> {
    if command_sender.read().is_some() {
        anyhow::ensure!(
            sample_override.is_none(),
            "stop active input monitoring before switching to a licensed sound-pack sample"
        );
        let sender = command_sender
            .read()
            .as_ref()
            .cloned()
            .context("audio runtime command channel is unavailable")?;
        let status = status_sender
            .read()
            .as_ref()
            .cloned()
            .context("audio runtime status channel is unavailable")?;
        return Ok((sender, status));
    }

    let (command_tx, command_rx) = runtime_command_channel();
    let (status_tx, status_rx) = mpsc::channel();
    command_sender.set(Some(command_tx.clone()));
    status_receiver.set(Some(status_rx));
    status_sender.set(Some(status_tx.clone()));
    status.set("Starting audio engine...".to_string());

    let worker_status = status_tx.clone();
    thread::spawn(move || {
        let profile = sample_override
            .as_ref()
            .map(ProfileSampleOverride::profile)
            .unwrap_or_else(|| selected.profile.audio_profile());
        let design_profile = switch_profile_from_audio(profile);
        let design = sound_design_for(&selected, design_profile).into();
        let runtime = match sample_override {
            Some(sample_override) => AudioEventLoop::new_command_only_with_profile_sample(
                profile,
                selected.output_device.as_deref(),
                design,
                sample_override,
            ),
            None => AudioEventLoop::new_command_only_with_output_device_and_design(
                profile,
                selected.output_device.as_deref(),
                design,
            ),
        };

        let result = runtime
            .context("could not initialize PATINGOG audio")
            .and_then(|runtime| {
                worker_status
                    .send(("Audio runtime active.".to_string(), true))
                    .context("audio runtime status receiver disconnected")?;
                runtime.run_with_commands_and_status(command_rx, worker_status.clone())
            });

        match result {
            Ok(()) => {
                let _ = worker_status.send(("Audio runtime stopped.".to_string(), false));
            }
            Err(error) => {
                let _ = worker_status.send((format!("Audio runtime failed: {error:#}"), false));
            }
        }
    });

    Ok((command_tx, status_tx))
}

struct InputRuntimeSignals {
    command_sender: Signal<Option<SyncSender<RuntimeCommand>>>,
    status_receiver: Signal<Option<Receiver<(String, bool)>>>,
    status_sender: Signal<Option<Sender<(String, bool)>>>,
    keyboard_stop_sender: Signal<Option<Sender<()>>>,
    mouse_stop_sender: Signal<Option<Sender<()>>>,
}

fn start_keyboard_input(
    selected: Settings,
    sample_override: Option<ProfileSampleOverride>,
    acknowledged: bool,
    signals: InputRuntimeSignals,
    mut status: Signal<String>,
) {
    let mut keyboard_stop_sender = signals.keyboard_stop_sender;
    if !acknowledged {
        status.set("Review and confirm the keyboard privacy notice before starting.".to_string());
        return;
    }
    if keyboard_stop_sender.read().is_some() {
        return;
    }

    let (command_tx, worker_status) = match ensure_audio_runtime(
        selected,
        sample_override,
        signals.command_sender,
        signals.status_receiver,
        signals.status_sender,
        status,
    ) {
        Ok(channels) => channels,
        Err(error) => {
            status.set(format!("Could not start audio runtime: {error:#}"));
            return;
        }
    };

    let (stop_tx, stop_rx) = mpsc::channel();
    keyboard_stop_sender.set(Some(stop_tx));
    status.set("Starting keyboard monitoring...".to_string());

    thread::spawn(move || {
        let mut input = PlatformInput::new();
        let result = (|| -> Result<()> {
            match stop_rx.try_recv() {
                Ok(()) | Err(TryRecvError::Disconnected) => return Ok(()),
                Err(TryRecvError::Empty) => {}
            }

            input
                .request_permission()
                .context("keyboard input permission was not granted")?;
            let receiver = input.start(256).context("could not start keyboard input")?;
            let _ = worker_status.send(("Keyboard monitoring active.".to_string(), true));

            loop {
                match stop_rx.try_recv() {
                    Ok(()) | Err(TryRecvError::Disconnected) => break,
                    Err(TryRecvError::Empty) => {}
                }

                match receiver.recv_timeout(Duration::from_millis(5)) {
                    Ok(action) => command_tx
                        .send(RuntimeCommand::TriggerAction(action))
                        .context("audio runtime stopped while keyboard monitoring was active")?,
                    Err(error)
                        if error
                            .downcast_ref::<RecvTimeoutError>()
                            .is_some_and(|kind| *kind == RecvTimeoutError::Timeout) => {}
                    Err(error)
                        if error
                            .downcast_ref::<RecvTimeoutError>()
                            .is_some_and(|kind| *kind == RecvTimeoutError::Disconnected) =>
                    {
                        break;
                    }
                    Err(error) => return Err(error).context("failed to receive keyboard action"),
                }
            }

            input.stop().context("failed to stop keyboard input")
        })();

        match result {
            Ok(()) => {
                let _ = worker_status.send(("Keyboard monitoring stopped.".to_string(), true));
            }
            Err(error) => {
                let _ = worker_status.send((format!("Keyboard input failed: {error:#}"), true));
            }
        }
    });
}

fn start_mouse_input(
    selected: Settings,
    sample_override: Option<ProfileSampleOverride>,
    acknowledged: bool,
    signals: InputRuntimeSignals,
    mut status: Signal<String>,
) {
    let mut mouse_stop_sender = signals.mouse_stop_sender;
    if !acknowledged {
        status.set("Review and confirm the mouse privacy notice before starting.".to_string());
        return;
    }
    if mouse_stop_sender.read().is_some() {
        return;
    }

    let (command_tx, worker_status) = match ensure_audio_runtime(
        selected,
        sample_override,
        signals.command_sender,
        signals.status_receiver,
        signals.status_sender,
        status,
    ) {
        Ok(channels) => channels,
        Err(error) => {
            status.set(format!("Could not start audio runtime: {error:#}"));
            return;
        }
    };

    let (stop_tx, stop_rx) = mpsc::channel();
    mouse_stop_sender.set(Some(stop_tx));
    status.set("Starting mouse click monitoring...".to_string());

    thread::spawn(move || {
        let mut mouse = PlatformMouseInput::new();
        let result = (|| -> Result<()> {
            match stop_rx.try_recv() {
                Ok(()) | Err(TryRecvError::Disconnected) => return Ok(()),
                Err(TryRecvError::Empty) => {}
            }

            mouse
                .request_permission()
                .context("mouse input permission was not granted")?;
            let receiver = mouse.start(64).context("could not start mouse input")?;
            let _ = worker_status.send(("Mouse click monitoring active.".to_string(), true));

            loop {
                match stop_rx.try_recv() {
                    Ok(()) | Err(TryRecvError::Disconnected) => break,
                    Err(TryRecvError::Empty) => {}
                }

                match receiver.recv_timeout(Duration::from_millis(5)) {
                    Ok(action) => command_tx
                        .send(RuntimeCommand::TriggerAction(action.action))
                        .context("audio runtime stopped while mouse monitoring was active")?,
                    Err(error)
                        if error
                            .downcast_ref::<RecvTimeoutError>()
                            .is_some_and(|kind| *kind == RecvTimeoutError::Timeout) => {}
                    Err(error)
                        if error
                            .downcast_ref::<RecvTimeoutError>()
                            .is_some_and(|kind| *kind == RecvTimeoutError::Disconnected) =>
                    {
                        break;
                    }
                    Err(error) => return Err(error).context("failed to receive mouse action"),
                }
            }

            mouse.stop().context("failed to stop mouse input")
        })();

        match result {
            Ok(()) => {
                let _ = worker_status.send(("Mouse click monitoring stopped.".to_string(), true));
            }
            Err(error) => {
                let _ = worker_status.send((format!("Mouse input failed: {error:#}"), true));
            }
        }
    });
}

fn stop_keyboard_input(
    keyboard_stop_sender: Signal<Option<Sender<()>>>,
    mut status: Signal<String>,
) {
    if let Some(sender) = keyboard_stop_sender.read().as_ref().cloned() {
        let _ = sender.send(());
    }
    status.set("Stopping keyboard monitoring...".to_string());
}

fn stop_mouse_input(mouse_stop_sender: Signal<Option<Sender<()>>>, mut status: Signal<String>) {
    if let Some(sender) = mouse_stop_sender.read().as_ref().cloned() {
        let _ = sender.send(());
    }
    status.set("Stopping mouse click monitoring...".to_string());
}

fn permission_guidance() -> &'static str {
    if cfg!(target_os = "macos") {
        "On macOS, open System Settings > Privacy & Security > Input Monitoring and enable PATINGOG. Press Start again after granting access."
    } else if cfg!(target_os = "windows") {
        "On Windows, run PATINGOG in a normal interactive desktop session. Secure desktop screens are not supported; check security software if the input hook is blocked."
    } else if cfg!(target_os = "linux") {
        "On Linux, grant your user access to the required /dev/input/event* devices through your distribution's input group or udev policy, then sign out and back in. Do not make input devices world-writable."
    } else {
        "Check the platform input permissions and device access required by your operating system."
    }
}

fn try_send_runtime_command(
    sender: &SyncSender<RuntimeCommand>,
    command: RuntimeCommand,
    mut status: Signal<String>,
) {
    match sender.try_send(command) {
        Ok(()) => {}
        Err(TrySendError::Full(_)) => {
            status.set("Audio command queue is full; try again.".to_string());
        }
        Err(TrySendError::Disconnected(_)) => {
            status.set("Audio runtime is unavailable.".to_string());
        }
    }
}

fn stop_runtime(
    command_sender: Signal<Option<SyncSender<RuntimeCommand>>>,
    mut status: Signal<String>,
) {
    if let Some(sender) = command_sender.read().as_ref().cloned() {
        let _ = thread::spawn(move || {
            let _ = sender.send(RuntimeCommand::Shutdown);
        });
        status.set("Stopping active input sounds...".to_string());
    }
}

fn settings_path() -> Result<PathBuf> {
    let directories = ProjectDirs::from("org", "Patingog", "Patingog")
        .context("could not determine the PATINGOG configuration directory")?;
    Ok(directories.config_dir().join("settings.json"))
}

fn toggle_profile_favorite(favorites: &mut Vec<SwitchProfile>, profile: SwitchProfile) {
    if let Some(index) = favorites.iter().position(|favorite| *favorite == profile) {
        favorites.remove(index);
    } else {
        favorites.push(profile);
    }
    favorites.sort_unstable();
    favorites.dedup();
}

fn toggle_favorite(
    profile: SwitchProfile,
    mut settings: Signal<Settings>,
    mut status: Signal<String>,
) {
    let updated = {
        let mut current = settings.write();
        toggle_profile_favorite(&mut current.favorites, profile);
        current.clone()
    };
    match save_settings(updated) {
        Ok(()) => status.set(format!(
            "{} {} favorites.",
            profile.sound_pack().name(),
            if settings.read().favorites.contains(&profile) {
                "added to"
            } else {
                "removed from"
            }
        )),
        Err(error) => status.set(format!(
            "Favorite changed but could not be saved: {error:#}"
        )),
    }
}

fn save_settings(settings: Settings) -> Result<()> {
    let path = settings_path()?;
    let directory = path
        .parent()
        .context("configuration path has no parent directory")?;
    fs::create_dir_all(directory)
        .with_context(|| format!("could not create {}", directory.display()))?;

    match fs::symlink_metadata(&path) {
        Ok(metadata) => ensure!(
            metadata.file_type().is_file(),
            "settings path must be a regular, non-symlink file"
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(error).with_context(|| format!("could not inspect {}", path.display()));
        }
    }

    let mut settings = migrate_settings(settings)?;
    settings.version = SETTINGS_VERSION;
    let content =
        serde_json::to_vec_pretty(&settings).context("could not serialize PATINGOG settings")?;
    ensure!(
        content.len() as u64 <= MAX_SETTINGS_BYTES,
        "settings file exceeds {MAX_SETTINGS_BYTES} bytes"
    );

    let (temporary, mut file) = unique_settings_temporary_file(&path)?;
    use std::io::Write;
    if let Err(error) = file.write_all(&content).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(&temporary);
        return Err(error).with_context(|| format!("could not write {}", temporary.display()));
    }
    drop(file);

    replace_settings_file(&temporary, &path)
}

fn unique_settings_temporary_file(path: &Path) -> Result<(PathBuf, fs::File)> {
    for attempt in 0..16_u8 {
        let temporary =
            path.with_file_name(format!(".settings-{}-{attempt}.tmp", std::process::id()));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => return Ok((temporary, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("could not create {}", temporary.display()));
            }
        }
    }
    anyhow::bail!("could not reserve a unique temporary settings file after 16 attempts")
}

#[cfg(not(windows))]
fn replace_settings_file(temporary: &Path, destination: &Path) -> Result<()> {
    fs::rename(temporary, destination)
        .with_context(|| format!("could not replace {}", destination.display()))
}

#[cfg(windows)]
fn replace_settings_file(temporary: &Path, destination: &Path) -> Result<()> {
    if destination.exists() {
        let backup = destination.with_extension("json.bak");
        ensure!(
            !backup.exists(),
            "settings backup {} already exists; preserve it before retrying",
            backup.display()
        );
        fs::rename(destination, &backup)
            .with_context(|| format!("could not back up {}", destination.display()))?;
        if let Err(error) = fs::rename(temporary, destination) {
            let restore = fs::rename(&backup, destination);
            let _ = fs::remove_file(temporary);
            return Err(error).with_context(|| {
                if restore.is_ok() {
                    format!("could not install settings; previous settings restored at {}", destination.display())
                } else {
                    format!(
                        "could not install settings; previous settings remain at {} and need manual recovery",
                        backup.display()
                    )
                }
            });
        }
        return Ok(());
    }
    fs::rename(temporary, destination)
        .with_context(|| format!("could not install {}", destination.display()))
}
#[component]
fn App() -> Element {
    let mut settings = use_signal(Settings::default);
    let mut status = use_signal(|| "Input sounds are stopped.".to_string());
    let mut audio_diagnostic = use_signal(|| "No audio errors reported.".to_string());
    let mut available_devices = use_signal(Vec::<String>::new);
    let mut command_sender = use_signal(|| None::<SyncSender<RuntimeCommand>>);
    let mut status_receiver = use_signal(|| None::<Receiver<(String, bool)>>);
    let mut status_sender = use_signal(|| None::<Sender<(String, bool)>>);
    let mut keyboard_stop_sender = use_signal(|| None::<Sender<()>>);
    let mut mouse_stop_sender = use_signal(|| None::<Sender<()>>);
    let mut is_running = use_signal(|| false);
    let mut privacy_acknowledged = use_signal(|| false);
    let mut mouse_privacy_acknowledged = use_signal(|| false);
    let mut selection_motion = use_signal(|| 1.0_f64);
    let mut favorites_only = use_signal(|| false);
    let mut custom_packs = use_signal(Vec::<CustomSoundPack>::new);
    let mut import_manifest_path = use_signal(String::new);
    let mut export_manifest_path = use_signal(String::new);
    let mut archive_packs = use_signal(Vec::<ImportedSoundPackArchive>::new);
    let mut import_archive_path = use_signal(String::new);
    let mut export_archive_path = use_signal(String::new);
    let mut import_design_path = use_signal(String::new);
    let mut export_design_path = use_signal(String::new);
    let mut visualizer_look_name = use_signal(|| "My look".to_string());
    let mut selection_transition = use_signal(|| None::<(StyleTransition<f64>, Instant)>);
    let tray = use_hook(|| {
        create_tray_menu()
            .map(Rc::new)
            .map_err(|error| format!("{error:#}"))
    });
    let window = dioxus::desktop::use_window();

    let close_window = window.clone();
    use_effect(move || {
        close_window.set_title("PATINGOG");
        close_window.set_close_behavior(dioxus::desktop::WindowCloseBehaviour::WindowHides);
    });

    let tray_error = tray.as_ref().err().cloned();
    use_effect(move || {
        if let Some(error) = &tray_error {
            status.set(format!("System tray is unavailable: {error}"));
        }
    });

    let show_id = tray.as_ref().ok().map(|tray| tray.show_id.clone());
    let start_id = tray.as_ref().ok().map(|tray| tray.start_id.clone());
    let stop_id = tray.as_ref().ok().map(|tray| tray.stop_id.clone());
    let _tray_handler = dioxus::desktop::use_tray_menu_event_handler(move |event: &MenuEvent| {
        if show_id.as_ref().is_some_and(|id| event.id == *id) {
            window.set_visible(true);
            window.set_focus();
        } else if start_id.as_ref().is_some_and(|id| event.id == *id) {
            start_keyboard_input(
                settings.read().clone(),
                None,
                privacy_acknowledged(),
                InputRuntimeSignals {
                    command_sender,
                    status_receiver,
                    status_sender,
                    keyboard_stop_sender,
                    mouse_stop_sender,
                },
                status,
            );
        } else if stop_id.as_ref().is_some_and(|id| event.id == *id) {
            stop_keyboard_input(keyboard_stop_sender, status);
        }
    });

    use_effect(move || match output_devices() {
        Ok(devices) => available_devices.set(devices),
        Err(error) => status.set(format!("Audio devices could not be listed: {error:#}")),
    });

    use_effect(move || match load_settings() {
        Ok(loaded) => settings.set(loaded),
        Err(error) => status.set(format!("Settings could not be loaded: {error:#}")),
    });

    use_effect(move || match load_custom_packs() {
        Ok(packs) => custom_packs.set(packs),
        Err(error) => status.set(format!("Custom sound packs could not be loaded: {error:#}")),
    });

    use_effect(move || match load_archive_packs() {
        Ok(packs) => archive_packs.set(packs),
        Err(error) => status.set(format!(
            "Sound-pack archives could not be loaded: {error:#}"
        )),
    });

    use_future(move || async move {
        loop {
            let frame_delay = if selection_transition.read().is_some() {
                16
            } else {
                120
            };
            futures_timer::Delay::new(Duration::from_millis(frame_delay)).await;
            if let Some((mut transition, started)) = selection_transition() {
                if let Some(frame) = transition.tick(started.elapsed().as_secs_f64() * 1_000.0) {
                    selection_motion.set(frame.value);
                    if frame.completed {
                        selection_transition.set(None);
                    } else {
                        selection_transition.set(Some((transition, started)));
                    }
                }
            }
            let updates = {
                let receiver = status_receiver.read();
                receiver
                    .as_ref()
                    .map(|receiver| receiver.try_iter().collect::<Vec<_>>())
                    .unwrap_or_default()
            };
            for (message, _running) in updates {
                if message.starts_with("Recovering audio output")
                    || message == "Audio output recovered."
                    || message.starts_with("Audio runtime failed:")
                {
                    audio_diagnostic.set(message.clone());
                }

                if message == "Audio runtime active." {
                    is_running.set(true);
                } else if message == "Audio runtime stopped."
                    || message.starts_with("Audio runtime failed:")
                {
                    is_running.set(false);
                    if let Some(sender) = keyboard_stop_sender.read().as_ref().cloned() {
                        let _ = sender.send(());
                    }
                    if let Some(sender) = mouse_stop_sender.read().as_ref().cloned() {
                        let _ = sender.send(());
                    }
                    keyboard_stop_sender.set(None);
                    mouse_stop_sender.set(None);
                    command_sender.set(None);
                    status_receiver.set(None);
                    status_sender.set(None);
                }

                if message == "Keyboard monitoring stopped."
                    || message.starts_with("Keyboard input failed:")
                {
                    keyboard_stop_sender.set(None);
                    if mouse_stop_sender.read().is_none() && command_sender.read().is_some() {
                        stop_runtime(command_sender, status);
                    }
                }
                if message == "Mouse click monitoring stopped."
                    || message.starts_with("Mouse input failed:")
                {
                    mouse_stop_sender.set(None);
                    if keyboard_stop_sender.read().is_none() && command_sender.read().is_some() {
                        stop_runtime(command_sender, status);
                    }
                }

                status.set(message);
            }
        }
    });

    let current = settings.read().clone();
    let current_design = sound_design_for(&current, current.profile);
    let visualizer = current.visualizer.clone();
    let packs = custom_packs.read().clone();
    let archives = archive_packs.read().clone();
    let devices = available_devices.read().clone();
    let selected_device_missing = current
        .output_device
        .as_ref()
        .is_some_and(|selected| !devices.contains(selected));
    let selected_output_device = current.output_device.clone();
    let diagnostic = audio_diagnostic.read().clone();
    let engine_state =
        audio_engine_state(is_running(), command_sender.read().is_some(), &diagnostic);
    let device_state = output_device_state(current.output_device.as_deref(), &devices);
    let theme = Theme::dark();
    let theme_css = format!(
        ":root {{ --theme-bg: rgba({:.0}, {:.0}, {:.0}, {:.2}); --theme-surface: rgba({:.0}, {:.0}, {:.0}, {:.2}); --theme-text: rgba({:.0}, {:.0}, {:.0}, {:.2}); --theme-muted: rgba({:.0}, {:.0}, {:.0}, {:.2}); --theme-border: rgba({:.0}, {:.0}, {:.0}, {:.2}); --theme-accent: rgba({:.0}, {:.0}, {:.0}, {:.2}); }}",
        theme.colors.background.red * 255.0,
        theme.colors.background.green * 255.0,
        theme.colors.background.blue * 255.0,
        theme.colors.background.alpha,
        theme.colors.surface.red * 255.0,
        theme.colors.surface.green * 255.0,
        theme.colors.surface.blue * 255.0,
        theme.colors.surface.alpha,
        theme.colors.on_background.red * 255.0,
        theme.colors.on_background.green * 255.0,
        theme.colors.on_background.blue * 255.0,
        theme.colors.on_background.alpha,
        theme.colors.muted.red * 255.0,
        theme.colors.muted.green * 255.0,
        theme.colors.muted.blue * 255.0,
        theme.colors.muted.alpha,
        theme.colors.border.red * 255.0,
        theme.colors.border.green * 255.0,
        theme.colors.border.blue * 255.0,
        theme.colors.border.alpha,
        theme.colors.primary.red * 255.0,
        theme.colors.primary.green * 255.0,
        theme.colors.primary.blue * 255.0,
        theme.colors.primary.alpha,
    );

    rsx! {
        style { "{theme_css}{STYLE}" }
        div { class: if current.appearance == Appearance::Light { "app-shell theme-light" } else { "app-shell theme-dark" },
            section { class: "content",
                header {
                    div {
                        p { class: "eyebrow", "CONTROL CENTER" }
                        h1 { "Sound preferences" }
                        p { class: "subtitle", "Tune the feel of every keystroke." }
                    }
                    div { class: "header-actions",
                        button {
                            class: "theme-toggle",
                            aria_label: if current.appearance == Appearance::Dark { "Switch to light theme" } else { "Switch to dark theme" },
                            onclick: move |_| {
                                let next = settings.read().appearance.toggle();
                                let updated = {
                                    let mut current = settings.write();
                                    current.appearance = next;
                                    current.clone()
                                };
                                match save_settings(updated) {
                                    Ok(()) => status.set(format!("{} theme enabled and saved.", next.label())),
                                    Err(error) => status.set(format!("{} theme enabled, but preferences could not be saved: {error:#}", next.label())),
                                }
                            },
                            span { class: "theme-icon", if current.appearance == Appearance::Dark { "☀" } else { "☾" } }
                            span { if current.appearance == Appearance::Dark { "Light mode" } else { "Dark mode" } }
                        }
                        span { class: "version", "EARLY ACCESS" }
                    }
                }
                div { class: "panel visualizer-studio",
                    div { class: "panel-heading",
                        div { h2 { "Visualizer studio" } p { "Choose a visual style, tune its motion, and save your favorite looks." } }
                        span { class: "diagnostic-state", "7 VISUAL STYLES" }
                    }
                    div { class: "visualizer-studio-layout",
                        div { class: "visualizer-gallery",
                            for kind in VisualizerKind::ALL {
                                button {
                                    class: if visualizer.kind == kind { "visualizer-choice selected" } else { "visualizer-choice" },
                                    aria_pressed: visualizer.kind == kind,
                                    onclick: move |_| settings.write().visualizer.kind = kind,
                                    VisualizerArt { kind: kind, palette: visualizer.palette }
                                    span { "{kind.label()}" }
                                }
                            }
                        }
                        div { class: "visualizer-editor",
                            div {
                                class: "visualizer-stage",
                                style: "opacity: {0.25 + (visualizer.background_percent as f64 / 100.0) * 0.75}; --viz-speed: {2.4 - (visualizer.speed as f64 / 100.0) * 1.8}s; --viz-line: {0.8 + (visualizer.line_thickness as f64 / 100.0) * 2.2}px; --viz-scale: {0.7 + (visualizer.sensitivity as f64 / 100.0) * 0.6};",
                                VisualizerArt { kind: visualizer.kind, palette: visualizer.palette }
                            }
                            div { class: "visualizer-stage-caption",
                                strong { "{visualizer.kind.label()}" }
                                span { "ANIMATED PREVIEW · {visualizer.palette.label().to_uppercase()}" }
                            }
                            div { class: "visualizer-controls",
                                div { class: "visualizer-control-group palette-group",
                                    label { "Color" }
                                    div { class: "palette-options",
                                        for palette in VisualizerPalette::ALL {
                                            button {
                                                class: if visualizer.palette == palette { "palette-swatch selected palette-{palette.class_name()}" } else { "palette-swatch palette-{palette.class_name()}" },
                                                aria_label: "{palette.label()} color palette",
                                                aria_pressed: visualizer.palette == palette,
                                                onclick: move |_| settings.write().visualizer.palette = palette,
                                            }
                                        }
                                    }
                                }
                                div { class: "visualizer-control-grid",
                                    div { class: "visualizer-control-group",
                                        label { "Background" } strong { "{visualizer.background_percent}%" }
                                        input { r#type: "range", min: "0", max: "100", value: "{visualizer.background_percent}", aria_label: "Visualizer background opacity",
                                            oninput: move |event| if let Ok(value) = event.value().parse::<u8>() { settings.write().visualizer.background_percent = value.min(100); }
                                        }
                                    }
                                    div { class: "visualizer-control-group",
                                        label { "Line thickness" } strong { "{visualizer.line_thickness}%" }
                                        input { r#type: "range", min: "0", max: "100", value: "{visualizer.line_thickness}", aria_label: "Visualizer line thickness",
                                            oninput: move |event| if let Ok(value) = event.value().parse::<u8>() { settings.write().visualizer.line_thickness = value.min(100); }
                                        }
                                    }
                                    div { class: "visualizer-control-group",
                                        label { "Sensitivity" } strong { "{visualizer.sensitivity}%" }
                                        input { r#type: "range", min: "0", max: "100", value: "{visualizer.sensitivity}", aria_label: "Visualizer sensitivity",
                                            oninput: move |event| if let Ok(value) = event.value().parse::<u8>() { settings.write().visualizer.sensitivity = value.min(100); }
                                        }
                                    }
                                    div { class: "visualizer-control-group",
                                        label { "Speed" } strong { "{visualizer.speed}%" }
                                        input { r#type: "range", min: "0", max: "100", value: "{visualizer.speed}", aria_label: "Visualizer animation speed",
                                            oninput: move |event| if let Ok(value) = event.value().parse::<u8>() { settings.write().visualizer.speed = value.min(100); }
                                        }
                                    }
                                    div { class: "visualizer-control-group",
                                        label { "Headphone delay" } strong { "{visualizer.headphone_delay_ms} ms" }
                                        input { r#type: "range", min: "0", max: "500", step: "5", value: "{visualizer.headphone_delay_ms}", aria_label: "Headphone audio delay",
                                            oninput: move |event| if let Ok(value) = event.value().parse::<u16>() { settings.write().visualizer.headphone_delay_ms = value.min(500); }
                                        }
                                    }
                                }
                            }
                            div { class: "saved-looks",
                                div { class: "saved-looks-heading",
                                    strong { "Saved looks" }
                                    span { "{visualizer.saved_looks.len()} / 12" }
                                }
                                div { class: "save-look-row",
                                    input { r#type: "text", maxlength: "32", placeholder: "Name this look", aria_label: "Saved visualizer look name",
                                        value: "{visualizer_look_name}", oninput: move |event| visualizer_look_name.set(event.value()),
                                    }
                                    button {
                                        class: "device-refresh-button",
                                        onclick: move |_| {
                                            let name = visualizer_look_name.read().trim().to_string();
                                            if name.is_empty() { status.set("Enter a name before saving this look.".to_string()); }
                                            else {
                                                let mut updated = settings.read().clone();
                                                let exists = updated.visualizer.saved_looks.iter().any(|look| look.name.eq_ignore_ascii_case(&name));
                                                if !exists && updated.visualizer.saved_looks.len() >= 12 {
                                                    status.set("Saved looks are full. Remove one before adding another.".to_string());
                                                } else {
                                                    let saved = updated.visualizer.snapshot(name.clone());
                                                    if let Some(existing) = updated.visualizer.saved_looks.iter_mut().find(|look| look.name.eq_ignore_ascii_case(&name)) {
                                                        *existing = saved;
                                                    } else {
                                                        updated.visualizer.saved_looks.push(saved);
                                                    }
                                                    match save_settings(updated.clone()) {
                                                        Ok(()) => { settings.set(updated); status.set(format!("Saved visualizer look: {name}.")); }
                                                        Err(error) => status.set(format!("Could not save visualizer look: {error:#}")),
                                                    }
                                                }
                                            }
                                        },
                                        "＋ Save look"
                                    }
                                }
                                if visualizer.saved_looks.is_empty() {
                                    p { class: "saved-looks-empty", "Your saved visualizer presets will appear here." }
                                } else {
                                    div { class: "saved-look-list",
                                        for look in visualizer.saved_looks.iter() {
                                            div { class: "saved-look-item",
                                                button {
                                                    class: "saved-look-load",
                                                    onclick: {
                                                        let look = look.clone();
                                                        move |_| {
                                                            let mut updated = settings.read().clone();
                                                            updated.visualizer.apply_look(&look);
                                                            match save_settings(updated.clone()) {
                                                                Ok(()) => { settings.set(updated); status.set(format!("Loaded visualizer look: {}.", look.name)); }
                                                                Err(error) => status.set(format!("Could not load visualizer look: {error:#}")),
                                                            }
                                                        }
                                                    },
                                                    "{look.name}"
                                                }
                                                button {
                                                    class: "saved-look-remove", aria_label: "Remove {look.name}",
                                                    onclick: {
                                                        let name = look.name.clone();
                                                        move |_| {
                                                            let mut updated = settings.read().clone();
                                                            updated.visualizer.saved_looks.retain(|saved| saved.name != name);
                                                            match save_settings(updated.clone()) {
                                                                Ok(()) => { settings.set(updated); status.set(format!("Removed saved look: {name}.")); }
                                                                Err(error) => status.set(format!("Could not remove saved look: {error:#}")),
                                                            }
                                                        }
                                                    },
                                                    "×"
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    p { class: "visualizer-footnote", "Animated preview only. Live audio analysis and headphone-delay processing are not connected to the output stream yet." }
                }
                div { class: "panel keyboard-visualizer",
                    div { class: "panel-heading",
                        div {
                            h2 { "Keyboard visualizer" }
                            p { "A privacy-safe overview of your keyboard and sound setup." }
                        }
                        span { class: if is_running() { "visualizer-status live" } else { "visualizer-status" },
                            "{visualizer_status(is_running(), command_sender.read().is_some() && !is_running())}"
                        }
                    }
                    div {
                        class: "keyboard-layout",
                        role: "img",
                        aria_label: "Decorative keyboard layout. No key identities, typed characters, or physical key activity are displayed.",
                        div { class: "keyboard-row",
                            for key in ["Esc", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "-", "=", "Backspace"] {
                                span { class: "keycap", "{key}" }
                            }
                        }
                        div { class: "keyboard-row offset-one",
                            for key in ["Tab", "Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P", "[", "]", "\\"] {
                                span { class: "keycap", "{key}" }
                            }
                        }
                        div { class: "keyboard-row offset-two",
                            for key in ["Caps", "A", "S", "D", "F", "G", "H", "J", "K", "L", ";", "'", "Enter"] {
                                span { class: "keycap", "{key}" }
                            }
                        }
                        div { class: "keyboard-row offset-three",
                            for key in ["Shift", "Z", "X", "C", "V", "B", "N", "M", ",", ".", "/", "Shift"] {
                                span { class: "keycap", "{key}" }
                            }
                        }
                        div { class: "keyboard-row offset-four",
                            for key in ["Ctrl", "Fn", "Alt", "Space", "Alt", "Menu", "Ctrl"] {
                                span { class: if key == "Space" { "keycap spacebar" } else { "keycap" }, if key == "Space" { "SPACE" } else { "{key}" } }
                            }
                        }
                    }
                    div { class: "visualizer-caption",
                        span { "SELECTED SOUND" }
                        strong { "{current.profile.sound_pack().name()}" }
                        span { "POSITION FEEDBACK DISABLED" }
                    }
                }
                div { class: "panel",
                    div { class: "panel-heading",
                        div {
                            h2 { "Switch profile" }
                            p { "Explore 18 synthesized sound profiles. Preview one, then make it yours." }
                        }
                        button {
                            class: "device-refresh-button",
                            onclick: move |_| favorites_only.set(!favorites_only()),
                            if favorites_only() { "Show all profiles" } else { "Favorites only" }
                        }
                    }
                    div { class: "selected-preview",
                        div { class: "selected-preview-copy",
                            span { class: "preview-kicker", "CURRENT SOUND" }
                            h3 { "{current.profile.sound_pack().name()}" }
                            p { "{current.profile.sound_pack().description()}" }
                            span { class: if is_running() { "preview-state live" } else { "preview-state" },
                                if is_running() { "ENGINE ACTIVE" } else { "READY TO PREVIEW" }
                            }
                        }
                        div { class: if current.profile == SwitchProfile::Silent { "waveform quiet" } else { "waveform" },
                            for (index, height) in [10, 18, 26, 14, 30, 20, 12, 24, 16, 28, 12, 20].into_iter().enumerate() {
                                span { class: "wave-bar", style: "height: {height}px; animation-delay: {index * 65}ms;" }
                            }
                        }
                    }
                    if favorites_only() && current.favorites.is_empty() {
                        div { class: "empty-favorites", "No favorite profiles yet. Use the star on a sound card to save one here." }
                    }
                    div { class: "profiles",
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::Linear) {
                            SoundCard { title: "Linear", description: "Smooth and soft", selected: current.profile == SwitchProfile::Linear, favorited: current.favorites.contains(&SwitchProfile::Linear), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::Linear, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::Linear, settings, status) }
                        }
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::Tactile) {
                            SoundCard { title: "Brown Switch", description: "Gentle tactile bump", selected: current.profile == SwitchProfile::Tactile, favorited: current.favorites.contains(&SwitchProfile::Tactile), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::Tactile, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::Tactile, settings, status) }
                        }
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::Clicky) {
                            SoundCard { title: "Blue Switch", description: "Sharp mechanical click", selected: current.profile == SwitchProfile::Clicky, favorited: current.favorites.contains(&SwitchProfile::Clicky), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::Clicky, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::Clicky, settings, status) }
                        }
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::Creamy) {
                            SoundCard { title: "Creamy", description: "Rounded, smooth keystrokes", selected: current.profile == SwitchProfile::Creamy, favorited: current.favorites.contains(&SwitchProfile::Creamy), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::Creamy, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::Creamy, settings, status) }
                        }
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::Thock) {
                            SoundCard { title: "Thock", description: "Deep, bass-heavy sound", selected: current.profile == SwitchProfile::Thock, favorited: current.favorites.contains(&SwitchProfile::Thock), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::Thock, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::Thock, settings, status) }
                        }
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::Typewriter) {
                            SoundCard { title: "Typewriter", description: "Retro, crisp typing", selected: current.profile == SwitchProfile::Typewriter, favorited: current.favorites.contains(&SwitchProfile::Typewriter), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::Typewriter, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::Typewriter, settings, status) }
                        }
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::TakTaTak) {
                            SoundCard { title: "Tak-Ta-Tak", description: "Three rapid, crisp mechanical taps", selected: current.profile == SwitchProfile::TakTaTak, favorited: current.favorites.contains(&SwitchProfile::TakTaTak), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::TakTaTak, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::TakTaTak, settings, status) }
                        }
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::Marble) {
                            SoundCard { title: "Marble", description: "Rounded, resonant marble-like taps", selected: current.profile == SwitchProfile::Marble, favorited: current.favorites.contains(&SwitchProfile::Marble), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::Marble, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::Marble, settings, status) }
                        }
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::Rain) {
                            SoundCard { title: "Rain", description: "Soft, fine-grained pattering", selected: current.profile == SwitchProfile::Rain, favorited: current.favorites.contains(&SwitchProfile::Rain), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::Rain, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::Rain, settings, status) }
                        }
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::Pop) {
                            SoundCard { title: "Pop", description: "Short, punchy pop with a warm body", selected: current.profile == SwitchProfile::Pop, favorited: current.favorites.contains(&SwitchProfile::Pop), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::Pop, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::Pop, settings, status) }
                        }
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::Foam) {
                            SoundCard { title: "Foam", description: "Quiet, heavily damped keystrokes", selected: current.profile == SwitchProfile::Foam, favorited: current.favorites.contains(&SwitchProfile::Foam), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::Foam, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::Foam, settings, status) }
                        }
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::Ceramic) {
                            SoundCard { title: "Ceramic", description: "Bright, delicate ceramic chime", selected: current.profile == SwitchProfile::Ceramic, favorited: current.favorites.contains(&SwitchProfile::Ceramic), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::Ceramic, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::Ceramic, settings, status) }
                        }
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::Resonant) {
                            SoundCard { title: "Resonant", description: "Layered harmonics with a warm ring", selected: current.profile == SwitchProfile::Resonant, favorited: current.favorites.contains(&SwitchProfile::Resonant), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::Resonant, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::Resonant, settings, status) }
                        }
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::Crisp) {
                            SoundCard { title: "Crisp", description: "Fast, bright and sharply defined", selected: current.profile == SwitchProfile::Crisp, favorited: current.favorites.contains(&SwitchProfile::Crisp), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::Crisp, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::Crisp, settings, status) }
                        }
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::Bubble) {
                            SoundCard { title: "Bubble", description: "A playful, rising bubbly tone", selected: current.profile == SwitchProfile::Bubble, favorited: current.favorites.contains(&SwitchProfile::Bubble), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::Bubble, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::Bubble, settings, status) }
                        }
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::Arcade) {
                            SoundCard { title: "Arcade", description: "Retro square-wave inspired clicks", selected: current.profile == SwitchProfile::Arcade, favorited: current.favorites.contains(&SwitchProfile::Arcade), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::Arcade, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::Arcade, settings, status) }
                        }
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::Spacebar) {
                            SoundCard { title: "Spacebar", description: "Deep, weighty spacebar thump", selected: current.profile == SwitchProfile::Spacebar, favorited: current.favorites.contains(&SwitchProfile::Spacebar), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::Spacebar, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::Spacebar, settings, status) }
                        }
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::Aurora) {
                            SoundCard { title: "Aurora", description: "Airy, shimmering glass-like tones", selected: current.profile == SwitchProfile::Aurora, favorited: current.favorites.contains(&SwitchProfile::Aurora), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::Aurora, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::Aurora, settings, status) }
                        }
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::Voltage) {
                            SoundCard { title: "Voltage", description: "Punchy electronic pulse with a sharp attack", selected: current.profile == SwitchProfile::Voltage, favorited: current.favorites.contains(&SwitchProfile::Voltage), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::Voltage, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::Voltage, settings, status) }
                        }
                        if !favorites_only() || current.favorites.contains(&SwitchProfile::Silent) {
                            SoundCard { title: "Silent", description: "No keyboard sound", selected: current.profile == SwitchProfile::Silent, favorited: current.favorites.contains(&SwitchProfile::Silent), motion: selection_motion(), onclick: move |_| select_profile(SwitchProfile::Silent, settings, command_sender, status, selection_transition, selection_motion), onfavorite: move |_| toggle_favorite(SwitchProfile::Silent, settings, status) }
                        }
                    }
                }
                div { class: "panel",
                    div { class: "panel-heading",
                        div {
                            h2 { "Sound level" }
                            p { "Set your preferred playback volume." }
                        }
                        strong { class: "volume-value", "{current.volume}%" }
                    }
                    input {
                        r#type: "range",
                        min: "0",
                        max: "{MAX_VOLUME}",
                        value: "{current.volume}",
                        aria_label: "Keyboard sound volume",
                        oninput: move |event| {
                            if let Ok(value) = event.value().parse::<u8>() {
                                let volume = value.min(MAX_VOLUME);
                                settings.write().volume = volume;
                                if let Some(sender) = command_sender.read().as_ref() {
                                    try_send_runtime_command(sender, RuntimeCommand::SetVolume(volume), status);
                                }
                            }
                        }
                    }
                    div { class: "range-labels",
                        span { "0%" }
                        span { "{MAX_VOLUME}%" }
                    }
                    label { class: "toggle-row",
                        input {
                            r#type: "checkbox",
                            checked: current.muted,
                            onchange: move |event| {
                                let muted = event.checked();
                                settings.write().muted = muted;
                                if let Some(sender) = command_sender.read().as_ref() {
                                    try_send_runtime_command(sender, RuntimeCommand::SetMuted(muted), status);
                                }
                            },
                        }
                        span { class: "toggle-copy",
                            strong { "Mute sounds" }
                            small { "Keep your preferences while sound is muted." }
                        }
                    }
                }
                div { class: "panel sound-designer",
                    div { class: "panel-heading",
                        div {
                            h2 { "Sound designer" }
                            p { "Shape the pitch and amplitude envelope for your selected sound." }
                        }
                        span { class: "designer-chip", "LOCAL PRESET" }
                    }
                    div { class: "designer-grid",
                        div { class: "designer-control",
                            label { "Pitch" }
                            strong { "{current_design.pitch_percent}%" }
                            input { r#type: "range", min: "50", max: "200", step: "1",
                                value: "{current_design.pitch_percent}",
                                value: "{current.sound_design.pitch_percent}",
                                aria_label: "Sound pitch",
                                oninput: move |event| if let Ok(value) = event.value().parse::<u16>() {
                                    { let mut current = settings.write(); let profile = current.profile; let mut design = sound_design_for(&current, profile); design.pitch_percent = value.clamp(50, 200); set_profile_sound_design(&mut current, profile, design); }
                                }
                            }
                            small { "50% – 200% · lower is deeper" }
                        }
                        div { class: "designer-control",
                            label { "Attack" }
                            strong { "{current_design.attack_ms} ms" }
                            input { r#type: "range", min: "0", max: "100", step: "1",
                                value: "{current_design.attack_ms}",
                                value: "{current.sound_design.attack_ms}",
                                aria_label: "Sound attack duration",
                                oninput: move |event| if let Ok(value) = event.value().parse::<u16>() {
                                    { let mut current = settings.write(); let profile = current.profile; let mut design = sound_design_for(&current, profile); design.attack_ms = value.min(100); set_profile_sound_design(&mut current, profile, design); }
                                }
                            }
                            small { "0 – 100 ms · time to reach peak" }
                        }
                        div { class: "designer-control",
                            label { "Decay" }
                            strong { "{current_design.decay_ms} ms" }
                            input { r#type: "range", min: "0", max: "100", step: "1",
                                value: "{current_design.decay_ms}",
                                value: "{current.sound_design.decay_ms}",
                                aria_label: "Sound decay duration",
                                oninput: move |event| if let Ok(value) = event.value().parse::<u16>() {
                                    { let mut current = settings.write(); let profile = current.profile; let mut design = sound_design_for(&current, profile); design.decay_ms = value.min(100); set_profile_sound_design(&mut current, profile, design); }
                                }
                            }
                            small { "0 – 100 ms · fall to sustain level" }
                        }
                        div { class: "designer-control",
                            label { "Sustain" }
                            strong { "{current_design.sustain_percent}%" }
                            input { r#type: "range", min: "0", max: "100", step: "1",
                                value: "{current_design.sustain_percent}",
                                value: "{current.sound_design.sustain_percent}",
                                aria_label: "Sound sustain level",
                                oninput: move |event| if let Ok(value) = event.value().parse::<u8>() {
                                    { let mut current = settings.write(); let profile = current.profile; let mut design = sound_design_for(&current, profile); design.sustain_percent = value.min(100); set_profile_sound_design(&mut current, profile, design); }
                                }
                            }
                            small { "0 – 100% · held amplitude" }
                        }
                        div { class: "designer-control",
                            label { "Release" }
                            strong { "{current_design.release_ms} ms" }
                            input { r#type: "range", min: "0", max: "100", step: "1",
                                value: "{current_design.release_ms}",
                                value: "{current.sound_design.release_ms}",
                                aria_label: "Sound release duration",
                                oninput: move |event| if let Ok(value) = event.value().parse::<u16>() {
                                    { let mut current = settings.write(); let profile = current.profile; let mut design = sound_design_for(&current, profile); design.release_ms = value.min(100); set_profile_sound_design(&mut current, profile, design); }
                                }
                            }
                            small { "0 – 100 ms · fade-out duration" }
                        }
                    }
                    div { class: "designer-actions",
                        button {
                            class: "control-button",
                            onclick: move |_| {
                                let selected = settings.read().clone();
                                match patingog_runtime::preview_sound_on_device_with_design(
                                    selected.profile.audio_profile(),
                                    selected.volume,
                                    selected.output_device.as_deref(),
                                    sound_design_for(&selected, selected.profile).into(),
                                ) {
                                    Ok(()) => status.set("Designed sound preview played.".to_string()),
                                    Err(error) => status.set(format!("Could not preview sound design: {error:#}")),
                                }
                            },
                            "Preview design"
                        }
                        button {
                            class: "pack-action-button",
                            aria_label: "Reset sound design controls to their default values",
                            onclick: move |_| {
                                let updated = {
                                    let mut current = settings.write();
                                    let profile = current.profile;
                                    reset_sound_design(&mut current, profile);
                                    current.clone()
                                };
                                match save_settings(updated) {
                                    Ok(()) => status.set("Sound design reset to defaults and saved.".to_string()),
                                    Err(error) => status.set(format!("Sound design reset, but could not save preferences: {error:#}")),
                                }
                            },
                            "Reset design"
                        }
                        div { class: "pack-import-row",
                            input {
                                r#type: "text",
                                class: "pack-path-input",
                                aria_label: "Sound design preset JSON file path",
                                placeholder: "Absolute path to a sound-design.json preset",
                                value: "{import_design_path}",
                                oninput: move |event| import_design_path.set(event.value()),
                            }
                            button {
                                class: "device-refresh-button",
                                onclick: move |_| {
                                    let result = import_sound_design_preset(Path::new(&import_design_path.read().clone()));
                                    match result {
                                        Ok(preset) => {
                                            let mut updated = settings.read().clone();
                                            set_profile_sound_design(&mut updated, preset.profile, preset.design);
                                            match save_settings(updated.clone()) {
                                                Ok(()) => {
                                                    settings.set(updated);
                                                    status.set(format!("Imported sound design for {}.", preset.profile.sound_pack().name()));
                                                }
                                                Err(error) => status.set(format!("Preset validated but preferences could not be saved: {error:#}")),
                                            }
                                        }
                                        Err(error) => status.set(format!("Could not import sound design preset: {error:#}")),
                                    }
                                },
                                "Import preset"
                            }
                        }
                        div { class: "pack-export-row",
                            input {
                                r#type: "text",
                                class: "pack-path-input",
                                aria_label: "Sound design preset export destination",
                                placeholder: "Absolute new-file path for preset export",
                                value: "{export_design_path}",
                                oninput: move |event| export_design_path.set(event.value()),
                            }
                            button {
                                class: "device-refresh-button",
                                onclick: move |_| {
                                    let selected = settings.read().clone();
                                    let profile = selected.profile;
                                    match export_sound_design_preset(
                                        Path::new(&export_design_path.read().clone()),
                                        profile,
                                        sound_design_for(&selected, profile),
                                    ) {
                                        Ok(()) => status.set(format!("Exported sound design preset for {}.", profile.sound_pack().name())),
                                        Err(error) => status.set(format!("Could not export sound design preset: {error:#}")),
                                    }
                                },
                                "Export preset"
                            }
                        }
                        p { class: "designer-note", "Presets contain only one profile's pitch and ADSR values. Import validates the version and ranges before saving. Export never overwrites an existing file. Stop and restart monitoring to apply edits made during an active session." }
                    }
                }
                div { class: "panel",
                    div { class: "panel-heading",
                        div {
                            h2 { "Custom sound packs" }
                            p { "Import, preview, export, and remove local synthesis presets." }
                        }
                        span { class: "diagnostic-state", "{packs.len()} INSTALLED" }
                    }
                    div { class: "pack-import-row",
                        input {
                            r#type: "text",
                            class: "pack-path-input",
                            placeholder: "Absolute path to a .json manifest",
                            aria_label: "Custom sound pack manifest file path",
                            value: "{import_manifest_path}",
                            oninput: move |event| import_manifest_path.set(event.value()),
                        }
                        button {
                            class: "device-refresh-button",
                            onclick: move |_| import_custom_pack(import_manifest_path.read().clone(), custom_packs, status),
                            "Import manifest"
                        }
                    }
                    p { class: "pack-help", "Manifests are validated before import. Existing pack IDs are never overwritten. Use an absolute file path." }
                    if packs.is_empty() {
                        div { class: "empty-favorites", "No custom packs installed. Import a version 1 JSON manifest to get started." }
                    } else {
                        div { class: "custom-pack-list",
                            for pack in packs {
                                CustomPackCard {
                                    pack: pack,
                                    onselect: move |profile| {
                                        select_profile(profile, settings, command_sender, status, selection_transition, selection_motion);
                                    },
                                    onexport: move |id| {
                                        export_custom_pack(id, export_manifest_path.read().clone(), status);
                                    },
                                    onremove: move |id| {
                                        remove_custom_pack(id, custom_packs, status);
                                    },
                                }
                            }
                        }
                    }
                    div { class: "pack-export-row",
                        input {
                            r#type: "text",
                            class: "pack-path-input",
                            placeholder: "Absolute destination path for export",
                            aria_label: "Custom sound pack export destination path",
                            value: "{export_manifest_path}",
                            oninput: move |event| export_manifest_path.set(event.value()),
                        }
                    }
                    div { class: "pack-archive-section",
                        div { class: "panel-heading",
                            div {
                                h3 { "Licensed audio archives" }
                                p { "Import and manage validated version 2 ZIP packs." }
                            }
                            span { class: "diagnostic-state", "{archives.len()} ARCHIVES" }
                        }
                        div { class: "pack-import-row",
                            input {
                                r#type: "text",
                                class: "pack-path-input",
                                placeholder: "Absolute path to a .zip archive",
                                aria_label: "Sound-pack ZIP archive file path",
                                value: "{import_archive_path}",
                                oninput: move |event| import_archive_path.set(event.value()),
                            }
                            button {
                                class: "device-refresh-button",
                                onclick: move |_| import_sound_pack_archive(import_archive_path.read().clone(), archive_packs, status),
                                "Import ZIP"
                            }
                        }
                        p { class: "pack-help", "ZIP files are validated in memory. Only declared PCM16 WAV assets are accepted; existing pack IDs are never overwritten. No archive paths are extracted." }
                        if archives.is_empty() {
                            div { class: "empty-favorites", "No licensed audio archives installed." }
                        } else {
                            div { class: "custom-pack-list",
                                for archive in archives {
                                    SoundPackArchiveCard {
                                        archive: archive,
                                        onpreview: move |id| {
                                            preview_sound_pack_archive(id, archive_packs, settings, status);
                                        },
                                        onkeyboard: move |id| {
                                            start_keyboard_with_archive(id, archive_packs, settings.read().clone(), privacy_acknowledged(), InputRuntimeSignals {
                                                command_sender,
                                                status_receiver,
                                                status_sender,
                                                keyboard_stop_sender,
                                                mouse_stop_sender,
                                            }, status);
                                        },
                                        onmouse: move |id| {
                                            start_mouse_with_archive(id, archive_packs, settings.read().clone(), mouse_privacy_acknowledged(), InputRuntimeSignals {
                                                command_sender,
                                                status_receiver,
                                                status_sender,
                                                keyboard_stop_sender,
                                                mouse_stop_sender,
                                            }, status);
                                        },
                                        onexport: move |id| {
                                            export_sound_pack_archive(id, export_archive_path.read().clone(), status);
                                        },
                                        onremove: move |id| {
                                            remove_sound_pack_archive(id, archive_packs, status);
                                        },
                                    }
                                }
                            }
                        }
                        div { class: "pack-export-row",
                            input {
                                r#type: "text",
                                class: "pack-path-input",
                                placeholder: "Absolute destination path for ZIP export",
                                aria_label: "Sound-pack ZIP export destination path",
                                value: "{export_archive_path}",
                                oninput: move |event| export_archive_path.set(event.value()),
                            }
                        }
                    }
                }
                div { class: "panel",
                    div { class: "panel-heading",
                        div {
                            h2 { "Audio output" }
                            p { "Choose where PATINGOG plays keyboard and mouse click sounds." }
                        }
                        button {
                            class: "device-refresh-button",
                            onclick: move |_| match output_devices() {
                                Ok(devices) => {
                                    let missing = selected_output_device
                                        .as_ref()
                                        .is_some_and(|selected| !devices.contains(selected));
                                    available_devices.set(devices);
                                    status.set(if missing {
                                        "Selected audio device is unavailable. Reconnect it or choose System default, then save preferences and restart sounds.".to_string()
                                    } else {
                                        "Audio devices refreshed.".to_string()
                                    });
                                }
                                Err(error) => status.set(format!("Audio devices could not be refreshed: {error:#}")),
                            },
                            "Refresh devices"
                        }
                    }
                    select {
                        class: "device-select",
                        aria_label: "Audio output device",
                        value: current.output_device.as_deref().unwrap_or(""),
                        onchange: move |event| {
                            let value = event.value();
                            settings.write().output_device = if value.is_empty() { None } else { Some(value) };
                            status.set("Audio output selection updated. Save preferences and restart sounds to apply it.".to_string());
                        },
                        option { value: "", "System default" }
                        if selected_device_missing {
                            if let Some(device) = current.output_device.as_ref() {
                                option { value: "{device}", disabled: true, "Unavailable: {device}" }
                            }
                        }
                        for device in devices {
                            option { value: "{device}", "{device}" }
                        }
                    }
                }
                div { class: "panel",
                    div { class: "panel-heading",
                        div {
                            h2 { "Audio diagnostics" }
                            p { "Check the output engine and selected device." }
                        }
                        span { class: "diagnostic-state", "{engine_state}" }
                    }
                    div { class: "diagnostic-grid",
                        div { class: "diagnostic-item",
                            span { "ENGINE STATE" }
                            strong { "{engine_state}" }
                        }
                        div { class: "diagnostic-item",
                            span { "SELECTED OUTPUT" }
                            strong { "{current.output_device.as_deref().unwrap_or(\"System default\")}" }
                        }
                        div { class: "diagnostic-item",
                            span { "DEVICE STATUS" }
                            strong { "{device_state}" }
                        }
                        div { class: "diagnostic-item diagnostic-detail",
                            span { "LATEST AUDIO EVENT" }
                            p { "{diagnostic}" }
                        }
                    }
                    div { class: "diagnostic-actions",
                        button {
                            class: "device-refresh-button",
                            onclick: move |_| match output_devices() {
                                Ok(devices) => {
                                    available_devices.set(devices);
                                    status.set("Audio diagnostics refreshed.".to_string());
                                }
                                Err(error) => {
                                    let message = format!("Audio diagnostics could not refresh devices: {error:#}");
                                    audio_diagnostic.set(message.clone());
                                    status.set(message);
                                }
                            },
                            "Refresh device status"
                        }
                        if engine_state == "Failed" {
                            button {
                                class: "control-button",
                                onclick: move |_| {
                                    audio_diagnostic.set("Starting audio output...".to_string());
                                    start_keyboard_input(settings.read().clone(), None, privacy_acknowledged(), InputRuntimeSignals {
                                                command_sender,
                                                status_receiver,
                                                status_sender,
                                                keyboard_stop_sender,
                                                mouse_stop_sender,
                                            }, status);
                                },
                                "Retry session"
                            }
                        }
                    }
                }
                div { class: "notice",
                    strong { "Before you enable keyboard sounds" }
                    p { "PATINGOG needs operating-system-level keyboard event access so it can react to key presses and releases. This is used only to trigger sounds. The app's input adapters forward press/release actions and do not read characters, key identities, scan codes, or typed text. Input events are not saved or sent over the network." }
                    p { "{permission_guidance()}" }
                    p { "Keyboard monitoring remains off until you confirm here and choose Start. Mouse monitoring has a separate control below." }
                    button {
                        class: "device-refresh-button",
                        disabled: keyboard_stop_sender.read().is_some(),
                        onclick: move |_| {
                            let acknowledged = !privacy_acknowledged();
                            privacy_acknowledged.set(acknowledged);
                            status.set(if acknowledged {
                                "Keyboard privacy notice acknowledged. Monitoring is still stopped until you press Start.".to_string()
                            } else {
                                "Keyboard privacy confirmation cleared.".to_string()
                            });
                        },
                        if privacy_acknowledged() { "Keyboard privacy notice acknowledged" } else { "I understand — allow keyboard monitoring" }
                    }
                }
                div { class: "notice",
                    strong { "Optional mouse click sounds" }
                    p { "Mouse monitoring is separate from keyboard monitoring and is disabled by default. PATINGOG recognizes only primary and secondary button press/release actions. It does not read pointer coordinates, movement, scrolling, middle/extra buttons, window information, or native event payloads." }
                    p { "On macOS, enable PATINGOG under System Settings > Privacy & Security > Input Monitoring when prompted. On Windows, run in a normal interactive desktop session. On Linux, grant your user access to the relevant evdev input devices; PATINGOG never elevates permissions." }
                    button {
                        class: "device-refresh-button",
                        disabled: mouse_stop_sender.read().is_some(),
                        onclick: move |_| {
                            let acknowledged = !mouse_privacy_acknowledged();
                            mouse_privacy_acknowledged.set(acknowledged);
                            status.set(if acknowledged {
                                "Mouse privacy notice acknowledged. Click monitoring is still stopped until you press Start.".to_string()
                            } else {
                                "Mouse privacy confirmation cleared.".to_string()
                            });
                        },
                        if mouse_privacy_acknowledged() { "Mouse privacy notice acknowledged" } else { "I understand — allow mouse click monitoring" }
                    }
                    div { class: "runtime-controls",
                        if mouse_stop_sender.read().is_some() {
                            button {
                                class: "control-button stop",
                                onclick: move |_| stop_mouse_input(mouse_stop_sender, status),
                                "Stop mouse click sounds"
                            }
                        } else {
                            button {
                                class: "control-button",
                                disabled: !mouse_privacy_acknowledged(),
                                onclick: move |_| start_mouse_input(settings.read().clone(), None, mouse_privacy_acknowledged(), InputRuntimeSignals {
                                                command_sender,
                                                status_receiver,
                                                status_sender,
                                                keyboard_stop_sender,
                                                mouse_stop_sender,
                                            }, status),
                                "Start mouse click sounds"
                            }
                        }
                    }
                }
                div { class: "runtime-controls",
                    if command_sender.read().is_some() {
                        button {
                            class: "control-button",
                            onclick: move |_| {
                                if let Some(sender) = command_sender.read().as_ref() {
                                    try_send_runtime_command(sender, RuntimeCommand::TestSound, status);
                                }
                            },
                            "Test sound"
                        }
                    }
                    if keyboard_stop_sender.read().is_some() {
                        button {
                            class: "control-button stop",
                            onclick: move |_| stop_keyboard_input(keyboard_stop_sender, status),
                            "Stop keyboard sounds"
                        }
                    } else {
                        button {
                            class: "control-button",
                            disabled: !privacy_acknowledged(),
                            onclick: move |_| start_keyboard_input(settings.read().clone(), None, privacy_acknowledged(), InputRuntimeSignals {
                                                command_sender,
                                                status_receiver,
                                                status_sender,
                                                keyboard_stop_sender,
                                                mouse_stop_sender,
                                            }, status),
                            "Start keyboard sounds"
                        }
                    }
                }
                footer {
                    p { class: "status", role: "status", aria_live: "polite", "{status()}" }
                    button {
                        class: "save-button",
                        onclick: move |_| match save_settings(settings.read().clone()) {
                            Ok(()) => status.set("Preferences saved on this device.".to_string()),
                            Err(error) => status.set(format!("Could not save preferences: {error:#}")),
                        },
                        "Save preferences"
                    }
                    span { class: "creator-credit", "Created by: Rjay Solamo" }
                }
            }
        }
    }
}

fn custom_packs_directory() -> Result<PathBuf> {
    let directories = ProjectDirs::from("org", "Patingog", "Patingog")
        .context("could not determine the PATINGOG configuration directory")?;
    Ok(directories.config_dir().join("sound-packs"))
}

fn load_archive_packs() -> Result<Vec<ImportedSoundPackArchive>> {
    CustomSoundPackStore::open(custom_packs_directory()?)?.list_archives()
}

fn load_archive_sample_override(
    archive: &ImportedSoundPackArchive,
) -> Result<ProfileSampleOverride> {
    let manifest = archive.manifest();
    let (down_metadata, up_metadata) = manifest.sample_pair()?;
    let down_asset = archive
        .assets()
        .iter()
        .find(|asset| asset.path() == down_metadata.path())
        .context("sound-pack press WAV bytes are missing")?;
    let up_asset = archive
        .assets()
        .iter()
        .find(|asset| asset.path() == up_metadata.path())
        .context("sound-pack release WAV bytes are missing")?;

    down_metadata.validate_wav_bytes(down_asset.bytes())?;
    up_metadata.validate_wav_bytes(up_asset.bytes())?;
    let down = decode_wav(down_asset.bytes()).context("could not decode sound-pack press WAV")?;
    let up = decode_wav(up_asset.bytes()).context("could not decode sound-pack release WAV")?;
    let profile = manifest.audio_profile()?;
    Ok(ProfileSampleOverride::new(profile, down, up))
}

fn preview_sound_pack_archive(
    id: String,
    archives: Signal<Vec<ImportedSoundPackArchive>>,
    settings: Signal<Settings>,
    mut status: Signal<String>,
) {
    let result = (|| -> Result<()> {
        let archive = archives
            .read()
            .iter()
            .find(|archive| archive.manifest().id() == id)
            .cloned()
            .context("sound-pack archive is not installed")?;
        let sample_override = load_archive_sample_override(&archive)?;
        let profile = archive.manifest().audio_profile()?;
        let selected = settings.read().clone();
        patingog_runtime::preview_sound_on_device_with_profile_sample(
            profile,
            selected.volume,
            selected.output_device.as_deref(),
            sound_design_for(&selected, switch_profile_from_audio(profile)).into(),
            sample_override,
        )
        .context("sound-pack preview failed")?;
        Ok(())
    })();
    match result {
        Ok(()) => status.set(format!("Previewed licensed sound pack: {id}.")),
        Err(error) => status.set(format!("Could not preview sound pack: {error:#}")),
    }
}

fn start_keyboard_with_archive(
    id: String,
    archives: Signal<Vec<ImportedSoundPackArchive>>,
    selected: Settings,
    acknowledged: bool,
    signals: InputRuntimeSignals,
    mut status: Signal<String>,
) {
    let result = (|| -> Result<ProfileSampleOverride> {
        let archive = archives
            .read()
            .iter()
            .find(|archive| archive.manifest().id() == id)
            .cloned()
            .context("sound-pack archive is not installed")?;
        load_archive_sample_override(&archive)
    })();
    match result {
        Ok(sample_override) => start_keyboard_input(
            selected,
            Some(sample_override),
            acknowledged,
            signals,
            status,
        ),
        Err(error) => status.set(format!("Could not use sound pack: {error:#}")),
    }
}

fn start_mouse_with_archive(
    id: String,
    archives: Signal<Vec<ImportedSoundPackArchive>>,
    selected: Settings,
    acknowledged: bool,
    signals: InputRuntimeSignals,
    mut status: Signal<String>,
) {
    let result = (|| -> Result<ProfileSampleOverride> {
        let archive = archives
            .read()
            .iter()
            .find(|archive| archive.manifest().id() == id)
            .cloned()
            .context("sound-pack archive is not installed")?;
        load_archive_sample_override(&archive)
    })();
    match result {
        Ok(sample_override) => start_mouse_input(
            selected,
            Some(sample_override),
            acknowledged,
            signals,
            status,
        ),
        Err(error) => status.set(format!("Could not use sound pack: {error:#}")),
    }
}

fn import_sound_pack_archive(
    source: String,
    mut archives: Signal<Vec<ImportedSoundPackArchive>>,
    mut status: Signal<String>,
) {
    let result = (|| -> Result<ImportedSoundPackArchive> {
        ensure!(!source.trim().is_empty(), "choose a ZIP archive path first");
        let source_path = Path::new(&source);
        ensure!(
            source_path.is_absolute(),
            "archive source path must be absolute"
        );
        CustomSoundPackStore::open(custom_packs_directory()?)?.import_archive_from(source_path)
    })();

    match result {
        Ok(archive) => match load_archive_packs() {
            Ok(updated) => {
                archives.set(updated);
                status.set(format!(
                    "Imported licensed sound-pack archive: {}.",
                    archive.manifest().name()
                ));
            }
            Err(error) => status.set(format!(
                "Archive imported but the library could not refresh: {error:#}"
            )),
        },
        Err(error) => status.set(format!("Could not import sound-pack archive: {error:#}")),
    }
}

fn export_sound_pack_archive(id: String, destination: String, mut status: Signal<String>) {
    let result = (|| -> Result<()> {
        ensure!(
            !destination.trim().is_empty(),
            "choose a ZIP export path first"
        );
        let destination_path = Path::new(&destination);
        ensure!(
            destination_path.is_absolute(),
            "export destination path must be absolute"
        );
        CustomSoundPackStore::open(custom_packs_directory()?)?
            .export_archive_to(&id, destination_path)
    })();

    match result {
        Ok(()) => status.set(format!("Exported licensed sound-pack archive: {id}.")),
        Err(error) => status.set(format!("Could not export sound-pack archive: {error:#}")),
    }
}

fn remove_sound_pack_archive(
    id: String,
    mut archives: Signal<Vec<ImportedSoundPackArchive>>,
    mut status: Signal<String>,
) {
    let result = custom_packs_directory()
        .and_then(CustomSoundPackStore::open)
        .and_then(|store| store.remove_archive(&id));

    match result {
        Ok(()) => match load_archive_packs() {
            Ok(updated) => {
                archives.set(updated);
                status.set(format!("Removed licensed sound-pack archive: {id}."));
            }
            Err(error) => status.set(format!(
                "Archive removed but the library could not refresh: {error:#}"
            )),
        },
        Err(error) => status.set(format!("Could not remove sound-pack archive: {error:#}")),
    }
}

fn load_custom_packs() -> Result<Vec<CustomSoundPack>> {
    CustomSoundPackStore::open(custom_packs_directory()?)?.list()
}

fn import_custom_pack(
    source: String,
    mut packs: Signal<Vec<CustomSoundPack>>,
    mut status: Signal<String>,
) {
    let result = (|| -> Result<CustomSoundPack> {
        ensure!(
            !source.trim().is_empty(),
            "choose a manifest file path first"
        );
        let source_path = Path::new(&source);
        ensure!(
            source_path.is_absolute(),
            "manifest source path must be absolute"
        );
        CustomSoundPackStore::open(custom_packs_directory()?)?.import_from(source_path)
    })();

    match result {
        Ok(pack) => match load_custom_packs() {
            Ok(updated) => {
                packs.set(updated);
                status.set(format!("Imported custom sound pack: {}.", pack.name()));
            }
            Err(error) => status.set(format!(
                "Pack imported but the library could not refresh: {error:#}"
            )),
        },
        Err(error) => status.set(format!("Could not import custom sound pack: {error:#}")),
    }
}

fn export_custom_pack(id: String, destination: String, mut status: Signal<String>) {
    let result = (|| -> Result<()> {
        ensure!(
            !destination.trim().is_empty(),
            "choose an export destination path first"
        );
        let destination_path = Path::new(&destination);
        ensure!(
            destination_path.is_absolute(),
            "export destination path must be absolute"
        );
        CustomSoundPackStore::open(custom_packs_directory()?)?.export_to(&id, destination_path)
    })();

    match result {
        Ok(()) => status.set(format!("Exported custom sound pack: {id}.")),
        Err(error) => status.set(format!("Could not export custom sound pack: {error:#}")),
    }
}

fn remove_custom_pack(
    id: String,
    mut packs: Signal<Vec<CustomSoundPack>>,
    mut status: Signal<String>,
) {
    let result = custom_packs_directory()
        .and_then(CustomSoundPackStore::open)
        .and_then(|store| store.remove(&id));

    match result {
        Ok(()) => match load_custom_packs() {
            Ok(updated) => {
                packs.set(updated);
                status.set(format!("Removed custom sound pack: {id}."));
            }
            Err(error) => status.set(format!(
                "Pack removed but the library could not refresh: {error:#}"
            )),
        },
        Err(error) => status.set(format!("Could not remove custom sound pack: {error:#}")),
    }
}

fn switch_profile_from_audio(profile: AudioProfile) -> SwitchProfile {
    match profile {
        AudioProfile::Linear => SwitchProfile::Linear,
        AudioProfile::Tactile => SwitchProfile::Tactile,
        AudioProfile::Clicky => SwitchProfile::Clicky,
        AudioProfile::Creamy => SwitchProfile::Creamy,
        AudioProfile::Thock => SwitchProfile::Thock,
        AudioProfile::Typewriter => SwitchProfile::Typewriter,
        AudioProfile::TakTaTak => SwitchProfile::TakTaTak,
        AudioProfile::Marble => SwitchProfile::Marble,
        AudioProfile::Rain => SwitchProfile::Rain,
        AudioProfile::Pop => SwitchProfile::Pop,
        AudioProfile::Foam => SwitchProfile::Foam,
        AudioProfile::Ceramic => SwitchProfile::Ceramic,
        AudioProfile::Resonant => SwitchProfile::Resonant,
        AudioProfile::Crisp => SwitchProfile::Crisp,
        AudioProfile::Bubble => SwitchProfile::Bubble,
        AudioProfile::Arcade => SwitchProfile::Arcade,
        AudioProfile::Spacebar => SwitchProfile::Spacebar,
        AudioProfile::Aurora => SwitchProfile::Aurora,
        AudioProfile::Voltage => SwitchProfile::Voltage,
        AudioProfile::Silent => SwitchProfile::Silent,
    }
}

#[component]
fn SoundPackArchiveCard(
    archive: ImportedSoundPackArchive,
    onpreview: EventHandler<String>,
    onkeyboard: EventHandler<String>,
    onmouse: EventHandler<String>,
    onexport: EventHandler<String>,
    onremove: EventHandler<String>,
) -> Element {
    let id = archive.manifest().id().to_owned();
    let name = archive.manifest().name().to_owned();
    let description = archive.manifest().description().to_owned();
    let asset_count = archive.assets().len();
    let profile = archive.manifest().audio_profile();
    let profile_label = profile
        .map(|profile| profile.as_str())
        .unwrap_or("unsupported");
    let playable = archive.manifest().sample_pair().is_ok();
    rsx! {
        div { class: "custom-pack-item",
            div { class: "custom-pack-copy",
                strong { "{name}" }
                small { "{description}" }
                span { class: "pack-profile-label", "V2 AUDIO · {asset_count} WAV ASSETS · {profile_label}" }
                if !playable {
                    small { "Add assets/{id}-down.wav and assets/{id}-up.wav to enable playback." }
                }
            }
            div { class: "custom-pack-actions",
                button {
                    class: "pack-action-button",
                    disabled: !playable,
                    onclick: {
                        let id = id.clone();
                        move |_| onpreview.call(id.clone())
                    },
                    "Preview"
                }
                button {
                    class: "pack-action-button",
                    disabled: !playable,
                    onclick: {
                        let id = id.clone();
                        move |_| onkeyboard.call(id.clone())
                    },
                    "Use with keyboard"
                }
                button {
                    class: "pack-action-button",
                    disabled: !playable,
                    onclick: {
                        let id = id.clone();
                        move |_| onmouse.call(id.clone())
                    },
                    "Use with mouse"
                }
                button {
                    class: "pack-action-button",
                    onclick: {
                        let id = id.clone();
                        move |_| onexport.call(id.clone())
                    },
                    "Export ZIP"
                }
                button {
                    class: "pack-action-button danger",
                    onclick: {
                        let id = id.clone();
                        move |_| onremove.call(id.clone())
                    },
                    "Remove"
                }
            }
        }
    }
}

#[component]
fn CustomPackCard(
    pack: CustomSoundPack,
    onselect: EventHandler<SwitchProfile>,
    onexport: EventHandler<String>,
    onremove: EventHandler<String>,
) -> Element {
    let id = pack.id().to_string();
    let profile = pack.audio_profile().ok().map(switch_profile_from_audio);
    let profile_label = pack
        .audio_profile()
        .map(|profile| profile.as_str())
        .unwrap_or("unsupported");
    rsx! {
        div { class: "custom-pack-item",
            div { class: "custom-pack-copy",
                strong { "{pack.name()}" }
                small { "{pack.description()}" }
                span { class: "pack-profile-label", "PROFILE · {profile_label}" }
            }
            div { class: "custom-pack-actions",
                button {
                    class: "pack-action-button",
                    disabled: profile.is_none(),
                    onclick: move |_| {
                        if let Some(profile) = profile {
                            onselect.call(profile);
                        }
                    },
                    "Use & preview"
                }
                button {
                    class: "pack-action-button",
                    onclick: {
                        let id = id.clone();
                        move |_| onexport.call(id.clone())
                    },
                    "Export"
                }
                button {
                    class: "pack-action-button danger",
                    onclick: {
                        let id = id.clone();
                        move |_| onremove.call(id.clone())
                    },
                    "Remove"
                }
            }
        }
    }
}

#[component]
fn VisualizerArt(kind: VisualizerKind, palette: VisualizerPalette) -> Element {
    let class_name = format!(
        "viz-art viz-{} palette-{}",
        kind.class_name(),
        palette.class_name()
    );
    match kind {
        VisualizerKind::Bars => rsx! { div { class: "{class_name}",
            for (index, height) in [28,42,58,76,91,100,94,82,60,48,55,73,88,96,78,66,74,83,70,58,44,32].into_iter().enumerate() {
                span { style: "--bar:{height}%; --i:{index};" }
            }
        } },
        VisualizerKind::Wave => rsx! { div { class: "{class_name}",
            span { style: "--tilt:-5deg;" } span { style: "--tilt:4deg;" } span { style: "--tilt:-2deg;" }
        } },
        VisualizerKind::Circle => rsx! { div { class: "{class_name}",
            for index in 0..40 { span { style: "transform:rotate({index as f64 * 9.0}deg) translateY(-27px);" } }
        } },
        VisualizerKind::Particles => rsx! { div { class: "{class_name}",
            for index in 0..34 { span { style: "left:{(index*37+9)%96}%; top:{(index*53+11)%88}%; --dot:{2+index%4}px; animation-delay:-{index*43}ms;" } }
        } },
        VisualizerKind::Ring => rsx! { div { class: "{class_name}" } },
        VisualizerKind::Stars => rsx! { div { class: "{class_name}",
            for index in 0..18 { span { style: "--angle:{index as f64*20.0}deg; animation-delay:-{index*55}ms;" } }
        } },
        VisualizerKind::Liquid => rsx! { div { class: "{class_name}" } },
    }
}

fn select_profile(
    profile: SwitchProfile,
    mut settings: Signal<Settings>,
    command_sender: Signal<Option<SyncSender<RuntimeCommand>>>,
    mut status: Signal<String>,
    mut selection_transition: Signal<Option<(StyleTransition<f64>, Instant)>>,
    mut selection_motion: Signal<f64>,
) {
    settings.write().profile = profile;
    if let Some(sender) = command_sender.read().as_ref() {
        try_send_runtime_command(
            sender,
            RuntimeCommand::SetProfile(profile.audio_profile()),
            status,
        );
    }
    let mut transition =
        StyleTransition::new(0.0_f64, 1.0, TransitionSpec::new(520.0, Ease::InOutCubic));
    transition.play(0.0);
    selection_motion.set(0.0);
    selection_transition.set(Some((transition, Instant::now())));
    let selected = settings.read().clone();
    match patingog_runtime::preview_sound_on_device_with_design(
        profile.audio_profile(),
        selected.volume,
        selected.output_device.as_deref(),
        sound_design_for(&selected, selected.profile).into(),
    ) {
        Ok(()) => status.set(format!("Previewing {} sound.", profile.sound_pack().name())),
        Err(error) => status.set(format!("Could not preview sound: {error:#}")),
    }
}

#[component]
fn SoundCard(
    title: &'static str,
    description: &'static str,
    selected: bool,
    favorited: bool,
    motion: f64,
    onclick: EventHandler<MouseEvent>,
    onfavorite: EventHandler<MouseEvent>,
) -> Element {
    let style = if selected {
        format!(
            "transform: perspective(900px) rotateY({:.2}deg) translateY({:.2}px) scale({:.4});",
            (1.0 - motion) * 180.0,
            (1.0 - motion) * 7.0,
            0.96 + motion * 0.04,
        )
    } else {
        String::new()
    };
    rsx! {
        div { class: "profile-card-wrap",
            button {
                class: if selected { "profile-card selected" } else { "profile-card" },
                aria_pressed: selected,
                style: "{style}",
                onclick: move |event| onclick.call(event),
                span { class: "profile-visual",
                    span {}
                    span {}
                    span {}
                    span {}
                    span {}
                }
                strong { "{title}" }
                small { "{description}" }
                span { class: "selected-label", if selected { "SELECTED · PREVIEW" } else { "CLICK TO PREVIEW" } }
            }
            button {
                class: if favorited { "favorite-button active" } else { "favorite-button" },
                aria_label: if favorited { "Remove {title} from favorites" } else { "Add {title} to favorites" },
                aria_pressed: favorited,
                onclick: move |event| onfavorite.call(event),
                if favorited { "★" } else { "☆" }
            }
        }
    }
}

#[cfg(test)]
mod favorite_tests {
    use super::{
        SETTINGS_VERSION, Settings, SwitchProfile, VisualizerSettings, parse_settings,
        toggle_profile_favorite,
    };

    #[test]
    fn adding_and_removing_a_favorite_is_idempotent() {
        let mut favorites = Vec::new();
        toggle_profile_favorite(&mut favorites, SwitchProfile::Thock);
        assert_eq!(favorites, vec![SwitchProfile::Thock]);
        toggle_profile_favorite(&mut favorites, SwitchProfile::Thock);
        assert!(favorites.is_empty());
    }

    #[test]
    fn favorites_are_sorted_and_duplicates_are_removed() {
        let mut favorites = vec![
            SwitchProfile::Thock,
            SwitchProfile::Linear,
            SwitchProfile::Thock,
        ];
        toggle_profile_favorite(&mut favorites, SwitchProfile::Creamy);
        assert_eq!(
            favorites,
            vec![
                SwitchProfile::Linear,
                SwitchProfile::Creamy,
                SwitchProfile::Thock
            ]
        );
    }

    #[test]
    fn settings_migrate_legacy_documents_and_apply_defaults() -> anyhow::Result<()> {
        let content = br#"{"profile":"Clicky","volume":20,"muted":false}"#;
        let settings = parse_settings(content)?;
        assert_eq!(settings.version, SETTINGS_VERSION);
        assert!(settings.favorites.is_empty());
        assert_eq!(settings.output_device, None);
        assert_eq!(settings.appearance, super::Appearance::Dark);
        assert_eq!(settings.visualizer, VisualizerSettings::default());
        Ok(())
    }

    #[test]
    fn settings_reject_unknown_versions() {
        let content = br#"{"version":2,"profile":"Clicky","volume":20,"muted":false}"#;
        assert!(parse_settings(content).is_err());
    }

    #[test]
    fn settings_reject_invalid_sound_design() {
        let content = br#"{"profile":"Clicky","volume":20,"muted":false,"sound_design":{"pitch_percent":201,"attack_ms":0,"decay_ms":0,"sustain_percent":100,"release_ms":0}}"#;
        assert!(parse_settings(content).is_err());
    }

    #[test]
    fn settings_reject_oversized_and_empty_documents() {
        assert!(parse_settings(&[]).is_err());
        let oversized = vec![b' '; super::MAX_SETTINGS_BYTES as usize + 1];
        assert!(parse_settings(&oversized).is_err());
    }

    #[test]
    fn settings_migration_deduplicates_favorites_and_clamps_legacy_volume() -> anyhow::Result<()> {
        let content = br#"{"profile":"Thock","volume":80,"muted":false,"favorites":["Thock","Linear","Thock"]}"#;
        let settings = parse_settings(content)?;
        assert_eq!(settings.volume, super::MAX_VOLUME);
        assert_eq!(
            settings.favorites,
            vec![SwitchProfile::Linear, SwitchProfile::Thock]
        );
        Ok(())
    }

    #[test]
    fn settings_migration_rejects_volume_outside_legacy_range() {
        let content = br#"{"profile":"Clicky","volume":101,"muted":false}"#;
        assert!(parse_settings(content).is_err());
    }

    #[test]
    fn temporary_settings_path_is_unique_and_sibling_scoped() -> anyhow::Result<()> {
        let root = std::env::temp_dir().join(format!(
            "patingog-settings-temp-path-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root)?;
        let destination = root.join("settings.json");
        let (first, first_file) = super::unique_settings_temporary_file(&destination)?;
        let (second, second_file) = super::unique_settings_temporary_file(&destination)?;
        drop(first_file);
        drop(second_file);
        assert_ne!(first, second);
        assert_eq!(first.parent(), destination.parent());
        assert_eq!(second.parent(), destination.parent());
        std::fs::remove_file(first)?;
        std::fs::remove_file(second)?;
        std::fs::remove_dir(root)?;
        Ok(())
    }

    #[cfg(not(windows))]
    #[test]
    fn replacing_settings_keeps_new_document_and_removes_temp() -> anyhow::Result<()> {
        let root =
            std::env::temp_dir().join(format!("patingog-settings-replace-{}", std::process::id()));
        std::fs::create_dir_all(&root)?;
        let destination = root.join("settings.json");
        let temporary = root.join(".settings-test.tmp");
        std::fs::write(&destination, b"old")?;
        std::fs::write(&temporary, b"new")?;

        super::replace_settings_file(&temporary, &destination)?;

        assert_eq!(std::fs::read(&destination)?, b"new");
        assert!(!temporary.exists());
        std::fs::remove_file(destination)?;
        std::fs::remove_dir(root)?;
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn replacing_settings_preserves_previous_document_as_backup() -> anyhow::Result<()> {
        let root =
            std::env::temp_dir().join(format!("patingog-settings-replace-{}", std::process::id()));
        std::fs::create_dir_all(&root)?;
        let destination = root.join("settings.json");
        let temporary = root.join(".settings-test.tmp");
        let backup = root.join("settings.json.bak");
        std::fs::write(&destination, b"old")?;
        std::fs::write(&temporary, b"new")?;

        super::replace_settings_file(&temporary, &destination)?;

        assert_eq!(std::fs::read(&destination)?, b"new");
        assert_eq!(std::fs::read(&backup)?, b"old");
        assert!(!temporary.exists());
        std::fs::remove_file(destination)?;
        std::fs::remove_file(backup)?;
        std::fs::remove_dir(root)?;
        Ok(())
    }

    #[test]
    fn settings_round_trip_through_versioned_json() -> anyhow::Result<()> {
        let settings = Settings {
            appearance: super::Appearance::Light,
            ..Settings::default()
        };
        let encoded = serde_json::to_vec(&settings)?;
        let decoded = parse_settings(&encoded)?;
        assert_eq!(decoded, settings);
        assert_eq!(decoded.appearance, super::Appearance::Light);
        Ok(())
    }

    #[test]
    fn appearance_toggle_switches_between_light_and_dark() {
        assert_eq!(super::Appearance::Dark.toggle(), super::Appearance::Light);
        assert_eq!(super::Appearance::Light.toggle(), super::Appearance::Dark);
    }

    #[test]
    fn reset_sound_design_restores_deterministic_defaults() {
        let mut settings = Settings {
            sound_design: super::SoundDesignSettings {
                pitch_percent: 175,
                attack_ms: 45,
                decay_ms: 30,
                sustain_percent: 65,
                release_ms: 80,
            },
            ..Settings::default()
        };
        let profile = settings.profile;
        super::reset_sound_design(&mut settings, profile);
        assert_eq!(
            super::sound_design_for(&settings, profile),
            super::SoundDesignSettings::default()
        );
    }

    #[test]
    fn sound_design_is_isolated_per_profile() {
        let mut settings = Settings::default();
        let custom = super::SoundDesignSettings {
            pitch_percent: 175,
            attack_ms: 45,
            decay_ms: 30,
            sustain_percent: 65,
            release_ms: 80,
        };
        super::set_profile_sound_design(&mut settings, SwitchProfile::Thock, custom);
        assert_eq!(
            super::sound_design_for(&settings, SwitchProfile::Thock),
            custom
        );
        assert_eq!(
            super::sound_design_for(&settings, SwitchProfile::Clicky),
            super::SoundDesignSettings::default()
        );
        super::reset_sound_design(&mut settings, SwitchProfile::Thock);
        assert_eq!(
            super::sound_design_for(&settings, SwitchProfile::Thock),
            super::SoundDesignSettings::default()
        );
    }
}

const STYLE: &str = r#"
* { box-sizing: border-box; }
.designer-chip { color: var(--theme-accent); font-size: 9px; font-weight: 800; letter-spacing: 1px; border: 1px solid #596438; padding: 7px 9px; border-radius: 6px; white-space: nowrap; }
.designer-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--control-gap); margin-top: 22px; }
.designer-control { display: grid; grid-template-columns: 1fr auto; gap: 8px 14px; align-items: center; padding: 15px; background: #1a212c; border: 1px solid #303a49; border-radius: 10px; }
.designer-control label { color: #e7edf6; font-size: 12px; font-weight: 750; }
.designer-control strong { color: var(--theme-accent); font-size: 13px; font-variant-numeric: tabular-nums; }
.designer-control input { grid-column: 1 / -1; width: 100%; margin: 4px 0; accent-color: var(--theme-accent); }
.designer-control small { grid-column: 1 / -1; color: #8993a3; font-size: 10px; }
.designer-note { margin: 16px 0 0; color: #929cab; font-size: 11px; line-height: 1.5; }
@media (max-width: 680px) { .designer-grid { grid-template-columns: 1fr; } }
.diagnostic-state { color: var(--theme-accent); border: 1px solid color-mix(in srgb, var(--theme-accent) 40%, transparent); padding: 7px 10px; border-radius: 7px; font-size: 10px; font-weight: 800; letter-spacing: .8px; }
.diagnostic-grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: var(--control-gap); margin-top: 22px; }
.diagnostic-item { min-width: 0; padding: 15px; background: #1a212c; border: 1px solid #303a49; border-radius: 9px; }
.diagnostic-item > span { display: block; color: #8993a3; font-size: 9px; font-weight: 800; letter-spacing: 1px; }
.diagnostic-item strong { display: block; margin-top: 9px; overflow-wrap: anywhere; font-size: 12px; color: #edf0f5; }
.diagnostic-detail { grid-column: 1 / -1; }
.diagnostic-detail p { margin: 8px 0 0; color: #aab3c0; font-size: 11px; line-height: 1.6; overflow-wrap: anywhere; }
.diagnostic-actions { display: flex; justify-content: flex-end; gap: 10px; margin-top: 16px; }
@media (max-width: 680px) { .diagnostic-grid { grid-template-columns: 1fr; } .diagnostic-detail { grid-column: auto; } .diagnostic-actions { align-items: stretch; flex-direction: column; } }
body { margin: 0; background: #101319; color: #edf0f5; font-family: Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; }
.app-shell { animation: app-enter 560ms cubic-bezier(.2,.8,.2,1) both; background: radial-gradient(ellipse at 82% 4%, rgba(170,198,119,.075), transparent 34%), #101319; }
@keyframes app-enter { from { opacity: 0; transform: translateY(10px); } to { opacity: 1; transform: translateY(0); } }
.content > header { animation: header-enter 650ms cubic-bezier(.2,.8,.2,1) both; }
@keyframes header-enter { from { opacity: 0; transform: translateY(12px); } to { opacity: 1; transform: translateY(0); } }
.panel { animation: panel-enter 680ms cubic-bezier(.2,.8,.2,1) both; }
.panel:nth-of-type(2) { animation-delay: 90ms; }
.panel:nth-of-type(3) { animation-delay: 160ms; }
@keyframes panel-enter { from { opacity: 0; transform: translateY(16px) scale(.985); } to { opacity: 1; transform: translateY(0) scale(1); } }
button { -webkit-tap-highlight-color: transparent; }
button:focus-visible, input:focus-visible, select:focus-visible { outline: 3px solid #d7f0a4; outline-offset: 3px; }
.app-shell { min-height: 100vh; display: grid; grid-template-columns: minmax(0, 1fr); --section-gap: 24px; --panel-padding: 24px; --control-gap: 14px; }
.eyebrow { color: #8993a3; font-size: 10px; letter-spacing: 1.7px; font-weight: 700; }
.content { width: 100%; max-width: 1440px; padding: 40px clamp(24px, 4vw, 56px); margin: 0 auto; }
header, .panel-heading, footer { display: flex; justify-content: space-between; align-items: center; gap: 20px; }
h1 { font-size: 30px; margin: 8px 0; letter-spacing: -1px; }
h2 { font-size: 16px; margin: 0 0 6px; }
.subtitle, .panel-heading p { color: #929cab; font-size: 13px; margin: 0; }
.version { color: var(--theme-accent); border: 1px solid #596438; padding: 7px 10px; border-radius: 6px; font-size: 9px; letter-spacing: 1px; }
.panel { margin-top: var(--section-gap); padding: var(--panel-padding); border: 1px solid #2b323e; border-radius: 16px; background: linear-gradient(145deg, rgba(31,39,50,.96), rgba(21,26,35,.98)); box-shadow: 0 16px 44px rgba(0,0,0,.16), inset 0 1px 0 rgba(255,255,255,.025); transition: border-color 260ms ease, box-shadow 260ms ease, transform 260ms ease; }
.panel:hover { border-color: color-mix(in srgb, var(--theme-accent) 24%, var(--theme-border)); box-shadow: 0 20px 52px rgba(0,0,0,.22), 0 0 28px color-mix(in srgb, var(--theme-accent) 5%, transparent); }
 .profiles { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: var(--control-gap); margin-top: 22px; }
.profile-card-wrap { position: relative; min-width: 0; }
.empty-favorites { margin-top: 18px; padding: 16px; color: #929cab; background: #1d2430; border: 1px dashed #3a4555; border-radius: 9px; font-size: 12px; }
.favorite-button { position: absolute; top: 10px; right: 10px; z-index: 1; width: 30px; height: 30px; display: grid; place-items: center; padding: 0; color: #929cab; background: #252d39; border: 1px solid #3a4555; border-radius: 7px; font-size: 17px; cursor: pointer; }
.favorite-button.active { color: var(--theme-accent); border-color: var(--theme-accent); }
 .profile-card { width: 100%; text-align: left; position: relative; display: flex; flex-direction: column; gap: 9px; padding: 17px 48px 17px 17px; min-height: 118px; color: #e9edf4; background: #1d2430; border: 1px solid #303a49; border-radius: 9px; cursor: pointer; }
.profile-card.selected { border-color: var(--theme-accent); background: #242c27; }
.profile-card small { color: #929cab; font-size: 11px; }
.profile-indicator { width: 8px; height: 8px; border-radius: 50%; background: #596273; }
.selected .profile-indicator { background: var(--theme-accent); }
.selected-label { color: var(--theme-accent); font-size: 9px; letter-spacing: 1px; }
.volume-value { color: var(--theme-accent); font-size: 20px; }
input[type=range] { width: 100%; margin-top: 28px; accent-color: var(--theme-accent); }
.range-labels { display: flex; justify-content: space-between; color: #8993a3; font-size: 10px; }
.device-refresh-button { padding: 8px 11px; color: var(--theme-accent); background: transparent; border: 1px solid #596438; border-radius: 7px; font: inherit; font-size: 10px; font-weight: 750; cursor: pointer; white-space: nowrap; transition: background 180ms ease, border-color 180ms ease; } .device-refresh-button:hover { background: color-mix(in srgb, var(--theme-accent) 10%, transparent); border-color: var(--theme-accent); }
.device-select { width: 100%; margin-top: 18px; padding: 12px 14px; color: #edf0f5; background: #1d2430; border: 1px solid #303a49; border-radius: 9px; font: inherit; font-size: 12px; }
.pack-import-row, .pack-export-row { display: flex; gap: 10px; margin-top: 18px; }
.pack-path-input { flex: 1; min-width: 0; padding: 11px 13px; color: #edf0f5; background: #1d2430; border: 1px solid #303a49; border-radius: 8px; font: inherit; font-size: 11px; }
.pack-help { margin: 10px 0 0; color: #929cab; font-size: 10px; line-height: 1.5; }
.pack-archive-section { margin-top: 24px; padding-top: 20px; border-top: 1px solid #303a49; }
.pack-archive-section h3 { margin: 0; color: #edf0f5; font-size: 13px; }
.custom-pack-list { display: grid; gap: 10px; margin-top: 18px; }
.custom-pack-item { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 15px; background: #1a212c; border: 1px solid #303a49; border-radius: 10px; }
.custom-pack-copy { display: flex; min-width: 0; flex-direction: column; gap: 5px; }
.custom-pack-copy strong { font-size: 12px; }
.custom-pack-copy small { color: #929cab; font-size: 10px; line-height: 1.4; }
.pack-profile-label { color: var(--theme-accent); font-size: 9px; letter-spacing: .8px; }
.custom-pack-actions { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 7px; }
.pack-action-button { padding: 8px 10px; color: #dce4ef; background: #252d39; border: 1px solid #3a4555; border-radius: 7px; font: inherit; font-size: 10px; cursor: pointer; }
.pack-action-button:hover:not(:disabled) { border-color: var(--theme-accent); }
.pack-action-button:disabled { opacity: .45; cursor: not-allowed; }
.pack-action-button.danger { color: #e7aaaa; }
@media (max-width: 680px) { .pack-import-row, .custom-pack-item { align-items: stretch; flex-direction: column; } .custom-pack-actions { justify-content: flex-start; } }

.toggle-row { display: flex; align-items: center; gap: 12px; margin-top: 25px; padding-top: 20px; border-top: 1px solid #2b323e; cursor: pointer; }
.toggle-row input { accent-color: var(--theme-accent); width: 16px; height: 16px; }
.toggle-copy { display: flex; flex-direction: column; gap: 4px; }
.toggle-copy small { color: #929cab; font-size: 11px; }
.notice { margin-top: 22px; padding: 16px 18px; border-left: 3px solid var(--theme-accent); background: #1b2227; border-radius: 5px; }
.notice strong { font-size: 12px; }
.notice p { margin: 7px 0 0; color: #929cab; font-size: 11px; line-height: 1.6; }
footer { margin-top: 24px; }
.status { color: #929cab; font-size: 11px; }
.creator-credit { margin-left: auto; color: #8993a3; font-size: 10px; letter-spacing: .35px; white-space: nowrap; }
.creator-credit::first-letter { color: var(--theme-accent); }
.runtime-controls { margin-top: 18px; display: flex; justify-content: flex-end; }
.control-button { padding: 12px 18px; border: 0; border-radius: 9px; color: #151a22; background: var(--theme-accent); font-weight: 800; cursor: pointer; box-shadow: 0 5px 18px color-mix(in srgb, var(--theme-accent) 18%, transparent); transition: transform 180ms ease, box-shadow 180ms ease, filter 180ms ease; }
.control-button:hover:not(:disabled), .save-button:hover { transform: translateY(-2px); filter: brightness(1.08); box-shadow: 0 9px 24px color-mix(in srgb, var(--theme-accent) 25%, transparent); }
.control-button:active:not(:disabled), .save-button:active { transform: translateY(0) scale(.98); }
.control-button.stop { color: #fff; background: #9b4141; }
.control-button:disabled { opacity: 0.55; cursor: wait; }
.save-button { padding: 11px 16px; border: 0; border-radius: 9px; color: #151a22; background: var(--theme-accent); font-weight: 800; cursor: pointer; box-shadow: 0 5px 18px color-mix(in srgb, var(--theme-accent) 16%, transparent); transition: transform 180ms ease, box-shadow 180ms ease, filter 180ms ease; }
@media (max-width: 680px) { .content { padding: 24px 16px; } .profiles { grid-template-columns: 1fr; } header { align-items: flex-start; } footer { align-items: flex-start; flex-direction: column; } .creator-credit { margin-left: 0; } }

.keyboard-visualizer { overflow: hidden; }
.keyboard-layout { display: grid; gap: 7px; margin: 22px auto 16px; max-width: 690px; }
.keyboard-row { display: flex; justify-content: center; gap: 6px; min-width: 0; }
.keyboard-row.offset-one { padding-left: 18px; }
.keyboard-row.offset-two { padding-left: 30px; }
.keyboard-row.offset-three { padding-left: 42px; }
.keyboard-row.offset-four { padding-left: 54px; }
.keycap { display: grid; place-items: center; flex: 1 1 0; min-width: 0; min-height: 35px; padding: 0 4px; color: #cbd4e1; background: linear-gradient(180deg, #303a49, #202834); border: 1px solid #465265; border-bottom-width: 3px; border-radius: 6px; font-size: 9px; font-weight: 750; }
.keycap:first-child, .keycap:last-child { flex-grow: 1.5; }
.keycap.spacebar { flex-grow: 5; }
.visualizer-status { flex: 0 0 auto; padding: 6px 9px; color: #aab3c0; border: 1px solid #465265; border-radius: 6px; font-size: 9px; font-weight: 800; letter-spacing: .8px; }
.visualizer-status.live { color: #a9e0b6; border-color: #477958; }
.visualizer-caption { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; color: #929cab; font-size: 9px; letter-spacing: .8px; }
.visualizer-caption strong { margin-right: auto; color: var(--theme-accent); font-size: 11px; letter-spacing: 0; }
@media (max-width: 680px) { .keyboard-layout { gap: 5px; } .keyboard-row { gap: 3px; } .keycap { min-height: 28px; padding: 0 2px; font-size: 7px; } .keyboard-row.offset-one { padding-left: 9px; } .keyboard-row.offset-two { padding-left: 15px; } .keyboard-row.offset-three { padding-left: 21px; } .keyboard-row.offset-four { padding-left: 27px; } }
@media (prefers-reduced-motion: reduce) { .keycap { transition: none; } }
.selected-preview { margin-top: var(--section-gap); padding: 22px 24px; border-radius: 15px; border: 1px solid color-mix(in srgb, var(--theme-accent) 34%, var(--theme-border)); background: radial-gradient(ellipse at 80% 50%, color-mix(in srgb, var(--theme-accent) 18%, transparent), transparent 58%), linear-gradient(125deg, #151e29, #121923 70%); display: flex; align-items: center; justify-content: space-between; gap: 28px; min-height: 142px; overflow: hidden; box-shadow: inset 0 1px 0 rgba(255,255,255,.035), 0 12px 30px rgba(0,0,0,.13); animation: preview-breathe 5s ease-in-out infinite alternate; }
@keyframes preview-breathe { from { box-shadow: inset 0 1px 0 rgba(255,255,255,.025), 0 12px 30px rgba(0,0,0,.13); } to { box-shadow: inset 0 1px 0 rgba(255,255,255,.05), 0 14px 38px color-mix(in srgb, var(--theme-accent) 9%, transparent); } }
.selected-preview-copy { min-width: 0; }
.preview-kicker { color: var(--theme-accent); font-size: 9px; font-weight: 800; letter-spacing: 1.8px; }
.selected-preview h3 { color: #f4f7fb; font-size: 25px; letter-spacing: -.8px; margin: 8px 0 5px; }
.selected-preview p { color: #a3afbf; margin: 0 0 13px; font-size: 12px; }
.preview-state { display: inline-flex; align-items: center; gap: 7px; color: #a3afbf; font-size: 9px; letter-spacing: 1.1px; font-weight: 750; }
.preview-state:before { content: ""; width: 6px; height: 6px; border-radius: 50%; background: #8390a2; }
.preview-state.live:before { background: #8ed6a2; box-shadow: 0 0 10px #8ed6a2; }
.waveform { height: 68px; min-width: 210px; display: flex; align-items: center; justify-content: flex-end; gap: 5px; }
.wave-bar { display: block; width: 5px; min-height: 5px; border-radius: 8px; background: linear-gradient(180deg, #d8e8ff, var(--theme-accent)); opacity: .88; transform-origin: center; animation: waveform-pulse 900ms ease-in-out infinite alternate; }
.waveform.quiet .wave-bar { opacity: .25; animation: none; }
@keyframes waveform-pulse { from { transform: scaleY(.38); opacity: .45; } to { transform: scaleY(1); opacity: 1; } }
.profiles { grid-template-columns: repeat(4, minmax(0, 1fr)); gap: var(--control-gap); }
.profile-card { min-height: 154px; border-radius: 12px; transform-style: preserve-3d; backface-visibility: hidden; transition: border-color 220ms ease, background 220ms ease, box-shadow 220ms ease, filter 220ms ease; }
.profile-card:hover { border-color: color-mix(in srgb, var(--theme-accent) 50%, var(--theme-border)); background: rgba(255,255,255,.055); transform: translateY(-4px) scale(1.018); filter: brightness(1.12); box-shadow: 0 12px 26px rgba(0,0,0,.2); }
.profile-card:active { transform: translateY(-1px) scale(.99); }
.profile-card.selected { border-color: var(--theme-accent); background: color-mix(in srgb, var(--theme-accent) 11%, var(--theme-surface)); box-shadow: 0 0 0 1px color-mix(in srgb, var(--theme-accent) 18%, transparent), 0 10px 28px rgba(0,0,0,.16); }
.profile-visual { height: 29px; display: flex; align-items: center; gap: 3px; margin-bottom: 2px; }
.profile-visual span { display: block; width: 3px; height: 9px; border-radius: 4px; background: #647286; transition: height 220ms ease, background 220ms ease; }
.profile-visual span:nth-child(2) { height: 16px; }
.profile-visual span:nth-child(3) { height: 23px; }
.profile-visual span:nth-child(4) { height: 13px; }
.profile-visual span:nth-child(5) { height: 19px; }
.profile-card.selected .profile-visual span { background: var(--theme-accent); animation: mini-wave 620ms ease-in-out infinite alternate; }
.profile-card.selected .profile-visual span:nth-child(2n) { animation-delay: 130ms; }
.profile-card.selected .profile-visual span:nth-child(3n) { animation-delay: 260ms; }
@keyframes mini-wave { from { transform: scaleY(.55); } to { transform: scaleY(1.15); } }
.profile-card strong { font-size: 12px; font-weight: 750; }
.profile-card small { font-size: 10px; line-height: 1.45; min-height: 28px; }
.profile-indicator { display: none; }
.selected-label { margin-top: auto; font-size: 8px; letter-spacing: 1px; font-weight: 800; }
.profile-card.selected .selected-label { color: var(--theme-accent); }
@media (max-width: 920px) { .profiles { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
@media (max-width: 680px) { .selected-preview { align-items: flex-start; flex-direction: column; gap: 12px; } .waveform { min-width: 0; width: 100%; justify-content: flex-start; } }
@media (max-width: 420px) { .profiles { grid-template-columns: 1fr; } }
@media (prefers-reduced-motion: reduce) { *, *::before, *::after { animation-duration: .01ms !important; animation-iteration-count: 1 !important; scroll-behavior: auto !important; transition-duration: .01ms !important; } }

/* Light appearance overrides: keep the same layout and interaction model. */
.app-shell.theme-light {
  --theme-bg: #f5f7fa;
  --theme-surface: #ffffff;
  --theme-text: #202938;
  --theme-muted: #647084;
  --theme-border: #dce3ec;
  --theme-accent: #58743b;
  color: #202938;
  background: radial-gradient(ellipse at 82% 4%, rgba(113, 145, 75, .10), transparent 36%), #f5f7fa;
}
.theme-light h1, .theme-light h2, .theme-light h3 { color: #202938; }
.theme-light .eyebrow, .theme-light .subtitle,
.theme-light .panel-heading p, .theme-light .status, .theme-light .pack-help,
.theme-light .designer-note, .theme-light .creator-credit { color: #667386; }
.theme-light .panel { background: linear-gradient(145deg, #ffffff, #f8fafc); border-color: #dce3ec; box-shadow: 0 12px 32px rgba(25, 42, 64, .07), inset 0 1px 0 rgba(255,255,255,.9); }
.theme-light .panel:hover { border-color: #bdcda9; box-shadow: 0 16px 36px rgba(25, 42, 64, .10); }
.theme-light .profile-card, .theme-light .designer-control, .theme-light .diagnostic-item,
.theme-light .custom-pack-item, .theme-light .empty-favorites, .theme-light .favorite-button,
.theme-light .device-select, .theme-light .pack-path-input, .theme-light .pack-action-button {
  color: #273346; background: #f0f3f7; border-color: #d8e0e9;
}
.theme-light .profile-card small, .theme-light .custom-pack-copy small,
.theme-light .designer-control small, .theme-light .diagnostic-detail p { color: #657286; }
.theme-light .profile-card.selected { background: #eaf1e2; border-color: #78965b; }
.theme-light .profile-card:hover { background: #f8fafc; box-shadow: 0 10px 22px rgba(25,42,64,.09); }
.theme-light .favorite-button.active { color: #58743b; border-color: #78965b; background: #eaf1e2; }
.theme-light .selected-preview { background: radial-gradient(ellipse at 80% 50%, rgba(126, 157, 87, .15), transparent 58%), linear-gradient(125deg, #edf3e8, #f8faf6 70%); border-color: #cbd9bd; box-shadow: inset 0 1px 0 rgba(255,255,255,.9), 0 10px 26px rgba(25,42,64,.07); }
.theme-light .selected-preview h3 { color: #202938; }
.theme-light .selected-preview p, .theme-light .preview-state { color: #667386; }
.theme-light .keycap { color: #435066; background: linear-gradient(180deg, #ffffff, #e8edf3); border-color: #cbd4df; }
.theme-light .visualizer-status { color: #59677a; border-color: #cbd4df; }
.theme-light .visualizer-status.live { color: #356d48; border-color: #8db99a; }
.theme-light .notice { color: #273346; background: #edf3e8; border-left-color: #78965b; }
.theme-light .notice p { color: #5f6d60; }
.theme-light .pack-archive-section { border-top-color: #dce3ec; }
.theme-light .pack-archive-section h3 { color: #273346; }
.theme-light .diagnostic-state { color: #58743b; border-color: #b7c9a7; }
.theme-light .device-refresh-button { color: #4f6d34; border-color: #b7c9a7; }
.theme-light .device-refresh-button:hover { background: #eaf1e2; }
.theme-light .control-button, .theme-light .save-button { color: #ffffff; background: #58743b; }
.theme-light .control-button.stop { color: #ffffff; background: #a53f45; }
.theme-light .theme-toggle { color: #334155; background: #ffffff; border-color: #d5dde7; }
.theme-light .theme-toggle:hover { background: #edf3e8; border-color: #b7c9a7; }

.header-actions { display: flex; align-items: center; justify-content: flex-end; gap: 10px; flex: 0 0 auto; }
.theme-toggle { display: inline-flex; align-items: center; gap: 9px; min-height: 38px; padding: 8px 12px; color: #e7edf6; background: #1d2430; border: 1px solid #3a4555; border-radius: 9px; font: inherit; font-size: 11px; font-weight: 700; cursor: pointer; transition: background 180ms ease, border-color 180ms ease, transform 180ms ease; }
.theme-toggle:hover { background: #293342; border-color: var(--theme-accent); transform: translateY(-1px); }
.theme-icon { display: grid; place-items: center; width: 18px; height: 18px; font-size: 16px; }
.theme-toggle:focus-visible { outline: 3px solid var(--theme-accent); outline-offset: 3px; }


.theme-light .designer-control label, .theme-light .diagnostic-item strong { color: #273346; }
.theme-light .diagnostic-item > span, .theme-light .range-labels, .theme-light .toggle-copy small,
.theme-light .visualizer-caption { color: #657286; }
.theme-light .toggle-row { border-top-color: #dce3ec; }
.theme-light .designer-chip, .theme-light .version { border-color: #b7c9a7; }
@media (max-width: 900px) { .app-shell { --section-gap: 22px; } .content { padding: 32px 24px; } }
@media (max-width: 680px) { .app-shell { --section-gap: 18px; --panel-padding: 18px; --control-gap: 12px; } .content { padding: 24px 16px; } .content > header { flex-wrap: wrap; gap: 14px; } .header-actions { align-items: center; flex-direction: row; flex-wrap: wrap; } .panel-heading { align-items: flex-start; } }


/* Visualizer Studio */
.visualizer-studio-layout { display:grid; grid-template-columns:minmax(240px,.9fr) minmax(300px,1.2fr); gap:20px; margin-top:18px; }
.visualizer-gallery { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); gap:10px; align-content:start; }
.visualizer-choice { min-width:0; display:flex; flex-direction:column; gap:8px; padding:8px; color:var(--theme-text); background:#171b22; border:1px solid var(--theme-border); border-radius:12px; cursor:pointer; text-align:left; transition:border-color 180ms ease,background 180ms ease,transform 180ms ease; }
.visualizer-choice:hover { transform:translateY(-2px); border-color:var(--theme-accent); }
.visualizer-choice.selected { border-color:var(--theme-accent); background:color-mix(in srgb,var(--theme-accent) 12%,var(--theme-surface)); box-shadow:0 0 0 1px color-mix(in srgb,var(--theme-accent) 16%,transparent); }
.visualizer-choice>span:last-child { padding:0 3px 2px; font-size:10px; font-weight:750; }
.visualizer-editor { min-width:0; }
.visualizer-stage { height:170px; display:grid; place-items:center; overflow:hidden; border-radius:13px; background:radial-gradient(ellipse at center,rgba(255,255,255,.075),transparent 66%),#101319; border:1px solid rgba(255,255,255,.07); }
.visualizer-stage .viz-art { width:88%; height:82%; }
.visualizer-stage-caption { display:flex; align-items:center; justify-content:space-between; gap:12px; margin:10px 2px 18px; }
.visualizer-stage-caption strong { color:var(--theme-text); font-size:12px; }
.visualizer-stage-caption span { color:var(--theme-muted); font-size:8px; font-weight:800; letter-spacing:1px; }
.visualizer-controls,.saved-looks { padding:14px; border:1px solid var(--theme-border); border-radius:12px; background:color-mix(in srgb,var(--theme-surface) 88%,transparent); }
.visualizer-control-group { display:grid; grid-template-columns:1fr auto; align-items:center; gap:8px 14px; min-width:0; }
.visualizer-control-group label { color:var(--theme-text); font-size:10px; font-weight:650; }
.visualizer-control-group strong { color:var(--theme-muted); font-size:10px; font-variant-numeric:tabular-nums; }
.visualizer-control-group input { grid-column:1/-1; width:100%; accent-color:var(--theme-accent); }
.palette-group { display:block; margin-bottom:16px; }
.palette-options { display:flex; align-items:center; gap:9px; margin-top:9px; }
.palette-swatch { width:23px; height:23px; padding:0; border:2px solid transparent; border-radius:50%; cursor:pointer; }
.palette-swatch.selected { outline:2px solid var(--theme-accent); outline-offset:3px; }
.palette-sunset { background:linear-gradient(135deg,#ed9a9e,#d6c4a4,#9a8acb); }
.palette-aurora { background:linear-gradient(135deg,#86c8bb,#9e9bd5,#c0d79a); }
.palette-ocean { background:linear-gradient(135deg,#75a9dc,#8bd5d0,#7287bd); }
.palette-mono { background:linear-gradient(135deg,#f0f1f4,#a4acb9,#59616f); }
.visualizer-control-grid { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); gap:14px 18px; }
.saved-looks { margin-top:16px; }
.saved-looks-heading { display:flex; justify-content:space-between; align-items:center; margin-bottom:10px; }
.saved-looks-heading strong { font-size:11px; }
.saved-looks-heading span,.saved-looks-empty { color:var(--theme-muted); font-size:9px; }
.save-look-row { display:flex; gap:8px; }
.save-look-row input { flex:1; min-width:0; padding:9px 10px; color:var(--theme-text); background:var(--theme-bg); border:1px solid var(--theme-border); border-radius:7px; font:inherit; font-size:10px; }
.saved-look-list { display:flex; flex-wrap:wrap; gap:7px; margin-top:10px; }
.saved-look-item { display:flex; align-items:center; overflow:hidden; border:1px solid var(--theme-border); border-radius:7px; }
.saved-look-load,.saved-look-remove { padding:7px 9px; color:var(--theme-text); background:transparent; border:0; font:inherit; font-size:9px; cursor:pointer; }
.saved-look-remove { border-left:1px solid var(--theme-border); color:#d98b91; font-size:14px; }
.visualizer-footnote { margin:12px 2px 0; color:var(--theme-muted); font-size:9px; line-height:1.5; }
.viz-art { position:relative; display:flex; align-items:center; justify-content:center; overflow:hidden; min-height:72px; border-radius:9px; }
.viz-art.palette-sunset { --viz-a:#e5a2b6; --viz-b:#b9a5dc; --viz-c:#e4d3ad; }
.viz-art.palette-aurora { --viz-a:#83c9b6; --viz-b:#b6a4df; --viz-c:#d4d99a; }
.viz-art.palette-ocean { --viz-a:#78aee0; --viz-b:#9acfd2; --viz-c:#8d91d0; }
.viz-art.palette-mono { --viz-a:#d6dbe4; --viz-b:#9aa5b4; --viz-c:#eef0f4; }
.viz-bars { gap:3px; }
.viz-bars span { width:3px; height:calc(var(--bar)*var(--viz-scale,1)); max-height:88%; border-radius:8px; background:linear-gradient(180deg,var(--viz-c),var(--viz-a)); box-shadow:0 0 10px color-mix(in srgb,var(--viz-a) 20%,transparent); animation:viz-bar var(--viz-speed,1.1s) ease-in-out infinite alternate; animation-delay:calc(var(--i)*-35ms); }
@keyframes viz-bar { from { transform:scaleY(.45); opacity:.55; } to { transform:scaleY(1); opacity:1; } }
.viz-wave span { position:absolute; width:100%; height:32%; border:var(--viz-line,2px) solid transparent; border-top-color:var(--viz-a); border-radius:50%; transform:rotate(var(--tilt)); filter:drop-shadow(0 0 7px color-mix(in srgb,var(--viz-a) 30%,transparent)); animation:viz-wave var(--viz-speed,2s) ease-in-out infinite alternate; }
.viz-wave span:nth-child(2) { width:85%; border-top-color:var(--viz-b); animation-delay:-.7s; }
.viz-wave span:nth-child(3) { width:70%; border-top-color:var(--viz-c); animation-delay:-1.1s; }
@keyframes viz-wave { to { transform:translateY(9px) rotate(calc(var(--tilt)*-1)); } }
.viz-circle span { position:absolute; left:50%; top:50%; width:3px; height:14px; margin:-7px 0 0 -1.5px; border-radius:5px; background:linear-gradient(var(--viz-a),var(--viz-b)); transform-origin:center; animation:viz-circle var(--viz-speed,1.5s) ease-in-out infinite alternate; }
@keyframes viz-circle { to { opacity:.45; scale:.72; } }
.viz-particles span { position:absolute; width:var(--dot); height:var(--dot); border-radius:50%; background:var(--viz-b); box-shadow:0 0 9px color-mix(in srgb,var(--viz-c) 60%,transparent); animation:viz-particle var(--viz-speed,2s) ease-in-out infinite alternate; }
@keyframes viz-particle { to { opacity:.2; transform:translate(5px,-7px) scale(.65); } }
.viz-ring:before,.viz-ring:after { content:""; position:absolute; width:56px; height:56px; border:var(--viz-line,2px) solid var(--viz-a); border-radius:42% 58% 60% 40%; box-shadow:0 0 16px color-mix(in srgb,var(--viz-a) 28%,transparent); animation:viz-ring var(--viz-speed,2s) ease-in-out infinite alternate; }
.viz-ring:after { width:68px; height:62px; border-color:var(--viz-b); animation-delay:-.6s; }
@keyframes viz-ring { to { border-radius:58% 42% 38% 62%; transform:rotate(28deg) scale(1.12); } }
.viz-stars span { position:absolute; width:2px; height:30px; border-radius:4px; background:linear-gradient(transparent,var(--viz-a),transparent); transform:rotate(var(--angle)) translateY(-28px); animation:viz-star var(--viz-speed,1.8s) ease-in-out infinite alternate; }
@keyframes viz-star { to { opacity:.25; transform:rotate(var(--angle)) translateY(-38px) scaleY(.5); } }
.viz-liquid:before { content:""; position:absolute; width:115%; height:42%; left:-7%; top:31%; background:linear-gradient(90deg,var(--viz-a),var(--viz-b),var(--viz-c)); border-radius:45% 55% 35% 65%/55% 35% 65% 45%; filter:drop-shadow(0 5px 12px color-mix(in srgb,var(--viz-a) 24%,transparent)); animation:viz-liquid var(--viz-speed,2s) ease-in-out infinite alternate; }
@keyframes viz-liquid { to { border-radius:58% 42% 62% 38%/40% 62% 38% 60%; transform:translateY(5px) scaleX(.96); } }
.visualizer-stage .viz-bars span { width:5px; }
.visualizer-stage .viz-circle span { height:22px; margin-top:-11px; }
.visualizer-stage .viz-ring:before { width:82px; height:82px; }
.visualizer-stage .viz-ring:after { width:98px; height:90px; }
.visualizer-stage .viz-stars span { height:54px; }
.theme-light .visualizer-choice,.theme-light .visualizer-controls,.theme-light .saved-looks { background:#f7f9fc; border-color:#dce3ec; }
.theme-light .visualizer-choice { color:#273346; }
.theme-light .visualizer-choice.selected { background:#eaf1e2; border-color:#78965b; }
.theme-light .visualizer-stage { background:radial-gradient(ellipse at center,rgba(100,120,150,.13),transparent 66%),#e9edf3; border-color:#d7dfe9; }
.theme-light .visualizer-stage-caption strong,.theme-light .saved-looks-heading strong { color:#273346; }
.theme-light .save-look-row input { color:#273346; background:#fff; border-color:#d8e0e9; }
@media(max-width:820px) { .visualizer-studio-layout { grid-template-columns:1fr; } .visualizer-gallery { grid-template-columns:repeat(4,minmax(0,1fr)); } }
@media(max-width:560px) { .visualizer-gallery { grid-template-columns:repeat(2,minmax(0,1fr)); } .visualizer-control-grid { grid-template-columns:1fr; } .save-look-row { flex-direction:column; } }
@media(prefers-reduced-motion:reduce) { .viz-art *,.viz-art:before,.viz-art:after { animation:none!important; } }
"#;

fn visualizer_status(is_running: bool, is_starting: bool) -> &'static str {
    if is_running {
        "MONITORING"
    } else if is_starting {
        "STARTING"
    } else {
        "STOPPED"
    }
}

fn audio_engine_state(is_running: bool, is_starting: bool, diagnostic: &str) -> &'static str {
    if diagnostic.starts_with("Recovering audio output") {
        "Recovering"
    } else if diagnostic.starts_with("Starting audio output") || is_starting && !is_running {
        "Starting"
    } else if diagnostic.starts_with("Could not run keyboard sounds:") {
        "Failed"
    } else if is_running {
        "Running"
    } else {
        "Stopped"
    }
}

fn output_device_state(selected: Option<&str>, devices: &[String]) -> &'static str {
    match selected {
        Some(name) if devices.iter().any(|device| device == name) => "Connected",
        Some(_) => "Unavailable",
        None if devices.is_empty() => "No output devices found",
        None => "System default",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{
        Appearance, DEFAULT_VOLUME, SETTINGS_VERSION, Settings, SoundDesignSettings, SwitchProfile,
        VisualizerSettings, audio_engine_state, output_device_state, visualizer_status,
    };

    #[test]
    fn visualizer_status_tracks_only_monitoring_lifecycle() {
        assert_eq!(visualizer_status(false, false), "STOPPED");
        assert_eq!(visualizer_status(false, true), "STARTING");
        assert_eq!(visualizer_status(true, false), "MONITORING");
    }

    #[test]
    fn audio_engine_state_reports_runtime_transitions() {
        assert_eq!(
            audio_engine_state(false, false, "No audio errors reported."),
            "Stopped"
        );
        assert_eq!(
            audio_engine_state(false, true, "Starting audio output..."),
            "Starting"
        );
        assert_eq!(
            audio_engine_state(true, false, "Keyboard sounds are active."),
            "Running"
        );
        assert_eq!(
            audio_engine_state(true, false, "Recovering audio output (attempt 2/5)..."),
            "Recovering"
        );
        assert_eq!(
            audio_engine_state(
                false,
                false,
                "Could not run keyboard sounds: device unavailable"
            ),
            "Failed"
        );
    }

    #[test]
    fn output_device_state_distinguishes_selected_device_availability() {
        let devices = vec!["Headphones".to_string(), "Speakers".to_string()];
        assert_eq!(output_device_state(None, &devices), "System default");
        assert_eq!(
            output_device_state(Some("Headphones"), &devices),
            "Connected"
        );
        assert_eq!(
            output_device_state(Some("USB DAC"), &devices),
            "Unavailable"
        );
        assert_eq!(output_device_state(None, &[]), "No output devices found");
    }

    #[test]
    fn sound_design_preset_rejects_out_of_range_values() {
        let invalid = super::SoundDesignSettings {
            pitch_percent: 201,
            ..super::SoundDesignSettings::default()
        };
        assert!(super::validate_sound_design(invalid).is_err());
    }

    #[test]
    fn sound_design_preset_rejects_unknown_versions() -> anyhow::Result<()> {
        let content = br#"{"version":2,"profile":"Thock","design":{"pitch_percent":100,"attack_ms":0,"decay_ms":0,"sustain_percent":100,"release_ms":0}}"#;
        assert!(super::parse_sound_design_preset(content).is_err());
        Ok(())
    }

    #[test]
    fn sound_design_preset_rejects_oversized_documents() {
        let content = vec![b' '; super::MAX_SOUND_DESIGN_PRESET_BYTES as usize + 1];
        assert!(super::parse_sound_design_preset(&content).is_err());
    }

    #[test]
    fn sound_design_preset_accepts_default_values() {
        assert!(super::validate_sound_design(super::SoundDesignSettings::default()).is_ok());
    }

    #[test]
    fn sound_design_preset_round_trips_json() -> anyhow::Result<()> {
        let preset = super::SoundDesignPreset {
            version: 1,
            profile: super::SwitchProfile::Thock,
            design: super::SoundDesignSettings::default(),
        };
        let encoded = serde_json::to_vec(&preset)?;
        let decoded: super::SoundDesignPreset = serde_json::from_slice(&encoded)?;
        assert_eq!(decoded.profile, super::SwitchProfile::Thock);
        assert_eq!(decoded.design, preset.design);
        Ok(())
    }

    #[test]
    fn defaults_to_clicky_with_a_conservative_volume() {
        assert_eq!(
            Settings::default(),
            Settings {
                version: SETTINGS_VERSION,
                profile: SwitchProfile::Clicky,
                volume: DEFAULT_VOLUME,
                muted: false,
                appearance: Appearance::Dark,
                output_device: None,
                favorites: Vec::new(),
                sound_design: SoundDesignSettings::default(),
                profile_sound_designs: BTreeMap::new(),
                visualizer: VisualizerSettings::default(),
            }
        );
    }

    #[test]
    fn older_settings_default_to_the_system_audio_device() -> anyhow::Result<()> {
        let settings: Settings =
            serde_json::from_str(r#"{"profile":"Clicky","volume":20,"muted":false}"#)?;
        assert_eq!(settings.output_device, None);
        Ok(())
    }

    #[test]
    fn settings_round_trip_through_json() -> anyhow::Result<()> {
        let settings = Settings {
            version: SETTINGS_VERSION,
            profile: SwitchProfile::Tactile,
            volume: 35,
            muted: true,
            appearance: Appearance::Light,
            output_device: Some("Headphones".to_string()),
            favorites: Vec::new(),
            sound_design: SoundDesignSettings::default(),
            profile_sound_designs: BTreeMap::new(),
            visualizer: VisualizerSettings::default(),
        };
        let encoded = serde_json::to_string(&settings)?;
        let decoded: Settings = serde_json::from_str(&encoded)?;
        assert_eq!(decoded, settings);
        Ok(())
    }
}
