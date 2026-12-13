# Open-source license and distribution policy

## Decision status

**Selected: MIT OR Apache-2.0.** PATINGOG-authored source code, documentation, and code examples in this repository are offered under either the MIT License or Apache License, Version 2.0, at the user’s option. The complete texts are provided in [LICENSE-MIT](../LICENSE-MIT) and [LICENSE-APACHE](../LICENSE-APACHE).

### Proposed source-code license

Use **MIT OR Apache-2.0** for PATINGOG-authored Rust source code, documentation, and code examples, subject to the scope and exclusions described in this policy.

This dual-license choice is common in the Rust ecosystem and gives downstream users a permissive option while retaining the Apache-2.0 patent grant. It must not be applied retroactively to contributions or third-party material without confirming the relevant rights.

The repository now:

1. Add complete, canonical MIT and Apache-2.0 license texts (or the project's approved dual-license representation) at the repository root.
2. Set `license = "MIT OR Apache-2.0"` in every publishable Cargo package manifest. Keep non-publishable application manifests consistent where useful.
3. Add a clear license statement and link in the README.
4. Verify that the package metadata, license files, and README all agree.
5. Review all direct and transitive dependency licenses using the lockfile and package metadata; record exceptions or incompatibilities before release.

The source-code license does not relicense third-party dependencies, recordings, artwork, fonts, logos, screenshots, or other third-party material. Existing contributions remain subject to the rights and terms under which they were submitted.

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

The README already describes PATINGOG as free and open source and documents local Cargo commands. Keep those statements accurate as the project evolves; do not imply that every third-party asset is freely redistributable.

## Contributions

Contributors must submit work they created or are authorized to contribute. By submitting a contribution, contributors confirm that they have the rights necessary for the project to distribute it under the repository's approved terms. A contribution must not include third-party code, recordings, artwork, fonts, or other assets without compatible licensing and attribution information.

Before enabling a formal Developer Certificate of Origin or Contributor License Agreement, the maintainer should choose and document that process explicitly. This proposal does not silently impose either one.

## Release checklist

- [x] Maintainer selected MIT OR Apache-2.0 for project-authored source code.
- [ ] Canonical license files are added and match all Cargo metadata and README statements.
- [ ] Direct and transitive dependency license compatibility is reviewed.
- [ ] Every bundled non-code asset has verified provenance and redistribution rights.
- [ ] No unlicensed or proprietary sound recordings are included.
- [ ] Build and core local use do not require an account, subscription, or paid service.
- [ ] Release artifacts and source-build instructions are documented and tested.

## Scope and disclaimer

This is not legal advice. It does not certify that existing dependencies or assets are license-compatible. Complete the dependency and asset audits before claiming that the entire distribution is cleared for release.
