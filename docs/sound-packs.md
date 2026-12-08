# Custom sound-pack manifests

PATINGOG's first custom-pack format supports **named synthesis presets**. A pack supplies a user-facing name and description and selects one of the built-in synthesis profiles. It does not contain executable code or arbitrary audio files.

This deliberately keeps custom presets on the existing bounded synthesis path. User-provided WAV decoding and arbitrary audio assets are not part of manifest version 1.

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

The caller is responsible for choosing an application-owned storage directory and for handling duplicate pack IDs. Importers should validate a manifest completely before making it visible to users.

## Privacy and security

Custom packs never define per-key mappings. They apply only to PATINGOG's generic press/release actions. The manifest format cannot carry typed text, key identities, scan codes, scripts, remote URLs, or filesystem asset paths. No pack data is transmitted over the network.
