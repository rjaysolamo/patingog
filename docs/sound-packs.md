# Custom sound-pack manifests

PATINGOG's first custom-pack format supports **named synthesis presets**. A pack supplies a user-facing name and description and selects one of the built-in synthesis profiles. It does not contain executable code or arbitrary audio files.

This deliberately keeps custom presets on the existing bounded synthesis path. Version 1 is a single JSON manifest, not a ZIP/archive format. User-provided WAV decoding and arbitrary audio assets are not part of manifest version 1, so there are no embedded assets or asset-license records in this version. A future asset-bearing version must define per-file license, attribution, and provenance metadata before it can accept audio files.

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

- `open` creates the directory and rejects a non-directory or symlink at the storage root.
- `import_from` validates a bounded regular manifest and stores it as `<id>.json` using create-new semantics. Duplicate IDs never replace an installed pack.
- `list` returns valid regular JSON manifests in deterministic ID order and rejects files whose names do not match their manifest IDs.
- `export_to` writes an installed pack to a new destination and refuses to overwrite an existing file.
- `remove` accepts only a validated pack ID and removes only its matching regular manifest file.

The desktop app stores packs under the PATINGOG configuration directory in `sound-packs/`. Import and export currently use absolute file paths entered in the Custom sound packs panel. The app validates the entire manifest before adding it to the library. Selecting a custom pack previews and applies its referenced built-in synthesis profile; it does not introduce a second audio engine.

## Desktop management

Open the desktop app and use **Custom sound packs** to import, list, preview/select, export, or remove manifests. Enter an absolute source path to import and an absolute destination path to export. Export refuses to overwrite an existing file. Removing a pack deletes only its local manifest; it does not alter built-in profiles.

## Privacy and security

Custom packs never define per-key mappings. They apply only to PATINGOG's generic press/release actions. The manifest format cannot carry typed text, key identities, scan codes, scripts, remote URLs, or filesystem asset paths. No pack data is transmitted over the network.
