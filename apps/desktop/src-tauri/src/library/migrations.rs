//! Versioned schema of the library database (ADR-004).
//!
//! The version is kept in SQLite's `user_version`. Each entry of
//! [`MIGRATIONS`] upgrades the schema by one version, in a transaction, and
//! entries are never edited once released: a change is a new entry.

use rusqlite::Connection;

const BROWSE_INDEX: &str = include_str!("browse.sql");

/// Subtitle appearance per profile, as validated JSON (#84).
const SUBTITLE_STYLE: &str = "ALTER TABLE profile ADD COLUMN subtitle_style TEXT;";

/// Text size and motion preferences per profile, as validated JSON (#93).
const ACCESSIBILITY: &str = "ALTER TABLE profile ADD COLUMN accessibility TEXT;";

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
    // Version 2: provisional recognition and offline metadata.
    "
    CREATE TABLE media_metadata (
        file_id INTEGER PRIMARY KEY REFERENCES media_file (id) ON DELETE CASCADE,
        tmdb_id INTEGER NOT NULL,
        media_type TEXT NOT NULL CHECK (media_type IN ('movie', 'episode')),
        title TEXT NOT NULL,
        year INTEGER,
        summary TEXT,
        age_rating INTEGER CHECK (age_rating IN (0, 7, 12, 16, 18)),
        certification TEXT,
        certification_region TEXT,
        poster_name TEXT
    );
    CREATE TABLE tmdb_response (
        request TEXT PRIMARY KEY,
        body TEXT NOT NULL
    );
    ",
    // Version 3: browse index and search. Existing IDs preserve scan insertion order for Recently added.
    BROWSE_INDEX,
    // Version 4: playback profile, progress and history. Idempotent: a database
    // created by the playback branch before the merge already holds them at version 3.
    "
    CREATE TABLE IF NOT EXISTS playback_profile (
        id INTEGER PRIMARY KEY,
        autoplay_next_episode INTEGER NOT NULL DEFAULT 1 CHECK (autoplay_next_episode IN (0,1))
    );
    CREATE TABLE IF NOT EXISTS playback_item (
        id INTEGER PRIMARY KEY,
        path TEXT NOT NULL UNIQUE,
        file_id INTEGER REFERENCES media_file(id) ON DELETE CASCADE
    );
    CREATE TABLE IF NOT EXISTS watch_progress (
        profile_id INTEGER NOT NULL REFERENCES playback_profile(id) ON DELETE CASCADE,
        media_kind TEXT NOT NULL CHECK (media_kind='video'),
        media_id INTEGER NOT NULL REFERENCES playback_item(id) ON DELETE CASCADE,
        position_ms INTEGER NOT NULL,
        duration_ms INTEGER,
        status TEXT NOT NULL CHECK (status IN ('in_progress','finished')),
        updated_at TEXT NOT NULL,
        PRIMARY KEY(profile_id,media_kind,media_id)
    );
    CREATE INDEX IF NOT EXISTS watch_progress_recent ON watch_progress(profile_id,updated_at DESC);
    CREATE TABLE IF NOT EXISTS watch_history (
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
    CREATE INDEX IF NOT EXISTS watch_history_recent ON watch_history(profile_id,started_at DESC);
    ",
    // Version 5: references to source credentials (#50). The secrets
    // themselves stay in the OS keyring or the vault (ADR-008).
    "
    CREATE TABLE source_credential (
        source_id    INTEGER PRIMARY KEY REFERENCES source (id) ON DELETE CASCADE,
        secret_store TEXT NOT NULL CHECK (secret_store IN ('keyring', 'vault')),
        secret_ref   TEXT NOT NULL,
        created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        updated_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
    );
    ",
    // Version 6: real profiles (#61, data-model-users.md). The playback
    // profiles become profiles, the first of them the admin, and keep their
    // progress and history.
    "
    CREATE TABLE profile (
        id                          INTEGER PRIMARY KEY AUTOINCREMENT,
        name                        TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (length(name) > 0),
        role                        TEXT NOT NULL CHECK (role IN ('admin', 'viewer')),
        kind                        TEXT NOT NULL DEFAULT 'adult' CHECK (kind IN ('adult', 'child')),
        avatar                      TEXT,
        lock_pin_hash               TEXT,
        theme_id                    TEXT,
        ui_language                 TEXT,
        preferred_audio_language    TEXT,
        preferred_subtitle_language TEXT,
        autoplay_next_episode       INTEGER NOT NULL DEFAULT 1 CHECK (autoplay_next_episode IN (0, 1)),
        is_disabled                 INTEGER NOT NULL DEFAULT 0 CHECK (is_disabled IN (0, 1)),
        created_at                  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        updated_at                  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        CHECK (kind = 'adult' OR role = 'viewer')
    );
    INSERT INTO profile (id, name, role, autoplay_next_episode)
        SELECT id, 'Profile ' || id,
               CASE WHEN id = (SELECT min(id) FROM playback_profile) THEN 'admin' ELSE 'viewer' END,
               autoplay_next_episode
        FROM playback_profile;

    CREATE TABLE watch_progress_v6 (
        profile_id INTEGER NOT NULL REFERENCES profile(id) ON DELETE CASCADE,
        media_kind TEXT NOT NULL CHECK (media_kind='video'),
        media_id INTEGER NOT NULL REFERENCES playback_item(id) ON DELETE CASCADE,
        position_ms INTEGER NOT NULL,
        duration_ms INTEGER,
        status TEXT NOT NULL CHECK (status IN ('in_progress','finished')),
        updated_at TEXT NOT NULL,
        PRIMARY KEY(profile_id,media_kind,media_id)
    );
    INSERT INTO watch_progress_v6 SELECT * FROM watch_progress;
    DROP TABLE watch_progress;
    ALTER TABLE watch_progress_v6 RENAME TO watch_progress;
    CREATE INDEX watch_progress_recent ON watch_progress(profile_id,updated_at DESC);

    CREATE TABLE watch_history_v6 (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        profile_id INTEGER NOT NULL REFERENCES profile(id) ON DELETE CASCADE,
        media_kind TEXT NOT NULL CHECK (media_kind='video'),
        media_id INTEGER NOT NULL REFERENCES playback_item(id) ON DELETE CASCADE,
        device_id INTEGER,
        started_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
        ended_at TEXT,
        start_position_ms INTEGER NOT NULL,
        end_position_ms INTEGER,
        completed INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0,1))
    );
    INSERT INTO watch_history_v6 SELECT * FROM watch_history;
    DROP TABLE watch_history;
    ALTER TABLE watch_history_v6 RENAME TO watch_history;
    CREATE INDEX watch_history_recent ON watch_history(profile_id,started_at DESC);
    DROP TABLE playback_profile;

    CREATE TABLE app_setting (
        key                   TEXT PRIMARY KEY,
        value                 TEXT NOT NULL,
        updated_at            TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        updated_by_profile_id INTEGER REFERENCES profile(id) ON DELETE SET NULL
    );
    ",
    // Version 7: recovery of a forgotten admin PIN (#62).
    "ALTER TABLE profile ADD COLUMN recovery_code_hash TEXT;",
    // Version 8: rules of child profiles (#75, data-model-users.md).
    "
    CREATE TABLE parental_control (
        profile_id            INTEGER PRIMARY KEY REFERENCES profile(id) ON DELETE CASCADE,
        max_age_rating        INTEGER NOT NULL CHECK (max_age_rating IN (0, 7, 12, 16, 18)),
        allow_explicit        INTEGER NOT NULL DEFAULT 0 CHECK (allow_explicit IN (0, 1)),
        pin_hash              TEXT NOT NULL,
        updated_at            TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        updated_by_profile_id INTEGER REFERENCES profile(id) ON DELETE SET NULL
    );
    ",
    // Version 9: favourites and playlists (#76, data-model-users.md). A film or
    // episode is a `media_file` row, whose id can be given out again once it is
    // deleted, so its references go with it.
    "
    CREATE TABLE favorite (
        profile_id INTEGER NOT NULL REFERENCES profile(id) ON DELETE CASCADE,
        media_kind TEXT NOT NULL CHECK (media_kind IN ('film', 'series', 'season', 'episode',
            'artist', 'album', 'track', 'podcast', 'podcast_episode')),
        media_id   INTEGER NOT NULL,
        created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        PRIMARY KEY (profile_id, media_kind, media_id)
    );
    CREATE INDEX favorite_recent ON favorite(profile_id, created_at);
    CREATE TABLE playlist (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        profile_id INTEGER NOT NULL REFERENCES profile(id) ON DELETE CASCADE,
        name       TEXT NOT NULL CHECK (length(name) > 0),
        created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        UNIQUE (profile_id, name)
    );
    CREATE TABLE playlist_entry (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        playlist_id INTEGER NOT NULL REFERENCES playlist(id) ON DELETE CASCADE,
        position    INTEGER NOT NULL,
        media_kind  TEXT NOT NULL
            CHECK (media_kind IN ('film', 'episode', 'track', 'podcast_episode')),
        media_id    INTEGER NOT NULL,
        added_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        UNIQUE (playlist_id, position)
    );
    CREATE TRIGGER media_file_lists_delete AFTER DELETE ON media_file BEGIN
        DELETE FROM favorite WHERE media_kind IN ('film', 'episode') AND media_id = old.id;
        DELETE FROM playlist_entry WHERE media_kind IN ('film', 'episode') AND media_id = old.id;
    END;
    ",
    // Version 10: the watchlist (#103).
    "
    CREATE TABLE watchlist (
        profile_id INTEGER NOT NULL REFERENCES profile(id) ON DELETE CASCADE,
        media_kind TEXT NOT NULL CHECK (media_kind IN ('film', 'series')),
        media_id   INTEGER NOT NULL,
        created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        PRIMARY KEY (profile_id, media_kind, media_id)
    );
    CREATE TRIGGER media_file_watchlist_delete AFTER DELETE ON media_file BEGIN
        DELETE FROM watchlist WHERE media_kind = 'film' AND media_id = old.id;
    END;
    ",
    // Version 11: corrections made by an admin (#60). The corrected values are
    // in `media_metadata`; a row here keeps recognition from replacing them.
    // `tmdb_id` 0 there means information typed without a provider match.
    "
    CREATE TABLE media_correction (
        file_id               INTEGER PRIMARY KEY REFERENCES media_file(id) ON DELETE CASCADE,
        chosen_match          INTEGER NOT NULL DEFAULT 0 CHECK (chosen_match IN (0, 1)),
        edited                TEXT NOT NULL DEFAULT '',
        updated_at            TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        updated_by_profile_id INTEGER REFERENCES profile(id) ON DELETE SET NULL
    );
    ",
    // Version 12: music (#77), after the library data model. `track.file_id`
    // stands in for `media_file_item` until files can hold several items, and
    // `track_number` stays optional so untagged files are never refused.
    "
    CREATE TABLE image_cache (
        cache_key     TEXT PRIMARY KEY,
        relative_path TEXT NOT NULL UNIQUE,
        mime_type     TEXT NOT NULL,
        byte_size     INTEGER NOT NULL,
        source_url    TEXT NOT NULL,
        provider      TEXT NOT NULL
            CHECK (provider IN ('tmdb', 'musicbrainz', 'cover_art_archive', 'rss', 'embedded')),
        fetched_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
    );
    CREATE TABLE metadata_cache (
        id            INTEGER PRIMARY KEY,
        entity_kind   TEXT NOT NULL,
        entity_id     INTEGER NOT NULL,
        provider      TEXT NOT NULL,
        language      TEXT NOT NULL DEFAULT 'en',
        payload       TEXT NOT NULL,
        etag          TEXT,
        last_modified TEXT,
        fetched_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        last_error    TEXT,
        UNIQUE (entity_kind, entity_id, provider, language)
    );
    CREATE TABLE artist (
        id                   INTEGER PRIMARY KEY AUTOINCREMENT,
        name                 TEXT NOT NULL COLLATE NOCASE UNIQUE,
        sort_name            TEXT NOT NULL,
        metadata_provider    TEXT,
        metadata_external_id TEXT,
        added_at             TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
    );
    CREATE TABLE album (
        id                   INTEGER PRIMARY KEY AUTOINCREMENT,
        artist_id            INTEGER NOT NULL REFERENCES artist(id) ON DELETE CASCADE,
        title                TEXT NOT NULL COLLATE NOCASE,
        sort_title           TEXT NOT NULL,
        year                 INTEGER,
        is_explicit          INTEGER NOT NULL DEFAULT 0 CHECK (is_explicit IN (0, 1)),
        metadata_provider    TEXT,
        metadata_external_id TEXT,
        cover_image_key      TEXT REFERENCES image_cache(cache_key) ON DELETE SET NULL,
        added_at             TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        UNIQUE (artist_id, title)
    );
    CREATE TABLE track (
        id               INTEGER PRIMARY KEY AUTOINCREMENT,
        file_id          INTEGER NOT NULL UNIQUE REFERENCES media_file(id) ON DELETE CASCADE,
        album_id         INTEGER NOT NULL REFERENCES album(id) ON DELETE CASCADE,
        artist_id        INTEGER REFERENCES artist(id) ON DELETE SET NULL,
        title            TEXT NOT NULL,
        sort_title       TEXT NOT NULL,
        disc_number      INTEGER NOT NULL DEFAULT 1,
        track_number     INTEGER,
        duration_ms      INTEGER,
        is_explicit      INTEGER NOT NULL DEFAULT 0 CHECK (is_explicit IN (0, 1)),
        lyrics           TEXT,
        cover_image_key  TEXT REFERENCES image_cache(cache_key) ON DELETE SET NULL,
        file_modified_at TEXT NOT NULL,
        added_at         TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        updated_at       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
    );
    CREATE INDEX track_album ON track(album_id);

    CREATE TRIGGER track_prune_delete AFTER DELETE ON track BEGIN
        DELETE FROM album WHERE NOT EXISTS (SELECT 1 FROM track WHERE album_id = album.id);
        DELETE FROM artist WHERE NOT EXISTS (SELECT 1 FROM album WHERE artist_id = artist.id)
            AND NOT EXISTS (SELECT 1 FROM track WHERE artist_id = artist.id);
    END;
    CREATE TRIGGER track_prune_move AFTER UPDATE OF album_id, artist_id ON track BEGIN
        DELETE FROM album WHERE NOT EXISTS (SELECT 1 FROM track WHERE album_id = album.id);
        DELETE FROM artist WHERE NOT EXISTS (SELECT 1 FROM album WHERE artist_id = artist.id)
            AND NOT EXISTS (SELECT 1 FROM track WHERE artist_id = artist.id);
    END;
    CREATE TRIGGER album_cache_delete AFTER DELETE ON album BEGIN
        DELETE FROM metadata_cache WHERE entity_kind = 'album' AND entity_id = old.id;
    END;
    ",
    // Version 13: podcast subscriptions (#80).
    "
    CREATE TABLE podcast (
        id              INTEGER PRIMARY KEY AUTOINCREMENT,
        title           TEXT NOT NULL,
        sort_title      TEXT NOT NULL,
        feed_url        TEXT NOT NULL UNIQUE,
        author          TEXT,
        language        TEXT,
        overview        TEXT,
        is_explicit     INTEGER NOT NULL DEFAULT 0 CHECK (is_explicit IN (0, 1)),
        cover_image_key TEXT REFERENCES image_cache(cache_key) ON DELETE SET NULL,
        last_fetched_at TEXT,
        last_error      TEXT,
        added_at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        updated_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
    );
    CREATE TABLE podcast_episode (
        id             INTEGER PRIMARY KEY AUTOINCREMENT,
        podcast_id     INTEGER NOT NULL REFERENCES podcast(id) ON DELETE CASCADE,
        guid           TEXT NOT NULL,
        title          TEXT NOT NULL,
        sort_title     TEXT NOT NULL,
        overview       TEXT,
        published_at   TEXT,
        duration_ms    INTEGER,
        enclosure_url  TEXT NOT NULL,
        episode_number INTEGER,
        is_explicit    INTEGER NOT NULL DEFAULT 0 CHECK (is_explicit IN (0, 1)),
        added_at       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        updated_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        UNIQUE (podcast_id, guid)
    );
    CREATE TRIGGER podcast_cache_delete AFTER DELETE ON podcast BEGIN
        DELETE FROM metadata_cache WHERE entity_kind = 'podcast' AND entity_id = old.id;
    END;
    ",
    // Version 14: favourites and playlist entries leave with the music or
    // podcast item they point to (data-model-users.md).
    "
    CREATE TRIGGER track_lists_delete AFTER DELETE ON track BEGIN
        DELETE FROM favorite WHERE media_kind = 'track' AND media_id = old.id;
        DELETE FROM playlist_entry WHERE media_kind = 'track' AND media_id = old.id;
    END;
    CREATE TRIGGER album_lists_delete AFTER DELETE ON album BEGIN
        DELETE FROM favorite WHERE media_kind = 'album' AND media_id = old.id;
    END;
    CREATE TRIGGER artist_lists_delete AFTER DELETE ON artist BEGIN
        DELETE FROM favorite WHERE media_kind = 'artist' AND media_id = old.id;
    END;
    CREATE TRIGGER podcast_lists_delete AFTER DELETE ON podcast BEGIN
        DELETE FROM favorite WHERE media_kind = 'podcast' AND media_id = old.id;
    END;
    CREATE TRIGGER podcast_episode_lists_delete AFTER DELETE ON podcast_episode BEGIN
        DELETE FROM favorite WHERE media_kind = 'podcast_episode' AND media_id = old.id;
        DELETE FROM playlist_entry WHERE media_kind = 'podcast_episode' AND media_id = old.id;
    END;
    ",
    // Version 15. The theme choice (#86) already has profile.theme_id.
    SUBTITLE_STYLE,
    // Version 16.
    ACCESSIBILITY,
    // Version 17: installed extensions (#89, data-model-users.md).
    "
    CREATE TABLE installed_extension (
        id                      TEXT PRIMARY KEY,
        name                    TEXT NOT NULL,
        version                 TEXT NOT NULL,
        package_sha256          TEXT NOT NULL,
        install_path            TEXT NOT NULL,
        is_enabled              INTEGER NOT NULL DEFAULT 1 CHECK (is_enabled IN (0, 1)),
        disabled_reason         TEXT CHECK (disabled_reason IN ('user', 'failures')),
        consecutive_failures    INTEGER NOT NULL DEFAULT 0,
        settings                TEXT NOT NULL DEFAULT '{}',
        installed_at            TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        updated_at              TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        installed_by_profile_id INTEGER REFERENCES profile(id) ON DELETE SET NULL
    );
    CREATE TABLE extension_permission (
        extension_id          TEXT NOT NULL REFERENCES installed_extension(id) ON DELETE CASCADE,
        permission            TEXT NOT NULL,
        scope                 TEXT NOT NULL DEFAULT '',
        granted_at            TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        granted_by_profile_id INTEGER REFERENCES profile(id) ON DELETE SET NULL,
        PRIMARY KEY (extension_id, permission, scope)
    );
    ",
    // Version 18: answers of the information provider (#91), kept apart from
    // the library's metadata. `payload` is empty when nothing matched.
    "
    CREATE TABLE extension_series (
        series_key   TEXT PRIMARY KEY,
        extension_id TEXT NOT NULL REFERENCES installed_extension(id) ON DELETE CASCADE,
        payload      TEXT,
        fetched_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
    );
    ",
    // Version 19: phones paired for remote control (#52). Only the hash of a
    // device token is stored.
    "
    CREATE TABLE paired_device (
        id           INTEGER PRIMARY KEY,
        name         TEXT NOT NULL CHECK (length(name) > 0),
        platform     TEXT NOT NULL,
        token_hash   TEXT NOT NULL UNIQUE,
        paired_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        last_seen_at TEXT,
        revoked_at   TEXT
    );
    ",
    // Version 20: SMB sources (#58). The check on `kind` only allowed local
    // folders; the column is replaced, as rebuilding the table would cascade.
    "
    ALTER TABLE source RENAME COLUMN kind TO local_kind;
    ALTER TABLE source ADD COLUMN kind TEXT NOT NULL DEFAULT 'local' CHECK (kind IN ('local', 'smb'));
    ALTER TABLE source DROP COLUMN local_kind;
    ",
    // Version 21: offline download jobs (#81, offline-downloads.md). A job
    // outlives its media and source rows, so it references neither.
    "
    CREATE TABLE download_job (
        id           INTEGER PRIMARY KEY AUTOINCREMENT,
        profile_id   INTEGER NOT NULL REFERENCES profile(id) ON DELETE CASCADE,
        media_kind   TEXT NOT NULL
            CHECK (media_kind IN ('film', 'episode', 'track', 'podcast_episode')),
        media_id     INTEGER NOT NULL,
        source_id    INTEGER,
        source_path  TEXT NOT NULL,
        title        TEXT NOT NULL,
        status       TEXT NOT NULL
            CHECK (status IN ('queued', 'downloading', 'complete', 'failed', 'cancelled', 'removed')),
        total_bytes  INTEGER,
        done_bytes   INTEGER NOT NULL DEFAULT 0,
        local_path   TEXT,
        error        TEXT,
        created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        updated_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        completed_at TEXT,
        UNIQUE (profile_id, source_path)
    );
    CREATE INDEX download_job_status ON download_job(status, id);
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
    // A database created by the playback branch before the merge is at version 3
    // with the playback tables but without the browse index: add it first.
    if current == 3 && !has_table(conn, "browse_title")? {
        let tx = conn.transaction()?;
        tx.execute_batch(BROWSE_INDEX)?;
        tx.commit()?;
    }
    for (index, script) in MIGRATIONS.iter().enumerate().skip(current) {
        let tx = conn.transaction()?;
        tx.execute_batch(script)?;
        tx.pragma_update(None, "user_version", (index + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

fn has_table(conn: &Connection, name: &str) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE name = ?1",
        [name],
        |row| row.get::<_, i64>(0),
    )
    .map(|n| n > 0)
}

#[cfg(test)]
pub(super) fn create_v2_for_test(conn: &Connection) {
    conn.execute_batch(MIGRATIONS[0]).unwrap();
    conn.execute_batch(MIGRATIONS[1]).unwrap();
    conn.pragma_update(None, "user_version", 2).unwrap();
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
    fn upgrading_v1_keeps_scanned_files_and_cascades_metadata_deletions() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        conn.execute_batch(MIGRATIONS[0]).unwrap();
        conn.pragma_update(None, "user_version", 1).unwrap();
        conn.execute_batch(
            "INSERT INTO source (name,path) VALUES ('Films','/films');
            INSERT INTO media_file (source_id,path,kind,size_bytes,modified_at)
            VALUES (1,'Arrival (2016).mkv','video',42,'2026-01-01T00:00:00Z');",
        )
        .unwrap();
        migrate(&mut conn).unwrap();
        conn.execute("INSERT INTO media_metadata(file_id,tmdb_id,media_type,title) VALUES (1,329865,'movie','Arrival')", []).unwrap();
        conn.execute("DELETE FROM source WHERE id=1", []).unwrap();
        let remaining: i64 = conn
            .query_row("SELECT count(*) FROM media_metadata", [], |row| row.get(0))
            .unwrap();
        assert_eq!(remaining, 0);
    }

    fn version(conn: &Connection) -> i64 {
        conn.query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap()
    }

    fn seed_recognised_file(conn: &Connection) {
        conn.execute_batch(
            "INSERT INTO source (name,path) VALUES ('Films','/films');
            INSERT INTO media_file (source_id,path,kind,size_bytes,modified_at)
            VALUES (1,'a.mkv','video',1,'2026-01-01T00:00:00Z');
            INSERT INTO media_metadata(file_id,tmdb_id,media_type,title)
            VALUES (1,329865,'movie','Arrival');",
        )
        .unwrap();
    }

    fn assert_final_schema(conn: &Connection) {
        assert_eq!(version(conn), MIGRATIONS.len() as i64);
        assert_eq!(version(conn), 21);
        let found: i64 = conn
            .query_row(
                "SELECT count(*) FROM browse_title WHERE browse_title MATCH 'arri*'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(found, 1);
        // The triggers keep following later recognition changes.
        conn.execute("UPDATE media_metadata SET title='Sicario'", [])
            .unwrap();
        let found: i64 = conn
            .query_row(
                "SELECT count(*) FROM browse_title WHERE browse_title MATCH 'sica*'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(found, 1);
        for table in [
            "profile",
            "app_setting",
            "playback_item",
            "watch_progress",
            "watch_history",
            "source_credential",
            "installed_extension",
            "extension_permission",
            "parental_control",
            "favorite",
            "playlist_entry",
            "watchlist",
            "media_correction",
            "track",
            "podcast_episode",
        ] {
            conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap();
        }
    }

    /// A database left by any earlier release reaches the final schema with
    /// its titles.
    #[test]
    fn upgrading_from_every_version_keeps_the_library() {
        for applied in 1..=MIGRATIONS.len() {
            let mut conn = Connection::open_in_memory().unwrap();
            conn.pragma_update(None, "foreign_keys", true).unwrap();
            for script in &MIGRATIONS[..applied] {
                conn.execute_batch(script).unwrap();
            }
            conn.pragma_update(None, "user_version", applied as i64)
                .unwrap();
            conn.execute_batch(
                "INSERT INTO source (name,path) VALUES ('Films','/films');
                INSERT INTO media_file (source_id,path,kind,size_bytes,modified_at)
                VALUES (1,'a.mkv','video',1,'2026-01-01T00:00:00Z');",
            )
            .unwrap();
            if applied >= 2 {
                conn.execute(
                    "INSERT INTO media_metadata(file_id,tmdb_id,media_type,title)
                     VALUES (1,329865,'movie','Arrival')",
                    [],
                )
                .unwrap();
            }
            migrate(&mut conn).unwrap_or_else(|e| panic!("from version {applied}: {e}"));
            if applied < 2 {
                conn.execute(
                    "INSERT INTO media_metadata(file_id,tmdb_id,media_type,title)
                     VALUES (1,329865,'movie','Arrival')",
                    [],
                )
                .unwrap();
            }
            assert_final_schema(&conn);
            for table in ["paired_device", "download_job"] {
                conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| {
                    r.get::<_, i64>(0)
                })
                .unwrap();
            }
            let kind: String = conn
                .query_row("SELECT kind FROM source", [], |r| r.get(0))
                .unwrap();
            assert_eq!(kind, "local");
        }
    }

    #[test]
    fn upgrading_v1_reaches_the_final_schema() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(MIGRATIONS[0]).unwrap();
        conn.pragma_update(None, "user_version", 1).unwrap();
        migrate(&mut conn).unwrap();
        conn.execute_batch(
            "INSERT INTO source (name,path) VALUES ('Films','/films');
            INSERT INTO media_file (source_id,path,kind,size_bytes,modified_at)
            VALUES (1,'a.mkv','video',1,'2026-01-01T00:00:00Z');
            INSERT INTO media_metadata(file_id,tmdb_id,media_type,title)
            VALUES (1,329865,'movie','Arrival');",
        )
        .unwrap();
        assert_final_schema(&conn);
    }

    #[test]
    fn upgrading_v2_indexes_existing_titles_and_adds_playback() {
        let mut conn = Connection::open_in_memory().unwrap();
        create_v2_for_test(&conn);
        seed_recognised_file(&conn);
        migrate(&mut conn).unwrap();
        assert_final_schema(&conn);
    }

    #[test]
    fn upgrading_a_browse_branch_v3_database_adds_playback() {
        let mut conn = Connection::open_in_memory().unwrap();
        create_v2_for_test(&conn);
        seed_recognised_file(&conn);
        conn.execute_batch(BROWSE_INDEX).unwrap();
        conn.pragma_update(None, "user_version", 3).unwrap();
        migrate(&mut conn).unwrap();
        assert_final_schema(&conn);
    }

    #[test]
    fn upgrading_a_playback_branch_v3_database_adds_the_browse_index() {
        let mut conn = Connection::open_in_memory().unwrap();
        create_v2_for_test(&conn);
        seed_recognised_file(&conn);
        conn.execute_batch(MIGRATIONS[3]).unwrap();
        conn.execute("INSERT INTO playback_profile(id) VALUES (1)", [])
            .unwrap();
        conn.pragma_update(None, "user_version", 3).unwrap();
        migrate(&mut conn).unwrap();
        assert_final_schema(&conn);
        let profiles: i64 = conn
            .query_row("SELECT count(*) FROM profile", [], |r| r.get(0))
            .unwrap();
        assert_eq!(profiles, 1);
    }

    #[test]
    fn upgrading_playback_profiles_keeps_their_progress_and_history() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        for script in &MIGRATIONS[..5] {
            conn.execute_batch(script).unwrap();
        }
        conn.pragma_update(None, "user_version", 5).unwrap();
        conn.execute_batch(
            "INSERT INTO playback_profile VALUES (1, 0), (2, 1);
             INSERT INTO playback_item (id, path) VALUES (7, '/a');
             INSERT INTO watch_progress VALUES (2,'video',7,40000,NULL,'in_progress','x');
             INSERT INTO watch_history (profile_id,media_kind,media_id,start_position_ms)
             VALUES (2,'video',7,0);",
        )
        .unwrap();
        migrate(&mut conn).unwrap();
        let profiles: Vec<(String, String, bool)> = conn
            .prepare("SELECT name, role, autoplay_next_episode FROM profile ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            profiles,
            [
                ("Profile 1".to_string(), "admin".to_string(), false),
                ("Profile 2".to_string(), "viewer".to_string(), true)
            ]
        );
        conn.execute("DELETE FROM profile WHERE id = 2", [])
            .unwrap();
        let remaining: i64 = conn
            .query_row(
                "SELECT (SELECT count(*) FROM watch_progress) + (SELECT count(*) FROM watch_history)",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(remaining, 0);
    }

    #[test]
    fn refuses_a_database_from_a_newer_app() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", MIGRATIONS.len() as i64 + 1)
            .unwrap();
        assert!(migrate(&mut conn).is_err());
    }
}
