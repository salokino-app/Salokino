//! Credentials of sources: the secret goes to [`Secrets`], SQLite keeps only
//! its reference in `source_credential`.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::Library;
use crate::{
    auth::{Auth, Permission},
    secrets::{SecretError, SecretRef, SecretStore, Secrets, Zeroizing, commands::blocking},
};

/// The login of a source; deliberately without `Debug`, so it cannot be logged.
#[derive(Serialize, Deserialize)]
pub struct SourceCredential {
    pub username: String,
    pub password: Zeroizing<String>,
    pub domain: Option<String>,
}

fn sql(error: rusqlite::Error) -> SecretError {
    SecretError::Storage(error.to_string())
}

/// The admin check of the credential and vault commands.
pub(crate) fn authorize(
    library: &Library,
    auth: &Auth,
    permission: Permission,
) -> Result<(), SecretError> {
    library
        .authorize(auth, permission)
        .map(|_| ())
        .map_err(SecretError::Forbidden)
}

/// Where the credential of a source is kept, if it has one.
pub fn reference(conn: &Connection, source_id: i64) -> Result<Option<SecretRef>, SecretError> {
    conn.query_row(
        "SELECT secret_store, secret_ref FROM source_credential WHERE source_id = ?1",
        [source_id],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
    )
    .optional()
    .map_err(sql)?
    .map(|(store, key)| {
        let store = SecretStore::parse(&store)
            .ok_or_else(|| SecretError::Storage(format!("unknown secret store: {store}")))?;
        Ok(SecretRef { store, key })
    })
    .transpose()
}

/// Stores or replaces the credential of a source.
pub fn save(
    conn: &Connection,
    secrets: &Secrets,
    source_id: i64,
    credential: &SourceCredential,
) -> Result<(), SecretError> {
    if credential.username.trim().is_empty() {
        return Err(SecretError::Invalid("Enter a user name.".into()));
    }
    conn.query_row(
        "SELECT 1 FROM source WHERE id = ?1",
        [source_id],
        |_| Ok(()),
    )
    .optional()
    .map_err(sql)?
    .ok_or_else(|| SecretError::Invalid("This source no longer exists.".into()))?;
    let previous = reference(conn, source_id)?;
    let json = Zeroizing::new(
        serde_json::to_string(credential).map_err(|e| SecretError::Storage(e.to_string()))?,
    );
    let stored = secrets.put(&format!("salokino/source/{source_id}"), &json)?;
    conn.execute(
        "INSERT INTO source_credential (source_id, secret_store, secret_ref) VALUES (?1, ?2, ?3)
         ON CONFLICT(source_id) DO UPDATE SET secret_store = excluded.secret_store,
         secret_ref = excluded.secret_ref, updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')",
        params![source_id, stored.store.as_str(), stored.key],
    )
    .map_err(sql)?;
    // The store changed: the old entry is obsolete. It stays where it is when
    // its store cannot be reached, which must not undo the replacement.
    if let Some(old) = previous.filter(|old| *old != stored) {
        let _ = secrets.delete(&old);
    }
    Ok(())
}

/// Reads the credential of a source, to connect to it.
#[allow(dead_code)] // Used by the SMB source (#58).
pub fn load(
    conn: &Connection,
    secrets: &Secrets,
    source_id: i64,
) -> Result<Option<SourceCredential>, SecretError> {
    let Some(reference) = reference(conn, source_id)? else {
        return Ok(None);
    };
    secrets
        .get(&reference)?
        .map(|json| {
            serde_json::from_str(&json)
                .map_err(|_| SecretError::Storage("The saved credential is damaged.".into()))
        })
        .transpose()
}

/// Deletes the secret, then its reference. When the secret cannot be deleted,
/// the reference stays so that it can be retried.
pub fn delete(conn: &Connection, secrets: &Secrets, source_id: i64) -> Result<(), SecretError> {
    let Some(reference) = reference(conn, source_id)? else {
        return Ok(());
    };
    secrets.delete(&reference)?;
    conn.execute(
        "DELETE FROM source_credential WHERE source_id = ?1",
        [source_id],
    )
    .map_err(sql)?;
    Ok(())
}

/// Deletes the vault and the references to what it held.
fn reset_vault(conn: &Connection, secrets: &Secrets) -> Result<(), SecretError> {
    secrets.reset_vault()?;
    conn.execute(
        "DELETE FROM source_credential WHERE secret_store = 'vault'",
        [],
    )
    .map_err(sql)?;
    Ok(())
}

#[tauri::command]
pub async fn source_set_credential(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    auth: State<'_, Auth>,
    source_id: i64,
    username: String,
    password: String,
    domain: Option<String>,
) -> Result<(), SecretError> {
    let library = Library::clone(&library);
    let auth = Auth::clone(&auth);
    let credential = SourceCredential {
        username,
        password: Zeroizing::new(password),
        domain: domain.filter(|d| !d.trim().is_empty()),
    };
    blocking(&secrets, move |secrets| {
        authorize(&library, &auth, Permission::ManageSources)?;
        let conn = library.open().map_err(SecretError::Storage)?;
        save(&conn, &secrets, source_id, &credential)
    })
    .await
}

#[tauri::command]
pub async fn source_delete_credential(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    auth: State<'_, Auth>,
    source_id: i64,
) -> Result<(), SecretError> {
    let library = Library::clone(&library);
    let auth = Auth::clone(&auth);
    blocking(&secrets, move |secrets| {
        authorize(&library, &auth, Permission::ManageSources)?;
        let conn = library.open().map_err(SecretError::Storage)?;
        delete(&conn, &secrets, source_id)
    })
    .await
}

#[tauri::command]
pub async fn vault_reset(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    auth: State<'_, Auth>,
) -> Result<(), SecretError> {
    let library = Library::clone(&library);
    let auth = Auth::clone(&auth);
    blocking(&secrets, move |secrets| {
        authorize(&library, &auth, Permission::ManageSettings)?;
        let conn = library.open().map_err(SecretError::Storage)?;
        reset_vault(&conn, &secrets)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::MemoryKeyring;
    use std::sync::{Arc, atomic::Ordering::SeqCst};

    #[test]
    fn sqlite_holds_a_reference_and_never_the_secret() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("library.db");
        let library = Library::new(db.clone());
        let keyring = Arc::new(MemoryKeyring::default());
        let secrets = Secrets::new(keyring.clone(), dir.path().join("vault.json"));
        let conn = library.open().unwrap();
        conn.execute("INSERT INTO source (name, path) VALUES ('a', '/a')", [])
            .unwrap();
        let login = |password: &str| SourceCredential {
            username: "alex".into(),
            password: Zeroizing::new(password.into()),
            domain: None,
        };
        assert_eq!(
            save(&conn, &secrets, 9, &login("x")).unwrap_err().code(),
            "invalid"
        );
        save(&conn, &secrets, 1, &login("hunter2-first")).unwrap();
        save(&conn, &secrets, 1, &login("hunter2-second")).unwrap();
        assert_eq!(
            *load(&conn, &secrets, 1).unwrap().unwrap().password,
            "hunter2-second"
        );
        let stored = reference(&conn, 1).unwrap().unwrap();
        assert_eq!(stored.key, "salokino/source/1");
        for file in std::fs::read_dir(dir.path()).unwrap() {
            let bytes = std::fs::read(file.unwrap().path()).unwrap();
            assert!(!bytes.windows(7).any(|w| w == b"hunter2"));
        }

        keyring.unavailable.store(true, SeqCst);
        assert_eq!(
            delete(&conn, &secrets, 1).unwrap_err().code(),
            "unavailable"
        );
        assert!(reference(&conn, 1).unwrap().is_some());
        keyring.unavailable.store(false, SeqCst);
        delete(&conn, &secrets, 1).unwrap();
        assert!(reference(&conn, 1).unwrap().is_none());
        assert!(keyring.entries.lock().unwrap().is_empty());

        // Vault fallback, then a reset forgets the references to it.
        keyring.unavailable.store(true, SeqCst);
        assert_eq!(
            save(&conn, &secrets, 1, &login("x")),
            Err(SecretError::NoVault)
        );
        secrets.create_vault("password1").unwrap();
        save(&conn, &secrets, 1, &login("x")).unwrap();
        assert_eq!(
            reference(&conn, 1).unwrap().unwrap().store,
            SecretStore::Vault
        );
        reset_vault(&conn, &secrets).unwrap();
        assert!(reference(&conn, 1).unwrap().is_none());
    }
}
