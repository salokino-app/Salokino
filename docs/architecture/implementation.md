# How it works

[<-- Overview](overview.md)

How the delivered features are implemented, with the file to open for each. Tables are in [Database schema](database.md), the remote protocol in [Pairing](api-pairing.md) and [Remote control API](api-reference.md). Paths below are relative to the repository root; `src-tauri` means `apps/desktop/src-tauri`.

## Permission boundaries

| Boundary | Rule | Where |
|---|---|---|
| Webview to Rust | The interface only calls the Tauri commands registered in `lib.rs`. Rust decides; hiding a button is never the check | `src-tauri/src/lib.rs` |
| Admin actions | `Auth::authorize` needs an enabled admin as the active profile and a PIN session (idle limit 10 minutes). Permissions: profiles, sources, settings, extensions, downloads | `src-tauri/src/auth/mod.rs` |
| PINs and recovery code | Argon2id hashes. 5 wrong attempts block for 60 s | `auth/mod.rs` |
| Child profiles | `parental::Access` filters browsing, search, pictures, playback, lists, downloads and the remote API. An unrated video is hidden; an unknown or disabled profile sees nothing | `src-tauri/src/parental/mod.rs` |
| Secrets | OS keyring, or a vault file encrypted under a master password of 8 characters or more. SQLite holds references only | `src-tauri/src/secrets/` |
| Phone | TLS with a pinned certificate and a per-device token; navigation is refused while the admin settings are unlocked on the TV | `src-tauri/src/remote/` |
| Extensions | Wasm guests call one host function; every operation is checked against the accepted grants | `crates/media-core/src/extensions/` |

For example, adding a source runs `library_add_source`, which calls `library.authorize(&auth, Permission::ManageSources)` before touching the database. A new admin command needs that call and a line in the refusal test of `auth/commands.rs`.

The accounts and roles are described in [Users and permissions](users-and-permissions.md).

## Scanning

1. `library_add_source` or `library_rescan_source` starts a thread and returns; progress arrives as `library-scan` events.
2. A local folder is walked (`library/scan.rs`), a share is listed over SMB (`library/smb_source.rs`, at most 32 folders deep). Hidden entries are ignored; files are kept by extension.
3. The difference is applied in one transaction: new, changed (size or modification time) and gone files. An unreadable sub-folder keeps its files. A folder that suddenly looks empty is treated as unmounted: nothing is removed and the error says so. Files on disk are never deleted.
4. Music files are indexed from their tags (`library/music/`).
5. Then, without blocking the library, TMDB recognition of videos (only with `TMDB_API_KEY`) and MusicBrainz and Cover Art Archive lookups (unless `SALOKINO_MUSIC_ENRICHMENT=off`). A provider failure keeps what is already cached.

A share that cannot be reached is shown as offline, login refused or share not found, and retried every 30 s (`library/health.rs`, [ADR-020](../adr/020-network-share-discovery-and-failures.md)). Connecting is limited to 10 s and a read to 15 s. The loss of a local folder is noticed when it is next used.

## Adding a recognition rule

Recognition reads the file path only (`library/filename.rs`) and returns a film (title and year) or an episode (series, season, number):

| Path | Result |
|---|---|
| `Films/Arrival (2016).mkv` | film *Arrival*, 2016 |
| `Shows/Dark/Season 1/S01E02.mkv` | *Dark*, season 1, episode 2 |
| `Shows/Dark/1x03 - Past.mkv` | *Dark*, season 1, episode 3 |

To add a form:

1. Add lines to `src-tauri/tests/fixtures/filenames.tsv`, tab separated: `path`, `title`, `year` for a film; `path`, `series`, `season`, `episode` for an episode; the path alone for a name that must stay unrecognised.
2. Add or widen a regular expression in `library/filename.rs`, before the film rule if it is an episode form.
3. Run `cargo test -p desktop-app filename`.
4. Rescan a source. A file an admin corrected keeps its correction ([how to correct](../guides/user-guide.md)).

An extension cannot add recognition rules.

## Metadata and picture caches

| Data | Stored in | Refreshed |
|---|---|---|
| TMDB answers | `tmdb_response`, keyed by the request without the key | Kept; a cached answer is not requested again |
| Posters | `posters/`, served by `library_poster` after a parental check | Kept |
| Tile copies | `thumbnails/`, 185 px wide, made on first display | Kept |
| Music and podcast artwork | `image_cache` and `images/`, JPEG or PNG up to 5 MiB | Kept |
| MusicBrainz, Cover Art Archive, feeds | `metadata_cache` | Music: kept. Feeds: when an admin refreshes |
| Extension series information | `extension_series` | A match after 7 days, no match after 1 day |

Browsing, search and details read only these caches, so they work offline. There is no size limit or eviction for the caches; the storage limit covers downloads only. The TMDB terms on caching are an open item of [Obligations](../legal/obligations.md).

## Native playback

libmpv draws the video itself, beneath a transparent webview, so no frame crosses Tauri ([ADR-015](../adr/015-video-rendering-with-libmpv-in-tauri.md)).

* Linux: libmpv's OpenGL render API into a `GtkGLArea` under the WebKitGTK webview (`player/linux.rs`).
* Windows: the window handle is given to mpv as `wid` (`player/mod.rs`). It is built but has not been tried on Windows.
* Hardware decoding is `hwdec=auto-safe` on both.
* Share files are read through libmpv stream callbacks backed by the Rust SMB client (`smb/stream.rs`), so libmpv never sees the login.
* `player/tracks.rs` is the only place that calls `loadfile`; it follows the load, lists audio and subtitle tracks and adds subtitle files found next to the video.
* `player/playback.rs` keeps the session: progress saved every 10 s while playing, resume 5 s before the saved position, the next-episode countdown, and the queue (`player/queue.rs`, at most 5,000 entries).

The interface follows the `player-state` event.

## Profiles

The active profile lives in the Rust `Library` and is published on a watch channel; `profile-changed` tells the interface to reload. Switching stops playback, empties the queue and cancels extension timers. Lists, progress, history, theme, subtitle style, text size and motion are stored per profile. Leaving a child profile needs the parental PIN, and a profile may have its own 4-digit lock.

## Downloads

Files of an SMB share and podcast episodes can be saved. `downloads/worker.rs` transfers one job at a time and checks the parental rules and the source again when the job starts. Files are named `salokino-dl-<job>.<extension>` in a folder outside the sources, so nothing else is ever deleted. The limit is 20 GiB until an admin changes it. A transfer stalled for 30 s fails, and a job interrupted by closing the application is marked failed, to retry. Only a complete copy is played, and it plays without its source. See [Offline downloads](offline-downloads.md).

## Remote control

* The TV serves HTTPS and WSS on port 8443 with its own certificate (`remote-identity.json` in the application data folder). The pairing window lasts 5 minutes and closes after 5 wrong proofs ([Pairing](api-pairing.md)).
* Commands are in [Remote control API](api-reference.md), with the events `profile.changed`, `media.changed`, `queue.changed`, `library.changed`, `source.status`, `playback.tracks`, `playback.state` and `playback.progress`.
* Navigation keys reach React as a `remote-key` event and drive the same focus model as the keyboard.
* The TV announces `_salokino._tcp` through Avahi on Linux (over D-Bus) and `DnsServiceRegister` on Windows ([ADR-007](../adr/007-mdns-zeroconf.md)). SMB servers are looked up separately with `mdns-sd` when adding a share.
* Video links are probed, then played by libmpv with web protocols only; uploaded songs (MP3, Ogg, WAV, up to 100 MiB) are kept for up to 24 hours ([API](api-reference.md#send-media-to-the-tv)).

## Android application

React Native 0.88 and TypeScript in `apps/mobile`, with Kotlin modules in `android/app/src/main/java/com/salokino/mobile/`.

| Part | Files |
|---|---|
| Find the TV (`NsdManager`) | `discovery/*.kt`, `src/discovery/` |
| Pinned TLS, events, QR scanner, file picker and song upload | `pairing/*.kt` (OkHttp, ZXing), `src/pairing/`, `src/share/` |
| Stored pairing, encrypted with an Android Keystore key | `src/secureStorage.ts` (`react-native-keychain`) |
| Remote screen, library, queue and lists | `src/remote/`, `src/library/` |

`minSdk` 24, `targetSdk` 36, `compileSdk` 37, application id `com.salokino.mobile`; the manifest asks for Internet, network state and vibration. Build steps are in the [README](../../README.md#android-app) and signing in [the mobile README](../../apps/mobile/README.md). The Kotlin modules were not built with Gradle where they were written (only type-checked); the `android-debug` CI job would be their first build.

## Themes and extensions

* [Themes](themes.md): the JSON format, validation and contrast rules. A new bundled theme is a file in `themes/`, added to `BUNDLED` in `src-tauri/src/theme.rs`.
* [Extension package](extension-package.md) and [host API](extension-api.md): manifest, grants, limits and lifecycle. The runtime is `crates/media-core`, the application side `src-tauri/src/extensions/`, the delivered guests `extensions/`. Start from the [developer guide](../guides/extension-development.md).

## Native dependencies

| Platform | Needed at run time | Build |
|---|---|---|
| Linux | libmpv 2 (mpv 0.35 or later), WebKitGTK 4.1, GTK 3. Optional: Secret Service, Avahi, speech-dispatcher | `pkg-config`, the development packages of the [README](../../README.md#manual-prerequisites) |
| Windows | `libmpv-2.dll` (shipped), WebView2, Credential Manager, DNS-SD | Microsoft C++ Build Tools, `scripts/setup-libmpv.ps1` |
| Android | None beyond the system | JDK 17 and 25, Android SDK, NDK, CMake |

The AppImage carries its libraries; their list and licences are covered in [Obligations](../legal/obligations.md).
