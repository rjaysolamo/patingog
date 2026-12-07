use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use directories::ProjectDirs;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

fn main() {
    dioxus::launch(App);
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
enum SwitchProfile {
    Linear,
    Tactile,
    #[default]
    Clicky,
}

impl SwitchProfile {
    const fn label(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::Tactile => "Tactile",
            Self::Clicky => "Clicky",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
struct Settings {
    profile: SwitchProfile,
    volume: u8,
    muted: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            profile: SwitchProfile::Clicky,
            volume: 70,
            muted: false,
        }
    }
}

fn settings_path() -> Result<PathBuf> {
    let directories = ProjectDirs::from("org", "Patingog", "Patingog")
        .context("could not determine the PATINGOG configuration directory")?;
    Ok(directories.config_dir().join("settings.json"))
}

fn load_settings() -> Result<Settings> {
    let path = settings_path()?;
    if !path.exists() {
        return Ok(Settings::default());
    }

    let content = fs::read_to_string(&path)
        .with_context(|| format!("could not read {}", path.display()))?;
    serde_json::from_str(&content)
        .with_context(|| format!("could not parse {}", path.display()))
}

fn save_settings(settings: Settings) -> Result<()> {
    let path = settings_path()?;
    let directory = path
        .parent()
        .context("configuration path has no parent directory")?;
    fs::create_dir_all(directory)
        .with_context(|| format!("could not create {}", directory.display()))?;

    let content = serde_json::to_vec_pretty(&settings)
        .context("could not serialize PATINGOG settings")?;
    fs::write(&path, content)
        .with_context(|| format!("could not write {}", path.display()))
}

#[component]
fn App() -> Element {
    let mut settings = use_signal(Settings::default);
    let mut status = use_signal(|| "Preferences are stored locally.".to_string());

    use_effect(move || match load_settings() {
        Ok(loaded) => settings.set(loaded),
        Err(error) => status.set(format!("Settings could not be loaded: {error:#}")),
    });

    let current = settings();

    rsx! {
        style { {STYLE} }
        main {
            section { class: "sidebar",
                div { class: "brand-mark", "P" }
                div { class: "brand-name", "PATINGOG" }
                p { class: "sidebar-caption", "MECHANICAL SOUND ENGINE" }
                div { class: "sidebar-footer",
                    span { class: "status-dot" }
                    "Local preferences"
                }
            }
            section { class: "content",
                header {
                    div {
                        p { class: "eyebrow", "CONTROL CENTER" }
                        h1 { "Sound preferences" }
                        p { class: "subtitle", "Tune the feel of every keystroke." }
                    }
                    span { class: "version", "EARLY ACCESS" }
                }
                div { class: "panel",
                    div { class: "panel-heading",
                        div {
                            h2 { "Switch profile" }
                            p { "Choose the mechanical character you prefer." }
                        }
                    }
                    div { class: "profiles",
                        ProfileCard {
                            title: "Linear",
                            description: "Smooth and quiet",
                            selected: current.profile == SwitchProfile::Linear,
                            onclick: move |_| settings.write().profile = SwitchProfile::Linear,
                        }
                        ProfileCard {
                            title: "Tactile",
                            description: "A soft tactile bump",
                            selected: current.profile == SwitchProfile::Tactile,
                            onclick: move |_| settings.write().profile = SwitchProfile::Tactile,
                        }
                        ProfileCard {
                            title: "Clicky",
                            description: "Crisp audible feedback",
                            selected: current.profile == SwitchProfile::Clicky,
                            onclick: move |_| settings.write().profile = SwitchProfile::Clicky,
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
                        max: "100",
                        value: "{current.volume}",
                        oninput: move |event| {
                            if let Ok(value) = event.value().parse::<u8>() {
                                settings.write().volume = value.min(100);
                            }
                        }
                    }
                    div { class: "range-labels",
                        span { "0%" }
                        span { "100%" }
                    }
                    label { class: "toggle-row",
                        input {
                            r#type: "checkbox",
                            checked: current.muted,
                            onchange: move |event| settings.write().muted = event.checked(),
                        }
                        span { class: "toggle-copy",
                            strong { "Mute sounds" }
                            small { "Keep your preferences while sound is muted." }
                        }
                    }
                }
                div { class: "notice",
                    strong { "Desktop integration is being built" }
                    p { "These preferences are saved locally. Live keyboard monitoring and applying playback controls will be connected in the next milestone. No keyboard input is collected by this settings window." }
                }
                footer {
                    p { class: "status", "{status()}" }
                    button {
                        class: "save-button",
                        onclick: move |_| match save_settings(settings()) {
                            Ok(()) => status.set("Preferences saved on this device.".to_string()),
                            Err(error) => status.set(format!("Could not save preferences: {error:#}")),
                        },
                        "Save preferences"
                    }
                }
            }
        }
    }
}

#[component]
fn ProfileCard(
    title: &'static str,
    description: &'static str,
    selected: bool,
    onclick: EventHandler<MouseEvent>,
) -> Element {
    rsx! {
        button {
            class: if selected { "profile-card selected" } else { "profile-card" },
            onclick: move |event| onclick.call(event),
            span { class: "profile-indicator" }
            strong { "{title}" }
            small { "{description}" }
            if selected {
                span { class: "selected-label", "SELECTED" }
            }
        }
    }
}

const STYLE: &str = r#"
* { box-sizing: border-box; }
body { margin: 0; background: #101319; color: #edf0f5; font-family: Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; }
main { min-height: 100vh; display: grid; grid-template-columns: 220px 1fr; }
.sidebar { background: #151a22; border-right: 1px solid #282f3a; padding: 30px 22px; display: flex; flex-direction: column; }
.brand-mark { width: 42px; height: 42px; display: grid; place-items: center; background: #d6f36a; color: #151a22; border-radius: 12px; font-size: 23px; font-weight: 900; }
.brand-name { margin-top: 15px; font-weight: 800; letter-spacing: 2px; }
.sidebar-caption, .eyebrow { color: #8993a3; font-size: 10px; letter-spacing: 1.7px; font-weight: 700; }
.sidebar-footer { margin-top: auto; color: #aab3c0; font-size: 12px; display: flex; align-items: center; gap: 9px; }
.status-dot { width: 7px; height: 7px; border-radius: 50%; background: #d6f36a; }
.content { max-width: 900px; width: 100%; padding: 46px 48px; margin: 0 auto; }
header, .panel-heading, footer { display: flex; justify-content: space-between; align-items: center; gap: 20px; }
h1 { font-size: 30px; margin: 8px 0; letter-spacing: -1px; }
h2 { font-size: 16px; margin: 0 0 6px; }
.subtitle, .panel-heading p { color: #929cab; font-size: 13px; margin: 0; }
.version { color: #d6f36a; border: 1px solid #596438; padding: 7px 10px; border-radius: 6px; font-size: 9px; letter-spacing: 1px; }
.panel { margin-top: 28px; padding: 24px; border: 1px solid #2b323e; border-radius: 13px; background: #171c25; }
.profiles { display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; margin-top: 22px; }
.profile-card { text-align: left; position: relative; display: flex; flex-direction: column; gap: 9px; padding: 17px; min-height: 118px; color: #e9edf4; background: #1d2430; border: 1px solid #303a49; border-radius: 9px; cursor: pointer; }
.profile-card.selected { border-color: #d6f36a; background: #242c27; }
.profile-card small { color: #929cab; font-size: 11px; }
.profile-indicator { width: 8px; height: 8px; border-radius: 50%; background: #596273; }
.selected .profile-indicator { background: #d6f36a; }
.selected-label { color: #d6f36a; font-size: 9px; letter-spacing: 1px; }
.volume-value { color: #d6f36a; font-size: 20px; }
input[type=range] { width: 100%; margin-top: 28px; accent-color: #d6f36a; }
.range-labels { display: flex; justify-content: space-between; color: #8993a3; font-size: 10px; }
.toggle-row { display: flex; align-items: center; gap: 12px; margin-top: 25px; padding-top: 20px; border-top: 1px solid #2b323e; cursor: pointer; }
.toggle-row input { accent-color: #d6f36a; width: 16px; height: 16px; }
.toggle-copy { display: flex; flex-direction: column; gap: 4px; }
.toggle-copy small { color: #929cab; font-size: 11px; }
.notice { margin-top: 22px; padding: 16px 18px; border-left: 3px solid #d6f36a; background: #1b2227; border-radius: 5px; }
.notice strong { font-size: 12px; }
.notice p { margin: 7px 0 0; color: #929cab; font-size: 11px; line-height: 1.6; }
footer { margin-top: 24px; }
.status { color: #929cab; font-size: 11px; }
.save-button { padding: 11px 16px; border: 0; border-radius: 7px; color: #151a22; background: #d6f36a; font-weight: 800; cursor: pointer; }
@media (max-width: 680px) { main { grid-template-columns: 1fr; } .sidebar { display: none; } .content { padding: 28px 18px; } .profiles { grid-template-columns: 1fr; } header { align-items: flex-start; } footer { align-items: flex-start; flex-direction: column; } }
"#;

#[cfg(test)]
mod tests {
    use super::{Settings, SwitchProfile};

    #[test]
    fn defaults_to_clicky_with_a_safe_volume() {
        assert_eq!(
            Settings::default(),
            Settings {
                profile: SwitchProfile::Clicky,
                volume: 70,
                muted: false,
            }
        );
    }

    #[test]
    fn settings_round_trip_through_json() -> anyhow::Result<()> {
        let settings = Settings {
            profile: SwitchProfile::Tactile,
            volume: 35,
            muted: true,
        };
        let encoded = serde_json::to_string(&settings)?;
        let decoded: Settings = serde_json::from_str(&encoded)?;
        assert_eq!(decoded, settings);
        Ok(())
    }
}
