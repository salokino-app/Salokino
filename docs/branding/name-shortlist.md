# Product name shortlist

**Status:** Decided: the product name is **Salokino**. The checks in app stores, trademark databases and domain names are still to be done.

Issue: #5 "Choose the product name". Related: [PD-002](../project_decision/002-product-name-and-graphic-charter.md), [ADR-007](../adr/007-mdns-zeroconf.md).

"EpiKodi" is the name of the subject, not of the product. The name of Kodi and any reference to Epitech must not be reused, and no existing brand may be imitated.

## Rules a name must follow

* Does not contain "Kodi" or "Epitech" and does not imitate an existing brand (this excludes any "-flix" name, which imitates Netflix).
* Works as a technical identifier: short, ASCII, no spaces, lowercase-friendly. It is used for the mDNS service type (`_<name>._tcp`, 15 characters at most, RFC 6763), the Android `applicationId` and the package names.
* No conflict found on the web, in app stores, among existing media-center projects, and on GitHub.

## Decision: Salokino

| Name | Idea | Identifier | GitHub repos | npm / crates.io | Web | Risks |
|---|---|---|---|---|---|---|
| Salokino | *Salon* (living room) plus *kino* (cinema): the cinema of the living room | `salokino` (8) | 2 (0★), both owned by a GitHub user named `salokino` | free / free | no product with this name found | The GitHub account name `salokino` is taken, so the organization needs another handle. App stores, trademarks and domains are not checked yet. |

It follows the rules above: no "Kodi" or "Epitech", no imitated brand, ASCII, no spaces, and the mDNS service type `_salokino._tcp` fits in the 15-character limit. It was chosen directly by the team and was not part of the 8 candidates below, which are kept as the record of the research.

## Candidates considered before the decision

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

## Shortlist that was proposed before the decision

1. **Kinora**: the most distinctive.
2. **Couchlight**: the most evocative of the use case (watching from the sofa).
3. **Salotto**: the shortest and warmest.

## Still to check

* [ ] App stores for Salokino: Google Play (priority, because of the `applicationId`), App Store, Microsoft Store.
* [ ] Trademark databases: INPI, EUIPO, USPTO.
* [ ] Domain names and a free GitHub organization handle.
* [ ] Approval of the decision by a teammate.

## Applying the name

Done in this change (issue #5, last criterion): README titles and licence line, the `_salokino._tcp` service type in ADR-007 and `planning.md`, PD-002 and its index, `todo.md` (TODO-1) and the naming rule in the repository layout.

Still to do elsewhere: rename the repository if the team wants it, set the Tauri identifier and window title (issue #19) and the Android `applicationId` (issue #20) from `salokino`, and use the name in the logo and the graphic charter (issues #7 and #8). The brief file name `EpiKodi_FR.pdf` and the project name "EpiKodi" used for the subject stay unchanged.

## Method and AI usage

The checks were run on 2026-11-02: GitHub repository search by name, npm and crates.io lookups, and general web searches. The research and this draft were prepared with an AI assistant (Claude Code), in line with [AI usage](../conventions/ai-usage.md). The results are counts at that date and do not replace a trademark search.
