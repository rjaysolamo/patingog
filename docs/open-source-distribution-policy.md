# Open-source license and distribution policy

## Source-code license decision

**Approved: MIT OR Apache-2.0.**

PATINGOG-authored source code is dual-licensed. Each recipient may choose either the MIT License or Apache License, Version 2.0, at their option. The complete license texts are provided in [LICENSE-MIT](../LICENSE-MIT) and [LICENSE-APACHE](../LICENSE-APACHE).

The root Cargo workspace declares `license = "MIT OR Apache-2.0"`, and each publishable workspace package inherits that value through `license.workspace = true`. The README and contribution guide identify the same terms.

This decision applies to PATINGOG-authored source code and project documentation. It does not automatically relicense third-party contributions whose authors have not granted the necessary rights, nor does it apply to third-party material or assets with separate terms. Contributions must be submitted under the repository's stated terms or clearly identify an exception before inclusion. This policy is not a substitute for confirming rights to existing contributions.

## Dependency compatibility audit

The CI dependency metadata inventory reports SPDX license expressions and license-file metadata for third-party packages in the locked root Cargo workspace. It fails when a dependency has neither metadata field.

That inventory is a screening tool, not a compatibility determination. The following work remains before release:

- Review direct and transitive dependency licenses for compatibility with the project's distribution model.
- Standalone manifest inventory coverage is complete for `platforms/*-input`, `platforms/input-manager`, and `apps/*` (PR #131). This closes coverage, not compatibility review.
- Review the actual SPDX expressions and license texts for every direct and transitive package in the locked workspace and standalone manifests; record the package, locked version, source, declared expression, reviewed license text, compatibility rationale, and reviewer decision.
- Treat missing, `NOASSERTION`, `NONE`, custom, compound, or ambiguous expressions as unresolved until their license text and distribution terms are inspected. Do not convert unknown metadata into an approval.
- Check optional features and target-specific dependencies, not only the default build graph. Record any package excluded from the shipped application and why.
- Re-run the review when `Cargo.lock`, any Cargo manifest, feature selection, or build tooling changes.

Do not claim that dependency compatibility is fully certified solely because the metadata inventory passes.

## Reproducible dependency review procedure

Run the metadata inventory workflow against the exact commit being reviewed, then capture the locked dependency graph for each workspace and standalone manifest:

```sh
cargo metadata --format-version 1 --locked --all-features
cargo tree --locked --all-features --workspace
```

For each standalone manifest, run the same commands with `--manifest-path`. Preserve the command output and commit SHA with the review record. Metadata and dependency-tree output identify packages and declared terms; they do not replace inspection of the license text or a compatibility decision. Review build scripts and build-time downloads separately because they may introduce material that is absent from the Cargo package graph.

A review is complete only when every shipped dependency and build-fetched component has a recorded decision. A green metadata-inventory workflow is necessary evidence of coverage, not evidence that every license is compatible.

## Sound recordings and other non-code assets

The source-code license does **not** automatically license recordings, artwork, fonts, screenshots, or other media.

Every redistributed audio asset must have its own auditable record containing:

- The exact asset filename and cryptographic digest.
- The creator and required attribution text.
- The original source or a verifiable provenance record.
- The exact license identifier and a copy/link to its terms.
- Confirmation that the contributor has the right to distribute the recording under that license.

A proposed default for newly contributed, original recordings is **CC BY 4.0**, only when the contributor affirmatively selects it and confirms they own or control the necessary rights. Do not relicense third-party recordings by assumption. Do not accept assets with unclear provenance, incompatible restrictions, or no redistribution permission.

The same review applies to icons, fonts, logos, screenshots, and generated media. Record each asset's source and license separately. Do not assume that a repository source-code license covers files in `assets/`.

No sample recording should be bundled until its provenance and redistribution rights have been reviewed. Existing or future asset-bearing sound packs must carry per-asset license and attribution metadata; the manifest fields alone are not proof that a license grant is valid.

## Free use and distribution

PATINGOG's intended distribution policy is:

- Core functionality remains free and open source.
- No subscription, account, telemetry service, or paid feature gate is required to build the Rust core or use its local sound engine.
- Local preferences, sound packs, and playback remain offline-first.
- Official release artifacts may be provided as a convenience; users can also build from source using the documented Rust toolchain.
- Optional hosting or community services, if ever introduced, must not make the core local application dependent on a paid service.

Do not imply that every third-party asset is freely redistributable merely because PATINGOG's source code is dual-licensed.

## Contributions

Contributors must submit work they created or are authorized to contribute. By intentionally submitting a contribution for inclusion, contributors offer that contribution under MIT OR Apache-2.0, unless they clearly state otherwise at submission. Contributions must not include third-party code, recordings, artwork, fonts, or other assets without compatible licensing and attribution information.

This repository does not currently impose a separate Developer Certificate of Origin or Contributor License Agreement. The maintainer should adopt one only through an explicit, documented decision.

## Release checklist

- [x] Maintainer selected MIT OR Apache-2.0 for PATINGOG-authored source code.
- [x] Canonical MIT and Apache-2.0 license texts added.
- [x] Root workspace and publishable package metadata aligned with the license choice.
- [x] README and contribution guide updated.
- [ ] Direct and transitive dependency license compatibility reviewed from the locked package graph and license texts.
- [x] Standalone manifest dependency inventory coverage completed (PR #131).
- [ ] Every bundled non-code asset has verified provenance and redistribution rights, including `assets/patingog.jpeg` and `assets/patingog-logo.svg`.
- [ ] No unlicensed or proprietary sound recordings are included.
- [ ] Build and core local use do not require an account, subscription, or paid service.
- [ ] Release artifacts and source-build instructions are documented and tested.

## Scope and disclaimer

This document records the project's licensing policy; it is not legal advice and does not certify that existing dependencies, contributions, or assets are license-compatible. The source-code license choice is finalized, while dependency and asset audits remain open.
