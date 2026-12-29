//! Media references (`media_kind` + `media_id`, data-model-users.md) and what a
//! profile may know about each one.
//!
//! Films and episodes are `media_file` rows until the film and episode tables
//! of #12 exist; a series is known by its TMDB id; music and podcasts have
//! their own tables. Seasons have none yet.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::{
    library::podcasts,
    parental::{Access, Content},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Film,
    Series,
    Episode,
    Artist,
    Album,
    Track,
    Podcast,
    PodcastEpisode,
}

impl MediaKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Film => "film",
            Self::Series => "series",
            Self::Episode => "episode",
            Self::Artist => "artist",
            Self::Album => "album",
            Self::Track => "track",
            Self::Podcast => "podcast",
            Self::PodcastEpisode => "podcast_episode",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [
            Self::Film,
            Self::Series,
            Self::Episode,
            Self::Artist,
            Self::Album,
            Self::Track,
            Self::Podcast,
            Self::PodcastEpisode,
        ]
        .into_iter()
        .find(|kind| kind.as_str() == value)
    }

    /// Kinds that can be played, and so be put in a playlist.
    pub fn playable(self) -> bool {
        matches!(
            self,
            Self::Film | Self::Episode | Self::Track | Self::PodcastEpisode
        )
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
    /// The file to play, for a film, an episode or a track.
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
                reachable: crate::library::is_available(&path.display().to_string()),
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
    conn.query_row(
        "SELECT s.path, m.path, t.title, t.is_explicit OR a.is_explicit FROM track t
         JOIN album a ON a.id = t.album_id JOIN media_file m ON m.id = t.file_id
         JOIN source s ON s.id = m.source_id WHERE t.id = ?1",
        [id],
        |r| {
            let path = Path::new(&r.get::<_, String>(0)?).join(r.get::<_, String>(1)?);
            Ok(Found {
                title: r.get(2)?,
                reachable: crate::library::is_available(&path.display().to_string()),
                path: Some(path.display().to_string()),
                content: Content::Audio {
                    explicit: r.get(3)?,
                },
            })
        },
    )
    .optional()
}

/// An album or an artist is there while it has tracks, and is explicit when
/// none of them is clean.
fn group(
    conn: &Connection,
    title: &str,
    condition: &str,
    id: i64,
) -> rusqlite::Result<Option<Found>> {
    let Some(title) = conn.query_row(title, [id], |r| r.get(0)).optional()? else {
        return Ok(None);
    };
    let tracks: Vec<(String, String, bool)> = conn
        .prepare(&format!(
            "SELECT s.path, m.path, t.is_explicit OR a.is_explicit FROM track t
             JOIN album a ON a.id = t.album_id JOIN media_file m ON m.id = t.file_id
             JOIN source s ON s.id = m.source_id WHERE {condition}"
        ))?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    Ok((!tracks.is_empty()).then(|| Found {
        title,
        path: None,
        reachable: tracks.iter().any(|(root, file, _)| {
            crate::library::is_available(&Path::new(root).join(file).display().to_string())
        }),
        content: Content::Audio {
            explicit: tracks.iter().all(|(.., explicit)| *explicit),
        },
    }))
}

fn podcast(conn: &Connection, id: i64) -> rusqlite::Result<Option<Found>> {
    conn.query_row(
        "SELECT title, is_explicit FROM podcast WHERE id = ?1",
        [id],
        |r| {
            Ok(Found {
                title: r.get(0)?,
                path: None,
                // Its listing is kept in the database.
                reachable: true,
                content: Content::Audio {
                    explicit: r.get(1)?,
                },
            })
        },
    )
    .optional()
}

fn podcast_episode(conn: &Connection, id: i64) -> rusqlite::Result<Option<Found>> {
    conn.query_row(
        "SELECT e.title, e.is_explicit OR p.is_explicit, e.enclosure_url
         FROM podcast_episode e JOIN podcast p ON p.id = e.podcast_id WHERE e.id = ?1",
        [id],
        |r| {
            Ok(Found {
                title: r.get(0)?,
                path: None,
                reachable: podcasts::web_url(&r.get::<_, String>(2)?).is_some(),
                content: Content::Audio {
                    explicit: r.get(1)?,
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
        MediaKind::Artist => group(
            conn,
            "SELECT name FROM artist WHERE id = ?1",
            "a.artist_id = ?1 OR t.artist_id = ?1",
            media.media_id,
        )?,
        MediaKind::Album => group(
            conn,
            "SELECT title FROM album WHERE id = ?1",
            "a.id = ?1",
            media.media_id,
        )?,
        MediaKind::Track => track(conn, media.media_id)?,
        MediaKind::Podcast => podcast(conn, media.media_id)?,
        MediaKind::PodcastEpisode => podcast_episode(conn, media.media_id)?,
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
