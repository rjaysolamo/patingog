# Tracked asset provenance audit

## Snapshot and scope

This is a repository-tree inventory of tracked media files, not a legal opinion or proof of ownership. It was prepared against the `main` tree at commit `eff91336f9d66ba54d1a4417b09a20bd44139396` (2026-12-13). The recursive Git tree was complete (`truncated: false`).

The scan covered tracked image, audio, video, font, and icon file extensions and inspected the tracked `assets/` directory. It does not detect media embedded in source code, files fetched at build time, untracked local files, or assets added after this snapshot.

## Tracked media found

| Path | Type | Size | Provenance | Redistribution status |
| --- | --- | ---: | --- | --- |
| `assets/patingog.jpeg` | JPEG image | 75,891 bytes | Not recorded in repository metadata | **Unverified — maintainer review required** |

The repository also contains `assets/switch-recordings/README.md`, which reserves that directory for recordings with verified provenance. It states that no audio assets are currently bundled. No tracked WAV, MP3, OGG, FLAC, video, font, SVG, or icon-binary files were found by the extension scan at the snapshot commit.

## Required follow-up for `assets/patingog.jpeg`

Before redistribution status can be marked verified, record:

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
- [ ] Verify the provenance and redistribution rights for `assets/patingog.jpeg`.
- [ ] Review any media embedded in source code or fetched by build tooling.
- [ ] Repeat the inventory against the release commit before distribution.
