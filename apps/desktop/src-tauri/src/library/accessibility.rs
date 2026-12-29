//! Text size and motion preferences of each profile.

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::{Library, blocking};

/// Text sizes offered, in percent of the size of the theme.
const TEXT_SCALES: [u16; 4] = [100, 115, 130, 150];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Accessibility {
    text_scale: u16,
    /// Reduces motion even when the system does not ask for it.
    reduce_motion: bool,
}

impl Default for Accessibility {
    fn default() -> Self {
        Self {
            text_scale: 100,
            reduce_motion: false,
        }
    }
}

fn load(library: &Library, profile: i64) -> Result<Accessibility, String> {
    let saved: Option<String> = library
        .open()?
        .query_row(
            "SELECT accessibility FROM playback_profile WHERE id = ?1",
            [profile],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .flatten();
    Ok(saved
        .and_then(|json| serde_json::from_str::<Accessibility>(&json).ok())
        .filter(|value| TEXT_SCALES.contains(&value.text_scale))
        .unwrap_or_default())
}

fn save(library: &Library, profile: i64, value: Accessibility) -> Result<Accessibility, String> {
    if !TEXT_SCALES.contains(&value.text_scale) {
        return Err("This text size is not available".into());
    }
    let json = serde_json::to_string(&value).map_err(|e| e.to_string())?;
    library
        .open()?
        .execute(
            "INSERT INTO playback_profile (id, accessibility) VALUES (?1, ?2)
             ON CONFLICT (id) DO UPDATE SET accessibility = excluded.accessibility",
            params![profile, json],
        )
        .map_err(|e| e.to_string())?;
    Ok(value)
}

#[tauri::command]
pub async fn library_accessibility(library: State<'_, Library>) -> Result<Accessibility, String> {
    blocking(&library, |lib| load(&lib, lib.active_profile())).await
}

#[tauri::command]
pub async fn library_set_accessibility(
    library: State<'_, Library>,
    value: Accessibility,
) -> Result<Accessibility, String> {
    let profile = library.active_profile();
    blocking(&library, move |lib| save(&lib, profile, value)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_each_profile_preference_and_refuses_other_sizes() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("library.db");
        let large = Accessibility {
            text_scale: 150,
            reduce_motion: true,
        };
        let library = Library::new(db.clone());
        save(&library, 1, large).unwrap();
        let huge = Accessibility {
            text_scale: 400,
            ..large
        };
        assert!(save(&library, 1, huge).is_err());

        let restarted = Library::new(db);
        assert_eq!(load(&restarted, 1).unwrap(), large);
        assert_eq!(load(&restarted, 2).unwrap(), Accessibility::default());
    }
}
