# Sound design presets

PATINGOG can export or import one profile's pitch and ADSR envelope as a standalone JSON preset.

## Version 1 format

```json
{
  "version": 1,
  "profile": "Thock",
  "design": {
    "pitch_percent": 100,
    "attack_ms": 0,
    "decay_ms": 0,
    "sustain_percent": 100,
    "release_ms": 0
  }
}
```

Supported values:

- `pitch_percent`: 50–200
- `attack_ms`, `decay_ms`, `release_ms`: 0–100
- `sustain_percent`: 0–100

Imports reject unknown versions, invalid JSON, values outside these ranges, non-regular files, symbolic links, and files larger than 4 KiB. A preset is validated before the selected profile's preferences are saved.

Exports require an absolute destination path and create a new file. Existing files are never overwritten. A preset contains only the profile identifier and synthesis settings; it does not include audio recordings, keyboard input, or personal data.

The settings remain local to the device. Previews use the selected profile's current design. While monitoring is active, new designs are pre-rendered on the runtime thread and atomically published to the audio callback without restarting the CPAL stream. Invalid designs are rejected while the previous sound remains active.
