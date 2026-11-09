# Salokino

A media centre for Linux and Windows, with an Android remote-control app. The product name is recorded in [PD-002](docs/project_decision/002-product-name-and-graphic-charter.md).

* [Documentation](docs/README.md) — the source of truth, migrated from the project wiki.
* [Contributing](CONTRIBUTING.md) — how to pick an issue and follow the team conventions.

## Desktop app

The desktop app lives in `apps/desktop` (Tauri 2 + React, see [ADR-001](docs/adr/001-desktop-framework.md)).

### Prerequisites

* [rustup](https://rustup.rs) — `rust-toolchain.toml` selects a recent stable toolchain (Rust 1.90 or later).
* Node.js 24 and pnpm (`corepack enable`).
* Linux only: `sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf` (Debian/Ubuntu).
* Windows only: Microsoft C++ Build Tools and WebView2 (preinstalled on Windows 11).

### Run, test and package

```sh
pnpm install
pnpm desktop:dev     # start the app with hot reload
pnpm desktop:test    # run the frontend tests
pnpm desktop:build   # build the installer for the current OS
```

Installers are written to `target/release/bundle/`: an AppImage on Linux and an NSIS `-setup.exe` on Windows ([ADR-014](docs/adr/014-ci-and-package-delivery.md)). CI builds both on every pull request touching the desktop app and on every push to `main`; download them from the workflow run's artifacts.

### Install

* Linux: `chmod +x EpiKodi_*.AppImage && ./EpiKodi_*.AppImage`.
* Windows: run `EpiKodi_*-setup.exe` and follow the installer.

## AI usage

The team remains responsible for all delivered content, and every member must be able to explain the code. AI-generated content follows the same testing, review, repository cleanliness, security and licensing rules as other contributions. See the [AI usage convention](docs/conventions/ai-usage.md).

## Licence

Salokino is licensed under [GPL-3.0](LICENSE), as recorded in [ADR-023](docs/adr/023-repository-licence.md).
