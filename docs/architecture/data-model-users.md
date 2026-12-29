# Data model: profiles, progress and settings

[<-- Overview](overview.md)

This model covers the data owned by profiles and the application state stored by the Rust core: profiles, parental control, favourites, playlists, progress, history, paired devices, extensions, source credentials and settings. Media entities (sources, films, series, episodes, tracks, podcasts) belong to the library model ([Data model: library](data-model-library.md)); download jobs are described in [Offline downloads](offline-downloads.md).

Everything below lives in the SQLite database ([ADR-004](../adr/004-local-persistence.md)), except the secrets listed in [Storage of secrets](#storage-of-secrets) ([ADR-008](../adr/008-credential-storage-and-cryptography.md)).

This is the design model; the implemented tables are in [Database schema](database.md).

## Conventions

- Identifiers are `INTEGER` primary keys, except extensions, which use their manifest identifier.
- Timestamps are `TEXT` in ISO 8601 UTC (`2026-11-28T20:15:00Z`); positions and durations are `INTEGER` milliseconds.
- `BOOLEAN` is stored as `INTEGER` `0` or `1`; enumerations are `TEXT` checked with `CHECK (... IN (...))`.
- A media reference is the pair `media_kind` + `media_id`. `media_kind` is one of `film`, `series`, `season`, `episode`, `artist`, `album`, `track`, `podcast`, `podcast_episode`; `media_id` is the identifier in the matching library table. Playable kinds are `film`, `episode`, `track` and `podcast_episode`.
- SQLite cannot declare a foreign key on a media reference, so Rust removes the rows pointing to a library item in the same transaction as the item. A file marked missing by the scanner keeps its rows; they come back when the file does ([ADR-020](../adr/020-network-share-discovery-and-failures.md)).
- Rust filters every query on profile-owned data by the acting profile; a profile never reads another profile's rows ([Users and permissions](users-and-permissions.md)).
- Deleting a profile deletes every row it owns (`ON DELETE CASCADE`). Columns recording who made a change use `ON DELETE SET NULL`.
- The schema is versioned with the same migrations as the library model.

## Entity-relationship diagrams

### Profile data

```mermaid
erDiagram
    PROFILE ||--o| PARENTAL_CONTROL : "restricted by"
    PROFILE ||--o{ FAVORITE : marks
    PROFILE ||--o{ PLAYLIST : owns
    PLAYLIST ||--o{ PLAYLIST_ENTRY : contains
    PROFILE ||--o{ WATCH_PROGRESS : tracks
    PROFILE ||--o{ WATCH_HISTORY : records
    PAIRED_DEVICE |o--o{ WATCH_HISTORY : "started from"
    LIBRARY_ITEM ||--o{ FAVORITE : "media reference"
    LIBRARY_ITEM ||--o{ PLAYLIST_ENTRY : "media reference"
    LIBRARY_ITEM ||--o{ WATCH_PROGRESS : "media reference"
    LIBRARY_ITEM ||--o{ WATCH_HISTORY : "media reference"

    PROFILE {
        INTEGER id PK
        TEXT name UK
        TEXT role "admin or viewer"
        TEXT kind "adult or child"
        TEXT lock_pin_hash "Argon2id, nullable"
        BOOLEAN autoplay_next_episode
        BOOLEAN is_disabled
    }
    PARENTAL_CONTROL {
        INTEGER profile_id PK, FK
        INTEGER max_age_rating
        BOOLEAN allow_explicit
        TEXT pin_hash "Argon2id"
    }
    FAVORITE {
        INTEGER profile_id PK, FK
        TEXT media_kind PK
        INTEGER media_id PK
        TEXT created_at
    }
    PLAYLIST {
        INTEGER id PK
        INTEGER profile_id FK
        TEXT name
    }
    PLAYLIST_ENTRY {
        INTEGER id PK
        INTEGER playlist_id FK
        INTEGER position
        TEXT media_kind
        INTEGER media_id
    }
    WATCH_PROGRESS {
        INTEGER profile_id PK, FK
        TEXT media_kind PK
        INTEGER media_id PK
        INTEGER position_ms
        INTEGER duration_ms
        TEXT status "in_progress or finished"
        TEXT updated_at
    }
    WATCH_HISTORY {
        INTEGER id PK
        INTEGER profile_id FK
        TEXT media_kind
        INTEGER media_id
        INTEGER device_id FK "nullable"
        TEXT started_at
        INTEGER end_position_ms
        BOOLEAN completed
    }
    PAIRED_DEVICE {
        INTEGER id PK
    }
    LIBRARY_ITEM {
        TEXT media_kind "see the library model"
        INTEGER media_id
    }
```

`LIBRARY_ITEM` stands for any library table; it is not a table itself.

### Devices, extensions and settings

```mermaid
erDiagram
    PROFILE |o--o{ INSTALLED_EXTENSION : "installed by"
    INSTALLED_EXTENSION ||--o{ EXTENSION_PERMISSION : granted
    SOURCE ||--o| SOURCE_CREDENTIAL : "authenticates with"
    PROFILE |o--o{ APP_SETTING : "last changed by"

    PAIRED_DEVICE {
        INTEGER id PK
        TEXT name
        TEXT platform
        TEXT token_hash UK "SHA-256"
        TEXT paired_at
        TEXT last_seen_at
        TEXT revoked_at
    }
    INSTALLED_EXTENSION {
        TEXT id PK "manifest identifier"
        TEXT version
        TEXT package_sha256
        BOOLEAN is_enabled
        INTEGER consecutive_failures
        INTEGER installed_by_profile_id FK
    }
    EXTENSION_PERMISSION {
        TEXT extension_id PK, FK
        TEXT permission PK
        TEXT scope PK "domain or empty"
        TEXT granted_at
    }
    SOURCE_CREDENTIAL {
        INTEGER source_id PK, FK
        TEXT secret_store "keyring or vault"
        TEXT secret_ref
    }
    SOURCE {
        INTEGER id PK "see the library model"
    }
    APP_SETTING {
        TEXT key PK
        TEXT value "JSON"
        INTEGER updated_by_profile_id FK
    }
    PROFILE {
        INTEGER id PK
    }
```

A paired device belongs to the installation, not to a profile: the phone follows the profile active on the TV ([ADR-017](../adr/017-profiles-resume-and-parental-control.md)).

## Field dictionary

### `profile`

An account and its profile are the same row ([Users and permissions](users-and-permissions.md)).

| Field                         | Type    | Nullable | Description                                                                          | Example                      |
| ----------------------------- | ------- | -------- | ------------------------------------------------------------------------------------ | ---------------------------- |
| `id`                          | INTEGER | No       | Primary key.                                                                         | `1`                          |
| `name`                        | TEXT    | No       | Name shown in the profile picker; unique.                                            | `Alex`                       |
| `role`                        | TEXT    | No       | `admin` or `viewer`. A child profile is always `viewer`.                             | `viewer`                     |
| `kind`                        | TEXT    | No       | `adult` or `child`. A child profile has one `parental_control` row.                  | `child`                      |
| `avatar`                      | TEXT    | Yes      | Built-in avatar identifier; empty uses the initial of the name.                      | `fox`                        |
| `lock_pin_hash`               | TEXT    | Yes      | Argon2id hash (PHC string) of the PIN that opens the profile; empty when not locked. | `$argon2id$v=19$m=19456,...` |
| `theme_id`                    | TEXT    | Yes      | Preferred theme; empty uses the `ui.default_theme` setting.                          | `dark`                       |
| `ui_language`                 | TEXT    | Yes      | Interface language (BCP 47); empty uses the `ui.default_language` setting.           | `en`                         |
| `preferred_audio_language`    | TEXT    | Yes      | Audio track selected first when available (BCP 47).                                  | `fr`                         |
| `preferred_subtitle_language` | TEXT    | Yes      | Subtitle track selected first; empty means subtitles off.                            | `en`                         |
| `autoplay_next_episode`       | BOOLEAN | No       | Starts the next episode when the current one finishes. Default `1`.                  | `1`                          |
| `is_disabled`                 | BOOLEAN | No       | A disabled profile is hidden from the picker and cannot act. Default `0`.            | `0`                          |
| `created_at`                  | TEXT    | No       | Creation time.                                                                       | `2026-11-28T20:15:00Z`       |
| `updated_at`                  | TEXT    | No       | Last change.                                                                         | `2026-11-28T20:15:00Z`       |

Rust refuses to disable, demote or delete the last enabled admin.

### `parental_control`

| Field                   | Type    | Nullable | Description                                                                                     | Example                      |
| ----------------------- | ------- | -------- | ----------------------------------------------------------------------------------------------- | ---------------------------- |
| `profile_id`            | INTEGER | No       | Primary key and foreign key to the child `profile`.                                             | `3`                          |
| `max_age_rating`        | INTEGER | No       | Highest age level allowed: `0` (all audiences), `7`, `12`, `16` or `18`.                        | `12`                         |
| `allow_explicit`        | BOOLEAN | No       | Shows music and podcasts flagged explicit. Default `0`.                                         | `0`                          |
| `pin_hash`              | TEXT    | No       | Argon2id hash (PHC string) of the PIN that leaves the child profile and changes these settings. | `$argon2id$v=19$m=19456,...` |
| `updated_at`            | TEXT    | No       | Last change.                                                                                    | `2026-11-28T20:15:00Z`       |
| `updated_by_profile_id` | INTEGER | Yes      | Admin who made the last change.                                                                 | `1`                          |

Content without an age rating is always hidden from a child profile. Ratings come from the library model; an admin can correct them by hand ([ADR-017](../adr/017-profiles-resume-and-parental-control.md)).

### `favorite`

| Field        | Type    | Nullable | Description                                                   | Example                |
| ------------ | ------- | -------- | ------------------------------------------------------------- | ---------------------- |
| `profile_id` | INTEGER | No       | Owning profile; part of the primary key.                      | `2`                    |
| `media_kind` | TEXT    | No       | Kind of the favourite item; any media kind; part of the key.  | `series`               |
| `media_id`   | INTEGER | No       | Identifier of the item in its library table; part of the key. | `42`                   |
| `created_at` | TEXT    | No       | When the item was added; favourites are listed newest first.  | `2026-11-28T20:15:00Z` |

### `playlist`

| Field        | Type    | Nullable | Description                             | Example                |
| ------------ | ------- | -------- | --------------------------------------- | ---------------------- |
| `id`         | INTEGER | No       | Primary key.                            | `5`                    |
| `profile_id` | INTEGER | No       | Owning profile.                         | `2`                    |
| `name`       | TEXT    | No       | Name, unique per profile.               | `Sunday cartoons`      |
| `created_at` | TEXT    | No       | Creation time.                          | `2026-11-28T20:15:00Z` |
| `updated_at` | TEXT    | No       | Last change to the name or the entries. | `2026-11-28T20:15:00Z` |

### `playlist_entry`

| Field         | Type    | Nullable | Description                                                          | Example                |
| ------------- | ------- | -------- | -------------------------------------------------------------------- | ---------------------- |
| `id`          | INTEGER | No       | Primary key, so the same item can appear twice.                      | `18`                   |
| `playlist_id` | INTEGER | No       | Foreign key to `playlist`.                                           | `5`                    |
| `position`    | INTEGER | No       | Order in the playlist, from `0`; unique per playlist.                | `0`                    |
| `media_kind`  | TEXT    | No       | Playable kind only: `film`, `episode`, `track` or `podcast_episode`. | `episode`              |
| `media_id`    | INTEGER | No       | Identifier of the item in its library table.                         | `311`                  |
| `added_at`    | TEXT    | No       | When the entry was added.                                            | `2026-11-28T20:15:00Z` |

### `watch_progress`

One row per profile and playable item: the latest known position.

| Field         | Type    | Nullable | Description                                                      | Example                |
| ------------- | ------- | -------- | ---------------------------------------------------------------- | ---------------------- |
| `profile_id`  | INTEGER | No       | Owning profile; part of the primary key.                         | `2`                    |
| `media_kind`  | TEXT    | No       | Playable kind; part of the key.                                  | `episode`              |
| `media_id`    | INTEGER | No       | Identifier of the item; part of the key.                         | `311`                  |
| `position_ms` | INTEGER | No       | Last playback position.                                          | `1325000`              |
| `duration_ms` | INTEGER | Yes      | Duration reported by libmpv; empty until known.                  | `2580000`              |
| `status`      | TEXT    | No       | `in_progress` or `finished` (see [Derived data](#derived-data)). | `in_progress`          |
| `updated_at`  | TEXT    | No       | Last save; orders the "continue watching" row.                   | `2026-11-28T20:15:00Z` |

### `watch_history`

One row per playback session. History is never derived from `watch_progress`, which only keeps the latest position.

| Field               | Type    | Nullable | Description                                                       | Example                |
| ------------------- | ------- | -------- | ----------------------------------------------------------------- | ---------------------- |
| `id`                | INTEGER | No       | Primary key.                                                      | `904`                  |
| `profile_id`        | INTEGER | No       | Profile active during the session.                                | `2`                    |
| `media_kind`        | TEXT    | No       | Playable kind.                                                    | `film`                 |
| `media_id`          | INTEGER | No       | Identifier of the item.                                           | `17`                   |
| `device_id`         | INTEGER | Yes      | Paired phone that started playback; empty when started on the TV. | `1`                    |
| `started_at`        | TEXT    | No       | Session start.                                                    | `2026-11-28T20:15:00Z` |
| `ended_at`          | TEXT    | Yes      | Session end; empty while playing or after a crash.                | `2026-11-28T21:58:00Z` |
| `start_position_ms` | INTEGER | No       | Position when the session started (`0`, or the resume position).  | `0`                    |
| `end_position_ms`   | INTEGER | Yes      | Position when the session ended.                                  | `6120000`              |
| `completed`         | BOOLEAN | No       | The session reached the "finished" threshold. Default `0`.        | `1`                    |

### `paired_device`

| Field          | Type    | Nullable | Description                                                                              | Example                |
| -------------- | ------- | -------- | ---------------------------------------------------------------------------------------- | ---------------------- |
| `id`           | INTEGER | No       | Primary key.                                                                             | `1`                    |
| `name`         | TEXT    | No       | Name sent by the phone during pairing, editable by an admin.                             | `Pixel 8`              |
| `platform`     | TEXT    | No       | `android` for now.                                                                       | `android`              |
| `token_hash`   | TEXT    | No       | SHA-256 (hex) of the device token; unique. The token itself is only stored on the phone. | `9f2c...e41a`          |
| `paired_at`    | TEXT    | No       | Pairing time.                                                                            | `2026-11-28T20:15:00Z` |
| `last_seen_at` | TEXT    | Yes      | Last authenticated request or WebSocket connection.                                      | `2026-11-28T21:02:00Z` |
| `revoked_at`   | TEXT    | Yes      | When an admin revoked the device; a revoked token is refused.                            | `null`                 |

Each token contains 256 random bits. Hashing its encoded value with SHA-256 lets Rust look up the device on each authenticated request. Low-entropy secrets such as PINs use Argon2id. [Device token issuance](api-pairing.md#exchange-a-proof-for-a-token)

### `installed_extension`

| Field                     | Type    | Nullable | Description                                                                     | Example                                 |
| ------------------------- | ------- | -------- | ------------------------------------------------------------------------------- | --------------------------------------- |
| `id`                      | TEXT    | No       | Primary key: identifier from `manifest.json`.                                   | `org.salokino.weather`                  |
| `name`                    | TEXT    | No       | Display name from the manifest.                                                 | `Weather`                               |
| `version`                 | TEXT    | No       | Installed version (SemVer).                                                     | `1.2.0`                                 |
| `package_sha256`          | TEXT    | No       | SHA-256 of the installed ZIP bytes. Catalogue installs also check `index.json`. | `3a7b...90cd`                           |
| `install_path`            | TEXT    | No       | Folder holding the unpacked manifest and `.wasm` module.                        | `extensions/org.salokino.weather/1.2.0` |
| `is_enabled`              | BOOLEAN | No       | Whether the extension runs.                                                     | `1`                                     |
| `disabled_reason`         | TEXT    | Yes      | `user` or `failures`; empty while enabled.                                      | `failures`                              |
| `consecutive_failures`    | INTEGER | No       | Failed calls in a row; the host disables the extension at the limit of ADR-018. | `0`                                     |
| `installed_at`            | TEXT    | No       | First installation.                                                             | `2026-11-28T20:15:00Z`                  |
| `updated_at`              | TEXT    | No       | Last update, enable or disable.                                                 | `2026-11-28T20:15:00Z`                  |
| `installed_by_profile_id` | INTEGER | Yes      | Admin who installed it.                                                         | `1`                                     |
| `settings`                | TEXT    | No       | Configured values as a JSON object; missing keys take the manifest default.     | `{"unit":"minutes"}`                    |

### `extension_permission`

One row per granted permission; anything without a row is refused ([ADR-018](../adr/018-extension-system-design.md)).

| Field                   | Type    | Nullable | Description                                                                                                   | Example                |
| ----------------------- | ------- | -------- | ------------------------------------------------------------------------------------------------------------- | ---------------------- |
| `extension_id`          | TEXT    | No       | Foreign key to `installed_extension`; part of the primary key.                                                | `org.salokino.weather` |
| `permission`            | TEXT    | No       | `network`, `library.read`, `playback.control`, `playback.events`, `storage` or `ui.home-widget`; part of key. | `network`              |
| `scope`                 | TEXT    | No       | Domain or `*.` domain for `network`, else empty; part of the key.                                              | `api.open-meteo.com`   |
| `granted_at`            | TEXT    | No       | When the admin accepted it.                                                                                   | `2026-11-28T20:15:00Z` |
| `granted_by_profile_id` | INTEGER | Yes      | Admin who accepted it.                                                                                        | `1`                    |

An update that asks for new permissions keeps the extension on its previous version until an admin accepts them.

### `source_credential`

Only a reference to the secret is stored in SQLite.

| Field          | Type    | Nullable | Description                                                | Example                |
| -------------- | ------- | -------- | ---------------------------------------------------------- | ---------------------- |
| `source_id`    | INTEGER | No       | Primary key and foreign key to the library `source`.       | `3`                    |
| `secret_store` | TEXT    | No       | `keyring` (OS keychain) or `vault` (encrypted fallback).   | `keyring`              |
| `secret_ref`   | TEXT    | No       | Key of the entry in that store.                            | `salokino/source/3`    |
| `created_at`   | TEXT    | No       | When the credentials were first saved.                     | `2026-11-28T20:15:00Z` |
| `updated_at`   | TEXT    | No       | Last time they were replaced, for example after a refusal. | `2026-11-28T20:15:00Z` |

A source without credentials (guest share) has no row. The connection state (online, offline, credentials refused, share not found) belongs to the library `source` ([ADR-020](../adr/020-network-share-discovery-and-failures.md)).

### `app_setting`

Settings shared by the whole installation, changed by admins only.

| Field                   | Type    | Nullable | Description                                 | Example                |
| ----------------------- | ------- | -------- | ------------------------------------------- | ---------------------- |
| `key`                   | TEXT    | No       | Primary key: dotted setting name.           | `ui.default_theme`     |
| `value`                 | TEXT    | No       | JSON value, validated by Rust for each key. | `"dark"`               |
| `updated_at`            | TEXT    | No       | Last change.                                | `2026-11-28T20:15:00Z` |
| `updated_by_profile_id` | INTEGER | Yes      | Admin who made the last change.             | `1`                    |

Rust also records `profile.last_active`, the id of the profile selected last.

Initial keys; Rust uses the default when a key has no row. Defaults are starting values:

| Key                   | Value type | Default                                                   | Description                                            |
| --------------------- | ---------- | --------------------------------------------------------- | ------------------------------------------------------ |
| `ui.default_theme`    | string     | first theme ([PD-003](../project_decision/003-themes.md)) | Theme for profiles without a preference.               |
| `ui.default_language` | string     | `en`                                                      | Interface language for profiles without a preference.  |
| `metadata.language`   | string     | `en`                                                      | Language requested from metadata providers.            |
| `remote.enabled`      | boolean    | `true`                                                    | Whether the remote-control API listens.                |
| `remote.port`         | integer    | `8443`                                                    | HTTPS and WSS port of the remote-control API.          |
| `downloads.folder`    | string     | platform default                                          | Folder for offline copies.                             |
| `downloads.max_bytes` | integer    | `null` (no limit)                                         | Storage limit for offline copies.                      |
| `secrets.store`       | string     | `keyring`                                                 | `keyring`, or `vault` when no Secret Service is found. |

## Derived data

ADR-017 stores progress per profile and derives the rest from it. Each rule below runs for the active profile and only returns items that profile may see.

### Saving progress and resume position

- Rust saves `watch_progress` every 10 s during playback, on pause, on stop and when playback fails.
- An item is `finished` when the position reaches 95 % of the duration, or less than 2 min remain for a film or an episode. Finishing an item sets `completed` on the history row.
- Playing an `in_progress` item resumes at `position_ms` minus 5 s.
- Progress under 30 s is not kept, so the item starts from the beginning next time.
- Playing a `finished` item starts from the beginning; it stays `finished` until the new position passes 30 s, then becomes `in_progress`.

These thresholds are starting values and can be changed after testing.

### "Continue watching" row

```mermaid
flowchart TD
    P[watch_progress of the active profile] --> F{Kind}
    F -->|film| A[in_progress film]
    F -->|episode| S[Latest row of each series]
    S -->|in_progress| B[That episode]
    S -->|finished| N[Next episode, if any]
    A --> R[Remove items hidden by parental control]
    B --> R
    N --> R
    R --> O[Order by updated_at, newest first, 20 items]
```

- Only films and episodes appear; music and podcasts are excluded.
- A series appears once, through its most recently updated episode.
- Items from an offline source stay in the row, greyed out ([ADR-020](../adr/020-network-share-discovery-and-failures.md)).

### Next episode

The next episode of an episode is the following number in the same season, otherwise the first episode of the next season by number. Specials (season `0`) are skipped. When an episode finishes and `autoplay_next_episode` is set, Rust starts the next one; if none exists or parental control hides it, playback returns to the series page.

## Storage of secrets

```mermaid
flowchart LR
    subgraph KEY[OS keychain, or encrypted vault]
        K1[SMB username and password]
        K2[TLS private key of the remote API]
    end
    subgraph DB[SQLite]
        D1[Argon2id hashes of PINs]
        D2[SHA-256 hashes of device tokens]
        D3[References to keychain entries]
        D4[All other data]
    end
    subgraph PHONE[Android Keystore]
        M1[Device token]
        M2[Certificate fingerprint of the TV]
    end
    D3 -.->|secret_ref| KEY
```

| Data                                 | Stored in                  | Form                                                                    |
| ------------------------------------ | -------------------------- | ----------------------------------------------------------------------- |
| SMB username, password and domain    | Keychain or vault          | One JSON entry per source, read only by Rust.                           |
| TLS private key of the remote API    | Keychain or vault          | PEM, generated on first launch.                                         |
| Profile and parental-control PINs    | SQLite                     | Argon2id hash with a random salt (PHC string).                          |
| Device tokens                        | SQLite on the TV, Keystore | SHA-256 hash on the TV; the token on the phone.                         |
| Vault master password                | Nowhere                    | Derives the vault key with Argon2id when typed.                         |
| PINs and passwords typed by the user | Nowhere                    | Sent only to their command, never logged ([Interfaces](interfaces.md)). |
| Everything else in this document     | SQLite                     | Plain columns.                                                          |

The keychain is the `keyring` crate (Secret Service on Linux, Credential Manager on Windows). When no Secret Service runs on Linux, Rust falls back to a vault file encrypted with ChaCha20-Poly1305 ([ADR-008](../adr/008-credential-storage-and-cryptography.md)). No credential or PIN is ever stored in clear.

### Implemented storage (#50)

Rust reaches secrets only through `Secrets` (`apps/desktop/src-tauri/src/secrets`).

- The keyring is used whenever it answers; the Secret Service is reached over D-Bus without a native library. Entries belong to the `salokino` service and are named like `salokino/source/3`.
- Otherwise the secret goes to `vault.json` in the application data folder, which only its owner can read on Linux. Argon2id (19 MiB, 2 passes) derives a ChaCha20-Poly1305 key from the master password, of at least 8 characters. The key stays in memory until the vault is locked or the application quits.
- The store of each source credential is recorded in `source_credential`, so a secret saved in the keyring is reported as unavailable, not lost, while the keyring cannot be reached.
- A forgotten master password cannot be recovered: deleting the vault removes its secrets and their references.
- Removing a source deletes its secret first, and fails with the reason when the store cannot do it.
- On Android, `apps/mobile/src/secureStorage.ts` keeps the device token and certificate fingerprint with `react-native-keychain`, encrypted by a Keystore key without a biometric prompt. `allowBackup` is off.

Checking the keyring round trip needs a running keyring service: `cargo test os_keyring -- --ignored`.

### Implemented profiles (#61)

- Schema version 6 creates `profile` and `app_setting`. Each row of the former `playback_profile` table becomes a profile named `Profile <id>`, the lowest id being the admin, and keeps its progress and history.
- The first profile created is the admin. Names are unique without regard to case and have 1 to 40 characters.
- No profile is active after launch: the picker opens with the profile selected last focused, stored as the `app_setting` key `profile.last_active`.
- Switching saves and stops playback, then the interface reads everything personal again.
- Rust refuses to delete, demote or disable the last enabled admin, and to delete or disable the active profile.
- Since #62, profile management needs an [admin session](users-and-permissions.md#admin-authentication). The development fixture `SALOKINO_SPIKE_FILE` plays with the remembered or first profile that has no PIN.
- Not implemented yet: avatars and per-profile language and theme preferences.

### Implemented parental control (#75)

- Schema version 8 creates `parental_control`. An admin session makes a viewer a child profile (age level, explicit flag, parental PIN) or removes the rules.
- Rust has one rule, `parental::Access`: films, series and episodes need an age level up to `max_age_rating`, so unrated ones are hidden; music and podcasts are hidden when flagged explicit and `allow_explicit` is off; a file outside the library is unrated. Browsing, search, posters, the video list, progress, "Continue watching", playback and the next episode ask it, and it is read again for every request.
- Leaving the active child profile needs the parental PIN. After a restart the same applies when the profile selected last is a child, so quitting does not leave child mode. Wrong parental PINs have the same limit as other PINs.
- A forgotten parental PIN can be replaced by an admin from an adult profile, not from the child profile itself.
- Music and podcast listings, lyrics, cached cover art and the queue apply it too: a cached picture is served only when a track or a podcast using it is visible. Downloads, the remote API and extensions apply the rule as they land.

### Implemented favourites and playlists (#76)

- Schema version 9 creates `favorite`, `playlist` and `playlist_entry` (`lists` module). Every call takes the acting profile; another profile's playlist does not exist for it.
- Until the film and episode tables exist, `film` and `episode` identifiers are `media_file` identifiers and a `series` identifier is its TMDB id. Music and podcast identifiers are those of their tables (schema versions 12 and 13). Triggers remove the references to a deleted file (whose identifier could be reused), and, since schema version 14, to a deleted track, album, artist, podcast or episode. Seasons have no identifier yet.
- A favourite is kept once; a playlist may hold the same item several times. Playlist names have 1 to 60 characters and are unique per profile without regard to case.
- A listed item is available, unavailable (file or source not reachable), missing (no longer resolves) or restricted. A restricted item has no title or path, and nothing restricted or missing can be added.
- An artist or an album is explicit when all its tracks are, so one with a clean track stays listed. Playing a playlist queues its available tracks and podcast episodes and reports how many entries were skipped; films and episodes are not queued.

### Implemented watchlist (#103)

- Schema version 10 creates `watchlist` (`profile_id`, `media_kind` `film` or `series`, `media_id`, `created_at`; the first three are the key), with the same references, states and parental rule as favourites. Removing an entry changes nothing else.

### Implemented series information (#91)

`extension_series` caches an information provider's answers: `series_key` (the title, lower case), `extension_id` (deleted with the extension), `payload` (the series as JSON; empty when nothing matched) and `fetched_at`.

## Indexes

| Table            | Index                              | Used for                                    |
| ---------------- | ---------------------------------- | ------------------------------------------- |
| `profile`        | `UNIQUE (name)`                    | Profile picker, name checks.                |
| `playlist`       | `UNIQUE (profile_id, name)`        | Listing playlists of a profile.             |
| `playlist_entry` | `UNIQUE (playlist_id, position)`   | Ordered playback of a playlist.             |
| `favorite`       | `(profile_id, created_at)`         | Favourites newest first.                    |
| `watch_progress` | `(profile_id, updated_at)`         | "Continue watching" row.                    |
| `watch_progress` | `(media_kind, media_id)`           | Cleaning up when a library item is removed. |
| `watch_history`  | `(profile_id, started_at)`         | History newest first.                       |
| `paired_device`  | `UNIQUE (token_hash)`              | Authenticating each remote request.         |

## Open points

- The media reference and the library entities it points to are defined in [Data model: library](data-model-library.md); the conventions above match that model.
- Admin authentication is [proposed](users-and-permissions.md#admin-authentication), to be confirmed by the team. It adds `recovery_code_hash` (TEXT, nullable: Argon2id hash of an admin's recovery code) to `profile`, in schema version 7.
