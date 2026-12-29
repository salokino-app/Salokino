//! Profile commands of the desktop interface.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use super::{PROFILE_CHANGED_EVENT, Profile, Role};
use crate::{
    auth::{self, Auth, AuthError, Client, Permission},
    downloads::Downloads,
    library::Library,
    secrets::Zeroizing,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profiles {
    profiles: Vec<Profile>,
    active_id: Option<i64>,
    last_active_id: Option<i64>,
    /// Child profile whose parental PIN is needed to open another one.
    exit_from: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Created {
    profile: Profile,
    /// Shown once, for an admin.
    recovery_code: Option<String>,
}

fn changed<R: Runtime>(app: &AppHandle<R>) -> Result<(), AuthError> {
    app.emit(PROFILE_CHANGED_EVENT, ())
        .map_err(|e| AuthError::Storage(e.to_string()))
}

#[tauri::command]
pub async fn profile_list(library: State<'_, Library>) -> Result<Profiles, String> {
    crate::library::blocking(&library, |library| {
        let conn = library.open()?;
        Ok(Profiles {
            profiles: super::list(&conn)?,
            active_id: library.active_profile(),
            last_active_id: super::last_active(&conn)?,
            exit_from: super::guard(&conn, library.active_profile())?,
        })
    })
    .await
}

/// The only way to change the active profile: checks the parental PIN of a
/// child profile being left and the PIN of the target, saves and stops
/// playback, ends admin sessions and notifies.
pub async fn switch(
    app: &AppHandle,
    id: i64,
    pin: Option<String>,
    exit_pin: Option<String>,
) -> Result<(), AuthError> {
    let pin = pin.map(Zeroizing::new);
    let exit_pin = exit_pin.map(Zeroizing::new);
    let library = app.state::<Library>().inner().clone();
    let auth = app.state::<Auth>().inner().clone();
    let target = library.clone();
    let switching = auth::commands::run(&library, &auth, move |auth, conn, active| {
        super::selectable(&conn, id).map_err(AuthError::Invalid)?;
        // Selecting the active profile again succeeds (api-reference.md).
        if active == Some(id) {
            return Ok(false);
        }
        if let Some(child) = super::guard(&conn, active).map_err(AuthError::Storage)?
            && child != id
        {
            auth.check_exit(&conn, child, exit_pin.as_ref().map(|p| p.as_str()))?;
        }
        auth.check_entry(&conn, id, pin.as_ref().map(|p| p.as_str()))?;
        Ok(true)
    })
    .await?;
    if !switching {
        return Ok(());
    }
    crate::player::switch_active_profile(app, id).map_err(AuthError::Storage)?;
    auth.sign_out_all();
    super::remember_active(&target.open().map_err(AuthError::Storage)?, id)
        .map_err(AuthError::Storage)?;
    changed(app)
}

#[tauri::command]
pub async fn profile_select(
    app: AppHandle,
    id: i64,
    pin: Option<String>,
    exit_pin: Option<String>,
) -> Result<(), AuthError> {
    switch(&app, id, pin, exit_pin).await
}

#[tauri::command]
pub async fn profile_create<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    name: String,
    role: Role,
    pin: Option<String>,
) -> Result<Created, AuthError> {
    let pin = pin.map(Zeroizing::new);
    let created = auth::commands::run(&library, &auth, move |auth, mut conn, active| {
        // The first launch has nobody to authorize: it creates the first admin.
        if !super::list(&conn).map_err(AuthError::Storage)?.is_empty() {
            auth.authorize(&conn, Client::Tv, active, Permission::ManageProfiles)?;
        }
        let pin = pin.as_ref().map(|p| p.as_str());
        let (profile, recovery_code) =
            super::create(&mut conn, &name, role, pin).map_err(AuthError::Invalid)?;
        Ok(Created {
            profile,
            recovery_code,
        })
    })
    .await?;
    changed(&app)?;
    Ok(created)
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn profile_update<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    id: i64,
    name: String,
    role: Role,
    disabled: bool,
) -> Result<Profile, AuthError> {
    let updated = auth::commands::run(&library, &auth, move |auth, mut conn, active| {
        auth.authorize(&conn, Client::Tv, active, Permission::ManageProfiles)?;
        let updated = super::update(&mut conn, active, id, &name, role, disabled)
            .map_err(AuthError::Invalid)?;
        if updated.role != Role::Admin || updated.is_disabled {
            auth.sign_out_profile(id);
        }
        Ok(updated)
    })
    .await?;
    changed(&app)?;
    Ok(updated)
}

#[tauri::command]
pub async fn profile_delete<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    id: i64,
) -> Result<(), AuthError> {
    auth::commands::run(&library, &auth, move |auth, mut conn, active| {
        auth.authorize(&conn, Client::Tv, active, Permission::ManageProfiles)?;
        super::delete(&mut conn, active, id).map_err(AuthError::Invalid)?;
        auth.sign_out_profile(id);
        Ok(())
    })
    .await?;
    // The cascade dropped their download jobs: delete the copies too.
    if let Some(downloads) = app.try_state::<Downloads>()
        && let Ok(conn) = library.open()
    {
        let _ = crate::downloads::sweep(&conn, &downloads);
    }
    changed(&app)
}
