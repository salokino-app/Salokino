//! Whether each source can be reached (#59, ADR-020). The library stays
//! browsable from SQLite whatever the state; states only live in memory.

use std::{path::Path, thread, time::Duration};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use super::{Library, blocking, credentials, smb_source, start_scan};
use crate::{
    secrets::Secrets,
    smb::{Error, Location, Session},
};

/// Event carrying the [`SourceHealth`] of a source whose state changed.
pub const SOURCE_STATE_EVENT: &str = "source-state";

/// ADR-020: how often an unreachable source is tried again.
const RETRY_EVERY: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SourceState {
    Online,
    Offline,
    Refused,
    ShareNotFound,
}

impl From<Error> for SourceState {
    fn from(error: Error) -> Self {
        match error {
            Error::Refused => Self::Refused,
            Error::ShareNotFound => Self::ShareNotFound,
            _ => Self::Offline,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct SourceHealth {
    pub id: i64,
    pub name: String,
    pub state: SourceState,
}

/// Tries to reach the folder or share of a source.
fn probe(library: &Library, secrets: &Secrets, id: i64) -> Result<SourceState, String> {
    let conn = library.open()?;
    let Some(location) = smb_source::location(&conn, id)? else {
        let root: String = conn
            .query_row("SELECT path FROM source WHERE id = ?1", [id], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        return Ok(if Path::new(&root).is_dir() {
            SourceState::Online
        } else {
            SourceState::Offline
        });
    };
    // A locked vault reads like a missing password.
    let Ok(login) = credentials::load(&conn, secrets, id) else {
        return Ok(SourceState::Refused);
    };
    Ok(tauri::async_runtime::block_on(reach(&location, login)))
}

async fn reach(location: &Location, login: Option<credentials::SourceCredential>) -> SourceState {
    match Session::connect(location, login.as_ref()).await {
        Ok(session) => {
            session.close().await;
            SourceState::Online
        }
        Err(error) => error.into(),
    }
}

impl Library {
    pub(crate) fn source_state(&self, id: i64) -> Option<SourceState> {
        self.health().get(&id).copied()
    }

    /// Records the state of a source and tells the interface when it changed.
    pub(crate) fn set_source_state<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        id: i64,
        state: SourceState,
    ) {
        if self.health().insert(id, state) == Some(state) {
            return;
        }
        if let Ok(Some(health)) = self.source_health(id) {
            let _ = app.emit(SOURCE_STATE_EVENT, health);
        }
    }

    fn source_health(&self, id: i64) -> Result<Option<SourceHealth>, String> {
        Ok(self.all_health()?.into_iter().find(|h| h.id == id))
    }

    /// The sources whose state is known.
    fn all_health(&self) -> Result<Vec<SourceHealth>, String> {
        let conn = self.open()?;
        let mut stmt = conn
            .prepare("SELECT id, name FROM source ORDER BY name, id")
            .map_err(|e| e.to_string())?;
        let rows: Vec<(i64, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .and_then(|rows| rows.collect())
            .map_err(|e| e.to_string())?;
        Ok(rows
            .into_iter()
            .filter_map(|(id, name)| {
                let state = self.source_state(id)?;
                Some(SourceHealth { id, name, state })
            })
            .collect())
    }

    /// The source holding the library path `path`, with its name and folder.
    pub(crate) fn source_of(&self, path: &str) -> Option<(i64, String, String)> {
        let conn = self.open().ok()?;
        let mut stmt = conn.prepare("SELECT id, name, path FROM source").ok()?;
        let mut rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?)))
            .ok()?
            .flatten();
        rows.find(|(_, _, root)| Path::new(path).starts_with(root))
    }

    /// Why `path` cannot be played right now, when that is already known.
    /// Also starts whatever puts the library right again.
    pub(crate) fn unplayable<R: Runtime>(&self, app: &AppHandle<R>, path: &str) -> Option<String> {
        let source = self.source_of(path);
        if let Some((id, name, root)) = &source {
            let share = root.starts_with(crate::smb::URL_PREFIX);
            if share {
                let state = self.source_state(*id)?;
                let why = match state {
                    SourceState::Online => return None,
                    SourceState::Offline => "is offline",
                    SourceState::Refused => "refused the login",
                    SourceState::ShareNotFound => "no longer has this share",
                };
                recheck(app, *id);
                return Some(format!("The source \"{name}\" {why}."));
            }
        }
        if super::is_available(path) {
            return None;
        }
        Some(match source {
            Some((id, name, root)) if !Path::new(&root).is_dir() => {
                self.set_source_state(app, id, SourceState::Offline);
                format!("The source \"{name}\" is offline.")
            }
            Some((id, ..)) => {
                self.rescan(app, id);
                "This file was moved or removed.".into()
            }
            None => "This file or its source is unavailable.".into(),
        })
    }

    /// Scans a source again in the background, to drop files that are gone.
    pub(crate) fn rescan<R: Runtime>(&self, app: &AppHandle<R>, id: i64) {
        // Fails only when a scan is already running, which does the same.
        let _ = start_scan(app, self, id, None);
    }
}

/// Probes a source and records the result; a source coming back is scanned.
pub(crate) fn check<R: Runtime>(app: &AppHandle<R>, id: i64, region: Option<String>) {
    let library = app.state::<Library>();
    let secrets = app.state::<Secrets>();
    let before = library.source_state(id);
    let Ok(state) = probe(&library, &secrets, id) else {
        return;
    };
    library.set_source_state(app, id, state);
    if state == SourceState::Online && before.is_some_and(|b| b != SourceState::Online) {
        let _ = start_scan(app, &library, id, region);
    }
}

fn recheck<R: Runtime>(app: &AppHandle<R>, id: i64) {
    let app = app.clone();
    thread::spawn(move || check(&app, id, None));
}

/// Checks every source at launch, then retries the unreachable ones. A refused
/// login is not retried by itself, which could lock the account.
pub fn monitor<R: Runtime>(app: AppHandle<R>) {
    thread::spawn(move || {
        loop {
            let library = app.state::<Library>();
            let ids: Vec<i64> = library
                .open()
                .and_then(|conn| {
                    let mut stmt = conn
                        .prepare("SELECT id FROM source")
                        .map_err(|e| e.to_string())?;
                    stmt.query_map([], |r| r.get(0))
                        .and_then(|rows| rows.collect())
                        .map_err(|e| e.to_string())
                })
                .unwrap_or_default();
            for id in ids {
                if matches!(library.source_state(id), None | Some(SourceState::Offline)) {
                    check(&app, id, None);
                }
            }
            thread::sleep(RETRY_EVERY);
        }
    });
}

/// The state of each source, for any profile: no path and no login.
#[tauri::command]
pub async fn library_source_states(
    library: State<'_, Library>,
) -> Result<Vec<SourceHealth>, String> {
    blocking(&library, |library| library.all_health()).await
}

/// The "Retry" button: probes the source again. It changes nothing but the
/// state, and scans a source that is back, so it needs no permission.
#[tauri::command]
pub async fn library_retry_source<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    source_id: i64,
    region: Option<String>,
) -> Result<SourceState, String> {
    blocking(&library, move |library| {
        check(&app, source_id, region);
        library
            .source_state(source_id)
            .ok_or_else(|| "This source no longer exists.".into())
    })
    .await
}

#[cfg(test)]
mod tests;
