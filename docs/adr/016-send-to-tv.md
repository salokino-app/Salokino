# ADR-016: Send to TV: links and music from the phone

**Status:** Accepted

## Context

The mobile application must be able to share a compatible video link or a song from the phone to the media center (§02-F, p. 5). Three points are not defined by the brief: what a "compatible link" is, how a song travels from the phone to the TV, and how sharing is triggered.

## Technology choices

Video link:

* A. Direct media URL: a file or stream that libmpv reads natively (MP4, MKV, WebM, HLS).
  * Pros: libmpv plays it directly; no third-party extractor.
  * Cons: only direct links work.
* B. Web page links such as YouTube, resolved through an extractor like yt-dlp.
  * Pros: matches what users expect.
  * Cons: extractors conflict with the "legal content only" rule (§01-C, p. 2) and with the terms of service of those sites.

Music from the phone:

* A. Upload to the media center API: the phone sends the file through the authenticated HTTPS API and the media center plays it from a temporary "received" folder.
  * Pros: simple; reuses pairing and authentication (ADR-006).
  * Cons: the file is copied to the TV machine.
* B. The phone exposes a small HTTP server and the media center streams from it.
  * Pros: no copy.
  * Cons: much heavier to build properly in React Native; the phone must stay reachable.

Trigger: a "paste a link" field and an audio-file picker in the application, or the Android share intent from other applications.

## Decision

**Video link: A.**
* Direct URLs only; no YouTube.

**Music: A.**
* Music is uploaded to the media center through the authenticated API.

**Trigger: in-app "paste a link" field, plus the file picker for music.**
* The Android share intent is not retained for now; it stays an optional extra.

## Consequences

* Web pages that only embed a player, such as YouTube, cannot be sent.
* Uploaded songs use disk space for up to 24 hours and are not added to the library.
