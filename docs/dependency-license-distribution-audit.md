# Dependency license and distribution audit

## Scope and evidence

This review distinguishes the root workspace lockfile from the separately resolved manifests included by the dependency-license metadata job. The CI job enumerates these manifests:

- `Cargo.toml`
- `platforms/input-manager/Cargo.toml`
- `platforms/linux-input/Cargo.toml`
- `platforms/macos-input/Cargo.toml`
- `platforms/windows-input/Cargo.toml`
- `apps/patingog-desktop/Cargo.toml`
- `apps/patingog-listener/Cargo.toml`

The committed root `Cargo.lock` contains 108 package entries: six PATINGOG workspace packages and 102 registry-sourced packages. That count describes the root workspace graph only. Six additional manifests are declared as independent Cargo workspaces (`[workspace]`) and have no committed `Cargo.lock` in the repository tree: the input manager, Linux/macOS/Windows adapters, desktop app, and listener. CI currently runs `cargo metadata` for those manifests without `--locked`, so their resolved third-party versions can change as registry releases change. Their package graphs are not included in the 102-package root-lockfile count. Target-specific packages must be included even when unused on the current CI host.

This is a source-tree audit record, not a legal opinion. The existing CI inventory proves only that third-party package metadata declares an SPDX license expression or a license file. It does not establish that the license text was inspected, that the expression is accurate, or that redistribution obligations are satisfied.

## Direct third-party dependencies observed

| Manifest | Direct third-party dependencies |
| --- | --- |
| `crates/patingog-core/Cargo.toml` | `anyhow` |
| `crates/patingog-sounds/Cargo.toml` | `sha2`, `zip`, `anyhow`, `serde`, `serde_json` |
| `crates/patingog-audio/Cargo.toml` | `anyhow`, `cpal` |
| `crates/patingog-input/Cargo.toml` | `anyhow` |
| `crates/patingog-runtime/Cargo.toml` | `anyhow` |
| `apps/patingog-cli/Cargo.toml` | `anyhow` |
| `apps/patingog-desktop/Cargo.toml` | `anyhow`, `directories`, `dioxus`, `serde`, `serde_json`, `futures-timer`, `katang-easing`, `katang-style` |
| `apps/patingog-listener/Cargo.toml` | `anyhow` |
| `platforms/input-manager/Cargo.toml` | `anyhow` |
| `platforms/linux-input/Cargo.toml` | `anyhow`, `evdev` |
| `platforms/macos-input/Cargo.toml` | `anyhow`, target-specific `core-foundation`, `core-graphics` |
| `platforms/windows-input/Cargo.toml` | `anyhow`, target-specific `windows-sys` |

The lockfile also includes transitive dependencies and platform-specific packages for Windows, macOS, Android, and WebAssembly. The list above is not a substitute for reviewing every locked registry package.

## Compatibility decision

**Status: not yet approved.** No package is marked compatible solely because its Cargo metadata contains a license expression. The 102 registry packages in the root lockfile are only the root-workspace scope; the independent manifests add separately resolved package graphs that are not yet pinned. A complete decision still requires a version-matched review of every registry package across all supported lockfiles, including:

1. First make each independently resolved manifest reproducible (for example, commit and enforce a lockfile for each distributable application/adapter, or deliberately consolidate it into the root workspace). Then retrieve the exact crate source/archive for every name and version in each resulting lockfile.
2. Compare its normalized Cargo license expression and any `license-file` with the actual included license and notice files.
3. Resolve SPDX expressions correctly: `OR` is an alternative grant; `AND` requires satisfying both licenses.
4. Record attribution, notice, source-offer, patent, copyleft, and redistribution conditions that apply to the way PATINGOG ships each dependency.
5. Review build scripts and native/system components separately where they introduce bundled or fetched third-party material.
6. Record exceptions and the reviewer/date; do not silently allow unknown, missing, or ambiguous licenses.

The existing metadata workflow should remain a discovery/reporting mechanism, not be described as legal compatibility enforcement. Do not add a broad allowlist or claim that all dependencies are cleared until the exact locked versions and license texts have been checked.

## Non-code assets and fetched material

The repository's source-code license does not grant rights to third-party images, recordings, fonts, screenshots, or other media.

- `assets/patingog.jpeg`: creator, source, license, attribution, and redistribution permission remain unverified.
- `assets/patingog-logo.svg`: creator, source, license, attribution, and redistribution permission remain unverified. The current tracked file must be inspected at the release commit; the previous asset snapshot is not proof of its current contents or rights.
- `assets/switch-recordings/`: its README states that no audio assets are bundled and prohibits adding recordings until redistribution rights are verified.
- Media embedded in source code and media fetched by build tooling have not yet been conclusively ruled out. The tracked-file extension inventory alone cannot establish their absence.

Before each release, repeat the tracked-media inventory and inspect source/build configuration for embedded or fetched media. Record evidence for every distributable asset; missing evidence means **unverified**, not permitted.

## Distribution promise

PATINGOG-authored source code is offered under MIT OR Apache-2.0. Core local functionality is intended to remain free and open source without an account, subscription, telemetry service, or paid feature gate. This statement does not override third-party dependency licenses or asset rights.

## Checklist

- [x] Identify all Cargo manifests covered by the repository metadata inventory.
- [x] Count locked packages and separate workspace packages from registry packages.
- [x] Record direct dependencies and target-specific dependencies from the manifests.
- [ ] Pin dependency resolution for the six standalone manifests (or consolidate them into the root workspace) and make CI enforce the resulting lockfiles.
- [ ] Inspect actual license texts for every registry package in every supported lockfile; the current root lockfile alone contains 102 registry package entries.
- [ ] Record package-by-package compatibility and required notices/attributions.
- [ ] Review build scripts and native/system components for bundled or fetched third-party material.
- [ ] Verify creator, source, license, attribution, and redistribution rights for the JPEG and SVG assets.
- [x] Scan tracked Rust source and Cargo manifests for embedded or source-fetched media.
- [ ] Inspect third-party crate build scripts, external build tooling, and release artifacts for fetched or bundled media.
- [ ] Re-run the audit against the exact release commit.

## Source and build-configuration media scan (2026-12-20)

A recursive, non-truncated Git tree scan was performed against `main` at commit `a677ebd69c075651b87ac9af5cdf1463cd88ec0f`. The tree contained 131 entries, including 20 Rust source files and 13 Cargo manifests.

Observed in the inspected repository tree and source:

- No tracked `build.rs` file was present.
- None of the 13 Cargo manifests declared a `build` script or a `[build-dependencies]` section.
- No Git- or path-sourced dependency declaration was found in those manifests; the locked third-party graph is registry-sourced.
- A source scan of all 20 Rust files found no `include_bytes!` or `include_str!` asset embedding.
- No external media download/client call was found in the Rust source. The only URL literals in Rust source are `https://example.invalid/recording` placeholders used by sound-pack fixtures/tests.
- The macOS adapter invokes the system `open` command only to display the user's Input Monitoring settings; it is not a media fetch.
- The tracked `assets/` tree contains the JPEG, the current one-newline SVG file, and the switch-recordings README. No tracked audio, video, or font files were found by the tree inventory.

**Scope limitation:** this is a source-tree and manifest scan, not proof that the complete build is free of fetched third-party material. The exact source archives and build scripts of all 102 registry packages, external toolchain installers/actions, and the release artifact contents have not been audited for bundled or downloaded media. Keep the build-tool media item open until those inputs are separately reviewed. This scan does not verify the JPEG's rights or approve any dependency license.
