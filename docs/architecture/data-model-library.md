# Data model: library

[<-- Overview](overview.md)

This model covers the media library managed by the Rust core: sources, files, recognition results, films, series, episodes, music, podcasts, metadata and artwork caches, and search. Profiles, parental control, favourites, playlists, progress, history, paired devices, extensions, source credentials and application settings are defined in the users model ([Data model: users](data-model-users.md)); download jobs are described in [Offline downloads](offline-downloads.md).

All tables below are stored in the same SQLite database as the users model ([ADR-004](../adr/004-local-persistence.md)). The examples follow the demo library ([PD-006](../project_decision/006-demo-library.md)); the manifest's setup kinds `series-episode`, `music-track` and `podcast-episode` map to the library kinds `episode`, `track` and `podcast_episode`. This document defines the schema and relationships; the full field dictionary is in [Data model: library fields](data-model-library-fields.md). It is not an implemented migration.

## Conventions and model boundaries

- The library and users models share one SQLite file, one connection pool and one migration chain. There is no separate library database.
- Identifiers are `INTEGER` primary keys, except `image_cache`, which is keyed by a content hash, and `library_fts`, which uses the rowid of its content table.
- Timestamps are `TEXT` in ISO 8601 UTC (`2026-11-28T20:15:00Z`); positions, offsets and durations are `INTEGER` milliseconds.
- `BOOLEAN` is stored as `INTEGER` `0` or `1`; enumerations are `TEXT` checked with `CHECK (... IN (...))`.
- A media reference is the pair `media_kind` + `media_id`. `media_kind` is one of `film`, `series`, `season`, `episode`, `artist`, `album`, `track`, `podcast`, `podcast_episode`; `media_id` is the identifier in the matching library table. Playable kinds are `film`, `episode`, `track` and `podcast_episode`. This is the same reference used by favourites, playlists, progress and history ([Data model: users > Conventions](data-model-users.md#conventions)).
- Shared links and uploaded songs are transient queue items, not library rows. The API marks them with `origin` and a null media reference, and they create no `media_file` or library entity rows ([Remote control API > Shared conventions](api-reference.md#shared-conventions)).
- Rust applies the acting profile's `parental_control` before returning library data: for a child profile, an item above `max_age_rating`, an unrated item, or explicit music/podcasts when `allow_explicit` is false is excluded from browsing, search and queue results ([Data model: users > `parental_control`](data-model-users.md#parental_control), [ADR-017](../adr/017-profiles-resume-and-parental-control.md)).
- SQLite cannot declare a foreign key on a generic media reference. Rust removes the dependent rows (`media_genre`, `metadata_cache`, `library_search_document`, `media_file_item` and the users-model rows) in the same transaction as the library item.
- Ordinary relationships use explicit foreign-key columns: source to file, series to season, season to episode, artist to album, album to track, podcast to episode. JSON is used only for provider payloads and source capabilities.
- A file marked missing by the scanner retains its rows, its media links and its cached metadata. They become visible again when the file returns ([ADR-020](../adr/020-network-share-discovery-and-failures.md)).
- Natural keys are enforced by the schema: `(source_id, relative_path)`, `(series_id, season_number)`, `(season_id, episode_number)`, `(album_id, disc_number, track_number)` and `(podcast_id, guid)`. `source.location_key`, `podcast.feed_url`, `genre.name`, `media_file_item` and the cache keys below are unique as well.
- Season `0` is reserved for specials. It is not a normal season, and next-episode selection skips it ([Data model: users > Next episode](data-model-users.md#next-episode)).

### Source settings and credentials

Adding, editing, disabling or removing a source and starting a scan are admin actions ([Users and permissions > Permissions](users-and-permissions.md#permissions)). The library `source` stores the connection settings: kind, location, status and capabilities. The users-model `source_credential.source_id` references `source.id`; that row stores only a secret-store reference (`secret_store`, `secret_ref`) and `created_at`/`updated_at`, never the password or token ([Data model: users > `source_credential`](data-model-users.md#source_credential)). For SMB, the username, domain and password are one JSON secret in the keychain or vault, not columns on `source` ([Data model: users > Storage of secrets](data-model-users.md#storage-of-secrets)). Deleting a source cascades the credential row in SQLite; Rust deletes the secret itself after the transaction commits and retries an orphaned secret reference if the secret store fails.

A guest share has no `source_credential` row. A local folder never has one. An HTTP source may have one when it needs a token or basic authentication.

### Deletion rules

- **Removing a source is deliberate and admin-only.** Rust deletes the `source` row; `media_file`, `media_file_item`, `scan_run` and `scan_file_result` rows cascade. The media files on the source are never deleted by this action. The download model manages completed offline copies, which are retained. `source_credential` cascades in SQLite; the secret is removed from the key store after commit.
- **An item without a remaining playable file is removed.** After those cascades, Rust deletes each playable item (`film`, `episode`, `track`, `podcast_episode`) that has no remaining `media_file_item` row, no completed offline copy and, for a podcast episode, no `enclosure_url`. It then prunes empty seasons, series, albums and artists. A `podcast` is a feed subscription, so it is retained while `feed_url` is set even if its cached episodes were removed; an admin unsubscribes it explicitly.
- **Deleting an item cleans every reference.** In the same transaction Rust deletes its `media_genre`, `metadata_cache` and `library_search_document` rows, clears its artwork keys, removes unreferenced `image_cache` rows and their files, and removes favourites, playlist entries, progress and history through the generic media reference.
- **Missing is not removed.** A file not seen in a successful scan becomes `missing`; its rows, item and caches are retained. If another copy of the item is present, the item can still be played; otherwise it is greyed out.
- **Removed is a deliberate tombstone.** When an admin removes a missing file or confirms a cleanup, `media_file.scan_state` becomes `removed`, `removed_at` is set, its `media_file_item` rows are deleted and the item reconciliation above runs. The `media_file` row and the matching `scan_file_result` row retain the path and action for audit. The tombstone is purged when the admin clears removed entries or the source is removed. If the same path reappears before that, the scanner reuses the row, clears `removed_at` and sets `present`.
- **A source offline changes no file state.** `source.status` is a connection state, not a file state. The library is still browsable from SQLite, the UI greys items whose only files are on that source, and retry follows ADR-020.

## Entity-relationship diagrams

The diagrams are parts of one schema. `LIBRARY_ITEM` and `PLAYABLE_ITEM` are stand-ins for any table with a media reference; they are not tables. `SOURCE_CREDENTIAL` is defined in the users model and is shown here only for its relationship to `source`. Entity blocks list the main keys and filter fields; every library column is in the [field dictionary](data-model-library-fields.md). Lines use Mermaid ER cardinalities: `||` exactly one, `|o`/`o|` zero or one, `}o`/`o{` zero or more, `}|`/`|{` one or more; `PK`, `FK` and `UK` mark primary, foreign and unique keys.

### Sources, files and scans

```mermaid
erDiagram
    SOURCE ||--o{ MEDIA_FILE : contains
    SOURCE ||--o{ SCAN_RUN : "scanned by"
    SOURCE ||--o| SOURCE_CREDENTIAL : "authenticates with"
    SCAN_RUN ||--o{ SCAN_FILE_RESULT : records
    MEDIA_FILE ||--o{ SCAN_FILE_RESULT : "observed as"
    MEDIA_FILE ||--o{ MEDIA_FILE_ITEM : contains
    MEDIA_FILE_ITEM }o--|| PLAYABLE_ITEM : "targets one playable kind"

    SOURCE {
        INTEGER id PK
        TEXT kind "local, smb or http"
        TEXT display_name
        TEXT location_key UK
        TEXT status "online, offline, credentials_refused or share_not_found"
        TEXT capabilities "JSON"
        TEXT last_scan_started_at "nullable"
        TEXT last_scan_completed_at "nullable"
    }
    SOURCE_CREDENTIAL {
        INTEGER source_id PK, FK
        TEXT secret_store "keyring or vault"
        TEXT secret_ref
    }
    MEDIA_FILE {
        INTEGER id PK
        INTEGER source_id FK
        TEXT relative_path "unique per source"
        TEXT file_name
        INTEGER size_bytes "nullable"
        TEXT modified_at "nullable"
        TEXT file_identity "nullable"
        TEXT quick_hash "nullable"
        TEXT content_hash "nullable"
        TEXT scan_state "present, missing or removed"
        TEXT last_scan_action "nullable"
        INTEGER last_scan_run_id FK "nullable"
        TEXT first_seen_at
        TEXT last_seen_at
    }
    SCAN_RUN {
        INTEGER id PK
        INTEGER source_id FK
        TEXT mode "incremental, full or cleanup"
        TEXT status "running, completed, completed_with_errors, failed or cancelled"
        TEXT started_at
        TEXT finished_at "nullable"
        INTEGER files_seen
        INTEGER files_added
        INTEGER files_modified
        INTEGER files_missing
        INTEGER files_removed
    }
    SCAN_FILE_RESULT {
        INTEGER id PK
        INTEGER scan_run_id FK
        INTEGER media_file_id FK "nullable"
        TEXT relative_path
        TEXT action "added, modified, missing, restored, removed or error"
        TEXT error_message "nullable"
    }
    MEDIA_FILE_ITEM {
        INTEGER id PK
        INTEGER media_file_id FK
        TEXT media_kind "film, episode, track or podcast_episode"
        INTEGER media_id
        INTEGER copy_index
        INTEGER part_index
        INTEGER start_offset_ms "nullable"
        INTEGER end_offset_ms "nullable"
    }
    PLAYABLE_ITEM {
        TEXT media_kind "film, episode, track or podcast_episode"
        INTEGER media_id
    }
```

`SOURCE_CREDENTIAL` is a users-model table; it is shown here because `source_credential.source_id` references `source.id`. `scan_file_result` records only files a run added, modified, restored, missed, removed or could not read; unchanged files are counted in `scan_run.files_seen` and are not copied into the journal. This prevents a large first scan from writing one result row per file.

### Video library

```mermaid
erDiagram
    SERIES ||--o{ SEASON : contains
    SEASON ||--o{ EPISODE : contains
    FILM ||--o{ MEDIA_FILE_ITEM : "played from"
    EPISODE ||--o{ MEDIA_FILE_ITEM : "played from"

    FILM {
        INTEGER id PK
        TEXT title
        TEXT sort_title
        INTEGER year "nullable"
        INTEGER runtime_ms "nullable"
        INTEGER age_rating "0, 7, 12, 16 or 18"
        TEXT age_rating_source "provider, admin or null"
        TEXT metadata_provider "tmdb or null"
        TEXT metadata_external_id "nullable"
        TEXT poster_image_key FK "nullable"
        TEXT backdrop_image_key FK "nullable"
    }
    SERIES {
        INTEGER id PK
        TEXT title
        TEXT sort_title
        INTEGER year "nullable"
        INTEGER age_rating "0, 7, 12, 16 or 18"
        TEXT age_rating_source "provider, admin or null"
        TEXT metadata_provider "tmdb or null"
        TEXT metadata_external_id "nullable"
        TEXT poster_image_key FK "nullable"
        TEXT backdrop_image_key FK "nullable"
    }
    SEASON {
        INTEGER id PK
        INTEGER series_id FK
        INTEGER season_number "0 is specials; unique per series"
        TEXT title "nullable"
        TEXT poster_image_key FK "nullable"
    }
    EPISODE {
        INTEGER id PK
        INTEGER season_id FK
        INTEGER episode_number "unique per season"
        TEXT title
        INTEGER year "nullable"
        INTEGER runtime_ms "nullable"
        TEXT still_image_key FK "nullable"
    }
    MEDIA_FILE_ITEM {
        INTEGER id PK
        INTEGER media_file_id FK
        TEXT media_kind
        INTEGER media_id
        INTEGER copy_index
        INTEGER part_index
    }
```

A film or episode can have several `media_file_item` rows for copies, split parts or multi-episode files. A film has an `age_rating` column. A season or episode has no rating column: its effective rating is `series.age_rating`, reached through `season.series_id`.

### Music and podcasts

```mermaid
erDiagram
    ARTIST ||--o{ ALBUM : releases
    ALBUM ||--o{ TRACK : contains
    ARTIST |o--o{ TRACK : "performs"
    PODCAST ||--o{ PODCAST_EPISODE : publishes
    TRACK ||--o{ MEDIA_FILE_ITEM : "played from"
    PODCAST_EPISODE ||--o{ MEDIA_FILE_ITEM : "played from"

    ARTIST {
        INTEGER id PK
        TEXT name
        TEXT sort_name
        TEXT photo_image_key FK "nullable"
    }
    ALBUM {
        INTEGER id PK
        INTEGER artist_id FK
        TEXT title
        TEXT sort_title
        INTEGER year "nullable"
        BOOLEAN is_explicit
        TEXT cover_image_key FK "nullable"
    }
    TRACK {
        INTEGER id PK
        INTEGER album_id FK
        INTEGER artist_id FK "nullable"
        TEXT title
        TEXT sort_title
        INTEGER disc_number
        INTEGER track_number "unique with album and disc"
        INTEGER duration_ms "nullable"
        BOOLEAN is_explicit
        TEXT lyrics_format "lrc, plain or null"
        TEXT cover_image_key FK "nullable"
    }
    PODCAST {
        INTEGER id PK
        TEXT title
        TEXT sort_title
        TEXT feed_url UK
        TEXT language "nullable"
        BOOLEAN is_explicit
        TEXT cover_image_key FK "nullable"
        TEXT last_fetched_at "nullable"
    }
    PODCAST_EPISODE {
        INTEGER id PK
        INTEGER podcast_id FK
        TEXT guid "unique per podcast"
        TEXT title
        TEXT published_at "nullable"
        INTEGER duration_ms "nullable"
        TEXT enclosure_url
        INTEGER episode_number "nullable"
        BOOLEAN is_explicit
        TEXT still_image_key FK "nullable"
    }
    MEDIA_FILE_ITEM {
        INTEGER id PK
        INTEGER media_file_id FK
        TEXT media_kind
        INTEGER media_id
        INTEGER copy_index
        INTEGER part_index
    }
```

A podcast episode is playable from its `enclosure_url` when no local file is present. When it is cached on a source, `media_file_item` links it to the file like any other playable item.

### Metadata, images, genres and search

```mermaid
erDiagram
    LIBRARY_ITEM ||--o{ METADATA_CACHE : "media reference"
    LIBRARY_ITEM }o--o{ IMAGE_CACHE : "artwork reference"
    LIBRARY_ITEM ||--o{ MEDIA_GENRE : "media reference"
    GENRE ||--o{ MEDIA_GENRE : labels
    LIBRARY_ITEM ||--o| LIBRARY_SEARCH_DOCUMENT : "media reference"
    LIBRARY_SEARCH_DOCUMENT ||--|| LIBRARY_FTS : "indexed by rowid"

    LIBRARY_ITEM {
        TEXT media_kind "see the field dictionary"
        INTEGER media_id
    }
    METADATA_CACHE {
        INTEGER id PK
        TEXT entity_kind
        INTEGER entity_id
        TEXT provider "tmdb, musicbrainz, cover_art_archive or rss"
        TEXT external_id "nullable"
        TEXT language
        TEXT payload "JSON"
        TEXT fetched_at
        TEXT expires_at "nullable"
        TEXT last_error "nullable"
    }
    IMAGE_CACHE {
        TEXT cache_key PK "SHA-256"
        TEXT relative_path UK
        TEXT mime_type
        INTEGER width "nullable"
        INTEGER height "nullable"
        INTEGER byte_size
        TEXT source_url
        TEXT provider "tmdb, musicbrainz, cover_art_archive, rss or embedded"
        TEXT fetched_at
        TEXT last_used_at
    }
    GENRE {
        INTEGER id PK
        TEXT name UK
        TEXT sort_name
    }
    MEDIA_GENRE {
        TEXT media_kind PK
        INTEGER media_id PK
        INTEGER genre_id PK, FK
    }
    LIBRARY_SEARCH_DOCUMENT {
        INTEGER search_key PK "surrogate"
        TEXT media_kind
        INTEGER media_id "unique with media_kind"
        TEXT title
        TEXT subtitle
        TEXT body
        TEXT genres
        INTEGER year "nullable"
        INTEGER age_rating "nullable"
        BOOLEAN is_explicit
    }
    LIBRARY_FTS {
        INTEGER rowid "matches search_key"
        TEXT title
        TEXT subtitle
        TEXT body
        TEXT genres
    }
```

`IMAGE_CACHE` has no item-reference column. The media tables have nullable `*_image_key` columns that reference `image_cache.cache_key`; the same cached file can therefore be used by several items, and deleting the referencing item only clears its keys. Unreferenced cache rows are swept afterwards.

## Field dictionary

Every library table and field is documented in [Data model: library fields](data-model-library-fields.md), with its type, nullability, description and example; `source_credential` is documented in [Data model: users](data-model-users.md#source_credential). The diagrams above show relationships and selected fields; the field dictionary is the reference for every storage detail.

## Scan and source lifecycle

### State map

| State            | Table and field                                          | Value and effect                                                                                                                                             |
| ---------------- | -------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `added`          | `scan_file_result.action`, `media_file.last_scan_action` | A path not previously known became a `media_file` and its first `media_file_item` links; `scan_run.files_added` increments and the item's `added_at` is set. |
| `modified`       | `scan_file_result.action`, `media_file.last_scan_action` | Size, modification time or identity changed and the content hash also changed. Recognition and metadata are refreshed; admin overrides are preserved.              |
| `missing`        | `media_file.scan_state`, `media_file.missing_since`      | The source was reachable but the file was not seen in the latest completed walk. Rows, links and caches are retained; the item is greyed out.                        |
| `removed`        | `media_file.scan_state`, `media_file.removed_at`         | An admin deliberately removed the file or confirmed a cleanup. Links and orphaned items are deleted; the file row and scan result are retained as tombstones.      |
| `source offline` | `source.status`                                          | `offline` (or `credentials_refused`/`share_not_found`). No file state changes; the cached library is still browsable, completed downloads still play, and retry follows ADR-020. |

`source.status` is never copied onto a file. An item is available when at least one copy is `present` on an enabled `online` source, when a completed offline copy exists, or when a podcast episode has an `enclosure_url`. An item with only missing files, offline sources or removed files is shown but cannot play unless a downloaded copy is available.

### Incremental scan

1. Rust creates a `scan_run` with `status='running'`, sets `source.last_scan_started_at`, and emits scan progress to the UI and remote clients through the existing Rust event channel ([Interfaces](interfaces.md)). The event payloads are outside this document.
2. The scanner walks the enabled source and normalises each path. It looks up `(source_id, relative_path)`.
3. **New path.** Rust reads the file identity and quick hash, parses the filename with the project's rules, reads tags with `lofty` ([ADR-010](../adr/010-media-recognition-and-metadata.md)), inserts `media_file`, creates or matches the entities, inserts `media_file_item`, and queues metadata enrichment. The result is `added`.
4. **Known path, same size, modification time and identity.** The file is unchanged. Rust updates `last_seen_at` and `last_scan_run_id`. A file that had been missing becomes `restored` and gets a `scan_file_result`; an unchanged file gets no result row.
5. **Known path, changed attributes.** Rust computes the quick hash. If it matches the stored quick hash, only the file record is refreshed and the content is treated as unchanged. If it differs, Rust computes the content hash; if that also differs, the file is `modified`, the hashes and attributes are updated, recognition runs again and metadata is refreshed. If the content hash matches, only attributes are refreshed.
6. **Missing reconciliation.** Only after the directory walk completes successfully does Rust mark unseen `present` files as `missing` and set `missing_since`. It never deletes their rows, item links, metadata or artwork. A `failed` or `cancelled` run changes no file states. A `completed_with_errors` run does not mark a file missing when the file was seen but could not be read.
7. Rust updates the `scan_run` counters, sets `status` and `finished_at`, sets `source.last_scan_completed_at`, commits, and emits the completion event.
8. Metadata and artwork enrichment runs after the local index transaction. Provider failures do not fail the scan and do not delete cached data; they only update `metadata_cache.last_error`.

A `full` run skips the size and modification-time shortcut and re-reads every file. A `cleanup` run is an admin action that turns selected `missing` files into `removed` tombstones; it is the only scan mode that increments `files_removed`. Hashes are computed only for new or changed files, never for every file on every scan.

`scan_file_result` stores the per-file history for a run. `scan_run` stores the counters and timing. Neither table is required for browsing; both can be deleted with the source without affecting the remaining library.

## Metadata and image caches

### Lookup order

1. **Fresh local cache.** Rust reads `metadata_cache` for `(entity_kind, entity_id, provider, language)`, and `image_cache` through the entity's artwork key.
2. **Provider.** If the row is absent or expired, Rust requests the provider with `If-None-Match`/`If-Modified-Since` when validators exist, then validates and stores the payload and updates the entity fields.
3. **Stale cache.** If the provider is offline, rate-limited or returns an error, Rust retains the cached payload and artwork, records `last_error` and `last_error_at`, and serves the stale data. A missing cache row with no provider is the only case that leaves a field empty.

The cache stores metadata payloads, artwork files and feed validators. It never stores credentials, profile data, progress or history; credentials are in the secret store and the other data is defined in the users model ([Data model: users > Storage of secrets](data-model-users.md#storage-of-secrets)).

Podcast feeds use the same table with provider `rss`: the payload is the parsed feed, and `etag`/`last_modified` drive conditional fetches. A `304 Not Modified` only updates `fetched_at` and `expires_at`. `metadata_cache.language` follows the users-model `metadata.language` setting, default `en`.

### Artwork roles

| Referencing table | Roles            | Fallback                          |
| ----------------- | ---------------- | --------------------------------- |
| `film`            | poster, backdrop | none                              |
| `series`          | poster, backdrop | none                              |
| `season`          | poster           | series poster                     |
| `episode`         | still            | season poster, then series poster |
| `artist`          | photo            | none                              |
| `album`           | cover            | artist photo                      |
| `track`           | cover            | album cover, then artist photo    |
| `podcast`         | cover            | none                              |
| `podcast_episode` | still            | podcast cover                     |

Each role is a nullable `*_image_key` column on the referencing table. The same `image_cache` row can be referenced by several items, for example a series poster used by every season without separate art.

### Eviction and cleanup

- `last_used_at` is updated when an image is served; Rust may throttle these writes, but the column always reflects the last known use.
- Rust enforces an image-cache byte limit supplied by application settings, evicting rows with the oldest `last_used_at` first and preferring unreferenced rows. `downloads.max_bytes` governs offline copies, not this cache. Evicting a referenced row sets the referencing row's key to `NULL` through `ON DELETE SET NULL`; the artwork is fetched again on the next view.
- When a referencing item is deleted, its row disappears with its keys. Rust then deletes `image_cache` rows that no remaining item references and removes their files from disk. A shared image is kept until the last reference is removed.
- `metadata_cache` rows for a deleted entity are removed in the same transaction. Shared provider payloads are not shared between entities; each row is keyed by one entity, provider and language.
- Removing a source never deletes cached metadata or artwork just because the source is offline. Those caches are removed only when the item that references them is deleted.

### Safe path resolution

`image_cache.relative_path` is always relative to the application cache root. Rust joins the root, rejects absolute paths and any `..` component, canonicalises the result, verifies that it is inside the root, and refuses to follow a symlink that escapes the root. Images are served through a Rust command with the stored MIME type; the webview never receives an arbitrary filesystem path. The cache key and relative path are derived from the source URL, not from provider-supplied filenames.

## Indexes and full-text search

### Indexes

| Table                     | Indexed columns                                       | Serves                                                                  |
| ------------------------- | ----------------------------------------------------- | ----------------------------------------------------------------------- |
| `source`                  | `UNIQUE (location_key)`                               | Preventing duplicate sources; source settings.                          |
| `source`                  | `(status, is_enabled)`                                | Retry list and source-status indicator.                                 |
| `media_file`              | `UNIQUE (source_id, relative_path)`                   | Scan lookup and path identity.                                          |
| `media_file`              | `(source_id, scan_state, missing_since)`              | Missing reconciliation and greyed-out items.                            |
| `media_file`              | `(quick_hash)`, `(content_hash)`                      | Duplicate and move diagnostics; changed-file checks.                    |
| `media_file`              | `(source_id, last_seen_at)`                           | Source detail and stale-file diagnostics.                               |
| `scan_run`                | `(source_id, started_at)`                             | Scan history newest first.                                              |
| `scan_file_result`        | `(scan_run_id, action)`                               | Scan review and per-file errors.                                        |
| `scan_file_result`        | `(media_file_id)`                                     | History of one file.                                                    |
| `media_file_item`         | `(media_kind, media_id, copy_index, part_index)`      | Resolving a playable item to its file parts.                            |
| `media_file_item`         | `(media_file_id)`                                     | Reverse lookup and cascade cleanup.                                     |
| `film`                    | `(sort_title, id)`                                    | Film browsing sorted by title.                                          |
| `film`                    | `(added_at, id)`                                      | Recently added films.                                                   |
| `film`                    | `(age_rating)`                                        | Parental filtering.                                                     |
| `series`                  | `(sort_title, id)`                                    | Series browsing sorted by title.                                        |
| `series`                  | `(added_at, id)`                                      | Recently added series.                                                  |
| `series`                  | `(age_rating)`                                        | Parental filtering.                                                     |
| `season`                  | `UNIQUE (series_id, season_number)`                   | Series → season lookup and specials (`0`).                              |
| `season`                  | `(sort_title, id)`                                    | Season browsing.                                                        |
| `episode`                 | `UNIQUE (season_id, episode_number)`                  | Season → episode lookup and next-episode selection.                     |
| `episode`                 | `(sort_title, id)`                                    | Episode browsing and search suggestions.                                |
| `episode`                 | `(added_at, id)`                                      | Recently added episodes.                                                |
| `artist`                  | `(sort_name, id)`                                     | Artist browsing sorted by name.                                         |
| `artist`                  | `(added_at, id)`                                      | Recently added artists.                                                 |
| `album`                   | `(artist_id, year, sort_title)`                       | Artist → album lookup.                                                  |
| `album`                   | `(sort_title, id)`                                    | Album browsing sorted by title.                                         |
| `album`                   | `(added_at, id)`                                      | Recently added albums.                                                  |
| `album`                   | `(is_explicit)`                                       | Explicit-content filtering.                                             |
| `track`                   | `UNIQUE (album_id, disc_number, track_number)`        | Album → track order.                                                    |
| `track`                   | `(sort_title, id)`                                    | Track browsing sorted by title.                                         |
| `track`                   | `(artist_id, sort_title)`                             | Artist → track lookup when the performer differs from the album artist. |
| `track`                   | `(added_at, id)`                                      | Recently added tracks.                                                  |
| `track`                   | `(is_explicit)`                                       | Explicit-content filtering.                                             |
| `podcast`                 | `UNIQUE (feed_url)`                                   | Subscription identity.                                                  |
| `podcast`                 | `(sort_title, id)`                                    | Podcast browsing sorted by title.                                       |
| `podcast`                 | `(added_at, id)`                                      | Recently added podcasts.                                                |
| `podcast`                 | `(is_explicit)`                                       | Explicit-content filtering.                                             |
| `podcast_episode`         | `UNIQUE (podcast_id, guid)`                           | Feed reconciliation.                                                    |
| `podcast_episode`         | `(podcast_id, published_at)`                          | Podcast → episode list newest first.                                    |
| `podcast_episode`         | `(added_at, id)`                                      | Recently added podcast episodes.                                        |
| `podcast_episode`         | `(is_explicit)`                                       | Explicit-content filtering.                                             |
| `metadata_cache`          | `UNIQUE (entity_kind, entity_id, provider, language)` | Cache lookup and entity cleanup.                                        |
| `metadata_cache`          | `(expires_at)`                                        | Refresh sweep.                                                          |
| `image_cache`             | `UNIQUE (relative_path)`                              | Cache-file identity.                                                    |
| `image_cache`             | `(last_used_at)`                                      | Size-limit eviction.                                                    |
| `genre`                   | `UNIQUE (name)`                                       | Genre picker and deduplication.                                         |
| `media_genre`             | `(genre_id, media_kind, media_id)`                    | Genre filter.                                                           |
| `library_search_document` | `UNIQUE (media_kind, media_id)`                       | Upsert, rebuild and cleanup.                                            |
| `library_search_document` | `(media_kind, age_rating, is_explicit)`               | Search-result filtering without joining every entity table.             |
| `library_fts`             | FTS5 index on `title`, `subtitle`, `body`, `genres`   | Full-text search with `MATCH`.                                          |

The API's `media_kind` filter selects the matching table, so the per-table sort and recently-added indexes support it; there is no cross-kind item table. The wireframe "Show" filters map onto these indexes as follows. **All** uses the normal browse index. **Unwatched** and **In progress** join the users-model `watch_progress` table on `(profile_id, media_kind, media_id)`, which is its primary key; `In progress` selects `status='in_progress'`, while the exact `Unwatched` boundary is a UI rule. **Downloaded** joins the download-job table once its schema is defined ([Offline downloads](offline-downloads.md)); that table should expose `(profile_id, media_kind, media_id, status)` so the same media reference works. Genre, source and parental filters join `media_genre`, `media_file_item`/`media_file` and `film`/`series` ratings respectively.

### FTS5

`library_search_document` is the content table and covers every media kind, including containers, so search can reach a series, season, artist, album or podcast. The browse endpoint is still playable-only (`film`, `episode`, `track`, `podcast_episode`). `library_fts` is an external-content FTS5 table, so the text is not stored twice.

```sql
CREATE VIRTUAL TABLE library_fts USING fts5(
    title,
    subtitle,
    body,
    genres,
    content = 'library_search_document',
    content_rowid = 'search_key',
    tokenize = 'unicode61 remove_diacritics 2'
);
```

The index columns are `title`, `subtitle`, `body` and `genres`. `subtitle` provides the context that makes a result recognisable: artist and album for a track, series and season for an episode, podcast for a podcast episode, and the year or original title for a film. `body` contains the overview or show notes. `genres` is a space-separated list of genre names. The `unicode61 remove_diacritics 2` tokenizer makes `Caminandes` match `Caminandés` and supports accented Latin text search.

Triggers maintain the index in sync with the content table:

```sql
CREATE TRIGGER library_search_document_ai
AFTER INSERT ON library_search_document BEGIN
    INSERT INTO library_fts(rowid, title, subtitle, body, genres)
    VALUES (new.search_key, new.title, new.subtitle, new.body, new.genres);
END;

CREATE TRIGGER library_search_document_ad
AFTER DELETE ON library_search_document BEGIN
    INSERT INTO library_fts(library_fts, rowid, title, subtitle, body, genres)
    VALUES ('delete', old.search_key, old.title, old.subtitle, old.body, old.genres);
END;

CREATE TRIGGER library_search_document_au
AFTER UPDATE ON library_search_document BEGIN
    INSERT INTO library_fts(library_fts, rowid, title, subtitle, body, genres)
    VALUES ('delete', old.search_key, old.title, old.subtitle, old.body, old.genres);
    INSERT INTO library_fts(rowid, title, subtitle, body, genres)
    VALUES (new.search_key, new.title, new.subtitle, new.body, new.genres);
END;
```

After a migration that changes the FTS columns or tokenizer, or after a bulk backfill, Rust runs `INSERT INTO library_fts(library_fts) VALUES('rebuild')` inside the migration transaction. It does not disable the triggers for normal scans: metadata updates upsert `library_search_document`, and the triggers update the index row by row. If a scan fails, the search documents for unchanged entities are untouched.

A search joins the FTS rowid back to the content table and then to the entity table. This example searches films; Rust runs the same shape for the other kinds and merges the ranked results.

```sql
SELECT d.media_kind, d.media_id, f.title, f.year,
       bm25(library_fts, 5.0, 2.0, 1.0, 2.0) AS rank
FROM library_fts
JOIN library_search_document AS d ON d.search_key = library_fts.rowid
JOIN film AS f ON f.id = d.media_id
WHERE library_fts MATCH ?1
  AND d.media_kind = 'film'
ORDER BY rank
LIMIT 50;
```

`bm25()` returns a negative score where a lower value is a better match, so the query orders ascending. `year`, `age_rating` and `is_explicit` are filtered on `library_search_document` after the match, not tokenised.

Deliberately not in FTS: IDs, media kind (as searchable text), dates, durations, ratings, booleans, source IDs and file paths. IDs and foreign keys are exact-match SQL lookups; dates and durations use range indexes; ratings and booleans use `film.age_rating`, `series.age_rating`, `album.is_explicit`, `track.is_explicit`, `podcast.is_explicit`, `podcast_episode.is_explicit` or the denormalised search-document columns. File paths are for scan reconciliation, not user search, and file names are already represented by the recognised title.

## Migrations

There is one versioning mechanism: `PRAGMA user_version`. The library and users models share it.

- Version `1` is the initial schema for both models. It creates every table, index and trigger in this document and in [Data model: users](data-model-users.md).
- Later migrations are numbered, forward-only SQL files compiled into Rust (`include_str!`). A migration from version `N` to `N+1` runs in one transaction; a failure rolls the whole step back, so the database is never left partially migrated.
- Before the first upgrade of a launch, Rust checkpoints WAL, copies the database file to a backup next to it, and only then applies migrations. A successful migration updates `PRAGMA user_version` in the same transaction.
- If `user_version` is newer than the binary's latest schema version, the app refuses to open the database and tells the user to update. It never downgrades or rewrites a newer file.
- When a later change cannot be expressed with `ALTER TABLE`, Rust uses SQLite's table-rebuild procedure: create the new table, copy rows, drop the old table, rename the new one, recreate its indexes and triggers, run `PRAGMA foreign_key_check`, and commit. Foreign keys are disabled only for that rebuild, never for the whole migration.
- FTS5 is rebuilt in the same transaction whenever `library_search_document` changes shape, its tokenizer changes or a migration backfills it. The external-content table is recreated if its column list changes.
- Migrations never depend on an offline source or provider. They only transform local SQLite data; cached metadata and artwork are preserved across a migration unless the migration explicitly replaces their tables.

## Implemented corrections (#60)

This works on the provisional schema (`media_file`, `media_metadata`), not yet on the tables above.

- From a title's page, an admin (who types the PIN) searches TMDB films or series, chooses a result (with the season and episode for a series), or types the title, year, summary and age level. Typed values need no TMDB key.
- Schema version 11 adds `media_correction`: a file with a row there is skipped by recognition, so the values in `media_metadata` survive restarts, rescans and refreshes. It records that the match was chosen and which fields were typed. Choosing another match drops typed values. `tmdb_id` 0 marks information typed for a file with no match.
- A title's page shows where its information comes from. "Remove the correction" recognises the file again from its name.
- Corrections are per file: there is no series-wide override yet, and the order of the next episode still follows file names.
- Demo: with `TMDB_API_KEY` set, add a folder holding `Big.Buck.Bunny.2008.1080p.mp4` (unrecognised: search and choose), `VID_20240101_123456.mp4` (no result: type a title), then rescan and check that both corrections remain.

## Open points

- Download-job schema: how a job links to a profile, local copies, status, byte counts and cleanup are still open ([Offline downloads](offline-downloads.md), [#81](https://github.com/salokino-app/Salokino/issues/81)). The library model covers files on configured sources; the download model will manage local copies and the links from those copies to library items.
- Admin authentication: first-admin setup, sessions and recovery may add actor columns or change `scan_run.triggered_by_profile_id` ([#62](https://github.com/salokino-app/Salokino/issues/62)).
- Provider rate limits: TMDB and MusicBrainz quotas, backoff and retry budgets are handled by the metadata client and are still to be specified ([ADR-010](../adr/010-media-recognition-and-metadata.md), [#59](https://github.com/salokino-app/Salokino/issues/59)). The cache stores `last_error` and validators but does not enforce a quota.
- Manual corrections beyond age rating: titles, matches and artwork can be corrected through the recognition flow ([#60](https://github.com/salokino-app/Salokino/issues/60)). This model has no general "admin edited" flag; only `age_rating_source` records an override.
- Multi-part and duplicate-copy playback policy: the schema supports `copy_index`, `part_index` and offsets, but how Rust chooses a complete copy and sequences split parts is a playback policy outside this document ([#58](https://github.com/salokino-app/Salokino/issues/58)).
