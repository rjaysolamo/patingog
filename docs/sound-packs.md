# Custom sound-pack manifests

PATINGOG's first custom-pack format supports **named synthesis presets**. A pack supplies a user-facing name and description and selects one of the built-in synthesis profiles. It does not contain executable code or arbitrary audio files.

This deliberately keeps custom presets on the existing bounded synthesis path. Version 1 is a single JSON manifest, not a ZIP/archive format. User-provided WAV decoding and arbitrary audio assets are not part of manifest version 1, so there are no embedded assets or asset-license records in this version. A future asset-bearing version must define per-file license, attribution, and provenance metadata before it can accept audio files.

## Built-in synthesized profiles

The built-in catalog includes twenty-eight profiles. In addition to the general mechanical and synthesized styles, the catalog includes hardware-inspired and controller-button profiles:

- **Aurora** (`aurora`): airy, glass-like tones with a rising multi-harmonic shimmer.
- **Voltage** (`voltage`): a punchy electronic pulse with a short attack transient.
- **NuPhy Halo75 V2** (`nuphy-halo75-v2`): balanced, cushioned keystrokes with a bright top-out.
- **LEOBOG HI75** (`leobog-hi75`): deep, weighty keystrokes with a firm tactile clack.
- **UHK 60** (`uhk-60`): compact, crisp mechanical taps with restrained resonance.
- **PS5 controller buttons** (`ps5-buttons`): short, clean controller-button chirps.
- **Steam Deck buttons** (`steam-deck-buttons`): firm handheld-controller clicks with a muted return.
- **Toggle switches** (`toggle-switch`): a deliberate two-stage mechanical clack.
- **Gadget buttons** (`gadget-buttons`): compact electronic ticks with a bright transient.
- **Arcade buttons** (`arcade-buttons`): punchy cabinet-button snaps with a firm return.

All built-in profiles are synthesized locally by `patingog-core`; they do not require downloaded recordings or external assets. Each supports separate press and release sounds, the existing pitch/ADSR designer, favorites, and CLI previews.

## Manifest format

A UTF-8 JSON file uses this versioned schema:

```json
{
  "version": 1,
  "id": "warm-thock",
  "name": "Warm Thock",
  "description": "A user-named thock preset",
  "profile": "thock"
}
```

- `version` must equal `1`.
- `id` is 1-48 lowercase ASCII letters or digits, with internal hyphens; it must start with a letter and end with a letter or digit.
- `name` is 1-64 bytes and cannot contain control characters.
- `description` is 1-160 bytes and cannot contain control characters.
- `profile` must name a profile supported by the installed PATINGOG version.
- Unknown fields are rejected. This prevents silently accepting unsupported asset or path fields.
- The complete JSON document is limited to 16 KiB.

## Rust API

The `patingog-sounds` crate exposes `CustomSoundPack`:

- `CustomSoundPack::parse` validates JSON in memory.
- `CustomSoundPack::read` reads a bounded regular file and validates its contents.
- `CustomSoundPack::write_new` writes a validated manifest and refuses to overwrite an existing destination.
- `audio_profile` resolves the referenced built-in synthesis profile.

The `CustomSoundPackStore` API manages an application-owned directory:

- `open` creates the directory and rejects a non-directory or symlink at the storage root. Unix regression tests cover a symlinked root.
- `import_from` validates a bounded regular manifest and stores it as `<id>.json` using create-new semantics. Duplicate IDs never replace an installed pack. Symlink sources are rejected.
- `list` returns valid regular JSON manifests in deterministic ID order and rejects files whose names do not match their manifest IDs. Symlink entries are ignored.
- `export_to` writes an installed pack to a new destination and refuses to overwrite an existing file.
- `remove` accepts only a validated pack ID and removes only its matching regular manifest file.

The desktop app stores packs under the PATINGOG configuration directory in `sound-packs/`. Import and export currently use absolute file paths entered in the Custom sound packs panel. The app validates the entire manifest before adding it to the library. Selecting a custom pack previews and applies its referenced built-in synthesis profile; it does not introduce a second audio engine.

## Desktop management

Open the desktop app and use **Custom sound packs** to import, list, preview/select, export, or remove manifests. Enter an absolute source path to import and an absolute destination path to export. Export refuses to overwrite an existing file. Removing a pack deletes only its local manifest; it does not alter built-in profiles.

## Privacy and security

Custom packs never define per-key mappings. They apply only to PATINGOG's generic press/release actions. Version 1 manifests cannot carry typed text, key identities, scan codes, scripts, remote URLs, or filesystem asset paths. The unimportable version 2 validation format may declare only restricted archive-relative WAV paths under `assets/`; it cannot declare absolute paths or choose filesystem destinations. No pack data is transmitted over the network.

## Asset-bearing manifest version 2 (validation groundwork)

The crate also exposes `SoundPackArchiveManifest` for validating the metadata of a future asset-bearing version 2 pack. Version 2 is deliberately separate from the existing version 1 named-preset manifest, so existing local packs remain compatible.

The validated manifest exposes read-only accessors for its pack ID, name, description, resolved built-in profile, and asset list. Each asset exposes its archive-relative path, encoding, declared byte length, duration, sample rate, digest, license, attribution, and provenance reference. These accessors let a future archive reader compare untrusted ZIP entries with validated metadata without making manifest fields mutable. The provenance reference is data only and is never fetched.

A version 2 manifest declares each audio file and its provenance:

```json
{
  "version": 2,
  "id": "licensed-thock",
  "name": "Licensed Thock",
  "description": "A pack with one licensed sample",
  "profile": "thock",
  "assets": [
    {
      "path": "assets/licensed-thock-down.wav",
      "format": "wav_pcm16_mono",
      "size_bytes": 12000,
      "duration_ms": 120,
      "sample_rate_hz": 48000,
      "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "license": "CC-BY-4.0",
      "attribution": "Recorded by Example Contributor",
      "source": "https://example.invalid/recording"
    }
  ]
}
```

The values above are illustrative metadata, not a real recording or license grant. A real pack must provide truthful provenance and a license that permits redistribution.

Current version 2 metadata validation enforces:

- 1-8 assets per pack; each asset is at most 128 KiB and 250 ms; aggregate declared asset size is at most 512 KiB.
- Only mono PCM16 WAV declarations, with a sample rate from 8 kHz through 192 kHz.
- Archive-relative paths restricted to `assets/<lowercase-name>.wav`; absolute paths, traversal, backslashes, duplicate paths, and unsupported filename forms are rejected.
- A 64-character lowercase SHA-256 digest, a non-empty license, attribution, and source/provenance for every asset.
- Unknown manifest fields and unknown versions are rejected.

`SoundPackAsset::validate_wav_bytes` checks the actual file length, RIFF/WAVE structure, mono PCM16 encoding, sample rate, declared duration, and SHA-256 digest against the complete WAV bytes. The crate now provides a bounded in-memory ZIP codec and a local ZIP archive store. The desktop Custom sound packs panel now manages both version 1 JSON manifests and validated version 2 ZIP archives. For archives, the panel supports import, listing, export, and removal using absolute paths. It displays the validated pack metadata and WAV asset count. It does not yet decode or preview imported WAV assets, apply them to the live audio engine, or provide a native file picker; WAV decoding and playback integration remain future work and must stay outside the real-time audio callback.
`decode_pcm16_mono_wav` converts validated PCM16 samples into normalized `f32` values. Decoding allocates a bounded sample buffer and must run before playback, never in the real-time audio callback. The desktop archive-management panel supports importing, listing, exporting, and removing validated version 2 ZIP archives. Imported WAV assets are not yet previewed or played by the live audio engine; playback integration remains future work and must stay outside the real-time audio callback.

## Licensed WAV playback roles

A version 2 archive may contain additional metadata assets, but the first desktop playback integration uses one matched press/release pair identified by the archive's stable pack ID:

- `assets/<pack-id>-down.wav`: press / bottom-out sample.
- `assets/<pack-id>-up.wav`: release / return sample.

For example, a pack with ID `licensed-thock` and profile `thock` uses `assets/licensed-thock-down.wav` and `assets/licensed-thock-up.wav`. Both paths must be declared in the same manifest and each asset must carry its own size, duration, sample rate, SHA-256 digest, license, attribution, and provenance. The manifest's profile selects which built-in synthesis profile is replaced; other built-in profiles remain synthesized.

The desktop app resolves the pair by exact manifest paths, re-verifies both WAV payloads against their declarations, and decodes them before creating an audio stream. The real-time callback uses only the already-prepared in-memory samples. If either member is missing, playback is disabled for that archive; import, listing, export, and removal remain available. The provenance `source` value is informational metadata and is never fetched.

Previewing a licensed sample opens audio output only and does not start keyboard or mouse monitoring. Using a pack with input monitoring requires the same separate keyboard or mouse privacy acknowledgement as built-in sounds. Keyboard and mouse monitoring remain independently stopped by default.

## ZIP archive codec, storage, and desktop management

The asset-bearing version 2 manifest is packaged in a ZIP container with this layout:

```text
manifest.json
assets/<asset-name>.wav
```

The ZIP is a transport container only. It cannot contain executable content, scripts, nested archives, symbolic links, or arbitrary extra files. The current library codec imports and exports the container entirely in memory; it never extracts an untrusted path to the filesystem. The desktop UI does not yet expose this version 2 library API.

### Container limits

- At most 9 file entries: one root `manifest.json` and the 1-8 assets declared by the manifest.
- No directory entries are required or accepted; paths are represented by each file entry.
- Compressed archive size: at most 1 MiB.
- Uncompressed manifest size: at most 16 KiB.
- Combined uncompressed asset size: at most 512 KiB, with each asset at most 128 KiB.
- Encrypted entries, duplicate names, and entries with Unix symlink or non-regular file types are rejected.
- Both central-directory sizes and streamed entry lengths are checked against the strict manifest and asset limits.
- Only ZIP compression method `store` (0) is currently accepted. Deflate (8) is deliberately disabled to keep the archive reader small and avoid decompression-bomb exposure.

### Import validation order

1. Reject an archive byte buffer or source file that is empty or exceeds the compressed-size limit. File-based import checks the source with `symlink_metadata` and does not follow a symlink.
2. Inspect the central directory and reject encrypted entries, duplicate entry names, non-ASCII or unexpected entry paths, absolute paths, backslashes, traversal components, and non-regular entries.
3. Require exactly one root `manifest.json`; parse it with the version 2 validator and enforce the manifest byte limit.
4. Require a one-to-one match between declared asset paths and archive entries. Reject missing assets, undeclared extra entries, duplicate paths, and case-folding collisions.
5. Read each stored asset into a bounded in-memory buffer. Enforce the per-file size limit and compare the actual byte count with the central-directory size; aggregate size is also bounded by the validated manifest declarations.
6. Verify the actual byte count and SHA-256 digest against the manifest. Decode WAV data outside the audio callback and verify mono PCM16 format, sample rate, and duration against the declarations.
7. The local store writes the validated ZIP bytes under the validated pack ID using a same-directory temporary file and atomic no-overwrite hard link. It does not extract archive paths. A failed validation or staging operation leaves the existing store entry unchanged.
8. Keep import offline. The `source` field is provenance metadata only and must never trigger a network request.

An archive that fails any step must leave the existing sound-pack store unchanged. The importer must not execute or load code from a pack. These checks describe the current library-level codec and storage boundary. The desktop UI already supports archive import, listing, export, and removal, and the audio crate exposes bounded PCM16 WAV decoding. Imported archive samples are not yet wired into the desktop preview or live keyboard playback path; physical-device playback validation also remains outstanding.

### Current library API

- `export_archive` validates every supplied WAV against the manifest and emits only stored ZIP entries.
- `import_archive` validates the complete archive in memory, rejects undeclared or missing files, verifies each WAV SHA-256, and returns the manifest plus asset bytes without filesystem extraction.
- `CustomSoundPackStore::import_archive_bytes` / `import_archive_from` install validated archives without replacing an existing ID.
- `list_archives`, `export_archive_to`, and `remove_archive` operate on installed `.zip` archives. Version 1 JSON methods remain unchanged and compatible.
