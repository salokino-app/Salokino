# ADR-015: Video rendering with libmpv inside Tauri

**Status:** Accepted (validated on Linux X11, Windows pending)

## Context

Playback must go through a real playback library and never through the browser's built-in player, including in an application built on a web engine such as Tauri (§02-B, p. 3). ADR-002 chose libmpv and ADR-001 chose Tauri, so the video must be drawn by libmpv while the React interface stays on top. This is the biggest technical risk of the project: the webviews differ on Linux (WebKitGTK) and Windows (WebView2).

## Technology choices

* A. Native libmpv video surface under a transparent webview: one window, the React interface is drawn over the video.
  * Pros: a single window; the simplest behavior for focus, fullscreen and keyboard navigation.
  * Cons: transparent webviews and native child surfaces behave differently on WebKitGTK and WebView2; windowing differences (X11 and Wayland) must be validated.
* B. A separate native mpv window with the React interface in a second transparent window on top.
  * Pros: each layer uses its own native stack.
  * Cons: two windows to keep aligned; focus, fullscreen and keyboard navigation must be synchronized between them.

## Decision

**A, validated by a spike among the very first issues (milestone M1).**

* Success criterion: a Tauri window plays a video through libmpv with the React interface on top, on Linux and on Windows.
* Fallback: if the spike fails, switch to B and revise ADR-001.
* No confirmation is requested from the teacher.

## Consequences

* The two systems use different rendering paths (render API on Linux, `wid` on Windows).
* The Windows path is still unvalidated, so this decision may be revised.

## Spike results (#41)

The prototype is in `apps/desktop/src-tauri/src/player/`. The fixtures come from `scripts/make-video-fixtures.sh`: a synthetic test pattern and tone, so they carry no rights issues. To reproduce, generate the fixtures, run `pnpm desktop:dev` and click a fixture. Installed builds list the videos dropped in the `videos` folder next to the app (see the README). To start playback without clicking, set `SALOKINO_SPIKE_FILE=<path>`.

### Linux: option A works, through the render API

Tested on Parrot OS 6 (Debian 13), GNOME on X11, with Tauri 2.12, WebKitGTK 2.54, GTK 3.24 and libmpv 2.5 (mpv 0.40).

* **Passing the window to mpv with `wid` fails.** mpv creates its own X11 surface above the webview, which hides the interface. The desktop froze when the clip ended, and the window then closed.
* **The libmpv OpenGL render API works.** mpv draws into a `GtkGLArea`, and the WebKitGTK webview, with a transparent background, sits above it in a `GtkOverlay`. This is the approach we keep.

| Check | Result |
| ----- | ------ |
| MP4 (H.264/AAC), MKV (H.265/Opus) and WebM (VP9/Opus) play through libmpv | OK |
| React controls drawn over the video | OK |
| Resizing the window: the video follows | OK |
| Fullscreen in and out (F in the accessibility spike; the player enters it on its own and leaves with Escape or Backspace) | OK |
| Keyboard input reaches React (Space, arrows) | OK |
| Closing the window: the render context is freed before mpv, exit code 0 | OK |

Notes:

* libmpv refuses to start unless `LC_NUMERIC` is `C`. GTK applies the user's locale first, for example `fr_FR`, so it is reset before mpv is created.
* The render context is created when the GL area is realized, so the signals are connected before the area is shown.
* Video frames never pass through Tauri commands or events, as stated in the [interfaces](../architecture/interfaces.md).

### Still to validate

* **Windows 11**: the prototype uses `wid` on the window, the approach of `tauri-plugin-libmpv`. On Linux it hides the webview. If it does the same with WebView2, the next step is a child window placed beneath the WebView2 controller, or the render API with D3D11/ANGLE.
* **Wayland**: the render API is meant to work there (GLX on X11, EGL on Wayland), but it has not been tested.
* **Ubuntu 24.04 LTS**. Ubuntu 22.04 is not supported: its mpv is too old.

### Packaging libmpv

* **Linux AppImage:** the Tauri bundler collects `libmpv.so.2` and its dependencies (FFmpeg, libplacebo, libass) on its own. The AppImage built on Debian 13 plays the fixtures. The CI build runs on Ubuntu 24.04: Ubuntu 22.04 only has mpv 0.34 (`libmpv.so.1`, client API 1), which the `libmpv2` binding refuses with `VersionMismatch`. The AppImage therefore needs glibc 2.39 or newer (Ubuntu 24.04, Debian 13, Fedora 40). CI checks that the AppImage contains `libmpv.so.2`.
* **Windows NSIS:** `scripts/setup-libmpv.ps1` downloads a pinned build of mpv for Windows (GPL, x86_64, checked against its SHA-256). It extracts `libmpv-2.dll`, and renames the MinGW import library `libmpv.dll.a` to `mpv.lib` for the MSVC linker. `build.rs` links against it and copies the DLL next to the executable for `pnpm desktop:dev`. `tauri.windows.conf.json` installs the DLL next to the app. Not tested yet.
* **Windows NSIS from Linux:** `pnpm desktop:build:nsis:crossplatform` cross-builds the installer with `cargo-xwin`. `scripts/setup-libmpv.sh` is the Bash version of the PowerShell script and sets up the same files.
* The builds on `zhongfly/mpv-winbuild` are only kept for about a month, so the scripts try the private repository mirror through the `gh` CLI and fall back to the upstream link.
* **Tab focus** between the overlay controls and **clean shutdown with the screen-reader focus** (#43).
