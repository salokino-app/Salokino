//! Commands of the downloads. An owner manages their own jobs; an admin also
//! sets the folder and limit and may remove anyone's copy.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use super::{DOWNLOADS_EVENT, Downloads, Job, limit, list, owner, save_settings, used};
use crate::{
    auth::{Auth, Permission},
    library::{Library, blocking},
    lists::media::MediaRef,
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    jobs: Vec<Job>,
    /// Of every account.
    used_bytes: u64,
    limit_bytes: u64,
    /// Only given to an admin.
    folder: Option<String>,
}

fn active(library: &Library) -> Result<i64, String> {
    library
        .active_profile()
        .ok_or_else(|| "Choose a profile first.".into())
}

fn overview(
    library: &Library,
    owner: Option<i64>,
    folder: Option<String>,
) -> Result<Overview, String> {
    let conn = library.open()?;
    Ok(Overview {
        jobs: list(&conn, owner)?,
        used_bytes: used(&conn)?,
        limit_bytes: limit(&conn)?,
        folder,
    })
}

fn changed<R: Runtime>(app: &AppHandle<R>) {
    app.state::<Downloads>().wake();
    let _ = app.emit(DOWNLOADS_EVENT, ());
}

#[tauri::command]
pub async fn download_add<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    media: MediaRef,
) -> Result<i64, String> {
    let profile = active(&library)?;
    let id = blocking(&library, move |library| {
        super::add(&library.open()?, profile, media)
    })
    .await?;
    changed(&app);
    Ok(id)
}

/// The downloads of the active profile.
#[tauri::command]
pub async fn download_list(library: State<'_, Library>) -> Result<Overview, String> {
    let profile = active(&library)?;
    blocking(&library, move |library| {
        overview(&library, Some(profile), None)
    })
    .await
}

/// What the library's "Downloaded" filter shows for the active profile.
#[tauri::command]
pub async fn download_offline_videos(library: State<'_, Library>) -> Result<Vec<String>, String> {
    let profile = active(&library)?;
    blocking(&library, move |library| {
        super::offline_videos(&library.open()?, profile)
    })
    .await
}

/// Every account's downloads and the settings, for the admin.
#[tauri::command]
pub async fn download_admin_list<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
) -> Result<Overview, String> {
    let auth = Auth::clone(&auth);
    blocking(&library, move |library| {
        library.authorize(&auth, Permission::ManageDownloads)?;
        let folder = app.state::<Downloads>().folder(&library.open()?)?;
        overview(&library, None, Some(folder.display().to_string()))
    })
    .await
}

#[tauri::command]
pub async fn download_set_settings<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    folder: Option<String>,
    limit_bytes: u64,
) -> Result<(), String> {
    let auth = Auth::clone(&auth);
    blocking(&library, move |library| {
        library.authorize(&auth, Permission::ManageDownloads)?;
        let admin = active(&library)?;
        save_settings(&library.open()?, admin, folder.as_deref(), limit_bytes)
    })
    .await?;
    changed(&app);
    Ok(())
}

/// Runs `work` on a job of the active profile.
async fn on_own_job<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    id: i64,
    work: fn(&rusqlite::Connection, &Downloads, i64) -> Result<(), String>,
) -> Result<(), String> {
    let profile = active(&library)?;
    let handle = app.clone();
    blocking(&library, move |library| {
        let conn = library.open()?;
        if owner(&conn, id)? != profile {
            return Err("This download belongs to another profile.".into());
        }
        work(&conn, &handle.state::<Downloads>(), id)
    })
    .await?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn download_cancel<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    id: i64,
) -> Result<(), String> {
    on_own_job(app, library, id, super::cancel).await
}

#[tauri::command]
pub async fn download_retry<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    id: i64,
) -> Result<(), String> {
    on_own_job(app, library, id, super::retry).await
}

/// Removes a copy: one's own, or anyone's for an admin.
#[tauri::command]
pub async fn download_remove<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    id: i64,
) -> Result<(), String> {
    let auth = Auth::clone(&auth);
    let handle = app.clone();
    blocking(&library, move |library| {
        let conn = library.open()?;
        if Some(owner(&conn, id)?) != library.active_profile() {
            library.authorize(&auth, Permission::ManageDownloads)?;
        }
        super::remove(&conn, &handle.state::<Downloads>(), id)
    })
    .await?;
    changed(&app);
    Ok(())
}
