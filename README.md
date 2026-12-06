# PATINGOG

**Mechanical sounds. Software freedom.**

PATINGOG is a free, open-source, Rust-powered mechanical keyboard sound engine for macOS, Windows, and Linux. It brings customizable mechanical typing sounds to ordinary keyboards.

> Project status: foundation and repository tooling are being established. Cross-platform input and audio features are not implemented yet.

## Project goals

- Play responsive, configurable keyboard sounds.
- Provide switch-inspired sound profiles and user-created sound packs.
- Keep the core engine reusable by Rust applications and developers.
- Support macOS, Windows, and Linux through platform-specific input adapters.
- Avoid collecting or transmitting typed text. Input handling should process key events only.
- Remain free and open source.

## Repository layout

```text
.
├── .devcontainer/       # Reproducible development container
├── .github/             # CI/CD, issue/PR templates, and contributor skills
├── docs/                # Architecture, development, and release documentation
├── crates/              # Reusable Rust libraries (planned)
├── platforms/           # OS-specific integrations (planned)
├── apps/                # Desktop application (planned)
├── CONTRIBUTING.md
├── CODE_OF_CONDUCT.md
└── README.md
```

## Getting started

The Rust workspace and application crates will be introduced with the first implementation milestone. See [Development](docs/development.md) for the planned toolchain and workflow.

## Documentation

- [Project architecture](docs/architecture.md)
- [Development setup](docs/development.md)
- [CI/CD and releases](docs/ci-cd.md)
- [Security policy](SECURITY.md)
- [Contributing](CONTRIBUTING.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)

## License

PATINGOG is intended to be dual-licensed under MIT OR Apache-2.0. License files will be added before the first source-code release.
