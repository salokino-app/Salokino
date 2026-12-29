# Salokino

A media centre for Linux and Windows, with an Android remote-control app. The product name is recorded in [PD-002](docs/project_decision/002-product-name-and-graphic-charter.md).

* [Documentation](docs/README.md) — the source of truth, migrated from the project wiki.
* [Contributing](CONTRIBUTING.md) — how to pick an issue and follow the team conventions.

## Run all tests

From the repository root, install the [desktop prerequisites](#prerequisites) and fetch the dependencies once while online:

```sh
pnpm install --frozen-lockfile
cargo fetch --locked
```

Run `pnpm test` to execute all three suites in order. The command stops at the first failure and returns a nonzero exit status. The tests can run offline with loopback enabled for the Rust mock HTTP server.

| Suite | Run individually | Example tests |
| --- | --- | --- |
| Rust | `cargo test --workspace` | [AppInfo serialization](apps/desktop/src-tauri/src/commands.rs), [mock metadata request](apps/desktop/src-tauri/tests/metadata.rs) |
| Desktop (Vitest) | `pnpm desktop:test` | [React component](apps/desktop/src/App.test.tsx) |
| Mobile (Jest) | `pnpm --filter mobile-app test --runInBand` | [React Native component](apps/mobile/__tests__/App.test.tsx) |

## Lint and format

Run every static check from the repository root:

```sh
pnpm lint           # run all static checks
pnpm lint:format    # check formatting with Oxfmt
pnpm lint:js        # Oxlint + tsc --noEmit for desktop and mobile
pnpm lint:rust      # rustfmt + Clippy
pnpm lint:android   # Android Lint through Gradle
pnpm format         # rewrite files with Oxfmt + rustfmt
```

`pnpm lint` needs the Rust toolchain, Node.js with pnpm, JDK 25, and the Android SDK packages listed in [Set up the Android tools](#set-up-the-android-tools). The JavaScript and Rust checks run without the Android SDK. See [ADR-024](docs/adr/024-javascript-linting-and-formatting-with-oxc.md) for the tool choice.

## Continuous integration

Every pull request to `main` and every push to `main` runs `pnpm lint` and `pnpm test` on Linux and Windows, and uploads the Android debug APK as the `android-debug-apk` artifact. See [ADR-014](docs/adr/014-ci-and-package-delivery.md).

## Desktop app

The desktop app lives in `apps/desktop` (Tauri 2 + React, see [ADR-001](docs/adr/001-desktop-framework.md)).

### Prerequisites

* [rustup](https://rustup.rs) — `rust-toolchain.toml` selects a recent stable toolchain (Rust 1.92 or later).
* Node.js 24 and pnpm (`corepack enable`).
* Ubuntu 24.04 LTS or later (Ubuntu 22.04's libmpv is too old: the app starts but cannot play): `sudo apt install build-essential libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf libmpv-dev`.
* Windows 11: [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the "Desktop development with C++" workload. WebView2 is preinstalled. Then, from the repository root, run `powershell -ExecutionPolicy Bypass -File scripts/setup-libmpv.ps1` to download libmpv.
* Linux cross-building the Windows installer: `sudo apt install nsis lld llvm p7zip-full` (Ubuntu), then `rustup target add x86_64-pc-windows-msvc` and `cargo install --locked cargo-xwin`. Then run `scripts/setup-libmpv.sh` to download the Windows libmpv into `apps/desktop/src-tauri/lib/windows/`.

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

### Optional configuration

You can run, test, and package the desktop app without a `.env` file. The root [`.env.example`](.env.example) lists `TMDB_API_KEY` for optional movie and TV metadata enrichment. The current app does not read this key. If you need a real key while developing the integration, keep it in a local `.env` file, which Git ignores.

### Product name

The product name ([PD-002](docs/project_decision/002-product-name-and-graphic-charter.md)) is set only in `apps/desktop/src-tauri/tauri.conf.json`: `productName` (`Salokino`: window title, installer name, the name shown on the home screen) and `identifier` (`com.salokino.desktop`, its reverse-domain form). Change both there to rename the desktop app.

### Install

* Linux: `chmod +x Salokino_*.AppImage && ./Salokino_*.AppImage`. The AppImage needs glibc 2.39 or later (Ubuntu 24.04, Debian 13, Fedora 40).
* Windows: run `Salokino_*-setup.exe` and follow the installer.

To test playback, drop video files in the `videos` folder, then click Refresh in the app. The app shows the folder path on screen:

* Linux: next to the AppImage file, created on first launch.
* Windows: in the install folder, next to `Salokino.exe` (`%LOCALAPPDATA%\Salokino\videos` by default), created by the installer.

## Android app

The Android remote lives in `apps/mobile`. It supports **Android 7.0 (API 24) and newer**.

### Set up the Android tools

Use Node 24.3 or newer in the 24.x line and the repository's pnpm version.
Install JDK 25 for the Gradle daemon and JDK 17 for the React Native app's compilation toolchain.
In Android Studio's SDK Manager, install Android SDK Platform 37.0, Build-Tools 37.0.0,
Platform-Tools, NDK 27.1.12297006, and CMake 3.22.1. For the emulator, also install
Android Emulator and a phone system image compatible with your computer.
Set `JAVA_HOME` to JDK 25 and `ANDROID_HOME` to the SDK Manager's Android SDK Location.
Add the SDK's `platform-tools` directory to your PATH. Verify `java -version` and
`adb version` in the terminal where you will run Gradle. From `apps/mobile/android`,
run `./gradlew -q javaToolchains` (PowerShell: `.\gradlew.bat -q javaToolchains`)
and check that Gradle lists a JDK with language version 17.
[React Native environment setup](https://reactnative.dev/docs/set-up-your-environment)

### Run on an emulator

1. In Android Studio, open **Device Manager → Create Virtual Device**, select a Pixel phone and an API 37 system image, then start it and wait for the Android home screen.
2. From the repository root, run `pnpm install --frozen-lockfile`, then `pnpm --filter mobile-app start`. Leave this terminal open so Metro can serve JavaScript.
3. In a second terminal at the repository root, run `adb devices -l`. With just the emulator listed as `device`, run `pnpm --filter mobile-app android --no-packager`. Gradle builds and installs the debug APK, and the app opens to **Salokino Remote**. If Android prompts for nearby-device access, tap **Allow** so the debug app can reach Metro.
4. Edit the title in `apps/mobile/src/strings.ts` and save to see Fast Refresh. Restore it before running the component test.

### Test

Run `pnpm --filter mobile-app test --runInBand` for the Jest component test and
`pnpm --filter mobile-app exec tsc --noEmit` for TypeScript. Both run without a device.
To build the debug APK on its own, run `./gradlew :app:assembleDebug` from
`apps/mobile/android` (use `.\gradlew.bat :app:assembleDebug` in PowerShell).
The APK is written to `apps/mobile/android/app/build/outputs/apk/debug/app-debug.apk`.

### End-to-end tests

Journeys are [Maestro](https://maestro.mobile.dev) flows in `apps/mobile/.maestro/`
([ADR-013](docs/adr/013-testing-and-quality-tools.md)). CI does not run them yet, and the first flow,
`launch.yaml`, has not been run on an emulator or a device yet.

Prerequisites:

* Java 17 or newer and `adb` on your PATH.
* The [Maestro CLI](https://docs.maestro.dev/getting-started/installing-maestro) (`maestro --version`).
* A running emulator or a connected device, with the app installed and Metro running
  (follow [Run on an emulator](#run-on-an-emulator); a debug APK loads its JavaScript from Metro).

From the repository root, run `pnpm --filter mobile-app e2e`. When a step fails, Maestro reports it
and saves logs and screenshots under `~/.maestro/tests/`.

#### Journeys that use local test services

Run the test service on your computer, never a public one. The emulator and device reach it through
`adb reverse`, which makes a port of your computer available as `127.0.0.1` on Android:

```sh
adb reverse tcp:8080 tcp:8080
maestro test -e SERVICE_URL=http://127.0.0.1:8080 apps/mobile/.maestro
```

A flow reads the value as `${SERVICE_URL}`, for example in `inputText`. Plain HTTP works only in
debug builds. The app does not connect to any service yet, so no flow uses this today.

## AI usage

The team remains responsible for all delivered content, and every member must be able to explain the code. AI-generated content follows the same testing, review, repository cleanliness, security and licensing rules as other contributions. See the [AI usage convention](docs/conventions/ai-usage.md).

## Licence

Salokino is licensed under [GPL-3.0](LICENSE), as recorded in [ADR-023](docs/adr/023-repository-licence.md).
