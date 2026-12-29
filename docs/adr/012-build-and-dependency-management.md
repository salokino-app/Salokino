# ADR-012: Build and dependency-management tools

**Status:** Accepted

## Context

Builds must cover the chosen desktop and mobile targets, lock dependencies, and support a contributor setup within the brief's 15-minute target (§03-B, pp. 7-9).

## Technology choices

**Desktop options:** ADR-001 chose Rust with Tauri, so only option C applies. Options A and B (CMake with vcpkg or Conan) and D (Electron tooling) no longer apply.

* C. Cargo with npm or pnpm: Rust builds and web-frontend dependencies for a Tauri-based application.
  * The Tauri CLI drives both (`tauri dev`, `tauri build`); dependencies are locked by `Cargo.lock` and the JavaScript lockfile.
  * libmpv is a native dependency outside Cargo: found through `pkg-config` on Linux, and shipped as prebuilt libraries on Windows or macOS.
  * npm: comes with Node.js, nothing extra to install; slower installs and duplicated packages.
  * pnpm: faster, disk-efficient and stricter about undeclared dependencies; must be installed (for example through Corepack). React Native's Metro bundler needs extra configuration with pnpm's symlinked layout (for example `node-linker=hoisted`) if the mobile app shares the workspace.

**Mobile options:** ADR-003 chose React Native, so the tooling is React Native's with the target's native toolchain.

* React Native CLI: a plain React Native project with its `android/` and `ios/` folders committed; full control over native modules (needed for mDNS, keychain and certificate pinning).
* Expo: managed tooling over React Native; native modules are added through config plugins or by generating the native folders (`expo prebuild`).
* Native toolchain: Gradle and the Android SDK for Android, for Android only, as decided in ADR-003.

**Bootstrap-script options:**

* Python: one script for every OS; preinstalled on most Linux and macOS systems, but not on Windows.
* PowerShell: native on Windows; PowerShell 7 runs on Linux and macOS but must be installed there.
* Separate scripts per OS (for example Bash and PowerShell): each runs with no extra installation, but the logic is duplicated.

## Decision

| Area | Choice | Why |
|------|--------|-----|
| Desktop | Cargo + pnpm, driven by the Tauri CLI | Only option with Tauri; pnpm is faster and stricter about undeclared dependencies |
| Mobile | React Native CLI + Gradle / Android SDK | Full control over the native modules we need (mDNS, keychain, certificate pinning) |
| Bootstrap | Bash + PowerShell scripts | Each runs with nothing extra to install on its OS |

* If the mobile app shares the pnpm workspace, Metro needs `node-linker=hoisted`.

## Consequences

* The root lockfiles (`Cargo.lock`, `pnpm-lock.yaml`) pin dependencies, and `scripts/licences.mjs` checks their licences.
* Two bootstrap scripts must be kept equivalent.
