//! The queue: one transfer at a time, on its own thread.

use std::{
    fs,
    io::Write,
    path::Path,
    thread,
    time::{Duration, Instant},
};

use rusqlite::{OptionalExtension, params};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tokio::sync::watch;

use super::{
    DOWNLOADS_EVENT, Downloads, MediaKind, MediaRef, delete_files, file_name, limit, resource, sql,
    sweep,
    transfer::{self, Failure, From, Sink},
    used,
};
use crate::{
    library::{Library, credentials},
    parental::Access,
    secrets::Secrets,
    smb::{self, Location},
};

/// Jobs left running by the previous run failed with it.
pub(super) fn recover(library: &Library, downloads: &Downloads) -> Result<(), String> {
    let conn = library.open()?;
    conn.execute(
        "UPDATE download_job SET status = 'failed', done_bytes = 0,
             error = 'Interrupted when the application closed.',
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
         WHERE status = 'downloading'",
        [],
    )
    .map_err(sql)?;
    sweep(&conn, downloads)
}

/// Recovers from the previous run and works through the queue.
pub fn start<R: Runtime>(app: AppHandle<R>) {
    thread::spawn(move || {
        let library = app.state::<Library>();
        let downloads = app.state::<Downloads>();
        if let Err(error) = recover(&library, &downloads) {
            eprintln!("recovering the downloads: {error}");
        }
        let Some(woken) = downloads.woken.lock().ok().and_then(|mut w| w.take()) else {
            return;
        };
        loop {
            match run_next(&app) {
                Ok(true) => {}
                Ok(false) => {
                    if woken.recv().is_err() {
                        break;
                    }
                }
                Err(error) => {
                    eprintln!("downloading: {error}");
                    thread::sleep(Duration::from_secs(5));
                }
            }
        }
    });
}

struct Queued {
    id: i64,
    profile: i64,
    item: MediaRef,
    source_id: Option<i64>,
    path: String,
}

/// Where the bytes of a job come from, checked again as rules and sources may
/// have changed since it was queued.
fn origin(library: &Library, secrets: &Secrets, job: &Queued) -> Result<From, String> {
    let conn = library.open()?;
    let access = Access::load(&conn, job.profile).map_err(sql)?;
    let current = resource(&conn, access, job.item)?;
    if current.path != job.path {
        return Err("The original has moved; download it again from its page.".into());
    }
    let Some(source) = job.source_id else {
        return Ok(From::Web(job.path.clone()));
    };
    let location = Location::parse(&job.path)
        .filter(|_| job.path.starts_with(smb::URL_PREFIX))
        .ok_or("The address of this file is not valid.")?;
    let login = credentials::load(&conn, secrets, source).map_err(|e| e.to_string())?;
    Ok(From::Share { location, login })
}

/// Transfers the oldest queued job; tells whether there was one.
pub(super) fn run_next<R: Runtime>(app: &AppHandle<R>) -> Result<bool, String> {
    let library = app.state::<Library>();
    let downloads = app.state::<Downloads>();
    let conn = library.open()?;
    let job = conn
        .query_row(
            "SELECT id, profile_id, media_kind, media_id, source_id, source_path
             FROM download_job WHERE status = 'queued' ORDER BY updated_at, id LIMIT 1",
            [],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, Option<i64>>(4)?,
                    r.get::<_, String>(5)?,
                ))
            },
        )
        .optional()
        .map_err(sql)?;
    let Some((id, profile, kind, media_id, source_id, path)) = job else {
        return Ok(false);
    };
    let job = Queued {
        id,
        profile,
        item: MediaRef {
            media_kind: MediaKind::parse(&kind).ok_or("unknown media kind")?,
            media_id,
        },
        source_id,
        path,
    };
    let folder = downloads.folder(&conn)?;
    let local = folder.join(file_name(job.id, &job.path));
    let (cancel, mut cancelled) = watch::channel(false);
    *downloads.running() = Some((job.id, cancel));
    // Claimed only if still queued: it may have been cancelled meanwhile.
    let claimed = conn
        .execute(
            "UPDATE download_job SET status = 'downloading', local_path = ?2,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
             WHERE id = ?1 AND status = 'queued'",
            params![job.id, local.to_str().ok_or("invalid folder")?],
        )
        .map_err(sql)?;
    if claimed == 0 {
        return Ok(true);
    }
    let _ = app.emit(DOWNLOADS_EVENT, ());

    let room = limit(&conn)?.saturating_sub(used(&conn)?);
    let result = copy(app, &job, &folder, &local, room, &mut cancelled);
    *downloads.running() = None;
    finish(&library, job.id, &local, result)?;
    let _ = app.emit(DOWNLOADS_EVENT, ());
    Ok(true)
}

/// Writes into `<local>.part`, then publishes it under its final name.
fn copy<R: Runtime>(
    app: &AppHandle<R>,
    job: &Queued,
    folder: &Path,
    local: &Path,
    room: u64,
    cancelled: &mut watch::Receiver<bool>,
) -> Result<u64, Failure> {
    let library = app.state::<Library>();
    let from = origin(&library, &app.state::<Secrets>(), job).map_err(Failure::Failed)?;
    let unwritable =
        |e: std::io::Error| Failure::Failed(format!("The download folder cannot be written: {e}"));
    fs::create_dir_all(folder).map_err(unwritable)?;
    let part = local.with_file_name(format!(
        "{}.part",
        local.file_name().unwrap_or_default().to_string_lossy()
    ));
    let mut file = fs::File::create(&part).map_err(unwritable)?;
    let conn = library.open().map_err(Failure::Failed)?;
    let mut saved = Instant::now();
    let mut progress = |done: u64, total: u64| {
        if done == 0 || saved.elapsed() >= Duration::from_millis(500) {
            saved = Instant::now();
            let _ = conn.execute(
                "UPDATE download_job SET done_bytes = ?2, total_bytes = nullif(?3, 0)
                 WHERE id = ?1 AND status = 'downloading'",
                params![job.id, done as i64, total as i64],
            );
            let _ = app.emit(DOWNLOADS_EVENT, ());
        }
    };
    let mut sink = Sink {
        file: &mut file,
        room,
        done: 0,
        progress: &mut progress,
    };
    tauri::async_runtime::block_on(transfer::run(from, &mut sink, cancelled))?;
    let done = sink.done;
    file.flush()
        .and_then(|()| file.sync_all())
        .map_err(|e| Failure::Failed(format!("The file could not be saved: {e}")))?;
    drop(file);
    fs::rename(&part, local)
        .map_err(|e| Failure::Failed(format!("The file could not be saved: {e}")))?;
    Ok(done)
}

/// Records how the job ended. A job cancelled or removed meanwhile keeps its
/// state, and nothing of it stays on disk.
fn finish(
    library: &Library,
    id: i64,
    local: &Path,
    result: Result<u64, Failure>,
) -> Result<(), String> {
    let conn = library.open()?;
    let changed = match &result {
        Ok(size) => conn.execute(
            "UPDATE download_job SET status = 'complete', done_bytes = ?2, total_bytes = ?2,
                 completed_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
                 updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
             WHERE id = ?1 AND status = 'downloading'",
            params![id, *size as i64],
        ),
        Err(failure) => {
            let (status, error) = match failure {
                Failure::Cancelled => ("cancelled", None),
                Failure::Failed(message) => ("failed", Some(message.as_str())),
            };
            conn.execute(
                "UPDATE download_job SET status = ?2, done_bytes = 0, error = ?3,
                     updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
                 WHERE id = ?1 AND status = 'downloading'",
                params![id, status, error],
            )
        }
    }
    .map_err(sql)?;
    if (result.is_err() || changed == 0)
        && let Some(local) = local.to_str()
    {
        delete_files(local);
    }
    Ok(())
}
