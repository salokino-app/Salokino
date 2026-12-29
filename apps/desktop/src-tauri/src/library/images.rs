//! Artwork cache (`image_cache`): files named by the SHA-256 of their content.

use std::{fs, path::Path};

use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};
use tauri::State;

use super::{Library, blocking};
use crate::parental::{Access, Content};

/// Larger pictures are not cached.
pub(super) const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;

fn mime_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else {
        None
    }
}

fn valid_key(key: &str) -> bool {
    key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Folder holding the cached pictures, next to the database.
pub(super) fn dir(library: &Library) -> std::path::PathBuf {
    library.db_path.with_file_name("images")
}

/// Stores a JPEG or PNG picture and returns its key; `None` for anything else.
pub(super) fn store(
    conn: &Connection,
    dir: &Path,
    bytes: &[u8],
    provider: &str,
    source_url: &str,
) -> Result<Option<String>, String> {
    let Some(mime) = mime_type(bytes).filter(|_| bytes.len() <= MAX_IMAGE_BYTES) else {
        return Ok(None);
    };
    let key: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let path = dir.join(&key);
    if !path.is_file() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let partial = path.with_extension("part");
        fs::write(&partial, bytes).map_err(|e| e.to_string())?;
        fs::rename(partial, &path).map_err(|e| e.to_string())?;
    }
    conn.execute(
        "INSERT OR IGNORE INTO image_cache
         (cache_key, relative_path, mime_type, byte_size, source_url, provider)
         VALUES (?1, ?1, ?2, ?3, ?4, ?5)",
        params![key, mime, bytes.len() as i64, source_url, provider],
    )
    .map_err(|e| e.to_string())?;
    Ok(Some(key))
}

/// Whether `access` may see a track or a podcast that uses this picture: the
/// key alone must not reveal the cover of a restricted one.
fn visible(conn: &Connection, access: Access, key: &str) -> rusqlite::Result<bool> {
    let mut stmt = conn.prepare(
        "SELECT t.is_explicit OR a.is_explicit FROM track t JOIN album a ON a.id = t.album_id
         WHERE t.cover_image_key = ?1 OR a.cover_image_key = ?1
         UNION ALL SELECT is_explicit FROM podcast WHERE cover_image_key = ?1",
    )?;
    for explicit in stmt.query_map([key], |r| r.get(0))? {
        let explicit = explicit?;
        if access.allows(Content::Audio { explicit }) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Serves a cached picture without giving the webview filesystem access.
#[tauri::command]
pub async fn library_image(
    library: State<'_, Library>,
    key: String,
) -> Result<tauri::ipc::Response, String> {
    blocking(&library, move |library| {
        if !valid_key(&key) {
            return Err("invalid image key".into());
        }
        let (conn, access) = library.access()?;
        if !visible(&conn, access, &key).map_err(|e| e.to_string())? {
            return Err("This picture is not available on this profile.".into());
        }
        fs::read(dir(&library).join(key))
            .map(tauri::ipc::Response::new)
            .map_err(|e| e.to_string())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_only_pictures_once() {
        let folder = tempfile::tempdir().unwrap();
        let mut conn = Connection::open_in_memory().unwrap();
        crate::library::migrations::migrate(&mut conn).unwrap();
        let png = b"\x89PNG\r\n\x1a\nxx";
        let key = store(&conn, folder.path(), png, "embedded", "").unwrap();
        assert_eq!(
            store(&conn, folder.path(), png, "embedded", "").unwrap(),
            key
        );
        assert!(valid_key(key.as_deref().unwrap()));
        assert!(
            store(&conn, folder.path(), b"<html>", "rss", "")
                .unwrap()
                .is_none()
        );
        assert!(!valid_key("../library.db"));
    }
}
