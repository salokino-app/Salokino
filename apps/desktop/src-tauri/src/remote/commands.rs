//! What the TV can do about the remote control: only an admin opens a pairing
//! window or revokes a phone.

use qrcodegen::{QrCode, QrCodeEcc};
use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, Runtime, State};

use super::{
    DEVICES_CHANGED_EVENT, Remote,
    pairing::{self, Device, WINDOW_LIFETIME},
};
use crate::{
    auth::{Auth, Permission},
    library::{Library, blocking},
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteStatus {
    name: Option<String>,
    fingerprint: Option<String>,
    port: Option<u16>,
    error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingWindow {
    code: String,
    fingerprint: String,
    qr: Qr,
    expires_in_seconds: u64,
}

/// A QR code as rows of dark (`1`) and light (`0`) modules.
#[derive(Serialize)]
pub struct Qr {
    rows: Vec<String>,
}

fn qr(text: &str) -> Result<Qr, String> {
    let code = QrCode::encode_text(text, QrCodeEcc::Medium)
        .map_err(|e| format!("The QR code could not be drawn: {e}"))?;
    let size = code.size();
    let rows = (0..size)
        .map(|y| {
            (0..size)
                .map(|x| if code.get_module(x, y) { '1' } else { '0' })
                .collect()
        })
        .collect();
    Ok(Qr { rows })
}

async fn admin(library: &State<'_, Library>, auth: &State<'_, Auth>) -> Result<(), String> {
    let auth = auth.inner().clone();
    blocking(library, move |library| {
        library.authorize(&auth, Permission::ManageSettings)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn remote_status(remote: State<'_, Remote>) -> RemoteStatus {
    let server = remote.server.as_ref();
    RemoteStatus {
        name: server.ok().map(|s| s.name.clone()),
        fingerprint: server.ok().map(|s| s.fingerprint.clone()),
        port: server.ok().map(|s| s.port),
        error: server.err().cloned(),
    }
}

#[tauri::command]
pub async fn remote_pairing_open(
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    remote: State<'_, Remote>,
) -> Result<PairingWindow, String> {
    admin(&library, &auth).await?;
    let fingerprint = remote.server.as_ref()?.fingerprint.clone();
    let proofs = remote.api.pairing.open();
    let payload = json!({"fingerprint_sha256": fingerprint, "qr_secret": proofs.qr_secret});
    Ok(PairingWindow {
        qr: qr(&payload.to_string())?,
        code: proofs.code,
        fingerprint,
        expires_in_seconds: WINDOW_LIFETIME.as_secs(),
    })
}

#[tauri::command]
pub fn remote_pairing_close(remote: State<'_, Remote>) {
    remote.api.pairing.close();
}

#[tauri::command]
pub async fn remote_devices(
    library: State<'_, Library>,
    auth: State<'_, Auth>,
) -> Result<Vec<Device>, String> {
    admin(&library, &auth).await?;
    blocking(&library, |library| {
        pairing::devices(&library.open()?).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn remote_device_revoke<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    remote: State<'_, Remote>,
    id: i64,
) -> Result<(), String> {
    admin(&library, &auth).await?;
    blocking(&library, move |library| {
        pairing::revoke(&library.open()?, id).map_err(|e| e.to_string())
    })
    .await?;
    // After the database, so a socket cannot reopen in between.
    remote.api.hub.revoke(id);
    app.emit(DEVICES_CHANGED_EVENT, ())
        .map_err(|e| e.to_string())
}
