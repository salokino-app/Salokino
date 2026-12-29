//! Commands of the manager, admin only, and of the home tiles.
use std::path::PathBuf;

use serde_json::{Map, Value};
use tauri::{AppHandle, Emitter, Runtime, State};

use super::{CHANGED_EVENT, CatalogItem, Extensions, Installed, Preview, Widget};
use crate::{
    auth::{Auth, Permission},
    library::Library,
};

/// Runs `work` off the main thread: it reads files, compiles and calls guests.
async fn run<T: Send + 'static>(
    extensions: &Extensions,
    work: impl FnOnce(Extensions) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let extensions = extensions.clone();
    tauri::async_runtime::spawn_blocking(move || work(extensions))
        .await
        .map_err(|e| e.to_string())?
}

/// Like [`run`], refused unless the desktop's admin session may manage
/// extensions. `work` receives the admin's profile.
async fn manage<T: Send + 'static>(
    library: &Library,
    auth: &Auth,
    extensions: &Extensions,
    work: impl FnOnce(Extensions, i64) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let (library, auth) = (library.clone(), auth.clone());
    run(extensions, move |extensions| {
        library.authorize(&auth, Permission::ManageExtensions)?;
        let admin = library.active_profile().ok_or("Choose a profile first.")?;
        work(extensions, admin)
    })
    .await
}

fn changed<R: Runtime>(app: &AppHandle<R>) {
    // The command succeeded; a lost notification only delays the home screen.
    let _ = app.emit(CHANGED_EVENT, "");
}

#[tauri::command]
pub async fn extension_list(
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    extensions: State<'_, Extensions>,
) -> Result<Vec<Installed>, String> {
    manage(&library, &auth, &extensions, |e, _| e.list()).await
}

#[tauri::command]
pub async fn extension_catalog(
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    extensions: State<'_, Extensions>,
    folder: PathBuf,
) -> Result<Vec<CatalogItem>, String> {
    manage(&library, &auth, &extensions, move |e, _| e.catalog(&folder)).await
}

#[tauri::command]
pub async fn extension_inspect_file(
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    extensions: State<'_, Extensions>,
    path: PathBuf,
) -> Result<Preview, String> {
    manage(&library, &auth, &extensions, move |e, _| {
        e.inspect_file(&path)
    })
    .await
}

#[tauri::command]
pub async fn extension_inspect_listed(
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    extensions: State<'_, Extensions>,
    folder: PathBuf,
    file: String,
) -> Result<Preview, String> {
    manage(&library, &auth, &extensions, move |e, _| {
        e.inspect_listed(&folder, &file)
    })
    .await
}

#[tauri::command]
pub async fn extension_install<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    extensions: State<'_, Extensions>,
    sha256: String,
    approved: Vec<String>,
) -> Result<String, String> {
    let message = manage(&library, &auth, &extensions, move |e, admin| {
        e.install(&sha256, &approved, admin)
    })
    .await?;
    changed(&app);
    Ok(message)
}

#[tauri::command]
pub async fn extension_set_enabled<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    extensions: State<'_, Extensions>,
    id: String,
    enabled: bool,
) -> Result<String, String> {
    let message = manage(&library, &auth, &extensions, move |e, _| {
        e.set_enabled(&id, enabled)
    })
    .await?;
    changed(&app);
    Ok(message)
}

#[tauri::command]
pub async fn extension_configure<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    extensions: State<'_, Extensions>,
    id: String,
    values: Map<String, Value>,
) -> Result<String, String> {
    let message = manage(&library, &auth, &extensions, move |e, _| {
        e.configure(&id, values)
    })
    .await?;
    changed(&app);
    Ok(message)
}

#[tauri::command]
pub async fn extension_uninstall<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    extensions: State<'_, Extensions>,
    id: String,
) -> Result<String, String> {
    let message = manage(&library, &auth, &extensions, move |e, _| e.uninstall(&id)).await?;
    changed(&app);
    Ok(message)
}

fn require_profile(library: &Library) -> Result<(), String> {
    library
        .active_profile()
        .map(drop)
        .ok_or_else(|| "Choose a profile first.".into())
}

#[tauri::command]
pub async fn extension_widgets(
    library: State<'_, Library>,
    extensions: State<'_, Extensions>,
) -> Result<Vec<Widget>, String> {
    require_profile(&library)?;
    run(&extensions, |e| e.widgets()).await
}

#[tauri::command]
pub async fn extension_widget_action(
    library: State<'_, Library>,
    extensions: State<'_, Extensions>,
    id: String,
    action: String,
) -> Result<Widget, String> {
    require_profile(&library)?;
    run(&extensions, move |e| e.widget_action(&id, &action)).await
}

#[tauri::command]
pub async fn extension_artwork(
    library: State<'_, Library>,
    extensions: State<'_, Extensions>,
    id: String,
    url: String,
) -> Result<tauri::ipc::Response, String> {
    require_profile(&library)?;
    run(&extensions, move |e| e.artwork(&id, &url))
        .await
        .map(tauri::ipc::Response::new)
}
