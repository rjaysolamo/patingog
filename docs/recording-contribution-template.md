# Mechanical switch recording contribution

Copy this file into your contribution and complete every section. A maintainer
must review the recording and redistribution rights before any audio is merged
or bundled.

## Contributor

- Contributor name or approved handle:
- Contact method for rights clarification:
- Date submitted (ISO 8601):
- Confirmation that I created these recordings or have written authority to
  license them:

## Switch and recording details

- Stable lowercase switch ID:
- Manufacturer:
- Exact switch model or generic description:
- Switch type (linear, tactile, clicky, or other):
- Recording date (ISO 8601):
- Microphone:
- Audio interface / recorder:
- Microphone placement and distance:
- Room / environment notes:
- Other relevant recording setup details:

## Files

| Event | Relative path | Format | Sample rate | Channels | Bit depth | Duration |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| Press / bottom-out | `assets/switch-recordings/<id>/down.wav` | WAV PCM | 48,000 Hz | 1 | 24-bit master / 16-bit playback derivative | |
| Release / return | `assets/switch-recordings/<id>/up.wav` | WAV PCM | 48,000 Hz | 1 | 24-bit master / 16-bit playback derivative | |

- SHA-256 of distributable `down.wav`:
- SHA-256 of distributable `up.wav`:
- Processing applied to the playback derivatives:
- Confirmation that the files contain no speech, music, or unrelated identifying
  background audio:

Keep source masters separate from the distributable playback derivatives. Do
not silently resample, truncate, gate, denoise, compress, or limit the source.
Document every change made to the derivatives.

## Provenance and license

- Original source or contribution reference:
- Written permission evidence (link or repository record):
- Recording license (exact SPDX identifier where available):
- License text or authoritative license URL:
- Required attribution text:
- Any restrictions or notices required by the license:
- Confirmation that the license permits redistribution in source and compiled
  application releases:

A URL or license name by itself does not prove that you own the recording or
have authority to grant redistribution rights. Do not select a license on
behalf of another creator.

## Contributor declaration

I confirm that:

- [ ] I created these recordings or have authority from the rights holder to
  contribute them.
- [ ] The provenance and license information above is accurate.
- [ ] The license permits PATINGOG to redistribute the files in source and
  compiled releases.
- [ ] I have disclosed all third-party material and restrictions.
- [ ] The recordings contain no speech, music, personal information, or
  identifying background audio.
- [ ] I understand that a maintainer may reject the contribution if rights,
  audio quality, or metadata cannot be verified.

Name / approved handle:

Date:

## Maintainer review

- [ ] Rights holder and permission evidence verified.
- [ ] License compatibility and attribution reviewed.
- [ ] Both files listened to and checked for clipping / unrelated audio.
- [ ] File format, sample rate, channels, bit depth, and duration verified.
- [ ] Playback derivatives meet the repository's size and loudness limits.
- [ ] Metadata and SHA-256 digests match the committed files.
- [ ] Runtime loading is performed before playback; no decoding occurs in the
  real-time callback.

Maintainer:

Review date:

Decision and notes:
