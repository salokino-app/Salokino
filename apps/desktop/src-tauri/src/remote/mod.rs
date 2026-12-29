//! The remote control of paired phones (docs/architecture/api-pairing.md and
//! api-reference.md): pairing, the HTTPS and WSS server and its devices.

pub mod advertise;
mod catalog;
pub mod commands;
pub mod control;
mod error;
pub mod identity;
pub mod pairing;
pub mod server;
pub mod share;
#[cfg(test)]
pub(crate) mod tests;

use std::{
    net::SocketAddr,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use advertise::Advertiser;
use axum_server::Handle;
use tauri::{AppHandle, Emitter, Manager};

use crate::{
    auth::Auth,
    library::Library,
    player::remote::{PendingKeys, RemotePlayer},
};
use identity::Identity;
use server::Api;

/// How often the player is read while a phone listens.
const WATCH_EVERY: Duration = Duration::from_millis(250);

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
    /// Announces the server until the application closes.
    advertiser: Mutex<Option<Advertiser>>,
}

fn run(app: &AppHandle, api: &Api) -> Result<Running, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let identity = Identity::load_or_create(&dir.join("remote-identity.json"))?;
    let listener = server::listen(server::PORT).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let api = api.clone();
    // Partial and expired songs of an earlier run.
    share::clean(&api.library.received_dir());
    let (name, fingerprint) = (identity.name.clone(), identity.fingerprint());
    // The server runs on Tauri's tokio runtime.
    let handle = tauri::async_runtime::block_on(async move {
        tokio::spawn(control::watch(api.clone(), WATCH_EVERY));
        server::serve(api, control::routes(), &identity, listener).map_err(|e| e.to_string())
    })?;
    let advertiser = Advertiser::start(&app.package_info().name, &name, port);
    Ok(Running {
        advertiser: Mutex::new(Some(advertiser)),
        name,
        fingerprint,
        port,
        handle,
    })
}

/// Starts the server. The application works without it, so a failure is kept
/// for the settings screen.
pub fn start(app: &AppHandle) {
    let pending = PendingKeys::default();
    let tv = Arc::new(RemotePlayer::new(app.clone(), pending.clone()));
    app.manage(pending);
    let mut api = Api::new(
        app.state::<Library>().inner().clone(),
        app.state::<Auth>().inner().clone(),
        tv,
    );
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
        // Withdraws the announcement before the port closes.
        running
            .advertiser
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        running
            .handle
            .graceful_shutdown(Some(Duration::from_secs(2)));
    }
}
