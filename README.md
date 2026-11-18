# Salokino

A media centre for Linux and Windows, with an Android remote-control app. The product name is recorded in [PD-002](docs/project_decision/002-product-name-and-graphic-charter.md).

* [Documentation](docs/README.md) — the source of truth, migrated from the project wiki.
* [Contributing](CONTRIBUTING.md) — how to pick an issue and follow the team conventions.

## Desktop app

The desktop app lives in `apps/desktop` (Tauri 2 + React, see [ADR-001](docs/adr/001-desktop-framework.md)).

### Prerequisites

* [rustup](https://rustup.rs) — `rust-toolchain.toml` selects a recent stable toolchain (Rust 1.90 or later).
* Node.js 24 and pnpm (`corepack enable`).
* Ubuntu LTS: `sudo apt install build-essential libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf libmpv-dev`.
* Windows 11: [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the "Desktop development with C++" workload. WebView2 is preinstalled. Then, from the repository root, run `powershell -ExecutionPolicy Bypass -File scripts/setup-libmpv.ps1` to download libmpv.
* Linux cross-building the Windows installer: `sudo apt install nsis lld llvm` (Ubuntu), then `rustup target add x86_64-pc-windows-msvc` and `cargo install --locked cargo-xwin`. The Windows libmpv files must also be in `apps/desktop/src-tauri/lib/windows/`, as set up by `scripts/setup-libmpv.ps1`.

### Run, test and package

The same commands work in a Bash terminal on Ubuntu and in PowerShell on Windows, from the repository root:

```sh
pnpm install                  # once, after cloning
pnpm desktop:dev              # open the app window with hot reload
pnpm desktop:test             # run the frontend tests
pnpm desktop:build            # build the installer for the current OS
pnpm desktop:build:appimage   # Linux only: build the AppImage
pnpm desktop:build:nsis       # Windows only: build the NSIS -setup.exe
pnpm desktop:build:nsis:crossplatform  # Linux: cross-compile the NSIS -setup.exe
```

The first `pnpm desktop:dev` compiles the Rust backend, which takes a few minutes.

Installers are written to `target/release/bundle/`: an AppImage on Linux and an NSIS `-setup.exe` on Windows ([ADR-014](docs/adr/014-ci-and-package-delivery.md)). Cross-compiled Windows installers are written to `target/x86_64-pc-windows-msvc/release/bundle/nsis/`. CI builds appimage and nsis on every pull request touching the desktop app and on every push to `main`; download them from the workflow run's artifacts.

### Product name

The product name ([PD-002](docs/project_decision/002-product-name-and-graphic-charter.md)) is set only in `apps/desktop/src-tauri/tauri.conf.json`: `productName` (`Salokino`: window title, installer name, the name shown on the home screen) and `identifier` (`com.salokino.desktop`, its reverse-domain form). Change both there to rename the desktop app.

### Install

* Linux: `chmod +x Salokino_*.AppImage && ./Salokino_*.AppImage`.
* Windows: run `Salokino_*-setup.exe` and follow the installer.

To test playback, drop video files in the `videos` folder, then click Refresh in the app. The app shows the folder path on screen:

* Linux: next to the AppImage file, created on first launch.
* Windows: in the install folder, next to `Salokino.exe` (`%LOCALAPPDATA%\Salokino\videos` by default), created by the installer.

## AI usage

The team remains responsible for all delivered content, and every member must be able to explain the code. AI-generated content follows the same testing, review, repository cleanliness, security and licensing rules as other contributions. See the [AI usage convention](docs/conventions/ai-usage.md).

## Licence

Salokino is licensed under [GPL-3.0](LICENSE), as recorded in [ADR-023](docs/adr/023-repository-licence.md).
