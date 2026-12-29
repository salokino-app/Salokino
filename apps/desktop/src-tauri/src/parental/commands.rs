//! Parental settings, changed by an admin only.

use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use super::Rules;
use crate::{
    auth::{self, Auth, AuthError, Client, Permission},
    library::Library,
    profiles::PROFILE_CHANGED_EVENT,
    secrets::Zeroizing,
};

fn changed<R: Runtime>(app: &AppHandle<R>) -> Result<(), AuthError> {
    app.state::<Library>().changed();
    app.emit(PROFILE_CHANGED_EVENT, ())
        .map_err(|e| AuthError::Storage(e.to_string()))
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn parental_set<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    profile_id: i64,
    max_age_rating: u8,
    allow_explicit: bool,
    pin: Option<String>,
) -> Result<(), AuthError> {
    let pin = pin.map(Zeroizing::new);
    auth::commands::run(&library, &auth, move |auth, mut conn, active| {
        let admin = auth.authorize(&conn, Client::Tv, active, Permission::ManageSettings)?;
        let rules = Rules {
            max_age_rating,
            allow_explicit,
        };
        let pin = pin.as_ref().map(|p| p.as_str());
        super::set(&mut conn, admin, profile_id, rules, pin).map_err(AuthError::Invalid)
    })
    .await?;
    changed(&app)
}

#[tauri::command]
pub async fn parental_remove<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    profile_id: i64,
) -> Result<(), AuthError> {
    auth::commands::run(&library, &auth, move |auth, mut conn, active| {
        auth.authorize(&conn, Client::Tv, active, Permission::ManageSettings)?;
        super::remove(&mut conn, profile_id).map_err(AuthError::Invalid)
    })
    .await?;
    changed(&app)
}
