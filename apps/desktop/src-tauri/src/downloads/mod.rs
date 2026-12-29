//! Offline downloads (#81, offline-downloads.md): jobs that copy a file of a
//! share or a podcast enclosure into a managed folder. Rust owns the queue, the
//! files, the limit and who may do what; only a complete copy is ever played.

pub mod commands;
mod transfer;
mod worker;

use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError, mpsc},
};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use tokio::sync::watch;

use crate::{
    library::Library,
    lists::media::{self, MediaKind, MediaRef, Status},
    parental::Access,
    smb,
};

pub use worker::start;

/// Event telling the interface to read the downloads again.
pub const DOWNLOADS_EVENT: &str = "downloads-changed";

const FOLDER_SETTING: &str = "downloads.folder";
const LIMIT_SETTING: &str = "downloads.max_bytes";
/// The storage limit until an admin sets one.
pub const DEFAULT_LIMIT: u64 = 20 * 1024 * 1024 * 1024;
/// Managed files are named `salokino-dl-<job>.<extension>`, so that nothing
/// else in the folder is ever touched.
const PREFIX: &str = "salokino-dl-";

/// The state shared by the commands and the worker.
pub struct Downloads {
    default_folder: PathBuf,
    /// The job being transferred and the way to stop it.
    running: Mutex<Option<(i64, watch::Sender<bool>)>>,
    wake: mpsc::Sender<()>,
    woken: Mutex<Option<mpsc::Receiver<()>>>,
}

impl Downloads {
    pub fn new(default_folder: PathBuf) -> Self {
        let (wake, woken) = mpsc::channel();
        Self {
            default_folder,
            running: Mutex::default(),
            wake,
            woken: Mutex::new(Some(woken)),
        }
    }

    fn running(&self) -> MutexGuard<'_, Option<(i64, watch::Sender<bool>)>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Tells the worker there may be something to do.
    fn wake(&self) {
        let _ = self.wake.send(());
    }

    /// Stops the transfer of `id` when it is the one running.
    fn stop(&self, id: i64) {
        if let Some((running, cancel)) = &*self.running()
            && *running == id
        {
            cancel.send_replace(true);
        }
    }

    pub fn folder(&self, conn: &Connection) -> Result<PathBuf, String> {
        Ok(setting(conn, FOLDER_SETTING)?.map_or_else(|| self.default_folder.clone(), Into::into))
    }
}

fn sql(e: rusqlite::Error) -> String {
    e.to_string()
}

fn setting(conn: &Connection, key: &str) -> Result<Option<String>, String> {
    conn.query_row("SELECT value FROM app_setting WHERE key = ?1", [key], |r| {
        r.get(0)
    })
    .optional()
    .map_err(sql)
}

pub fn limit(conn: &Connection) -> Result<u64, String> {
    Ok(setting(conn, LIMIT_SETTING)?
        .and_then(|value| value.parse().ok())
        .unwrap_or(DEFAULT_LIMIT))
}

/// Bytes held by every account's copies, finished or in progress.
pub fn used(conn: &Connection) -> Result<u64, String> {
    conn.query_row(
        "SELECT coalesce(sum(done_bytes), 0) FROM download_job
         WHERE status IN ('complete', 'downloading')",
        [],
        |r| r.get::<_, i64>(0),
    )
    .map(|bytes| u64::try_from(bytes).unwrap_or(0))
    .map_err(sql)
}

/// Stores the folder (`None` keeps it) and the limit. The caller has checked
/// that `admin` may manage downloads.
pub fn save_settings(
    conn: &Connection,
    admin: i64,
    folder: Option<&str>,
    limit: u64,
) -> Result<(), String> {
    let store = |key: &str, value: &str| {
        conn.execute(
            "INSERT INTO app_setting (key, value, updated_by_profile_id) VALUES (?1, ?2, ?3)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value,
             updated_by_profile_id = excluded.updated_by_profile_id,
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')",
            params![key, value, admin],
        )
        .map(|_| ())
        .map_err(sql)
    };
    if let Some(folder) = folder {
        let folder = check_folder(conn, Path::new(folder))?;
        store(
            FOLDER_SETTING,
            folder
                .to_str()
                .ok_or("The folder path is not valid Unicode.")?,
        )?;
    }
    store(LIMIT_SETTING, &limit.to_string())
}

/// Copies must never be written among the files of a source: they would be
/// listed as media, and removing one must not be able to reach an original.
fn check_folder(conn: &Connection, folder: &Path) -> Result<PathBuf, String> {
    let folder = folder
        .is_absolute()
        .then(|| folder.canonicalize().ok())
        .flatten()
        .filter(|folder| folder.is_dir() && folder.parent().is_some())
        .ok_or("Choose an existing folder, not the root of a drive.")?;
    let overlaps = conn
        .prepare("SELECT path FROM source WHERE kind = 'local'")
        .and_then(|mut stmt| {
            stmt.query_map([], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()
        })
        .map_err(sql)?
        .iter()
        .any(|root| folder.starts_with(root) || Path::new(root).starts_with(&folder));
    if overlaps {
        return Err("The download folder cannot be inside or around a source.".into());
    }
    Ok(folder)
}

/// What is copied: a library path on a share, or an enclosure address.
struct Resource {
    source_id: Option<i64>,
    path: String,
    title: String,
}

/// The downloadable resource behind `media` that `access` allows.
fn resource(conn: &Connection, access: Access, item: MediaRef) -> Result<Resource, String> {
    if !matches!(
        item.media_kind,
        MediaKind::Film | MediaKind::Episode | MediaKind::Track | MediaKind::PodcastEpisode
    ) {
        return Err("Only a film, an episode, a track or a podcast episode can be saved.".into());
    }
    let found = media::resolve(conn, access, item).map_err(sql)?;
    let title = match (found.status, found.title) {
        (Status::Restricted, _) => return Err("This profile may not download that item.".into()),
        (Status::Missing, _) | (_, None) => return Err("That item is not in the library.".into()),
        (_, Some(title)) => title,
    };
    let (source_id, path) = if item.media_kind == MediaKind::PodcastEpisode {
        let url: String = conn
            .query_row(
                "SELECT enclosure_url FROM podcast_episode WHERE id = ?1",
                [item.media_id],
                |r| r.get(0),
            )
            .map_err(sql)?;
        if crate::library::podcasts::web_url(&url).is_none() {
            return Err("This episode has no file that can be downloaded.".into());
        }
        (None, url)
    } else {
        let path = found.path.ok_or("That item is not in the library.")?;
        if !path.starts_with(smb::URL_PREFIX) {
            return Err("This file is already on this computer.".into());
        }
        let file = crate::library::file_in(conn, &path)
            .map_err(sql)?
            .ok_or("That item is not in the library.")?
            .0;
        let source = conn
            .query_row(
                "SELECT source_id FROM media_file WHERE id = ?1",
                [file],
                |r| r.get(0),
            )
            .map_err(sql)?;
        (Some(source), path)
    };
    Ok(Resource {
        source_id,
        path,
        title,
    })
}

/// Queues `media` for `profile`, or queues it again after a failure, a
/// cancellation or a removal. Returns the job.
pub fn add(conn: &Connection, profile: i64, item: MediaRef) -> Result<i64, String> {
    let access = Access::load(conn, profile).map_err(sql)?;
    let resource = resource(conn, access, item)?;
    conn.execute(
        "INSERT INTO download_job (profile_id, media_kind, media_id, source_id, source_path,
             title, status)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'queued')
         ON CONFLICT (profile_id, source_path) DO UPDATE SET
             media_kind = excluded.media_kind, media_id = excluded.media_id,
             source_id = excluded.source_id, title = excluded.title,
             status = 'queued', done_bytes = 0, total_bytes = NULL, error = NULL,
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
             WHERE status IN ('failed', 'cancelled', 'removed')",
        params![
            profile,
            item.media_kind.as_str(),
            item.media_id,
            resource.source_id,
            resource.path,
            resource.title
        ],
    )
    .map_err(sql)?;
    conn.query_row(
        "SELECT id FROM download_job WHERE profile_id = ?1 AND source_path = ?2",
        params![profile, resource.path],
        |r| r.get(0),
    )
    .map_err(sql)
}

/// The complete copy `profile` has of the library path or address `path`,
/// while it is still whole on disk.
pub fn offline_copy(conn: &Connection, profile: i64, path: &str) -> Option<String> {
    let (local, total): (String, i64) = conn
        .query_row(
            "SELECT local_path, total_bytes FROM download_job
             WHERE profile_id = ?1 AND source_path = ?2 AND status = 'complete'",
            params![profile, path],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok()?;
    std::fs::metadata(&local)
        .is_ok_and(|m| m.is_file() && i64::try_from(m.len()) == Ok(total))
        .then_some(local)
}

/// The library paths of the videos `profile` can watch without their source:
/// a whole copy of its own, for a title it may still see.
pub fn offline_videos(conn: &Connection, profile: i64) -> Result<Vec<String>, String> {
    let mut paths = Vec::new();
    for job in list(conn, Some(profile))? {
        // A restricted title is listed without its path.
        if let Some(path) = job.path
            && job.status == "complete"
            && matches!(job.media_kind.as_str(), "film" | "episode")
            && offline_copy(conn, profile, &path).is_some()
        {
            paths.push(path);
        }
    }
    Ok(paths)
}

impl Library {
    /// The active profile's complete copy of `path`.
    pub(crate) fn offline_copy(&self, path: &str) -> Option<String> {
        offline_copy(&self.open().ok()?, self.active_profile()?, path)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: i64,
    pub media_kind: String,
    pub media_id: i64,
    /// Hidden, as the path is, when parental control restricts the item.
    pub title: String,
    pub path: Option<String>,
    pub status: String,
    pub done_bytes: i64,
    pub total_bytes: Option<i64>,
    pub error: Option<String>,
    /// Whose copy it is.
    pub profile: String,
}

/// The jobs of `owner`, or of every account for an admin; removed ones stay in
/// the database only.
pub fn list(conn: &Connection, owner: Option<i64>) -> Result<Vec<Job>, String> {
    let rows = conn
        .prepare(
            "SELECT j.id, j.media_kind, j.media_id, j.title, j.source_path, j.status,
                    j.done_bytes, j.total_bytes, j.error, p.name, j.profile_id
             FROM download_job j JOIN profile p ON p.id = j.profile_id
             WHERE j.status <> 'removed' AND (?1 IS NULL OR j.profile_id = ?1)
             ORDER BY j.id",
        )
        .and_then(|mut stmt| {
            stmt.query_map([owner], |r| {
                Ok((
                    Job {
                        id: r.get(0)?,
                        media_kind: r.get(1)?,
                        media_id: r.get(2)?,
                        title: r.get(3)?,
                        path: r.get(4)?,
                        status: r.get(5)?,
                        done_bytes: r.get(6)?,
                        total_bytes: r.get(7)?,
                        error: r.get(8)?,
                        profile: r.get(9)?,
                    },
                    r.get::<_, i64>(10)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()
        })
        .map_err(sql)?;
    rows.into_iter()
        .map(|(mut job, profile)| {
            // An admin sees every title; an owner only what they may still see.
            if owner.is_some() && !allowed(conn, profile, &job)? {
                job.title = "Restricted item".into();
                job.path = None;
            }
            if owner.is_none() {
                job.path = None;
            }
            Ok(job)
        })
        .collect()
}

/// Whether parental control still lets `profile` have the item of `job`.
fn allowed(conn: &Connection, profile: i64, job: &Job) -> Result<bool, String> {
    let access = Access::load(conn, profile).map_err(sql)?;
    let Some(media_kind) = MediaKind::parse(&job.media_kind) else {
        return Ok(false);
    };
    let item = MediaRef {
        media_kind,
        media_id: job.media_id,
    };
    Ok(
        match media::resolve(conn, access, item).map_err(sql)?.status {
            Status::Restricted => false,
            // A removed item cannot be rated any more.
            Status::Missing => access.allows_path(conn, "").map_err(sql)?,
            _ => true,
        },
    )
}

/// The owner of a job, if it exists.
pub fn owner(conn: &Connection, id: i64) -> Result<i64, String> {
    conn.query_row(
        "SELECT profile_id FROM download_job WHERE id = ?1",
        [id],
        |r| r.get(0),
    )
    .optional()
    .map_err(sql)?
    .ok_or_else(|| "This download no longer exists.".into())
}

fn delete_files(local: &str) {
    for path in [local.to_owned(), format!("{local}.part")] {
        let _ = std::fs::remove_file(path);
    }
}

/// Stops a queued or running job; what was written is deleted.
pub fn cancel(conn: &Connection, downloads: &Downloads, id: i64) -> Result<(), String> {
    conn.execute(
        "UPDATE download_job SET status = 'cancelled', done_bytes = 0,
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
         WHERE id = ?1 AND status IN ('queued', 'downloading')",
        [id],
    )
    .map_err(sql)?;
    downloads.stop(id);
    Ok(())
}

pub fn retry(conn: &Connection, downloads: &Downloads, id: i64) -> Result<(), String> {
    let changed = conn
        .execute(
            "UPDATE download_job SET status = 'queued', done_bytes = 0, total_bytes = NULL,
                 error = NULL, updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
             WHERE id = ?1 AND status IN ('failed', 'cancelled')",
            [id],
        )
        .map_err(sql)?;
    if changed == 0 {
        return Err("Only a failed or cancelled download can be retried.".into());
    }
    downloads.wake();
    Ok(())
}

/// Deletes the managed copy. The job stays, as history; the original and the
/// watch history are not touched.
pub fn remove(conn: &Connection, downloads: &Downloads, id: i64) -> Result<(), String> {
    let local: Option<String> = conn
        .query_row(
            "SELECT local_path FROM download_job WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .map_err(sql)?;
    conn.execute(
        "UPDATE download_job SET status = 'removed', done_bytes = 0, local_path = NULL,
             error = NULL, updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
        [id],
    )
    .map_err(sql)?;
    downloads.stop(id);
    if let Some(local) = local {
        delete_files(&local);
    }
    Ok(())
}

/// Deletes the managed files no job claims any more: partial files of a
/// previous run, and copies of deleted profiles.
pub fn sweep(conn: &Connection, downloads: &Downloads) -> Result<(), String> {
    let claimed: Vec<PathBuf> = conn
        .prepare(
            "SELECT local_path, status FROM download_job
             WHERE local_path IS NOT NULL AND status IN ('complete', 'downloading')",
        )
        .and_then(|mut stmt| {
            stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                .collect::<Result<Vec<_>, _>>()
        })
        .map_err(sql)?
        .into_iter()
        .map(|(local, status)| {
            if status == "downloading" {
                PathBuf::from(format!("{local}.part"))
            } else {
                PathBuf::from(local)
            }
        })
        .collect();
    let Ok(entries) = std::fs::read_dir(downloads.folder(conn)?) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if is_managed(&entry.file_name().to_string_lossy()) && !claimed.contains(&path) {
            let _ = std::fs::remove_file(path);
        }
    }
    Ok(())
}

fn is_managed(name: &str) -> bool {
    name.strip_prefix(PREFIX)
        .and_then(|rest| rest.split_once('.'))
        .is_some_and(|(job, extension)| {
            !job.is_empty()
                && job.bytes().all(|b| b.is_ascii_digit())
                && extension
                    .trim_end_matches(".part")
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric())
        })
}

/// The name of the copy of job `id`. Only the extension comes from the source,
/// and only when it is plain, so a remote name cannot choose where to write.
fn file_name(id: i64, source_path: &str) -> String {
    let path = source_path.split(['?', '#']).next().unwrap_or_default();
    // A `#` is part of a file name on a share, unlike in an address.
    let path = if source_path.starts_with(smb::URL_PREFIX) {
        source_path
    } else {
        path
    };
    let extension = path
        .rsplit(['/', '\\'])
        .next()
        .and_then(|name| name.rsplit_once('.'))
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .filter(|e| (1..=5).contains(&e.len()) && e.bytes().all(|b| b.is_ascii_alphanumeric()))
        .unwrap_or_else(|| "bin".into());
    format!("{PREFIX}{id}.{extension}")
}

#[cfg(test)]
mod tests;
