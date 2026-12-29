//! Music: artists, albums and tracks built from the audio files of the sources
//! (docs/architecture/data-model-library.md).

pub mod enrich;
pub mod lyrics;
pub mod tags;

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use tauri::State;

use super::{Library, blocking, images};
use crate::parental::{Access, Content};

/// Reads the tags of the audio files of `source_id` that are new or changed.
/// Removed files leave through the cascade of `media_file`.
pub fn index_source(library: &Library, source_id: i64) -> Result<(), String> {
    let mut conn = library.open()?;
    let sql = |e: rusqlite::Error| e.to_string();
    let changed: Vec<(i64, String, String)> = conn
        .prepare(
            "SELECT m.id, s.path, m.path FROM media_file m JOIN source s ON s.id = m.source_id
             LEFT JOIN track t ON t.file_id = m.id
             WHERE m.source_id = ?1 AND m.kind = 'audio'
             AND (t.id IS NULL OR t.file_modified_at <> m.modified_at || ' ' || m.size_bytes)",
        )
        .and_then(|mut stmt| {
            stmt.query_map([source_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect()
        })
        .map_err(sql)?;
    let pictures = images::dir(library);
    for (file_id, root, relative) in changed {
        let tags = tags::read(&Path::new(&root).join(relative));
        let tx = conn.transaction().map_err(sql)?;
        let cover = match &tags.cover {
            Some(bytes) => images::store(&tx, &pictures, bytes, "embedded", "")?,
            None => None,
        };
        save(&tx, file_id, &tags, cover).map_err(sql)?;
        tx.commit().map_err(sql)?;
    }
    Ok(())
}

fn artist(conn: &Connection, name: &str) -> rusqlite::Result<i64> {
    conn.query_row(
        "INSERT INTO artist (name, sort_name) VALUES (?1, lower(?1))
         ON CONFLICT (name) DO UPDATE SET name = name RETURNING id",
        [name],
        |r| r.get(0),
    )
}

fn save(
    conn: &Connection,
    file_id: i64,
    tags: &tags::Tags,
    cover: Option<String>,
) -> rusqlite::Result<()> {
    let album_artist = artist(conn, &tags.album_artist)?;
    let track_artist = artist(conn, &tags.artist)?;
    let album: i64 = conn.query_row(
        "INSERT INTO album (artist_id, title, sort_title, year, is_explicit, cover_image_key)
         VALUES (?1, ?2, lower(?2), ?3, ?4, ?5)
         ON CONFLICT (artist_id, title) DO UPDATE SET
             year = COALESCE(excluded.year, year),
             is_explicit = max(is_explicit, excluded.is_explicit),
             cover_image_key = COALESCE(excluded.cover_image_key, cover_image_key)
         RETURNING id",
        params![album_artist, tags.album, tags.year, tags.explicit, cover],
        |r| r.get(0),
    )?;
    conn.execute(
        "INSERT INTO track (file_id, album_id, artist_id, title, sort_title, disc_number,
             track_number, duration_ms, is_explicit, lyrics, cover_image_key, file_modified_at)
         SELECT ?1, ?2, ?3, ?4, lower(?4), ?5, ?6, ?7, ?8, ?9, ?10, modified_at || ' ' || size_bytes
         FROM media_file WHERE id = ?1
         ON CONFLICT (file_id) DO UPDATE SET album_id = excluded.album_id,
             artist_id = excluded.artist_id, title = excluded.title,
             sort_title = excluded.sort_title, disc_number = excluded.disc_number,
             track_number = excluded.track_number, duration_ms = excluded.duration_ms,
             is_explicit = excluded.is_explicit, lyrics = excluded.lyrics,
             cover_image_key = excluded.cover_image_key,
             file_modified_at = excluded.file_modified_at,
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')",
        params![
            file_id,
            album,
            track_artist,
            tags.title,
            tags.disc,
            tags.track,
            tags.duration_ms,
            tags.explicit,
            tags.lyrics,
            cover
        ],
    )?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: i64,
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album_id: i64,
    pub album: String,
    pub album_artist: String,
    pub album_artist_id: i64,
    pub year: Option<i32>,
    pub disc: u32,
    pub number: Option<u32>,
    pub duration_ms: Option<i64>,
    pub explicit: bool,
    pub cover_key: Option<String>,
    pub available: bool,
}

const TRACKS: &str = "SELECT t.id, s.path, m.path, t.title, coalesce(ta.name, aa.name), a.id,
        a.title, aa.name, a.year, t.disc_number, t.track_number, t.duration_ms,
        t.is_explicit OR a.is_explicit, coalesce(t.cover_image_key, a.cover_image_key),
        aa.id
    FROM track t JOIN media_file m ON m.id = t.file_id JOIN source s ON s.id = m.source_id
    JOIN album a ON a.id = t.album_id JOIN artist aa ON aa.id = a.artist_id
    LEFT JOIN artist ta ON ta.id = t.artist_id";

fn from_row(r: &rusqlite::Row) -> rusqlite::Result<Track> {
    let path = Path::new(&r.get::<_, String>(1)?).join(r.get::<_, String>(2)?);
    Ok(Track {
        id: r.get(0)?,
        available: path.to_str().is_some_and(crate::library::is_available),
        path,
        title: r.get(3)?,
        artist: r.get(4)?,
        album_id: r.get(5)?,
        album: r.get(6)?,
        album_artist: r.get(7)?,
        year: r.get(8)?,
        disc: r.get(9)?,
        number: r.get(10)?,
        duration_ms: r.get(11)?,
        explicit: r.get(12)?,
        cover_key: r.get(13)?,
        album_artist_id: r.get(14)?,
    })
}

impl Track {
    pub fn content(&self) -> Content {
        Content::Audio {
            explicit: self.explicit,
        }
    }
}

/// One track by id, without the parental filter.
pub fn track(conn: &Connection, id: i64) -> Result<Option<Track>, String> {
    conn.query_row(&format!("{TRACKS} WHERE t.id = ?1"), [id], from_row)
        .optional()
        .map_err(|e| e.to_string())
}

/// Tracks visible to `profile` whose title, artist or album contain every word
/// of `text`, in album order.
pub fn list(conn: &Connection, profile: i64, text: &str) -> Result<Vec<Track>, String> {
    let access = Access::load(conn, profile).map_err(|e| e.to_string())?;
    let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
    let tracks: Vec<Track> = conn
        .prepare(&format!(
            "{TRACKS} ORDER BY aa.sort_name, aa.id, a.sort_title, a.id, t.disc_number,
             t.track_number, t.sort_title, t.id"
        ))
        .and_then(|mut stmt| stmt.query_map([], from_row)?.collect())
        .map_err(|e| e.to_string())?;
    Ok(tracks
        .into_iter()
        .filter(|t| {
            let haystack =
                format!("{} {} {} {}", t.title, t.artist, t.album, t.album_artist).to_lowercase();
            words.iter().all(|word| haystack.contains(word)) && access.allows(t.content())
        })
        .collect())
}

#[tauri::command]
pub async fn music_tracks(
    library: State<'_, Library>,
    text: Option<String>,
) -> Result<Vec<Track>, String> {
    let profile = library.active_profile().ok_or("Choose a profile first.")?;
    blocking(&library, move |library| {
        list(&library.open()?, profile, text.as_deref().unwrap_or(""))
    })
    .await
}

#[cfg(test)]
pub(crate) mod tests {
    use lofty::tag::ItemKey;

    use super::{tags::fixtures, *};
    use crate::{
        library::{insert_source, scan},
        profiles::{self, Role},
    };

    pub(crate) fn scan_folder(folder: &Path, db: &Path) -> (Library, i64) {
        let library = Library::new(db.into());
        let mut conn = library.open().unwrap();
        profiles::create(&mut conn, "Alex", Role::Admin, Some("1234")).unwrap();
        let id = insert_source(&conn, "Music", folder.to_str().unwrap()).unwrap();
        scan::scan_source(&mut conn, id, &mut |_| {}).unwrap();
        index_source(&library, id).unwrap();
        (library, id)
    }

    fn count(conn: &Connection, table: &str) -> i64 {
        conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn indexes_searches_updates_and_prunes() {
        let music = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let song = |name: &str, number: &str| {
            fixtures::tagged(
                &music.path().join(name),
                &[
                    (ItemKey::TrackTitle, name),
                    (ItemKey::TrackArtist, "Singer"),
                    (ItemKey::AlbumTitle, "Record"),
                    (ItemKey::TrackNumber, number),
                ],
            )
        };
        song("two.wav", "2");
        song("one.wav", "1");
        std::fs::write(music.path().join("broken.mp3"), b"junk").unwrap();
        let (library, source) = scan_folder(music.path(), &data.path().join("library.db"));
        let mut conn = library.open().unwrap();

        let all = list(&conn, 1, "").unwrap();
        let titles: Vec<_> = all.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(titles, ["one.wav", "two.wav", "broken"]);
        assert_eq!(list(&conn, 1, "RECORD two").unwrap().len(), 1);
        assert_eq!((count(&conn, "artist"), count(&conn, "album")), (2, 2));

        // Retagging moves the track and drops what became empty.
        std::fs::remove_file(music.path().join("broken.mp3")).unwrap();
        scan::scan_source(&mut conn, source, &mut |_| {}).unwrap();
        index_source(&library, source).unwrap();
        assert_eq!((count(&conn, "artist"), count(&conn, "album")), (1, 1));
        conn.execute("DELETE FROM source", []).unwrap();
        for table in ["track", "album", "artist"] {
            assert_eq!(count(&conn, table), 0, "{table}");
        }
    }
}
