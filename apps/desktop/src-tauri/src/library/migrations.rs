//! Versioned schema of the library database (ADR-004).
//!
//! The version is kept in SQLite's `user_version`. Each entry of
//! [`MIGRATIONS`] upgrades the schema by one version, in a transaction, and
//! entries are never edited once released: a change is a new entry.

use rusqlite::Connection;

/// Migration scripts; the version of the schema is the number applied.
const MIGRATIONS: &[&str] = &[
    // Version 1: provisional minimal schema, to be aligned with the library
    // data model of #12 (docs/architecture/data-model-library.md).
    "
    CREATE TABLE source (
        id              INTEGER PRIMARY KEY,
        name            TEXT NOT NULL CHECK (length(name) > 0),
        kind            TEXT NOT NULL DEFAULT 'local' CHECK (kind IN ('local')),
        path            TEXT NOT NULL UNIQUE,
        created_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        last_scanned_at TEXT
    );

    CREATE TABLE media_file (
        id          INTEGER PRIMARY KEY,
        source_id   INTEGER NOT NULL REFERENCES source (id) ON DELETE CASCADE,
        path        TEXT NOT NULL,
        kind        TEXT NOT NULL CHECK (kind IN ('video', 'audio')),
        size_bytes  INTEGER NOT NULL,
        modified_at TEXT NOT NULL,
        UNIQUE (source_id, path)
    );
    CREATE INDEX media_file_kind ON media_file (kind, path);
    ",
    // Playback migration. Append after recognition when rebasing on #28.
    "
    CREATE TABLE playback_profile (
        id INTEGER PRIMARY KEY,
        autoplay_next_episode INTEGER NOT NULL DEFAULT 1 CHECK (autoplay_next_episode IN (0,1))
    );
    CREATE TABLE playback_item (
        id INTEGER PRIMARY KEY,
        path TEXT NOT NULL UNIQUE,
        file_id INTEGER REFERENCES media_file(id) ON DELETE CASCADE
    );
    CREATE TABLE watch_progress (
        profile_id INTEGER NOT NULL REFERENCES playback_profile(id) ON DELETE CASCADE,
        media_kind TEXT NOT NULL CHECK (media_kind='video'),
        media_id INTEGER NOT NULL REFERENCES playback_item(id) ON DELETE CASCADE,
        position_ms INTEGER NOT NULL,
        duration_ms INTEGER,
        status TEXT NOT NULL CHECK (status IN ('in_progress','finished')),
        updated_at TEXT NOT NULL,
        PRIMARY KEY(profile_id,media_kind,media_id)
    );
    CREATE INDEX watch_progress_recent ON watch_progress(profile_id,updated_at DESC);
    CREATE TABLE watch_history (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        profile_id INTEGER NOT NULL REFERENCES playback_profile(id) ON DELETE CASCADE,
        media_kind TEXT NOT NULL CHECK (media_kind='video'),
        media_id INTEGER NOT NULL REFERENCES playback_item(id) ON DELETE CASCADE,
        device_id INTEGER,
        started_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
        ended_at TEXT,
        start_position_ms INTEGER NOT NULL,
        end_position_ms INTEGER,
        completed INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0,1))
    );
    CREATE INDEX watch_history_recent ON watch_history(profile_id,started_at DESC);
    ",
];

/// Brings the database up to the latest schema version.
pub fn migrate(conn: &mut Connection) -> rusqlite::Result<()> {
    let current: usize =
        usize::try_from(conn.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))?)
            .unwrap_or(0);
    if current > MIGRATIONS.len() {
        return Err(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_SCHEMA),
            Some(format!(
                "database schema version {current} is newer than this app ({})",
                MIGRATIONS.len()
            )),
        ));
    }
    for (index, script) in MIGRATIONS.iter().enumerate().skip(current) {
        let tx = conn.transaction()?;
        tx.execute_batch(script)?;
        tx.pragma_update(None, "user_version", (index + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_the_schema_and_is_idempotent() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        migrate(&mut conn).unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, MIGRATIONS.len() as i64);
        conn.execute("INSERT INTO source (name, path) VALUES ('a', '/a')", [])
            .unwrap();
    }

    #[test]
    fn refuses_a_database_from_a_newer_app() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", MIGRATIONS.len() as i64 + 1)
            .unwrap();
        assert!(migrate(&mut conn).is_err());
    }
}
