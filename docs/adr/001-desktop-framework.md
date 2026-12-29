# ADR-001: Desktop framework and target operating systems

**Status:** Accepted

## Context

The application must support Linux and either Windows or macOS, a fullscreen television interface, keyboard navigation, accessibility, and native media playback (§02-B, p. 3; §03-A, p. 7).

## Technology choices

* A. C++ with Qt Quick/QML: native-library integration and declarative UI; requires C++ ownership, threading, and QML skills.
* B. TypeScript with Electron: web-based UI development; requires native playback integration alongside the Chromium runtime.
* C. Rust with Tauri and a web frontend: combines a Rust backend with web UI technologies; requires bridging the UI and native playback engine.

Desktop target choices: Linux + Windows, or Linux + macOS.

## Decision

**C. Rust with Tauri, with a React frontend.**

* Team skills: the team already knows TypeScript and React, and the same stack is reused on mobile (ADR-003).
* Rust core: memory safety for the native parts (libmpv, Wasmtime in ADR-009, network and crypto).
* Lighter than Electron: Tauri uses the system webview instead of bundling Chromium, so the app is smaller.

**Desktop targets: Linux + Windows.**

* No Apple hardware or macOS runners needed.
* Tauri builds Windows installers and supports WebDriver testing on both Linux and Windows.
* NVDA is free for accessibility checks.
* Trade-off: two web engines to test (WebKitGTK and WebView2), and libmpv DLLs must be bundled on Windows.
* Linux + macOS was rejected: it needs Mac hardware or macOS runners, and Tauri's WebDriver testing does not support macOS.

## Consequences

* The interface runs in two engines (WebKitGTK and WebView2); only WebKitGTK has been run.
* Native libraries (libmpv, Wasmtime) are reached from Rust, which adds C build dependencies on both systems.
* Linux packages need the WebKitGTK 4.1 stack and, for the AppImage, glibc 2.39 or later.
