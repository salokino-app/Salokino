//! Commands of the manager, admin only, and of the home tiles.
use std::path::PathBuf;

use media_core::extensions::{Attribution, SourcePage};
use serde_json::{Map, Value};
use tauri::{AppHandle, Emitter, Runtime, State};

use super::{
    CHANGED_EVENT, CatalogItem, Extensions, Installed, Preview, SeriesAnswer, Source, Widget,
};
use crate::{
    auth::{Auth, Permission},
    library::Library,
    player,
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
pub async fn extension_sources(
    library: State<'_, Library>,
    extensions: State<'_, Extensions>,
) -> Result<Vec<Source>, String> {
    require_profile(&library)?;
    run(&extensions, |e| e.sources()).await
}

#[tauri::command]
pub async fn extension_source_list(
    library: State<'_, Library>,
    extensions: State<'_, Extensions>,
    id: String,
    query: Option<String>,
    cursor: Option<String>,
) -> Result<SourcePage, String> {
    require_profile(&library)?;
    run(&extensions, move |e| {
        e.source_list(&id, query.as_deref(), cursor.as_deref())
    })
    .await
}

/// Resolves an item and plays it. The interface never provides the address:
/// only what the extension returned, after the host's checks, is opened.
/// Returns the attribution to show.
#[tauri::command]
pub async fn extension_source_play(
    app: AppHandle,
    library: State<'_, Library>,
    extensions: State<'_, Extensions>,
    id: String,
    item: String,
) -> Result<Attribution, String> {
    require_profile(&library)?;
    let profile = library.active_profile();
    let request = player::load_request();
    let (source, wanted) = (id.clone(), item.clone());
    let link = run(&extensions, move |e| e.source_resolve(&source, &wanted)).await?;
    // The viewer may have stopped, started something else or left meanwhile.
    if library.active_profile() != profile || player::load_request() != request {
        return Ok(link.attribution);
    }
    player::load_remote(&app, &remote_key(&id, &item), &link.url, link.age_rating)?;
    Ok(link.attribution)
}

/// What an item of a source is called in progress and history.
fn remote_key(id: &str, item: &str) -> String {
    format!("extension:{id}/{item}")
}

#[tauri::command]
pub async fn extension_series_info(
    library: State<'_, Library>,
    extensions: State<'_, Extensions>,
    path: String,
) -> Result<SeriesAnswer, String> {
    require_profile(&library)?;
    run(&extensions, move |e| e.series_info(&path)).await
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
