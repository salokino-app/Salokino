# ADR-004: Local persistence technology

**Status:** Accepted

## Context

The media center must retain metadata, profiles, progress, favorites, playlists, and scan state, and remain browsable offline (§02-C/D, pp. 3-4).

## Technology choices

* A. SQLite: embedded relational database without a separate service; write concurrency and migrations require management.
  * Pros: a single file next to the application, nothing to install; SQL queries and indexes for browsing, filtering and sorting large libraries; full-text search with FTS5; mature Rust crates (`rusqlite`, `sqlx`).
  * Cons: one writer at a time (WAL mode lets reads continue during writes); schema migrations must be versioned by the project.
* B. PostgreSQL running locally: a database server with concurrent access capabilities; adds installation, configuration, and service maintenance.
  * Pros: strong concurrent writes and advanced SQL.
  * Cons: every user must install and run a database service, or the installer must bundle and manage one; works against the 15-minute setup target (ADR-012) and simple installable packages (ADR-014); more than a single-user local application needs.
* C. Structured JSON files: directly readable and easy to inspect; relational queries, atomic updates, and concurrent writes require more application code.
  * Pros: no dependency beyond `serde_json`; easy to inspect and debug.
  * Cons: files are loaded into memory and rewritten as a whole; atomic writes (temporary file then rename) and serialization of concurrent writers (scanner, UI, remote API) are project code; no indexes for large libraries.

## Decision

**A. SQLite.**

* A single file next to the app, nothing for the user to install (keeps ADR-012 and ADR-014 simple).
* SQL and indexes for browsing, filtering and sorting large libraries, plus FTS5 for search.
* Single-writer limit is acceptable for a single-user local app (WAL mode keeps reads working).

## Consequences

* One file holds the whole library and every profile; it is backed up by copying the application data folder.
* Schema changes are append-only migrations, and an older application refuses a newer database ([Database schema](../architecture/database.md)).
* SQLite cannot check generic media references, so triggers and Rust remove dependent rows.
