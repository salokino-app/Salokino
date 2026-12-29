//! Local profiles (docs/architecture/data-model-users.md): an account and its
//! profile are the same row, and personal data hangs from it.

mod active;
pub mod commands;

pub use active::ActiveProfile;

use crate::{
    auth::{AuthError, pin as auth_pin},
    parental::Rules,
};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

/// Event telling the interface to read the profiles again.
pub const PROFILE_CHANGED_EVENT: &str = "profile-changed";

/// Longest name shown in the picker.
const MAX_NAME_LENGTH: usize = 40;

/// Setting holding the profile selected last, which the picker focuses.
const LAST_ACTIVE: &str = "profile.last_active";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Admin,
    Viewer,
}

impl Role {
    fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Viewer => "viewer",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Adult,
    Child,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: i64,
    pub name: String,
    pub role: Role,
    pub kind: Kind,
    pub is_disabled: bool,
    /// Opening the profile asks for a PIN.
    pub has_pin: bool,
    /// The restrictions of a child profile.
    pub parental: Option<Rules>,
}

const COLUMNS: &str = "id, name, role, kind, is_disabled, lock_pin_hash IS NOT NULL,
    (SELECT max_age_rating FROM parental_control WHERE profile_id = profile.id),
    (SELECT allow_explicit FROM parental_control WHERE profile_id = profile.id)";

fn from_row(row: &Row) -> rusqlite::Result<Profile> {
    Ok(Profile {
        id: row.get(0)?,
        name: row.get(1)?,
        role: if row.get::<_, String>(2)? == "admin" {
            Role::Admin
        } else {
            Role::Viewer
        },
        kind: if row.get::<_, String>(3)? == "child" {
            Kind::Child
        } else {
            Kind::Adult
        },
        is_disabled: row.get(4)?,
        has_pin: row.get(5)?,
        parental: match (row.get(6)?, row.get(7)?) {
            (Some(max_age_rating), Some(allow_explicit)) => Some(Rules {
                max_age_rating,
                allow_explicit,
            }),
            _ => None,
        },
    })
}

fn sql(error: rusqlite::Error) -> String {
    error.to_string()
}

/// Every profile, disabled ones included, in creation order.
pub fn list(conn: &Connection) -> Result<Vec<Profile>, String> {
    conn.prepare(&format!("SELECT {COLUMNS} FROM profile ORDER BY id"))
        .and_then(|mut stmt| stmt.query_map([], from_row)?.collect())
        .map_err(sql)
}

pub fn find(conn: &Connection, id: i64) -> Result<Option<Profile>, String> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM profile WHERE id = ?1"),
        [id],
        from_row,
    )
    .optional()
    .map_err(sql)
}

fn existing(conn: &Connection, id: i64) -> Result<Profile, String> {
    find(conn, id)?.ok_or_else(|| "This profile no longer exists.".into())
}

fn checked_name(conn: &Connection, name: &str, id: Option<i64>) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_LENGTH {
        return Err(format!(
            "A profile name has 1 to {MAX_NAME_LENGTH} characters."
        ));
    }
    let taken = conn
        .query_row(
            "SELECT 1 FROM profile WHERE name = ?1 AND id IS NOT ?2",
            params![name, id],
            |_| Ok(()),
        )
        .optional()
        .map_err(sql)?;
    if taken.is_some() {
        return Err(format!("There is already a profile named \"{name}\"."));
    }
    Ok(name.into())
}

/// Creates a profile. The first one is the admin, whatever `role` says. An
/// admin needs a PIN and gets a recovery code, returned once. The caller checks
/// that the request is authorized.
pub fn create(
    conn: &mut Connection,
    name: &str,
    role: Role,
    pin: Option<&str>,
) -> Result<(Profile, Option<String>), String> {
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(sql)?;
    let name = checked_name(&tx, name, None)?;
    let first: bool = tx
        .query_row("SELECT NOT EXISTS (SELECT 1 FROM profile)", [], |r| {
            r.get(0)
        })
        .map_err(sql)?;
    let role = if first { Role::Admin } else { role };
    if role == Role::Admin && pin.is_none() {
        return Err(AuthError::Invalid("An admin profile needs a PIN.".into()).into());
    }
    let pin_hash = pin.map(auth_pin::hash_new).transpose()?;
    let (code, code_hash) = match role {
        Role::Admin => {
            let (code, hash) = auth_pin::new_recovery_code()?;
            (Some(code), Some(hash))
        }
        Role::Viewer => (None, None),
    };
    tx.execute(
        "INSERT INTO profile (name, role, lock_pin_hash, recovery_code_hash)
         VALUES (?1, ?2, ?3, ?4)",
        params![name, role.as_str(), pin_hash, code_hash],
    )
    .map_err(sql)?;
    let created = existing(&tx, tx.last_insert_rowid())?;
    tx.commit().map_err(sql)?;
    Ok((created, code))
}

/// Whether another enabled admin remains besides `id`.
fn has_other_admin(conn: &Connection, id: i64) -> Result<bool, String> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM profile WHERE role = 'admin' AND is_disabled = 0 AND id != ?1)",
        [id],
        |r| r.get(0),
    )
    .map_err(sql)
}

/// Changes the name, role and availability of a profile.
pub fn update(
    conn: &mut Connection,
    active: Option<i64>,
    id: i64,
    name: &str,
    role: Role,
    disabled: bool,
) -> Result<Profile, String> {
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(sql)?;
    let current = existing(&tx, id)?;
    let name = checked_name(&tx, name, Some(id))?;
    if current.kind == Kind::Child && role == Role::Admin {
        return Err("A kids profile cannot be an admin.".into());
    }
    if role == Role::Admin && current.role != Role::Admin && !current.has_pin {
        return Err("Set a PIN for this profile before making it an admin.".into());
    }
    if disabled && active == Some(id) {
        return Err("Switch to another profile before disabling this one.".into());
    }
    let stops_being_admin =
        current.role == Role::Admin && !current.is_disabled && (role != Role::Admin || disabled);
    if stops_being_admin && !has_other_admin(&tx, id)? {
        return Err("The last admin cannot be demoted or disabled.".into());
    }
    tx.execute(
        "UPDATE profile SET name = ?2, role = ?3, is_disabled = ?4,
         recovery_code_hash = CASE WHEN ?3 = 'admin' THEN recovery_code_hash END,
         updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
        params![id, name, role.as_str(), disabled],
    )
    .map_err(sql)?;
    let updated = existing(&tx, id)?;
    tx.commit().map_err(sql)?;
    Ok(updated)
}

/// Deletes a profile with everything it owns.
pub fn delete(conn: &mut Connection, active: Option<i64>, id: i64) -> Result<(), String> {
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(sql)?;
    let current = existing(&tx, id)?;
    if active == Some(id) {
        return Err("Switch to another profile before deleting this one.".into());
    }
    if current.role == Role::Admin && !has_other_admin(&tx, id)? {
        return Err("The last admin cannot be deleted.".into());
    }
    tx.execute("DELETE FROM profile WHERE id = ?1", [id])
        .map_err(sql)?;
    tx.commit().map_err(sql)
}

/// The profile to switch to, refused when it cannot be used.
pub fn selectable(conn: &Connection, id: i64) -> Result<Profile, String> {
    let profile = existing(conn, id)?;
    if profile.is_disabled {
        return Err("This profile is disabled.".into());
    }
    Ok(profile)
}

pub fn remember_active(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(
        "INSERT INTO app_setting (key, value, updated_by_profile_id) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value,
         updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
         updated_by_profile_id = excluded.updated_by_profile_id",
        params![LAST_ACTIVE, id.to_string(), id],
    )
    .map(|_| ())
    .map_err(sql)
}

/// The child profile whose parental PIN a switch needs: the active one, or
/// after a restart the one selected last, so quitting does not leave child mode.
pub fn guard(conn: &Connection, active: Option<i64>) -> Result<Option<i64>, String> {
    let current = match active {
        Some(id) => Some(id),
        None => last_active(conn)?,
    };
    Ok(match current {
        Some(id) => find(conn, id)?
            .filter(|p| p.kind == Kind::Child)
            .map(|p| p.id),
        None => None,
    })
}

/// The profile selected last, if it still exists and can be selected.
pub fn last_active(conn: &Connection) -> Result<Option<i64>, String> {
    let saved: Option<String> = conn
        .query_row(
            "SELECT value FROM app_setting WHERE key = ?1",
            [LAST_ACTIVE],
            |r| r.get(0),
        )
        .optional()
        .map_err(sql)?;
    Ok(match saved.and_then(|value| value.parse().ok()) {
        Some(id) => find(conn, id)?.filter(|p| !p.is_disabled).map(|p| p.id),
        None => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Library;

    fn library() -> (tempfile::TempDir, Library) {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::new(dir.path().join("library.db"));
        (dir, library)
    }

    /// Creates a profile, with a PIN so that it can be an admin at any time.
    fn create(conn: &mut Connection, name: &str, role: Role) -> Result<Profile, String> {
        super::create(conn, name, role, Some("1234")).map(|(profile, _)| profile)
    }

    #[test]
    fn an_admin_needs_a_pin() {
        let (_dir, library) = library();
        let mut conn = library.open().unwrap();
        assert!(super::create(&mut conn, "Alex", Role::Admin, None).is_err());
        assert!(super::create(&mut conn, "Alex", Role::Admin, Some("12")).is_err());
        let (_, code) = super::create(&mut conn, "Alex", Role::Admin, Some("1234")).unwrap();
        assert!(code.is_some());
        let (sam, code) = super::create(&mut conn, "Sam", Role::Viewer, None).unwrap();
        assert!(code.is_none() && !sam.has_pin);
        assert!(update(&mut conn, None, sam.id, "Sam", Role::Admin, false).is_err());
    }

    #[test]
    fn the_first_profile_is_admin_and_names_are_unique() {
        let (_dir, library) = library();
        let mut conn = library.open().unwrap();
        let alex = create(&mut conn, "  Alex ", Role::Viewer).unwrap();
        assert_eq!((alex.name.as_str(), alex.role), ("Alex", Role::Admin));
        assert!(create(&mut conn, "alex", Role::Viewer).is_err());
        assert!(create(&mut conn, " ", Role::Viewer).is_err());
        assert!(create(&mut conn, &"x".repeat(41), Role::Viewer).is_err());
        let sam = create(&mut conn, "Sam", Role::Viewer).unwrap();
        assert_eq!(sam.role, Role::Viewer);
        assert!(update(&mut conn, None, sam.id, "ALEX", Role::Viewer, false).is_err());
    }

    #[test]
    fn the_last_admin_and_the_active_profile_are_kept() {
        let (_dir, library) = library();
        let mut conn = library.open().unwrap();
        let alex = create(&mut conn, "Alex", Role::Admin).unwrap().id;
        let sam = create(&mut conn, "Sam", Role::Viewer).unwrap().id;
        assert!(update(&mut conn, None, alex, "Alex", Role::Viewer, false).is_err());
        assert!(update(&mut conn, None, alex, "Alex", Role::Admin, true).is_err());
        assert!(delete(&mut conn, None, alex).is_err());
        assert!(delete(&mut conn, Some(sam), sam).is_err());
        assert!(update(&mut conn, Some(sam), sam, "Sam", Role::Viewer, true).is_err());

        update(&mut conn, None, sam, "Sam", Role::Viewer, true).unwrap();
        assert!(selectable(&conn, sam).is_err());
        update(&mut conn, None, sam, "Sam", Role::Admin, false).unwrap();
        delete(&mut conn, None, alex).unwrap();
        assert!(selectable(&conn, alex).is_err());
    }

    #[test]
    fn deleting_a_profile_deletes_only_what_it_owns() {
        let (_dir, library) = library();
        let mut conn = library.open().unwrap();
        create(&mut conn, "Alex", Role::Admin).unwrap();
        create(&mut conn, "Sam", Role::Viewer).unwrap();
        conn.execute_batch(
            "INSERT INTO playback_item (id, path) VALUES (1, '/a');
             INSERT INTO watch_progress VALUES (1,'video',1,40000,NULL,'in_progress','x');
             INSERT INTO watch_progress VALUES (2,'video',1,50000,NULL,'in_progress','x');
             INSERT INTO watch_history (profile_id,media_kind,media_id,start_position_ms)
             VALUES (1,'video',1,0), (2,'video',1,0);",
        )
        .unwrap();
        delete(&mut conn, None, 2).unwrap();
        for table in ["watch_progress", "watch_history"] {
            let owners: Vec<i64> = conn
                .prepare(&format!("SELECT profile_id FROM {table}"))
                .unwrap()
                .query_map([], |r| r.get(0))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            assert_eq!(owners, [1], "{table}");
        }
        // Ids are not reused, so nothing of the deleted profile can come back.
        assert_eq!(create(&mut conn, "Kim", Role::Viewer).unwrap().id, 3);
    }

    #[test]
    fn the_last_selection_survives_a_restart() {
        let (dir, library) = library();
        let mut conn = library.open().unwrap();
        create(&mut conn, "Alex", Role::Admin).unwrap();
        let sam = create(&mut conn, "Sam", Role::Viewer).unwrap().id;
        assert_eq!(last_active(&conn).unwrap(), None);
        remember_active(&conn, sam).unwrap();
        let restarted = Library::new(dir.path().join("library.db"));
        assert_eq!(restarted.active_profile(), None);
        assert_eq!(last_active(&restarted.open().unwrap()).unwrap(), Some(sam));
        delete(&mut conn, None, sam).unwrap();
        assert_eq!(last_active(&conn).unwrap(), None);
    }
}
