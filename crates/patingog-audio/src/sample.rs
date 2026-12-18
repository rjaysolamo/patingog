//! Bounded, offline WAV sample loading. Decoding happens before audio playback.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use patingog_core::AudioBuffer;

/// Maximum encoded WAV file size accepted by the loader.
pub const MAX_SAMPLE_BYTES: usize = 128 * 1024;
/// Maximum decoded sample duration.
pub const MAX_SAMPLE_DURATION_MS: u32 = 250;
const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_SAMPLE_RATE: u32 = 192_000;

/// Reads and decodes a mono, 16-bit PCM WAV file before it reaches the audio callback.
///
/// Symbolic links and non-regular files are rejected. The audio callback must only
/// consume the returned in-memory samples; it must never call this function.
pub fn load_wav(path: impl AsRef<Path>) -> Result<AudioBuffer> {
    let path = path.as_ref();
    let metadata = fs::symlink_metadata(path)
        .with_context(|| format!("cannot inspect sample file {}", path.display()))?;
    ensure!(
        metadata.file_type().is_file(),
        "sample must be a regular file"
    );
    ensure!(
        metadata.len() <= MAX_SAMPLE_BYTES as u64,
        "sample file exceeds {MAX_SAMPLE_BYTES} bytes"
    );
    let bytes =
        fs::read(path).with_context(|| format!("cannot read sample file {}", path.display()))?;
    decode_wav(&bytes)
}

/// Decodes bounded mono PCM16 WAV bytes into normalized floating-point samples.
pub fn decode_wav(bytes: &[u8]) -> Result<AudioBuffer> {
    ensure!(!bytes.is_empty(), "sample file is empty");
    ensure!(
        bytes.len() <= MAX_SAMPLE_BYTES,
        "sample file exceeds {MAX_SAMPLE_BYTES} bytes"
    );
    ensure!(bytes.len() >= 12, "sample file is too short to be WAV");
    ensure!(
        &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE",
        "sample is not a RIFF/WAVE file"
    );

    let riff_size = read_u32(bytes, 4)? as usize;
    ensure!(
        riff_size.checked_add(8) == Some(bytes.len()),
        "WAV RIFF size does not match file length"
    );

    let mut offset = 12_usize;
    let mut format = None;
    let mut data = None;
    while offset < bytes.len() {
        ensure!(bytes.len() - offset >= 8, "truncated WAV chunk header");
        let id = &bytes[offset..offset + 4];
        let size = read_u32(bytes, offset + 4)? as usize;
        let start = offset + 8;
        let end = start.checked_add(size).context("WAV chunk size overflow")?;
        ensure!(end <= bytes.len(), "WAV chunk extends beyond file");
        if id == b"fmt " {
            ensure!(format.is_none(), "duplicate WAV format chunk");
            ensure!(size >= 16, "WAV format chunk is too short");
            format = Some((
                read_u16(bytes, start)?,
                read_u16(bytes, start + 2)?,
                read_u32(bytes, start + 4)?,
                read_u32(bytes, start + 8)?,
                read_u16(bytes, start + 12)?,
                read_u16(bytes, start + 14)?,
            ));
        } else if id == b"data" {
            ensure!(data.is_none(), "duplicate WAV data chunk");
            data = Some(&bytes[start..end]);
        }
        offset = end
            .checked_add(size % 2)
            .context("WAV chunk padding overflow")?;
        ensure!(offset <= bytes.len(), "truncated WAV chunk padding");
    }

    let (encoding, channels, sample_rate, byte_rate, block_align, bits) =
        format.context("WAV format chunk is missing")?;
    ensure!(encoding == 1, "only uncompressed PCM WAV is supported");
    ensure!(channels == 1, "only mono WAV samples are supported");
    ensure!(
        (MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate),
        "WAV sample rate is unsupported"
    );
    ensure!(bits == 16, "only 16-bit PCM WAV samples are supported");
    ensure!(block_align == 2, "WAV block alignment is invalid");
    ensure!(
        byte_rate
            == sample_rate
                .checked_mul(2)
                .context("WAV byte rate overflow")?,
        "WAV byte rate is invalid"
    );

    let data = data.context("WAV data chunk is missing")?;
    ensure!(
        !data.is_empty() && data.len() % 2 == 0,
        "WAV sample data is empty or misaligned"
    );
    let sample_count = data.len() / 2;
    let max_samples = (u64::from(sample_rate) * u64::from(MAX_SAMPLE_DURATION_MS) / 1_000) as usize;
    ensure!(
        sample_count <= max_samples,
        "WAV sample duration exceeds {MAX_SAMPLE_DURATION_MS} ms"
    );

    let samples = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|sample| f32::from(i16::from_le_bytes(*sample)) / f32::from(i16::MAX))
        .collect();
    Ok(AudioBuffer::new(sample_rate, samples))
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16> {
    let value = bytes
        .get(offset..offset + 2)
        .context("truncated WAV field")?;
    Ok(u16::from_le_bytes([value[0], value[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32> {
    let value = bytes
        .get(offset..offset + 4)
        .context("truncated WAV field")?;
    Ok(u32::from_le_bytes([value[0], value[1], value[2], value[3]]))
}

#[cfg(test)]
mod tests {
    use super::{MAX_SAMPLE_BYTES, decode_wav, load_wav};

    fn wav(samples: &[i16]) -> Vec<u8> {
        let data_len = samples.len() * 2;
        let mut bytes = Vec::with_capacity(44 + data_len);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36_u32 + data_len as u32).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&44_100_u32.to_le_bytes());
        bytes.extend_from_slice(&88_200_u32.to_le_bytes());
        bytes.extend_from_slice(&2_u16.to_le_bytes());
        bytes.extend_from_slice(&16_u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&(data_len as u32).to_le_bytes());
        for sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn decodes_mono_pcm16_to_normalized_samples() -> anyhow::Result<()> {
        let buffer = decode_wav(&wav(&[-16_384, 0, 16_384]))?;
        assert_eq!(buffer.sample_rate(), 44_100);
        assert_eq!(buffer.len(), 3);
        assert!((buffer.samples()[0] + 0.5).abs() < 0.001);
        assert_eq!(buffer.samples()[1], 0.0);
        assert!((buffer.samples()[2] - 0.5).abs() < 0.001);
        Ok(())
    }

    #[test]
    fn rejects_empty_invalid_and_truncated_wav_data() {
        assert!(decode_wav(&[]).is_err());
        assert!(decode_wav(b"not a wav file").is_err());
        assert!(decode_wav(&wav(&[1])[..20]).is_err());
    }

    #[test]
    fn rejects_oversized_assets() {
        assert!(decode_wav(&vec![0; MAX_SAMPLE_BYTES + 1]).is_err());
    }

    #[test]
    fn rejects_missing_files() {
        assert!(load_wav("missing-patingog-sample.wav").is_err());
    }

    #[test]
    fn rejects_unsupported_channels_and_sample_formats() {
        let mut stereo = wav(&[1]);
        stereo[22..24].copy_from_slice(&2_u16.to_le_bytes());
        stereo[28..32].copy_from_slice(&176_400_u32.to_le_bytes());
        stereo[32..34].copy_from_slice(&4_u16.to_le_bytes());
        assert!(decode_wav(&stereo).is_err());

        let mut float = wav(&[1]);
        float[20..22].copy_from_slice(&3_u16.to_le_bytes());
        assert!(decode_wav(&float).is_err());
    }
}
