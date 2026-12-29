# ADR-010: Media recognition and metadata technologies

**Status:** Accepted

## Context

The library must recognize filenames, read audio tags, retrieve metadata and artwork, support podcast RSS feeds, and retain cached results offline (§02-C/D, p. 4).

## Technology choices

**Filename-recognition options:**

* A. Project-owned parsing rules using the selected language's regex tools: directly adjustable; requires maintaining ambiguous-name and episode-format cases.
  * With the chosen stack: the Rust `regex` crate, covering patterns such as `S01E02`, `1x02` and `(2019)`.
  * Pros: no dependency; behavior fully understood and testable with a corpus of sample filenames.
  * Cons: edge cases (anime numbering, multi-episode files, release tags) have to be found and maintained by the team.
* B. A dedicated filename-recognition library: reuses existing parsing behavior; language compatibility and recognition coverage need evaluation.
  * Pros: benefits from rules built and tested on large numbers of real filenames.
  * Cons: the reference library, guessit, is written in Python; Rust alternatives are fewer and their coverage must be checked.

**Audio-tag options:**

* A. TagLib: a dedicated tag-reading library with native integration requirements.
  * Pros: reads ID3, Vorbis comments, MP4 and other tag formats reliably.
  * Cons: a C++ library, used from Rust through its C API; another native dependency to package.
  * Pure-Rust alternative: the `lofty` crate reads the same tag formats without a native dependency.
* B. Metadata facilities exposed by the selected media engine: reuses an existing dependency; supported fields and scan behavior need validation.
  * With the chosen stack: libmpv's metadata property (ADR-002).
  * Pros: no new dependency.
  * Cons: libmpv only exposes metadata once a file is loaded, which is slow when scanning thousands of files; fields such as embedded artwork are harder to get.

**Metadata services to consider by media type:**

* TMDB: movie and television metadata and artwork. Requires a free API key and attribution, and has rate limits.
* MusicBrainz: artist, album, and recording metadata. No key, but limited to about one request per second and requires an identifying User-Agent.
* Cover Art Archive: music artwork associated with MusicBrainz identifiers. No key.
* Publisher RSS feeds: podcast and episode information. Fetched directly from each feed's URL.

For every service, results and artwork are cached locally (ADR-004) for offline browsing, and tests use recorded responses instead of live calls (ADR-013).

**RSS parsing options:** a general XML parser with project-owned RSS handling, or a dedicated feed-parsing library compatible with the selected stack.

* General XML parser (for example `quick-xml`): full control, but RSS variants and the iTunes podcast namespace must be handled by the project.
* Dedicated feed library (for example `rss` or `feed-rs`): handles RSS variants (and Atom for `feed-rs`) out of the box; check support for the iTunes podcast fields.

## Decision

| Need | Choice | Why |
|------|--------|-----|
| Filename recognition | A. Own rules with the `regex` crate | No dependency; behavior fully understood and tested with a corpus of sample filenames |
| Audio tags | `lofty` (pure Rust) | Reads the same formats as TagLib without a native dependency, and much faster than loading each file in libmpv |
| Podcast RSS | `rss` crate | Handles RSS variants out of the box, including the iTunes podcast fields |

## Consequences

* Recognition by name only covers the documented forms; other files stay unmatched until an admin corrects them.
* TMDB needs the user's own API key, and provider terms are still to be read ([Obligations](../legal/obligations.md)).
