//! Desktop commands of the credential vault. Passwords only enter these
//! commands: they are never returned, emitted or logged.

use tauri::State;

use super::{SecretError, Secrets, SecretsStatus, Zeroizing};
use crate::{
    auth::{Auth, Permission},
    library::{Library, credentials::authorize},
};

/// Runs blocking work (keyring IPC, Argon2id, disk) off the main thread.
pub async fn blocking<T: Send + 'static>(
    secrets: &Secrets,
    work: impl FnOnce(Secrets) -> Result<T, SecretError> + Send + 'static,
) -> Result<T, SecretError> {
    let secrets = secrets.clone();
    tauri::async_runtime::spawn_blocking(move || work(secrets))
        .await
        .map_err(|e| SecretError::Storage(e.to_string()))?
}

#[tauri::command]
pub async fn secrets_status(secrets: State<'_, Secrets>) -> Result<SecretsStatus, SecretError> {
    blocking(&secrets, |s| Ok(s.status())).await
}

#[tauri::command]
pub async fn vault_create(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    auth: State<'_, Auth>,
    password: String,
) -> Result<(), SecretError> {
    let password = Zeroizing::new(password);
    let library = Library::clone(&library);
    let auth = Auth::clone(&auth);
    blocking(&secrets, move |s| {
        authorize(&library, &auth, Permission::ManageSettings)?;
        s.create_vault(&password)
    })
    .await
}

#[tauri::command]
pub async fn vault_unlock(
    secrets: State<'_, Secrets>,
    password: String,
) -> Result<(), SecretError> {
    let password = Zeroizing::new(password);
    blocking(&secrets, move |s| s.unlock(&password)).await
}

#[tauri::command]
pub async fn vault_lock(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    auth: State<'_, Auth>,
) -> Result<(), SecretError> {
    let library = Library::clone(&library);
    let auth = Auth::clone(&auth);
    blocking(&secrets, move |s| {
        authorize(&library, &auth, Permission::ManageSettings)?;
        s.lock();
        Ok(())
    })
    .await
}
