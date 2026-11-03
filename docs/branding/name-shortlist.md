# Product name shortlist

**Status:** Draft, to be discussed with the team. Not approved yet.

Issue: #5 "Choose the product name". Related: [ADR-020](../adr/020-product-name-and-graphic-charter.md), [ADR-007](../adr/007-mdns-zeroconf.md).

"EpiKodi" is the name of the subject, not of the product. The name of Kodi and any reference to Epitech must not be reused, and no existing brand may be imitated.

## Rules a name must follow

* Does not contain "Kodi" or "Epitech" and does not imitate an existing brand (this excludes any "-flix" name, which imitates Netflix).
* Works as a technical identifier: short, ASCII, no spaces, lowercase-friendly. It is used for the mDNS service type (`_<name>._tcp`, 15 characters at most, RFC 6763), the Android `applicationId` and the package names.
* No conflict found on the web, in app stores, among existing media-center projects, and on GitHub.

## Candidates

| # | Name | Idea | Identifier | GitHub repos (most starred) | npm / crates.io | Risks |
|---|---|---|---|---|---|---|
| 1 | Kinora | From the *kinora*, an early 1900s viewer for moving pictures | `kinora` (6) | 152 (39★) | free / free | A `kinora-dev/kinora` repo exists and its content was not read. A Docker image `kinora-gateway` exists, link unknown. |
| 2 | Couchlight | The light of the living room, watched from the couch | `couchlight` (10) | 4 (0★) | free / free | "Couch" makes developers think of CouchDB and Couchbase. |
| 3 | Salotto | "Living room" in Italian: the media center of the living room | `salotto` (7) | 31 (1★) | free / free | No obvious link with media; an Italian word. |
| 4 | Couchreel | The couch plus the film reel | `couchreel` (9) | 0 | free / free | Same "Couch" association as Couchlight. |
| 5 | Hearthreel | The hearth plus the film reel | `hearthreel` (10) | 0 | free / free | Longer; "hearth" is harder to pronounce for French speakers. |
| 6 | Kinoroom | *Kino* (cinema) plus room: cinema at home | `kinoroom` (8) | 47 (2★) | free / free | Small projects named KinoRoom exist. |
| 7 | Reelnest | A nest for films | `reelnest` (8) | 21 (1★) | free / free | Small projects named ReelNest exist. |
| 8 | Cinelume | Cinema plus light | `cinelume` (8) | 22 (2★) | free / free | Small projects named CineLume exist; the spelling can be confused with "cinema". |

None of the 8 contains "Kodi" or "Epitech". Web searches found no product with the same name in the media-center space. All identifiers fit in the 15-character mDNS limit.

## Names that were considered and rejected

| Name | Reason |
|---|---|
| Housflix, Openflix | "-flix" imitates Netflix. OpenFLIXR (a media-center setup tool, 46★) is also too close to Openflix. |
| Opencast | `opencast/opencast` (509★) is an established open source video platform. |
| Homecast | Very descriptive, hard to protect; "cast" suggests Chromecast; `ikasamah/homecast` (32★) exists. |
| Kinema | Extremely common (8,387 GitHub repos, mostly kinematics). |
| Sofacast | Too close to SofaPlay, an existing playback and cast app. |
| Reelhouse | A video project of the same name already exists. |
| Lumora | `LumoraPlayer/Lumora` is a video player; 2,553 repos. |
| Embercast | Close to the existing `embercasts` resource. |
| Sofalight | Weaker variant of Couchlight. |
| Plinth, Fireside | Too common (430 and 1,546 GitHub repos). |
| Hearth, Marquee, Tessera, Salon, Lumen, Lounge | Saturated on GitHub (from 4,122 to 61,093 repos). |

## Proposed shortlist (to approve)

1. **Kinora**: the most distinctive; to confirm once the `kinora-dev/kinora` repo is checked.
2. **Couchlight**: the most evocative of the use case (watching from the sofa).
3. **Salotto**: the shortest and warmest.

## Still to check before the decision

* [ ] App stores: Google Play (priority, because of the `applicationId`), App Store, Microsoft Store.
* [ ] Trademark databases: INPI, EUIPO, USPTO.
* [ ] Domain names and the GitHub account or organization name.
* [ ] What `kinora-dev/kinora` is, if Kinora stays in the shortlist.
* [ ] Team vote and approval by a teammate.

## When the name is chosen

Apply it across the project (issue #5, last criterion): replace the `_epikodi._tcp` placeholder in ADR-007 and `planning.md`, update ADR-020 and `todo.md` (TODO-1), set the Tauri identifier and window title (issue #19), the Android `applicationId` (issue #20), and decide whether the repository is renamed.

## Method and AI usage

The checks were run on 2026-11-02: GitHub repository search by name, npm and crates.io lookups, and general web searches. The research and this draft were prepared with an AI assistant (Claude Code), in line with [AI usage](../conventions/ai-usage.md). The results are counts at that date and do not replace a trademark search.
