//! Scans a source folder and brings the `media_file` rows in line with it.

use std::{
    collections::HashMap,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use rusqlite::{Connection, TransactionBehavior, params};
use serde::Serialize;
use walkdir::WalkDir;

use crate::player::is_video;

/// File extensions stored as audio.
const AUDIO_EXTENSIONS: &[&str] = &[
    "aac", "aif", "aiff", "flac", "m4a", "mp3", "oga", "ogg", "opus", "wav", "wma",
];

/// How often (in files found) the progress callback is called.
const PROGRESS_STEP: usize = 100;

/// Returns `video` or `audio` when `path` has a known extension.
pub fn media_kind(path: &Path) -> Option<&'static str> {
    if is_video(path) {
        return Some("video");
    }
    let ext = path.extension()?.to_str()?;
    AUDIO_EXTENSIONS
        .iter()
        .any(|known| known.eq_ignore_ascii_case(ext))
        .then_some("audio")
}

/// What a scan changed.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct ScanReport {
    pub added: usize,
    pub modified: usize,
    pub removed: usize,
    /// Folders that could not be read; when not zero nothing is removed.
    pub skipped: usize,
    /// Media files in the source once the scan is done.
    pub total: usize,
}

pub(crate) struct Found {
    pub path: String,
    pub kind: &'static str,
    pub size: i64,
    pub modified_at: String,
}

/// Formats Unix seconds as an ISO 8601 UTC timestamp (`2026-11-28T20:15:00Z`).
pub fn iso_utc(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rest = secs.rem_euclid(86_400);
    // Civil date from a day count (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

fn unix_secs(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Walks `root` and lists its visible video and audio files, with paths
/// relative to `root`. `progress` receives the number found so far.
fn walk(root: &Path, progress: &mut dyn FnMut(usize)) -> Result<(Vec<Found>, usize), String> {
    let mut found = Vec::new();
    let mut skipped = 0;
    let entries = WalkDir::new(root)
        .min_depth(1)
        .into_iter()
        .filter_entry(|entry| !entry.file_name().to_string_lossy().starts_with('.'));
    for entry in entries {
        // An unreadable sub-folder is skipped; an unreadable root is an error.
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) if error.depth() == 0 => return Err(error.to_string()),
            Err(_) => {
                skipped += 1;
                continue;
            }
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let (Some(kind), Some(path)) = (
            media_kind(entry.path()),
            entry
                .path()
                .strip_prefix(root)
                .ok()
                .and_then(|relative| relative.to_str()),
        ) else {
            continue;
        };
        let Ok(meta) = entry.metadata() else { continue };
        found.push(Found {
            path: path.to_owned(),
            kind,
            size: meta.len() as i64,
            modified_at: iso_utc(meta.modified().map_or(0, unix_secs)),
        });
        if found.len() % PROGRESS_STEP == 0 {
            progress(found.len());
        }
    }
    Ok((found, skipped))
}

/// Scans the folder of `source_id` and applies the differences in one
/// transaction: new files are added, files whose size or modification time
/// changed are updated, and files that are gone are removed from the library
/// (never from the disk).
pub fn scan_source(
    conn: &mut Connection,
    source_id: i64,
    progress: &mut dyn FnMut(usize),
) -> Result<ScanReport, String> {
    let sql = |e: rusqlite::Error| e.to_string();
    let root: String = conn
        .query_row("SELECT path FROM source WHERE id = ?1", [source_id], |r| {
            r.get(0)
        })
        .map_err(sql)?;
    // The walk fails before the transaction starts, so an unreachable folder
    // leaves the library untouched.
    let root = Path::new(&root);
    if !root.is_dir() {
        return Err(format!("folder not found: {}", root.display()));
    }
    let (found, skipped) = walk(root, progress)?;
    progress(found.len());
    apply(conn, source_id, found, skipped)
}

/// Applies the listing of a source to the library in one transaction.
pub(crate) fn apply(
    conn: &mut Connection,
    source_id: i64,
    found: Vec<Found>,
    skipped: usize,
) -> Result<ScanReport, String> {
    let sql = |e: rusqlite::Error| e.to_string();
    // Immediate: a deferred transaction that reads then writes fails at once
    // with SQLITE_BUSY_SNAPSHOT when another connection wrote in between.
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(sql)?;
    let mut known: HashMap<String, (i64, i64, String)> = HashMap::new();
    {
        let mut stmt = tx
            .prepare(
                "SELECT path, id, size_bytes, modified_at FROM media_file WHERE source_id = ?1",
            )
            .map_err(sql)?;
        let rows = stmt
            .query_map([source_id], |r| {
                Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?)))
            })
            .map_err(sql)?;
        for row in rows {
            let (path, value) = row.map_err(sql)?;
            known.insert(path, value);
        }
    }

    // A folder that looks empty while the library has files for it is most
    // likely an unmounted disk: keep the library and report it.
    if found.is_empty() && !known.is_empty() {
        let kept = known.len();
        let mut message = format!(
            "the folder is empty or offline, the {kept} file{} of the library {} kept",
            if kept == 1 { "" } else { "s" },
            if kept == 1 { "was" } else { "were" },
        );
        if skipped > 0 {
            message.push_str(&format!(
                " ({skipped} unreadable folder{} skipped)",
                if skipped == 1 { "" } else { "s" }
            ));
        }
        return Err(message);
    }

    let mut report = ScanReport {
        total: found.len(),
        skipped,
        ..ScanReport::default()
    };
    for file in &found {
        match known.remove(&file.path) {
            None => {
                tx.execute(
                    "INSERT INTO media_file (source_id, path, kind, size_bytes, modified_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![source_id, file.path, file.kind, file.size, file.modified_at],
                )
                .map_err(sql)?;
                report.added += 1;
            }
            Some((id, size, modified_at))
                if size != file.size || modified_at != file.modified_at =>
            {
                tx.execute(
                    "UPDATE media_file SET kind = ?1, size_bytes = ?2, modified_at = ?3
                     WHERE id = ?4",
                    params![file.kind, file.size, file.modified_at, id],
                )
                .map_err(sql)?;
                report.modified += 1;
            }
            Some(_) => {}
        }
    }
    // Files of a folder that could not be read look missing: keep them.
    if skipped == 0 {
        for (id, _, _) in known.values() {
            tx.execute("DELETE FROM media_file WHERE id = ?1", [id])
                .map_err(sql)?;
            report.removed += 1;
        }
    }
    tx.execute(
        "UPDATE source SET last_scanned_at = ?1 WHERE id = ?2",
        params![iso_utc(unix_secs(SystemTime::now())), source_id],
    )
    .map_err(sql)?;
    tx.commit().map_err(sql)?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::migrations::migrate;
    use std::fs;

    fn setup(root: &Path) -> (Connection, i64) {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        migrate(&mut conn).unwrap();
        conn.execute(
            "INSERT INTO source (name, path) VALUES ('Test', ?1)",
            [root.to_str().unwrap()],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        (conn, id)
    }

    fn paths(conn: &Connection) -> Vec<(String, String)> {
        let mut stmt = conn
            .prepare("SELECT path, kind FROM media_file ORDER BY path")
            .unwrap();
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    fn sample_tree() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("Films/Sub")).unwrap();
        fs::create_dir_all(root.join(".hidden")).unwrap();
        fs::write(root.join("Films/a.MKV"), b"video").unwrap();
        fs::write(root.join("Films/Sub/b.mp4"), b"video").unwrap();
        fs::write(root.join("song.flac"), b"audio").unwrap();
        fs::write(root.join("cover.jpg"), b"image").unwrap();
        fs::write(root.join("notes.txt"), b"text").unwrap();
        fs::write(root.join(".hidden/c.mp4"), b"video").unwrap();
        dir
    }

    fn report(added: usize, modified: usize, removed: usize, total: usize) -> ScanReport {
        ScanReport {
            added,
            modified,
            removed,
            skipped: 0,
            total,
        }
    }

    #[test]
    fn stores_video_and_audio_files_only() {
        let dir = sample_tree();
        let (mut conn, id) = setup(dir.path());
        let mut steps = 0;
        let result = scan_source(&mut conn, id, &mut |_| steps += 1).unwrap();
        assert_eq!(result, report(3, 0, 0, 3));
        assert!(steps >= 1);
        let sep = std::path::MAIN_SEPARATOR;
        assert_eq!(
            paths(&conn),
            [
                (format!("Films{sep}Sub{sep}b.mp4"), "video".to_string()),
                (format!("Films{sep}a.MKV"), "video".to_string()),
                ("song.flac".to_string(), "audio".to_string()),
            ]
        );
    }

    #[test]
    fn rescan_detects_added_modified_and_removed_files() {
        let dir = sample_tree();
        let root = dir.path();
        let (mut conn, id) = setup(root);
        scan_source(&mut conn, id, &mut |_| {}).unwrap();

        let unchanged = scan_source(&mut conn, id, &mut |_| {}).unwrap();
        assert_eq!(unchanged, report(0, 0, 0, 3));

        fs::write(root.join("new.mp3"), b"audio").unwrap();
        fs::write(root.join("song.flac"), b"audio, longer now").unwrap();
        fs::remove_file(root.join("Films/a.MKV")).unwrap();
        let result = scan_source(&mut conn, id, &mut |_| {}).unwrap();
        assert_eq!(result, report(1, 1, 1, 3));
        let names: Vec<String> = paths(&conn).into_iter().map(|(p, _)| p).collect();
        assert!(names.contains(&"new.mp3".to_string()));
        assert!(!names.iter().any(|p| p.ends_with("a.MKV")));
    }

    #[test]
    fn rescan_detects_a_changed_modification_time() {
        let dir = sample_tree();
        let (mut conn, id) = setup(dir.path());
        scan_source(&mut conn, id, &mut |_| {}).unwrap();
        conn.execute(
            "UPDATE media_file SET modified_at = '2000-01-01T00:00:00Z' WHERE path = 'song.flac'",
            [],
        )
        .unwrap();
        let result = scan_source(&mut conn, id, &mut |_| {}).unwrap();
        assert_eq!(result.modified, 1);
    }

    #[test]
    fn removing_a_source_keeps_the_files_on_disk() {
        let dir = sample_tree();
        let (mut conn, id) = setup(dir.path());
        scan_source(&mut conn, id, &mut |_| {}).unwrap();
        conn.execute("DELETE FROM source WHERE id = ?1", [id])
            .unwrap();
        assert!(paths(&conn).is_empty());
        assert!(dir.path().join("song.flac").exists());
        assert!(dir.path().join("Films/a.MKV").exists());
    }

    #[test]
    fn a_missing_folder_is_an_error_and_keeps_the_library() {
        let dir = sample_tree();
        let (mut conn, id) = setup(dir.path());
        scan_source(&mut conn, id, &mut |_| {}).unwrap();
        let gone = dir.path().join("gone");
        conn.execute("UPDATE source SET path = ?1", [gone.to_str()])
            .unwrap();
        assert!(scan_source(&mut conn, id, &mut |_| {}).is_err());
        assert_eq!(paths(&conn).len(), 3);
    }

    #[test]
    fn an_emptied_folder_is_reported_and_keeps_the_library() {
        let dir = sample_tree();
        let (mut conn, id) = setup(dir.path());
        scan_source(&mut conn, id, &mut |_| {}).unwrap();
        fs::remove_dir_all(dir.path().join("Films")).unwrap();
        fs::remove_file(dir.path().join("song.flac")).unwrap();
        let error = scan_source(&mut conn, id, &mut |_| {}).unwrap_err();
        assert!(error.contains("offline"), "{error}");
        assert_eq!(paths(&conn).len(), 3);
    }

    #[test]
    fn the_empty_folder_message_uses_the_singular() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.mp4"), b"video").unwrap();
        let (mut conn, id) = setup(dir.path());
        scan_source(&mut conn, id, &mut |_| {}).unwrap();
        fs::remove_file(dir.path().join("a.mp4")).unwrap();
        let error = scan_source(&mut conn, id, &mut |_| {}).unwrap_err();
        assert!(
            error.contains("the 1 file of the library was kept"),
            "{error}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn an_empty_scan_with_unreadable_folders_reports_them() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("locked")).unwrap();
        fs::write(dir.path().join("a.mp4"), b"video").unwrap();
        let (mut conn, id) = setup(dir.path());
        scan_source(&mut conn, id, &mut |_| {}).unwrap();
        fs::remove_file(dir.path().join("a.mp4")).unwrap();
        let locked = dir.path().join("locked");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read_dir(&locked).is_ok() {
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
            return;
        }
        let result = scan_source(&mut conn, id, &mut |_| {});
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        let error = result.unwrap_err();
        assert!(error.contains("offline"), "{error}");
        assert!(error.contains("1 unreadable folder skipped"), "{error}");
        assert_eq!(paths(&conn).len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_subfolder_keeps_its_files() {
        use std::os::unix::fs::PermissionsExt;
        let dir = sample_tree();
        let (mut conn, id) = setup(dir.path());
        scan_source(&mut conn, id, &mut |_| {}).unwrap();
        let locked = dir.path().join("Films/Sub");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        // Root ignores permissions, so there is nothing to test.
        if fs::read_dir(&locked).is_ok() {
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
            return;
        }
        fs::remove_file(dir.path().join("song.flac")).unwrap_or(());
        let result = scan_source(&mut conn, id, &mut |_| {});
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        let result = result.unwrap();
        assert_eq!(result.skipped, 1);
        assert_eq!(result.removed, 0);
        assert_eq!(paths(&conn).len(), 3);
    }

    #[test]
    fn formats_timestamps_in_iso_8601() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_utc(1_795_896_900), "2026-11-28T20:15:00Z");
        assert_eq!(iso_utc(951_782_400), "2000-02-29T00:00:00Z");
    }
}
