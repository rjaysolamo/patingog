# Tracked asset provenance audit

## Snapshot and scope

This is a repository-tree inventory of tracked media files, not a legal opinion or proof of ownership. It was prepared against the `main` tree at commit `eff91336f9d66ba54d1a4417b09a20bd44139396` (2026-12-13). The recursive Git tree was complete (`truncated: false`).

The scan covered tracked image, audio, video, font, and icon file extensions and inspected the tracked `assets/` directory. It does not detect media embedded in source code, files fetched at build time, untracked local files, or assets added after this snapshot.

## Tracked media found

| Path | Type | Size | Provenance | Redistribution status |
| --- | --- | ---: | --- | --- |
| `assets/patingog.jpeg` | JPEG image | 75,891 bytes | Not recorded in repository metadata | **Unverified — maintainer review required** |
| `assets/patingog-logo.svg` | SVG vector logo | 3850 bytes | Recovered from closed, unmerged branding PR #71; original project-branded vector artwork, but creator/rights record is not present in repository metadata | **Unverified — maintainer review required** |

The repository also contains `assets/switch-recordings/README.md`, which reserves that directory for recordings with verified provenance. It states that no audio assets are currently bundled. The SVG logo was restored after the original snapshot from closed PR #71. No tracked WAV, MP3, OGG, or FLAC audio assets, video, or font files were found in the current tree.

## Required follow-up for image assets

Before redistribution status can be marked verified, record for both `assets/patingog.jpeg` and `assets/patingog-logo.svg`:

- Who created or supplied the image.
- Whether it is original work or derived from third-party material.
- The applicable license or written permission and required attribution.
- Confirmation that the project may distribute it in source archives and release artifacts.

Do not infer an image license from the repository's MIT OR Apache-2.0 source-code license.

## Maintenance rule

Repeat this inventory whenever tracked media changes and before each public release. For every newly added non-code asset, record its exact path, creator, source, license, attribution, and redistribution permission. Keep audio recording provenance in the dedicated recording-library workflow. A missing record means **unverified**, not automatically permitted.

## Status

- [x] Snapshot the complete tracked Git tree.
- [x] Identify tracked media by extension and inspect the `assets/` directory.
- [ ] Verify the provenance and redistribution rights for `assets/patingog.jpeg` and `assets/patingog-logo.svg`.
- [ ] Review any media embedded in source code or fetched by build tooling.
- [ ] Repeat the inventory against the release commit before distribution.
