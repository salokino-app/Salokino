//! Offline browse/search projection over scanned files and optional #28 metadata.
use super::{Library, blocking, correct::provenance};
use crate::parental::{Access, Content};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::State;

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowseQuery {
    text: Option<String>,
    genre: Option<String>,
    year: Option<i32>,
    source_id: Option<i64>,
    sort: Option<Sort>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Sort {
    Title,
    Recent,
    Year,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowseItem {
    id: i64,
    path: PathBuf,
    source_id: i64,
    source: String,
    title: String,
    year: Option<i32>,
    genres: Vec<String>,
    summary: Option<String>,
    poster_path: Option<PathBuf>,
    series: Option<String>,
    series_id: Option<String>,
    /// TMDB id of the series, its `media_id` in lists.
    series_ref: Option<i64>,
    series_summary: Option<String>,
    season: Option<i32>,
    episode: Option<i32>,
    /// Where the shown information comes from; none for a bare file.
    provenance: Option<&'static str>,
}

/// Series name, series id and genres come from the TMDB responses #28 caches:
/// it stores them nowhere else. An episode points at its series through the
/// request URL of its own detail response, the only link between the two.
/// Season and episode numbers are not read from here, see [`episode_numbers`].
const METADATA: &str = "WITH episodes AS (
        SELECT json_extract(body,'$.id') AS id, request,
               substr(request,1,instr(request,'/season/')-1) AS series_url
        FROM tmdb_response WHERE request LIKE '%/tv/%/season/%/episode/%'
    )
    SELECT d.file_id, d.year, d.summary, d.poster_name, d.age_rating, d.tmdb_id, json_extract(c.body,'$.genres') AS genres,
           json_extract(c.body,'$.name') AS series, e.series_url AS series_id, e.request,
           json_extract(c.body,'$.overview') AS series_summary
    FROM media_metadata d
    LEFT JOIN episodes e ON d.media_type='episode' AND e.id=d.tmdb_id
    LEFT JOIN tmdb_response c ON c.request=CASE WHEN d.media_type='episode'
        THEN e.series_url || '?append_to_response=content_ratings'
        ELSE 'https://api.themoviedb.org/3/movie/' || d.tmdb_id || '?append_to_response=release_dates' END";

/// Season and episode from the episode request of TMDB, which also holds
/// after an admin chose them for a file named differently.
fn episode_numbers(request: &str) -> (Option<i32>, Option<i32>) {
    let number = |marker: &str| {
        let rest = request.split_once(marker)?.1;
        rest.split(['/', '?']).next()?.parse().ok()
    };
    (number("/season/"), number("/episode/"))
}

fn match_expression(text: &str) -> String {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| format!("\"{word}\"*"))
        .collect::<Vec<_>>()
        .join(" AND ")
}

pub(super) fn browse(
    conn: &mut Connection,
    posters: &Path,
    q: BrowseQuery,
    access: Access,
) -> rusqlite::Result<Vec<BrowseItem>> {
    let text = q.text.as_deref().unwrap_or("").trim();
    let expression = match_expression(text);
    if !text.is_empty() && expression.is_empty() {
        return Ok(vec![]);
    }
    let search = if expression.is_empty() {
        ""
    } else {
        "AND f.id IN (SELECT rowid FROM browse_title WHERE browse_title MATCH :text)"
    };
    let order = match q.sort.unwrap_or(Sort::Recent) {
        Sort::Title => "title COLLATE NOCASE, f.id",
        Sort::Year => "d.year DESC NULLS LAST, title COLLATE NOCASE, f.id",
        Sort::Recent => "f.id DESC",
    };
    let sql = format!("WITH metadata AS ({METADATA}) SELECT f.id,s.path,f.path,s.id,s.name,
        coalesce(t.title,t.filename) AS title,d.year,d.summary,d.poster_name,
        d.series,d.series_id,d.series_summary,
        (SELECT json_group_array(value->>'name') FROM json_each(d.genres)) AS genres,
        d.age_rating,d.request,d.tmdb_id,c.chosen_match,c.edited
        FROM media_file f JOIN source s ON s.id=f.source_id JOIN browse_title t ON t.rowid=f.id
        LEFT JOIN metadata d ON d.file_id=f.id
        LEFT JOIN media_correction c ON c.file_id=f.id WHERE f.kind='video'
        AND (?1 IS NULL OR s.id=?1) AND (?2 IS NULL OR d.year=?2)
        AND (?3 IS NULL OR EXISTS (SELECT 1 FROM json_each(d.genres) WHERE value->>'name'=?3 COLLATE NOCASE))
        {search} ORDER BY {order}");
    let mut stmt = conn.prepare(&sql)?;
    stmt.raw_bind_parameter(1, q.source_id)?;
    stmt.raw_bind_parameter(2, q.year)?;
    stmt.raw_bind_parameter(3, q.genre)?;
    if !expression.is_empty() {
        stmt.raw_bind_parameter(4, expression)?;
    }
    stmt.raw_query()
        .mapped(|r| {
            if !access.allows(Content::Video(r.get(13)?)) {
                return Ok(None);
            }
            let poster: Option<String> = r.get(8)?;
            let genres: String = r.get(12)?;
            let series_id: Option<String> = r.get(10)?;
            let (season, episode) = match series_id {
                Some(_) => episode_numbers(&r.get::<_, String>(14)?),
                None => (None, None),
            };
            let provenance = provenance(r.get(15)?, r.get(16)?, r.get(17)?);
            Ok(Some(BrowseItem {
                provenance,
                id: r.get(0)?,
                path: Path::new(&r.get::<_, String>(1)?).join(r.get::<_, String>(2)?),
                source_id: r.get(3)?,
                source: r.get(4)?,
                title: r.get(5)?,
                year: r.get(6)?,
                summary: r.get(7)?,
                poster_path: poster
                    .filter(|name| {
                        Path::new(name).file_name().and_then(|n| n.to_str()) == Some(name)
                    })
                    .map(|name| posters.join(name)),
                series: r.get(9)?,
                series_ref: series_id
                    .as_deref()
                    .and_then(|url| url.rsplit('/').next())
                    .and_then(|id| id.parse().ok()),
                series_id,
                series_summary: r.get(11)?,
                season,
                episode,
                genres: serde_json::from_str(&genres).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        12,
                        rusqlite::types::Type::Text,
                        Box::new(e),
                    )
                })?,
            }))
        })
        .filter_map(Result::transpose)
        .collect()
}

#[tauri::command]
pub async fn library_browse(
    library: State<'_, Library>,
    query: BrowseQuery,
) -> Result<Vec<BrowseItem>, String> {
    blocking(&library, move |library| {
        let (mut conn, access) = library.access()?;
        browse(
            &mut conn,
            &library.db_path.with_file_name("posters"),
            query,
            access,
        )
        .map_err(|e| e.to_string())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::migrations::migrate;

    fn old_library() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("PRAGMA foreign_keys=ON").unwrap();
        super::super::migrations::create_v2_for_test(&db);
        db.execute_batch(
            "INSERT INTO source(name,path) VALUES ('Disk','/disk'),('Share','/share');
            INSERT INTO media_file(source_id,path,kind,size_bytes,modified_at) VALUES
            (1,'folder/Mystery.mkv','video',1,'2020'),(2,'Clips/alien.mkv','video',1,'1990'),
            (1,'alien.mp3','audio',1,'2025');",
        )
        .unwrap();
        db
    }

    fn items(db: &mut Connection, query: BrowseQuery) -> Vec<BrowseItem> {
        db.execute_batch(
            "INSERT OR IGNORE INTO profile (id, name, role) VALUES (1, 'Alex', 'admin')",
        )
        .unwrap();
        let access = Access::load(db, 1).unwrap();
        browse(db, Path::new("/cache/posters"), query, access).unwrap()
    }

    #[test]
    fn filename_prefix_search_and_scan_changes() {
        let mut db = old_library();
        migrate(&mut db).unwrap();
        let search = |s: &str| BrowseQuery {
            text: Some(s.into()),
            ..Default::default()
        };
        assert_eq!(items(&mut db, search("ALI"))[0].title, "alien.mkv");
        assert!(items(&mut db, search("folder")).is_empty());
        assert!(items(&mut db, search("\"* OR -")).is_empty());
        assert_eq!(items(&mut db, BrowseQuery::default())[0].id, 2);
        db.execute_batch(
            "UPDATE media_file SET path='renamed.mkv' WHERE id=2; DELETE FROM source WHERE id=1;",
        )
        .unwrap();
        assert!(items(&mut db, search("alien")).is_empty());
        assert_eq!(items(&mut db, search("rena")).len(), 1);
    }

    #[test]
    fn cached_metadata_indexes_replacements_and_combines_filters() {
        let mut db = old_library();
        migrate(&mut db).unwrap();
        db.execute_batch(
            "UPDATE media_file SET path='Atlas/Season 2/Episode 3 - North.mkv' WHERE id=2",
        )
        .unwrap();
        db.execute_batch(r#"INSERT INTO media_metadata(file_id,tmdb_id,media_type,title,year,summary,poster_name) VALUES (1,9,'movie','Zodiac',2007,'A case','z.jpg'),(2,7,'episode','Atlas S02E03 · North',2020,'Ice',NULL);
            INSERT INTO tmdb_response VALUES
            ('https://api.themoviedb.org/3/movie/9?append_to_response=release_dates','{"genres":[{"name":"Drama"}]}'),
            ('https://api.themoviedb.org/3/tv/5/season/2/episode/3','{"id":7}'),
            ('https://api.themoviedb.org/3/tv/5?append_to_response=content_ratings','{"name":"Atlas","overview":"Travel","genres":[{"name":"Science"},{"name":"Drama"}]}');"#).unwrap();
        let rows = items(
            &mut db,
            BrowseQuery {
                sort: Some(Sort::Title),
                ..Default::default()
            },
        );
        assert_eq!(rows[0].series.as_deref(), Some("Atlas"));
        assert_eq!((rows[0].season, rows[0].episode), (Some(2), Some(3)));
        assert_eq!(
            rows[1].poster_path.as_deref(),
            Some(Path::new("/cache/posters/z.jpg"))
        );
        let query = || BrowseQuery {
            text: Some("nor atl".into()),
            year: Some(2020),
            genre: Some("drama".into()),
            source_id: Some(2),
            sort: Some(Sort::Year),
        };
        assert_eq!(items(&mut db, query())[0].genres, ["Science", "Drama"]);
        assert!(
            items(
                &mut db,
                BrowseQuery {
                    year: Some(2007),
                    ..query()
                }
            )
            .is_empty()
        );
        assert!(
            items(
                &mut db,
                BrowseQuery {
                    genre: Some("Horror".into()),
                    ..query()
                }
            )
            .is_empty()
        );
        assert!(
            items(
                &mut db,
                BrowseQuery {
                    source_id: Some(1),
                    ..query()
                }
            )
            .is_empty()
        );
        db.execute_batch(
            "INSERT OR REPLACE INTO media_metadata(file_id,tmdb_id,media_type,title) VALUES(2,7,'movie','Changed');
            DELETE FROM media_metadata WHERE file_id=1;",
        )
        .unwrap();
        assert!(items(&mut db, query()).is_empty());
        let rows = items(&mut db, Default::default());
        assert_eq!(rows[0].title, "Changed");
        assert_eq!(rows[1].title, "Mystery.mkv");
    }
}
