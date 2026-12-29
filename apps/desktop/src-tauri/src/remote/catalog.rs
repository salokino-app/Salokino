//! Library browsing, the queue and the personal lists for paired phones
//! (api-reference.md). Every answer is for the profile active on the TV, and
//! every selection is checked again against it.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use axum::{
    Json, Router,
    extract::{Path as Segments, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{delete, get, post, put},
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    control::{blocking, published, restricted, selected_profile},
    error::{ApiError, Body, json_body},
    server::Api,
};
use crate::{
    library::{self, music, podcasts},
    lists::{self, media},
    parental::{Access, Content},
    player::{
        music as queue_rules,
        queue::{EditError, Entry, MediaKind},
    },
};

const DEFAULT_LIMIT: usize = 50;
const MAX_LIMIT: usize = 100;

/// One playable item of the library that the profile may see.
struct Title {
    kind: MediaKind,
    id: i64,
    title: String,
    subtitle: String,
    year: Option<i32>,
    summary: Option<String>,
    duration_ms: Option<i64>,
    /// Looked at only for the items sent: videos.
    file: Option<PathBuf>,
    available: bool,
}

impl Title {
    fn available(&self) -> bool {
        self.file
            .as_deref()
            .map_or(self.available, |path| path.is_file())
    }

    fn matches(&self, words: &[String]) -> bool {
        let text = format!("{} {}", self.title, self.subtitle).to_lowercase();
        words.iter().all(|word| text.contains(word))
    }
}

#[derive(Serialize)]
struct Progress {
    status: String,
    position_ms: i64,
    duration_ms: Option<i64>,
}

/// Only videos keep a position.
fn saved_progress(
    conn: &Connection,
    profile: i64,
    title: &Title,
) -> Result<Option<Progress>, ApiError> {
    if !title.kind.is_video() {
        return Ok(None);
    }
    conn.query_row(
        "SELECT w.status, w.position_ms, w.duration_ms FROM watch_progress w
         JOIN playback_item i ON i.id = w.media_id
         WHERE w.profile_id = ?1 AND w.media_kind = 'video' AND i.file_id = ?2
         ORDER BY w.updated_at DESC LIMIT 1",
        params![profile, title.id],
        |r| {
            Ok(Progress {
                status: r.get(0)?,
                position_ms: r.get(1)?,
                duration_ms: r.get(2)?,
            })
        },
    )
    .optional()
    .map_err(ApiError::internal)
}

fn videos(conn: &Connection, access: Access) -> rusqlite::Result<Vec<Title>> {
    let mut stmt = conn.prepare(
        "SELECT f.id, s.path, f.path, d.title, d.media_type, d.age_rating, d.year, d.summary
         FROM media_file f JOIN source s ON s.id = f.source_id
         LEFT JOIN media_metadata d ON d.file_id = f.id WHERE f.kind = 'video'",
    )?;
    let rows = stmt.query_map([], |r| {
        if !access.allows(Content::Video(r.get(5)?)) {
            return Ok(None);
        }
        let path = Path::new(&r.get::<_, String>(1)?).join(r.get::<_, String>(2)?);
        let kind = library::video_kind(r.get::<_, Option<String>>(4)?.as_deref(), &path);
        let title = r.get::<_, Option<String>>(3)?.unwrap_or_else(|| {
            path.file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        });
        Ok(Some(Title {
            kind,
            id: r.get(0)?,
            title,
            subtitle: String::new(),
            year: r.get(6)?,
            summary: r.get(7)?,
            duration_ms: None,
            file: Some(path),
            available: false,
        }))
    })?;
    rows.filter_map(Result::transpose).collect()
}

/// Everything of `kind` (or of every kind) that `profile` may see, by title.
fn titles(conn: &Connection, profile: i64, kind: Option<MediaKind>) -> Result<Vec<Title>, String> {
    let sql = |e: rusqlite::Error| e.to_string();
    let wanted = |found: MediaKind| kind.is_none_or(|kind| kind == found);
    let access = Access::load(conn, profile).map_err(sql)?;
    let mut all = Vec::new();
    if wanted(MediaKind::Film) || wanted(MediaKind::Episode) {
        all.extend(videos(conn, access).map_err(sql)?);
    }
    if wanted(MediaKind::Track) {
        all.extend(
            music::list(conn, profile, "")?
                .into_iter()
                .map(|track| Title {
                    kind: MediaKind::Track,
                    id: track.id,
                    title: track.title,
                    subtitle: format!("{} · {}", track.artist, track.album),
                    year: track.year,
                    summary: None,
                    duration_ms: track.duration_ms,
                    file: None,
                    available: track.available,
                }),
        );
    }
    if wanted(MediaKind::PodcastEpisode) {
        let shows: Vec<i64> = conn
            .prepare("SELECT id FROM podcast")
            .and_then(|mut stmt| stmt.query_map([], |r| r.get(0))?.collect())
            .map_err(sql)?;
        for show in shows {
            all.extend(
                podcasts::episodes(conn, profile, show)?
                    .into_iter()
                    .map(|episode| Title {
                        kind: MediaKind::PodcastEpisode,
                        id: episode.id,
                        title: episode.title,
                        subtitle: episode.podcast,
                        year: None,
                        summary: None,
                        duration_ms: episode.duration_ms,
                        file: None,
                        available: episode.available,
                    }),
            );
        }
    }
    all.retain(|title| wanted(title.kind));
    all.sort_by_cached_key(|t| (t.title.to_lowercase(), t.kind.as_str(), t.id));
    Ok(all)
}

fn list_kind(kind: MediaKind) -> media::MediaKind {
    match kind {
        MediaKind::Film => media::MediaKind::Film,
        MediaKind::Episode => media::MediaKind::Episode,
        MediaKind::Track => media::MediaKind::Track,
        MediaKind::PodcastEpisode => media::MediaKind::PodcastEpisode,
    }
}

/// What the profile may know about a reference: 404 when it is gone, 403 when
/// restricted.
fn known(
    conn: &Connection,
    profile: i64,
    kind: media::MediaKind,
    id: i64,
) -> Result<media::Item, ApiError> {
    let access = Access::load(conn, profile).map_err(ApiError::internal)?;
    let item = media::resolve(
        conn,
        access,
        media::MediaRef {
            media_kind: kind,
            media_id: id,
        },
    )
    .map_err(ApiError::internal)?;
    match item.status {
        media::Status::Missing => Err(ApiError::not_found()),
        media::Status::Restricted => {
            Err(restricted("Playback is restricted for the active profile."))
        }
        media::Status::Available | media::Status::Unavailable => Ok(item),
    }
}

/// The visible item a phone names, whose kind must match too.
fn find(conn: &Connection, profile: i64, kind: MediaKind, id: &str) -> Result<Title, ApiError> {
    let id: i64 = id.parse().map_err(|_| ApiError::not_found())?;
    known(conn, profile, list_kind(kind), id)?;
    titles(conn, profile, Some(kind))
        .map_err(ApiError::internal)?
        .into_iter()
        .find(|title| title.id == id)
        .ok_or_else(ApiError::not_found)
}

fn item_json(conn: &Connection, profile: i64, title: &Title) -> Result<Value, ApiError> {
    Ok(json!({
        "media_kind": title.kind,
        "media_id": title.id.to_string(),
        "title": title.title,
        "subtitle": title.subtitle,
        "available": title.available(),
        "saved_progress": saved_progress(conn, profile, title)?,
    }))
}

fn parse_kind(value: &str) -> Option<MediaKind> {
    serde_json::from_value(value.into()).ok()
}

/// Runs a request that reads or writes for the active profile.
async fn with_profile<T: Send + 'static>(
    api: Api,
    work: impl FnOnce(Api, i64, Connection) -> Result<T, ApiError> + Send + 'static,
) -> Result<T, ApiError> {
    blocking(&api, move |api| {
        let profile = selected_profile(&api)?;
        let conn = api.library.open().map_err(ApiError::internal)?;
        work(api, profile, conn)
    })
    .await
}

async fn browse(
    State(api): State<Api>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, ApiError> {
    let invalid = || ApiError::invalid_argument("A query parameter is invalid.");
    let kind = query
        .get("media_kind")
        .map(|kind| parse_kind(kind).ok_or_else(invalid))
        .transpose()?;
    let number = |name: &str, default: usize| {
        query
            .get(name)
            .map_or(Ok(default), |value| value.parse().map_err(|_| invalid()))
    };
    let limit = number("limit", DEFAULT_LIMIT)?;
    let offset = number("offset", 0)?;
    if !(1..=MAX_LIMIT).contains(&limit) {
        return Err(invalid());
    }
    let words: Vec<String> = query
        .get("q")
        .map(String::as_str)
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_lowercase)
        .collect();
    with_profile(api, move |_, profile, conn| {
        let mut found = titles(&conn, profile, kind).map_err(ApiError::internal)?;
        found.retain(|title| title.matches(&words));
        let end = offset.saturating_add(limit);
        let next = (end < found.len()).then_some(end);
        let items = found
            .iter()
            .skip(offset)
            .take(limit)
            .map(|title| item_json(&conn, profile, title))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Json(json!({
            "active_profile_id": profile.to_string(),
            "items": items,
            "next_offset": next,
        })))
    })
    .await
}

async fn detail(
    State(api): State<Api>,
    Segments((kind, id)): Segments<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let kind = parse_kind(&kind).ok_or_else(ApiError::not_found)?;
    with_profile(api, move |_, profile, conn| {
        let title = find(&conn, profile, kind, &id)?;
        let listed = |items: Vec<media::Item>| {
            items.iter().any(|item| {
                item.media.media_kind == list_kind(kind) && item.media.media_id == title.id
            })
        };
        let favourite = listed(lists::favourites(&conn, profile).map_err(ApiError::internal)?);
        let watchlisted = listed(lists::watchlist(&conn, profile).map_err(ApiError::internal)?);
        let mut item = item_json(&conn, profile, &title)?;
        item["active_profile_id"] = profile.to_string().into();
        item["year"] = title.year.into();
        item["summary"] = title.summary.clone().into();
        item["duration_ms"] = title.duration_ms.into();
        item["favourite"] = favourite.into();
        item["watchlisted"] = watchlisted.into();
        Ok(Json(item))
    })
    .await
}

#[derive(Deserialize)]
struct Selection {
    media_kind: MediaKind,
    media_id: String,
}

/// A selection that can start now; a phone's list may be out of date.
fn playable(conn: &Connection, profile: i64, selection: &Selection) -> Result<i64, ApiError> {
    let title = find(conn, profile, selection.media_kind, &selection.media_id)?;
    if !title.available() {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "source_unavailable",
            "The source of this item cannot be reached.",
        ));
    }
    Ok(title.id)
}

fn edit_error(error: EditError) -> ApiError {
    match error {
        EditError::NotFound => ApiError::not_found(),
        EditError::InvalidPosition => {
            ApiError::invalid_argument("That position is outside the queue.")
        }
        EditError::Full => {
            ApiError::new(StatusCode::CONFLICT, "invalid_state", "The queue is full.")
        }
    }
}

/// The entries the profile sees, which positions and ids refer to.
fn visible(api: &Api, profile: i64) -> Vec<Entry> {
    queue_rules::visible(&api.library, profile, api.tv.queue())
}

async fn queue(State(api): State<Api>) -> Result<Json<Value>, ApiError> {
    with_profile(api, |api, profile, _| {
        let entries: Vec<_> = visible(&api, profile)
            .iter()
            .map(|entry| {
                let title = queue_rules::remote_media(&api.library, entry).map(|m| m.title);
                let mut shown = json!(entry);
                shown["title"] = title.into();
                shown
            })
            .collect();
        Ok(Json(json!({ "entries": entries })))
    })
    .await
}

async fn append(
    State(api): State<Api>,
    headers: HeaderMap,
    body: Body,
) -> Result<(StatusCode, Json<Entry>), ApiError> {
    let selection: Selection = json_body(&headers, body)?;
    with_profile(api, move |api, profile, conn| {
        let id = playable(&conn, profile, &selection)?;
        let entry = api
            .tv
            .queue_append(selection.media_kind, id)
            .map_err(ApiError::internal)?
            .map_err(edit_error)?;
        published(&api);
        Ok((StatusCode::CREATED, Json(entry)))
    })
    .await
}

/// Replaces what plays with an item; the upcoming entries stay.
async fn start(
    State(api): State<Api>,
    headers: HeaderMap,
    body: Body,
) -> Result<Json<Value>, ApiError> {
    let selection: Selection = json_body(&headers, body)?;
    with_profile(api, move |api, profile, conn| {
        let id = playable(&conn, profile, &selection)?;
        api.tv
            .play_now(selection.media_kind, id)
            .map_err(ApiError::internal)?;
        published(&api);
        Ok(Json(json!({"state": "playing"})))
    })
    .await
}

#[derive(Deserialize)]
struct Position {
    position: usize,
}

async fn move_entry(
    State(api): State<Api>,
    Segments(entry_id): Segments<String>,
    headers: HeaderMap,
    body: Body,
) -> Result<Json<Value>, ApiError> {
    let Position { position } = json_body(&headers, body)?;
    with_profile(api, move |api, profile, _| {
        let shown = visible(&api, profile);
        if !shown.iter().any(|entry| entry.entry_id == entry_id) {
            return Err(ApiError::not_found());
        }
        // Entries hidden from this profile keep their places.
        let target = shown
            .get(position)
            .and_then(|at| {
                api.tv
                    .queue()
                    .iter()
                    .position(|entry| entry.entry_id == at.entry_id)
            })
            .ok_or_else(|| edit_error(EditError::InvalidPosition))?;
        api.tv
            .queue_move(&entry_id, target)
            .map_err(ApiError::internal)?
            .map_err(edit_error)?;
        published(&api);
        Ok(Json(json!({"entry_id": entry_id, "position": position})))
    })
    .await
}

async fn remove_entry(
    State(api): State<Api>,
    Segments(entry_id): Segments<String>,
) -> Result<StatusCode, ApiError> {
    with_profile(api, move |api, profile, _| {
        if !visible(&api, profile)
            .iter()
            .any(|entry| entry.entry_id == entry_id)
        {
            return Err(ApiError::not_found());
        }
        api.tv
            .queue_remove(&entry_id)
            .map_err(ApiError::internal)?
            .map_err(edit_error)?;
        published(&api);
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

/// A list entry, when the profile may see it.
fn listed_json(item: &media::Item) -> Option<Value> {
    matches!(
        item.status,
        media::Status::Available | media::Status::Unavailable
    )
    .then(|| {
        json!({
            "media_kind": item.media.media_kind,
            "media_id": item.media.media_id.to_string(),
            "title": item.title,
            "available": item.status == media::Status::Available,
        })
    })
}

#[derive(Clone, Copy)]
enum Shelf {
    Favourites,
    Watchlist,
}

async fn shelf(api: Api, shelf: Shelf) -> Result<Json<Value>, ApiError> {
    with_profile(api, move |_, profile, conn| {
        let items = match shelf {
            Shelf::Favourites => lists::favourites(&conn, profile),
            Shelf::Watchlist => lists::watchlist(&conn, profile),
        }
        .map_err(ApiError::internal)?;
        let items: Vec<_> = items.iter().filter_map(listed_json).collect();
        Ok(Json(
            json!({"active_profile_id": profile.to_string(), "items": items}),
        ))
    })
    .await
}

async fn keep(
    api: Api,
    shelf: Shelf,
    (kind, id): (String, String),
    keep: bool,
) -> Result<StatusCode, ApiError> {
    let kind = media::MediaKind::parse(&kind).ok_or_else(ApiError::not_found)?;
    let id: i64 = id.parse().map_err(|_| ApiError::not_found())?;
    with_profile(api, move |api, profile, conn| {
        if keep {
            known(&conn, profile, kind, id)?;
        }
        let item = media::MediaRef {
            media_kind: kind,
            media_id: id,
        };
        match shelf {
            Shelf::Favourites => lists::set_favourite(&conn, profile, item, keep),
            Shelf::Watchlist
                if !matches!(kind, media::MediaKind::Film | media::MediaKind::Series) =>
            {
                return Err(ApiError::invalid_argument(
                    "Only films and series go on the watchlist.",
                ));
            }
            Shelf::Watchlist => lists::set_watchlisted(&conn, profile, item, keep),
        }
        .map_err(ApiError::internal)?;
        api.library.changed();
        published(&api);
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

async fn playlists(State(api): State<Api>) -> Result<Json<Value>, ApiError> {
    with_profile(api, |_, profile, conn| {
        let playlists: Vec<_> = lists::playlists(&conn, profile)
            .map_err(ApiError::internal)?
            .into_iter()
            .map(|p| json!({"playlist_id": p.id.to_string(), "name": p.name}))
            .collect();
        Ok(Json(
            json!({"active_profile_id": profile.to_string(), "playlists": playlists}),
        ))
    })
    .await
}

async fn playlist(
    State(api): State<Api>,
    Segments(id): Segments<String>,
) -> Result<Json<Value>, ApiError> {
    let id: i64 = id.parse().map_err(|_| ApiError::not_found())?;
    with_profile(api, move |_, profile, conn| {
        // Another profile's playlist does not exist for this one.
        let name = lists::playlists(&conn, profile)
            .map_err(ApiError::internal)?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(ApiError::not_found)?
            .name;
        let items: Vec<_> = lists::entries(&conn, profile, id)
            .map_err(ApiError::internal)?
            .iter()
            .filter_map(|entry| listed_json(&entry.item))
            .collect();
        Ok(Json(json!({
            "active_profile_id": profile.to_string(),
            "name": name,
            "items": items,
        })))
    })
    .await
}

pub fn routes() -> Router<Api> {
    Router::new()
        .route("/library/items", get(browse))
        .route("/library/items/{media_kind}/{media_id}", get(detail))
        .route("/playback/start", post(start))
        .route("/queue", get(queue))
        .route("/queue/entries", post(append))
        .route("/queue/entries/{entry_id}", delete(remove_entry))
        .route("/queue/entries/{entry_id}/position", put(move_entry))
        .route(
            "/favourites",
            get(async |State(api): State<Api>| shelf(api, Shelf::Favourites).await),
        )
        .route(
            "/watchlist",
            get(async |State(api): State<Api>| shelf(api, Shelf::Watchlist).await),
        )
        .route(
            "/favourites/{media_kind}/{media_id}",
            put(
                async |State(api): State<Api>, Segments(item): Segments<(String, String)>| {
                    keep(api, Shelf::Favourites, item, true).await
                },
            )
            .delete(
                async |State(api): State<Api>, Segments(item): Segments<(String, String)>| {
                    keep(api, Shelf::Favourites, item, false).await
                },
            ),
        )
        .route(
            "/watchlist/{media_kind}/{media_id}",
            put(
                async |State(api): State<Api>, Segments(item): Segments<(String, String)>| {
                    keep(api, Shelf::Watchlist, item, true).await
                },
            )
            .delete(
                async |State(api): State<Api>, Segments(item): Segments<(String, String)>| {
                    keep(api, Shelf::Watchlist, item, false).await
                },
            ),
        )
        .route("/playlists", get(playlists))
        .route("/playlists/{playlist_id}", get(playlist))
}
