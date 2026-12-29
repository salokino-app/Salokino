//! Profile commands of the desktop interface.

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use super::{PROFILE_CHANGED_EVENT, Profile, Role};
use crate::library::Library;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profiles {
    profiles: Vec<Profile>,
    active_id: Option<i64>,
    last_active_id: Option<i64>,
}

fn changed(app: &AppHandle) -> Result<(), String> {
    app.emit(PROFILE_CHANGED_EVENT, ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn profile_list(library: State<'_, Library>) -> Result<Profiles, String> {
    crate::library::blocking(&library, |library| {
        let conn = library.open()?;
        Ok(Profiles {
            profiles: super::list(&conn)?,
            active_id: library.active_profile(),
            last_active_id: super::last_active(&conn)?,
        })
    })
    .await
}

// Synchronous like the player commands: a switch must not be reordered with a
// load or a stop.
#[tauri::command]
pub fn profile_select(app: AppHandle, library: State<'_, Library>, id: i64) -> Result<(), String> {
    let conn = library.open()?;
    super::selectable(&conn, id)?;
    crate::player::switch_active_profile(&app, id)?;
    super::remember_active(&conn, id)?;
    changed(&app)
}

#[tauri::command]
pub async fn profile_create(
    app: AppHandle,
    library: State<'_, Library>,
    name: String,
    role: Role,
) -> Result<Profile, String> {
    let created = crate::library::blocking(&library, move |library| {
        super::create(&mut library.open()?, &name, role)
    })
    .await?;
    changed(&app)?;
    Ok(created)
}

#[tauri::command]
pub async fn profile_update(
    app: AppHandle,
    library: State<'_, Library>,
    id: i64,
    name: String,
    role: Role,
    disabled: bool,
) -> Result<Profile, String> {
    let updated = crate::library::blocking(&library, move |library| {
        let active = library.active_profile();
        super::update(&mut library.open()?, active, id, &name, role, disabled)
    })
    .await?;
    changed(&app)?;
    Ok(updated)
}

#[tauri::command]
pub async fn profile_delete(
    app: AppHandle,
    library: State<'_, Library>,
    id: i64,
) -> Result<(), String> {
    crate::library::blocking(&library, move |library| {
        let active = library.active_profile();
        super::delete(&mut library.open()?, active, id)
    })
    .await?;
    changed(&app)
}
