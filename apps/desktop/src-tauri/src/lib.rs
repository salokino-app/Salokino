mod auth;
mod commands;
mod events;
mod extensions;
mod library;
mod parental;
mod player;
mod profiles;
mod secrets;
mod speech;
pub mod theme;

use tauri::{RunEvent, WebviewUrl, WebviewWindowBuilder};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(player::Player::default())
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            player::player_load,
            player::player_toggle_pause,
            player::player_seek,
            player::player_stop,
            player::player_choose_next,
            library::watch::library_watch_state,
            library::watch::library_set_autoplay,
            player::player_videos,
            player::player_snapshot,
            library::library_sources,
            library::library_add_source,
            library::library_rescan_source,
            library::library_remove_source,
            library::library_media,
            library::browse::library_browse,
            library::library_poster,
            library::appearance::library_theme,
            library::appearance::library_set_theme,
            library::appearance::library_set_default_theme,
            library::accessibility::library_accessibility,
            library::accessibility::library_set_accessibility,
            player::player_tracks,
            player::player_set_audio_track,
            player::player_set_subtitle_track,
            player::player_subtitle_settings,
            player::player_set_subtitle_style,
            player::player_set_subtitle_delay,
            speech::announce,
            extensions::commands::extension_list,
            extensions::commands::extension_catalog,
            extensions::commands::extension_inspect_file,
            extensions::commands::extension_inspect_listed,
            extensions::commands::extension_install,
            extensions::commands::extension_set_enabled,
            extensions::commands::extension_configure,
            extensions::commands::extension_uninstall,
            extensions::commands::extension_widgets,
            extensions::commands::extension_widget_action,
            extensions::commands::extension_artwork,
            extensions::commands::extension_series_info,
            extensions::commands::extension_sources,
            extensions::commands::extension_source_list,
            extensions::commands::extension_source_play,
            auth::commands::auth_status,
            auth::commands::auth_sign_in,
            auth::commands::auth_sign_out,
            auth::commands::auth_set_pin,
            auth::commands::auth_recover,
            profiles::commands::profile_list,
            profiles::commands::profile_select,
            profiles::commands::profile_create,
            profiles::commands::profile_update,
            profiles::commands::profile_delete,
            parental::commands::parental_set,
            parental::commands::parental_remove,
            secrets::commands::secrets_status,
            secrets::commands::vault_create,
            secrets::commands::vault_unlock,
            secrets::commands::vault_lock,
            library::credentials::vault_reset,
            library::credentials::source_set_credential,
            library::credentials::source_delete_credential,
        ])
        .setup(|app| {
            // The window title comes from `productName` in tauri.conf.json,
            // the single placeholder to rename once the product name is chosen.
            let title = app.package_info().name.clone();
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title(title)
                .inner_size(1280.0, 720.0)
                .center()
                // The video is drawn by libmpv beneath the webview (ADR-015).
                .transparent(true)
                .build()?;
            if let Err(error) = player::ensure_videos_dir() {
                eprintln!("the videos folder could not be created: {error}");
            }
            library::init(app.handle()).map_err(std::io::Error::other)?;
            if let Err(error) = player::attach(app.handle(), &window) {
                eprintln!("libmpv could not be attached: {error}");
            }
            if let Err(error) = extensions::init(app.handle()) {
                eprintln!("extensions are unavailable: {error}");
            }
            events::start_uptime_ticker(app.handle().clone());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building the desktop application");

    app.run(|handle, event| {
        if let RunEvent::ExitRequested { .. } = event {
            player::detach(handle);
        }
    });
}
