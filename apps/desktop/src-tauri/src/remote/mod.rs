//! The remote control of paired phones (docs/architecture/api-pairing.md and
//! api-reference.md): pairing, the HTTPS and WSS server and its devices.

pub mod commands;
mod error;
pub mod identity;
pub mod pairing;
pub mod server;
#[cfg(test)]
mod tests;

use std::{net::SocketAddr, sync::Arc, time::Duration};

use axum::Router;
use axum_server::Handle;
use tauri::{AppHandle, Emitter, Manager};

use crate::library::Library;
use identity::Identity;
use server::Api;

/// Event emitted when a phone is paired or revoked.
pub const DEVICES_CHANGED_EVENT: &str = "remote-devices-changed";

/// The running server, or why it is not running.
pub struct Remote {
    pub api: Api,
    pub server: Result<Running, String>,
}

pub struct Running {
    pub name: String,
    pub fingerprint: String,
    pub port: u16,
    handle: Handle<SocketAddr>,
}

fn run(app: &AppHandle, api: &Api) -> Result<Running, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let identity = Identity::load_or_create(&dir.join("remote-identity.json"))?;
    let listener = server::listen(server::PORT).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let api = api.clone();
    let (name, fingerprint) = (identity.name.clone(), identity.fingerprint());
    // The server runs on Tauri's tokio runtime.
    let handle = tauri::async_runtime::block_on(async move {
        server::serve(api, Router::new(), &identity, listener).map_err(|e| e.to_string())
    })?;
    Ok(Running {
        name,
        fingerprint,
        port,
        handle,
    })
}

/// Starts the server. The application works without it, so a failure is kept
/// for the settings screen.
pub fn start(app: &AppHandle) {
    let mut api = Api::new(app.state::<Library>().inner().clone());
    let handle = app.clone();
    api.paired = Arc::new(move || {
        let _ = handle.emit(DEVICES_CHANGED_EVENT, ());
    });
    let server = run(app, &api);
    if let Err(error) = &server {
        eprintln!("the remote control could not start: {error}");
    }
    app.manage(Remote { api, server });
}

/// Closes the sockets with 1001 and stops listening.
pub fn stop(app: &AppHandle) {
    let Some(remote) = app.try_state::<Remote>() else {
        return;
    };
    remote.api.pairing.close();
    remote.api.hub.shutdown();
    if let Ok(running) = &remote.server {
        running
            .handle
            .graceful_shutdown(Some(Duration::from_secs(2)));
    }
}
