# Library schema (provisional)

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
|              | `kind`            | TEXT    | No   | `local` only for now.                               |
|              | `path`            | TEXT    | No   | Canonical absolute folder path, unique.             |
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

Posters are saved under `posters/` beside `library.db`. Files with the same TMDB poster name share the download. Responses and artwork survive source removal and are reused on subsequent scans. A rescan retries failed requests. The async `library_media` command reads from SQLite, returns the local poster path and falls back to the original filename for any file without a match.

## Scan

A rescan compares the folder with the `media_file` rows of the source: a new path is added, a path whose size or modification time changed is updated, a missing path is deleted. Removing a source deletes its rows only, never files on the disk. Hidden files and folders are skipped.

## To align with #12

- Folders: a source path is canonicalized, unique, never a filesystem root, and never nested in (or around) another source. A folder that cannot be read during a scan keeps its rows (partial scan). A folder that is missing or looks empty while the library holds files is reported as offline and the rows are kept; the user removes the source to clear them. A source path must be absolute.
- Scan state: files that disappear are deleted here; #12 may want a `missing` state and a source-offline state instead ([ADR-020](../adr/020-network-share-discovery-and-failures.md)).
- Issue #12 will define shared film, series, season, episode and track identities, cache retention and search indexing.
- Media references from [Data model: users](data-model-users.md) (`media_kind` + `media_id`) cannot point to `media_file` until the playable entities exist.
