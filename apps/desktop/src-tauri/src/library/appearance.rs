//! The theme chosen by each profile, and the installation default.

use rusqlite::{OptionalExtension, params};
use tauri::State;

use super::{Library, blocking};
use crate::{
    auth::{Auth, Permission},
    player::SubtitleStyle,
    theme::{BUNDLED, Selection, select},
};

/// `app_setting` key of the theme of profiles without a preference.
const DEFAULT_KEY: &str = "ui.default_theme";

#[derive(Debug, serde::Serialize)]
pub struct ThemeView {
    /// The profile's own choice; `None` follows the installation default.
    preference: Option<String>,
    #[serde(flatten)]
    selection: Selection,
}

impl Library {
    /// The subtitle appearance of a profile; the default until one is saved.
    pub(crate) fn subtitle_style(&self, profile: Option<i64>) -> Result<SubtitleStyle, String> {
        let saved: Option<String> = self
            .open()?
            .query_row(
                "SELECT subtitle_style FROM profile WHERE id = ?1",
                [profile],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .flatten();
        // A value written by another version falls back to the default.
        Ok(saved
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default())
    }

    /// Stores one preference column of an existing profile.
    pub(super) fn save_preference(
        &self,
        profile: i64,
        column: &'static str,
        value: Option<&str>,
    ) -> Result<(), String> {
        let changed = self
            .open()?
            .execute(
                &format!("UPDATE profile SET {column} = ?2 WHERE id = ?1"),
                params![profile, value],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Err("This profile no longer exists.".into());
        }
        Ok(())
    }

    pub(crate) fn save_subtitle_style(
        &self,
        profile: i64,
        style: SubtitleStyle,
    ) -> Result<(), String> {
        let json = serde_json::to_string(&style).map_err(|e| e.to_string())?;
        self.save_preference(profile, "subtitle_style", Some(&json))
    }
}

fn view(library: &Library, profile: Option<i64>) -> Result<ThemeView, String> {
    let conn = library.open()?;
    let sql = |e: rusqlite::Error| e.to_string();
    let preference: Option<String> = conn
        .query_row(
            "SELECT theme_id FROM profile WHERE id = ?1",
            [profile],
            |row| row.get(0),
        )
        .optional()
        .map_err(sql)?
        .flatten();
    let default = conn
        .query_row(
            "SELECT value FROM app_setting WHERE key = ?1",
            [DEFAULT_KEY],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(sql)?
        // Stored as JSON; anything else is reported like an unknown theme.
        .map(|value| serde_json::from_str::<String>(&value).unwrap_or(value));
    let selection = select(&BUNDLED, preference.as_deref(), default.as_deref());
    Ok(ThemeView {
        preference,
        selection,
    })
}

fn check_available(id: &str) -> Result<(), String> {
    if !select(&BUNDLED, None, None)
        .themes
        .iter()
        .any(|t| t.id == id)
    {
        return Err("This theme is not available".into());
    }
    Ok(())
}

fn set(library: &Library, profile: i64, theme: Option<&str>) -> Result<ThemeView, String> {
    theme.map(check_available).transpose()?;
    library.save_preference(profile, "theme_id", theme)?;
    view(library, Some(profile))
}

fn set_default(library: &Library, profile: i64, theme: &str) -> Result<(), String> {
    check_available(theme)?;
    let json = serde_json::to_string(theme).map_err(|e| e.to_string())?;
    library
        .open()?
        .execute(
            "INSERT INTO app_setting (key, value, updated_by_profile_id) VALUES (?1, ?2, ?3)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value,
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
             updated_by_profile_id = excluded.updated_by_profile_id",
            params![DEFAULT_KEY, json, profile],
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn library_theme(library: State<'_, Library>) -> Result<ThemeView, String> {
    blocking(&library, |lib| view(&lib, lib.active_profile())).await
}

/// `theme: None` removes the preference of the active profile.
#[tauri::command]
pub async fn library_set_theme(
    library: State<'_, Library>,
    theme: Option<String>,
) -> Result<ThemeView, String> {
    let profile = library.require_profile()?;
    blocking(&library, move |lib| set(&lib, profile, theme.as_deref())).await
}

/// Admin only: the theme of profiles that have not chosen one. Returns the
/// theme of the active profile, which may follow it.
#[tauri::command]
pub async fn library_set_default_theme(
    library: State<'_, Library>,
    auth: State<'_, Auth>,
    theme: String,
) -> Result<ThemeView, String> {
    let auth = Auth::clone(&auth);
    let profile = library.require_profile()?;
    blocking(&library, move |lib| {
        lib.authorize(&auth, Permission::ManageSettings)?;
        set_default(&lib, profile, &theme)?;
        view(&lib, Some(profile))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_profiles(library: &Library) {
        library
            .open()
            .unwrap()
            .execute_batch(
                "INSERT INTO profile (id, name, role) VALUES (1, 'a', 'admin'), (2, 'b', 'viewer');",
            )
            .unwrap();
    }

    fn current(view: ThemeView) -> String {
        view.selection.theme.unwrap().id
    }

    #[test]
    fn keeps_each_profile_choice_across_restarts_and_inherits_the_default() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("library.db");
        let library = Library::new(db.clone());
        two_profiles(&library);
        assert_eq!(current(view(&library, Some(1)).unwrap()), "dark");
        set(&library, 1, Some("light")).unwrap();
        assert!(set(&library, 1, Some("unknown")).is_err());

        let restarted = Library::new(db);
        assert_eq!(current(view(&restarted, Some(1)).unwrap()), "light");
        assert_eq!(current(view(&restarted, Some(2)).unwrap()), "dark");
        restarted
            .open()
            .unwrap()
            .execute(
                "INSERT INTO app_setting (key, value) VALUES (?1, '\"light\"')",
                [DEFAULT_KEY],
            )
            .unwrap();
        assert_eq!(current(view(&restarted, Some(2)).unwrap()), "light");
        set_default(&restarted, 1, "dark").unwrap();
        assert!(set_default(&restarted, 1, "unknown").is_err());
        assert_eq!(current(view(&restarted, Some(2)).unwrap()), "dark");
        set_default(&restarted, 1, "light").unwrap();
        set(&restarted, 1, Some("dark")).unwrap();
        assert_eq!(current(view(&restarted, Some(1)).unwrap()), "dark");
        assert_eq!(current(set(&restarted, 1, None).unwrap()), "light");
    }

    #[test]
    fn keeps_the_subtitle_style_of_each_profile() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("library.db");
        let style: SubtitleStyle =
            serde_json::from_str(r#"{"size":"large","color":"cyan","background":"black"}"#)
                .unwrap();
        let library = Library::new(db.clone());
        two_profiles(&library);
        library.save_subtitle_style(1, style).unwrap();
        let restarted = Library::new(db);
        assert_eq!(restarted.subtitle_style(Some(1)).unwrap(), style);
        assert_eq!(
            restarted.subtitle_style(Some(2)).unwrap(),
            SubtitleStyle::default()
        );
    }
}
