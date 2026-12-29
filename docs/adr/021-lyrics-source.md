# ADR-021: Lyrics source

**Status:** Accepted

## Context

The brief asks to display lyrics when available (§02-D, p. 4) without saying where they come from.

## Technology choices

* A. Local sources: lyrics embedded in audio tags (ID3 `USLT`, Vorbis comment, read with `lofty`, ADR-010) and a sidecar `.lrc` file next to the track for synchronized lyrics.
  * Pros: no network; works offline; synchronized lyrics highlight the current line.
  * Cons: only works when the files carry lyrics.
* B. An external lyrics API.
  * Pros: wide coverage.
  * Cons: lyrics are protected by copyright and most API terms conflict with the "legal content only" rule (§01-C, p. 2).
* C. A lyrics provider delivered as an extension (ADR-018).
  * Pros: shows the extension system.
  * Cons: adds a lot of complexity.

## Decision

**A.**

* Lyrics come from audio tags and `.lrc` files only; no external lyrics API.
* The demo library includes a few freely licensed tracks with lyrics in tags or in `.lrc` files (PD-006).
* C is an interesting bonus, not a priority.

## Consequences

* Tracks without tags or a `.lrc` file have no lyrics.
