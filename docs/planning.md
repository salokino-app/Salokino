# Planning

## Calendar of the brief

* Launch: 19 October 2026.
* Follow-up (optional): December 2026.
* Defense: end of January 2027.
* Retake session: February 2027, for projects not completed by the end of January.

## Milestones

| Milestone | Due | Content |
|-----------|-----|---------|
| M1 | Mid-November 2026 | Foundations and spikes: libmpv in Tauri (ADR-015), SMB client, React Native skeleton, CI |
| M2 | Early December 2026 (optional follow-up) | Playback, library and a basic remote that can be demonstrated |
| M3 | Mid-January 2027 | Extensions, themes, accessibility, documentation |
| M4 | End of January 2027 | Stabilization, audit, demo library, defense |

## Targets and constraints

* Targets: desktop on Linux and Windows, mobile on Android only.
* Packaging: AppImage (Linux), NSIS `-setup.exe` (Windows), APK (Android). libmpv DLLs must be bundled on Windows; libmpv is found through `pkg-config` on Linux.
* Contributor setup within 15 minutes, compile time not counted (§03-B), with Bash and PowerShell scripts (ADR-025).
* Tests run without access to external APIs (`wiremock` mocks and recorded responses).
* Accessibility: Orca (Linux), NVDA (Windows), TalkBack and Accessibility Scanner (Android), with axe-core as a complement.
* GitHub releases are published on version tags; installable artifacts are produced on every merge to `main`.

## Proposed epics for the GitHub Project

To be validated. Each epic is split into issues that follow the Scrumban rules (see [Scrumban](conventions/scrumban.md)).

| # | Epic | Main content |
|---|------|--------------|
| 1 | Foundations and tooling | Tauri + React project, React Native (CLI) project, Cargo + pnpm, Bash/PowerShell bootstrap scripts, lint and format (rustfmt, Clippy, ESLint, Prettier, tsc) |
| 2 | Media playback | libmpv integration, audio and subtitle tracks, seek, playback state |
| 3 | Library and persistence | SQLite schema (WAL, FTS5, versioned migrations), library scanner, favorites, playlists, progress, profiles |
| 4 | Network sources | SMB2/3, adding a source from the interface, unavailable shares, libmpv stream callbacks if needed |
| 5 | Security and credentials | `keyring` with an encrypted-vault fallback, RustCrypto (Argon2id, chacha20poly1305), parental PIN |
| 6 | Recognition and metadata | Filename parsing (regex), audio tags (`lofty`), TMDB, MusicBrainz, Cover Art Archive, podcast RSS (`rss`), offline cache |
| 7 | Remote-control API | HTTPS + JSON + secure WebSocket, pushed playback state, pairing and authentication, pinned certificate fingerprint |
| 8 | Network discovery | Advertising the service (`_epikodi._tcp` is a placeholder until ADR-020): Avahi (Linux), DNS-SD (Windows), NsdManager (Android) |
| 9 | Android mobile app | Discovery, pairing, remote control, send to TV, accessibility, native modules (mDNS, keychain, pinning) |
| 10 | Extensions | Wasmtime host, host API, permissions, lifecycle, CPU and memory limits |
| 11 | Themes | JSON schema, two complete themes, live switching (CSS variables and layout components) |
| 12 | TV interface and accessibility | Fullscreen, keyboard navigation, screen readers, axe-core checks |
| 13 | Tests and quality | Rust tests + wiremock, Vitest, Jest + RNTL, `tauri-driver` end-to-end tests, mobile end-to-end tests (after the decision), performance measurements |
| 14 | CI and delivery | GitHub Actions, AppImage, NSIS, APK, `tauri-action`, releases on tags |
| 15 | Spikes and open decisions | Rust server framework, Detox vs Maestro, SMB client |

## What the Scrumban rules imply for the backlog

* Project columns: Backlog, Ready, In progress, In review, Done. Limits: Ready 6, In progress 3 (one per person), In review 2.
* An issue only enters Ready when it has a clear goal, acceptance criteria and known dependencies, so the issue template must contain these three elements.
* Every issue has an assignee, at least one label and a status, and belongs to a milestone (M1 to M4).
* The `blocked` label is mandatory, with an explanation; a blocked issue still counts toward the limit.
* The team has no fixed specialization: everyone works a bit on every part, so issues are assigned one by one and cut into vertical slices rather than silos.
* The brief gives no grading grid to students, so the goal is the whole mandatory scope of the brief.
