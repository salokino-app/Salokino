# Library schema (provisional)

> Provisional. This is the minimum needed by "Add a local folder as a source" (#27). The real model is designed in #12 (`data-model-library.md`); version 1 of the migrations must be aligned with it, then this page can be deleted.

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

## Scan

A rescan compares the folder with the `media_file` rows of the source: a new path is added, a path whose size or modification time changed is updated, a missing path is deleted. Removing a source deletes its rows only, never files on the disk. Hidden files and folders are skipped.

## To align with #12

- Folders: a source path is canonicalized, unique, never a filesystem root, and never nested in (or around) another source. A folder that cannot be read during a scan keeps its rows (partial scan). A folder that is missing or looks empty while the library holds files is reported as offline and the rows are kept; the user removes the source to clear them. A source path must be absolute.
- Scan state: files that disappear are deleted here; #12 may want a `missing` state and a source-offline state instead ([ADR-020](../adr/020-network-share-discovery-and-failures.md)).
- `media_file` is not yet linked to film, episode or track rows, and has no metadata, FTS5 or cache tables.
- Media references from [Data model: users](data-model-users.md) (`media_kind` + `media_id`) cannot point to `media_file` until the playable entities exist.
