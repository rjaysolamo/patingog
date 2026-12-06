# PATINGOG

**Mechanical sounds. Software freedom.**

PATINGOG is a free, open-source, Rust-powered mechanical keyboard sound engine for macOS, Windows, and Linux. It brings customizable mechanical typing sounds to ordinary keyboards.

> Project status: repository tooling and documentation are being established. Cross-platform input and audio features are not implemented yet.

## Project goals

- Play responsive, configurable keyboard sounds.
- Provide switch-inspired sound profiles and user-created sound packs.
- Keep the core engine reusable by Rust applications and developers.
- Support macOS, Windows, and Linux through platform-specific input adapters.
- Avoid collecting or transmitting typed text. Process only the minimum key-event data required for sound playback.
- Remain free and open source.

## Repository structure

```text
.
├── .devcontainer/       # Reproducible Rust development environment
├── .github/             # Actions, issue/PR templates, and GitHub configuration
├── docs/                # Architecture, development, CI/CD, and release docs
├── skills/              # Reusable guidance for contributors and coding agents
├── crates/              # Reusable Rust libraries (planned)
├── platforms/           # OS-specific integrations (planned)
├── apps/                # Desktop application (planned)
├── AGENTS.md            # Instructions for coding agents
├── CONTRIBUTING.md
├── CODE_OF_CONDUCT.md
├── SECURITY.md
└── README.md
```

## Getting started

The Rust workspace and application crates will be introduced with the first implementation milestone. See [Development](docs/development.md) for the planned toolchain and workflow.

## Documentation

- [Project architecture](docs/architecture.md)
- [Development setup](docs/development.md)
- [CI/CD and releases](docs/ci-cd.md)
- [Reusable contributor skills](skills/)
- [Security policy](SECURITY.md)
- [Contributing](CONTRIBUTING.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)

## License

The project license will be finalized and added before the first source-code release.
