//! SMB sources (#58): adding a share, listing it into the library and finding
//! the login of the files played from it.

use std::{path::Path, time::Duration};

use rusqlite::{Connection, OptionalExtension};
use tauri::{AppHandle, Runtime, State};

use super::{
    Library, SourceInfo, blocking,
    credentials::{self, SourceCredential},
    scan, source_info, start_scan,
};
use crate::{
    auth::{Auth, Permission},
    secrets::{Secrets, Zeroizing},
    smb::{Entry, Error, Location, Session, discovery},
};

/// How long the search for servers listens.
const DISCOVERY_TIME: Duration = Duration::from_secs(3);

/// The share of a source; `None` for a local folder.
pub(super) fn location(conn: &Connection, source_id: i64) -> Result<Option<Location>, String> {
    let (kind, path): (String, String) = conn
        .query_row(
            "SELECT kind, path FROM source WHERE id = ?1",
            [source_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| e.to_string())?;
    if kind != "smb" {
        return Ok(None);
    }
    Location::parse(&path)
        .map(Some)
        .ok_or_else(|| "the address of this source is not valid".into())
}

async fn list(
    location: &Location,
    login: Option<&SourceCredential>,
    progress: &mut (dyn FnMut(usize) + Send),
) -> Result<(Vec<Entry>, usize), Error> {
    let session = Session::connect(location, login).await?;
    let listing = session
        .list(|path| scan::media_kind(Path::new(path)).is_some(), progress)
        .await;
    session.close().await;
    listing
}

/// Lists the share and applies the differences to the library.
pub(super) fn scan(
    conn: &mut Connection,
    secrets: &Secrets,
    source_id: i64,
    location: &Location,
    progress: &mut (dyn FnMut(usize) + Send),
) -> Result<scan::ScanReport, String> {
    let login = credentials::load(conn, secrets, source_id).map_err(|e| e.to_string())?;
    let (entries, skipped) = tauri::async_runtime::block_on(async {
        let mut listing = list(location, login.as_ref(), progress).await;
        // As for connecting: one failure of the client library is retried.
        if matches!(listing, Err(Error::Failed)) {
            listing = list(location, login.as_ref(), progress).await;
        }
        listing
    })
    .map_err(|e: Error| e.to_string())?;
    let found = entries
        .into_iter()
        .filter_map(|entry| {
            Some(scan::Found {
                kind: scan::media_kind(Path::new(&entry.path))?,
                size: entry.size,
                modified_at: scan::iso_utc(entry.modified),
                path: entry.path,
            })
        })
        .collect();
    scan::apply(conn, source_id, found, skipped)
}

impl Library {
    /// The login of the source holding the share of `file`.
    pub(crate) fn smb_login(
        &self,
        secrets: &Secrets,
        file: &Location,
    ) -> Result<Option<SourceCredential>, Error> {
        let conn = self.open().map_err(|_| Error::Failed)?;
        let id: i64 = conn
            .query_row(
                "SELECT id FROM source WHERE kind = 'smb' AND path = ?1",
                [file.source_url()],
                |r| r.get(0),
            )
            .optional()
            .map_err(|_| Error::Failed)?
            .ok_or(Error::NotFound)?;
        // A locked vault reads like a missing password.
        credentials::load(&conn, secrets, id).map_err(|_| Error::Refused)
    }
}

/// Stores a share and its login; nothing is kept when either fails.
fn insert(
    conn: &Connection,
    secrets: &Secrets,
    name: &str,
    location: &Location,
    login: Option<&SourceCredential>,
) -> Result<i64, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("the source needs a name".into());
    }
    let url = location.source_url();
    // Share names are not case-sensitive.
    let existing: Option<String> = conn
        .query_row(
            "SELECT name FROM source WHERE kind = 'smb' AND path = ?1 COLLATE NOCASE",
            [&url],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if let Some(existing) = existing {
        return Err(format!("this share is already the source \"{existing}\""));
    }
    conn.execute(
        "INSERT INTO source (name, kind, path) VALUES (?1, 'smb', ?2)",
        [name, &url],
    )
    .map_err(|e| e.to_string())?;
    let id = conn.last_insert_rowid();
    if let Some(login) = login
        && let Err(error) = credentials::save(conn, secrets, id, login)
    {
        conn.execute("DELETE FROM source WHERE id = ?1", [id])
            .map_err(|e| e.to_string())?;
        return Err(error.to_string());
    }
    Ok(id)
}

/// Adds an SMB share as a source and scans it in the background.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn library_add_smb_source<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    auth: State<'_, Auth>,
    name: String,
    server: String,
    share: String,
    username: String,
    password: Zeroizing<String>,
    region: Option<String>,
) -> Result<SourceInfo, String> {
    let auth = Auth::clone(&auth);
    let secrets = Secrets::clone(&secrets);
    blocking(&library, move |library| {
        library.authorize(&auth, Permission::ManageSources)?;
        let location = Location::share(&server, &share)?;
        let username = username.trim().to_owned();
        // The client library cannot complete a guest sign-in (ADR-005).
        if username.is_empty() {
            return Err("Enter a user name: guest access is not supported yet.".into());
        }
        let login = SourceCredential {
            username,
            password,
            domain: None,
        };
        let conn = library.open()?;
        let id = insert(&conn, &secrets, &name, &location, Some(&login))?;
        start_scan(&app, &library, id, region)?;
        source_info(&library, &conn, id)
    })
    .await
}

/// Searches the local network for SMB servers (best effort, ADR-020).
#[tauri::command]
pub async fn library_discover_smb(
    library: State<'_, Library>,
    auth: State<'_, Auth>,
) -> Result<Vec<discovery::Server>, String> {
    let auth = Auth::clone(&auth);
    blocking(&library, move |library| {
        library.authorize(&auth, Permission::ManageSources)?;
        discovery::browse(DISCOVERY_TIME)
    })
    .await
}

#[cfg(test)]
mod tests;
