//! Parental control (#75, data-model-users.md). [`Access`] is the single rule
//! saying what a profile may see; every listing and playback path asks it.

pub mod commands;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Serialize;

use crate::{auth::pin, library::file_in};

/// The age levels of ADR-017.
pub const AGE_LEVELS: [u8; 5] = [0, 7, 12, 16, 18];

/// What is known about an item for parental filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    /// Films, series and episodes: the age level, `None` when unrated.
    Video(Option<u8>),
    /// Music and podcasts: the explicit flag.
    Audio { explicit: bool },
}

/// The restrictions of a child profile, without the PIN.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    pub max_age_rating: u8,
    pub allow_explicit: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Level {
    Full,
    Child(Rules),
    Nothing,
}

/// What one profile may see. Load it again for each request: the rules can
/// change at any time.
#[derive(Debug, Clone, Copy)]
pub struct Access(Level);

impl Access {
    /// An unknown or disabled profile, or a child without rules, sees nothing.
    pub fn load(conn: &Connection, profile: i64) -> rusqlite::Result<Self> {
        let row = conn
            .query_row(
                "SELECT p.kind = 'child', c.max_age_rating, c.allow_explicit
                 FROM profile p LEFT JOIN parental_control c ON c.profile_id = p.id
                 WHERE p.id = ?1 AND p.is_disabled = 0",
                [profile],
                |r| {
                    Ok((
                        r.get::<_, bool>(0)?,
                        r.get::<_, Option<u8>>(1)?,
                        r.get::<_, Option<bool>>(2)?,
                    ))
                },
            )
            .optional()?;
        Ok(Self(match row {
            Some((false, ..)) => Level::Full,
            Some((true, Some(max_age_rating), Some(allow_explicit))) => Level::Child(Rules {
                max_age_rating,
                allow_explicit,
            }),
            _ => Level::Nothing,
        }))
    }

    pub fn allows(self, content: Content) -> bool {
        match (self.0, content) {
            (Level::Full, _) => true,
            (Level::Nothing, _) => false,
            (Level::Child(rules), Content::Video(age)) => {
                age.is_some_and(|age| age <= rules.max_age_rating)
            }
            (Level::Child(rules), Content::Audio { explicit }) => rules.allow_explicit || !explicit,
        }
    }

    /// Whether the file at `path` may be shown or played. A file outside the
    /// library has no rating, so a child cannot have it.
    pub fn allows_path(self, conn: &Connection, path: &str) -> rusqlite::Result<bool> {
        match self.0 {
            Level::Full => return Ok(true),
            Level::Nothing => return Ok(false),
            Level::Child(_) => {}
        }
        let Some((file, kind)) = file_in(conn, path)? else {
            return Ok(false);
        };
        Ok(self.allows(content_of(conn, file, &kind)?))
    }
}

/// The parental facts of a scanned file.
fn content_of(conn: &Connection, file: i64, kind: &str) -> rusqlite::Result<Content> {
    if kind == "video" {
        let age = conn
            .query_row(
                "SELECT age_rating FROM media_metadata WHERE file_id = ?1",
                [file],
                |r| r.get(0),
            )
            .optional()?;
        return Ok(Content::Video(age.flatten()));
    }
    // Explicit flags come with the music tables (#77); until then none is known.
    let tagged: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = 'track')",
        [],
        |r| r.get(0),
    )?;
    let explicit = tagged
        && conn
            .query_row(
                "SELECT t.is_explicit OR a.is_explicit FROM track t
                 JOIN album a ON a.id = t.album_id WHERE t.file_id = ?1",
                [file],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(false);
    Ok(Content::Audio { explicit })
}

/// Makes a viewer a child profile, or changes its rules. The parental PIN is
/// needed the first time and kept when `new_pin` is `None`. The caller checks
/// that `admin` is authorized.
pub fn set(
    conn: &mut Connection,
    admin: i64,
    profile: i64,
    rules: Rules,
    new_pin: Option<&str>,
) -> Result<(), String> {
    let sql = |e: rusqlite::Error| e.to_string();
    if !AGE_LEVELS.contains(&rules.max_age_rating) {
        return Err("The age level is 0, 7, 12, 16 or 18.".into());
    }
    let new_hash = new_pin.map(pin::hash_new).transpose()?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(sql)?;
    let role: Option<String> = tx
        .query_row("SELECT role FROM profile WHERE id = ?1", [profile], |r| {
            r.get(0)
        })
        .optional()
        .map_err(sql)?;
    match role.as_deref() {
        None => return Err("This profile no longer exists.".into()),
        Some("admin") => return Err("A kids profile cannot be an admin.".into()),
        Some(_) => {}
    }
    let stored: Option<String> = tx
        .query_row(
            "SELECT pin_hash FROM parental_control WHERE profile_id = ?1",
            [profile],
            |r| r.get(0),
        )
        .optional()
        .map_err(sql)?;
    let hash = new_hash
        .or(stored)
        .ok_or("Choose a parental PIN for this kids profile.")?;
    tx.execute(
        "INSERT OR REPLACE INTO parental_control
         (profile_id, max_age_rating, allow_explicit, pin_hash, updated_by_profile_id)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            profile,
            rules.max_age_rating,
            rules.allow_explicit,
            hash,
            admin
        ],
    )
    .map_err(sql)?;
    tx.execute(
        "UPDATE profile SET kind = 'child',
         updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
        [profile],
    )
    .map_err(sql)?;
    tx.commit().map_err(sql)
}

/// Makes a child profile an adult one again.
pub fn remove(conn: &mut Connection, profile: i64) -> Result<(), String> {
    let sql = |e: rusqlite::Error| e.to_string();
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(sql)?;
    tx.execute(
        "DELETE FROM parental_control WHERE profile_id = ?1",
        [profile],
    )
    .map_err(sql)?;
    tx.execute(
        "UPDATE profile SET kind = 'adult',
         updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
        [profile],
    )
    .map_err(sql)?;
    tx.commit().map_err(sql)
}

#[cfg(test)]
mod tests;
