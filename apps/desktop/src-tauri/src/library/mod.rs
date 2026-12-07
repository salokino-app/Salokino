//! The media library: sources (folders chosen by the user) and the media
//! files found in them, stored in SQLite (ADR-004). Scans run on a background
//! thread and report through the `library-scan` event.

mod migrations;
mod scan;

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::Mutex,
    thread,
    time::Duration,
};

use rusqlite::Connection;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

/// Event emitted while a source is being scanned.
pub const LIBRARY_SCAN_EVENT: &str = "library-scan";

/// Location of the database and the sources being scanned right now.
pub struct Library {
    db_path: PathBuf,
    scanning: Mutex<HashSet<i64>>,
}

impl Library {
    pub fn new(db_path: PathBuf) -> Self {
        Self {
            db_path,
            scanning: Mutex::new(HashSet::new()),
        }
    }

    /// Opens the database, creating it and applying the migrations if needed.
    /// Each caller gets its own connection; WAL lets readers run during a scan.
    fn open(&self) -> Result<Connection, String> {
        let sql = |e: rusqlite::Error| e.to_string();
        let mut conn = Connection::open(&self.db_path).map_err(sql)?;
        conn.busy_timeout(Duration::from_secs(5)).map_err(sql)?;
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(sql)?;
        conn.pragma_update(None, "foreign_keys", true)
            .map_err(sql)?;
        migrations::migrate(&mut conn).map_err(sql)?;
        Ok(conn)
    }

    /// Tells whether `path` is a file stored in the library, so the player
    /// accepts it.
    pub fn contains_file(&self, path: &str) -> bool {
        let Ok(conn) = self.open() else { return false };
        let Ok(mut stmt) = conn
            .prepare("SELECT s.path, m.path FROM media_file m JOIN source s ON s.id = m.source_id")
        else {
            return false;
        };
        let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        else {
            return false;
        };
        rows.flatten()
            .any(|(root, relative)| Path::new(&root).join(relative) == Path::new(path))
    }
}

/// Creates the managed [`Library`] in the app data folder.
pub fn init(app: &AppHandle) -> Result<(), String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // Managed even when the first open fails, so commands report the error
    // instead of panicking on a missing state.
    app.manage(Library::new(dir.join("library.db")));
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

fn source_info(conn: &Connection, id: i64) -> Result<SourceInfo, String> {
    conn.query_row(
        "SELECT s.id, s.name, s.path, s.last_scanned_at,
                (SELECT count(*) FROM media_file m WHERE m.source_id = s.id)
         FROM source s WHERE s.id = ?1",
        [id],
        |r| {
            Ok(SourceInfo {
                id: r.get(0)?,
                name: r.get(1)?,
                path: r.get(2)?,
                last_scanned_at: r.get(3)?,
                media_count: r.get(4)?,
            })
        },
    )
    .map_err(|e| e.to_string())
}

/// Starts a scan of `source_id` on a background thread.
fn start_scan(app: &AppHandle, library: &Library, source_id: i64) -> Result<(), String> {
    if !library.scanning.lock().unwrap().insert(source_id) {
        return Err("this source is already being scanned".into());
    }
    let app = app.clone();
    thread::spawn(move || {
        let library = app.state::<Library>();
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
        let result = library.open().and_then(|mut conn| {
            scan::scan_source(&mut conn, source_id, &mut |scanned| {
                emit(ScanEvent {
                    source_id,
                    state: "progress",
                    scanned,
                    report: None,
                    message: None,
                });
            })
        });
        library.scanning.lock().unwrap().remove(&source_id);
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
    });
    Ok(())
}

/// Lists the sources.
#[tauri::command]
pub fn library_sources(library: State<Library>) -> Result<Vec<SourceInfo>, String> {
    let conn = library.open()?;
    let ids: Vec<i64> = conn
        .prepare("SELECT id FROM source ORDER BY name, id")
        .and_then(|mut stmt| stmt.query_map([], |r| r.get(0))?.collect())
        .map_err(|e| e.to_string())?;
    ids.into_iter().map(|id| source_info(&conn, id)).collect()
}

/// Adds a local folder as a source and scans it in the background.
#[tauri::command]
pub fn library_add_source(
    app: AppHandle,
    library: State<Library>,
    name: String,
    path: String,
) -> Result<SourceInfo, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("the source needs a name".into());
    }
    if !Path::new(&path).is_dir() {
        return Err(format!("not a folder: {path}"));
    }
    let conn = library.open()?;
    conn.execute(
        "INSERT INTO source (name, path) VALUES (?1, ?2)",
        [name, path.as_str()],
    )
    .map_err(|e| e.to_string())?;
    let id = conn.last_insert_rowid();
    start_scan(&app, &library, id)?;
    source_info(&conn, id)
}

/// Scans a source again to pick up added, modified and removed files.
#[tauri::command]
pub fn library_rescan_source(
    app: AppHandle,
    library: State<Library>,
    source_id: i64,
) -> Result<(), String> {
    source_info(&library.open()?, source_id)?;
    start_scan(&app, &library, source_id)
}

/// Removes a source and its media from the library. Files stay on the disk.
#[tauri::command]
pub fn library_remove_source(library: State<Library>, source_id: i64) -> Result<(), String> {
    if library.scanning.lock().unwrap().contains(&source_id) {
        return Err("wait for the scan to finish before removing this source".into());
    }
    library
        .open()?
        .execute("DELETE FROM source WHERE id = ?1", [source_id])
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Lists the media files of the library, optionally of one kind
/// (`video` or `audio`), sorted by path.
#[tauri::command]
pub fn library_media(
    library: State<Library>,
    kind: Option<String>,
) -> Result<Vec<MediaItem>, String> {
    let conn = library.open()?;
    let mut stmt = conn
        .prepare(
            "SELECT m.id, m.source_id, s.path, m.path, m.kind, m.size_bytes
             FROM media_file m JOIN source s ON s.id = m.source_id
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
                path: Path::new(&root).join(relative).display().to_string(),
                kind: r.get(4)?,
                size_bytes: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
}
