# Database schema

[<-- Overview](overview.md)

The schema the application creates, version 21, read from a database made by the application. The source of truth is [`migrations.rs`](../../apps/desktop/src-tauri/src/library/migrations.rs) and [`browse.sql`](../../apps/desktop/src-tauri/src/library/browse.sql). The [library](data-model-library.md) and [users](data-model-users.md) data models are the earlier design; where they differ, this page describes what exists.

The database is `library.db` in the application data folder, opened in WAL mode with foreign keys on and a 5 s busy timeout ([ADR-004](../adr/004-local-persistence.md)). Posters (`posters/`), tile copies (`thumbnails/`) and artwork (`images/`) are files next to it. Secrets are never stored in it.

## Migrations

`user_version` holds the number of migrations applied. Each one runs in its own transaction. A released migration is never edited: a change is a new entry, the next one being version 22. A database newer than the application is refused. A test upgrades a database from every earlier version and checks that the library is kept.

| Version | Change |
|---|---|
| 1 | `source`, `media_file` |
| 2 | `media_metadata`, `tmdb_response` |
| 3 | Browse index and search (`browse_title`, FTS5) |
| 4 | Playback items, progress and history |
| 5 | `source_credential` |
| 6 | `profile`, `app_setting`; earlier playback profiles become profiles |
| 7 | Admin PIN recovery code |
| 8 | `parental_control` |
| 9 | `favorite`, `playlist`, `playlist_entry` |
| 10 | `watchlist` |
| 11 | `media_correction` |
| 12 | Music: `image_cache`, `metadata_cache`, `artist`, `album`, `track` |
| 13 | `podcast`, `podcast_episode` |
| 14 | Lists follow removed music and podcast items |
| 15 | Subtitle style per profile |
| 16 | Text size and motion per profile |
| 17 | `installed_extension`, `extension_permission` |
| 18 | `extension_series` |
| 19 | `paired_device` |
| 20 | SMB sources |
| 21 | `download_job` |

## Relationships

Foreign keys only. `favorite`, `watchlist`, `playlist_entry` and `download_job` name their media by `media_kind` and `media_id`, which SQLite cannot check; triggers remove list rows when the item goes.

```mermaid
erDiagram
    image_cache |o--o{ album : "cover_image_key"
    artist ||--o{ album : "artist_id"
    profile |o--o{ app_setting : "updated_by_profile_id"
    profile ||--o{ download_job : "profile_id"
    profile |o--o{ extension_permission : "granted_by_profile_id"
    installed_extension ||--o{ extension_permission : "extension_id"
    installed_extension ||--o{ extension_series : "extension_id"
    profile ||--o{ favorite : "profile_id"
    profile |o--o{ installed_extension : "installed_by_profile_id"
    profile |o--o{ media_correction : "updated_by_profile_id"
    media_file ||--o| media_correction : "file_id"
    source ||--o{ media_file : "source_id"
    media_file ||--o| media_metadata : "file_id"
    profile |o--o{ parental_control : "updated_by_profile_id"
    profile ||--o| parental_control : "profile_id"
    media_file |o--o{ playback_item : "file_id"
    profile ||--o{ playlist : "profile_id"
    playlist ||--o{ playlist_entry : "playlist_id"
    image_cache |o--o{ podcast : "cover_image_key"
    podcast ||--o{ podcast_episode : "podcast_id"
    source ||--o| source_credential : "source_id"
    image_cache |o--o{ track : "cover_image_key"
    artist |o--o{ track : "artist_id"
    album ||--o{ track : "album_id"
    media_file ||--o| track : "file_id"
    playback_item ||--o{ watch_history : "media_id"
    profile ||--o{ watch_history : "profile_id"
    playback_item ||--o{ watch_progress : "media_id"
    profile ||--o{ watch_progress : "profile_id"
    profile ||--o{ watchlist : "profile_id"
```

## Field dictionary

Timestamps are ISO 8601 UTC text, booleans are `0` or `1`, durations and positions are milliseconds. **PK** primary key, **req** not null.

### Sources and files

#### `source`

A local folder or SMB share added by an admin.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `id` | INTEGER | PK |  |
| `name` | TEXT | req |  |
| `path` | TEXT | req, unique | Folder path, or the address of the share |
| `created_at` | TEXT | req, default now |  |
| `last_scanned_at` | TEXT |  | Set after a successful scan |
| `kind` | TEXT | req, default `'local'` | `local` or `smb` |

#### `source_credential`

Where the login of a source is kept. The secret itself is in the OS keyring or the vault.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `source_id` | INTEGER | PK, -> `source.id` (cascade) |  |
| `secret_store` | TEXT | req |  |
| `secret_ref` | TEXT | req |  |
| `created_at` | TEXT | req, default now |  |
| `updated_at` | TEXT | req, default now |  |

#### `media_file`

One video or audio file found by a scan. Its `id` identifies a film or an episode in lists and downloads.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `id` | INTEGER | PK |  |
| `source_id` | INTEGER | req, -> `source.id` (cascade) |  |
| `path` | TEXT | req | Relative to the source; unique per source |
| `kind` | TEXT | req | `video` or `audio` |
| `size_bytes` | INTEGER | req |  |
| `modified_at` | TEXT | req | Size or time change marks the file modified |

Unique together: `source_id`, `path`.

### Recognition and browsing

#### `media_metadata`

Recognised or corrected information about one video file.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `file_id` | INTEGER | PK, -> `media_file.id` (cascade) |  |
| `tmdb_id` | INTEGER | req | `0` when typed by hand without a match |
| `media_type` | TEXT | req |  |
| `title` | TEXT | req |  |
| `year` | INTEGER |  |  |
| `summary` | TEXT |  |  |
| `age_rating` | INTEGER |  | Used by parental control; empty means unrated |
| `certification` | TEXT |  |  |
| `certification_region` | TEXT |  |  |
| `poster_name` | TEXT |  | File in the `posters/` folder |

#### `media_correction`

Marks a file whose information an admin chose or typed; recognition leaves it alone.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `file_id` | INTEGER | PK, -> `media_file.id` (cascade) |  |
| `chosen_match` | INTEGER | req, default `0` | A provider match was chosen |
| `edited` | TEXT | req, default `''` | Fields typed by the admin |
| `updated_at` | TEXT | req, default now |  |
| `updated_by_profile_id` | INTEGER | -> `profile.id` (set null) |  |

#### `tmdb_response`

Cached TMDB answers, keyed by the request URL without the key. Also gives series grouping.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `request` | TEXT | PK |  |
| `body` | TEXT | req |  |

### Music and podcasts

#### `artist`

Music artist, built from audio tags.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `id` | INTEGER | PK |  |
| `name` | TEXT | req, unique |  |
| `sort_name` | TEXT | req |  |
| `metadata_provider` | TEXT |  |  |
| `metadata_external_id` | TEXT |  |  |
| `added_at` | TEXT | req, default now |  |

#### `album`

Album of an artist.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `id` | INTEGER | PK |  |
| `artist_id` | INTEGER | req, -> `artist.id` (cascade) |  |
| `title` | TEXT | req |  |
| `sort_title` | TEXT | req |  |
| `year` | INTEGER |  |  |
| `is_explicit` | INTEGER | req, default `0` |  |
| `metadata_provider` | TEXT |  |  |
| `metadata_external_id` | TEXT |  |  |
| `cover_image_key` | TEXT | -> `image_cache.cache_key` (set null) |  |
| `added_at` | TEXT | req, default now |  |

Unique together: `artist_id`, `title`.

#### `track`

One audio file as a track.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `id` | INTEGER | PK |  |
| `file_id` | INTEGER | req, unique, -> `media_file.id` (cascade) |  |
| `album_id` | INTEGER | req, -> `album.id` (cascade) |  |
| `artist_id` | INTEGER | -> `artist.id` (set null) |  |
| `title` | TEXT | req |  |
| `sort_title` | TEXT | req |  |
| `disc_number` | INTEGER | req, default `1` |  |
| `track_number` | INTEGER |  |  |
| `duration_ms` | INTEGER |  |  |
| `is_explicit` | INTEGER | req, default `0` |  |
| `lyrics` | TEXT |  | From the tags; a `.lrc` file is read at display time |
| `cover_image_key` | TEXT | -> `image_cache.cache_key` (set null) |  |
| `file_modified_at` | TEXT | req |  |
| `added_at` | TEXT | req, default now |  |
| `updated_at` | TEXT | req, default now |  |

#### `podcast`

A feed subscription.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `id` | INTEGER | PK |  |
| `title` | TEXT | req |  |
| `sort_title` | TEXT | req |  |
| `feed_url` | TEXT | req, unique |  |
| `author` | TEXT |  |  |
| `language` | TEXT |  |  |
| `overview` | TEXT |  |  |
| `is_explicit` | INTEGER | req, default `0` |  |
| `cover_image_key` | TEXT | -> `image_cache.cache_key` (set null) |  |
| `last_fetched_at` | TEXT |  |  |
| `last_error` | TEXT |  |  |
| `added_at` | TEXT | req, default now |  |
| `updated_at` | TEXT | req, default now |  |

#### `podcast_episode`

An episode of a subscription; played from `enclosure_url`.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `id` | INTEGER | PK |  |
| `podcast_id` | INTEGER | req, -> `podcast.id` (cascade) |  |
| `guid` | TEXT | req |  |
| `title` | TEXT | req |  |
| `sort_title` | TEXT | req |  |
| `overview` | TEXT |  |  |
| `published_at` | TEXT |  |  |
| `duration_ms` | INTEGER |  |  |
| `enclosure_url` | TEXT | req |  |
| `episode_number` | INTEGER |  |  |
| `is_explicit` | INTEGER | req, default `0` |  |
| `added_at` | TEXT | req, default now |  |
| `updated_at` | TEXT | req, default now |  |

Unique together: `podcast_id`, `guid`.

#### `image_cache`

Music and podcast artwork, in files named by the SHA-256 of their content (`images/`).

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `cache_key` | TEXT | PK |  |
| `relative_path` | TEXT | req, unique |  |
| `mime_type` | TEXT | req |  |
| `byte_size` | INTEGER | req |  |
| `source_url` | TEXT | req |  |
| `provider` | TEXT | req |  |
| `fetched_at` | TEXT | req, default now |  |

#### `metadata_cache`

Cached answers of MusicBrainz, the Cover Art Archive and podcast feeds.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `id` | INTEGER | PK |  |
| `entity_kind` | TEXT | req |  |
| `entity_id` | INTEGER | req |  |
| `provider` | TEXT | req |  |
| `language` | TEXT | req, default `'en'` |  |
| `payload` | TEXT | req |  |
| `etag` | TEXT |  |  |
| `last_modified` | TEXT |  |  |
| `fetched_at` | TEXT | req, default now |  |
| `last_error` | TEXT |  |  |

Unique together: `entity_kind`, `entity_id`, `provider`, `language`.

### Profiles, lists and settings

#### `profile`

A household member.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `id` | INTEGER | PK |  |
| `name` | TEXT | req, unique |  |
| `role` | TEXT | req | `admin` or `viewer`; a child is always a viewer |
| `kind` | TEXT | req, default `'adult'` | `adult` or `child` |
| `avatar` | TEXT |  | Not used by the application yet |
| `lock_pin_hash` | TEXT |  | Argon2id hash |
| `theme_id` | TEXT |  | Empty means the installation default |
| `ui_language` | TEXT |  | Not used yet |
| `preferred_audio_language` | TEXT |  | Not used yet |
| `preferred_subtitle_language` | TEXT |  | Not used yet |
| `autoplay_next_episode` | INTEGER | req, default `1` |  |
| `is_disabled` | INTEGER | req, default `0` |  |
| `created_at` | TEXT | req, default now |  |
| `updated_at` | TEXT | req, default now |  |
| `recovery_code_hash` | TEXT |  | Argon2id hash of the admin recovery code |
| `subtitle_style` | TEXT |  | Validated JSON |
| `accessibility` | TEXT |  | Validated JSON (text size, reduced motion) |

#### `parental_control`

Rules of a child profile.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `profile_id` | INTEGER | PK, -> `profile.id` (cascade) |  |
| `max_age_rating` | INTEGER | req | 0, 7, 12, 16 or 18 |
| `allow_explicit` | INTEGER | req, default `0` |  |
| `pin_hash` | TEXT | req | PIN that leaves the child profile |
| `updated_at` | TEXT | req, default now |  |
| `updated_by_profile_id` | INTEGER | -> `profile.id` (set null) |  |

#### `favorite`

Favourites of a profile.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `profile_id` | INTEGER | PK, -> `profile.id` (cascade) |  |
| `media_kind` | TEXT | PK |  |
| `media_id` | INTEGER | PK |  |
| `created_at` | TEXT | req, default now |  |

#### `watchlist`

Films and series a profile wants to watch.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `profile_id` | INTEGER | PK, -> `profile.id` (cascade) |  |
| `media_kind` | TEXT | PK |  |
| `media_id` | INTEGER | PK |  |
| `created_at` | TEXT | req, default now |  |

#### `playlist`

A named list of a profile.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `id` | INTEGER | PK |  |
| `profile_id` | INTEGER | req, -> `profile.id` (cascade) |  |
| `name` | TEXT | req |  |
| `created_at` | TEXT | req, default now |  |
| `updated_at` | TEXT | req, default now |  |

Unique together: `profile_id`, `name`.

#### `playlist_entry`

An item of a playlist, in order.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `id` | INTEGER | PK |  |
| `playlist_id` | INTEGER | req, -> `playlist.id` (cascade) |  |
| `position` | INTEGER | req |  |
| `media_kind` | TEXT | req |  |
| `media_id` | INTEGER | req |  |
| `added_at` | TEXT | req, default now |  |

Unique together: `playlist_id`, `position`.

#### `app_setting`

Installation-wide settings, one row per key (`ui.default_theme`, `downloads.folder`, `downloads.max_bytes`).

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `key` | TEXT | PK |  |
| `value` | TEXT | req |  |
| `updated_at` | TEXT | req, default now |  |
| `updated_by_profile_id` | INTEGER | -> `profile.id` (set null) |  |

### Playback state

#### `playback_item`

A playable path (file, share URL or `extension:<id>/<item>`), the key of progress and history.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `id` | INTEGER | PK |  |
| `path` | TEXT | req, unique |  |
| `file_id` | INTEGER | -> `media_file.id` (cascade) |  |

#### `watch_progress`

Resume position of a video per profile.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `profile_id` | INTEGER | PK, -> `profile.id` (cascade) |  |
| `media_kind` | TEXT | PK |  |
| `media_id` | INTEGER | PK, -> `playback_item.id` (cascade) |  |
| `position_ms` | INTEGER | req |  |
| `duration_ms` | INTEGER |  |  |
| `status` | TEXT | req |  |
| `updated_at` | TEXT | req |  |

#### `watch_history`

One row per video playback session.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `id` | INTEGER | PK |  |
| `profile_id` | INTEGER | req, -> `profile.id` (cascade) |  |
| `media_kind` | TEXT | req |  |
| `media_id` | INTEGER | req, -> `playback_item.id` (cascade) |  |
| `device_id` | INTEGER |  | Not used yet |
| `started_at` | TEXT | req, default now |  |
| `ended_at` | TEXT |  |  |
| `start_position_ms` | INTEGER | req |  |
| `end_position_ms` | INTEGER |  |  |
| `completed` | INTEGER | req, default `0` |  |

### Extensions

#### `installed_extension`

An installed extension.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `id` | TEXT | PK |  |
| `name` | TEXT | req |  |
| `version` | TEXT | req |  |
| `package_sha256` | TEXT | req |  |
| `install_path` | TEXT | req |  |
| `is_enabled` | INTEGER | req, default `1` |  |
| `disabled_reason` | TEXT |  |  |
| `consecutive_failures` | INTEGER | req, default `0` |  |
| `settings` | TEXT | req, default `'{}'` | JSON; proposed column, to confirm |
| `installed_at` | TEXT | req, default now |  |
| `updated_at` | TEXT | req, default now |  |
| `installed_by_profile_id` | INTEGER | -> `profile.id` (set null) |  |

#### `extension_permission`

Grants an admin accepted.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `extension_id` | TEXT | PK, -> `installed_extension.id` (cascade) |  |
| `permission` | TEXT | PK |  |
| `scope` | TEXT | PK, default `''` |  |
| `granted_at` | TEXT | req, default now |  |
| `granted_by_profile_id` | INTEGER | -> `profile.id` (set null) |  |

#### `extension_series`

Answers of the information-provider extension, kept apart from the library.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `series_key` | TEXT | PK |  |
| `extension_id` | TEXT | req, -> `installed_extension.id` (cascade) |  |
| `payload` | TEXT |  | Empty when nothing matched |
| `fetched_at` | TEXT | req, default now |  |

### Remote control and downloads

#### `paired_device`

A phone paired for remote control.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `id` | INTEGER | PK |  |
| `name` | TEXT | req |  |
| `platform` | TEXT | req |  |
| `token_hash` | TEXT | req, unique | Only the hash of the device token is stored |
| `paired_at` | TEXT | req, default now |  |
| `last_seen_at` | TEXT |  |  |
| `revoked_at` | TEXT |  | A revoked device is refused |

#### `download_job`

An offline download. It references neither its media nor its source, so it outlives them.

| Column | Type | Constraints | Notes |
|---|---|---|---|
| `id` | INTEGER | PK |  |
| `profile_id` | INTEGER | req, -> `profile.id` (cascade) |  |
| `media_kind` | TEXT | req |  |
| `media_id` | INTEGER | req |  |
| `source_id` | INTEGER |  |  |
| `source_path` | TEXT | req | Unique per profile |
| `title` | TEXT | req |  |
| `status` | TEXT | req | `queued`, `downloading`, `complete`, `failed`, `cancelled`, `removed` |
| `total_bytes` | INTEGER |  |  |
| `done_bytes` | INTEGER | req, default `0` |  |
| `local_path` | TEXT |  |  |
| `error` | TEXT |  |  |
| `created_at` | TEXT | req, default now |  |
| `updated_at` | TEXT | req, default now |  |
| `completed_at` | TEXT |  |  |

Unique together: `profile_id`, `source_path`.

## Search index, view, indexes and triggers

`browse_title` is an FTS5 table over file names and recognised titles, indexed by `media_file.id`; the view `browse_filename` gives the last component of each path. Triggers keep both current.

| Index | On |
|---|---|
| `download_job_status` | `download_job` (status, id) |
| `favorite_recent` | `favorite` (profile_id, created_at) |
| `media_file_kind` | `media_file` (kind, path) |
| `track_album` | `track` (album_id) |
| `watch_history_recent` | `watch_history` (profile_id, started_at) |
| `watch_progress_recent` | `watch_progress` (profile_id, updated_at) |

| Trigger | Fires on |
|---|---|
| `album_cache_delete` | delete of `album` |
| `album_lists_delete` | delete of `album` |
| `artist_lists_delete` | delete of `artist` |
| `browse_file_delete` | delete of `media_file` |
| `browse_file_insert` | insert of `media_file` |
| `browse_file_rename` | update of `media_file` |
| `browse_match_delete` | delete of `media_metadata` |
| `browse_match_insert` | insert of `media_metadata` |
| `browse_match_update` | update of `media_metadata` |
| `media_file_lists_delete` | delete of `media_file` |
| `media_file_watchlist_delete` | delete of `media_file` |
| `podcast_cache_delete` | delete of `podcast` |
| `podcast_episode_lists_delete` | delete of `podcast_episode` |
| `podcast_lists_delete` | delete of `podcast` |
| `track_lists_delete` | delete of `track` |
| `track_prune_delete` | delete of `track` |
| `track_prune_move` | update of `track` |
