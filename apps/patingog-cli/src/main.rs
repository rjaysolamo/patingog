use std::env;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::str::FromStr;
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use patingog_audio::AudioOutput;
use patingog_core::{KeyAction, SwitchProfile, render_key_sound};

fn main() -> ExitCode {
    match run(env::args().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("patingog: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(mut arguments: impl Iterator<Item = String>) -> Result<()> {
    let Some(command) = arguments.next() else {
        print_usage();
        return Ok(());
    };

    match command.as_str() {
        "--help" | "-h" => {
            print_usage();
            Ok(())
        }
        "preview" => run_preview(arguments),
        "play" => run_play(arguments),
        _ => bail!("unknown command '{command}'"),
    }
}

fn run_preview(mut arguments: impl Iterator<Item = String>) -> Result<()> {
    let mut profile = SwitchProfile::Clicky;
    let mut output = String::from("patingog-preview.wav");
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--profile" => profile = parse_profile(&mut arguments)?,
            "--output" => {
                output = arguments.next().context("--output requires a path")?;
            }
            _ => bail!("unknown option '{argument}'"),
        }
    }

    let press = render_key_sound(profile, KeyAction::Press, 44_100)
        .context("failed to render press preview")?;
    let release = render_key_sound(profile, KeyAction::Release, 44_100)
        .context("failed to render release preview")?;
    let samples: Vec<f32> = press
        .samples()
        .iter()
        .chain(release.samples())
        .copied()
        .collect();
    write_wav(Path::new(&output), 44_100, &samples)
        .with_context(|| format!("failed to write WAV preview to {output}"))?;
    println!("Created {} preview: {}", profile.as_str(), output);
    Ok(())
}

fn run_play(mut arguments: impl Iterator<Item = String>) -> Result<()> {
    let mut profile = SwitchProfile::Clicky;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--profile" => profile = parse_profile(&mut arguments)?,
            _ => bail!("unknown option '{argument}'"),
        }
    }

    let output = AudioOutput::new(profile).context("failed to initialize audio output")?;
    output.trigger(KeyAction::Press)?;
    thread::sleep(Duration::from_millis(70));
    output.trigger(KeyAction::Release)?;
    thread::sleep(Duration::from_millis(100));
    println!(
        "Played {} preview through the default audio device",
        profile.as_str()
    );
    Ok(())
}

fn parse_profile(arguments: &mut impl Iterator<Item = String>) -> Result<SwitchProfile> {
    let value = arguments.next().context("--profile requires a value")?;
    SwitchProfile::from_str(&value).context("invalid switch profile")
}

fn write_wav(path: &Path, sample_rate: u32, samples: &[f32]) -> Result<()> {
    let data_size =
        u32::try_from(samples.len().saturating_mul(2)).context("audio preview is too large")?;
    let riff_size = 36_u32
        .checked_add(data_size)
        .context("audio preview is too large")?;
    let byte_rate = sample_rate
        .checked_mul(2)
        .context("audio sample rate is too large")?;
    let mut file = File::create(path).context("failed to create WAV file")?;
    file.write_all(b"RIFF")?;
    file.write_all(&riff_size.to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16_u32.to_le_bytes())?;
    file.write_all(&1_u16.to_le_bytes())?;
    file.write_all(&1_u16.to_le_bytes())?;
    file.write_all(&sample_rate.to_le_bytes())?;
    file.write_all(&byte_rate.to_le_bytes())?;
    file.write_all(&2_u16.to_le_bytes())?;
    file.write_all(&16_u16.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&data_size.to_le_bytes())?;

    for sample in samples {
        let pcm = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        file.write_all(&pcm.to_le_bytes())?;
    }
    file.flush().context("failed to flush WAV file")
}

fn print_usage() {
    println!(
        "PATINGOG — mechanical keyboard sound tools\n\nUsage:\n  patingog preview [--profile linear|tactile|clicky|creamy|thock|typewriter|tak-ta-tak|marble|rain|pop|foam|ceramic|resonant|crisp|bubble|arcade|spacebar|aurora|voltage|silent] [--output FILE]\n  patingog play [--profile linear|tactile|clicky|creamy|thock|typewriter|tak-ta-tak|marble|rain|pop|foam|ceramic|resonant|crisp|bubble|arcade|spacebar|aurora|voltage|silent]\n\nDefaults:\n  profile: clicky\n  output:  patingog-preview.wav"
    );
}

#[cfg(test)]
mod tests {
    use super::write_wav;
    use anyhow::{Context, Result};
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn writes_a_valid_pcm_wave_header() -> Result<()> {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .context("system clock is before the Unix epoch")?
            .as_nanos();
        let path = std::env::temp_dir().join(format!("patingog-{nonce}.wav"));
        write_wav(&path, 44_100, &[0.0, 0.5, -0.5])?;
        let bytes = fs::read(&path).context("failed to read generated WAV file")?;
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(&bytes[36..40], b"data");
        assert_eq!(bytes.len(), 50);
        fs::remove_file(path).context("failed to remove temporary WAV file")?;
        Ok(())
    }
}
