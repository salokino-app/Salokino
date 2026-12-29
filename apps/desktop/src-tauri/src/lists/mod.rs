//! Favourites, playlists (#76) and the watchlist (#103). Every function acts for one profile and
//! never touches another's rows; the remote API and the queue call the same ones.

pub mod commands;
pub mod media;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Serialize;

use crate::parental::Access;
use media::{Item, MediaKind, MediaRef, Status};

const MAX_NAME_LENGTH: usize = 60;

fn sql(e: rusqlite::Error) -> String {
    e.to_string()
}

/// A profile may only keep what it can see at the time of adding.
fn ensure_visible(conn: &Connection, profile: i64, media: MediaRef) -> Result<(), String> {
    let access = Access::load(conn, profile).map_err(sql)?;
    match media::resolve(conn, access, media).map_err(sql)?.status {
        Status::Missing => Err("This title is no longer in the library.".into()),
        Status::Restricted => Err("This title is not available on this profile.".into()),
        Status::Available | Status::Unavailable => Ok(()),
    }
}

fn items(conn: &Connection, profile: i64, refs: Vec<(String, i64)>) -> rusqlite::Result<Vec<Item>> {
    let access = Access::load(conn, profile)?;
    refs.into_iter()
        .filter_map(|(kind, media_id)| {
            Some(MediaRef {
                media_kind: MediaKind::parse(&kind)?,
                media_id,
            })
        })
        .map(|media| media::resolve(conn, access, media))
        .collect()
}

/// The two lists of single titles; each table holds a title once.
#[derive(Clone, Copy)]
enum Shelf {
    Favourites,
    Watchlist,
}

impl Shelf {
    fn table(self) -> &'static str {
        match self {
            Self::Favourites => "favorite",
            Self::Watchlist => "watchlist",
        }
    }
}

fn shelf(conn: &Connection, shelf: Shelf, profile: i64) -> Result<Vec<Item>, String> {
    let refs = conn
        .prepare(&format!(
            "SELECT media_kind, media_id FROM {} WHERE profile_id = ?1
             ORDER BY created_at DESC, rowid DESC",
            shelf.table()
        ))
        .and_then(|mut stmt| {
            stmt.query_map([profile], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect()
        })
        .map_err(sql)?;
    items(conn, profile, refs).map_err(sql)
}

fn keep(
    conn: &Connection,
    shelf: Shelf,
    profile: i64,
    media: MediaRef,
    keep: bool,
) -> Result<(), String> {
    let table = shelf.table();
    let kind = media.media_kind.as_str();
    if keep {
        ensure_visible(conn, profile, media)?;
        conn.execute(
            &format!(
                "INSERT OR IGNORE INTO {table} (profile_id, media_kind, media_id)
                 VALUES (?1, ?2, ?3)"
            ),
            params![profile, kind, media.media_id],
        )
    } else {
        conn.execute(
            &format!(
                "DELETE FROM {table} WHERE profile_id = ?1 AND media_kind = ?2 AND media_id = ?3"
            ),
            params![profile, kind, media.media_id],
        )
    }
    .map(|_| ())
    .map_err(sql)
}

/// Favourites, newest first.
pub fn favourites(conn: &Connection, profile: i64) -> Result<Vec<Item>, String> {
    shelf(conn, Shelf::Favourites, profile)
}

/// Adds or removes a favourite. Adding twice keeps one.
pub fn set_favourite(
    conn: &Connection,
    profile: i64,
    media: MediaRef,
    favourite: bool,
) -> Result<(), String> {
    keep(conn, Shelf::Favourites, profile, media, favourite)
}

/// The watchlist, newest first (#103).
pub fn watchlist(conn: &Connection, profile: i64) -> Result<Vec<Item>, String> {
    shelf(conn, Shelf::Watchlist, profile)
}

/// Saves a film or a series for later, or removes it. Favourites, playlists and
/// files are left alone.
pub fn set_watchlisted(
    conn: &Connection,
    profile: i64,
    media: MediaRef,
    listed: bool,
) -> Result<(), String> {
    if !matches!(media.media_kind, MediaKind::Film | MediaKind::Series) {
        return Err("Only films and series go on the watchlist.".into());
    }
    keep(conn, Shelf::Watchlist, profile, media, listed)
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub entries: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub entry_id: i64,
    #[serde(flatten)]
    pub item: Item,
}

pub fn playlists(conn: &Connection, profile: i64) -> Result<Vec<Playlist>, String> {
    conn.prepare(
        "SELECT id, name, (SELECT count(*) FROM playlist_entry WHERE playlist_id = playlist.id)
         FROM playlist WHERE profile_id = ?1 ORDER BY name COLLATE NOCASE, id",
    )
    .and_then(|mut stmt| {
        stmt.query_map([profile], |r| {
            Ok(Playlist {
                id: r.get(0)?,
                name: r.get(1)?,
                entries: r.get(2)?,
            })
        })?
        .collect()
    })
    .map_err(sql)
}

/// Another profile's playlist does not exist for this one.
fn owned(conn: &Connection, profile: i64, playlist: i64) -> Result<(), String> {
    conn.query_row(
        "SELECT 1 FROM playlist WHERE id = ?1 AND profile_id = ?2",
        params![playlist, profile],
        |_| Ok(()),
    )
    .optional()
    .map_err(sql)?
    .ok_or_else(|| "This playlist no longer exists.".into())
}

fn checked_name(
    conn: &Connection,
    profile: i64,
    name: &str,
    playlist: Option<i64>,
) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_LENGTH {
        return Err(format!(
            "A playlist name has 1 to {MAX_NAME_LENGTH} characters."
        ));
    }
    let taken: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM playlist
             WHERE profile_id = ?1 AND name = ?2 COLLATE NOCASE AND id IS NOT ?3)",
            params![profile, name, playlist],
            |r| r.get(0),
        )
        .map_err(sql)?;
    if taken {
        return Err(format!("There is already a playlist named \"{name}\"."));
    }
    Ok(name.into())
}

pub fn create_playlist(conn: &Connection, profile: i64, name: &str) -> Result<i64, String> {
    let name = checked_name(conn, profile, name, None)?;
    conn.execute(
        "INSERT INTO playlist (profile_id, name) VALUES (?1, ?2)",
        params![profile, name],
    )
    .map_err(sql)?;
    Ok(conn.last_insert_rowid())
}

pub fn rename_playlist(
    conn: &Connection,
    profile: i64,
    playlist: i64,
    name: &str,
) -> Result<(), String> {
    owned(conn, profile, playlist)?;
    let name = checked_name(conn, profile, name, Some(playlist))?;
    conn.execute(
        "UPDATE playlist SET name = ?2, updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
         WHERE id = ?1",
        params![playlist, name],
    )
    .map(|_| ())
    .map_err(sql)
}

pub fn delete_playlist(conn: &Connection, profile: i64, playlist: i64) -> Result<(), String> {
    owned(conn, profile, playlist)?;
    conn.execute("DELETE FROM playlist WHERE id = ?1", [playlist])
        .map(|_| ())
        .map_err(sql)
}

/// The entries of a playlist, in order.
pub fn entries(conn: &Connection, profile: i64, playlist: i64) -> Result<Vec<Entry>, String> {
    owned(conn, profile, playlist)?;
    let rows: Vec<(i64, String, i64)> = conn
        .prepare(
            "SELECT id, media_kind, media_id FROM playlist_entry
             WHERE playlist_id = ?1 ORDER BY position",
        )
        .and_then(|mut stmt| {
            stmt.query_map([playlist], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect()
        })
        .map_err(sql)?;
    let refs = rows.iter().map(|(_, k, id)| (k.clone(), *id)).collect();
    let items = items(conn, profile, refs).map_err(sql)?;
    Ok(rows
        .into_iter()
        .zip(items)
        .map(|((entry_id, ..), item)| Entry { entry_id, item })
        .collect())
}

/// Appends a playable item; the same item may appear several times.
pub fn add_entry(
    conn: &Connection,
    profile: i64,
    playlist: i64,
    media: MediaRef,
) -> Result<(), String> {
    owned(conn, profile, playlist)?;
    if !media.media_kind.playable() {
        return Err("Only films, episodes, tracks and podcast episodes go in a playlist.".into());
    }
    ensure_visible(conn, profile, media)?;
    conn.execute(
        "INSERT INTO playlist_entry (playlist_id, position, media_kind, media_id)
         SELECT ?1, coalesce(max(position) + 1, 0), ?2, ?3
         FROM playlist_entry WHERE playlist_id = ?1",
        params![playlist, media.media_kind.as_str(), media.media_id],
    )
    .map_err(sql)?;
    touch(conn, playlist)
}

fn touch(conn: &Connection, playlist: i64) -> Result<(), String> {
    conn.execute(
        "UPDATE playlist SET updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
        [playlist],
    )
    .map(|_| ())
    .map_err(sql)
}

/// Removes one entry, or moves it to `position` (from 0), and numbers the
/// others again.
fn rearrange(
    conn: &mut Connection,
    profile: i64,
    playlist: i64,
    entry: i64,
    position: Option<usize>,
) -> Result<(), String> {
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(sql)?;
    owned(&tx, profile, playlist)?;
    let mut order: Vec<i64> = tx
        .prepare("SELECT id FROM playlist_entry WHERE playlist_id = ?1 ORDER BY position")
        .and_then(|mut stmt| stmt.query_map([playlist], |r| r.get(0))?.collect())
        .map_err(sql)?;
    let from = order
        .iter()
        .position(|id| *id == entry)
        .ok_or("This entry is no longer in the playlist.")?;
    order.remove(from);
    match position {
        Some(to) if to > order.len() => return Err("That position is outside the playlist.".into()),
        Some(to) => order.insert(to, entry),
        None => {
            tx.execute("DELETE FROM playlist_entry WHERE id = ?1", [entry])
                .map_err(sql)?;
        }
    }
    // Negative first: positions stay unique at every step.
    tx.execute(
        "UPDATE playlist_entry SET position = -1 - position WHERE playlist_id = ?1",
        [playlist],
    )
    .map_err(sql)?;
    for (position, id) in order.iter().enumerate() {
        tx.execute(
            "UPDATE playlist_entry SET position = ?2 WHERE id = ?1",
            params![id, position as i64],
        )
        .map_err(sql)?;
    }
    touch(&tx, playlist)?;
    tx.commit().map_err(sql)
}

pub fn remove_entry(
    conn: &mut Connection,
    profile: i64,
    playlist: i64,
    entry: i64,
) -> Result<(), String> {
    rearrange(conn, profile, playlist, entry, None)
}

pub fn move_entry(
    conn: &mut Connection,
    profile: i64,
    playlist: i64,
    entry: i64,
    position: usize,
) -> Result<(), String> {
    rearrange(conn, profile, playlist, entry, Some(position))
}

#[cfg(test)]
mod tests;
