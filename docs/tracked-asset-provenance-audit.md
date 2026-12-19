# Tracked asset provenance audit

## Snapshot and scope

This is a repository-tree inventory of tracked media files, not a legal opinion or proof of ownership. It was prepared against the complete `main` tree at commit `859a2d7cd7098daf22a630321aad1ac8481a3b69` (2026-12-14), after the logo restoration in PR #110. The recursive Git tree was complete (`truncated: false`).

The scan covered tracked image, audio, video, font, and icon file extensions and inspected the tracked `assets/` directory. It does not detect media embedded in source code, files fetched at build time, untracked local files, or assets added after this snapshot.

## Tracked media found

| Path | Type | Size | Provenance | Redistribution status |
| --- | --- | ---: | --- | --- |
| `assets/patingog.jpeg` | JPEG image | 75,891 bytes | Not recorded in repository metadata | **Unverified — maintainer review required** |
| `assets/patingog-logo.svg` | SVG vector logo | 3850 bytes | Recovered from closed, unmerged branding PR #71; original project-branded vector artwork, but creator/rights record is not present in repository metadata | **Unverified — maintainer review required** |

The repository also contains `assets/switch-recordings/README.md`, which reserves that directory for recordings with verified provenance. It states that no audio assets are currently bundled. The SVG logo from closed PR #71 is included in this snapshot; its creator and redistribution rights remain unverified. No tracked WAV, MP3, OGG, or FLAC audio assets, video, or font files were found in the current tree.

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


## Current-tree recheck (2026-12-19)

The earlier table above is a historical snapshot from 2026-12-14, not a statement about the current file bytes. A recheck of the current `main` tree found:

- `assets/patingog.jpeg` is still tracked; its creator, source, license, attribution, and redistribution permission remain unverified.
- `assets/patingog-logo.svg` is currently a one-newline file, not the 3,850-byte vector artwork described by the historical snapshot. It contains no SVG markup at this revision. This does not establish the provenance or rights of any earlier logo artwork, and it should not be described as a currently bundled usable logo.
- The switch-recordings README still states that no audio recordings are bundled and that recordings must not be added without verified redistribution rights.

The repository tree and source/build scan still need a release-candidate recheck. In particular, extension-based media inventories do not rule out embedded data or build-time downloads. Keep those checklist items open until inspected and recorded.
