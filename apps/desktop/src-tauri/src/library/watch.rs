//! Profile-owned playback data. Playback sessions retain their starting profile.
use super::{Library, blocking};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
    path::Path,
    sync::atomic::Ordering::SeqCst,
};
use tauri::{AppHandle, Emitter, State};

pub fn default_profile() -> i64 {
    1
}
impl Library {
    pub fn active_profile(&self) -> i64 {
        self.profile.load(SeqCst)
    }
}

pub fn parental_control_allows_playback(_profile: i64, _path: &str) -> bool {
    true
}

fn sql(e: rusqlite::Error) -> String {
    e.to_string()
}

/// Link indexed videos to their scanner-owned row. Drop-folder videos have no file_id.
fn playback_item(conn: &Connection, path: &str) -> rusqlite::Result<i64> {
    let mut sources = conn.prepare("SELECT id,path FROM source")?;
    let mut file_id: Option<i64> = None;
    for row in sources.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (source, root) = row?;
        if let Ok(relative) = Path::new(path).strip_prefix(root) {
            file_id = conn
                .query_row(
                    "SELECT id FROM media_file WHERE source_id=?1 AND path=?2",
                    params![source, relative.to_str()],
                    |r| r.get(0),
                )
                .optional()?;
            break;
        }
    }
    conn.query_row(
        "INSERT INTO playback_item(path,file_id) VALUES (?1,?2)
        ON CONFLICT(path) DO UPDATE SET file_id=excluded.file_id RETURNING id",
        params![path, file_id],
        |r| r.get(0),
    )
}

pub struct Session {
    pub id: i64,
    pub profile: i64,
    pub path: String,
    media: i64,
    pub position: i64,
    pub duration: Option<i64>,
    previous_finished: bool,
    pub sampled: bool,
}

impl Session {
    pub fn begin(lib: &Library, path: &str, from_start: bool) -> Result<Self, String> {
        let profile = lib.active_profile();
        let mut conn = lib.open()?;
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(sql)?;
        tx.execute(
            "INSERT OR IGNORE INTO playback_profile(id) VALUES (?)",
            [profile],
        )
        .map_err(sql)?;
        let media = playback_item(&tx, path).map_err(sql)?;
        let previous = tx
            .query_row(
                "SELECT position_ms,status='finished' FROM watch_progress
            WHERE profile_id=?1 AND media_id=?2",
                params![profile, media],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, bool>(1)?)),
            )
            .optional()
            .map_err(sql)?;
        let (saved, previous_finished) = previous.unwrap_or_default();
        let position = if previous_finished || from_start {
            0
        } else {
            (saved - 5000).max(0)
        };
        tx.execute(
            "INSERT INTO watch_history(profile_id,media_kind,media_id,start_position_ms)
            VALUES (?1,'video',?2,?3)",
            params![profile, media, position],
        )
        .map_err(sql)?;
        let id = tx.last_insert_rowid();
        tx.commit().map_err(sql)?;
        Ok(Self {
            id,
            profile,
            path: path.into(),
            media,
            position,
            duration: None,
            previous_finished,
            sampled: false,
        })
    }

    pub fn save(&mut self, lib: &Library, end: bool) -> Result<(), String> {
        let mut conn = lib.open()?;
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(sql)?;
        // Removing the source cascades its history. A late stop must not recreate it.
        if !tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM watch_history WHERE id=?1 AND profile_id=?2 AND media_id=?3)",
                params![self.id, self.profile, self.media],|r|r.get::<_,bool>(0),
            )
            .map_err(sql)?
        {
            return Ok(());
        }
        let p = self.position;
        // A replay retains its watched badge through exactly 30 seconds.
        let preserve = self.previous_finished && p <= 30_000;
        let finished = self.sampled && completed(p, self.duration);
        if self.sampled && !preserve {
            if p >= 30_000 {
                tx.execute("INSERT INTO watch_progress VALUES (?1,'video',?2,?3,?4,?5,strftime('%Y-%m-%dT%H:%M:%fZ','now'))
                    ON CONFLICT(profile_id,media_kind,media_id) DO UPDATE SET position_ms=excluded.position_ms,
                    duration_ms=COALESCE(excluded.duration_ms,watch_progress.duration_ms),status=excluded.status,updated_at=excluded.updated_at",
                    params![self.profile,self.media,p,self.duration,if finished {"finished"} else {"in_progress"}]).map_err(sql)?;
            } else {
                tx.execute(
                    "DELETE FROM watch_progress WHERE profile_id=?1 AND media_id=?2",
                    params![self.profile, self.media],
                )
                .map_err(sql)?;
            }
        }
        tx.execute("UPDATE watch_history SET completed=MAX(completed,?1), end_position_ms=?2,
            ended_at=CASE WHEN ?3 THEN strftime('%Y-%m-%dT%H:%M:%fZ','now') ELSE NULL END WHERE id=?4 AND profile_id=?5",
            params![finished,p,end,self.id,self.profile]).map_err(sql)?;
        tx.commit().map_err(sql)?;
        if !preserve && self.sampled {
            self.previous_finished = false;
        }
        Ok(())
    }
}

fn completed(position: i64, duration: Option<i64>) -> bool {
    duration.is_some_and(|d| {
        d > 0
            && position > 0
            && (i128::from(position) * 100 >= i128::from(d) * 95 || d - position < 120_000)
    })
}

pub fn autoplay(lib: &Library, profile: i64) -> Result<bool, String> {
    Ok(lib
        .open()?
        .query_row(
            "SELECT autoplay_next_episode FROM playback_profile WHERE id=?",
            [profile],
            |r| r.get(0),
        )
        .optional()
        .map_err(sql)?
        .unwrap_or(true))
}

#[tauri::command]
pub async fn library_set_autoplay(
    app: AppHandle,
    library: State<'_, Library>,
    enabled: bool,
) -> Result<(), String> {
    let profile = library.active_profile();
    blocking(&library, move |lib| {
        lib.open()?
            .execute(
                "INSERT INTO playback_profile(id,autoplay_next_episode) VALUES (?1,?2)
        ON CONFLICT(id) DO UPDATE SET autoplay_next_episode=excluded.autoplay_next_episode",
                params![profile, enabled],
            )
            .map_err(sql)?;
        app.emit("watch-changed", profile)
            .map_err(|e| e.to_string())
    })
    .await
}

// Natural order without parsing arbitrarily long digit runs into integers.
fn natural(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.as_bytes(), b.as_bytes());
    while let (Some(&l), Some(&r)) = (x.first(), y.first()) {
        if l.is_ascii_digit() && r.is_ascii_digit() {
            let i = x.iter().take_while(|c| c.is_ascii_digit()).count();
            let j = y.iter().take_while(|c| c.is_ascii_digit()).count();
            let left = &x[x[..i].iter().take_while(|c| **c == b'0').count()..i];
            let right = &y[y[..j].iter().take_while(|c| **c == b'0').count()..j];
            let order = left.len().cmp(&right.len()).then(left.cmp(right));
            if order != Ordering::Equal {
                return order;
            }
            x = &x[i..];
            y = &y[j..];
        } else {
            let order = l.to_ascii_lowercase().cmp(&r.to_ascii_lowercase());
            if order != Ordering::Equal {
                return order;
            }
            x = &x[1..];
            y = &y[1..];
        }
    }
    x.len().cmp(&y.len()).then(a.cmp(b))
}

type Folders = HashMap<std::path::PathBuf, Vec<String>>;

fn video_folders(lib: &Library) -> Result<Folders, String> {
    let mut files: Vec<String> = super::list_media(lib, Some("video".into()))?
        .into_iter()
        .map(|m| m.path)
        .collect();
    for dir in crate::player::video_dirs().unwrap_or_default() {
        files.extend(crate::player::list_files(&dir));
    }
    let mut folders = Folders::new();
    for path in files {
        if let Some(folder) = Path::new(&path).parent() {
            folders.entry(folder.into()).or_default().push(path);
        }
    }
    for paths in folders.values_mut() {
        paths.sort_by(|a, b| natural(a, b));
        paths.dedup();
    }
    Ok(folders)
}

/// Replace this folder grouping and order with #28 series/season/episode identity.
fn siblings<'a>(folders: &'a Folders, path: &str) -> &'a [String] {
    Path::new(path)
        .parent()
        .and_then(|p| folders.get(p))
        .map(Vec::as_slice)
        .unwrap_or_default()
}
fn next_episode<'a>(folders: &'a Folders, path: &str) -> Option<&'a str> {
    let items = siblings(folders, path);
    items
        .iter()
        .position(|p| p == path)
        .and_then(|i| items.get(i + 1))
        .map(String::as_str)
}

pub fn autoplay_candidate(
    lib: &Library,
    profile: i64,
    path: &str,
) -> Result<Option<String>, String> {
    if profile != lib.active_profile() || !autoplay(lib, profile)? {
        return Ok(None);
    }
    let folders = video_folders(lib)?;
    let next = next_episode(&folders, path)
        .filter(|p| parental_control_allows_playback(profile, p))
        .ok_or("No next episode is available.")?;
    if !Path::new(next).is_file() {
        return Err("The next episode or its source is unavailable.".into());
    }
    Ok(Some(next.into()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchView {
    profile_id: i64,
    autoplay: bool,
    progress: Vec<Progress>,
    continue_watching: Vec<ContinueItem>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ContinueItem {
    path: String,
    available: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    path: String,
    position_ms: i64,
    finished: bool,
    available: bool,
}

fn watch_view(lib: &Library, profile: i64) -> Result<WatchView, String> {
    let conn = lib.open()?;
    let mut stmt=conn.prepare("SELECT i.path,p.position_ms,p.status='finished' FROM watch_progress p
        JOIN playback_item i ON i.id=p.media_id WHERE p.profile_id=? ORDER BY p.updated_at DESC,p.rowid DESC").map_err(sql)?;
    let progress = stmt
        .query_map([profile], |r| {
            let path: String = r.get(0)?;
            Ok(Progress {
                available: Path::new(&path).is_file(),
                path,
                position_ms: r.get(1)?,
                finished: r.get(2)?,
            })
        })
        .map_err(sql)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(sql)?;
    let folders = video_folders(lib)?;
    let mut series = HashSet::new();
    let mut continue_watching = Vec::new();
    for p in &progress {
        if siblings(&folders, &p.path).len() > 1 && !series.insert(Path::new(&p.path).parent()) {
            continue;
        }
        let candidate = if p.finished {
            next_episode(&folders, &p.path)
        } else {
            Some(p.path.as_str())
        };
        if let Some(path) = candidate.filter(|p| parental_control_allows_playback(profile, p)) {
            continue_watching.push(ContinueItem {
                path: path.to_owned(),
                available: Path::new(path).is_file(),
            });
            if continue_watching.len() == 20 {
                break;
            }
        }
    }
    Ok(WatchView {
        profile_id: profile,
        autoplay: autoplay(lib, profile)?,
        progress,
        continue_watching,
    })
}
#[tauri::command]
pub async fn library_watch_state(library: State<'_, Library>) -> Result<WatchView, String> {
    blocking(&library, |lib| watch_view(&lib, lib.active_profile())).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn completion_boundaries() {
        assert!(!completed(9_499_999, Some(10_000_000)));
        assert!(completed(9_500_000, Some(10_000_000)));
        assert!(!completed(880_000, Some(1_000_000)));
        assert!(completed(880_001, Some(1_000_000)));
        assert!(!completed(1_000_000, None));
    }

    #[test]
    fn sessions_survive_restart_and_belong_to_the_starting_profile() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("library.db");
        let lib = Library::new(db.clone());
        let mut s = Session::begin(&lib, "movie", false).unwrap();
        s.sampled = true;
        s.position = 29_999;
        s.save(&lib, false).unwrap();
        assert!(watch_view(&lib, 1).unwrap().progress.is_empty());
        s.position = 30_000;
        s.save(&lib, true).unwrap();

        let lib = Library::new(db);
        let mut replay = Session::begin(&lib, "movie", false).unwrap();
        assert_eq!(replay.position, 25_000);
        replay.duration = Some(1_000_000);
        replay.position = 900_000;
        replay.sampled = true;
        lib.profile.store(2, SeqCst);
        replay.save(&lib, true).unwrap();
        assert!(watch_view(&lib, 2).unwrap().progress.is_empty());
        assert_eq!(Session::begin(&lib, "movie", false).unwrap().position, 0);
        lib.profile.store(1, SeqCst);
        let mut replay = Session::begin(&lib, "movie", false).unwrap();
        assert_eq!(replay.position, 0);
        replay.sampled = true;
        replay.position = 30_000;
        replay.save(&lib, false).unwrap();
        assert!(watch_view(&lib, 1).unwrap().progress[0].finished);
        replay.position += 1;
        replay.save(&lib, true).unwrap();
        assert!(!watch_view(&lib, 1).unwrap().progress[0].finished);
        assert_eq!(Session::begin(&lib, "movie", true).unwrap().position, 0);
        let conn = lib.open().unwrap();
        let history:Vec<(i64,i64,bool)>=conn.prepare("SELECT start_position_ms,end_position_ms,completed FROM watch_history WHERE profile_id=1 AND ended_at IS NOT NULL ORDER BY id").unwrap().query_map([],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap().collect::<Result<_,_>>().unwrap();
        assert_eq!(
            history,
            [
                (0, 30_000, false),
                (25_000, 900_000, true),
                (0, 30_001, false)
            ]
        );
    }

    #[test]
    fn next_episode_is_natural_profile_scoped_and_keeps_offline_candidates() {
        let dir = tempfile::tempdir().unwrap();
        let lib = Library::new(dir.path().join("library.db"));
        let conn = lib.open().unwrap();
        let root = dir.path().to_str().unwrap();
        conn.execute("INSERT INTO source(name,path) VALUES ('Series',?)", [root])
            .unwrap();
        for name in ["Episode 10.mp4", "Episode 2.mp4", "Episode 1.mp4"] {
            fs::write(dir.path().join(name), []).unwrap();
            conn.execute("INSERT INTO media_file(source_id,path,kind,size_bytes,modified_at) VALUES (1,?,'video',0,'')",[name]).unwrap();
        }
        let path = |n| {
            dir.path()
                .join(format!("Episode {n}.mp4"))
                .display()
                .to_string()
        };
        let mut s = Session::begin(&lib, &path(2), false).unwrap();
        s.duration = Some(1_000_000);
        s.position = 930_000;
        s.sampled = true;
        s.save(&lib, true).unwrap();
        assert_eq!(
            autoplay_candidate(&lib, 1, &path(2)).unwrap(),
            Some(path(10))
        );
        assert!(
            autoplay_candidate(&lib, 1, &path(10))
                .unwrap_err()
                .contains("No next")
        );
        assert_eq!(autoplay_candidate(&lib, 2, &path(2)).unwrap(), None);
        conn.execute(
            "UPDATE playback_profile SET autoplay_next_episode=0 WHERE id=1",
            [],
        )
        .unwrap();
        assert_eq!(autoplay_candidate(&lib, 1, &path(2)).unwrap(), None);
        assert!(autoplay(&lib, 2).unwrap());
        conn.execute(
            "UPDATE playback_profile SET autoplay_next_episode=1 WHERE id=1",
            [],
        )
        .unwrap();
        fs::remove_file(path(10)).unwrap();
        assert!(
            autoplay_candidate(&lib, 1, &path(2))
                .unwrap_err()
                .contains("unavailable")
        );
        let view = watch_view(&lib, 1).unwrap();
        assert_eq!(view.continue_watching.len(), 1);
        assert_eq!(view.continue_watching[0].path, path(10));
        assert!(!view.continue_watching[0].available);
        conn.execute("DELETE FROM source", []).unwrap();
        s.save(&lib, true).unwrap();
        assert!(watch_view(&lib, 1).unwrap().progress.is_empty());
    }
}
