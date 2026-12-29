//! Favourites and playlists of the active profile.

use rusqlite::Connection;
use tauri::State;

use super::{Entry, Playlist, media::Item, media::MediaRef};
use crate::library::{Library, blocking};

/// Runs `work` for the profile active when the command was received.
async fn run<T: Send + 'static>(
    library: State<'_, Library>,
    work: impl FnOnce(&mut Connection, i64) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let profile = library.active_profile().ok_or("Choose a profile first.")?;
    blocking(&library, move |library| work(&mut library.open()?, profile)).await
}

/// [`run`] for a change, which paired phones hear about.
async fn write<T: Send + 'static>(
    library: State<'_, Library>,
    work: impl FnOnce(&mut Connection, i64) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let changes = library.inner().clone();
    let done = run(library, work).await?;
    changes.changed();
    Ok(done)
}

#[tauri::command]
pub async fn favourites_list(library: State<'_, Library>) -> Result<Vec<Item>, String> {
    run(library, |conn, profile| super::favourites(conn, profile)).await
}

#[tauri::command]
pub async fn favourite_set(
    library: State<'_, Library>,
    media: MediaRef,
    favourite: bool,
) -> Result<(), String> {
    write(library, move |conn, profile| {
        super::set_favourite(conn, profile, media, favourite)
    })
    .await
}

#[tauri::command]
pub async fn watchlist_list(library: State<'_, Library>) -> Result<Vec<Item>, String> {
    run(library, |conn, profile| super::watchlist(conn, profile)).await
}

#[tauri::command]
pub async fn watchlist_set(
    library: State<'_, Library>,
    media: MediaRef,
    listed: bool,
) -> Result<(), String> {
    write(library, move |conn, profile| {
        super::set_watchlisted(conn, profile, media, listed)
    })
    .await
}

#[tauri::command]
pub async fn playlists_list(library: State<'_, Library>) -> Result<Vec<Playlist>, String> {
    run(library, |conn, profile| super::playlists(conn, profile)).await
}

#[tauri::command]
pub async fn playlist_create(library: State<'_, Library>, name: String) -> Result<i64, String> {
    write(library, move |conn, profile| {
        super::create_playlist(conn, profile, &name)
    })
    .await
}

#[tauri::command]
pub async fn playlist_rename(
    library: State<'_, Library>,
    playlist_id: i64,
    name: String,
) -> Result<(), String> {
    write(library, move |conn, profile| {
        super::rename_playlist(conn, profile, playlist_id, &name)
    })
    .await
}

#[tauri::command]
pub async fn playlist_delete(library: State<'_, Library>, playlist_id: i64) -> Result<(), String> {
    write(library, move |conn, profile| {
        super::delete_playlist(conn, profile, playlist_id)
    })
    .await
}

#[tauri::command]
pub async fn playlist_entries(
    library: State<'_, Library>,
    playlist_id: i64,
) -> Result<Vec<Entry>, String> {
    run(library, move |conn, profile| {
        super::entries(conn, profile, playlist_id)
    })
    .await
}

#[tauri::command]
pub async fn playlist_add(
    library: State<'_, Library>,
    playlist_id: i64,
    media: MediaRef,
) -> Result<(), String> {
    write(library, move |conn, profile| {
        super::add_entry(conn, profile, playlist_id, media)
    })
    .await
}

#[tauri::command]
pub async fn playlist_remove_entry(
    library: State<'_, Library>,
    playlist_id: i64,
    entry_id: i64,
) -> Result<(), String> {
    write(library, move |conn, profile| {
        super::remove_entry(conn, profile, playlist_id, entry_id)
    })
    .await
}

#[tauri::command]
pub async fn playlist_move_entry(
    library: State<'_, Library>,
    playlist_id: i64,
    entry_id: i64,
    position: usize,
) -> Result<(), String> {
    write(library, move |conn, profile| {
        super::move_entry(conn, profile, playlist_id, entry_id, position)
    })
    .await
}
