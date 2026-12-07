use std::io;
use std::str::FromStr;
use std::sync::mpsc;
use std::thread;

use anyhow::{Context, Result, bail};
use patingog_core::SwitchProfile;
use patingog_input_manager::PlatformInput;
use patingog_runtime::AudioEventLoop;

fn main() {
    if let Err(error) = run() {
        eprintln!("patingog-listener: {error:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let profile = parse_profile(std::env::args().skip(1))?;
    let mut input = PlatformInput::new();

    input
        .request_permission()
        .context("keyboard input permission was not granted")?;
    let receiver = input.start(256).context("could not start keyboard input")?;
    let runtime = AudioEventLoop::new(receiver, profile)
        .context("could not initialize keyboard sound playback")?;

    let (shutdown_sender, shutdown_receiver) = mpsc::channel();
    let input_worker = thread::spawn(move || {
        let mut line = String::new();
        let read_result = io::stdin()
            .read_line(&mut line)
            .map(|_| ())
            .context("failed to read shutdown input");
        let _ = shutdown_sender.send(());
        read_result
    });

    println!(
        "PATINGOG is listening with the {} profile. Press Enter to stop.",
        profile.as_str()
    );

    let runtime_result = runtime.run_until_shutdown(shutdown_receiver);
    let stop_result = input.stop().context("failed to stop keyboard input");
    let input_result = input_worker
        .join()
        .map_err(|_| anyhow::anyhow!("keyboard shutdown thread panicked"))?;

    runtime_result?;
    stop_result?;
    input_result
}

fn parse_profile(mut arguments: impl Iterator<Item = String>) -> Result<SwitchProfile> {
    let Some(argument) = arguments.next() else {
        return Ok(SwitchProfile::Clicky);
    };

    if argument == "--help" || argument == "-h" {
        println!(
            "PATINGOG live keyboard listener\n\nUsage:\n  patingog-listener [--profile linear|tactile|clicky]\n\nPress Enter to stop listening."
        );
        std::process::exit(0);
    }

    if argument != "--profile" {
        bail!("unknown option '{argument}'");
    }

    let value = arguments
        .next()
        .context("--profile requires linear, tactile, or clicky")?;
    let profile = SwitchProfile::from_str(&value).context("invalid switch profile")?;

    if let Some(extra) = arguments.next() {
        bail!("unexpected argument '{extra}'");
    }

    Ok(profile)
}

#[cfg(test)]
mod tests {
    use super::parse_profile;
    use anyhow::Result;
    use patingog_core::SwitchProfile;

    #[test]
    fn defaults_to_clicky() -> Result<()> {
        assert_eq!(parse_profile(std::iter::empty())?, SwitchProfile::Clicky);
        Ok(())
    }

    #[test]
    fn accepts_a_switch_profile() -> Result<()> {
        assert_eq!(
            parse_profile(["--profile".to_owned(), "tactile".to_owned()].into_iter())?,
            SwitchProfile::Tactile
        );
        Ok(())
    }

    #[test]
    fn rejects_unknown_options() {
        assert!(parse_profile(["--unknown".to_owned()].into_iter()).is_err());
    }

    #[test]
    fn rejects_extra_arguments() {
        assert!(
            parse_profile(
                [
                    "--profile".to_owned(),
                    "clicky".to_owned(),
                    "extra".to_owned()
                ]
                .into_iter()
            )
            .is_err()
        );
    }
}
