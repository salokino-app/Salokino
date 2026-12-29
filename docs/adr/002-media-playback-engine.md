# ADR-002: Media playback engine

**Status:** Accepted

## Context

Playback must use a native library, support common audio/video formats, track selection, subtitles, seeking, and playback-state reporting. Browser-integrated playback is prohibited (§02-B/D, pp. 3-4).

## Technology choices

* A. libmpv: command, event, and rendering APIs; embedding and graphics integration must match the desktop framework.
* B. libVLC: an embeddable audio/video engine; native video-surface integration and runtime packaging need validation.
* C. GStreamer: configurable media pipelines; requires pipeline construction and management of the necessary plugins.

## Decision

**A. libmpv.**

* Its command and event APIs cover what the brief asks for: track selection, subtitles, seeking and playback-state reporting.
* It plays HTTP(S) URLs directly and accepts custom stream callbacks, which helps for network sources (ADR-005).

## Consequences

* libmpv must be shipped or installed: bundled in the AppImage and as `libmpv-2.dll` on Windows, with the licence duties listed in [Obligations](../legal/obligations.md).
* Version 2 of the client API is required, so Ubuntu 22.04 is not supported.
