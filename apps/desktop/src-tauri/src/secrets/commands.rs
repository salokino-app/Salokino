//! Desktop commands of the credential vault. Passwords only enter these
//! commands: they are never returned, emitted or logged.

use tauri::State;

use super::{SecretError, Secrets, SecretsStatus, Zeroizing};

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
    secrets: State<'_, Secrets>,
    password: String,
) -> Result<(), SecretError> {
    let password = Zeroizing::new(password);
    blocking(&secrets, move |s| s.create_vault(&password)).await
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
pub async fn vault_lock(secrets: State<'_, Secrets>) -> Result<(), SecretError> {
    blocking(&secrets, |s| {
        s.lock();
        Ok(())
    })
    .await
}
