//! What the extension host sees of the application. Each answer is limited to
//! the acting profile, which these adapters receive from the host.
use std::{path::Path, sync::Arc};

use media_core::extensions::{
    self as host, ErrorCode, HostError, LibraryItem, PlaybackState, PlaybackStatus,
};
use tauri::AppHandle;

use crate::{
    library::Library,
    parental::{Access, Content},
    player::{Control, Current},
};

pub struct Profiles(pub Library);

impl host::Profiles for Profiles {
    /// 0 is no profile: it owns nothing and is allowed nothing.
    fn active(&self) -> i64 {
        self.0.active_profile().unwrap_or(0)
    }

    fn allows_age(&self, profile: i64, age_rating: Option<u8>) -> bool {
        self.0.open().is_ok_and(|conn| {
            Access::load(&conn, profile)
                .is_ok_and(|access| access.allows(Content::Video(age_rating)))
        })
    }

    fn allows_audio(&self, profile: i64, explicit: bool) -> bool {
        self.0.open().is_ok_and(|conn| {
            Access::load(&conn, profile)
                .is_ok_and(|access| access.allows(Content::Audio { explicit }))
        })
    }
}

fn unavailable(error: impl std::fmt::Display) -> HostError {
    HostError::new(ErrorCode::Unavailable, error.to_string())
}

impl host::Library for Profiles {
    fn list(
        &self,
        profile: i64,
        query: Option<&str>,
        offset: u64,
        limit: u32,
    ) -> Result<Vec<LibraryItem>, HostError> {
        let conn = self.0.open().map_err(unavailable)?;
        let access = Access::load(&conn, profile).map_err(unavailable)?;
        let mut statement = conn
            .prepare(
                "SELECT f.id, coalesce(d.media_type, iif(k.id IS NULL, f.kind, 'track')),
                        coalesce(d.title, k.title, t.filename), coalesce(d.year, a.year),
                        d.age_rating, f.kind, s.path, f.path,
                        iif(f.kind = 'audio', coalesce(k.is_explicit OR a.is_explicit, 0), NULL)
                 FROM media_file f JOIN source s ON s.id = f.source_id
                 JOIN browse_title t ON t.rowid = f.id
                 LEFT JOIN media_metadata d ON d.file_id = f.id
                 LEFT JOIN track k ON k.file_id = f.id
                 LEFT JOIN album a ON a.id = k.album_id
                 WHERE ?1 IS NULL
                    OR instr(lower(coalesce(d.title, k.title, t.filename)), lower(?1)) > 0
                 ORDER BY f.id",
            )
            .map_err(unavailable)?;
        let rows = statement
            .query_map([query], |row| {
                let kind: String = row.get(1)?;
                let item = LibraryItem {
                    id: row.get(0)?,
                    kind: match kind.as_str() {
                        "movie" => "film".into(),
                        _ => kind,
                    },
                    title: row.get::<_, String>(2)?.chars().take(1000).collect(),
                    year: row
                        .get::<_, Option<u16>>(3)?
                        .filter(|year| (1800..=3000).contains(year)),
                    age_rating: row.get(4)?,
                    explicit: row.get(8)?,
                };
                let path = Path::new(&row.get::<_, String>(6)?).join(row.get::<_, String>(7)?);
                Ok((item, path))
            })
            .map_err(unavailable)?;
        let mut items = Vec::new();
        let mut skipped = 0;
        for row in rows {
            let (item, path) = row.map_err(unavailable)?;
            if !access
                .allows_path(&conn, &path.to_string_lossy())
                .map_err(unavailable)?
            {
                continue;
            }
            if skipped < offset {
                skipped += 1;
                continue;
            }
            if items.len() == limit as usize {
                break;
            }
            items.push(item);
        }
        Ok(items)
    }
}

/// The player, or a fake of it in tests.
pub trait Player: Send + Sync {
    fn current(&self) -> Option<Current>;
    /// `false` when `owner` refuses what is playing; nothing is then done.
    fn control(&self, owner: &dyn Fn(&Current) -> bool, control: Control) -> Result<bool, String>;
}

pub struct AppPlayer(pub AppHandle);

impl Player for AppPlayer {
    fn current(&self) -> Option<Current> {
        crate::player::current_playback(&self.0)
    }

    fn control(&self, owner: &dyn Fn(&Current) -> bool, control: Control) -> Result<bool, String> {
        crate::player::control_playback(&self.0, owner, control)
    }
}

/// A player that plays nothing.
#[cfg(test)]
pub struct AppPlayerStub;

#[cfg(test)]
impl Player for AppPlayerStub {
    fn current(&self) -> Option<Current> {
        None
    }

    fn control(&self, _: &dyn Fn(&Current) -> bool, _: Control) -> Result<bool, String> {
        Ok(false)
    }
}

pub struct Playback(pub Arc<dyn Player>);

impl Playback {
    fn command(
        &self,
        profile: i64,
        session: Option<&str>,
        control: Control,
    ) -> Result<(), HostError> {
        let owner = |current: &Current| {
            current.profile == profile && session.is_none_or(|s| s == current.session.to_string())
        };
        if self.0.control(&owner, control).map_err(unavailable)? {
            Ok(())
        } else {
            Err(HostError::new(ErrorCode::NoSession, "nothing to control"))
        }
    }
}

impl host::Playback for Playback {
    fn state(&self, profile: i64) -> PlaybackState {
        match self.0.current().filter(|c| c.profile == profile) {
            Some(current) => PlaybackState {
                session: Some(current.session.to_string()),
                status: if current.paused {
                    PlaybackStatus::Paused
                } else {
                    PlaybackStatus::Playing
                },
                position_ms: current.position_ms,
                duration_ms: current.duration_ms,
                title: current.title.clone(),
            },
            None => PlaybackState {
                session: None,
                status: PlaybackStatus::Idle,
                position_ms: 0,
                duration_ms: None,
                title: None,
            },
        }
    }

    fn pause(&self, profile: i64, session: Option<&str>) -> Result<(), HostError> {
        self.command(profile, session, Control::Pause)
    }

    fn resume(&self, profile: i64, session: Option<&str>) -> Result<(), HostError> {
        self.command(profile, session, Control::Resume)
    }

    fn stop(&self, profile: i64, session: Option<&str>) -> Result<(), HostError> {
        self.command(profile, session, Control::Stop)
    }
}
