# Build, test and release

How the project is built, checked, released and installed. Contributor setup is in the [README](../../README.md#quick-start); performance measurements are in [Performance](performance.md).

## Bootstrap

`scripts/bootstrap.sh` (Linux) and `scripts/bootstrap.ps1` (Windows 11) check or install Git, Node.js 24, pnpm, Rust, libmpv, the system packages and the Android tools, then run `pnpm install --frozen-lockfile` and `cargo fetch --locked`. `--check` installs nothing. `scripts/demo-setup.sh` or `.ps1` installs the [demo library](../../scripts/demo-library/README.md).

## Checks and tests

Build the frontend once (`pnpm --filter desktop-app build`) before any Rust command: Tauri embeds it.

| Command, from the root | Covers |
|---|---|
| `pnpm lint:format` | Oxfmt on TypeScript, JavaScript, CSS, HTML, JSON |
| `pnpm lint:js` | Oxlint and `tsc` for both applications |
| `pnpm lint:rust` | rustfmt and Clippy for the application, the extensions and the example |
| `pnpm lint:android` | Android Lint; needs the Android SDK and JDKs |
| `cargo test --workspace --locked` | Rust core: database and upgrades, scanner, recognition, permissions, remote API over real TLS, extension host |
| `cargo test --manifest-path extensions/examples/tally/Cargo.toml --locked` | The tutorial extension |
| `pnpm desktop:test` | React interface (Vitest, Tauri commands mocked) |
| `pnpm --filter mobile-app test --runInBand` | React Native screens (Jest, native modules mocked) |
| `pnpm --filter mobile-app e2e` | Maestro flow on an emulator; never run yet |
| `node scripts/licences.mjs --check` | Dependency licences |
| `node scripts/check-contrast.mjs` | Contrast of the charter and theme colours |

`pnpm test` runs the Rust, example, desktop and mobile suites. No test reaches a real external service: providers are answered by local mock servers. Database upgrades from every earlier schema version are covered by `library::migrations` tests.

Some tests are ignored by default because they need a service:

* SMB: start the fixture of `scripts/demo-library/samba` (or any Samba share) on an empty folder, then `SALOKINO_SMB_SERVER=127.0.0.1:1445 SALOKINO_SMB_DIR=<folder> cargo test -p desktop-app --lib smb_source -- --ignored --test-threads=1`. ffmpeg is needed, and the tests that stop or pause the server need the Docker fixture.
* Keyring, Avahi and mDNS round trips need the desktop service they exercise. The scan measurement is run by `scripts/performance/run.mjs`.

## Continuous integration

| Workflow | Runs on | Does |
|---|---|---|
| [CI](../../.github/workflows/ci.yml) | Pull requests to `main`, pushes to `main`, manual | Lint and tests on Linux and Windows, licence check (Linux), debug APK |
| [Desktop](../../.github/workflows/desktop.yml) | Pull requests touching the desktop, pushes to `main`, manual | AppImage and NSIS installer with notices; checks that the AppImage ships libmpv |
| [Performance](../../.github/workflows/performance.yml) | Pull requests to `main`, manual | Measurement report; fails on an exceeded budget, meant as non-blocking |
| [Bootstrap validation](../../.github/workflows/bootstrap.yml) | Manual | Bootstrap timings on Linux and Windows |
| [Release](../../.github/workflows/release.yml) | Tags `v*` | Signed APK and installers, then the GitHub release |

The Performance workflow currently exceeds the memory budgets, so it is expected to fail ([Performance](performance.md)).

## Artifacts and releases

`pnpm desktop:build` writes installers to `target/release/bundle/`. To publish a release, follow [Publish a release](../../README.md#publish-a-release): set the versions, move the changelog entries, push a `v*` tag. The workflow needs the [Android signing secrets](../../apps/mobile/README.md#production-apk-signing) and publishes only when all three files were built. No tag has been pushed yet, so this has not run.

## Installation, update and removal

Install as described in the [README](../../README.md#install). There is no automatic update: install the newer file over the old one (replace the AppImage, run the new setup, open the new APK signed with the same key). The database is upgraded on first start and cannot be opened again by an older version; copy the application data folder first to be able to go back. Application data is `~/.local/share/com.salokino.desktop/` on Linux and `%APPDATA%\com.salokino.desktop\` on Windows. Removing the application leaves it in place; delete it to reset. Installed releases have not been checked on clean machines.
