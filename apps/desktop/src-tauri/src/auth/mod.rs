//! Local authentication and authorization
//! (docs/architecture/users-and-permissions.md). Rust decides: every operation
//! reserved to admins goes through [`Auth::authorize`], whoever calls it.

pub mod commands;
pub mod pin;

use std::{
    collections::HashMap,
    fmt,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Serialize, Serializer, ser::SerializeStruct};

/// An admin session ends after this long without an authorized operation.
const SESSION_IDLE: Duration = Duration::from_secs(10 * 60);
/// Consecutive wrong tries that block a PIN or a recovery code.
const MAX_ATTEMPTS: u32 = 5;
const COOLDOWN: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthError {
    /// No profile is selected.
    ProfileRequired,
    /// The acting profile may not do this.
    Forbidden,
    /// The admin must enter the PIN first.
    SignInRequired,
    PinRequired,
    PinIncorrect,
    /// Blocked for this many seconds.
    TooManyAttempts(u64),
    /// The admin has no PIN yet and must set one.
    PinSetupRequired,
    Invalid(String),
    Storage(String),
    /// The failure concerns the parental PIN of the child profile being left.
    Exit(Box<AuthError>),
}

impl AuthError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::ProfileRequired => "profile_required",
            Self::Forbidden => "forbidden",
            Self::SignInRequired => "sign_in_required",
            Self::PinRequired => "pin_required",
            Self::PinIncorrect => "pin_incorrect",
            Self::TooManyAttempts(_) => "too_many_attempts",
            Self::PinSetupRequired => "pin_setup_required",
            Self::Invalid(_) => "invalid",
            Self::Storage(_) => "storage",
            Self::Exit(error) => error.code(),
        }
    }
}

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ProfileRequired => f.write_str("Choose a profile first."),
            Self::Forbidden => f.write_str("Only an admin can do this."),
            Self::SignInRequired => f.write_str("Enter the admin PIN first."),
            Self::PinRequired => f.write_str("Enter the PIN."),
            Self::PinIncorrect => f.write_str("Wrong PIN or code."),
            Self::TooManyAttempts(seconds) => {
                write!(f, "Too many wrong tries. Wait {seconds} seconds.")
            }
            Self::PinSetupRequired => f.write_str("Set a PIN for this admin profile first."),
            Self::Invalid(reason) | Self::Storage(reason) => f.write_str(reason),
            Self::Exit(error) => write!(f, "Parental PIN: {error}"),
        }
    }
}

impl From<AuthError> for String {
    fn from(error: AuthError) -> Self {
        error.to_string()
    }
}

impl From<rusqlite::Error> for AuthError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Storage(error.to_string())
    }
}

impl Serialize for AuthError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (cause, field) = match self {
            Self::Exit(cause) => (&**cause, "exit_pin"),
            _ => (self, "entry_pin"),
        };
        let retry_after = match cause {
            Self::TooManyAttempts(seconds) => Some(*seconds),
            _ => None,
        };
        let mut error = serializer.serialize_struct("AuthError", 4)?;
        error.serialize_field("code", self.code())?;
        error.serialize_field("message", &self.to_string())?;
        error.serialize_field("retryAfter", &retry_after)?;
        error.serialize_field("field", field)?;
        error.end()
    }
}

/// Who is asking. Each client signs in on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Client {
    /// The desktop interface on the TV.
    Tv,
    /// A paired phone.
    #[allow(dead_code)] // Used by the remote API (#52).
    Device(i64),
}

/// The admin-only rows of the permission matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // Extensions (#89) and downloads (#81) come later.
#[allow(clippy::enum_variant_names)] // The verbs of the permission matrix.
pub enum Permission {
    ManageProfiles,
    /// Sources, scans and source credentials.
    ManageSources,
    ManageSettings,
    ManageExtensions,
    ManageDownloads,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Secret {
    Pin,
    Recovery,
    /// The PIN that leaves a child profile.
    Parental,
}

#[derive(Default)]
struct Attempts {
    failures: u32,
    blocked_until: Option<Instant>,
}

struct Session {
    profile: i64,
    expires: Instant,
}

#[derive(Default)]
struct State {
    sessions: HashMap<Client, Session>,
    attempts: HashMap<(i64, Secret), Attempts>,
}

/// Admin sessions and wrong-try counters, in memory: they end with the app.
/// Cloning is cheap and shares them.
#[derive(Clone, Default)]
pub struct Auth(Arc<Mutex<State>>);

struct Account {
    admin: bool,
    disabled: bool,
    pin_hash: Option<String>,
    recovery_hash: Option<String>,
}

fn account(conn: &Connection, id: i64) -> Result<Account, AuthError> {
    conn.query_row(
        "SELECT role = 'admin', is_disabled, lock_pin_hash, recovery_code_hash
         FROM profile WHERE id = ?1",
        [id],
        |r| {
            Ok(Account {
                admin: r.get(0)?,
                disabled: r.get(1)?,
                pin_hash: r.get(2)?,
                recovery_hash: r.get(3)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| AuthError::Invalid("This profile no longer exists.".into()))
}

/// What the interface needs to draw the admin area.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub signed_in: bool,
    pub has_pin: bool,
}

impl Auth {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The single authorization check. `active` is the profile selected on the
    /// TV; returns the admin profile acting. Each success keeps the session
    /// alive.
    pub fn authorize(
        &self,
        conn: &Connection,
        client: Client,
        active: Option<i64>,
        permission: Permission,
    ) -> Result<i64, AuthError> {
        self.authorize_at(conn, client, active, permission, Instant::now())
    }

    fn authorize_at(
        &self,
        conn: &Connection,
        client: Client,
        active: Option<i64>,
        // Every permission of the matrix is admin-only today.
        _permission: Permission,
        now: Instant,
    ) -> Result<i64, AuthError> {
        let id = active.ok_or(AuthError::ProfileRequired)?;
        // Read again each time: the role may have changed since the sign-in.
        let account = account(conn, id)?;
        if !account.admin || account.disabled {
            return Err(AuthError::Forbidden);
        }
        let mut state = self.state();
        match state.sessions.get_mut(&client) {
            Some(session) if session.profile == id && now < session.expires => {
                session.expires = now + SESSION_IDLE;
                Ok(id)
            }
            _ => {
                state.sessions.remove(&client);
                Err(if account.pin_hash.is_none() {
                    AuthError::PinSetupRequired
                } else {
                    AuthError::SignInRequired
                })
            }
        }
    }

    pub fn status(
        &self,
        conn: &Connection,
        client: Client,
        active: Option<i64>,
    ) -> Result<Status, AuthError> {
        let id = active.ok_or(AuthError::ProfileRequired)?;
        let has_pin = account(conn, id)?.pin_hash.is_some();
        let signed_in = self
            .authorize(conn, client, active, Permission::ManageSettings)
            .is_ok();
        Ok(Status { signed_in, has_pin })
    }

    /// Opens an admin session for the active admin profile.
    pub fn sign_in(
        &self,
        conn: &Connection,
        client: Client,
        active: Option<i64>,
        pin: &str,
    ) -> Result<(), AuthError> {
        let id = active.ok_or(AuthError::ProfileRequired)?;
        let account = account(conn, id)?;
        if !account.admin || account.disabled {
            return Err(AuthError::Forbidden);
        }
        let stored = account.pin_hash.ok_or(AuthError::PinSetupRequired)?;
        self.check(id, Secret::Pin, pin, &stored, Instant::now())?;
        self.open_session(client, id);
        Ok(())
    }

    fn open_session(&self, client: Client, profile: i64) {
        let expires = Instant::now() + SESSION_IDLE;
        self.state()
            .sessions
            .insert(client, Session { profile, expires });
    }

    /// Whether the client has a live admin session. Does not extend it.
    pub fn signed_in(&self, client: Client) -> bool {
        self.state()
            .sessions
            .get(&client)
            .is_some_and(|session| Instant::now() < session.expires)
    }

    /// Logout.
    pub fn sign_out(&self, client: Client) {
        self.state().sessions.remove(&client);
    }

    /// Ends every session, on a profile switch.
    pub fn sign_out_all(&self) {
        self.state().sessions.clear();
    }

    /// Ends the sessions of a profile whose account or PIN changed.
    pub fn sign_out_profile(&self, profile: i64) {
        self.state()
            .sessions
            .retain(|_, session| session.profile != profile);
    }

    /// Checks the PIN that opens a profile, if it has one.
    pub fn check_entry(
        &self,
        conn: &Connection,
        target: i64,
        pin: Option<&str>,
    ) -> Result<(), AuthError> {
        match account(conn, target)?.pin_hash {
            None => Ok(()),
            Some(stored) => {
                let pin = pin.ok_or(AuthError::PinRequired)?;
                self.check(target, Secret::Pin, pin, &stored, Instant::now())
            }
        }
    }

    /// Checks the parental PIN that leaves the child profile `child`. A profile
    /// without parental rules needs none.
    pub fn check_exit(
        &self,
        conn: &Connection,
        child: i64,
        pin: Option<&str>,
    ) -> Result<(), AuthError> {
        let stored: Option<String> = conn
            .query_row(
                "SELECT pin_hash FROM parental_control WHERE profile_id = ?1",
                [child],
                |r| r.get(0),
            )
            .optional()?;
        let Some(stored) = stored else {
            return Ok(());
        };
        pin.ok_or(AuthError::PinRequired)
            .and_then(|pin| self.check(child, Secret::Parental, pin, &stored, Instant::now()))
            .map_err(|error| AuthError::Exit(Box::new(error)))
    }

    /// Verifies a secret, counting wrong tries. The lock is held while hashing
    /// so that parallel tries cannot exceed the limit.
    fn check(
        &self,
        profile: i64,
        kind: Secret,
        given: &str,
        stored: &str,
        now: Instant,
    ) -> Result<(), AuthError> {
        let mut state = self.state();
        let attempts = state.attempts.entry((profile, kind)).or_default();
        if let Some(until) = attempts.blocked_until.filter(|until| *until > now) {
            let seconds = (until - now).as_secs_f64().ceil() as u64;
            return Err(AuthError::TooManyAttempts(seconds));
        }
        if pin::verify(given, stored)? {
            *attempts = Attempts::default();
            return Ok(());
        }
        attempts.failures += 1;
        if attempts.failures < MAX_ATTEMPTS {
            return Err(AuthError::PinIncorrect);
        }
        *attempts = Attempts {
            failures: 0,
            blocked_until: Some(now + COOLDOWN),
        };
        Err(AuthError::TooManyAttempts(COOLDOWN.as_secs()))
    }

    /// Sets, replaces or removes (`new` is `None`) the PIN of a profile.
    ///
    /// Your own PIN needs the current one, unless there is none yet. Someone
    /// else's needs an admin session. An admin always keeps a PIN, and gets a
    /// new recovery code, returned once, when setting their own.
    #[allow(clippy::too_many_arguments)]
    pub fn set_pin(
        &self,
        conn: &Connection,
        client: Client,
        active: Option<i64>,
        target: i64,
        new: Option<&str>,
        current: Option<&str>,
    ) -> Result<Option<String>, AuthError> {
        let own = active == Some(target);
        if !own {
            self.authorize(conn, client, active, Permission::ManageProfiles)?;
        }
        let account = account(conn, target)?;
        if own && let Some(stored) = &account.pin_hash {
            let current = current.ok_or(AuthError::PinRequired)?;
            self.check(target, Secret::Pin, current, stored, Instant::now())?;
        }
        if new.is_none() && account.admin {
            return Err(AuthError::Invalid("An admin profile needs a PIN.".into()));
        }
        let pin_hash = new.map(pin::hash_new).transpose()?;
        let (code, code_hash) = match own && account.admin {
            true => {
                let (code, hash) = pin::new_recovery_code()?;
                (Some(code), Some(hash))
            }
            false => (None, None),
        };
        // Another admin's reset keeps the owner's recovery code.
        conn.execute(
            "UPDATE profile SET lock_pin_hash = ?2,
             recovery_code_hash = CASE WHEN ?4 THEN ?3 ELSE recovery_code_hash END,
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
            params![target, pin_hash, code_hash, own],
        )?;
        self.sign_out_profile(target);
        Ok(code)
    }

    /// Replaces a forgotten admin PIN with the recovery code, which is used up:
    /// the new one is returned.
    pub fn recover(
        &self,
        conn: &Connection,
        target: i64,
        code: &str,
        new_pin: &str,
    ) -> Result<String, AuthError> {
        let account = account(conn, target)?;
        let stored = account
            .recovery_hash
            .filter(|_| account.admin && !account.disabled)
            .ok_or_else(|| AuthError::Invalid("This profile has no recovery code.".into()))?;
        let pin_hash = pin::hash_new(new_pin)?;
        self.check(
            target,
            Secret::Recovery,
            &pin::normalise_code(code),
            &stored,
            Instant::now(),
        )?;
        let (code, code_hash) = pin::new_recovery_code()?;
        conn.execute(
            "UPDATE profile SET lock_pin_hash = ?2, recovery_code_hash = ?3,
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
            params![target, pin_hash, code_hash],
        )?;
        self.state().attempts.remove(&(target, Secret::Pin));
        self.sign_out_profile(target);
        Ok(code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        library::Library,
        profiles::{self, Role},
    };

    const TV: Client = Client::Tv;
    const MANAGE: Permission = Permission::ManageSources;

    /// An admin (1, PIN 1234) and a viewer (2, no PIN).
    fn setup() -> (tempfile::TempDir, Connection, Auth, String) {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::new(dir.path().join("library.db"));
        let mut conn = library.open().unwrap();
        let (_, code) = profiles::create(&mut conn, "Alex", Role::Admin, Some("1234")).unwrap();
        profiles::create(&mut conn, "Sam", Role::Viewer, None).unwrap();
        (dir, conn, Auth::default(), code.unwrap())
    }

    #[test]
    fn only_a_signed_in_active_admin_is_authorized() {
        let (_dir, conn, auth, _) = setup();
        assert_eq!(
            auth.authorize(&conn, TV, None, MANAGE),
            Err(AuthError::ProfileRequired)
        );
        assert_eq!(
            auth.authorize(&conn, TV, Some(1), MANAGE),
            Err(AuthError::SignInRequired)
        );
        assert_eq!(
            auth.sign_in(&conn, TV, Some(2), "1234"),
            Err(AuthError::Forbidden)
        );
        assert_eq!(
            auth.sign_in(&conn, TV, Some(1), "0000"),
            Err(AuthError::PinIncorrect)
        );
        auth.sign_in(&conn, TV, Some(1), "1234").unwrap();
        assert_eq!(auth.authorize(&conn, TV, Some(1), MANAGE), Ok(1));
        assert_eq!(
            auth.authorize(&conn, TV, Some(2), MANAGE),
            Err(AuthError::Forbidden)
        );
        // A phone does not share the session of the TV.
        assert_eq!(
            auth.authorize(&conn, Client::Device(1), Some(1), MANAGE),
            Err(AuthError::SignInRequired)
        );
    }

    #[test]
    fn sessions_end_on_logout_switch_expiry_and_account_changes() {
        let (_dir, conn, auth, _) = setup();
        let signed_in = || auth.sign_in(&conn, TV, Some(1), "1234").unwrap();
        let refused = |auth: &Auth| auth.authorize(&conn, TV, Some(1), MANAGE).is_err();
        signed_in();
        auth.sign_out(TV);
        assert!(refused(&auth));
        signed_in();
        auth.sign_out_all();
        assert!(refused(&auth));

        signed_in();
        let now = Instant::now();
        let almost = now + SESSION_IDLE - Duration::from_secs(1);
        assert!(
            auth.authorize_at(&conn, TV, Some(1), MANAGE, almost)
                .is_ok()
        );
        // The use above kept the session alive past its first deadline.
        let later = almost + SESSION_IDLE - Duration::from_secs(1);
        assert!(auth.authorize_at(&conn, TV, Some(1), MANAGE, later).is_ok());
        assert_eq!(
            auth.authorize_at(&conn, TV, Some(1), MANAGE, later + SESSION_IDLE),
            Err(AuthError::SignInRequired)
        );

        signed_in();
        conn.execute("UPDATE profile SET role = 'viewer' WHERE id = 1", [])
            .unwrap();
        assert_eq!(
            auth.authorize(&conn, TV, Some(1), MANAGE),
            Err(AuthError::Forbidden)
        );
    }

    #[test]
    fn the_fifth_wrong_pin_blocks_it_for_a_minute() {
        let (_dir, conn, auth, _) = setup();
        for _ in 0..4 {
            assert_eq!(
                auth.check_entry(&conn, 1, Some("0000")),
                Err(AuthError::PinIncorrect)
            );
        }
        assert_eq!(
            auth.check_entry(&conn, 1, Some("0000")),
            Err(AuthError::TooManyAttempts(60))
        );
        // The right PIN waits too, for sign-in as well.
        assert_eq!(
            auth.sign_in(&conn, TV, Some(1), "1234").unwrap_err().code(),
            "too_many_attempts"
        );
        let stored = account(&conn, 1).unwrap().pin_hash.unwrap();
        assert!(
            auth.check(1, Secret::Pin, "1234", &stored, Instant::now() + COOLDOWN)
                .is_ok()
        );
        assert_eq!(
            auth.check_entry(&conn, 1, None),
            Err(AuthError::PinRequired)
        );
        assert_eq!(auth.check_entry(&conn, 2, None), Ok(()));
    }

    #[test]
    fn pins_follow_ownership_and_admins_keep_one() {
        let (_dir, conn, auth, _) = setup();
        // A viewer locks their own profile, then needs the PIN to change it.
        assert_eq!(
            auth.set_pin(&conn, TV, Some(2), 2, Some("2222"), None),
            Ok(None)
        );
        assert_eq!(
            auth.set_pin(&conn, TV, Some(2), 2, None, None),
            Err(AuthError::PinRequired)
        );
        auth.set_pin(&conn, TV, Some(2), 2, None, Some("2222"))
            .unwrap();
        // A viewer cannot touch the admin's, and neither can a signed-out admin.
        assert_eq!(
            auth.set_pin(&conn, TV, Some(2), 1, Some("9999"), None),
            Err(AuthError::Forbidden)
        );
        assert_eq!(
            auth.set_pin(&conn, TV, Some(1), 2, Some("9999"), None),
            Err(AuthError::SignInRequired)
        );
        auth.sign_in(&conn, TV, Some(1), "1234").unwrap();
        assert_eq!(
            auth.set_pin(&conn, TV, Some(1), 2, Some("9999"), None),
            Ok(None)
        );
        assert_eq!(
            auth.set_pin(&conn, TV, Some(1), 1, None, Some("1234"))
                .unwrap_err()
                .code(),
            "invalid"
        );
        assert!(
            auth.set_pin(&conn, TV, Some(1), 1, Some("12a4"), Some("1234"))
                .is_err()
        );
        let code = auth
            .set_pin(&conn, TV, Some(1), 1, Some("5678"), Some("1234"))
            .unwrap();
        assert!(code.is_some());
        // Changing the PIN ended the session.
        assert!(auth.authorize(&conn, TV, Some(1), MANAGE).is_err());
    }

    #[test]
    fn a_legacy_admin_without_pin_must_set_one() {
        let (_dir, conn, auth, _) = setup();
        conn.execute(
            "UPDATE profile SET lock_pin_hash = NULL, recovery_code_hash = NULL WHERE id = 1",
            [],
        )
        .unwrap();
        assert_eq!(
            auth.authorize(&conn, TV, Some(1), MANAGE),
            Err(AuthError::PinSetupRequired)
        );
        assert!(
            auth.set_pin(&conn, TV, Some(1), 1, Some("1234"), None)
                .unwrap()
                .is_some()
        );
        auth.sign_in(&conn, TV, Some(1), "1234").unwrap();
    }

    #[test]
    fn a_recovery_code_replaces_a_forgotten_pin_once() {
        let (_dir, conn, auth, code) = setup();
        assert_eq!(code.len(), 19);
        let stored: String = conn
            .query_row(
                "SELECT lock_pin_hash || recovery_code_hash FROM profile WHERE id = 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(stored.starts_with("$argon2id$"));
        assert!(!stored.contains("1234") && !stored.contains(&pin::normalise_code(&code)));

        assert_eq!(
            auth.recover(&conn, 1, "AAAA-AAAA-AAAA-AAAA", "4321"),
            Err(AuthError::PinIncorrect)
        );
        assert!(auth.recover(&conn, 2, &code, "4321").is_err());
        let next = auth
            .recover(&conn, 1, &code.to_lowercase().replace('-', " "), "4321")
            .unwrap();
        auth.check_entry(&conn, 1, Some("4321")).unwrap();
        assert!(auth.recover(&conn, 1, &code, "1111").is_err());
        auth.recover(&conn, 1, &next, "1111").unwrap();
    }
}
