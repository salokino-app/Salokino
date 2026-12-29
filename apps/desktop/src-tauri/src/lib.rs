mod auth;
mod commands;
mod downloads;
mod events;
mod extensions;
mod library;
mod lists;
mod parental;
mod player;
mod profiles;
mod remote;
mod secrets;
mod smb;
mod speech;
pub mod theme;

use tauri::{Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(player::Player::default())
        .manage(player::music::Feed::default())
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            player::player_load,
            player::music::queue_state,
            player::music::queue_play_items,
            player::music::queue_add,
            player::music::queue_play_playlist,
            player::music::queue_play_media,
            player::music::queue_start,
            player::music::queue_next_item,
            player::music::queue_previous_item,
            player::music::queue_move,
            player::music::queue_remove,
            player::music::queue_set_shuffle,
            player::music::queue_set_repeat,
            player::player_toggle_pause,
            player::player_seek,
            player::player_stop,
            player::player_choose_next,
            library::watch::library_watch_state,
            library::watch::library_set_autoplay,
            player::player_videos,
            player::player_snapshot,
            library::library_sources,
            downloads::commands::download_add,
            downloads::commands::download_list,
            downloads::commands::download_offline_videos,
            downloads::commands::download_admin_list,
            downloads::commands::download_set_settings,
            downloads::commands::download_cancel,
            downloads::commands::download_retry,
            downloads::commands::download_remove,
            library::health::library_source_states,
            library::health::library_retry_source,
            library::library_add_source,
            library::smb_source::library_add_smb_source,
            library::smb_source::library_discover_smb,
            library::library_rescan_source,
            library::library_remove_source,
            library::library_media,
            library::browse::library_browse,
            library::library_poster,
            library::correct::correction_get,
            library::correct::correction_search,
            library::correct::correction_choose,
            library::correct::correction_save,
            library::correct::correction_reset,
            library::images::library_image,
            library::music::music_tracks,
            library::podcasts::podcast_list,
            library::podcasts::podcast_episodes,
            library::podcasts::podcast_subscribe,
            library::podcasts::podcast_refresh,
            library::podcasts::podcast_unsubscribe,
            library::music::lyrics::music_lyrics,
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
            lists::commands::favourites_list,
            lists::commands::favourite_set,
            lists::commands::watchlist_list,
            lists::commands::watchlist_set,
            lists::commands::playlists_list,
            lists::commands::playlist_create,
            lists::commands::playlist_rename,
            lists::commands::playlist_delete,
            lists::commands::playlist_entries,
            lists::commands::playlist_add,
            lists::commands::playlist_remove_entry,
            lists::commands::playlist_move_entry,
            secrets::commands::secrets_status,
            secrets::commands::vault_create,
            secrets::commands::vault_unlock,
            secrets::commands::vault_lock,
            library::credentials::vault_reset,
            library::credentials::source_set_credential,
            library::credentials::source_delete_credential,
            player::remote::remote_key_handled,
            remote::commands::remote_status,
            remote::commands::remote_pairing_open,
            remote::commands::remote_pairing_close,
            remote::commands::remote_devices,
            remote::commands::remote_device_revoke,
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
            remote::start(app.handle());
            let data = app.path().app_data_dir()?;
            app.manage(downloads::Downloads::new(data.join("downloads")));
            downloads::start(app.handle().clone());
            library::health::monitor(app.handle().clone());
            events::start_uptime_ticker(app.handle().clone());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building the desktop application");

    app.run(|handle, event| {
        if let RunEvent::ExitRequested { .. } = event {
            remote::stop(handle);
            player::detach(handle);
        }
    });
}

#[cfg(test)]
mod tests {
    /// Without these sources the webview falls back to a slower channel that
    /// hands pictures over as plain number arrays, which no `Blob` can show.
    #[test]
    fn the_content_security_policy_lets_commands_return_bytes() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let csp = config["app"]["security"]["csp"].as_str().unwrap();
        assert!(
            csp.contains("connect-src ipc: http://ipc.localhost;"),
            "{csp}"
        );
    }
}
