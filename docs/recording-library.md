# Mechanical switch recording library

PATINGOG may bundle authentic mechanical-switch recordings only when the contributor can document both the recording's provenance and the right to redistribute it with PATINGOG. No recording is included by this change: the repository currently has no verified recording contribution, and an empty catalog is safer than shipping audio with unclear rights.

## Recording specification

Use the [recording contribution template](recording-contribution-template.md) for each proposed switch pair. A contribution is incomplete until its provenance, permission evidence, exact license, attribution, and measured audio properties are recorded.

Each switch contribution is a matched pair:

- `down.wav`: one isolated switch press / bottom-out event.
- `up.wav`: one isolated switch release / return event.

Capture requirements:

- Record a single physical switch per take, with no speech, music, keyboard typing, or identifying background audio.
- Record at 48 kHz, mono, 24-bit PCM WAV. Keep an untouched source master outside the distributable asset directory.
- Keep each trimmed event between 10 ms and 1,000 ms. Retain the complete mechanical transient and natural decay; do not gate or denoise away switch character.
- Keep each distributable WAV at or below 256 KiB. Reject rather than silently resample or truncate an over-limit file.
- Remove only leading/trailing silence that is clearly unrelated to the mechanical event. Record any trimming or gain change in the contribution metadata.
- Preserve a source master and produce a separate playback derivative. Peak-normalize the derivative conservatively to no higher than -6 dBFS; do not apply compression, limiting, or noise reduction as part of asset preparation.
- Listen to both files and verify they contain the intended isolated event before submitting.

The audio engine must load and validate samples before playback starts, convert them to the engine's playback representation outside the real-time callback, and keep prepared sample data available for the lifetime of playback. The callback must not open files, decode WAV data, allocate, or perform filesystem work. Built-in synthesized profiles remain the fallback and must remain selectable when no recording catalog is installed.

## Required provenance record

Every proposed switch pair must include a metadata record containing all fields below. A missing field blocks bundling.

| Field | Required value |
| --- | --- |
| `id` | Stable lowercase identifier |
| `switch_name` | Exact manufacturer/model or clearly labeled generic description |
| `manufacturer` | Manufacturer, or `unknown` |
| `contributor` | Recording creator's name or approved handle |
| `recorded_at` | ISO 8601 date |
| `recording_setup` | Microphone, interface, placement/distance, and room notes |
| `source_url` | Public source or contribution reference, if available |
| `permission_evidence` | Link or repository record proving permission to redistribute |
| `license_spdx` | SPDX identifier for the recording, not merely the source-code license |
| `attribution` | Exact attribution text required by the license |
| `down_file` / `up_file` | Relative paths to the paired WAV files |
| `sample_rate_hz` / `channels` / `bit_depth` | Actual technical properties |
| `down_duration_ms` / `up_duration_ms` | Measured durations |
| `processing` | Trimming and gain changes applied to playback derivatives |

A contributor must explicitly grant the project permission to distribute the recordings under the stated license. A source URL or a license label alone is not proof that the contributor owns the recording or can grant those rights. Do not infer an audio license from the repository's source-code license.

## Review and acceptance

Before a pair can enter the bundled catalog, a maintainer must:

1. Confirm the contributor created the recording or has written authority to license it.
2. Verify the license permits redistribution in source and compiled application releases, and record required attribution.
3. Check that the two files are valid PCM WAV, mono, 48 kHz, 24-bit, within duration and file-size limits.
4. Listen for clipping, unrelated audio, accidental speech, and destructive processing.
5. Verify that the metadata matches the files and that the license/provenance record is committed with them.
6. Confirm the audio is loaded and prepared before the real-time callback is used.

Do not extract, copy, convert, or redistribute Keeby recordings or other proprietary recordings without explicit redistribution permission. Do not add a recording to a release while its rights are uncertain.

## Catalog status

The `assets/switch-recordings/` directory intentionally contains no audio files yet. It is a placeholder for reviewed contributions only. Synthesized profiles in `patingog-core` and `patingog-sounds` remain the built-in sound library and are unaffected by this specification.
