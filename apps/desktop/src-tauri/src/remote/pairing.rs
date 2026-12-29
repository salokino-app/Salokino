//! Pairing windows and paired devices (docs/architecture/api-pairing.md).
//! Only hashes of the device tokens are stored; proofs live in memory.

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rand::{Rng, RngExt};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::identity::hex;

pub const WINDOW_LIFETIME: Duration = Duration::from_secs(5 * 60);
const MAX_WRONG_PROOFS: u8 = 5;
const MAX_NAME_LENGTH: usize = 64;

/// The body of `POST /pair`. Never logged: no `Debug`.
#[derive(Deserialize)]
pub struct PairRequest {
    name: String,
    platform: String,
    code: Option<Zeroizing<String>>,
    qr_secret: Option<Zeroizing<String>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PairError {
    Invalid(&'static str),
    Closed,
    Incorrect,
    Storage(String),
}

/// What the TV shows while a window is open.
pub struct Proofs {
    pub code: String,
    pub qr_secret: String,
}

struct Window {
    code: Zeroizing<String>,
    qr_secret: Zeroizing<String>,
    expires: Instant,
    wrong: u8,
}

/// The single pairing window of the TV.
#[derive(Default)]
pub struct Pairing(Mutex<Option<Window>>);

fn random_token<const N: usize>() -> String {
    let mut bytes = Zeroizing::new([0; N]);
    rand::rng().fill_bytes(bytes.as_mut_slice());
    URL_SAFE_NO_PAD.encode(bytes.as_slice())
}

fn hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

/// Compares through digests, so the time taken says nothing about the secret.
fn same(given: &str, expected: &str) -> bool {
    Sha256::digest(given.as_bytes()) == Sha256::digest(expected.as_bytes())
}

impl Pairing {
    fn window(&self) -> MutexGuard<'_, Option<Window>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Opens a window, replacing any earlier one.
    pub fn open(&self) -> Proofs {
        self.open_at(Instant::now())
    }

    fn open_at(&self, now: Instant) -> Proofs {
        let code = format!("{:06}", rand::rng().random_range(0..1_000_000));
        let qr_secret = random_token::<16>();
        *self.window() = Some(Window {
            code: Zeroizing::new(code.clone()),
            qr_secret: Zeroizing::new(qr_secret.clone()),
            expires: now + WINDOW_LIFETIME,
            wrong: 0,
        });
        Proofs { code, qr_secret }
    }

    pub fn close(&self) {
        *self.window() = None;
    }

    /// Exchanges a proof for a token. The window stays locked until the device
    /// is recorded, so one window makes at most one device.
    pub fn pair(&self, conn: &Connection, request: &PairRequest) -> Result<String, PairError> {
        self.pair_at(conn, request, Instant::now())
    }

    fn pair_at(
        &self,
        conn: &Connection,
        request: &PairRequest,
        now: Instant,
    ) -> Result<String, PairError> {
        let name = request.name.trim();
        if name.is_empty()
            || name.chars().count() > MAX_NAME_LENGTH
            || name.chars().any(char::is_control)
        {
            return Err(PairError::Invalid(
                "Give the device a name of 1 to 64 characters.",
            ));
        }
        if request.platform != "android" {
            return Err(PairError::Invalid("The platform must be android."));
        }
        let (given, by_code) = match (&request.code, &request.qr_secret) {
            (Some(code), None) => (code, true),
            (None, Some(secret)) => (secret, false),
            _ => return Err(PairError::Invalid("Send either a code or a QR secret.")),
        };
        let mut window = self.window();
        let Some(open) = window.as_mut().filter(|open| now < open.expires) else {
            *window = None;
            return Err(PairError::Closed);
        };
        let expected = if by_code { &open.code } else { &open.qr_secret };
        if !same(given, expected) {
            open.wrong += 1;
            if open.wrong >= MAX_WRONG_PROOFS {
                *window = None;
                return Err(PairError::Closed);
            }
            return Err(PairError::Incorrect);
        }
        let token = random_token::<32>();
        conn.execute(
            "INSERT INTO paired_device (name, platform, token_hash) VALUES (?1, ?2, ?3)",
            params![name, request.platform, hash(&token)],
        )
        .map_err(|e| PairError::Storage(e.to_string()))?;
        *window = None;
        Ok(token)
    }
}

/// The device a token belongs to, unless revoked. Records when it was seen,
/// at most once a minute.
pub fn authenticate(conn: &Connection, token: &str) -> rusqlite::Result<Option<i64>> {
    let id: Option<i64> = conn
        .query_row(
            "SELECT id FROM paired_device WHERE token_hash = ?1 AND revoked_at IS NULL",
            [hash(token)],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = id {
        conn.execute(
            "UPDATE paired_device SET last_seen_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
             WHERE id = ?1 AND (last_seen_at IS NULL
             OR last_seen_at < strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-1 minute'))",
            [id],
        )?;
    }
    Ok(id)
}

pub fn is_active(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM paired_device WHERE id = ?1 AND revoked_at IS NULL)",
        [id],
        |r| r.get(0),
    )
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: i64,
    pub name: String,
    pub paired_at: String,
    pub last_seen_at: Option<String>,
}

/// The devices that still have access.
pub fn devices(conn: &Connection) -> rusqlite::Result<Vec<Device>> {
    conn.prepare(
        "SELECT id, name, paired_at, last_seen_at FROM paired_device
         WHERE revoked_at IS NULL ORDER BY paired_at, id",
    )?
    .query_map([], |r| {
        Ok(Device {
            id: r.get(0)?,
            name: r.get(1)?,
            paired_at: r.get(2)?,
            last_seen_at: r.get(3)?,
        })
    })?
    .collect()
}

/// Returns whether the device had access.
pub fn revoke(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
    Ok(conn.execute(
        "UPDATE paired_device SET revoked_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
         WHERE id = ?1 AND revoked_at IS NULL",
        [id],
    )? > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Library;

    fn database() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = Library::new(dir.path().join("library.db")).open().unwrap();
        (dir, conn)
    }

    fn request(code: Option<&str>, qr_secret: Option<&str>) -> PairRequest {
        PairRequest {
            name: "Pixel 8".into(),
            platform: "android".into(),
            code: code.map(|c| Zeroizing::new(c.into())),
            qr_secret: qr_secret.map(|c| Zeroizing::new(c.into())),
        }
    }

    fn wrong(code: &str) -> &'static str {
        if code == "000000" { "000001" } else { "000000" }
    }

    #[test]
    fn a_proof_makes_one_device_and_only_its_token_hash_is_stored() {
        let (_dir, conn) = database();
        let pairing = Pairing::default();
        let proofs = pairing.open();
        assert_eq!(proofs.code.len(), 6);
        assert_eq!(proofs.qr_secret.len(), 22);
        let token = pairing
            .pair(&conn, &request(None, Some(&proofs.qr_secret)))
            .unwrap();
        assert_eq!(token.len(), 43);
        assert_eq!(
            pairing.pair(&conn, &request(Some(&proofs.code), None)),
            Err(PairError::Closed)
        );
        let stored: String = conn
            .query_row("SELECT token_hash FROM paired_device", [], |r| r.get(0))
            .unwrap();
        assert_eq!(stored, hash(&token));
        assert!(!stored.contains(&token));
        let id = authenticate(&conn, &token).unwrap().unwrap();
        assert!(devices(&conn).unwrap()[0].last_seen_at.is_some());
        assert!(revoke(&conn, id).unwrap());
        assert!(!revoke(&conn, id).unwrap());
        assert_eq!(authenticate(&conn, &token).unwrap(), None);
        assert!(!is_active(&conn, id).unwrap());
        assert!(devices(&conn).unwrap().is_empty());
    }

    #[test]
    fn the_window_expires_and_closes_after_five_wrong_proofs() {
        let (_dir, conn) = database();
        let pairing = Pairing::default();
        let now = Instant::now();
        let proofs = pairing.open_at(now);
        assert_eq!(
            pairing.pair_at(
                &conn,
                &request(Some(&proofs.code), None),
                now + WINDOW_LIFETIME
            ),
            Err(PairError::Closed)
        );
        let proofs = pairing.open();
        for _ in 0..4 {
            assert_eq!(
                pairing.pair(&conn, &request(Some(wrong(&proofs.code)), None)),
                Err(PairError::Incorrect)
            );
        }
        assert_eq!(
            pairing.pair(&conn, &request(None, Some("nope"))),
            Err(PairError::Closed)
        );
        assert_eq!(
            pairing.pair(&conn, &request(Some(&proofs.code), None)),
            Err(PairError::Closed)
        );
        // A new window starts again, and invalidates the old proofs.
        let old = pairing.open();
        let new = pairing.open();
        if old.qr_secret != new.qr_secret {
            assert_eq!(
                pairing.pair(&conn, &request(None, Some(&old.qr_secret))),
                Err(PairError::Incorrect)
            );
        }
        pairing.close();
        assert_eq!(
            pairing.pair(&conn, &request(None, Some(&new.qr_secret))),
            Err(PairError::Closed)
        );
        assert!(devices(&conn).unwrap().is_empty());
    }

    #[test]
    fn requests_need_a_name_a_platform_and_exactly_one_proof() {
        let (_dir, conn) = database();
        let pairing = Pairing::default();
        let proofs = pairing.open();
        let mut named = request(Some(&proofs.code), None);
        named.name = " ".into();
        let mut platform = request(Some(&proofs.code), None);
        platform.platform = "ios".into();
        for bad in [
            named,
            platform,
            request(None, None),
            request(Some(&proofs.code), Some(&proofs.qr_secret)),
        ] {
            assert!(matches!(
                pairing.pair(&conn, &bad),
                Err(PairError::Invalid(_))
            ));
        }
        assert!(
            pairing
                .pair(&conn, &request(Some(&proofs.code), None))
                .is_ok()
        );
    }
}
