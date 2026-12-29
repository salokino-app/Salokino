# Salokino

[![CI](https://github.com/salokino-app/Salokino/actions/workflows/ci.yml/badge.svg)](https://github.com/salokino-app/Salokino/actions/workflows/ci.yml)

A media centre for the television, on Linux and Windows, with an Android remote control. It plays films, series, music and podcasts from local folders and SMB shares, keeps separate profiles with parental control, and works without a mouse. Extensions add content sources, information and widgets. The product name is recorded in [PD-002](docs/project_decision/002-product-name-and-graphic-charter.md).

| Home | A film | Settings |
|---|---|---|
| ![Home screen with rows of titles](docs/guides/images/home.png) | ![Page of a film](docs/guides/images/film-detail.png) | ![Light theme](docs/guides/images/light-theme.png) |

The screenshots come from a Linux release build with a synthetic library.

* [User guide](docs/guides/user-guide.md) and [troubleshooting](docs/guides/troubleshooting.md): using the media centre and the phone remote.
* [Releases](https://github.com/salokino-app/Salokino/releases): installers ([install](#install)).
* [Documentation](docs/README.md): architecture, decisions, operations and [delivery coverage](docs/coverage.md).
* [Contributing](CONTRIBUTING.md): how to pick an issue and follow the team conventions.

## Quick start

Run the bootstrap script once from the repository root after cloning. By default it asks before each installation step and installs missing prerequisites for your OS — Linux packages and libmpv, Node.js through fnm, pnpm, Rust through rustup, and the Android JDKs and SDK tools — then installs the locked JavaScript and Rust dependencies.

Linux (distributions with `apt`, `dnf`, `pacman` or `zypper`, such as Ubuntu 24.04 LTS or later, Fedora, Arch or openSUSE):

```sh
./scripts/bootstrap.sh
```

Windows 11:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\bootstrap.ps1
```

Use the Bash script for WSL or any Linux checkout; the PowerShell script expects a native Windows checkout.

After the script installs or updates tools, load the updated shell paths in Bash with `source ~/.bashrc` (or the equivalent for your shell, such as `source ~/.zshrc` or `source ~/.config/fish/config.fish`). In PowerShell, open a new window.

The Android tools are optional for desktop-only work. Use `--skip-android` (`-SkipAndroid` in PowerShell) to leave them untouched, or skip other parts with `--skip-packages`, `--skip-libmpv`, `--skip-node`, `--skip-pnpm` and `--skip-rust` (`-SkipPackages`, `-SkipLibmpv`, `-SkipNode`, `-SkipPnpm` and `-SkipRust`). `--check` (`-Check`) is a dry run that installs nothing; `--yes` (`-Yes`) accepts the bootstrap's step prompts and installer prompts non-interactively. `--help` (`-Help`) lists the options.

The Bash script detects `apt`, `dnf`, `pacman` or `zypper` and installs the Linux build and libmpv packages. The PowerShell script requires Windows 11 and checks the C++ Build Tools, WebView2 and prebuilt libmpv files. Both check Git, Node.js 24.3 or newer in the 24.x line, pnpm 10.28.1 from `package.json`, Rust 1.94 or later through rustup, and the Android tools. If prerequisites are missing, the scripts try to install them, then report anything still missing with repair commands. They then run `pnpm install --frozen-lockfile` and `cargo fetch --locked`, unless `--check` is used. Re-running is safe: installed tools and pnpm/Cargo dependencies are reused.

Keep the checkout on a local disk. Cloud-synced folders such as Google Drive, OneDrive and Dropbox can make `pnpm install` fail or hang.

## Setup stages

| Stage | What happens | Where it is measured |
| --- | --- | --- |
| Prerequisites | The bootstrap script checks tool versions and native packages and installs missing prerequisites unless skipped. Android tools are included by default; `--skip-android` (`-SkipAndroid`) skips them. | Bootstrap output, `Prerequisites` duration |
| Dependency setup | `pnpm install --frozen-lockfile` and `cargo fetch --locked`. | Bootstrap output, `JavaScript dependencies` and `Rust dependencies` durations |
| Build | The Rust/Tauri backend and desktop frontend are compiled. | `package` job in [desktop.yml](.github/workflows/desktop.yml) |
| Demo download | The licensed demo library is downloaded outside version control: [set up the demo library](#demo-library). | Demo script output |
| Launch | The desktop app or the mobile app starts against Metro. | Manual, with the commands below |
| Tests | Root or individual suites run. | `pnpm test` or the individual commands below |

[PD-004](docs/project_decision/004-contributor-onboarding-15-minutes.md) defines a 15-minute hands-on target for prerequisites, demo download, launch and tests; compile time is counted separately, and the target is not yet validated end to end.

## Demo library

One command downloads about 2.1 GB of freely licensed films, series, music and podcasts, checks
each file and writes it to `salokino-demo` in your videos folder:

```sh
scripts/demo-setup.sh                                            # Bash
powershell -ExecutionPolicy Bypass -File scripts/demo-setup.ps1  # PowerShell
```

See the [demo library guide](scripts/demo-library/README.md) for requirements, offline and verify
options, test files and the network-share failure fixture.

## Run all tests

From the repository root, run the [bootstrap script](#quick-start) once, or install the [manual prerequisites](#manual-prerequisites) and fetch the dependencies while online:

```sh
pnpm install --frozen-lockfile
cargo fetch --locked
```

Run `pnpm test` to execute all three suites in order. The command stops at the first failure and returns a nonzero exit status. The tests can run offline with loopback enabled for the Rust mock HTTP server.

| Suite | Run individually | Example tests |
| --- | --- | --- |
| Rust | `cargo test --workspace` | [AppInfo serialization](apps/desktop/src-tauri/src/commands.rs), [offline TMDB recognition](apps/desktop/src-tauri/src/library/tmdb/tests.rs) |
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

Every pull request to `main` and every push to `main` runs `pnpm lint` and `pnpm test` on Linux and Windows, and uploads the Android debug APK as the `android-debug-apk` artifact. See [ADR-014](docs/adr/014-ci-and-package-delivery.md). The **Bootstrap validation** workflow runs manually from the Actions tab on Linux and Windows runners and records separate Prerequisites, JavaScript dependencies and Rust dependencies timings in the job logs.

## Desktop app

The desktop app lives in `apps/desktop` (Tauri 2 + React, see [ADR-001](docs/adr/001-desktop-framework.md)).

### Manual prerequisites

The [bootstrap script](#quick-start) installs missing tools and packages by default. The manual commands below are a fallback when you prefer to install them yourself or the automatic installation fails; `--check` (`-Check`) checks without changing anything. The Bash script targets Linux distributions with `apt`, `dnf`, `pacman` or `zypper`; the PowerShell script targets Windows 11.

Ubuntu/Debian:

```sh
sudo apt-get update
sudo apt-get install build-essential pkg-config curl ca-certificates unzip git \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf libmpv-dev
pkg-config --exists mpv && echo "libmpv found"
```

Fedora:

```sh
sudo dnf install gcc gcc-c++ make pkgconf-pkg-config curl ca-certificates unzip git \
  webkit2gtk4.1-devel libappindicator-gtk3-devel librsvg2-devel patchelf mpv-devel
pkg-config --exists mpv && echo "libmpv found"
```

Arch Linux:

```sh
sudo pacman -S --needed base-devel pkgconf curl ca-certificates unzip git \
  webkit2gtk-4.1 libayatana-appindicator librsvg patchelf mpv
pkg-config --exists mpv && echo "libmpv found"
```

openSUSE:

```sh
sudo zypper install gcc gcc-c++ make pkg-config curl ca-certificates unzip git \
  webkit2gtk4.1-devel libappindicator3-devel librsvg-devel patchelf mpv-devel
pkg-config --exists mpv && echo "libmpv found"
```

Ubuntu 22.04's libmpv is too old: the app starts but cannot play. `webkit2gtk-4.1` development files, the appindicator development package, `librsvg` development files and `patchelf` are Tauri's Linux build dependencies; the libmpv development package provides the playback headers and `pkg-config` metadata. `curl`, `ca-certificates` and `unzip` are needed by the Node and Rust installers.

Windows 11:

* Windows PowerShell 5.1 or later (included in Windows 11). If PowerShell blocks `pnpm.ps1` with “running scripts is disabled”, allow local scripts for your user with `Set-ExecutionPolicy -Scope CurrentUser -ExecutionPolicy RemoteSigned`, or run `pnpm.cmd`.
* [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the **Desktop development with C++** workload, including `Microsoft.VisualStudio.Component.VC.Tools.x86.x64`.
* [WebView2 runtime](https://developer.microsoft.com/microsoft-edge/webview2/) (preinstalled on Windows 11).
* Run `powershell -ExecutionPolicy Bypass -File scripts/setup-libmpv.ps1` from the repository root to download the pinned prebuilt libmpv. It writes `libmpv-2.dll`, `mpv.lib` and the headers to `apps/desktop/src-tauri/lib/windows/`; the bootstrap script checks `libmpv-2.dll` and `mpv.lib`. See [ADR-015](docs/adr/015-video-rendering-with-libmpv-in-tauri.md).

Linux cross-building the Windows installer: `sudo apt install nsis lld llvm p7zip-full` (Ubuntu), then `rustup target add x86_64-pc-windows-msvc` and `cargo install --locked cargo-xwin`. Then run `scripts/setup-libmpv.sh` to download the Windows libmpv into `apps/desktop/src-tauri/lib/windows/`.

Common tools:

* Git.
* [Node.js 24.x](https://nodejs.org/dist/latest-v24.x/) 24.3 or newer. Node.js 25 and later are not supported. [fnm](https://github.com/Schniz/fnm) is the simplest way to install it:
  * Linux: `curl -fsSL https://fnm.vercel.app/install | bash`, then `eval "$(fnm env --use-on-cd --shell bash)"`.
  * Windows: `winget install --id Schniz.fnm -e`, then `fnm env --use-on-cd --shell powershell | Out-String | Invoke-Expression`.
  * Then run `fnm install --use 24`.
* pnpm 10.28.1, the version in `package.json`. Use [pnpm's installation instructions](https://pnpm.io/installation): on Linux, `curl -fsSL https://get.pnpm.io/install.sh | env PNPM_VERSION=10.28.1 sh -`; on Windows, `npm install -g pnpm@10.28.1`.
* [Rust](https://rustup.rs) 1.94 or later through rustup. `rust-toolchain.toml` selects the stable channel with rustfmt, Clippy and the `wasm32-unknown-unknown` target that builds the [extensions](extensions/).

### Run, test and package

The same commands work in a Bash terminal on Linux and in PowerShell on Windows, from the repository root. Run the [bootstrap script](#quick-start) once after cloning; it installs the locked dependencies.

```sh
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

Export `TMDB_API_KEY` in the environment that launches the desktop app to enable recognition after a library scan. The optional key is listed in [`.env.example`](.env.example). Without it, scans still index files and the app can browse previously cached metadata and posters.

#### Music

Audio files (`aac`, `aif`, `aiff`, `flac`, `m4a`, `mp3`, `oga`, `ogg`, `opus`, `wav`, `wma`) of a source are organised by artist and album from their embedded tags, read with `lofty`: title, artist, album artist, album, track and disc number, year, the iTunes explicit flag, lyrics and the first embedded picture. `wma` tags are not read. A missing or unreadable tag falls back to the file name, "Unknown artist" or "Unknown album"; the file is always listed.

After a scan, the desktop app asks [MusicBrainz](https://musicbrainz.org/doc/MusicBrainz_API) for the release group of each tagged album, and the [Cover Art Archive](https://coverartarchive.org) for a front cover when the files carry none. No key or account is needed. Requests are limited to one per second, identify the app and this repository in the User-Agent, send only album and artist names, and are cached in the library database for offline use. A provider value never replaces a tag value. Set `SALOKINO_MUSIC_ENRICHMENT=off` in the environment that launches the app to send nothing.

Choosing a track plays the list it is shown in from there; "Add to queue" appends one track. The queue lives in the desktop app and is not saved across restarts. It lists upcoming entries in playback order, as in the [remote API reference](docs/architecture/api-reference.md#manage-the-queue):

* At the end of the queue playback stops. Previous still reaches the items already played.
* Repeat "one" replays the current track when it ends; Next still moves on. Repeat "all" starts over with every item played.
* Shuffle reorders the upcoming entries; turning it off restores their earlier order.
* Previous restarts the current track once it has played for three seconds.
* Entries whose file is missing, or that the profile may not play, are dropped when reached, with a message. So is a file that fails to open.
* Switching profiles stops playback and empties the queue. Starting a video keeps the upcoming entries.

Playback positions of tracks are not saved. Tracks, albums, artists, podcasts and episodes can be marked as favourites, and tracks and episodes added to playlists; My list plays them through the queue. "Play music and podcasts" queues a whole playlist and says how many entries were left out.

Lyrics of the playing track come from a `.lrc` file with the same name next to it, or else from its tags (`USLT`, Vorbis `LYRICS`, MP4 lyrics); the file wins when it holds any text. No lyrics service is used. Lines with `[mm:ss.xx]` times follow playback, including after seeking (`[offset:]` is applied); other text is shown as is. Files over 256 KiB are ignored.

#### Podcasts

An admin subscribes under Settings by entering the address of an RSS feed (`http` or `https`, without a login in the address), and refreshes or removes subscriptions there; every profile browses them on the Podcasts page, within its parental rules. The show, its picture and up to 500 episodes are saved, so listings stay browsable offline; playing an episode streams it from the publisher and needs the network. Refresh reads the feed again when the admin asks; there is no automatic refresh. An episode can be downloaded to play offline. Episodes are matched by GUID, or by media address, so they are not duplicated, and ones that left the feed stay listed. Feeds over 5 MiB are refused. Playback positions are not saved.

### Product name

The product name ([PD-002](docs/project_decision/002-product-name-and-graphic-charter.md)) is set only in `apps/desktop/src-tauri/tauri.conf.json`: `productName` (`Salokino`: window title, installer name, the name shown on the home screen) and `identifier` (`com.salokino.desktop`, its reverse-domain form). Change both there to rename the desktop app.

### Install

Download the files from the latest [GitHub release](https://github.com/salokino-app/Salokino/releases/latest). Each release carries the Linux AppImage, the Windows `-setup.exe` and the Android APK.

The Windows installer is not code-signed, so SmartScreen may warn: choose **More info**, then **Run anyway**. It ships the libmpv DLL.

* Linux: `chmod +x Salokino_*.AppImage && ./Salokino_*.AppImage`. The AppImage needs glibc 2.39 or later (Ubuntu 24.04, Debian 13, Fedora 40).
* Windows: run `Salokino_*-setup.exe` and follow the installer.

Then add a folder or an SMB share under **Settings** ([user guide](docs/guides/user-guide.md)). Updating, removal and application data are described in [Build, test and release](docs/operations/development.md#installation-update-and-removal).

On Android 7.0 or newer, open the `.apk` from the release on the phone and allow your browser or file manager to install it. The APK is signed with the team key ([signing](apps/mobile/README.md#production-apk-signing)).

### Publish a release

1. Set the new version in `apps/desktop/src-tauri/tauri.conf.json` (installer names), and increase `versionCode` and `versionName` in `apps/mobile/android/app/build.gradle`. Move the [CHANGELOG](CHANGELOG.md) entries into a section for that version and merge.
2. Push a tag named `v` followed by the version on that commit, for example `git tag v0.1.0 && git push origin v0.1.0`.
3. The [Release workflow](.github/workflows/release.yml) builds the three files and publishes the GitHub release only when all of them succeeded. It needs the [Android signing settings](apps/mobile/README.md#production-apk-signing). Replace the generated notes with the CHANGELOG section.

## Android app

The Android remote lives in `apps/mobile`. It supports **Android 7.0 (API 24) and newer**.

### Set up the Android tools

Run `./scripts/bootstrap.sh` on Linux or `.\scripts\bootstrap.ps1` in PowerShell to install and check this setup by default. They install the Android command-line tools, SDK packages and JDKs if they are missing; the first install downloads the NDK, CMake, emulator and API 37 system image, which is several gigabytes. Use `--skip-android` or `-SkipAndroid` if you only work on the desktop app. The Android app needs two JDKs:

* JDK 25 runs the Gradle daemon. Point `JAVA_HOME` at it.
* JDK 17 compiles the React Native app. Keep it installed so Gradle can detect it.

If you prefer to install the tools yourself, or the automatic installation fails, use the commands below.

Ubuntu/Debian:

```sh
sudo apt-get install openjdk-25-jdk openjdk-17-jdk
export JAVA_HOME=/usr/lib/jvm/java-25-openjdk-amd64
export PATH="$JAVA_HOME/bin:$PATH"
```

Fedora/Arch/openSUSE: install JDK 25 and JDK 17 with `sudo dnf install java-25-openjdk-devel java-17-openjdk-devel`, `sudo pacman -S jdk25-openjdk jdk17-openjdk`, or `sudo zypper install java-25-openjdk-devel java-17-openjdk-devel`, then export `JAVA_HOME` to the JDK 25 directory under `/usr/lib/jvm` or `/usr/lib64/jvm`.

Windows 11 (PowerShell):

```powershell
winget install --id EclipseAdoptium.Temurin.25.JDK -e
winget install --id EclipseAdoptium.Temurin.17.JDK -e
$env:JAVA_HOME = (Get-ChildItem 'C:\Program Files\Eclipse Adoptium\jdk-25*' -Directory | Sort-Object Name | Select-Object -Last 1).FullName
$env:Path = "$env:JAVA_HOME\bin;$env:Path"
```

Install the Android SDK command-line tools from [Android developer tools](https://developer.android.com/tools), set `ANDROID_HOME`, and add its `cmdline-tools/latest/bin` and `platform-tools` directories to `PATH`.

Linux:

```sh
export ANDROID_HOME="$HOME/Android/Sdk"
mkdir -p "$ANDROID_HOME/cmdline-tools"
curl -fsSL -o /tmp/commandlinetools-linux.zip https://dl.google.com/android/repository/commandlinetools-linux_latest.zip
unzip -q /tmp/commandlinetools-linux.zip -d "$ANDROID_HOME/cmdline-tools"
mv "$ANDROID_HOME/cmdline-tools/cmdline-tools" "$ANDROID_HOME/cmdline-tools/latest"
export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$PATH"
```

Windows 11 (PowerShell):

```powershell
$env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk"
New-Item -ItemType Directory -Force "$env:ANDROID_HOME\cmdline-tools" | Out-Null
$zip = "$env:TEMP\commandlinetools-win.zip"
curl.exe -fL --retry 3 -o "$zip" "https://dl.google.com/android/repository/commandlinetools-win_latest.zip"
tar.exe -xf "$zip" -C "$env:ANDROID_HOME\cmdline-tools"
Move-Item "$env:ANDROID_HOME\cmdline-tools\cmdline-tools" "$env:ANDROID_HOME\cmdline-tools\latest"
$env:Path = "$env:ANDROID_HOME\cmdline-tools\latest\bin;$env:ANDROID_HOME\platform-tools;$env:Path"
```

Then install the SDK packages. Accept the licences when prompted; recent command-line tools no longer need a separate `--licenses` step.

Linux:

```sh
"$ANDROID_HOME/cmdline-tools/latest/bin/android" --no-metrics --sdk="$ANDROID_HOME" sdk install \
  "platform-tools" "platforms/android-37.0" "build-tools/37.0.0" \
  "ndk/27.1.12297006" "cmake/3.22.1" "emulator" \
  "system-images/android-37.0/google_apis/x86_64"
```

Windows 11 (PowerShell):

```powershell
& "$env:ANDROID_HOME\cmdline-tools\latest\bin\android.exe" --no-metrics --sdk="$env:ANDROID_HOME" sdk install `
  "platform-tools" "platforms/android-37.0" "build-tools/37.0.0" `
  "ndk/27.1.12297006" "cmake/3.22.1" "emulator" `
  "system-images/android-37.0/google_apis/x86_64"
```

`platforms/android-37.0`, `build-tools/37.0.0` and `platform-tools` are required. The bootstrap script also tries to install the NDK, CMake, emulator and system image, and warns rather than fails if they are still missing; install the NDK and CMake to build the app, and the emulator and system image to run it.

From `apps/mobile/android`, verify that Gradle detects the JDK 17 toolchain:

```sh
./gradlew --no-daemon -q javaToolchains
```

```powershell
.\gradlew.bat --no-daemon -q javaToolchains
```

The output must list a `Language Version: 17` toolchain. If it does not, install JDK 17 or add its path to `org.gradle.java.installations.paths` in your Gradle user home, not in this repository. See [React Native environment setup](https://reactnative.dev/docs/set-up-your-environment).

### Run on an emulator

Create an Android Virtual Device for the API 37 image installed above. In Android Studio, open **Device Manager → Create Virtual Device**, select a Pixel phone and an API 37 system image, then start it. Or use the command-line tools:

```sh
"$ANDROID_HOME/cmdline-tools/latest/bin/avdmanager" create avd \
  --name salokino-api37 --package "system-images;android-37.0;google_apis;x86_64"
"$ANDROID_HOME/emulator/emulator" -avd salokino-api37
```

```powershell
& "$env:ANDROID_HOME\cmdline-tools\latest\bin\avdmanager.bat" create avd `
  --name salokino-api37 --package "system-images;android-37.0;google_apis;x86_64"
& "$env:ANDROID_HOME\emulator\emulator.exe" -avd salokino-api37
```

If `avdmanager` asks about a custom hardware profile, answer `no`.

1. Wait for the Android home screen to appear.
2. From the repository root, run the [bootstrap script](#quick-start) once if you have not already, then `pnpm --filter mobile-app start`. Leave this terminal open so Metro can serve JavaScript.
3. In a second terminal at the repository root, run `adb devices -l`. With just the emulator listed as `device`, run `pnpm --filter mobile-app android --no-packager`. Gradle builds and installs the debug APK, and the app opens to **Salokino Remote**. If Android prompts for nearby-device access, tap **Allow** so the debug app can reach Metro.
4. Edit the title in `apps/mobile/src/strings.ts` and save to see Fast Refresh. Restore it before running the component test.

The `pnpm` and `adb` commands are the same in Bash and PowerShell.

### Test

Run `pnpm --filter mobile-app test --runInBand` for the Jest tests and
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
debug builds. No flow uses this today.

## AI usage

What the repository history shows, on the branches that make up this version:

* **Tool:** Anthropic's Claude (the Sonnet and Opus models), through Claude Code. 124 of 297 non-merge commits carry a `Co-Authored-By: Claude` trailer.
* **Used for:** application code (desktop, Android and extensions), tests, build and CI scripts, documentation including this README, the two theme definitions and the colour checks of the charter. The guide screenshots are captures of the running application, not generated pictures.
* **Not recorded:** a commit without a trailer does not say whether AI helped. TODO (team): add the tools and uses of each member, including for the wireframes, logo proposals and earlier documents.

The team remains responsible for all delivered content, and every member must be able to explain the code. AI-generated content follows the same testing, review, repository cleanliness, security and licensing rules as other contributions. See the [AI usage convention](docs/conventions/ai-usage.md). This work has not yet had a teammate's review.

## Licence

Salokino is licensed under [GPL-3.0](LICENSE), as recorded in [ADR-023](docs/adr/023-repository-licence.md). What the installers ship and what is still open is in [Licence and provider obligations](docs/legal/obligations.md). After changing a dependency, run `node scripts/licences.mjs` to update the inventory.
