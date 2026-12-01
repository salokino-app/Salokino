use serde::Serialize;

/// Application metadata returned to the frontend.
#[derive(Debug, Serialize)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
}

/// Returns the product name and version from the Tauri configuration.
#[tauri::command]
pub fn get_app_info(app: tauri::AppHandle) -> AppInfo {
    let info = app.package_info();
    AppInfo {
        name: info.name.clone(),
        version: info.version.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::AppInfo;
    use serde_json::json;

    #[test]
    fn app_info_serializes_the_name_and_version_for_the_frontend() {
        let info = AppInfo {
            name: "Salokino".into(),
            version: "1.2.3".into(),
        };

        assert_eq!(
            serde_json::to_value(info).unwrap(),
            json!({ "name": "Salokino", "version": "1.2.3" })
        );
    }
}
