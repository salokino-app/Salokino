//! Media references (`media_kind` + `media_id`, data-model-users.md) and what a
//! profile may know about each one.
//!
//! Films and episodes are `media_file` rows until the film and episode tables
//! of #12 exist; a series is known by its TMDB id; tracks are `track` rows.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::parental::{Access, Content};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Film,
    Series,
    Episode,
    Track,
}

impl MediaKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Film => "film",
            Self::Series => "series",
            Self::Episode => "episode",
            Self::Track => "track",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [Self::Film, Self::Series, Self::Episode, Self::Track]
            .into_iter()
            .find(|kind| kind.as_str() == value)
    }

    /// Kinds that can be played, and so be put in a playlist.
    pub fn playable(self) -> bool {
        self != Self::Series
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaRef {
    pub media_kind: MediaKind,
    pub media_id: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Available,
    /// In the library, but its file or source cannot be reached.
    Unavailable,
    /// No longer in the library.
    Missing,
    /// Hidden by parental control: neither title nor path is given.
    Restricted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    #[serde(flatten)]
    pub media: MediaRef,
    pub status: Status,
    pub title: Option<String>,
    /// The file to play; none for a series.
    pub path: Option<String>,
}

struct Found {
    title: String,
    path: Option<String>,
    reachable: bool,
    content: Content,
}

fn file(conn: &Connection, id: i64) -> rusqlite::Result<Option<Found>> {
    conn.query_row(
        "SELECT s.path, m.path, d.title, d.age_rating FROM media_file m
         JOIN source s ON s.id = m.source_id
         LEFT JOIN media_metadata d ON d.file_id = m.id
         WHERE m.id = ?1 AND m.kind = 'video'",
        [id],
        |r| {
            let relative: String = r.get(1)?;
            let path = Path::new(&r.get::<_, String>(0)?).join(&relative);
            Ok(Found {
                title: r.get::<_, Option<String>>(2)?.unwrap_or_else(|| {
                    Path::new(&relative)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                }),
                reachable: path.is_file(),
                path: Some(path.display().to_string()),
                content: Content::Video(r.get(3)?),
            })
        },
    )
    .optional()
}

/// A series is there while the library holds one of its recognised episodes,
/// can be reached when one of their files can, and has the rating those
/// episodes got from it.
fn series(conn: &Connection, tmdb_id: i64) -> rusqlite::Result<Option<Found>> {
    let episodes: Vec<(i64, String)> = conn
        .prepare(
            "SELECT m.id, d.title FROM tmdb_response e
             JOIN media_metadata d ON d.media_type = 'episode'
                 AND d.tmdb_id = json_extract(e.body, '$.id')
             JOIN media_file m ON m.id = d.file_id
             WHERE e.request LIKE '%/tv/' || ?1 || '/season/%/episode/%'
             ORDER BY d.age_rating IS NOT NULL, d.age_rating DESC",
        )?
        .query_map([tmdb_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut series: Option<Found> = None;
    for (episode, episode_title) in episodes {
        let Some(found) = file(conn, episode)? else {
            continue;
        };
        match &mut series {
            None => {
                series = Some(Found {
                    title: episode_title,
                    path: None,
                    ..found
                });
            }
            Some(series) => series.reachable |= found.reachable,
        }
        if series.as_ref().is_some_and(|s| s.reachable) {
            break;
        }
    }
    let name: Option<String> = conn
        .query_row(
            "SELECT json_extract(body, '$.name') FROM tmdb_response
             WHERE request LIKE '%/tv/' || ?1 || '?append_to_response=content_ratings'",
            [tmdb_id],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    Ok(series.map(|mut series| {
        if let Some(name) = name {
            series.title = name;
        }
        series
    }))
}

fn track(conn: &Connection, id: i64) -> rusqlite::Result<Option<Found>> {
    // The music tables come with #77; before them no track id exists.
    let tables: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = 'track')",
        [],
        |r| r.get(0),
    )?;
    if !tables {
        return Ok(None);
    }
    conn.query_row(
        "SELECT s.path, m.path, t.title, t.is_explicit OR a.is_explicit FROM track t
         JOIN album a ON a.id = t.album_id JOIN media_file m ON m.id = t.file_id
         JOIN source s ON s.id = m.source_id WHERE t.id = ?1",
        [id],
        |r| {
            let path = Path::new(&r.get::<_, String>(0)?).join(r.get::<_, String>(1)?);
            Ok(Found {
                title: r.get(2)?,
                reachable: path.is_file(),
                path: Some(path.display().to_string()),
                content: Content::Audio {
                    explicit: r.get(3)?,
                },
            })
        },
    )
    .optional()
}

/// What `access` may know about `media` right now.
pub fn resolve(conn: &Connection, access: Access, media: MediaRef) -> rusqlite::Result<Item> {
    let found = match media.media_kind {
        MediaKind::Film | MediaKind::Episode => file(conn, media.media_id)?,
        MediaKind::Series => series(conn, media.media_id)?,
        MediaKind::Track => track(conn, media.media_id)?,
    };
    let (status, title, path) = match found {
        None => (Status::Missing, None, None),
        Some(found) if !access.allows(found.content) => (Status::Restricted, None, None),
        Some(found) if !found.reachable => (Status::Unavailable, Some(found.title), found.path),
        Some(found) => (Status::Available, Some(found.title), found.path),
    };
    Ok(Item {
        media,
        status,
        title,
        path,
    })
}
