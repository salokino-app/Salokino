//! Corrections of recognised media by an admin (#60): choosing another TMDB
//! title, or typing the information. Recognition leaves a corrected file alone,
//! so a correction survives restarts, rescans and provider refreshes.

use std::{
    error::Error,
    path::{Path, PathBuf},
};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use super::{
    Library, VideoFile, blocking, filename,
    tmdb::{self, Candidate, Catalogue},
};
use crate::{
    auth::{Auth, Permission},
    parental::AGE_LEVELS,
};

/// Fields an admin can type, as recorded in `media_correction.edited`.
const FIELDS: [&str; 4] = ["title", "year", "summary", "age rating"];

fn sql(e: rusqlite::Error) -> String {
    e.to_string()
}

/// The provenance shown with a title, from its metadata and correction rows.
pub(super) fn provenance(
    tmdb_id: Option<i64>,
    chosen: Option<bool>,
    edited: Option<String>,
) -> Option<&'static str> {
    let edited = edited.is_some_and(|e| !e.is_empty());
    Some(match (tmdb_id?, chosen.unwrap_or(false), edited) {
        (0, ..) => "Information entered by an admin",
        (_, _, true) => "Information from TMDB, edited by an admin",
        (_, true, false) => "Information from TMDB, match chosen by an admin",
        _ => "Information from TMDB",
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Correction {
    file_name: String,
    title: Option<String>,
    year: Option<i32>,
    summary: Option<String>,
    age_rating: Option<u8>,
    certification: Option<String>,
    certification_region: Option<String>,
    provenance: Option<&'static str>,
    /// Fields typed by an admin.
    edited: Vec<String>,
    corrected: bool,
    /// Guesses from the file name, to start a search from.
    search_title: String,
    season: Option<u16>,
    episode: Option<u16>,
    /// Whether TMDB can be searched.
    can_search: bool,
}

fn video(conn: &Connection, id: i64) -> Result<VideoFile, String> {
    conn.query_row(
        "SELECT s.id, s.path, m.path FROM media_file m JOIN source s ON s.id = m.source_id
         WHERE m.id = ?1 AND m.kind = 'video'",
        [id],
        |r| {
            Ok(VideoFile {
                id,
                source_id: r.get(0)?,
                root: r.get(1)?,
                relative: r.get(2)?,
            })
        },
    )
    .optional()
    .map_err(sql)?
    .ok_or_else(|| "This video is no longer in the library.".into())
}

fn parsed(file: &VideoFile) -> Option<filename::Name> {
    filename::parse(&Path::new(&file.root).join(&file.relative))
}

fn get(conn: &Connection, id: i64, can_search: bool) -> Result<Correction, String> {
    let file = video(conn, id)?;
    let relative = Path::new(&file.relative);
    let file_name = relative.file_name().unwrap_or_default().to_string_lossy();
    let stem = relative.file_stem().unwrap_or_default().to_string_lossy();
    let (search_title, season, episode) = match parsed(&file) {
        Some(filename::Name::Film { title, .. }) => (title, None, None),
        Some(filename::Name::Episode {
            title,
            season,
            episode,
        }) => (title, Some(season), Some(episode)),
        None => (stem.replace(['.', '_'], " "), None, None),
    };
    let mut correction = conn
        .query_row(
            "SELECT d.title, d.year, d.summary, d.age_rating, d.certification,
                    d.certification_region, d.tmdb_id, c.chosen_match, c.edited,
                    c.file_id IS NOT NULL
             FROM media_file m LEFT JOIN media_metadata d ON d.file_id = m.id
             LEFT JOIN media_correction c ON c.file_id = m.id WHERE m.id = ?1",
            [id],
            |r| {
                let edited: Option<String> = r.get(8)?;
                Ok(Correction {
                    title: r.get(0)?,
                    year: r.get(1)?,
                    summary: r.get(2)?,
                    age_rating: r.get(3)?,
                    certification: r.get(4)?,
                    certification_region: r.get(5)?,
                    provenance: provenance(r.get(6)?, r.get(7)?, edited.clone()),
                    edited: edited
                        .unwrap_or_default()
                        .split(',')
                        .filter(|f| !f.is_empty())
                        .map(str::to_owned)
                        .collect(),
                    corrected: r.get(9)?,
                    file_name: String::new(),
                    search_title: String::new(),
                    season,
                    episode,
                    can_search,
                })
            },
        )
        .map_err(sql)?;
    correction.file_name = file_name.into_owned();
    correction.search_title = search_title;
    Ok(correction)
}

fn record(
    conn: &Connection,
    id: i64,
    admin: i64,
    chosen: bool,
    edited: &str,
) -> Result<(), String> {
    conn.execute(
        "INSERT OR REPLACE INTO media_correction
         (file_id, chosen_match, edited, updated_by_profile_id) VALUES (?1, ?2, ?3, ?4)",
        params![id, chosen, edited, admin],
    )
    .map(|_| ())
    .map_err(sql)
}

/// Transport errors can contain the API key in the URL, so none is passed on.
fn provider_error(error: &(dyn Error + 'static)) -> String {
    match error.downcast_ref::<ureq::Error>() {
        Some(ureq::Error::StatusCode(404)) => "TMDB has no such title or episode.".into(),
        _ => "TMDB could not be reached. Try again later.".into(),
    }
}

/// Gives the file the TMDB title the admin chose. Earlier typed values
/// described another title and are dropped.
#[allow(clippy::too_many_arguments)]
fn choose(
    conn: &Connection,
    client: &mut tmdb::Client,
    posters: &Path,
    admin: i64,
    id: i64,
    tmdb_id: i64,
    episode: Option<(u16, u16)>,
    region: &str,
) -> Result<(), String> {
    let file = video(conn, id)?;
    let applied = client.apply(conn, &file, tmdb_id, episode, region, posters, true);
    // A missing picture does not undo a choice whose text was stored.
    let stored: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM media_metadata WHERE file_id = ?1
             AND media_type = ?2 AND title IS NOT NULL)",
            params![
                id,
                if episode.is_some() {
                    "episode"
                } else {
                    "movie"
                }
            ],
            |r| r.get(0),
        )
        .map_err(sql)?;
    match applied {
        Err(error) if !(stored && error.downcast_ref::<ureq::Error>().is_some()) => {
            Err(provider_error(error.as_ref()))
        }
        _ => record(conn, id, admin, true, ""),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Edit {
    title: String,
    year: Option<i32>,
    summary: Option<String>,
    age_rating: Option<u8>,
}

/// Stores typed values, keeping the match, and remembers which fields changed.
fn save(conn: &mut Connection, admin: i64, id: i64, edit: Edit) -> Result<(), String> {
    let title = edit.title.trim();
    if title.is_empty() || title.chars().count() > 200 {
        return Err("A title has 1 to 200 characters.".into());
    }
    if edit.year.is_some_and(|y| !(1870..=2200).contains(&y)) {
        return Err("The year is not valid.".into());
    }
    if edit.age_rating.is_some_and(|a| !AGE_LEVELS.contains(&a)) {
        return Err("The age level is 0, 7, 12, 16 or 18.".into());
    }
    let summary = edit
        .summary
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let tx = conn.transaction().map_err(sql)?;
    let file = video(&tx, id)?;
    let before = get(&tx, id, false)?;
    let changed = [
        before.title.as_deref() != Some(title),
        before.year != edit.year,
        before.summary.as_deref() != summary,
        before.age_rating != edit.age_rating,
    ];
    let edited: Vec<&str> = FIELDS
        .into_iter()
        .zip(changed)
        .filter(|(field, changed)| *changed || before.edited.iter().any(|e| e == field))
        .map(|(field, _)| field)
        .collect();
    let media_type = match parsed(&file) {
        Some(filename::Name::Episode { .. }) => "episode",
        _ => "movie",
    };
    tx.execute(
        "INSERT INTO media_metadata (file_id, tmdb_id, media_type, title, year, summary, age_rating)
         VALUES (?1, 0, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(file_id) DO UPDATE SET title = excluded.title, year = excluded.year,
         summary = excluded.summary, age_rating = excluded.age_rating",
        params![id, media_type, title, edit.year, summary, edit.age_rating],
    )
    .map_err(sql)?;
    // The provider's label no longer explains a rating typed by hand.
    if changed[3] {
        tx.execute(
            "UPDATE media_metadata SET certification = NULL, certification_region = NULL
             WHERE file_id = ?1",
            [id],
        )
        .map_err(sql)?;
    }
    let chosen: bool = tx
        .query_row(
            "SELECT chosen_match FROM media_correction WHERE file_id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(sql)?
        .unwrap_or(false);
    record(&tx, id, admin, chosen, &edited.join(","))?;
    tx.commit().map_err(sql)
}

/// Drops the correction and recognises the file again from its name.
fn reset(
    conn: &Connection,
    client: Option<&mut tmdb::Client>,
    posters: &Path,
    id: i64,
    region: &str,
) -> Result<(), String> {
    let file = video(conn, id)?;
    conn.execute("DELETE FROM media_correction WHERE file_id = ?1", [id])
        .map_err(sql)?;
    conn.execute("DELETE FROM media_metadata WHERE file_id = ?1", [id])
        .map_err(sql)?;
    if let (Some(client), Some(name)) = (client, parsed(&file)) {
        client
            .recognise(conn, &file, name, region, posters)
            .map_err(|e| provider_error(e.as_ref()))?;
    }
    Ok(())
}

/// Runs admin work on the database, off the main thread.
async fn admin<T: Send + 'static>(
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    work: impl FnOnce(&mut Connection, PathBuf, i64) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let auth = Auth::clone(&auth);
    blocking(&library, move |library| {
        let admin = library.authorize(&auth, Permission::ManageSettings)?;
        let posters = library.db_path.with_file_name("posters");
        work(&mut library.open()?, posters, admin)
    })
    .await
}

fn client() -> Result<tmdb::Client, String> {
    tmdb::Client::from_env()
        .ok_or_else(|| "TMDB is not configured: set TMDB_API_KEY to search.".into())
}

fn announce_change<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    app.state::<Library>().changed();
    app.emit("library-metadata", ()).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn correction_get(
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    file_id: i64,
) -> Result<Correction, String> {
    admin(library, auth, move |conn, _, _| {
        get(conn, file_id, client().is_ok())
    })
    .await
}

#[tauri::command]
pub async fn correction_search(
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    catalogue: Catalogue,
    query: String,
    year: Option<i32>,
) -> Result<Vec<Candidate>, String> {
    admin(library, auth, move |conn, _, _| {
        if query.trim().is_empty() {
            return Err("Type a title to search for.".into());
        }
        client()?
            .candidates(conn, catalogue, query.trim(), year)
            .map_err(|e| provider_error(e.as_ref()))
    })
    .await
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn correction_choose<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    file_id: i64,
    tmdb_id: i64,
    season: Option<u16>,
    episode: Option<u16>,
    region: String,
) -> Result<(), String> {
    admin(library, auth, move |conn, posters, admin| {
        let episode = season.zip(episode);
        choose(
            conn,
            &mut client()?,
            &posters,
            admin,
            file_id,
            tmdb_id,
            episode,
            &region,
        )
    })
    .await?;
    announce_change(&app)
}

#[tauri::command]
pub async fn correction_save<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    file_id: i64,
    edit: Edit,
) -> Result<(), String> {
    admin(library, auth, move |conn, _, admin| {
        save(conn, admin, file_id, edit)
    })
    .await?;
    announce_change(&app)
}

#[tauri::command]
pub async fn correction_reset<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    file_id: i64,
    region: String,
) -> Result<(), String> {
    admin(library, auth, move |conn, posters, _| {
        reset(conn, client().ok().as_mut(), &posters, file_id, &region)
    })
    .await?;
    announce_change(&app)
}

#[cfg(test)]
mod tests;
