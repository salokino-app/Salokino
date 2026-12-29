# Delivery coverage

State of the branch `docs/100-final-documentation` on 29 December 2026, issue by issue. It is the single branch that holds all the work below.

How to read it:

* **Evidence** is what was actually run: automated tests (Rust, Vitest, Jest) and, where said, a run of the real application in a Linux container under a virtual display.
* Nothing here has been reviewed by a teammate, merged into `main`, run on Windows, on a television, on an Android device or emulator, or against the real TMDB, MusicBrainz, TVmaze or Internet Archive services, unless a row says otherwise.
* Issues stay open until the team checks their criteria.

## Brief requirements

| Requirement | Evidence | Remains |
|---|---|---|
| Desktop on Linux and Windows | Linux build and runs; Windows jobs are configured in CI but no pull request has run them for this work | Any run on Windows |
| Playback by a native library | libmpv; render test with subtitles | Real television, hardware decoding, audio output |
| Mouse-free use and screen reader | Focus and keyboard tests; Orca spike (ADR-019) | NVDA, TalkBack, full journeys, audit (#95) |
| Android remote | Jest tests; Rust tests of the API over TLS; Kotlin client against the real server | Gradle build of the current modules, device, camera |
| Two themes, live switching | Schema and contrast tests | Team approval, check at 3 m |
| Three extensions with permissions and limits | Host and package tests; install cycle through the real commands | Checks against the real providers; limits on Windows |
| Demo library | Setup scripts tested offline | Real downloads; prefilled metadata cache does not exist |
| 15-minute onboarding | Bootstrap scripts | The measurement itself (#96) |
| Performance | [Measurements](operations/performance.md) | **Memory budgets are missed**; Windows and target hardware |
| Releases | Workflows | No tag pushed, no installed-release check (#101) |
| Licences | Dependency check in CI | Source and notices of native libraries, provider terms |
| AI usage declared | [README](../README.md#ai-usage) | Each member's uses |

## Issues

| Issue | Evidence | Remains |
|---|---|---|
| #8 charter | [Charter](branding/charter.md), contrast script | Teammate review, 3 m check, logo and colour family choice |
| #9 wireframes | [Wireframes](design/README.md) | |
| #26 packages and releases | `desktop.yml`, `release.yml`; AppImage built locally | Tag run, clean Ubuntu and Windows 11 installation |
| #27 local source, #28 recognition | Scanner and filename corpus tests, mocked TMDB | Real TMDB run |
| #30 tracks, #84 subtitles and audio description | Track and render tests | Windows rendering, real audio-description media |
| #31 navigation, #57 text entry and speech | Focus and on-screen keyboard tests | Recorded full journeys on Linux and Windows |
| #45 Android test tool | Maestro selected, one flow, syntax checked | Run it; CI does not run it |
| #47 bootstrap | Scripts, manual CI workflow | Run on clean machines for this version |
| #49 demo library | Offline script tests, Samba scenarios | Real downloads, Windows PowerShell 5.1 |
| #50 credentials | Vault tests; Secret Service round trip | Windows Credential Manager, Android Keystore on a device |
| #51 discovery | Real Avahi announce; Jest; Windows code type-checked only | Android device, Windows |
| #52, #53 pairing | Rust TLS tests; Kotlin pinned client against the server | Device, camera, firewall |
| #54, #107 remote API | Rust tests; manual run with libmpv | Text input and profile selection from the phone are not served |
| #55 Android remote | Jest | Device, TalkBack, haptics, the journey against Linux and Windows |
| #56 browse and search, #74 resume and next | Tests | |
| #58 SMB, #59 failures | Tests against a Samba server | Windows, NAS, guest access is not supported |
| #60 corrections | Tests | Real TMDB search; no series-wide correction |
| #61 profiles, #62 admin, #75 parental | Permission and refusal tests; recovery dialog run in WebKitGTK | Team approval of the PIN and session rules |
| #76 lists, #103 watchlist | Tests | Playlists cannot be edited from the phone |
| #77 music, #78 queue, #79 lyrics, #80 podcasts | Tests, mocked services | Listening on real audio output; music and podcast progress is not saved |
| #81 downloads | Tests, Samba runs | Windows |
| #82 phone library, #83 send to TV | Rust and Jest tests; upload from the Kotlin client | Device, Android file picker, real playback of a link or upload; no series or album hierarchy on the phone |
| #85, #86 themes | Tests, screenshots | Team approval ([PD-003](project_decision/003-themes.md)) |
| #87 to #89 extension host and manager | Tests; install, update, disable, uninstall through real commands | Settings screens by hand (file dialog), approval of the grants and ABI |
| #90 Internet Archive, #91 TVmaze | Synthetic answers | Real service; legal check of the two films |
| #92 sleep timer | Controlled-time tests | Live demonstration in the window |
| #93 text and motion | Tests | Android system text size on a device, manual journeys |
| #94 performance | Script and report | **Memory: 358 to 479 MiB on home (budget 300), 770 to 792 MiB after browsing (budget 500)**; no virtualised lists; Windows |
| #95 accessibility audit and statement | None | Whole issue: needs people, devices and screen readers |
| #96 README-only onboarding | None | Whole issue: a new person, clean machines, agreed timing |
| #97 end-to-end journeys | Not on this branch yet | Merge `test/97-end-to-end-journeys` |
| #98 user guide | [Guide](guides/user-guide.md), Linux screenshots | A teammate follows it; Android and Windows screenshots |
| #99 extension guide | Run from a clean clone | A teammate follows it |
| #100 documentation | This set, internal links checked | Human review |
| #101 installed release and rehearsal | None | Whole issue: needs releases, machines and the team |
| #102 obligations | [Obligations](legal/obligations.md), licence script | Native and Android notices, GPL source delivery, provider terms unread |

## Decisions the team has to take

* Extensions: the `network:*.<domain>` grant, the core-module JSON ABI, and the `installed_extension.settings` column.
* [PD-001](project_decision/001-delivered-extensions.md) says public-domain films; the delivered list is two CC BY films.
* Whether the sleep timer should follow the playback session that set it.
* Admin PIN, session and recovery rules (ADR-017 extension).
* Themes ([PD-003](project_decision/003-themes.md)), logo and default colour family.
* Demo library selection ([PD-006](project_decision/006-demo-library.md)) and the onboarding measurement ([PD-004](project_decision/004-contributor-onboarding-15-minutes.md)).
* Performance: change the code (virtualised lists) or the memory budgets, after measuring real hardware.
* What a phone "Play" does when nothing plays (today it starts the first queue entry).
* The licence list and the accepted choices in [Obligations](legal/obligations.md).

## Merge order

Each branch is stacked on the one before, so merging in this order keeps reviews small. The tip, `docs/100-final-documentation`, contains all of them.

1. `chore/stack-base`: `main` plus #27, #28, #30, #31, #56, #57 and #74.
2. The library chain: `feat/50` → `feat/61` → `feat/62`; then `feat/75` → `feat/76` → `feat/103` → `feat/60`.
3. The music chain: `feat/77` → `feat/78` → `feat/79` → `feat/80`, joined with 2 in `chore/join-library-music`.
4. Themes and extensions: `docs/8` → `docs/85` → `feat/86` → `feat/84` → `feat/93`; `docs/87` → `feat/88` → `feat/89` → `feat/90` → `feat/91` → `feat/92`.
5. `feat/47` → `feat/49`, `docs/45`, `ci/26`, joined with 3 and 4 in `chore/join-extensions`.
6. The phone: `feat/52` → `feat/54` → `feat/51` → `feat/53` → `feat/55`, and `feat/107` (on `feat/54`), joined in `feat/82` → `feat/83`. The sources: `feat/58` → `feat/59` → `feat/81`. Both joined with 5 in `chore/join-all`.
7. `test/94` → `docs/102` → `docs/99` → `fix/94`, already merged into `chore/join-all`.
8. `docs/98` → `fix/81` → `fix/62` → `docs/100`.

Branches of team members that are not part of this work, such as `chore/68-update-dependencies` and `demo/desktop-preview`, are not included.
