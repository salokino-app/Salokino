# ADR-015: Video rendering with libmpv inside Tauri

**Status:** Accepted (validation spike pending)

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
* TODO: record the outcome of the spike here.
