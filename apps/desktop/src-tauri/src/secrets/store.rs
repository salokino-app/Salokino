//! The OS keyring: Secret Service on Linux, Credential Manager on Windows.

use super::{SecretError, Zeroizing};

const SERVICE: &str = "salokino";

/// A keyring of named entries; tests inject an in-memory one.
pub trait Keyring: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<Zeroizing<String>>, SecretError>;
    fn set(&self, key: &str, secret: &str) -> Result<(), SecretError>;
    /// Deleting a missing entry succeeds.
    fn delete(&self, key: &str) -> Result<(), SecretError>;
}

pub struct OsKeyring;

fn entry(key: &str) -> Result<keyring::Entry, SecretError> {
    keyring::Entry::new(SERVICE, key).map_err(unavailable)
}

fn unavailable(error: keyring::Error) -> SecretError {
    // `BadEncoding` would carry the stored bytes, so it is never formatted.
    SecretError::Unavailable(match error {
        keyring::Error::BadEncoding(_) => "an entry is not readable text".into(),
        other => other.to_string(),
    })
}

impl Keyring for OsKeyring {
    fn get(&self, key: &str) -> Result<Option<Zeroizing<String>>, SecretError> {
        match entry(key)?.get_password() {
            Ok(secret) => Ok(Some(Zeroizing::new(secret))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(unavailable(error)),
        }
    }

    fn set(&self, key: &str, secret: &str) -> Result<(), SecretError> {
        entry(key)?.set_password(secret).map_err(unavailable)
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        match entry(key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(unavailable(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes to the keyring of the session running the tests, so it is only
    /// run by hand: `cargo test os_keyring -- --ignored`.
    #[test]
    #[ignore = "needs a running keyring service"]
    fn os_keyring_round_trip() {
        let key = "salokino/test";
        OsKeyring.set(key, "value").unwrap();
        assert_eq!(*OsKeyring.get(key).unwrap().unwrap(), "value");
        OsKeyring.delete(key).unwrap();
        OsKeyring.delete(key).unwrap();
        assert!(OsKeyring.get(key).unwrap().is_none());
    }
}
