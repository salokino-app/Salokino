# Data model: library fields

[<-- Data model: library](data-model-library.md)

This reference lists every library table and field with its type, nullability, description and example. The relationships, scan lifecycle, caches, indexes, full-text search and migrations are in [Data model: library](data-model-library.md).

This is the design model; the implemented tables are in [Database schema](database.md).

## Field dictionary

### `source`

A `source` is a local folder, an SMB share or an HTTP(S) media base. SMB is the only network filesystem protocol in v1 ([ADR-005](../adr/005-network-media-source-protocol.md)); HTTP sources are read-only direct media, not WebDAV. A direct single-file source has `capabilities.browse=false` and is not part of a directory scan; only browsable sources get an incremental `scan_run`.

| Field                    | Type    | Nullable | Description                                                                                                                     | Example                                                      |
| ------------------------ | ------- | -------- | ------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------ |
| `id`                     | INTEGER | No       | Primary key.                                                                                                                    | `1`                                                          |
| `kind`                   | TEXT    | No       | `local`, `smb` or `http`. `http` covers HTTP and HTTPS.                                                                         | `smb`                                                        |
| `display_name`           | TEXT    | No       | Name shown in the source picker.                                                                                                | `Living room NAS`                                            |
| `location_key`           | TEXT    | No       | Canonical, immutable location used for uniqueness: absolute path, `smb://host/share`, or base URL.                                | `smb://nas.lan/media`                                        |
| `root_path`              | TEXT    | Yes      | Absolute folder for a local source; empty for other kinds.                                                                      | `null`                                                       |
| `host`                   | TEXT    | Yes      | Host name or address for SMB and HTTP sources.                                                                                  | `nas.lan`                                                    |
| `share`                  | TEXT    | Yes      | SMB share name.                                                                                                                 | `media`                                                      |
| `base_url`               | TEXT    | Yes      | Base URL for an HTTP source.                                                                                                    | `https://example.org/media/`                                 |
| `status`                 | TEXT    | No       | `online`, `offline`, `credentials_refused` or `share_not_found`. Defaults to `offline` until the first connection succeeds.    | `online`                                                     |
| `capabilities`           | TEXT    | No       | JSON object validated by Rust; keys `browse`, `download`, `seek` and `live`.                                                    | `{"browse":true,"download":true,"seek":true,"live":false}`   |
| `is_enabled`             | BOOLEAN | No       | Disabled sources are not contacted and their items are treated as offline. Default `1`.                                         | `1`                                                          |
| `last_scan_started_at`   | TEXT    | Yes      | Start of the most recent scan; mirrored from `scan_run` for quick display.                                                       | `2026-11-28T20:15:00Z`                                       |
| `last_scan_completed_at` | TEXT    | Yes      | Completion of the most recent completed scan, including `completed_with_errors`; empty while a scan runs or after a failure.   | `2026-11-28T20:19:12Z`                                       |
| `last_error`             | TEXT    | Yes      | Last connection or scan error, cleared on success.                                                                              | `null`                                                       |
| `created_at`             | TEXT    | No       | Creation time.                                                                                                                  | `2026-11-28T20:15:00Z`                                       |
| `updated_at`             | TEXT    | No       | Last change to the source row.                                                                                                  | `2026-11-28T20:19:12Z`                                       |

Rust validates that a local source has `root_path`, an SMB source has `host` and `share`, and an HTTP source has `base_url`; the unused location columns are empty. `location_key` is derived from those fields and does not change while the source exists.

`source.status` values map from the four ADR-020 states. A local source uses `online`/`offline`; `share_not_found` means the configured folder no longer exists. `credentials_refused` is unused for local sources. The UI retries an offline source every 30 s and offers a Retry button ([ADR-020](../adr/020-network-share-discovery-and-failures.md)).

The users-model `source_credential.source_id` references `source.id`. The library side never stores the secret; for SMB, the username, domain and password are one JSON entry in the keychain or vault.

### `media_file`

One row per media file observed on a configured source. Files that cannot yet be recognised still have a row; they gain `media_file_item` links when recognition succeeds. The download model manages offline copies; they are not `media_file` rows. Sidecar `.srt` and `.lrc` files are not separate `media_file` rows: playback resolves subtitle sidecars next to the media file, and `.lrc` lyrics are read into `track.lyrics`.

| Field              | Type    | Nullable | Description                                                                                                                              | Example                                                        |
| ------------------ | ------- | -------- | ---------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------- |
| `id`               | INTEGER | No       | Primary key.                                                                                                                             | `418`                                                          |
| `source_id`        | INTEGER | No       | Foreign key to `source`; deleting the source cascades this row.                                                                          | `1`                                                            |
| `relative_path`    | TEXT    | No       | Path relative to the source root, with `/` separators and no leading slash; unique per source.                                           | `films/Big Buck Bunny (2008).mp4`                              |
| `file_name`        | TEXT    | No       | Final path component, used for display and filename search.                                                                              | `Big Buck Bunny (2008).mp4`                                    |
| `size_bytes`       | INTEGER | Yes      | Size reported by the source; empty when the source does not report one.                                                                  | `110916740`                                                    |
| `modified_at`      | TEXT    | Yes      | Modification time reported by the source, in UTC.                                                                                        | `2026-10-02T09:14:00Z`                                         |
| `file_identity`    | TEXT    | Yes      | Opaque identity from the source: device and inode for a local file, file ID for SMB, or a stable HTTP validator.                         | `smb:file-id:7f3a21`                                           |
| `quick_hash`       | TEXT    | Yes      | SHA-256 of the size and the first and last 64 KiB; changed-file shortcut.                                                               | `3f9a...c21d`                                                  |
| `content_hash`     | TEXT    | Yes      | SHA-256 of the whole file, computed only when `quick_hash` differs or recognition is ambiguous.                                          | `bdad...2cf4`                                                  |
| `scan_state`       | TEXT    | No       | `present`, `missing` or `removed`. Defaults to `present`.                                                                                 | `present`                                                      |
| `last_scan_action` | TEXT    | Yes      | Last action that changed the row: `added`, `modified`, `missing`, `restored`, `removed` or `error`. Unchanged files retain the old value. | `added`                                                        |
| `last_scan_run_id` | INTEGER | Yes      | Scan run that last observed the file; foreign key to `scan_run`, `ON DELETE SET NULL`.                                                   | `12`                                                           |
| `first_seen_at`    | TEXT    | No       | First successful observation.                                                                                                            | `2026-11-28T20:15:00Z`                                         |
| `last_seen_at`     | TEXT    | No       | Last successful observation, including unchanged files.                                                                                  | `2026-11-28T20:19:12Z`                                         |
| `missing_since`    | TEXT    | Yes      | When the file was first marked missing; cleared when it returns.                                                                         | `null`                                                         |
| `removed_at`       | TEXT    | Yes      | When an admin deliberately removed the file; empty for present and missing files.                                                        | `null`                                                         |
| `updated_at`       | TEXT    | No       | Last change to this row.                                                                                                                 | `2026-11-28T20:19:12Z`                                         |

`UNIQUE (source_id, relative_path)` is the scanner's path identity. `file_identity` and the hashes detect content changes and help diagnose a file that moved; they are not unique keys. A `removed` row is a tombstone: it retains its path and hashes but has no `media_file_item` links.

### `scan_run`

One row per scan attempt, including failed and cancelled attempts. Scan history is deleted with its source.

| Field                     | Type    | Nullable | Description                                                                                                          | Example                |
| ------------------------- | ------- | -------- | -------------------------------------------------------------------------------------------------------------------- | ---------------------- |
| `id`                      | INTEGER | No       | Primary key.                                                                                                         | `12`                   |
| `source_id`               | INTEGER | No       | Foreign key to `source`; deleting the source cascades this row.                                                       | `1`                    |
| `mode`                    | TEXT    | No       | `incremental` (size, modification time and identity first), `full` (re-read and re-hash every file) or `cleanup` (admin confirms missing files as removed). | `incremental`          |
| `status`                  | TEXT    | No       | `running`, `completed`, `completed_with_errors`, `failed` or `cancelled`.                                             | `completed`            |
| `started_at`              | TEXT    | No       | Start time.                                                                                                          | `2026-11-28T20:15:00Z` |
| `finished_at`             | TEXT    | Yes      | End time; empty while running.                                                                                       | `2026-11-28T20:19:12Z` |
| `files_seen`              | INTEGER | No       | Media files enumerated by the run. Default `0`.                                                                      | `212`                  |
| `files_added`             | INTEGER | No       | New files added. Default `0`.                                                                                        | `4`                    |
| `files_modified`          | INTEGER | No       | Files whose content or recognition inputs changed. Default `0`.                                                      | `1`                    |
| `files_missing`           | INTEGER | No       | Present files not seen in this successful run. Default `0`.                                                          | `0`                    |
| `files_removed`           | INTEGER | No       | Missing files confirmed as removed by a `cleanup` run. Default `0`.                                                  | `0`                    |
| `error_message`           | TEXT    | Yes      | First fatal or summary error; per-file errors are in `scan_file_result`.                                              | `null`                 |
| `triggered_by_profile_id` | INTEGER | Yes      | Admin who requested the scan; empty for an automatic scan. Cross-model foreign key to `profile`, `ON DELETE SET NULL`. | `1`                    |

`completed_with_errors` means the directory walk finished but some files could not be read. Those files were seen, so they are not marked missing. Missing reconciliation runs only when the walk completed; `failed` and `cancelled` runs never reconcile.

### `scan_file_result`

A change journal for diagnostics and scan review. It does not duplicate unchanged files.

| Field                   | Type    | Nullable | Description                                                                                                      | Example                            |
| ----------------------- | ------- | -------- | ---------------------------------------------------------------------------------------------------------------- | ---------------------------------- |
| `id`                    | INTEGER | No       | Primary key.                                                                                                     | `9012`                             |
| `scan_run_id`           | INTEGER | No       | Foreign key to `scan_run`; deleting the run cascades this row.                                                   | `12`                               |
| `media_file_id`         | INTEGER | Yes      | Foreign key to `media_file`, `ON DELETE SET NULL`. Empty when the file row was purged after this result.          | `418`                              |
| `relative_path`         | TEXT    | No       | Path at the time of the result; retained as a tombstone when `media_file_id` is empty.                            | `films/Big Buck Bunny (2008).mp4`  |
| `action`                | TEXT    | No       | `added`, `modified`, `missing`, `restored`, `removed` or `error`.                                                | `added`                            |
| `previous_size_bytes`   | INTEGER | Yes      | Size before a modification or removal.                                                                           | `null`                             |
| `previous_modified_at`  | TEXT    | Yes      | Modification time before a modification or removal.                                                              | `null`                             |
| `previous_content_hash` | TEXT    | Yes      | Content hash before a modification or removal.                                                                   | `null`                             |
| `error_message`         | TEXT    | Yes      | Read or parse error for an `error` result.                                                                       | `Permission denied`                |
| `created_at`            | TEXT    | No       | When the result was written.                                                                                     | `2026-11-28T20:19:12Z`             |

### `media_file_item`

Maps a physical file to a playable item. It supports a file holding several items, an item split across several files, and duplicate copies.

| Field            | Type    | Nullable | Description                                                                                                                  | Example   |
| ---------------- | ------- | -------- | ---------------------------------------------------------------------------------------------------------------------------- | --------- |
| `id`             | INTEGER | No       | Primary key.                                                                                                                 | `7701`    |
| `media_file_id`  | INTEGER | No       | Foreign key to `media_file`; deleting the file cascades this row.                                                            | `418`     |
| `media_kind`     | TEXT    | No       | Playable kind only: `film`, `episode`, `track` or `podcast_episode`.                                                         | `film`    |
| `media_id`       | INTEGER | No       | Identifier of the item in its library table.                                                                                 | `17`      |
| `copy_index`     | INTEGER | No       | Groups the parts of one complete copy. A second copy of the same item gets the next value. Default `0`.                      | `0`       |
| `part_index`     | INTEGER | No       | Zero-based part within that copy; a single-file item is part `0`. Default `0`.                                               | `0`       |
| `start_offset_ms` | INTEGER | Yes      | Start of this item inside a shared file, for example a multi-episode file. Empty means the start of the file.                | `null`    |
| `end_offset_ms`  | INTEGER | Yes      | End of this item inside a shared file. Empty means the end of the file.                                                      | `null`    |
| `created_at`     | TEXT    | No       | When the link was created.                                                                                                   | `2026-11-28T20:15:00Z` |

`UNIQUE (media_file_id, media_kind, media_id, copy_index, part_index)` prevents the same part from being linked twice from one file. A multi-episode file has one row per episode with the same `copy_index` and the episode's offsets. A split film has one row per file with increasing `part_index` and empty offsets.

### `film`

| Field                 | Type    | Nullable | Description                                                                                                                   | Example                |
| --------------------- | ------- | -------- | ----------------------------------------------------------------------------------------------------------------------------- | ---------------------- |
| `id`                  | INTEGER | No       | Primary key.                                                                                                                  | `17`                   |
| `title`               | TEXT    | No       | Display title.                                                                                                                | `Big Buck Bunny`       |
| `sort_title`          | TEXT    | No       | Title normalised for A–Z browsing; leading articles moved to the end.                                                         | `Big Buck Bunny`       |
| `original_title`      | TEXT    | Yes      | Title in its original language when it differs from `title`.                                                                  | `null`                 |
| `year`                | INTEGER | Yes      | Release year.                                                                                                                 | `2008`                 |
| `overview`            | TEXT    | Yes      | Synopsis from the provider or a manual correction.                                                                            | `A giant rabbit takes revenge on three bullying rodents.` |
| `runtime_ms`          | INTEGER | Yes      | Runtime in milliseconds.                                                                                                      | `596000`               |
| `age_rating`          | INTEGER | Yes      | `0`, `7`, `12`, `16` or `18`; empty means unrated and hidden from child profiles.                                             | `0`                    |
| `age_rating_source`   | TEXT    | Yes      | `provider` or `admin`; empty exactly when `age_rating` is empty.                                                              | `provider`             |
| `metadata_provider`   | TEXT    | Yes      | `tmdb` when the item was matched online; empty for manual entries.                                                            | `tmdb`                 |
| `metadata_external_id`| TEXT    | Yes      | Provider identifier.                                                                                                          | `10378`                |
| `poster_image_key`    | TEXT    | Yes      | Foreign key to `image_cache.cache_key`; primary poster.                                                                        | `9c4e...a1f2`          |
| `backdrop_image_key`  | TEXT    | Yes      | Foreign key to `image_cache.cache_key`; wide background.                                                                       | `7b31...d90e`          |
| `added_at`            | TEXT    | No       | When the item entered the library.                                                                                            | `2026-11-28T20:15:00Z` |
| `updated_at`          | TEXT    | No       | Last metadata or artwork change.                                                                                              | `2026-11-28T20:15:00Z` |

The table-level check is `(age_rating IS NULL AND age_rating_source IS NULL) OR (age_rating IN (0,7,12,16,18) AND age_rating_source IN ('provider','admin'))`. `UNIQUE (metadata_provider, metadata_external_id)` prevents two rows for the same TMDB film; rows with an empty provider are not constrained.

### `series`

| Field                 | Type    | Nullable | Description                                                                                                      | Example                |
| --------------------- | ------- | -------- | ---------------------------------------------------------------------------------------------------------------- | ---------------------- |
| `id`                  | INTEGER | No       | Primary key.                                                                                                     | `42`                   |
| `title`               | TEXT    | No       | Display title.                                                                                                   | `Caminandes`           |
| `sort_title`          | TEXT    | No       | Title normalised for A–Z browsing.                                                                               | `Caminandes`           |
| `original_title`      | TEXT    | Yes      | Title in its original language when it differs.                                                                  | `null`                 |
| `year`                | INTEGER | Yes      | First release year.                                                                                              | `2013`                 |
| `overview`            | TEXT    | Yes      | Synopsis.                                                                                                        | `A llama discovers the world in three short films.` |
| `age_rating`          | INTEGER | Yes      | Effective rating for the series, inherited by every season and episode: `0`, `7`, `12`, `16` or `18`.            | `0`                    |
| `age_rating_source`   | TEXT    | Yes      | `provider` or `admin`; empty exactly when `age_rating` is empty.                                                 | `provider`             |
| `metadata_provider`   | TEXT    | Yes      | `tmdb` when matched online.                                                                                       | `tmdb`                 |
| `metadata_external_id`| TEXT    | Yes      | Provider identifier.                                                                                              | `167515`               |
| `poster_image_key`    | TEXT    | Yes      | Foreign key to `image_cache.cache_key`; primary poster.                                                           | `2d6f...b104`          |
| `backdrop_image_key`  | TEXT    | Yes      | Foreign key to `image_cache.cache_key`; wide background.                                                          | `a8c2...441f`          |
| `added_at`            | TEXT    | No       | When the series entered the library.                                                                             | `2026-11-28T20:15:00Z` |
| `updated_at`          | TEXT    | No       | Last metadata or artwork change.                                                                                 | `2026-11-28T20:15:00Z` |

The same rating check as `film` applies. An admin override writes `age_rating` and sets `age_rating_source='admin'`; provider refreshes never overwrite a row whose source is `admin`, and clearing the override restores the provider value or leaves the item unrated. There is no per-season or per-episode rating column in v1: an admin override on the series changes the effective rating of all its seasons and episodes, and Rust rebuilds their search documents.

### `season`

| Field                 | Type    | Nullable | Description                                                                                         | Example                |
| --------------------- | ------- | -------- | --------------------------------------------------------------------------------------------------- | ---------------------- |
| `id`                  | INTEGER | No       | Primary key.                                                                                        | `91`                   |
| `series_id`           | INTEGER | No       | Foreign key to `series`; deleting the series cascades this row.                                     | `42`                   |
| `season_number`       | INTEGER | No       | Season number; `0` is the specials season. Unique per series.                                       | `1`                    |
| `title`               | TEXT    | Yes      | Provider title, for example `Specials`; empty falls back to the number.                             | `Season 1`             |
| `sort_title`          | TEXT    | No       | Display title normalised for sorting.                                                               | `Caminandes Season 1`  |
| `year`                | INTEGER | Yes      | First release year of the season.                                                                   | `2013`                 |
| `overview`            | TEXT    | Yes      | Season synopsis.                                                                                    | `Three llama shorts.`  |
| `metadata_provider`   | TEXT    | Yes      | `tmdb` when matched online.                                                                         | `tmdb`                 |
| `metadata_external_id`| TEXT    | Yes      | Provider identifier.                                                                                | `22115`                |
| `poster_image_key`    | TEXT    | Yes      | Foreign key to `image_cache.cache_key`; season poster, falling back to the series poster.           | `4f0a...c781`          |
| `added_at`            | TEXT    | No       | When the season entered the library.                                                                | `2026-11-28T20:15:00Z` |
| `updated_at`          | TEXT    | No       | Last metadata or artwork change.                                                                    | `2026-11-28T20:15:00Z` |

`UNIQUE (series_id, season_number)` is the hierarchy key. Season `0` must not be merged into season `1`; specials are listed separately.

### `episode`

| Field                 | Type    | Nullable | Description                                                                                             | Example                |
| --------------------- | ------- | -------- | ------------------------------------------------------------------------------------------------------- | ---------------------- |
| `id`                  | INTEGER | No       | Primary key.                                                                                            | `311`                  |
| `season_id`           | INTEGER | No       | Foreign key to `season`; deleting the season cascades this row.                                         | `91`                   |
| `episode_number`      | INTEGER | No       | Episode number within the season; unique per season. `0` is allowed for a special or prequel.           | `1`                    |
| `title`               | TEXT    | No       | Display title.                                                                                          | `Llama Drama`          |
| `sort_title`          | TEXT    | No       | Title normalised for sorting and search.                                                                | `Llama Drama`          |
| `original_title`      | TEXT    | Yes      | Title in its original language when it differs.                                                         | `null`                 |
| `overview`            | TEXT    | Yes      | Synopsis.                                                                                               | `A curious llama meets a cactus.` |
| `runtime_ms`          | INTEGER | Yes      | Runtime in milliseconds.                                                                                | `90000`                |
| `year`                | INTEGER | Yes      | Release year.                                                                                           | `2013`                 |
| `metadata_provider`   | TEXT    | Yes      | `tmdb` when matched online.                                                                             | `tmdb`                 |
| `metadata_external_id`| TEXT    | Yes      | Provider identifier.                                                                                    | `1039315`              |
| `still_image_key`     | TEXT    | Yes      | Foreign key to `image_cache.cache_key`; episode still.                                                  | `d1b8...73ac`          |
| `added_at`            | TEXT    | No       | When the episode entered the library.                                                                   | `2026-11-28T20:15:00Z` |
| `updated_at`          | TEXT    | No       | Last metadata or artwork change.                                                                        | `2026-11-28T20:15:00Z` |

`UNIQUE (season_id, episode_number)` is the hierarchy key. The episode has no `age_rating`: its effective rating is `series.age_rating` through `season.series_id`. A multi-episode file still has one `episode` row per episode and several `media_file_item` rows with offsets.

### `artist`

| Field                 | Type    | Nullable | Description                                                                                   | Example                |
| --------------------- | ------- | -------- | --------------------------------------------------------------------------------------------- | ---------------------- |
| `id`                  | INTEGER | No       | Primary key.                                                                                  | `8`                    |
| `name`                | TEXT    | No       | Display name.                                                                                 | `Kevin MacLeod`        |
| `sort_name`           | TEXT    | No       | Name normalised for sorting; family name first where known.                                   | `MacLeod, Kevin`       |
| `overview`            | TEXT    | Yes      | Biography or provider description.                                                            | `Composer of royalty-free music.` |
| `metadata_provider`   | TEXT    | Yes      | `musicbrainz` when matched online.                                                             | `musicbrainz`          |
| `metadata_external_id`| TEXT    | Yes      | MusicBrainz artist identifier.                                                                | `b7d1...e41a`          |
| `photo_image_key`     | TEXT    | Yes      | Foreign key to `image_cache.cache_key`; artist photo.                                         | `5c3d...9f20`          |
| `added_at`            | TEXT    | No       | When the artist entered the library.                                                          | `2026-11-28T20:15:00Z` |
| `updated_at`          | TEXT    | No       | Last metadata or artwork change.                                                              | `2026-11-28T20:15:00Z` |

Names are not unique; two artists can share a name. `UNIQUE (metadata_provider, metadata_external_id)` maintains stable provider matches, and `disambiguation`-style context is recorded in `overview` until a separate field is needed.

### `album`

| Field                 | Type    | Nullable | Description                                                                                   | Example                |
| --------------------- | ------- | -------- | --------------------------------------------------------------------------------------------- | ---------------------- |
| `id`                  | INTEGER | No       | Primary key.                                                                                  | `23`                   |
| `artist_id`           | INTEGER | No       | Album artist; foreign key to `artist`, cascading with the artist.                              | `8`                    |
| `title`               | TEXT    | No       | Display title.                                                                                | `Incompetech`          |
| `sort_title`          | TEXT    | No       | Title normalised for A–Z browsing.                                                            | `Incompetech`          |
| `original_title`      | TEXT    | Yes      | Title in its original language when it differs.                                               | `null`                 |
| `year`                | INTEGER | Yes      | Release year.                                                                                 | `null`                 |
| `overview`            | TEXT    | Yes      | Album notes or provider description.                                                          | `A collection of royalty-free tracks.` |
| `is_explicit`         | BOOLEAN | No       | Album has an explicit-content flag. Default `0`.                                          | `0`                    |
| `metadata_provider`   | TEXT    | Yes      | `musicbrainz` when matched online.                                                             | `musicbrainz`          |
| `metadata_external_id`| TEXT    | Yes      | MusicBrainz release-group identifier.                                                         | `3a1f...77bc`          |
| `cover_image_key`     | TEXT    | Yes      | Foreign key to `image_cache.cache_key`; album cover.                                          | `e2a7...0c41`          |
| `added_at`            | TEXT    | No       | When the album entered the library.                                                           | `2026-11-28T20:15:00Z` |
| `updated_at`          | TEXT    | No       | Last metadata or artwork change.                                                               | `2026-11-28T20:15:00Z` |

The `artist_id` column identifies the album artist. A compilation uses a `Various Artists` artist row; individual tracks may name a different performer. `UNIQUE (metadata_provider, metadata_external_id)` maintains stable provider matches.

### `track`

| Field                 | Type    | Nullable | Description                                                                                                         | Example                |
| --------------------- | ------- | -------- | ------------------------------------------------------------------------------------------------------------------- | ---------------------- |
| `id`                  | INTEGER | No       | Primary key.                                                                                                        | `912`                  |
| `album_id`            | INTEGER | No       | Foreign key to `album`; deleting the album cascades this row. The scanner creates an `Unknown album` for loose files. | `23`                   |
| `artist_id`           | INTEGER | Yes      | Performing artist when it differs from the album artist; foreign key to `artist`, `ON DELETE SET NULL`.              | `8`                    |
| `title`               | TEXT    | No       | Display title.                                                                                                       | `Monkeys Spinning Monkeys` |
| `sort_title`          | TEXT    | No       | Title normalised for A–Z browsing.                                                                                   | `Monkeys Spinning Monkeys` |
| `disc_number`         | INTEGER | No       | Disc number within the album, from `1`. Default `1`.                                                                | `1`                    |
| `track_number`        | INTEGER | No       | Track number within the disc, from `1`; `0` for an unknown position. Default `0`.                                   | `1`                    |
| `duration_ms`         | INTEGER | Yes      | Duration in milliseconds.                                                                                            | `122000`               |
| `overview`            | TEXT    | Yes      | Notes from tags or a provider.                                                                                      | `null`                 |
| `is_explicit`         | BOOLEAN | No       | Track has an explicit-content flag. Default `0`.                                                                 | `0`                    |
| `lyrics`              | TEXT    | Yes      | Lyrics from an embedded tag or a sidecar `.lrc` file; no external lyrics provider ([ADR-021](../adr/021-lyrics-source.md)). | `null`                 |
| `lyrics_format`       | TEXT    | Yes      | `lrc` for synchronised lyrics, `plain` otherwise; empty when there are no lyrics.                                   | `null`                 |
| `metadata_provider`   | TEXT    | Yes      | `musicbrainz` when matched online.                                                                                   | `musicbrainz`          |
| `metadata_external_id`| TEXT    | Yes      | MusicBrainz recording identifier.                                                                                    | `f4c9...2e18`          |
| `cover_image_key`     | TEXT    | Yes      | Foreign key to `image_cache.cache_key`; embedded art or album cover fallback.                                       | `e2a7...0c41`          |
| `added_at`            | TEXT    | No       | When the track entered the library.                                                                                 | `2026-11-28T20:15:00Z` |
| `updated_at`          | TEXT    | No       | Last metadata or artwork change.                                                                                     | `2026-11-28T20:15:00Z` |

`UNIQUE (album_id, disc_number, track_number)` orders an album. Loose files get an `Unknown album` row so the key still applies. Lyrics are stored as text, not indexed in FTS; they are copyrighted content and can be large. `lyrics_format` is an enum with `CHECK (lyrics_format IS NULL OR lyrics_format IN ('lrc','plain'))`. The demo's *Twinkle, Twinkle, Little Star* uses a sidecar `.lrc`, so its row has `lyrics_format='lrc'`; the Kevin MacLeod track above has no lyrics.

### `podcast`

| Field               | Type    | Nullable | Description                                                                                             | Example                |
| ------------------- | ------- | -------- | ------------------------------------------------------------------------------------------------------- | ---------------------- |
| `id`                | INTEGER | No       | Primary key.                                                                                            | `4`                    |
| `title`             | TEXT    | No       | Display title.                                                                                          | `Hacker Public Radio`  |
| `sort_title`        | TEXT    | No       | Title normalised for A–Z browsing.                                                                      | `Hacker Public Radio`  |
| `original_title`    | TEXT    | Yes      | Title in its original language when it differs.                                                         | `null`                 |
| `feed_url`          | TEXT    | No       | RSS feed URL; unique and the stable subscription identity.                                              | `https://hackerpublicradio.org/hpr_mp3_rss.php` |
| `site_url`          | TEXT    | Yes      | Publisher website.                                                                                      | `https://hackerpublicradio.org/` |
| `author`            | TEXT    | Yes      | Feed author or publisher.                                                                               | `Hacker Public Radio`  |
| `language`          | TEXT    | Yes      | Feed language (BCP 47).                                                                                  | `en`                   |
| `overview`          | TEXT    | Yes      | Show description.                                                                                       | `Community podcast about technology.` |
| `is_explicit`       | BOOLEAN | No       | Show has an explicit-content flag. Default `0`.                                                     | `0`                    |
| `cover_image_key`   | TEXT    | Yes      | Foreign key to `image_cache.cache_key`; podcast cover.                                                  | `6e2b...a8d3`          |
| `last_fetched_at`   | TEXT    | Yes      | Last successful feed fetch.                                                                             | `2026-11-28T20:15:00Z` |
| `last_error`        | TEXT    | Yes      | Last feed error, cleared on success.                                                                    | `null`                 |
| `added_at`          | TEXT    | No       | When the subscription was added.                                                                        | `2026-11-28T20:15:00Z` |
| `updated_at`        | TEXT    | No       | Last feed or metadata change.                                                                            | `2026-11-28T20:15:00Z` |

`UNIQUE (feed_url)` prevents duplicate subscriptions. Feed validators (`ETag`, `Last-Modified`) and the parsed feed payload are stored in `metadata_cache` with provider `rss`, not in this row.

### `podcast_episode`

| Field               | Type    | Nullable | Description                                                                                                      | Example                |
| ------------------- | ------- | -------- | ---------------------------------------------------------------------------------------------------------------- | ---------------------- |
| `id`                | INTEGER | No       | Primary key.                                                                                                     | `4180`                 |
| `podcast_id`        | INTEGER | No       | Foreign key to `podcast`; deleting the podcast cascades this row.                                                | `4`                    |
| `guid`              | TEXT    | No       | RSS `guid`; unique per podcast and used to reconcile feed updates.                                                | `hpr4180`              |
| `title`             | TEXT    | No       | Display title.                                                                                                   | `Intro to Science Fiction Series` |
| `sort_title`        | TEXT    | No       | Title normalised for sorting.                                                                                    | `Intro to Science Fiction Series` |
| `overview`          | TEXT    | Yes      | Episode description or show notes.                                                                               | `An introduction to science fiction series.` |
| `published_at`      | TEXT    | Yes      | Publication time from the feed.                                                                                  | `2026-11-28T20:15:00Z` |
| `duration_ms`       | INTEGER | Yes      | Duration in milliseconds when the feed provides it.                                                              | `3600000`              |
| `enclosure_url`     | TEXT    | No       | Media URL from the feed; playback fallback when no local file is present.                                        | `https://archive.org/download/hpr4180/hpr4180.mp3` |
| `episode_number`    | INTEGER | Yes      | Publisher episode number when present; not unique.                                                              | `4180`                 |
| `is_explicit`       | BOOLEAN | No       | Episode has an explicit-content flag. Default `0`.                                                           | `0`                    |
| `still_image_key`   | TEXT    | Yes      | Foreign key to `image_cache.cache_key`; episode art, falling back to the podcast cover.                          | `null`                 |
| `added_at`          | TEXT    | No       | When the episode entered the library.                                                                            | `2026-11-28T20:15:00Z` |
| `updated_at`        | TEXT    | No       | Last feed or metadata change.                                                                                     | `2026-11-28T20:15:00Z` |

`UNIQUE (podcast_id, guid)` is the feed reconciliation key. The episode is playable from `enclosure_url` even when no `media_file_item` row exists; a cached copy adds a file link without removing the URL.

### `metadata_cache`

One row per entity, provider and language. The payload is provider JSON; relational fields used for browsing are stored in the entity tables.

| Field           | Type    | Nullable | Description                                                                                      | Example                                                        |
| --------------- | ------- | -------- | ------------------------------------------------------------------------------------------------ | -------------------------------------------------------------- |
| `id`            | INTEGER | No       | Primary key.                                                                                     | `5021`                                                         |
| `entity_kind`   | TEXT    | No       | Any media kind: `film`, `series`, `season`, `episode`, `artist`, `album`, `track`, `podcast` or `podcast_episode`. | `film`                                                         |
| `entity_id`     | INTEGER | No       | Identifier in the matching library table.                                                        | `17`                                                           |
| `provider`      | TEXT    | No       | `tmdb`, `musicbrainz`, `cover_art_archive` or `rss`.                                             | `tmdb`                                                         |
| `external_id`   | TEXT    | Yes      | Provider identifier used for the request.                                                        | `10378`                                                        |
| `language`      | TEXT    | No       | Requested language (BCP 47); Rust uses the `metadata.language` setting, default `en`.             | `en`                                                           |
| `payload`       | TEXT    | No       | Provider response as JSON, validated by Rust before use.                                         | `{"title":"Big Buck Bunny","year":2008}`                       |
| `fetched_at`    | TEXT    | No       | When this payload was fetched.                                                                   | `2026-11-28T20:15:00Z`                                         |
| `expires_at`    | TEXT    | Yes      | When the payload should be refreshed; empty means no expiry.                                     | `2026-12-28T20:15:00Z`                                         |
| `etag`          | TEXT    | Yes      | HTTP `ETag` for a conditional request.                                                           | `"a1b2c3"`                                                     |
| `last_modified` | TEXT    | Yes      | HTTP `Last-Modified` value for a conditional request.                                            | `Tue, 02 Oct 2026 09:14:00 GMT`                                |
| `last_error`    | TEXT    | Yes      | Last provider error; the cached payload is still usable.                                          | `429 rate limited`                                             |
| `last_error_at` | TEXT    | Yes      | When that error was recorded.                                                                    | `2026-11-28T20:16:00Z`                                         |

`UNIQUE (entity_kind, entity_id, provider, language)` makes lookup deterministic. A provider failure updates `last_error` and leaves `payload` and `fetched_at` untouched, so stale data is still available offline.

### `image_cache`

Artwork is content-addressed by a hash of the source URL and requested variant. Entity tables reference rows by `cache_key`; a shared image is stored once.

| Field           | Type    | Nullable | Description                                                                                  | Example                    |
| --------------- | ------- | -------- | -------------------------------------------------------------------------------------------- | -------------------------- |
| `cache_key`     | TEXT    | No       | Primary key: SHA-256 of `source_url` and the image variant.                                  | `9c4e...a1f2`              |
| `relative_path` | TEXT    | No       | Path inside the application cache directory; unique and never absolute.                      | `images/9c/9c4e...a1f2.jpg` |
| `mime_type`     | TEXT    | No       | Image MIME type.                                                                              | `image/jpeg`               |
| `width`         | INTEGER | Yes      | Pixel width when known.                                                                       | `1000`                     |
| `height`        | INTEGER | Yes      | Pixel height when known.                                                                      | `1500`                     |
| `byte_size`     | INTEGER | No       | File size in bytes, used for the cache limit.                                                 | `184320`                   |
| `source_url`    | TEXT    | No       | Original artwork URL.                                                                         | `https://image.tmdb.org/t/p/original/poster.jpg` |
| `provider`      | TEXT    | No       | `tmdb`, `musicbrainz`, `cover_art_archive`, `rss` or `embedded`.                              | `tmdb`                     |
| `fetched_at`    | TEXT    | No       | When the file was downloaded or extracted.                                                    | `2026-11-28T20:15:00Z`     |
| `last_used_at`  | TEXT    | No       | Last time the image was served; eviction order.                                               | `2026-11-28T21:02:00Z`     |

`UNIQUE (relative_path)` prevents two keys from writing the same file. For embedded artwork, `source_url` is a stable `embedded://` locator derived from the media file, so the same key rules apply. A cache row may be referenced by many entities; deleting the last reference makes it eligible for the sweep described in [Metadata and image caches](data-model-library.md#metadata-and-image-caches).

### `genre`

| Field       | Type    | Nullable | Description                                      | Example     |
| ----------- | ------- | -------- | ------------------------------------------------ | ----------- |
| `id`        | INTEGER | No       | Primary key.                                     | `6`         |
| `name`      | TEXT    | No       | Display name; unique across film, music and podcasts. | `Animation` |
| `sort_name` | TEXT    | No       | Name normalised for sorting.                     | `Animation` |

Genres are shared between media kinds. A provider's genre list is mapped to these rows; unknown names are inserted once.

### `media_genre`

| Field        | Type    | Nullable | Description                                                                 | Example     |
| ------------ | ------- | -------- | --------------------------------------------------------------------------- | ----------- |
| `media_kind` | TEXT    | No       | Any media kind; part of the primary key.                                     | `film`      |
| `media_id`   | INTEGER | No       | Identifier in the matching library table; part of the key.                   | `17`        |
| `genre_id`   | INTEGER | No       | Foreign key to `genre`; part of the key, `ON DELETE CASCADE`.                | `6`         |

The composite primary key is `(media_kind, media_id, genre_id)`. The generic reference has no foreign key; Rust removes these rows in the same transaction as the item. The reverse index `(genre_id, media_kind, media_id)` serves genre-filtered browsing.

### `library_search_document`

The content table behind FTS5. There is one row per library entity; `search_key` is the stable rowid used by the external-content index.

| Field         | Type    | Nullable | Description                                                                                              | Example                                      |
| ------------- | ------- | -------- | -------------------------------------------------------------------------------------------------------- | -------------------------------------------- |
| `search_key`  | INTEGER | No       | Primary key and FTS rowid; surrogate, not a media ID.                                                    | `7001`                                       |
| `media_kind`  | TEXT    | No       | Any media kind.                                                                                          | `film`                                       |
| `media_id`    | INTEGER | No       | Identifier in the matching library table.                                                                | `17`                                         |
| `title`       | TEXT    | No       | Primary searchable title.                                                                                | `Big Buck Bunny`                             |
| `subtitle`    | TEXT    | No       | Context such as artist and album, series and season, or podcast; empty when there is none.               | `2008`                                       |
| `body`        | TEXT    | No       | Overview, biography or show notes; empty when there is none.                                             | `A giant rabbit takes revenge on three bullying rodents.` |
| `genres`      | TEXT    | No       | Space-separated genre names; empty when there are none.                                                  | `Animation Comedy`                           |
| `year`        | INTEGER | Yes      | Release or publication year for SQL filtering, not an FTS column.                                        | `2008`                                       |
| `age_rating`  | INTEGER | Yes      | Effective age rating for parental filtering; inherited for seasons and episodes.                          | `0`                                          |
| `is_explicit` | BOOLEAN | No       | Effective explicit flag for music and podcasts; a track or episode is explicit when it or its parent is flagged. Default `0`. | `0`                                          |
| `updated_at`  | TEXT    | No       | When the document was last rebuilt.                                                                      | `2026-11-28T20:15:00Z`                       |

`UNIQUE (media_kind, media_id)` lets Rust upsert one document per item. `year`, `age_rating` and `is_explicit` are content columns used by SQL filters; they are deliberately not FTS columns.

### `library_fts`

An FTS5 external-content virtual table. It stores no duplicate text; it reads the content table through `content_rowid`.

| Field      | Type    | Nullable | Description                                                    | Example        |
| ---------- | ------- | -------- | -------------------------------------------------------------- | -------------- |
| `rowid`    | INTEGER | No       | Implicit FTS rowid, equal to `library_search_document.search_key`. | `7001`         |
| `title`    | TEXT    | No       | Indexed title.                                                 | `Big Buck Bunny` |
| `subtitle` | TEXT    | No       | Indexed context.                                               | `2008`         |
| `body`     | TEXT    | No       | Indexed overview or notes.                                     | `A giant rabbit takes revenge on three bullying rodents.` |
| `genres`   | TEXT    | No       | Indexed genre names.                                           | `Animation Comedy` |

The index uses `tokenize = 'unicode61 remove_diacritics 2'`. See [Indexes and full-text search](data-model-library.md#indexes-and-full-text-search) for its definition and triggers.
