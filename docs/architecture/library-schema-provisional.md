# Library schema (provisional)

Replaced by [Database schema](database.md); kept as a record of the first tables.

> Provisional. This schema supports local folder sources (#27) and video recognition (#28). Issue #12 owns the full library model and its migration from these tables.

The database is `library.db` in the application data folder, opened with `rusqlite` (bundled SQLite) in WAL mode with foreign keys on ([ADR-004](../adr/004-local-persistence.md)).

## Migrations

The schema version is SQLite's `user_version`. `MIGRATIONS` in `apps/desktop/src-tauri/src/library/migrations.rs` is an ordered list of SQL scripts; at startup each script not yet applied runs in its own transaction, then `user_version` is raised. A released script is never edited: a change is a new entry. A database newer than the app is refused.

## Tables (version 1)

Conventions follow [Data model: users](data-model-users.md): `INTEGER` identifiers, ISO 8601 UTC `TEXT` timestamps, enumerations checked with `CHECK`.

| Table        | Column            | Type    | Null | Description                                         |
| ------------ | ----------------- | ------- | ---- | --------------------------------------------------- |
| `source`     | `id`              | INTEGER | No   | Primary key.                                        |
|              | `name`            | TEXT    | No   | Name given by the user.                             |
|              | `kind`            | TEXT    | No   | `local`, or `smb` since version 15.                  |
|              | `path`            | TEXT    | No   | Canonical absolute folder path, or `smb://server[:port]/share`; unique. |
|              | `created_at`      | TEXT    | No   | When the source was added.                          |
|              | `last_scanned_at` | TEXT    | Yes  | End of the last successful scan.                    |
| `media_file` | `id`              | INTEGER | No   | Primary key.                                        |
|              | `source_id`       | INTEGER | No   | Source, `ON DELETE CASCADE`.                        |
|              | `path`            | TEXT    | No   | Path relative to the source folder, unique per source. |
|              | `kind`            | TEXT    | No   | `video` or `audio`.                                 |
|              | `size_bytes`      | INTEGER | No   | Size, used to detect changes.                       |
|              | `modified_at`     | TEXT    | No   | File modification time (second precision), used to detect changes. |

## Tables added in version 2

| Table | Columns | Purpose |
| --- | --- | --- |
| `media_metadata` | `file_id` (primary key, references `media_file.id` with cascading delete), `tmdb_id`, `media_type`, `title`, `year`, `summary`, `age_rating`, `certification`, `certification_region`, `poster_name` | One match per scanned file. The type identifies a TMDB movie or episode. Year, summary, rating, region and poster are nullable. |
| `tmdb_response` | `request` (text primary key), `body` (JSON text) | Shared successful search and detail responses. The request URL includes search parameters and excludes the API key. |

The background worker runs after a successful scan when the desktop process has a nonblank `TMDB_API_KEY`. It matches the parsed title against TMDB titles and original titles. Episodes use their own title, air year and synopsis, and share the series poster and certification. The webview supplies the region from its locale. When the region or its classification is missing, the worker looks for a US certification. The original label and country are retained. The nullable `age_rating` stores the ADR-017 bands (0, 7, 12, 16, 18). The provisional US mapping groups G/TV-G/TV-Y at 0, PG/TV-PG/TV-Y7/TV-Y7-FV at 7, PG-13/TV-14 at 12, R at 16, and NC-17/TV-MA at 18. French U/TP maps to 0. Numeric minimum ages through 18 round up to the next band. Missing and unmapped classifications stay unrated.

Posters are saved under `posters/` beside `library.db`. Files with the same TMDB poster name share the download. Responses and artwork survive source removal and are reused on subsequent scans. A rescan retries failed requests. Tiles show 185-pixel-wide copies kept under `thumbnails/`, made on first display. The async `library_media` command reads from SQLite, returns the local poster path and falls back to the original filename for any file without a match.

## Scan

A rescan compares the folder with the `media_file` rows of the source: a new path is added, a path whose size or modification time changed is updated, a missing path is deleted. Removing a source deletes its rows only, never files on the disk. Hidden files and folders are skipped.

## To align with #12

- Folders: a source path is canonicalized, unique, never a filesystem root, and never nested in (or around) another source. A folder that cannot be read during a scan keeps its rows (partial scan). A folder that is missing or looks empty while the library holds files is reported as offline and the rows are kept; the user removes the source to clear them. A source path must be absolute.
- Scan state: files that disappear are deleted here; #12 may want a `missing` state and a source-offline state instead ([ADR-020](../adr/020-network-share-discovery-and-failures.md)).
- Issue #12 will define shared film, series, season, episode and track identities, cache retention and search indexing.
- Media references from [Data model: users](data-model-users.md) (`media_kind` + `media_id`) cannot point to `media_file` until the playable entities exist.

## SMB sources (#58)

An SMB source stores `smb://server[:port]/share` as its path, never a user name or password; the login is a `source_credential` reference. Its files are listed over SMB2/3 with `/`-separated relative paths and go through the same add, update and remove rules as a folder. libmpv reads them through the `salokino-smb://` stream callbacks registered by `smb/stream.rs` ([ADR-005](../adr/005-network-media-source-protocol.md)). Subtitle files next to a video on a share are not loaded yet.

## Source states (#59)

`library/health.rs` keeps the state of each source in memory: `online`, `offline`, `refused` or `share-not-found`. They are checked at launch and after a scan; an offline source is tried again every 30 seconds and scanned when it is back. A refused login is only retried on request. `library_source_states`, `library_retry_source` and the `source-state` event carry them to the interface, without paths or logins. Playback from a source known to be unavailable is refused with its reason; a failure while reading from a share stops playback, keeps the position and returns to the library. A read is given 15 seconds, connecting 10. A file found to be moved or removed triggers a rescan of its source, which drops it from the library.

The outage tests stop and pause the Samba container: add `SALOKINO_SMB_CONTAINER=<name>` to the variables of [ADR-005](../adr/005-network-media-source-protocol.md#implementation-58) and run `cargo test --lib smb_source -- --ignored --test-threads=1`.

## Profile playback (#74)

One migration adds `watch_history` (one row per session) and `watch_progress` (latest position and status per profile and video). Times are UTC and positions are milliseconds. `playback_profile` holds the autoplay preference until #61 supplies the profile table. `playback_item` maps both indexed paths and loose videos to a stable integer. Its optional `file_id` references the scanner's row with cascading deletes. The temporary media kind is `video`.

The player pins the active profile at session start. It checkpoints every ten seconds and on pause, completed seek, failure, replacement, stop and shutdown. A crash can leave an open history row. Positions under 30 seconds leave no resume point. A replay keeps its finished badge through 30 seconds. History records threshold completion independently of retaining a resume point.

Until recognition is merged, a folder containing several videos stands in for one series. The same natural filename ordering drives Continue watching and autoplay. A catalogued offline file keeps its place. An unindexed gap in episode numbers cannot be detected. The final ten seconds stand in for credit markers. The fallback destination is the video list until series detail is available.

Integration points:

- After rebasing on #28, append the playback migration after its recognition migration. In `library/watch.rs`, `playback_item` is the identity adapter. `video_folders`, `siblings` and `next_episode` provide grouping and ordering. Use #28's `filename::parse` and `media_metadata.file_id` / `media_type` there to distinguish films, skip season zero and order episodes across seasons. Existing file-backed progress must keep its identity.
- #61 replaces `default_profile` and calls `switch_active_profile` after authorizing a switch. Parental policy belongs in `parental_control_allows_playback`. Automatic candidates pass this check before the countdown and again before loading.
- #52 can use the same Rust player operations, `player_snapshot`, `player-state`, `library_watch_state` and `watch-changed` as the desktop. Read a snapshot after subscribing. Up-next decisions carry a session ID so a delayed action cannot select another session's episode. Rust owns the countdown and reloads the active profile's autoplay preference at dispatch.

## Theme settings

A later migration adds `playback_profile.theme_id` (the theme of a profile, empty for the installation default) and the `app_setting` table of the [users data model](data-model-users.md#app_setting), of which only `ui.default_theme` is read ([Themes](themes.md)). Its `updated_by_profile_id` has no foreign key until the profile table exists.

Another migration adds `playback_profile.subtitle_style` ([Subtitles](subtitles.md)).
A further one adds `playback_profile.accessibility` ([Text size and motion](accessibility.md)).
