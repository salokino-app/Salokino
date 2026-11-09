mod commands;
mod events;

use tauri::{WebviewUrl, WebviewWindowBuilder};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![commands::get_app_info])
        .setup(|app| {
            // The window title comes from `productName` in tauri.conf.json,
            // the single placeholder to rename once the product name is chosen.
            let title = app.package_info().name.clone();
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title(title)
                .inner_size(1280.0, 720.0)
                .center()
                .build()?;
            events::start_uptime_ticker(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running the desktop application");
}
