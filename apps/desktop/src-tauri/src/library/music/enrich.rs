//! MusicBrainz release groups and Cover Art Archive front covers. Only fills
//! what the tags left empty (year, cover), so tag values and later corrections
//! are never overwritten. Responses are cached for good in `metadata_cache`.

use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use url::Url;

use super::tags::{UNKNOWN_ALBUM, UNKNOWN_ARTIST};
use crate::library::images;

const MUSICBRAINZ: &str = "https://musicbrainz.org/ws/2";
const COVER_ART: &str = "https://coverartarchive.org";
/// MusicBrainz asks for an identifying User-Agent with a way to reach us.
const USER_AGENT: &str = concat!(
    "Salokino/",
    env!("CARGO_PKG_VERSION"),
    " ( https://github.com/salokino-app/salokino )"
);
/// MusicBrainz allows one request per second.
const INTERVAL: Duration = Duration::from_millis(1100);

#[derive(Deserialize)]
struct Search {
    #[serde(rename = "release-groups")]
    release_groups: Vec<ReleaseGroup>,
}

#[derive(Deserialize)]
struct ReleaseGroup {
    id: String,
    title: String,
    #[serde(default)]
    score: u8,
    #[serde(rename = "first-release-date")]
    first_release_date: Option<String>,
    #[serde(rename = "artist-credit", default)]
    artist_credit: Vec<Credit>,
}

#[derive(Deserialize)]
struct Credit {
    name: String,
}

pub struct Client {
    agent: ureq::Agent,
    search_base: String,
    cover_base: String,
    next_request: Instant,
    interval: Duration,
}

struct Album {
    id: i64,
    title: String,
    artist: String,
    cover: bool,
}

impl Client {
    /// `None` when `SALOKINO_MUSIC_ENRICHMENT=off`.
    pub fn from_env() -> Option<Self> {
        let off = std::env::var("SALOKINO_MUSIC_ENRICHMENT").is_ok_and(|v| v == "off");
        (!off).then(|| Self::new(MUSICBRAINZ, COVER_ART, INTERVAL))
    }

    /// Bases have no trailing slash. Tests point them at a local mock server.
    fn new(search_base: &str, cover_base: &str, interval: Duration) -> Self {
        Self {
            agent: ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(10)))
                .user_agent(USER_AGENT)
                .build()
                .into(),
            search_base: search_base.to_owned(),
            cover_base: cover_base.to_owned(),
            next_request: Instant::now(),
            interval,
        }
    }

    fn get(&mut self, url: &str) -> Result<Vec<u8>, ureq::Error> {
        thread::sleep(self.next_request.saturating_duration_since(Instant::now()));
        self.next_request = Instant::now() + self.interval;
        self.agent
            .get(url)
            .call()?
            .body_mut()
            .with_config()
            .limit(images::MAX_IMAGE_BYTES as u64)
            .read_to_vec()
    }

    /// Enriches the albums not yet looked up. Stops on the first provider
    /// failure; the next scan retries.
    pub fn run(&mut self, conn: &Connection, pictures: &Path) -> Result<(), String> {
        let sql = |e: rusqlite::Error| e.to_string();
        let albums: Vec<Album> = conn
            .prepare(
                "SELECT a.id, a.title, r.name, a.cover_image_key IS NOT NULL
                 FROM album a JOIN artist r ON r.id = a.artist_id
                 WHERE a.title <> ?1 AND r.name <> ?2 ORDER BY a.id",
            )
            .and_then(|mut stmt| {
                stmt.query_map([UNKNOWN_ALBUM, UNKNOWN_ARTIST], |r| {
                    Ok(Album {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        artist: r.get(2)?,
                        cover: r.get(3)?,
                    })
                })?
                .collect()
            })
            .map_err(sql)?;
        for album in albums {
            self.album(conn, pictures, &album)?;
        }
        Ok(())
    }

    fn album(&mut self, conn: &Connection, pictures: &Path, album: &Album) -> Result<(), String> {
        let sql = |e: rusqlite::Error| e.to_string();
        let payload = match cached(conn, album.id, "musicbrainz")? {
            Some(payload) => payload,
            None => {
                let quote = |s: &str| s.replace(['\\', '"'], " ");
                let mut url = Url::parse(&format!("{}/release-group", self.search_base))
                    .map_err(|e| e.to_string())?;
                url.query_pairs_mut()
                    .append_pair(
                        "query",
                        &format!(
                            "releasegroup:\"{}\" AND artist:\"{}\"",
                            quote(&album.title),
                            quote(&album.artist)
                        ),
                    )
                    .append_pair("fmt", "json")
                    .append_pair("limit", "5");
                let body = match self.get(url.as_str()) {
                    Ok(body) => String::from_utf8_lossy(&body).into_owned(),
                    Err(e) => return fail(conn, album.id, "musicbrainz", &e.to_string()),
                };
                if serde_json::from_str::<Search>(&body).is_err() {
                    return fail(conn, album.id, "musicbrainz", "unexpected response");
                }
                remember(conn, album.id, "musicbrainz", &body)?;
                body
            }
        };
        let search: Search = serde_json::from_str(&payload).map_err(|e| e.to_string())?;
        let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
        let Some(group) = search.release_groups.into_iter().find(|group| {
            group.score >= 90
                && same(&group.title, &album.title)
                && group.artist_credit.iter().any(|c| same(&c.name, &album.artist))
                // The id goes into a URL.
                && group.id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
        }) else {
            return Ok(());
        };
        let year: Option<i32> = group
            .first_release_date
            .as_deref()
            .and_then(|date| date.get(..4))
            .and_then(|year| year.parse().ok());
        conn.execute(
            "UPDATE album SET metadata_provider = 'musicbrainz', metadata_external_id = ?2,
             year = COALESCE(year, ?3) WHERE id = ?1",
            params![album.id, group.id, year],
        )
        .map_err(sql)?;
        if album.cover || cached(conn, album.id, "cover_art_archive")?.is_some() {
            return Ok(());
        }
        let url = format!("{}/release-group/{}/front-500", self.cover_base, group.id);
        match self.get(&url) {
            Ok(bytes) => {
                if let Some(key) = images::store(conn, pictures, &bytes, "cover_art_archive", &url)?
                {
                    conn.execute(
                        "UPDATE album SET cover_image_key = ?2 WHERE id = ?1",
                        params![album.id, key],
                    )
                    .map_err(sql)?;
                }
            }
            // No artwork for this release: remember it.
            Err(ureq::Error::StatusCode(404)) => {}
            Err(e) => return fail(conn, album.id, "cover_art_archive", &e.to_string()),
        }
        remember(conn, album.id, "cover_art_archive", "{}")
    }
}

fn cached(conn: &Connection, album: i64, provider: &str) -> Result<Option<String>, String> {
    conn.query_row(
        "SELECT payload FROM metadata_cache
         WHERE entity_kind = 'album' AND entity_id = ?1 AND provider = ?2 AND payload <> ''",
        params![album, provider],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| e.to_string())
}

fn remember(conn: &Connection, album: i64, provider: &str, payload: &str) -> Result<(), String> {
    conn.execute(
        "INSERT OR REPLACE INTO metadata_cache (entity_kind, entity_id, provider, payload)
         VALUES ('album', ?1, ?2, ?3)",
        params![album, provider, payload],
    )
    .map(|_| ())
    .map_err(|e| e.to_string())
}

fn fail(conn: &Connection, album: i64, provider: &str, error: &str) -> Result<(), String> {
    conn.execute(
        "INSERT OR REPLACE INTO metadata_cache
         (entity_kind, entity_id, provider, payload, last_error) VALUES ('album', ?1, ?2, '', ?3)",
        params![album, provider, error],
    )
    .map_err(|e| e.to_string())?;
    Err(format!("{provider}: {error}"))
}

#[cfg(test)]
mod tests;
