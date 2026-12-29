//! Podcast subscriptions (docs/architecture/data-model-library.md): RSS feeds
//! parsed with `rss` (ADR-010). Listings are kept in the database, so they can
//! be browsed offline; only subscribing and refreshing use the network.

use std::time::Duration;

use rss::Channel;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use tauri::State;
use url::Url;

use super::{Library, blocking, images};
use crate::{
    auth::{Auth, Permission},
    parental::{Access, Content},
};

const MAX_FEED_BYTES: u64 = 5 * 1024 * 1024;
/// Episodes read from one fetch; feeds list the newest first.
const MAX_EPISODES: usize = 500;
/// Longest title or description kept, in characters.
const MAX_TEXT: usize = 4000;
const USER_AGENT: &str = concat!(
    "Salokino/",
    env!("CARGO_PKG_VERSION"),
    " ( https://github.com/salokino-app/salokino )"
);

struct Feed {
    channel: Channel,
    etag: Option<String>,
    last_modified: Option<String>,
}

/// Only `http` and `https` addresses without embedded logins are accepted.
pub(crate) fn web_url(address: &str) -> Option<Url> {
    Url::parse(address.trim()).ok().filter(|url| {
        matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
    })
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .user_agent(USER_AGENT)
        .build()
        .into()
}

/// Downloads and parses a feed; `None` when it did not change (304).
fn fetch(
    url: &Url,
    etag: Option<&str>,
    last_modified: Option<&str>,
) -> Result<Option<Feed>, String> {
    let mut request = agent().get(url.as_str());
    if let Some(etag) = etag {
        request = request.header("If-None-Match", etag);
    }
    if let Some(date) = last_modified {
        request = request.header("If-Modified-Since", date);
    }
    let mut response = request
        .call()
        .map_err(|e| format!("The feed could not be downloaded: {e}"))?;
    if response.status().as_u16() == 304 {
        return Ok(None);
    }
    let header = |name: &str| {
        response
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
    };
    let (etag, last_modified) = (header("etag"), header("last-modified"));
    let body = response
        .body_mut()
        .with_config()
        .limit(MAX_FEED_BYTES)
        .read_to_vec()
        .map_err(|e| format!("The feed could not be downloaded: {e}"))?;
    let channel =
        Channel::read_from(&body[..]).map_err(|_| "This address is not an RSS podcast feed.")?;
    Ok(Some(Feed {
        channel,
        etag,
        last_modified,
    }))
}

fn clip(text: &str) -> String {
    text.trim().chars().take(MAX_TEXT).collect()
}

fn explicit(value: Option<&str>) -> bool {
    value.is_some_and(|v| {
        ["yes", "true", "explicit"]
            .iter()
            .any(|flag| flag.eq_ignore_ascii_case(v.trim()))
    })
}

/// `1:02:03`, `62:03` or a number of seconds.
fn duration_ms(value: &str) -> Option<i64> {
    let mut seconds: i64 = 0;
    for part in value.trim().split(':') {
        let part: i64 = part.split('.').next()?.parse().ok().filter(|&n| n >= 0)?;
        seconds = seconds.checked_mul(60)?.checked_add(part)?;
    }
    seconds.checked_mul(1000).filter(|&ms| ms > 0)
}

fn published(date: &str) -> Option<String> {
    chrono::DateTime::parse_from_rfc2822(date.trim())
        .ok()
        .map(|d| super::scan::iso_utc(d.timestamp()))
}

/// Writes the channel and its episodes. Episodes are matched by GUID, or by
/// their media address, so refreshing never duplicates them. Episodes that left
/// the feed stay listed.
fn save(conn: &Connection, id: i64, channel: &Channel) -> rusqlite::Result<()> {
    let itunes = channel.itunes_ext();
    let flagged = explicit(itunes.and_then(|i| i.explicit()));
    let title = clip(channel.title());
    conn.execute(
        "UPDATE podcast SET title = coalesce(nullif(?2, ''), title),
             sort_title = lower(coalesce(nullif(?2, ''), title)), author = ?3, language = ?4,
             overview = ?5, is_explicit = ?6, last_error = NULL,
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
         WHERE id = ?1",
        params![
            id,
            title,
            itunes.and_then(|i| i.author()).map(clip),
            channel.language(),
            clip(channel.description()),
            flagged
        ],
    )?;
    for item in channel.items().iter().take(MAX_EPISODES) {
        let itunes = item.itunes_ext();
        let enclosure = item
            .enclosure()
            .and_then(|e| web_url(e.url()))
            .map(String::from)
            .unwrap_or_default();
        let title = item.title().map(clip).unwrap_or_default();
        let date = item.pub_date().and_then(published);
        let Some(guid) = item
            .guid()
            .map(|g| clip(g.value()))
            .filter(|g| !g.is_empty())
            .or_else(|| (!enclosure.is_empty()).then(|| enclosure.clone()))
            .or_else(|| (!title.is_empty()).then(|| format!("{title} {date:?}")))
        else {
            continue;
        };
        let title = if title.is_empty() {
            "Untitled episode".to_owned()
        } else {
            title
        };
        conn.execute(
            "INSERT INTO podcast_episode (podcast_id, guid, title, sort_title, overview,
                 published_at, duration_ms, enclosure_url, episode_number, is_explicit)
             VALUES (?1, ?2, ?3, lower(?3), ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT (podcast_id, guid) DO UPDATE SET title = excluded.title,
                 sort_title = excluded.sort_title, overview = excluded.overview,
                 published_at = excluded.published_at, duration_ms = excluded.duration_ms,
                 enclosure_url = excluded.enclosure_url,
                 episode_number = excluded.episode_number, is_explicit = excluded.is_explicit,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')",
            params![
                id,
                guid,
                title,
                item.description().map(clip),
                date,
                itunes.and_then(|i| i.duration()).and_then(duration_ms),
                enclosure,
                itunes
                    .and_then(|i| i.episode())
                    .and_then(|n| n.trim().parse::<i64>().ok()),
                flagged || explicit(itunes.and_then(|i| i.explicit()))
            ],
        )?;
    }
    Ok(())
}

/// Caches the show's picture. A failure leaves the previous one, or none.
fn save_cover(library: &Library, conn: &Connection, id: i64, channel: &Channel) {
    let address = channel
        .itunes_ext()
        .and_then(|i| i.image())
        .or_else(|| channel.image().map(|image| image.url()));
    let Some(url) = address.and_then(web_url) else {
        return;
    };
    let known: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM podcast p JOIN image_cache i ON i.cache_key = p.cover_image_key
             WHERE p.id = ?1 AND i.source_url = ?2)",
            params![id, url.as_str()],
            |r| r.get(0),
        )
        .unwrap_or(false);
    if known {
        return;
    }
    let result = agent()
        .get(url.as_str())
        .call()
        .and_then(|mut r| {
            r.body_mut()
                .with_config()
                .limit(images::MAX_IMAGE_BYTES as u64)
                .read_to_vec()
        })
        .map_err(|e| e.to_string())
        .and_then(|bytes| images::store(conn, &images::dir(library), &bytes, "rss", url.as_str()));
    if let Ok(Some(key)) = result {
        let _ = conn.execute(
            "UPDATE podcast SET cover_image_key = ?2 WHERE id = ?1",
            params![id, key],
        );
    }
}

fn store(library: &Library, conn: &mut Connection, id: i64, feed: &Feed) -> Result<(), String> {
    let sql = |e: rusqlite::Error| e.to_string();
    let tx = conn.transaction().map_err(sql)?;
    save(&tx, id, &feed.channel).map_err(sql)?;
    tx.execute(
        "INSERT OR REPLACE INTO metadata_cache
         (entity_kind, entity_id, provider, payload, etag, last_modified)
         VALUES ('podcast', ?1, 'rss', '', ?2, ?3)",
        params![id, feed.etag, feed.last_modified],
    )
    .map_err(sql)?;
    tx.execute(
        "UPDATE podcast SET last_fetched_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
        [id],
    )
    .map_err(sql)?;
    tx.commit().map_err(sql)?;
    save_cover(library, conn, id, &feed.channel);
    Ok(())
}

fn subscribe(library: &Library, address: &str) -> Result<i64, String> {
    let url = web_url(address).ok_or("Enter an http or https feed address.")?;
    let mut conn = library.open()?;
    let sql = |e: rusqlite::Error| e.to_string();
    let exists = |conn: &Connection| {
        conn.query_row(
            "SELECT 1 FROM podcast WHERE feed_url = ?1",
            [url.as_str()],
            |_| Ok(()),
        )
        .optional()
    };
    if exists(&conn).map_err(sql)?.is_some() {
        return Err("You are already subscribed to this feed.".into());
    }
    let feed = fetch(&url, None, None)?.ok_or("The feed is empty.")?;
    let host = url.host_str().unwrap_or_default();
    conn.execute(
        "INSERT INTO podcast (title, sort_title, feed_url) VALUES (?1, lower(?1), ?2)",
        params![host, url.as_str()],
    )
    .map_err(sql)?;
    let id = conn.last_insert_rowid();
    store(library, &mut conn, id, &feed)?;
    Ok(id)
}

/// Updates one subscription; on failure the cached listing stays and the
/// error is remembered.
fn refresh(library: &Library, id: i64) -> Result<(), String> {
    let mut conn = library.open()?;
    let sql = |e: rusqlite::Error| e.to_string();
    let (address, etag, last_modified): (String, Option<String>, Option<String>) = conn
        .query_row(
            "SELECT p.feed_url, c.etag, c.last_modified FROM podcast p
             LEFT JOIN metadata_cache c ON c.entity_kind = 'podcast' AND c.entity_id = p.id
             WHERE p.id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(sql)?;
    let url = web_url(&address).ok_or("The feed address is invalid.")?;
    match fetch(&url, etag.as_deref(), last_modified.as_deref()) {
        Ok(Some(feed)) => store(library, &mut conn, id, &feed),
        Ok(None) => conn
            .execute(
                "UPDATE podcast SET last_error = NULL,
                 last_fetched_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
                [id],
            )
            .map(|_| ())
            .map_err(sql),
        Err(error) => {
            conn.execute(
                "UPDATE podcast SET last_error = ?2 WHERE id = ?1",
                params![id, error],
            )
            .map_err(sql)?;
            Err(error)
        }
    }
}

fn unsubscribe(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("DELETE FROM podcast WHERE id = ?1", [id])
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Podcast {
    id: i64,
    title: String,
    author: Option<String>,
    overview: Option<String>,
    explicit: bool,
    cover_key: Option<String>,
    last_error: Option<String>,
}

fn list(conn: &Connection, profile: i64) -> Result<Vec<Podcast>, String> {
    let access = Access::load(conn, profile).map_err(|e| e.to_string())?;
    let mut statement = conn
        .prepare(
            "SELECT id, title, author, overview, is_explicit, cover_image_key, last_error
             FROM podcast ORDER BY sort_title, id",
        )
        .map_err(|e| e.to_string())?;
    let rows = statement
        .query_map([], |r| {
            Ok(Podcast {
                id: r.get(0)?,
                title: r.get(1)?,
                author: r.get(2)?,
                overview: r.get(3)?,
                explicit: r.get(4)?,
                cover_key: r.get(5)?,
                last_error: r.get(6)?,
            })
        })
        .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
        .map_err(|e| e.to_string())?;
    Ok(rows
        .into_iter()
        .filter(|podcast| {
            access.allows(Content::Audio {
                explicit: podcast.explicit,
            })
        })
        .collect())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Episode {
    pub id: i64,
    pub title: String,
    pub podcast: String,
    pub published_at: Option<String>,
    pub duration_ms: Option<i64>,
    pub explicit: bool,
    /// Whether the feed gave a usable media address.
    pub available: bool,
    #[serde(skip)]
    pub url: String,
}

const EPISODES: &str = "SELECT e.id, e.title, p.title, e.published_at, e.duration_ms,
        e.is_explicit OR p.is_explicit,
        e.enclosure_url FROM podcast_episode e JOIN podcast p ON p.id = e.podcast_id";

fn episode_row(r: &rusqlite::Row) -> rusqlite::Result<Episode> {
    let url: String = r.get(6)?;
    Ok(Episode {
        id: r.get(0)?,
        title: r.get(1)?,
        podcast: r.get(2)?,
        published_at: r.get(3)?,
        duration_ms: r.get(4)?,
        explicit: r.get(5)?,
        available: web_url(&url).is_some(),
        url,
    })
}

impl Episode {
    pub fn content(&self) -> Content {
        Content::Audio {
            explicit: self.explicit,
        }
    }
}

/// One episode by id, without the parental filter.
pub fn episode(conn: &Connection, id: i64) -> Result<Option<Episode>, String> {
    conn.query_row(&format!("{EPISODES} WHERE e.id = ?1"), [id], episode_row)
        .optional()
        .map_err(|e| e.to_string())
}

/// Episodes visible to `profile`, newest first.
pub fn episodes(conn: &Connection, profile: i64, podcast: i64) -> Result<Vec<Episode>, String> {
    let found: Vec<Episode> = conn
        .prepare(&format!(
            "{EPISODES} WHERE p.id = ?1 ORDER BY e.published_at DESC NULLS LAST, e.id"
        ))
        .and_then(|mut stmt| stmt.query_map([podcast], episode_row)?.collect())
        .map_err(|e| e.to_string())?;
    let access = Access::load(conn, profile).map_err(|e| e.to_string())?;
    Ok(found
        .into_iter()
        .filter(|e| access.allows(e.content()))
        .collect())
}

fn active(library: &Library) -> Result<i64, String> {
    library
        .active_profile()
        .ok_or_else(|| "Choose a profile first.".into())
}

#[tauri::command]
pub async fn podcast_list(library: State<'_, Library>) -> Result<Vec<Podcast>, String> {
    let profile = active(&library)?;
    blocking(&library, move |library| list(&library.open()?, profile)).await
}

#[tauri::command]
pub async fn podcast_episodes(
    library: State<'_, Library>,
    podcast_id: i64,
) -> Result<Vec<Episode>, String> {
    let profile = active(&library)?;
    blocking(&library, move |library| {
        episodes(&library.open()?, profile, podcast_id)
    })
    .await
}

// Subscriptions are shared by every profile and fill the library like sources
// do, so changing them is the admin's (users-and-permissions.md).
#[tauri::command]
pub async fn podcast_subscribe(
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    url: String,
) -> Result<i64, String> {
    let auth = Auth::clone(&auth);
    blocking(&library, move |library| {
        library.authorize(&auth, Permission::ManageSources)?;
        let id = subscribe(&library, &url)?;
        library.changed();
        Ok(id)
    })
    .await
}

#[tauri::command]
pub async fn podcast_refresh(
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    podcast_id: i64,
) -> Result<(), String> {
    let auth = Auth::clone(&auth);
    blocking(&library, move |library| {
        library.authorize(&auth, Permission::ManageSources)?;
        refresh(&library, podcast_id)?;
        library.changed();
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn podcast_unsubscribe(
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    podcast_id: i64,
) -> Result<(), String> {
    let auth = Auth::clone(&auth);
    blocking(&library, move |library| {
        library.authorize(&auth, Permission::ManageSources)?;
        unsubscribe(&library.open()?, podcast_id)?;
        library.changed();
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests;
