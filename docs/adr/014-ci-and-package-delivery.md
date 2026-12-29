# ADR-014: CI and package-delivery technologies

**Status:** Accepted

## Context

Pull requests require lint, tests, and builds. Main-branch merges must produce installable desktop and mobile artifacts, and version tags must publish GitHub releases (§03-B, pp. 8-9).

## Technology choices

**CI options:**

* A. GitHub Actions: workflows, artifacts, and releases integrated with GitHub.
  * Pros: the repository is already on GitHub; hosted Linux, Windows and macOS runners; the official `tauri-action` builds the installers and attaches them to a GitHub release on tags.
  * Cons: macOS runners consume minutes faster on private repositories.
* B. GitLab CI/CD connected to the GitHub repository: a separate CI platform requiring repository and release integration.
  * Pros: a full-featured CI platform.
  * Cons: needs repository mirroring and status reporting back to GitHub; releases must still be published to GitHub through its API; macOS runner availability depends on the GitLab plan.
* C. Jenkins: a separately operated CI service requiring runner and infrastructure maintenance.
  * Pros: full control over machines and plugins.
  * Cons: the team hosts and maintains the server and one machine per OS, including a Mac for macOS or iOS builds.

**Linux package options:** AppImage, Flatpak, or a distribution-specific package such as `.deb`.

* AppImage: produced by Tauri's bundler; a single file that runs on most distributions, including its libraries.
* Flatpak: sandboxed and distributable through Flathub, but not produced by Tauri's bundler (needs a separate manifest); the sandbox must be granted network, file and mDNS access.
* `.deb`: produced by Tauri's bundler; native on Debian and Ubuntu with declared dependencies (WebKitGTK, libmpv), but only for that distribution family.

**Windows package options:** NSIS installer, MSI, or MSIX.

* NSIS: produced by Tauri's bundler; a classic `-setup.exe`, can be built from Linux.
* MSI: produced by Tauri's bundler (WiX), built on Windows; preferred for managed deployments.
* MSIX: not produced by Tauri's bundler; needs separate tooling and signing.

**Mobile artifact:** an Android APK, following ADR-003. Store publication is not required.

* Android APK: built with Gradle on any CI runner; installable on any device.

## Decision

| Area | Choice | Why |
|------|--------|-----|
| CI | GitHub Actions | The repo is already on GitHub; `tauri-action` builds installers and publishes releases on tags |
| Linux | AppImage | Built by Tauri; a single file that runs on most distributions |
| Windows | NSIS | Built by Tauri; a classic `-setup.exe` that can be built from Linux |
| Mobile | Android APK | Built with Gradle on any runner; installable on any device |

**Releases:** instead of `tauri-action`, [release.yml](../../.github/workflows/release.yml) reuses the installer jobs of `desktop.yml`, builds the signed APK and publishes all three with the GitHub CLI, so a release never carries only part of the files. The Windows installer is not code-signed.

## Consequences

* A release exists only when the APK and both installers build.
* The Windows installer is unsigned, so SmartScreen warns.
* Updates are manual.
