//! The media library: sources (folders chosen by the user) and the media
//! files found in them, stored in SQLite (ADR-004). Scans run on a background
//! thread and report through the `library-scan` event.

pub mod accessibility;
pub mod appearance;
pub mod browse;
pub mod correct;
pub mod credentials;
mod filename;
pub mod health;
pub mod images;
mod migrations;
pub mod music;
#[cfg(test)]
mod performance;
pub mod podcasts;
mod scan;
pub mod smb_source;
mod tmdb;
pub mod watch;
pub(crate) use filename::{Name, parse as parse_name};

use std::{
    collections::{HashMap, HashSet},
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::{
    auth::{Auth, Client, Permission},
    parental::{Access, Content},
    player::queue::MediaKind,
    profiles::ActiveProfile,
    remote::control::Media,
    secrets::{OsKeyring, Secrets},
};

/// Event emitted while a source is being scanned.
pub const LIBRARY_SCAN_EVENT: &str = "library-scan";

/// Location of the database and the sources being scanned right now.
/// Cloning is cheap and shares the state, so blocking work can move a copy to
/// another thread.
#[derive(Clone)]
pub struct Library {
    db_path: Arc<PathBuf>,
    scanning: Arc<Mutex<HashSet<i64>>>,
    pub(crate) profile: ActiveProfile,
    /// Counts the changes paired phones should reload their lists for.
    revision: Arc<AtomicU64>,
    recognition: Option<Arc<Mutex<tmdb::Client>>>,
    health: Arc<Mutex<HashMap<i64, health::SourceState>>>,
    /// The last failure of a file being read from a share, with its path.
    stream_failure: Arc<Mutex<Option<(String, crate::smb::Error)>>>,
    music: Option<Arc<Mutex<music::enrich::Client>>>,
}

/// Marks a source as being scanned until dropped, even if the scan panics.
struct ScanGuard {
    library: Library,
    source_id: i64,
}

impl Drop for ScanGuard {
    fn drop(&mut self) {
        self.library.scanning().remove(&self.source_id);
    }
}

impl Library {
    pub fn new(db_path: PathBuf) -> Self {
        Self {
            db_path: Arc::new(db_path),
            profile: ActiveProfile::default(),
            revision: Arc::default(),
            recognition: tmdb::Client::from_env().map(|client| Arc::new(Mutex::new(client))),
            music: music::enrich::Client::from_env().map(|client| Arc::new(Mutex::new(client))),
            scanning: Arc::new(Mutex::new(HashSet::new())),
            health: Arc::default(),
            stream_failure: Arc::default(),
        }
    }

    /// Where songs sent by a phone are kept for a while.
    pub(crate) fn received_dir(&self) -> PathBuf {
        self.db_path.with_file_name("received")
    }

    /// Whether `profile` may play what has no rating.
    pub(crate) fn allows_unrated(&self, profile: i64) -> bool {
        self.open().is_ok_and(|conn| {
            Access::load(&conn, profile).is_ok_and(|a| a.allows(Content::Video(None)))
        })
    }

    /// Records that titles or lists changed.
    pub(crate) fn changed(&self) {
        self.revision.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision.load(Ordering::Relaxed)
    }

    /// The sources being scanned; a poisoned lock is still usable.
    fn scanning(&self) -> MutexGuard<'_, HashSet<i64>> {
        self.scanning.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn health(&self) -> MutexGuard<'_, HashMap<i64, health::SourceState>> {
        self.health.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn report_stream_failure(&self, path: String, error: crate::smb::Error) {
        *self
            .stream_failure
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some((path, error));
    }

    pub(crate) fn take_stream_failure(&self) -> Option<(String, crate::smb::Error)> {
        self.stream_failure
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// Opens the database, creating it and applying the migrations if needed.
    /// Each caller gets its own connection; WAL lets readers run during a scan.
    pub(crate) fn open(&self) -> Result<Connection, String> {
        let sql = |e: rusqlite::Error| e.to_string();
        let mut conn = Connection::open(self.db_path.as_path()).map_err(sql)?;
        conn.busy_timeout(Duration::from_secs(5)).map_err(sql)?;
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(sql)?;
        conn.pragma_update(None, "foreign_keys", true)
            .map_err(sql)?;
        migrations::migrate(&mut conn).map_err(sql)?;
        Ok(conn)
    }

    /// Refuses the desktop interface unless its admin session allows
    /// `permission`.
    pub(crate) fn authorize(&self, auth: &Auth, permission: Permission) -> Result<i64, String> {
        Ok(auth.authorize(&self.open()?, Client::Tv, self.active_profile(), permission)?)
    }

    /// What the active profile may see, with the connection it was read on.
    /// Without an active profile the request is refused.
    pub(crate) fn access(&self) -> Result<(Connection, Access), String> {
        let profile = self.active_profile().ok_or("Choose a profile first.")?;
        let conn = self.open()?;
        let access = Access::load(&conn, profile).map_err(|e| e.to_string())?;
        Ok((conn, access))
    }

    /// How the remote API names the playing file: by its library reference
    /// when it has one, never by its path.
    pub(crate) fn remote_media(&self, path: &str) -> Media {
        let found = self.open().ok().and_then(|conn| media_of(&conn, path));
        let stem = Path::new(path)
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (id, title, media_type) = match found {
            Some((id, title, media_type)) => (Some(id.to_string()), title, media_type),
            None => (None, None, None),
        };
        Media {
            origin: "library",
            // A file of the videos folder that is not in a source has no reference.
            media_kind: id
                .as_ref()
                .map(|_| video_kind(media_type.as_deref(), Path::new(path)).as_str()),
            media_id: id,
            title: title.unwrap_or(stem),
        }
    }

    /// Whether each source can be read right now: a local folder is looked at,
    /// a share has the state last seen by the monitor (#59).
    pub(crate) fn source_status(&self) -> Vec<(i64, &'static str)> {
        let sources = || -> rusqlite::Result<Vec<(i64, String)>> {
            self.open()
                .map_err(|_| rusqlite::Error::InvalidQuery)?
                .prepare("SELECT id, path FROM source ORDER BY id")?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect()
        };
        sources()
            .unwrap_or_default()
            .into_iter()
            .map(|(id, path)| {
                let share = path.starts_with(crate::smb::URL_PREFIX);
                let state = match self.source_state(id) {
                    Some(state) if share => state,
                    _ if Path::new(&path).is_dir() => health::SourceState::Online,
                    _ => health::SourceState::Offline,
                };
                let status = match state {
                    health::SourceState::Online => "online",
                    health::SourceState::Offline => "offline",
                    health::SourceState::Refused => "credentials_refused",
                    health::SourceState::ShareNotFound => "share_not_found",
                };
                (id, status)
            })
            .collect()
    }

    /// Tells whether `path` is a file stored in the library, so the player
    /// accepts it.
    pub fn contains_file(&self, path: &str) -> bool {
        self.open()
            .is_ok_and(|conn| matches!(file_in(&conn, path), Ok(Some(_))))
    }
}

/// Whether a video is a film or an episode: by its match, else by its name.
pub(crate) fn video_kind(media_type: Option<&str>, path: &Path) -> MediaKind {
    match media_type {
        Some("movie") => MediaKind::Film,
        Some("episode") => MediaKind::Episode,
        _ if matches!(filename::parse(path), Some(filename::Name::Episode { .. })) => {
            MediaKind::Episode
        }
        _ => MediaKind::Film,
    }
}

/// The id, recognised title and type of the video at `path`.
fn media_of(conn: &Connection, path: &str) -> Option<(i64, Option<String>, Option<String>)> {
    let mut sources = conn.prepare("SELECT id, path FROM source").ok()?;
    let roots: Vec<(i64, String)> = sources
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .ok()?
        .flatten()
        .collect();
    roots.into_iter().find_map(|(source, root)| {
        let relative = Path::new(path).strip_prefix(root).ok()?.to_str()?;
        conn.query_row(
            "SELECT m.id, d.title, d.media_type FROM media_file m
             LEFT JOIN media_metadata d ON d.file_id = m.id
             WHERE m.source_id = ?1 AND m.path = ?2",
            params![source, relative],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .ok()
    })
}

/// Looks `path` up among the files of the sources that hold it, with one
/// lookup on the `(source_id, path)` index per candidate source. Returns the
/// file id and its kind.
pub(crate) fn file_in(conn: &Connection, path: &str) -> rusqlite::Result<Option<(i64, String)>> {
    let mut stmt = conn.prepare("SELECT id, path FROM source")?;
    for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (source, root) = row?;
        let Some(relative) = Path::new(path)
            .strip_prefix(&root)
            .ok()
            .and_then(Path::to_str)
        else {
            continue;
        };
        let found = conn
            .query_row(
                "SELECT id, kind FROM media_file WHERE source_id = ?1 AND path = ?2",
                params![source, relative],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if found.is_some() {
            return Ok(found);
        }
    }
    Ok(None)
}

/// Runs blocking work (SQLite, disk) off the main thread.
pub(crate) async fn blocking<T: Send + 'static>(
    library: &State<'_, Library>,
    work: impl FnOnce(Library) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let library = Library::clone(library);
    tauri::async_runtime::spawn_blocking(move || work(library))
        .await
        .map_err(|e| e.to_string())?
}

/// Creates the managed [`Library`] in the app data folder.
pub fn init(app: &AppHandle) -> Result<(), String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // Managed even when the first open fails, so commands report the error
    // instead of panicking on a missing state.
    app.manage(Library::new(dir.join("library.db")));
    app.manage(Auth::default());
    app.manage(Secrets::new(Arc::new(OsKeyring), dir.join("vault.json")));
    app.state::<Library>().open().map(|_| ())
}

/// A source with the number of media files it holds.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceInfo {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub media_count: i64,
    pub last_scanned_at: Option<String>,
    /// Whether a scan of the source is running right now.
    pub scanning: bool,
    /// Whether a login is saved for this source.
    pub has_credential: bool,
}

/// A media file of the library, with its absolute path.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaItem {
    pub id: i64,
    pub source_id: i64,
    pub path: String,
    pub kind: String,
    pub size_bytes: i64,
    pub title: String,
    pub year: Option<i32>,
    pub summary: Option<String>,
    pub age_rating: Option<u8>,
    pub certification: Option<String>,
    pub certification_region: Option<String>,
    pub poster_path: Option<PathBuf>,
}

/// Payload of [`LIBRARY_SCAN_EVENT`].
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ScanEvent {
    source_id: i64,
    /// `progress`, `done` or `error`.
    state: &'static str,
    /// Media files found so far.
    scanned: usize,
    report: Option<scan::ScanReport>,
    message: Option<String>,
}

fn source_info(library: &Library, conn: &Connection, id: i64) -> Result<SourceInfo, String> {
    let scanning = library.scanning().contains(&id);
    conn.query_row(
        "SELECT s.id, s.name, s.path, s.last_scanned_at,
                (SELECT count(*) FROM media_file m WHERE m.source_id = s.id),
                EXISTS(SELECT 1 FROM source_credential c WHERE c.source_id = s.id)
         FROM source s WHERE s.id = ?1",
        [id],
        |r| {
            Ok(SourceInfo {
                id: r.get(0)?,
                name: r.get(1)?,
                path: r.get(2)?,
                last_scanned_at: r.get(3)?,
                media_count: r.get(4)?,
                has_credential: r.get(5)?,
                scanning,
            })
        },
    )
    .map_err(|e| e.to_string())
}

/// Whether the file at a library path can be asked for. A file on a share is
/// only known to be missing once it is opened.
pub(crate) fn is_available(path: &str) -> bool {
    path.starts_with(crate::smb::URL_PREFIX) || Path::new(path).is_file()
}

/// Starts a scan of `source_id` on a background thread.
fn start_scan<R: Runtime>(
    app: &AppHandle<R>,
    library: &Library,
    source_id: i64,
    region: Option<String>,
) -> Result<(), String> {
    if !library.scanning().insert(source_id) {
        return Err("this source is already being scanned".into());
    }
    let guard = ScanGuard {
        library: library.clone(),
        source_id,
    };
    let app = app.clone();
    thread::spawn(move || {
        let library = guard.library.clone();
        let emit = |event: ScanEvent| {
            let _ = app.emit(LIBRARY_SCAN_EVENT, event);
        };
        // Shown at once, since a small folder may never reach a progress step.
        emit(ScanEvent {
            source_id,
            state: "progress",
            scanned: 0,
            report: None,
            message: None,
        });
        let result = catch_unwind(AssertUnwindSafe(|| {
            let mut progress = |scanned| {
                emit(ScanEvent {
                    source_id,
                    state: "progress",
                    scanned,
                    report: None,
                    message: None,
                });
            };
            library.open().and_then(|mut conn| {
                let report = match smb_source::location(&conn, source_id)? {
                    Some(location) => smb_source::scan(
                        &mut conn,
                        &app.state::<Secrets>(),
                        source_id,
                        &location,
                        &mut progress,
                    ),
                    None => scan::scan_source(&mut conn, source_id, &mut progress),
                }?;
                music::index_source(&library, source_id)?;
                Ok(report)
            })
        }))
        .unwrap_or_else(|_| Err("the scan stopped unexpectedly".into()));
        let succeeded = result.is_ok();
        drop(guard);
        library.changed();
        if succeeded {
            library.set_source_state(&app, source_id, health::SourceState::Online);
        } else {
            health::check(&app, source_id, None);
        }
        emit(match result {
            Ok(report) => ScanEvent {
                source_id,
                state: "done",
                scanned: report.total,
                report: Some(report),
                message: None,
            },
            Err(message) => ScanEvent {
                source_id,
                state: "error",
                scanned: 0,
                report: None,
                message: Some(message),
            },
        });
        if succeeded && let Some(worker) = &library.recognition {
            let mut client = worker.lock().unwrap_or_else(PoisonError::into_inner);
            if let Err(e) = recognise_source(
                &library,
                source_id,
                region.as_deref().unwrap_or("US"),
                &mut client,
            ) {
                // Transport errors can contain the API key in the URL.
                eprintln!(
                    "library recognition interrupted for source {source_id} ({})",
                    if e.is::<ureq::Error>() {
                        "HTTP error"
                    } else {
                        "metadata error"
                    }
                );
            }
            library.changed();
            let _ = app.emit("library-metadata", source_id);
        }
        if succeeded && let Some(worker) = &library.music {
            let mut client = worker.lock().unwrap_or_else(PoisonError::into_inner);
            let result = library
                .open()
                .and_then(|conn| client.run(&conn, &images::dir(&library)));
            if let Err(error) = result {
                eprintln!("music enrichment interrupted for source {source_id}: {error}");
            }
            library.changed();
            let _ = app.emit("library-metadata", source_id);
        }
    });
    Ok(())
}

/// Lists the sources.
#[tauri::command]
pub async fn library_sources(
    library: State<'_, Library>,
    auth: State<'_, Auth>,
) -> Result<Vec<SourceInfo>, String> {
    let auth = Auth::clone(&auth);
    blocking(&library, move |library| {
        library.authorize(&auth, Permission::ManageSources)?;
        let conn = library.open()?;
        let ids: Vec<i64> = conn
            .prepare("SELECT id FROM source ORDER BY name, id")
            .and_then(|mut stmt| stmt.query_map([], |r| r.get(0))?.collect())
            .map_err(|e| e.to_string())?;
        ids.into_iter()
            .map(|id| source_info(&library, &conn, id))
            .collect()
    })
    .await
}

/// Checks and stores a new source; returns its id.
fn insert_source(conn: &Connection, name: &str, path: &str) -> Result<i64, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("the source needs a name".into());
    }
    if !Path::new(path).is_absolute() {
        return Err(format!("the folder path must be absolute: {path}"));
    }
    let folder = Path::new(path)
        .canonicalize()
        .ok()
        .filter(|folder| folder.is_dir())
        .ok_or_else(|| format!("not a folder: {path}"))?;
    if folder.parent().is_none() {
        return Err(format!(
            "a drive or filesystem root cannot be a source, choose a folder inside it: {path}"
        ));
    }
    let folder = folder
        .to_str()
        .ok_or("the folder path is not valid Unicode")?;
    let mut stmt = conn
        .prepare("SELECT name, path FROM source")
        .map_err(|e| e.to_string())?;
    let sources: Vec<(String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .and_then(|rows| rows.collect())
        .map_err(|e| e.to_string())?;
    for (existing, root) in sources {
        let root = Path::new(&root);
        if root == Path::new(folder) {
            return Err(format!("this folder is already the source \"{existing}\""));
        }
        // Nested folders would list the same files twice.
        if Path::new(folder).starts_with(root) {
            return Err(format!("this folder is inside the source \"{existing}\""));
        }
        if root.starts_with(folder) {
            return Err(format!("this folder contains the source \"{existing}\""));
        }
    }
    conn.execute(
        "INSERT INTO source (name, path) VALUES (?1, ?2)",
        [name, folder],
    )
    .map_err(|e| e.to_string())?;
    Ok(conn.last_insert_rowid())
}

/// Adds a local folder as a source and scans it in the background.
#[tauri::command]
pub async fn library_add_source<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    name: String,
    path: String,
    region: Option<String>,
) -> Result<SourceInfo, String> {
    let auth = Auth::clone(&auth);
    blocking(&library, move |library| {
        library.authorize(&auth, Permission::ManageSources)?;
        let conn = library.open()?;
        let id = insert_source(&conn, &name, &path)?;
        start_scan(&app, &library, id, region)?;
        source_info(&library, &conn, id)
    })
    .await
}

/// Scans a source again to pick up added, modified and removed files.
#[tauri::command]
pub async fn library_rescan_source<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    source_id: i64,
    region: Option<String>,
) -> Result<(), String> {
    let auth = Auth::clone(&auth);
    blocking(&library, move |library| {
        library.authorize(&auth, Permission::ManageSources)?;
        source_info(&library, &library.open()?, source_id)?;
        start_scan(&app, &library, source_id, region)
    })
    .await
}

/// Removes a source and its media from the library. Files stay on the disk.
#[tauri::command]
pub async fn library_remove_source(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    auth: State<'_, Auth>,
    source_id: i64,
) -> Result<(), String> {
    let secrets = Secrets::clone(&secrets);
    let auth = Auth::clone(&auth);
    blocking(&library, move |library| {
        library.authorize(&auth, Permission::ManageSources)?;
        let conn = library.open()?;
        // Held until the DELETE is done, so a scan cannot start in between.
        let scanning = library.scanning();
        if scanning.contains(&source_id) {
            return Err("wait for the scan to finish before removing this source".into());
        }
        // The cascade would drop the reference and orphan the secret.
        credentials::delete(&conn, &secrets, source_id).map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM source WHERE id = ?1", [source_id])
            .map_err(|e| e.to_string())?;
        library.changed();
        Ok(())
    })
    .await
}

/// Lists the media files of the library, optionally of one kind
/// (`video` or `audio`), sorted by path.
#[tauri::command]
pub async fn library_media(
    library: State<'_, Library>,
    kind: Option<String>,
) -> Result<Vec<MediaItem>, String> {
    blocking(&library, move |library| {
        let (conn, access) = library.access()?;
        let mut items = list_media(&library, kind)?;
        items.retain(|item| access.allows_path(&conn, &item.path).unwrap_or(false));
        Ok(items)
    })
    .await
}

fn list_media(library: &Library, kind: Option<String>) -> Result<Vec<MediaItem>, String> {
    let conn = library.open()?;
    let mut stmt = conn
        .prepare(
            "SELECT m.id, m.source_id, s.path, m.path, m.kind, m.size_bytes,
                    d.title, d.year, d.summary, d.certification, d.certification_region, d.poster_name, d.age_rating
             FROM media_file m JOIN source s ON s.id = m.source_id
             LEFT JOIN media_metadata d ON d.file_id = m.id
             WHERE ?1 IS NULL OR m.kind = ?1
             ORDER BY m.path, m.id",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([kind], |r| {
            let root: String = r.get(2)?;
            let relative: String = r.get(3)?;
            Ok(MediaItem {
                id: r.get(0)?,
                source_id: r.get(1)?,
                title: r.get::<_, Option<String>>(6)?.unwrap_or_else(|| {
                    Path::new(&relative)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                }),
                year: r.get(7)?,
                age_rating: r.get(12)?,
                summary: r.get(8)?,
                certification: r.get(9)?,
                certification_region: r.get(10)?,
                poster_path: r
                    .get::<_, Option<String>>(11)?
                    .filter(|s| tmdb::valid_poster(s))
                    .map(|s| library.db_path.with_file_name("posters").join(s)),
                path: Path::new(&root).join(relative).display().to_string(),
                kind: r.get(4)?,
                size_bytes: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
}

struct VideoFile {
    id: i64,
    source_id: i64,
    root: String,
    relative: String,
}

fn recognise_source(
    library: &Library,
    source_id: i64,
    region: &str,
    client: &mut tmdb::Client,
) -> tmdb::Result<()> {
    let conn = library.open()?;
    // Release the read cursor before network I/O so scans can checkpoint WAL.
    let files = conn
        .prepare(
            "SELECT m.id, s.path, m.path FROM media_file m JOIN source s ON s.id=m.source_id
         WHERE s.id=?1 AND m.kind='video'
         AND m.id NOT IN (SELECT file_id FROM media_correction) ORDER BY m.id",
        )?
        .query_map([source_id], |r| {
            Ok(VideoFile {
                id: r.get(0)?,
                source_id,
                root: r.get(1)?,
                relative: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let posters = library.db_path.with_file_name("posters");
    for file in files {
        if let Some(name) = filename::parse(&Path::new(&file.root).join(&file.relative))
            && let Err(error) = client.recognise(&conn, &file, name, region, &posters)
        {
            // Missing episodes are local to one file. Stop on service failures
            // (including rate limits) and retry outstanding work on rescan.
            if !matches!(
                error.downcast_ref::<ureq::Error>(),
                Some(ureq::Error::StatusCode(404))
            ) {
                return Err(error);
            }
        }
    }
    Ok(())
}

/// Whether the active profile may see one of the titles using this poster.
fn poster_allowed(library: &Library, path: &Path) -> Result<bool, String> {
    let (conn, access) = library.access()?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let ages: Vec<Option<u8>> = conn
        .prepare("SELECT age_rating FROM media_metadata WHERE poster_name = ?1")
        .and_then(|mut stmt| stmt.query_map([name], |r| r.get(0))?.collect())
        .map_err(|e| e.to_string())?;
    // A cached picture no title uses any more counts as unrated.
    Ok(access.allows(Content::Video(None))
        || ages
            .into_iter()
            .any(|age| access.allows(Content::Video(age))))
}

/// Serves a cached poster without giving the webview general filesystem access.
/// `tile` asks for a smaller copy: the webview keeps every picture it shows
/// decoded, at the size it was received.
#[tauri::command]
pub async fn library_poster(
    library: State<'_, Library>,
    path: PathBuf,
    tile: Option<bool>,
) -> Result<tauri::ipc::Response, String> {
    blocking(&library, move |library| {
        if path.parent() != Some(&library.db_path.with_file_name("posters"))
            || !path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(tmdb::valid_poster)
        {
            return Err("invalid poster path".into());
        }
        if !poster_allowed(&library, &path).map_err(|e| e.to_string())? {
            return Err("This picture is not available on this profile.".into());
        }
        if tile == Some(true) {
            images::thumbnail(&path)
        } else {
            std::fs::read(path)
        }
        .map(tauri::ipc::Response::new)
        .map_err(|e| e.to_string())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_child_never_receives_restricted_titles_in_any_listing() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::new(dir.path().join("library.db"));
        let mut conn = library.open().unwrap();
        for name in ["Alex", "Kim"] {
            crate::profiles::create(&mut conn, name, crate::profiles::Role::Viewer, Some("1234"))
                .unwrap();
        }
        let root = dir.path().to_str().unwrap();
        conn.execute("INSERT INTO source (name, path) VALUES ('TV', ?1)", [root])
            .unwrap();
        for (id, age) in [(1, Some(7)), (2, Some(18)), (3, None::<u8>)] {
            let name = format!("Show S01E0{id}.mp4");
            std::fs::write(dir.path().join(&name), []).unwrap();
            conn.execute(
                "INSERT INTO media_file (id, source_id, path, kind, size_bytes, modified_at)
                 VALUES (?1, 1, ?2, 'video', 0, '')",
                params![id, name],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO media_metadata
                 (file_id, tmdb_id, media_type, title, age_rating, poster_name)
                 VALUES (?1, ?1, 'episode', 'Secret ' || ?1, ?2, ?1 || '.jpg')",
                params![id, age],
            )
            .unwrap();
        }
        let episode = |n| {
            dir.path()
                .join(format!("Show S01E0{n}.mp4"))
                .display()
                .to_string()
        };
        // The admin watched the restricted episode; the child finished the first.
        library.profile.set(1);
        let posters = dir.path().join("posters");
        conn.execute_batch("UPDATE profile SET role = 'viewer' WHERE id = 2")
            .unwrap();
        let rules = crate::parental::Rules {
            max_age_rating: 7,
            allow_explicit: false,
        };
        crate::parental::set(&mut conn, 1, 2, rules, Some("2580")).unwrap();
        library.profile.set(2);
        let mut session = watch::Session::begin(&library, &episode(1), false).unwrap();
        session.duration = Some(1_000_000);
        session.position = 990_000;
        session.sampled = true;
        session.save(&library, true).unwrap();
        // Watched before the profile got its rules.
        conn.execute_batch(&format!(
            "INSERT INTO playback_item (id, path) VALUES (50, '{}');
             INSERT INTO watch_progress VALUES (2,'video',50,40000,NULL,'in_progress','z');",
            episode(2)
        ))
        .unwrap();

        let (mut reader, access) = library.access().unwrap();
        for text in [None, Some("secret")] {
            let query = serde_json::from_value(serde_json::json!({ "text": text })).unwrap();
            let rows = browse::browse(&mut reader, &posters, query, access).unwrap();
            let rows = serde_json::to_value(rows).unwrap();
            assert_eq!(rows.as_array().unwrap().len(), 1);
            assert_eq!(rows[0]["title"], "Secret 1");
        }
        assert!(poster_allowed(&library, &posters.join("1.jpg")).unwrap());
        assert!(!poster_allowed(&library, &posters.join("2.jpg")).unwrap());
        assert!(!poster_allowed(&library, &posters.join("3.jpg")).unwrap());
        assert!(!poster_allowed(&library, &posters.join("gone.jpg")).unwrap());
        let view = serde_json::to_value(watch::watch_view(&library, 2).unwrap()).unwrap();
        assert!(!view.to_string().contains("S01E02"), "{view}");
        assert!(
            watch::autoplay_candidate(&library, 2, &episode(1))
                .unwrap_err()
                .contains("No next")
        );
    }

    fn conn() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        migrations::migrate(&mut conn).unwrap();
        conn
    }

    #[test]
    fn adds_the_canonical_folder() {
        let dir = tempfile::tempdir().unwrap();
        let conn = conn();
        let id = insert_source(&conn, " Films ", dir.path().to_str().unwrap()).unwrap();
        let (name, path): (String, String) = conn
            .query_row("SELECT name, path FROM source WHERE id = ?1", [id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(name, "Films");
        assert_eq!(Path::new(&path), dir.path().canonicalize().unwrap());
    }

    #[test]
    fn refuses_a_missing_folder_a_file_and_an_empty_name() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        std::fs::write(&file, b"x").unwrap();
        let conn = conn();
        let missing = dir.path().join("missing");
        assert!(insert_source(&conn, "A", missing.to_str().unwrap()).is_err());
        assert!(insert_source(&conn, "A", file.to_str().unwrap()).is_err());
        assert!(insert_source(&conn, "  ", dir.path().to_str().unwrap()).is_err());
    }

    #[test]
    fn refuses_a_relative_path() {
        let conn = conn();
        for path in [".", "..", "some/folder"] {
            let error = insert_source(&conn, "A", path).unwrap_err();
            assert!(error.contains("absolute"), "{error}");
        }
    }

    #[test]
    fn refuses_a_filesystem_root() {
        let root = std::env::current_dir()
            .unwrap()
            .ancestors()
            .last()
            .unwrap()
            .to_path_buf();
        let error = insert_source(&conn(), "Root", root.to_str().unwrap()).unwrap_err();
        assert!(error.contains("root"), "{error}");
    }

    #[test]
    fn refuses_a_folder_already_registered_even_through_a_dot_segment() {
        let dir = tempfile::tempdir().unwrap();
        let conn = conn();
        insert_source(&conn, "A", dir.path().to_str().unwrap()).unwrap();
        let same = dir.path().join(".");
        let error = insert_source(&conn, "B", same.to_str().unwrap()).unwrap_err();
        assert!(error.contains("already"), "{error}");
    }

    #[test]
    fn refuses_a_folder_inside_or_around_a_source() {
        let dir = tempfile::tempdir().unwrap();
        let inner = dir.path().join("Films");
        let sibling = dir.path().join("Films2");
        std::fs::create_dir_all(&inner).unwrap();
        std::fs::create_dir_all(&sibling).unwrap();
        let conn = conn();
        insert_source(&conn, "Inner", inner.to_str().unwrap()).unwrap();
        let error = insert_source(&conn, "Outer", dir.path().to_str().unwrap()).unwrap_err();
        assert!(error.contains("contains"), "{error}");
        let deeper = inner.join("Sub");
        std::fs::create_dir_all(&deeper).unwrap();
        let error = insert_source(&conn, "Deep", deeper.to_str().unwrap()).unwrap_err();
        assert!(error.contains("inside"), "{error}");
        // A name sharing a prefix is not nested.
        insert_source(&conn, "Sibling", sibling.to_str().unwrap()).unwrap();
    }

    #[test]
    fn only_library_files_are_accepted() {
        let dir = tempfile::tempdir().unwrap();
        let conn = conn();
        let id = insert_source(&conn, "A", dir.path().to_str().unwrap()).unwrap();
        conn.execute(
            "INSERT INTO media_file (source_id, path, kind, size_bytes, modified_at)
             VALUES (?1, 'Films/a.mkv', 'video', 1, '2000-01-01T00:00:00Z')",
            [id],
        )
        .unwrap();
        let root: String = conn
            .query_row("SELECT path FROM source", [], |r| r.get(0))
            .unwrap();
        let inside = Path::new(&root).join("Films/a.mkv");
        assert!(file_in(&conn, inside.to_str().unwrap()).unwrap().is_some());
        let other = Path::new(&root).join("Films/b.mkv");
        assert!(file_in(&conn, other.to_str().unwrap()).unwrap().is_none());
        let escape = Path::new(&root).join("Films/../../etc/passwd");
        assert!(file_in(&conn, escape.to_str().unwrap()).unwrap().is_none());
    }

    #[test]
    fn a_panicking_scan_still_releases_the_source() {
        let library = Library::new(PathBuf::from("unused.db"));
        library.scanning().insert(7);
        let guard = ScanGuard {
            library: library.clone(),
            source_id: 7,
        };
        let _ = std::thread::spawn(move || {
            let _guard = guard;
            panic!("scan failed");
        })
        .join();
        assert!(!library.scanning().contains(&7));
    }
}
