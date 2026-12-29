# Licence and provider obligations

What Salokino ships or uses, what each part asks for, and what is still open (#102). This is an engineering record, not legal advice. An accepted ADR, [ADR-023](../adr/023-repository-licence.md) included, is not proof of compatibility. Nothing listed under **Open** is settled.

## Where the notices are

| Installer | Contents |
| --- | --- |
| Linux AppImage | `LICENSE.txt` and `THIRD-PARTY-NOTICES.txt` under `usr/lib/Salokino/` (checked in a build made on 29 December 2026) |
| Windows installer | The same two files next to the application (configured, not built or inspected) |
| Android APK | The same two files under `assets/legal/`, added by the release workflow (configured, not built or inspected) |

`node scripts/licences.mjs --notices <dir>` writes them. They hold the licence files that the Rust crates and npm packages ship; a list at the end names those that ship none. They do **not** cover native or Android libraries.

## Dependencies

The [inventory](dependencies.md) lists Rust crates and npm packages with versions, licences and source addresses, from the three lockfiles. `node scripts/licences.mjs --check` runs in CI and fails on a licence that is missing or not in the accepted list of the script. Choices for the team to confirm:

* MPL-2.0 (`cssparser`, `selectors` and others), LGPL-2.1 (`libmpv2`, `libmpv2-sys`), CDLA-Permissive-2.0 (`webpki-roots`, certificate data), CC-BY-4.0 (`caniuse-lite`, a build tool) and Python-2.0 (`argparse`, a build tool) are accepted by the script.
* The Android npm list is wider than what the APK bundles.

## Native binaries

| Binary | Build | Licence declared | Source |
| --- | --- | --- | --- |
| Windows `libmpv-2.dll` | mpv `20261227-git-5338090dfa`, x86_64, from [zhongfly/mpv-winbuild](https://github.com/zhongfly/mpv-winbuild), mirrored in our `deps-libmpv-20261227` release ([script](../../scripts/setup-libmpv.ps1)) | GPL build | mpv commit `5338090dfa`; FFmpeg and the other statically linked parts are not listed by us |
| Linux `libmpv.so.2` and what it links | Ubuntu 24.04 packages of the machine that builds the AppImage | mpv: GPL or LGPL per file; several linked libraries are GPL (x265 among them) | Ubuntu source packages |

`node scripts/licences.mjs --appdir <extracted AppImage>` lists every shared library of a built AppImage with its package, version, source package and declared licences; the desktop workflow keeps that list with each installer. A build in a development container held 329 libraries from 235 packages; its versions are not those of a release build.

## Fonts, icons, logo and themes

| Asset | Origin | Terms |
| --- | --- | --- |
| Inter, Atkinson Hyperlegible | `@fontsource` packages, bundled in the desktop application | OFL-1.1; the text is in the notices |
| Desktop application icon (`src-tauri/icons`) | Added by a team member; a placeholder play symbol | Believed to be original work: to confirm |
| Android launcher icons (`mipmap-*`) | The React Native template | Template: MIT. They show the Android robot, which Google licenses CC BY 3.0 with a required attribution |
| Logo proposals (`docs/branding/logo`) | Team documents, not shipped | To confirm when one is chosen |
| Themes (`themes/*.json`) | Written for the project, data only | GPL-3.0 with the repository |

## Extension packages

The three packages (Internet Archive, TVmaze, sleep timer) are built from `extensions/` under GPL-3.0; their crates are in the inventory and the notices. A package holds only `manifest.json` and the module: a package distributed **on its own** carries no licence text or source link.

## Demo media

Not shipped in any installer: [the setup script](../../scripts/demo-setup.sh) downloads them and writes `ATTRIBUTION.md` next to them. The [manifest](../../scripts/demo-library/manifest.json) is the per-item evidence of [#48](https://github.com/salokino-app/Salokino/issues/48), with source, licence, evidence address and credit for each item, and [PD-006](../project_decision/006-demo-library.md) records the selection: 10 films (CC BY 2.5, 3.0 or 4.0), 3 episodes (CC BY 3.0 or 4.0), 50 tracks (49 CC BY 4.0, 1 CC0) and 3 podcast episodes (CC BY-SA 4.0). The evidence pages were not opened again for this record.

## Providers

**The providers' own pages could not be read**: their hosts are blocked in the environment used. The "found" column is from web search excerpts on **29 December 2026**, partly third-party pages, and every row is **to verify** on the page itself.

| Provider | What the code does | Found (to verify) | Reference |
| --- | --- | --- | --- |
| TMDB | Recognition with the user's own API key. Responses and posters are cached **without expiry**. The sentence "This product uses the TMDB API but is not endorsed or certified by TMDB." is shown in Settings; no TMDB logo | Attribution with that sentence and the TMDB logo; free for non-commercial use; caching only for a reasonable period (six months is quoted by third parties) | [API terms](https://www.themoviedb.org/api-terms-of-use) |
| MusicBrainz | Album lookup, on by default, `SALOKINO_MUSIC_ENRICHMENT=off` disables it. Identifying User-Agent, one request every 1.1 s, credit on the Music page | User-Agent with contact required; about one request per second; core data CC0, supplementary data CC BY-NC-SA | [Rate limiting](https://musicbrainz.org/doc/MusicBrainz_API/Rate_Limiting), [data licence](https://musicbrainz.org/doc/About/Data_License) |
| Cover Art Archive | Downloads covers and caches them locally | No reuse licence: images stay the property of their owners | [Cover Art Archive](https://musicbrainz.org/doc/Cover_Art_Archive) |
| TVmaze | Extension: series information and pictures, credit and link on the series page, cached with an expiry | CC BY-SA 4.0 with credit and link; about 20 calls in 10 s; commercial use read differently by different sources | [API](https://www.tvmaze.com/api) |
| Internet Archive | Extension: a fixed list of two CC BY 3.0 films, credit shown with each | The Archive does not guarantee the rights status of items; its terms page and automated-access rules were not seen | [Terms](https://archive.org/about/terms.php) |

## Open

Before a public release:

1. **Corresponding source for GPL and LGPL binaries.** Neither installer ships or offers the source of libmpv, FFmpeg, x265 and the other native libraries. The team has to choose how (hosting the exact sources with each release, or a written offer) and, for Windows, to identify what the prebuilt DLL contains.
2. **Notices for native libraries** are not in the installers: AppImage libraries and the Windows DLL.
3. **Android libraries** (Maven: React Native, Hermes, AndroidX and others) are neither inventoried nor in the notices; this needs a Gradle run with the Android SDK.
4. **Android robot icon**: replace it with our own or add the attribution.
5. **Provider terms**: read the five references above, then decide on the TMDB cache duration and logo.
6. **Cover art** has no reuse licence: decide whether caching it for personal display is acceptable.
7. **Standalone extension packages** and **Rust crates or npm packages without a licence file**: add the missing texts if required.
8. Check the Windows installer and the APK for the notices once built.
