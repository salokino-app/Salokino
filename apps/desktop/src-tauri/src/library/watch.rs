//! Profile-owned playback data. Playback sessions retain their starting profile.
use super::{Library, blocking};
use crate::parental::{Access, Content};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
    path::Path,
};
use tauri::{AppHandle, Emitter, State};

impl Library {
    /// The profile personal data belongs to; `None` until one is selected.
    pub fn active_profile(&self) -> Option<i64> {
        self.profile.get()
    }

    /// For launch fixtures that play before the picker: the profile selected
    /// last, else the first one, never one locked by a PIN.
    pub fn select_remembered_profile(&self) -> Result<(), String> {
        let conn = self.open()?;
        let remembered = crate::profiles::last_active(&conn)?;
        let mut open: Vec<_> = crate::profiles::list(&conn)?
            .into_iter()
            .filter(|p| !p.is_disabled && !p.has_pin)
            .collect();
        open.sort_by_key(|p| Some(p.id) != remembered);
        let profile = open
            .first()
            .ok_or("Create a profile without a PIN first.")?;
        self.profile.set(profile.id);
        Ok(())
    }

    pub(super) fn require_profile(&self) -> Result<i64, String> {
        self.active_profile()
            .ok_or_else(|| "Choose a profile first.".into())
    }
}

/// Refuses a file the profile may not watch.
fn ensure_allowed(conn: &Connection, profile: i64, path: &str) -> Result<(), String> {
    let allowed = Access::load(conn, profile)
        .and_then(|access| access.allows_path(conn, path))
        .map_err(sql)?;
    if allowed {
        Ok(())
    } else {
        Err("This title is not available on this profile.".into())
    }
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

impl Library {
    /// Whether the active profile may play `path`, checked before the current
    /// playback is replaced.
    pub fn ensure_playable(&self, path: &str) -> Result<(), String> {
        ensure_allowed(&self.open()?, self.require_profile()?, path)
    }

    /// Whether `profile` may see the video at `path`.
    pub(crate) fn allows_video(&self, profile: i64, path: &str) -> bool {
        self.open()
            .is_ok_and(|conn| ensure_allowed(&conn, profile, path).is_ok())
    }
}

impl Session {
    pub fn begin(lib: &Library, path: &str, from_start: bool) -> Result<Self, String> {
        let profile = lib.require_profile()?;
        let conn = lib.open()?;
        ensure_allowed(&conn, profile, path)?;
        Self::open(conn, profile, path, from_start)
    }

    /// Like [`Session::begin`] for an item of a content source, which has no
    /// file to rate: parental control applies to the age level of the source.
    pub fn begin_remote(lib: &Library, key: &str, age_rating: Option<u8>) -> Result<Self, String> {
        let profile = lib.require_profile()?;
        let conn = lib.open()?;
        let access = Access::load(&conn, profile).map_err(sql)?;
        if !access.allows(Content::Video(age_rating)) {
            return Err("This title is not available on this profile.".into());
        }
        Self::open(conn, profile, key, false)
    }

    fn open(
        mut conn: Connection,
        profile: i64,
        path: &str,
        from_start: bool,
    ) -> Result<Self, String> {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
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
            "SELECT autoplay_next_episode FROM profile WHERE id=?",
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
    let profile = library.require_profile()?;
    blocking(&library, move |lib| {
        lib.open()?
            .execute(
                "UPDATE profile SET autoplay_next_episode=?2,
                 updated_at=strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id=?1",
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

/// What a video is, from #28: a film, an episode of a series, or unknown.
enum Kind {
    Film,
    Episode {
        series: String,
        season: u16,
        number: u16,
    },
    Other,
}

struct Catalog {
    kinds: HashMap<String, Kind>,
    /// Episodes of each series, by season then episode number.
    series: HashMap<String, Vec<(u16, u16, String)>>,
    /// Files #28 cannot parse, by folder in natural order.
    folders: HashMap<std::path::PathBuf, Vec<String>>,
}

fn video_folders(lib: &Library) -> Result<Catalog, String> {
    let mut found: HashMap<String, Option<String>> = HashMap::new();
    {
        let conn = lib.open()?;
        let mut stmt = conn
            .prepare(
                "SELECT s.path,m.path,d.media_type FROM media_file m
                JOIN source s ON s.id=m.source_id
                LEFT JOIN media_metadata d ON d.file_id=m.id WHERE m.kind='video'",
            )
            .map_err(sql)?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            })
            .map_err(sql)?;
        for row in rows {
            let (root, relative, media_type) = row.map_err(sql)?;
            found.insert(
                Path::new(&root).join(relative).display().to_string(),
                media_type,
            );
        }
    }
    for dir in crate::player::video_dirs().unwrap_or_default() {
        for path in crate::player::list_files(&dir) {
            found.entry(path).or_default();
        }
    }
    let mut catalog = Catalog {
        kinds: HashMap::new(),
        series: HashMap::new(),
        folders: HashMap::new(),
    };
    for (path, media_type) in found {
        let kind = match (
            super::filename::parse(Path::new(&path)),
            media_type.as_deref(),
        ) {
            (_, Some("movie")) | (Some(super::filename::Name::Film { .. }), _) => Kind::Film,
            (
                Some(super::filename::Name::Episode {
                    title,
                    season,
                    episode,
                }),
                _,
            ) => Kind::Episode {
                series: title.to_lowercase(),
                season,
                number: episode,
            },
            (None, _) => Kind::Other,
        };
        match &kind {
            Kind::Episode {
                series,
                season,
                number,
            } => catalog.series.entry(series.clone()).or_default().push((
                *season,
                *number,
                path.clone(),
            )),
            Kind::Other => {
                if let Some(folder) = Path::new(&path).parent() {
                    catalog
                        .folders
                        .entry(folder.into())
                        .or_default()
                        .push(path.clone());
                }
            }
            Kind::Film => {}
        }
        catalog.kinds.insert(path, kind);
    }
    for episodes in catalog.series.values_mut() {
        episodes.sort_by(|a, b| {
            (a.0, a.1)
                .cmp(&(b.0, b.1))
                .then_with(|| natural(&a.2, &b.2))
        });
    }
    for paths in catalog.folders.values_mut() {
        paths.sort_by(|a, b| natural(a, b));
    }
    Ok(catalog)
}

/// Identity shared by the files that follow each other: a series, or a folder
/// of files #28 cannot parse. Films and lone files have none.
fn series_of(catalog: &Catalog, path: &str) -> Option<String> {
    match catalog.kinds.get(path)? {
        Kind::Film => None,
        Kind::Episode { series, .. } => Some(format!("series:{series}")),
        Kind::Other => {
            let folder = Path::new(path).parent()?;
            (catalog.folders.get(folder)?.len() > 1).then(|| format!("folder:{}", folder.display()))
        }
    }
}

/// The episode after this one: next number, then the next season; specials
/// (season 0) are never picked, and a film has none.
fn next_episode<'a>(catalog: &'a Catalog, path: &str) -> Option<&'a str> {
    match catalog.kinds.get(path)? {
        Kind::Film => None,
        Kind::Episode {
            series,
            season,
            number,
        } => catalog
            .series
            .get(series)?
            .iter()
            .find(|(s, n, p)| *s > 0 && (*s, *n) > (*season, *number) && p != path)
            .map(|(_, _, p)| p.as_str()),
        Kind::Other => {
            let items = catalog.folders.get(Path::new(path).parent()?)?;
            let index = items.iter().position(|p| p == path)?;
            items.get(index + 1).map(String::as_str)
        }
    }
}

pub fn autoplay_candidate(
    lib: &Library,
    profile: i64,
    path: &str,
) -> Result<Option<String>, String> {
    if Some(profile) != lib.active_profile() || !autoplay(lib, profile)? {
        return Ok(None);
    }
    let folders = video_folders(lib)?;
    let next = next_episode(&folders, path)
        .filter(|p| lib.ensure_playable(p).is_ok())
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

pub(super) fn watch_view(lib: &Library, profile: i64) -> Result<WatchView, String> {
    let conn = lib.open()?;
    let access = Access::load(&conn, profile).map_err(sql)?;
    let allowed = |path: &str| access.allows_path(&conn, path).unwrap_or(false);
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
    let mut series: HashSet<String> = HashSet::new();
    let mut continue_watching = Vec::new();
    for p in &progress {
        if let Some(group) = series_of(&folders, &p.path)
            && !series.insert(group)
        {
            continue;
        }
        let candidate = if p.finished {
            next_episode(&folders, &p.path)
        } else {
            Some(p.path.as_str())
        };
        if let Some(path) = candidate.filter(|p| allowed(p)) {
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
        // Kept until here: a finished episode still leads to an allowed next one.
        progress: progress.into_iter().filter(|p| allowed(&p.path)).collect(),
        continue_watching,
    })
}
#[tauri::command]
pub async fn library_watch_state(library: State<'_, Library>) -> Result<WatchView, String> {
    blocking(&library, |lib| watch_view(&lib, lib.require_profile()?)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A library with profiles 1 and 2, the first one active.
    fn library(db: std::path::PathBuf) -> Library {
        let lib = Library::new(db);
        let mut conn = lib.open().unwrap();
        for name in ["Alex", "Sam"] {
            crate::profiles::create(&mut conn, name, crate::profiles::Role::Viewer, Some("1234"))
                .unwrap();
        }
        lib.profile.set(1);
        lib
    }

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
        let lib = library(db.clone());
        let mut s = Session::begin(&lib, "movie", false).unwrap();
        s.sampled = true;
        s.position = 29_999;
        s.save(&lib, false).unwrap();
        assert!(watch_view(&lib, 1).unwrap().progress.is_empty());
        s.position = 30_000;
        s.save(&lib, true).unwrap();

        let lib = Library::new(db);
        assert!(Session::begin(&lib, "movie", false).is_err());
        lib.profile.set(1);
        let mut replay = Session::begin(&lib, "movie", false).unwrap();
        assert_eq!(replay.position, 25_000);
        replay.duration = Some(1_000_000);
        replay.position = 900_000;
        replay.sampled = true;
        lib.profile.set(2);
        replay.save(&lib, true).unwrap();
        assert!(watch_view(&lib, 2).unwrap().progress.is_empty());
        assert_eq!(Session::begin(&lib, "movie", false).unwrap().position, 0);
        lib.profile.set(1);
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
        let lib = library(dir.path().join("library.db"));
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
        conn.execute("UPDATE profile SET autoplay_next_episode=0 WHERE id=1", [])
            .unwrap();
        assert_eq!(autoplay_candidate(&lib, 1, &path(2)).unwrap(), None);
        assert!(autoplay(&lib, 2).unwrap());
        conn.execute("UPDATE profile SET autoplay_next_episode=1 WHERE id=1", [])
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

    #[test]
    fn next_episode_follows_seasons_skips_specials_and_ignores_films() {
        let dir = tempfile::tempdir().unwrap();
        let lib = library(dir.path().join("library.db"));
        let conn = lib.open().unwrap();
        let root = dir.path().to_str().unwrap();
        conn.execute("INSERT INTO source(name,path) VALUES ('TV',?)", [root])
            .unwrap();
        let names = [
            "Show/Season 1/Show.S01E09.mkv",
            "Show/Season 1/Show.S01E10.mkv",
            "Show/Season 2/Show.S02E01.mkv",
            "Show/Season 0/Show.S00E01.mkv",
            "Arrival (2016).mkv",
            "Arrival (2016) Extended.mkv",
        ];
        for name in names {
            let file = dir.path().join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, []).unwrap();
            conn.execute("INSERT INTO media_file(source_id,path,kind,size_bytes,modified_at) VALUES (1,?,'video',0,'')",[name]).unwrap();
        }
        conn.execute("INSERT INTO media_metadata(file_id,tmdb_id,media_type,title) VALUES (5,1,'movie','Arrival')", []).unwrap();
        let path = |n: &str| dir.path().join(n).display().to_string();
        let catalog = video_folders(&lib).unwrap();
        let next = |n: &str| next_episode(&catalog, &path(n)).map(str::to_owned);
        assert_eq!(
            next("Show/Season 1/Show.S01E09.mkv"),
            Some(path("Show/Season 1/Show.S01E10.mkv"))
        );
        assert_eq!(
            next("Show/Season 1/Show.S01E10.mkv"),
            Some(path("Show/Season 2/Show.S02E01.mkv"))
        );
        assert_eq!(next("Show/Season 2/Show.S02E01.mkv"), None);
        assert_eq!(
            next("Show/Season 0/Show.S00E01.mkv"),
            Some(path("Show/Season 1/Show.S01E09.mkv"))
        );
        assert_eq!(next("Arrival (2016).mkv"), None);
        assert_eq!(next("Arrival (2016) Extended.mkv"), None);
        let id: Option<i64> = conn
            .query_row(
                "SELECT file_id FROM playback_item WHERE id=?",
                [playback_item(&conn, &path("Arrival (2016).mkv")).unwrap()],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(id, Some(5));
    }
}
