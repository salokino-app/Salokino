//! Authentication commands of the desktop interface. PINs and recovery codes
//! only enter these commands: they are never returned (except a new recovery
//! code, once), emitted or logged.

use rusqlite::Connection;
use tauri::{AppHandle, Emitter, Runtime, State};

use super::{Auth, AuthError, Client, Status};
use crate::{library::Library, profiles::PROFILE_CHANGED_EVENT, secrets::Zeroizing};

/// Runs `work` with the database and the active profile, off the main thread
/// since it hashes.
pub async fn run<T: Send + 'static>(
    library: &Library,
    auth: &Auth,
    work: impl FnOnce(Auth, Connection, Option<i64>) -> Result<T, AuthError> + Send + 'static,
) -> Result<T, AuthError> {
    let (library, auth) = (library.clone(), auth.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let conn = library.open().map_err(AuthError::Storage)?;
        work(auth, conn, library.active_profile())
    })
    .await
    .map_err(|e| AuthError::Storage(e.to_string()))?
}

#[tauri::command]
pub async fn auth_status(
    library: State<'_, Library>,
    auth: State<'_, Auth>,
) -> Result<Status, AuthError> {
    run(&library, &auth, |auth, conn, active| {
        auth.status(&conn, Client::Tv, active)
    })
    .await
}

#[tauri::command]
pub async fn auth_sign_in(
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    pin: String,
) -> Result<(), AuthError> {
    let pin = Zeroizing::new(pin);
    run(&library, &auth, move |auth, conn, active| {
        auth.sign_in(&conn, Client::Tv, active, &pin)
    })
    .await
}

#[tauri::command]
pub fn auth_sign_out(auth: State<'_, Auth>) {
    auth.sign_out(Client::Tv);
}

#[tauri::command]
pub async fn auth_set_pin<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    profile_id: i64,
    pin: Option<String>,
    current_pin: Option<String>,
) -> Result<Option<String>, AuthError> {
    let pin = pin.map(Zeroizing::new);
    let current = current_pin.map(Zeroizing::new);
    let code = run(&library, &auth, move |auth, conn, active| {
        auth.set_pin(
            &conn,
            Client::Tv,
            active,
            profile_id,
            pin.as_ref().map(|p| p.as_str()),
            current.as_ref().map(|p| p.as_str()),
        )
    })
    .await?;
    changed(&app)?;
    Ok(code)
}

#[tauri::command]
pub async fn auth_recover<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    profile_id: i64,
    code: String,
    pin: String,
) -> Result<String, AuthError> {
    let (code, pin) = (Zeroizing::new(code), Zeroizing::new(pin));
    let next = run(&library, &auth, move |auth, conn, _| {
        auth.recover(&conn, profile_id, &code, &pin)
    })
    .await?;
    changed(&app)?;
    Ok(next)
}

fn changed<R: Runtime>(app: &AppHandle<R>) -> Result<(), AuthError> {
    app.emit(PROFILE_CHANGED_EVENT, ())
        .map_err(|e| AuthError::Storage(e.to_string()))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::{Value, json};
    use tauri::{
        Manager,
        ipc::{CallbackFn, InvokeBody},
        test::{
            INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
        },
        webview::InvokeRequest,
    };

    use super::*;
    use crate::{
        library::{self, credentials},
        profiles::{self, Role},
        secrets::{self, MemoryKeyring, Secrets},
    };

    fn invoke(
        window: &tauri::WebviewWindow<MockRuntime>,
        cmd: &str,
        body: Value,
    ) -> Result<(), Value> {
        let url = if cfg!(windows) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        get_ipc_response(
            window,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.parse().unwrap(),
                body: InvokeBody::Json(body),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
        )
        .map(|_| ())
    }

    /// Every admin command, called directly as the interface would not.
    #[test]
    fn admin_commands_refuse_viewers_and_signed_out_admins() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::new(dir.path().join("library.db"));
        let mut conn = library.open().unwrap();
        profiles::create(&mut conn, "Alex", Role::Admin, Some("1234")).unwrap();
        profiles::create(&mut conn, "Sam", Role::Viewer, None).unwrap();
        conn.execute("INSERT INTO source (name, path) VALUES ('a', '/a')", [])
            .unwrap();
        let extensions = crate::extensions::Extensions::new(
            library.clone(),
            dir.path().to_owned(),
            Arc::new(crate::extensions::adapters::AppPlayerStub),
        )
        .unwrap();
        let app = mock_builder()
            .manage(extensions)
            .manage(library.clone())
            .manage(crate::remote::Remote {
                api: crate::remote::server::Api::new(
                    library.clone(),
                    Auth::default(),
                    Arc::new(crate::remote::tests::FakeTv::default()),
                ),
                server: Err("not started".into()),
            })
            .manage(Auth::default())
            .manage(crate::downloads::Downloads::new(
                dir.path().join("downloads"),
            ))
            .manage(Secrets::new(
                Arc::new(MemoryKeyring::default()),
                dir.path().join("vault.json"),
            ))
            .invoke_handler(tauri::generate_handler![
                library::library_sources,
                library::library_add_source,
                library::library_rescan_source,
                library::library_remove_source,
                library::smb_source::library_add_smb_source,
                library::smb_source::library_discover_smb,
                crate::downloads::commands::download_admin_list,
                crate::downloads::commands::download_set_settings,
                credentials::source_set_credential,
                credentials::source_delete_credential,
                credentials::vault_reset,
                library::appearance::library_set_default_theme,
                crate::extensions::commands::extension_list,
                crate::extensions::commands::extension_catalog,
                crate::extensions::commands::extension_inspect_file,
                crate::extensions::commands::extension_inspect_listed,
                crate::extensions::commands::extension_install,
                crate::extensions::commands::extension_set_enabled,
                crate::extensions::commands::extension_configure,
                crate::extensions::commands::extension_uninstall,
                secrets::commands::vault_create,
                secrets::commands::vault_lock,
                profiles::commands::profile_create,
                profiles::commands::profile_update,
                profiles::commands::profile_delete,
                crate::parental::commands::parental_set,
                crate::parental::commands::parental_remove,
                library::podcasts::podcast_subscribe,
                library::podcasts::podcast_refresh,
                library::podcasts::podcast_unsubscribe,
                library::correct::correction_get,
                library::correct::correction_search,
                library::correct::correction_choose,
                library::correct::correction_save,
                library::correct::correction_reset,
                auth_set_pin,
                auth_sign_in,
                auth_sign_out,
                crate::remote::commands::remote_pairing_open,
                crate::remote::commands::remote_devices,
                crate::remote::commands::remote_device_revoke,
            ])
            .build(mock_context(noop_assets()))
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let folder = dir.path().join("films");
        std::fs::create_dir(&folder).unwrap();
        let calls = [
            ("library_sources", json!({})),
            ("library_add_source", json!({"name": "b", "path": folder})),
            ("library_rescan_source", json!({"sourceId": 1})),
            (
                "library_add_smb_source",
                json!({"name": "n", "server": "", "share": "s", "username": "", "password": ""}),
            ),
            ("library_discover_smb", json!({})),
            ("download_admin_list", json!({})),
            (
                "download_set_settings",
                json!({"folder": null, "limitBytes": 1}),
            ),
            (
                "source_set_credential",
                json!({"sourceId": 1, "username": "u", "password": "p"}),
            ),
            ("source_delete_credential", json!({"sourceId": 1})),
            ("vault_create", json!({"password": "password1"})),
            ("vault_lock", json!({})),
            ("vault_reset", json!({})),
            ("library_set_default_theme", json!({"theme": "light"})),
            ("extension_list", json!({})),
            ("extension_catalog", json!({"folder": folder})),
            ("extension_inspect_file", json!({"path": folder})),
            (
                "extension_inspect_listed",
                json!({"folder": folder, "file": "a.zip"}),
            ),
            ("extension_install", json!({"sha256": "a", "approved": []})),
            (
                "extension_set_enabled",
                json!({"id": "a.b", "enabled": true}),
            ),
            ("extension_configure", json!({"id": "a.b", "values": {}})),
            ("extension_uninstall", json!({"id": "a.b"})),
            ("profile_create", json!({"name": "Kim", "role": "viewer"})),
            (
                "profile_update",
                json!({"id": 1, "name": "Alex", "role": "admin", "disabled": false}),
            ),
            ("auth_set_pin", json!({"profileId": 2, "pin": "1111"})),
            (
                "parental_set",
                json!({"profileId": 2, "maxAgeRating": 12, "allowExplicit": false, "pin": "2222"}),
            ),
            ("parental_remove", json!({"profileId": 2})),
            ("podcast_subscribe", json!({"url": " "})),
            ("podcast_refresh", json!({"podcastId": 1})),
            ("podcast_unsubscribe", json!({"podcastId": 1})),
            ("correction_get", json!({"fileId": 1})),
            (
                "correction_search",
                json!({"catalogue": "movie", "query": " "}),
            ),
            (
                "correction_choose",
                json!({"fileId": 1, "tmdbId": 1, "region": "US"}),
            ),
            (
                "correction_save",
                json!({"fileId": 1, "edit": {"title": "x", "ageRating": 0}}),
            ),
            ("correction_reset", json!({"fileId": 1, "region": "US"})),
            ("library_remove_source", json!({"sourceId": 1})),
            ("profile_delete", json!({"id": 2})),
            ("remote_pairing_open", json!({})),
            ("remote_devices", json!({})),
            ("remote_device_revoke", json!({"id": 1})),
        ];
        let refused = |who: &str| {
            for (cmd, body) in &calls {
                // Sam's own PIN is theirs to set.
                if who == "viewer" && *cmd == "auth_set_pin" {
                    continue;
                }
                let error = invoke(&window, cmd, body.clone())
                    .expect_err(&format!("{who} ran {cmd}"))
                    .to_string();
                // Refused by authorization, not by a mistake in the request.
                assert!(
                    ["an admin", "admin PIN", "Choose a profile"]
                        .iter()
                        .any(|reason| error.contains(reason)),
                    "{who}, {cmd}: {error}"
                );
            }
        };
        refused("nobody");
        app.state::<Library>().profile.set(2);
        refused("viewer");
        assert!(invoke(&window, "auth_sign_in", json!({"pin": "1234"})).is_err());
        app.state::<Library>().profile.set(1);
        refused("signed-out admin");
        assert_eq!(profiles::list(&conn).unwrap().len(), 2);

        invoke(&window, "auth_sign_in", json!({"pin": "1234"})).unwrap();
        for (cmd, body) in &calls {
            // Without a saved login there is nothing to scan or unlock first:
            // each call must now get past the authorization.
            if let Err(error) = invoke(&window, cmd, body.clone()) {
                let error = error.to_string();
                assert!(!error.contains("admin"), "{cmd}: {error}");
            }
        }
        invoke(&window, "auth_sign_out", json!({})).unwrap();
        refused("signed-out admin");
    }
}
