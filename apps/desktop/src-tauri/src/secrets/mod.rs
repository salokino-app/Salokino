//! Storage of application secrets (ADR-008): the OS keyring, or a vault file
//! unlocked by a master password when no keyring is usable. Callers keep only a
//! [`SecretRef`]; the secret itself never goes to SQLite, events or logs.

pub mod commands;
mod store;
mod vault;

use std::{
    fmt,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use serde::{Serialize, Serializer, ser::SerializeStruct};
pub use store::{Keyring, OsKeyring};
use vault::Vault;
pub(crate) use vault::argon2_params;
pub use zeroize::Zeroizing;

/// Shortest master password accepted for a new vault.
pub const MIN_PASSWORD_LENGTH: usize = 8;

/// Entry read to find out whether the keyring answers.
const PROBE_KEY: &str = "salokino/probe";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretError {
    /// The store holding the secret cannot be reached.
    Unavailable(String),
    /// The vault must be unlocked first.
    Locked,
    WrongPassword,
    /// No keyring is usable and no vault has been created.
    NoVault,
    VaultExists,
    WeakPassword,
    /// The acting profile may not do this now.
    Forbidden(String),
    /// The caller sent something that cannot be stored.
    Invalid(String),
    /// Reading or writing failed, or the data is damaged.
    Storage(String),
}

impl SecretError {
    /// Stable identifier the interface and the APIs can match.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unavailable(_) => "unavailable",
            Self::Locked => "locked",
            Self::WrongPassword => "wrong_password",
            Self::NoVault => "no_vault",
            Self::VaultExists => "vault_exists",
            Self::WeakPassword => "weak_password",
            Self::Forbidden(_) => "forbidden",
            Self::Invalid(_) => "invalid",
            Self::Storage(_) => "storage",
        }
    }
}

impl fmt::Display for SecretError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(reason) => write!(
                f,
                "The system keychain cannot be used ({reason}). Unlock or start it, then try again."
            ),
            Self::Locked => {
                f.write_str("The credential vault is locked. Unlock it, then try again.")
            }
            Self::WrongPassword => {
                f.write_str("Wrong password, or the vault file is damaged. Try again.")
            }
            Self::NoVault => {
                f.write_str("No system keychain is available. Create a credential vault first.")
            }
            Self::VaultExists => f.write_str("A credential vault already exists. Unlock it."),
            Self::WeakPassword => write!(
                f,
                "The password needs at least {MIN_PASSWORD_LENGTH} characters."
            ),
            Self::Forbidden(reason) | Self::Invalid(reason) | Self::Storage(reason) => {
                f.write_str(reason)
            }
        }
    }
}

impl Serialize for SecretError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut error = serializer.serialize_struct("SecretError", 2)?;
        error.serialize_field("code", self.code())?;
        error.serialize_field("message", &self.to_string())?;
        error.end()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretStore {
    Keyring,
    Vault,
}

impl SecretStore {
    /// The value of `secret_store` columns.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Keyring => "keyring",
            Self::Vault => "vault",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "keyring" => Some(Self::Keyring),
            "vault" => Some(Self::Vault),
            _ => None,
        }
    }
}

/// Where a secret is kept; this is all SQLite may record about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretRef {
    pub store: SecretStore,
    /// Name of the entry, such as `salokino/source/3`.
    pub key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum VaultState {
    None,
    Locked,
    Unlocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretsStatus {
    pub keyring_available: bool,
    pub vault: VaultState,
}

/// The single entry point to secrets. Cloning is cheap and shares the unlocked
/// state. Calls block (keyring IPC, Argon2id): run them off the main thread.
#[derive(Clone)]
pub struct Secrets {
    keyring: Arc<dyn Keyring>,
    vault: Arc<Mutex<Vault>>,
}

impl Secrets {
    pub fn new(keyring: Arc<dyn Keyring>, vault_path: PathBuf) -> Self {
        Self {
            keyring,
            vault: Arc::new(Mutex::new(Vault::new(vault_path))),
        }
    }

    fn vault(&self) -> MutexGuard<'_, Vault> {
        self.vault.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn keyring_available(&self) -> bool {
        self.keyring.get(PROBE_KEY).is_ok()
    }

    pub fn status(&self) -> SecretsStatus {
        SecretsStatus {
            keyring_available: self.keyring_available(),
            vault: self.vault().state(),
        }
    }

    /// Creates the vault and leaves it unlocked.
    pub fn create_vault(&self, password: &str) -> Result<(), SecretError> {
        if password.chars().count() < MIN_PASSWORD_LENGTH {
            return Err(SecretError::WeakPassword);
        }
        self.vault().create(password)
    }

    pub fn unlock(&self, password: &str) -> Result<(), SecretError> {
        self.vault().unlock(password)
    }

    pub fn lock(&self) {
        self.vault().lock();
    }

    /// Deletes the vault and every secret in it: the only way out of a
    /// forgotten master password.
    pub fn reset_vault(&self) -> Result<(), SecretError> {
        self.vault().reset()
    }

    /// Stores or replaces a secret: in the keyring when one answers, else in
    /// the vault, which must be unlocked.
    pub fn put(&self, key: &str, secret: &str) -> Result<SecretRef, SecretError> {
        let store = if self.keyring_available() {
            self.keyring.set(key, secret)?;
            SecretStore::Keyring
        } else {
            self.vault().set(key, secret)?;
            SecretStore::Vault
        };
        Ok(SecretRef {
            store,
            key: key.into(),
        })
    }

    /// Reads a secret; `None` when the store no longer holds it.
    pub fn get(&self, secret: &SecretRef) -> Result<Option<Zeroizing<String>>, SecretError> {
        match secret.store {
            SecretStore::Keyring => self.keyring.get(&secret.key),
            SecretStore::Vault => self.vault().get(&secret.key),
        }
    }

    /// Deletes a secret; deleting a missing one succeeds.
    pub fn delete(&self, secret: &SecretRef) -> Result<(), SecretError> {
        match secret.store {
            SecretStore::Keyring => self.keyring.delete(&secret.key),
            SecretStore::Vault => self.vault().delete(&secret.key),
        }
    }

    /// Finds a secret whose store is not recorded anywhere, such as the key of
    /// a service of the app. A locked vault is an error, not an absence.
    #[allow(dead_code)] // Used by the TLS key of the remote API (#52).
    pub fn lookup(&self, key: &str) -> Result<Option<(SecretRef, Zeroizing<String>)>, SecretError> {
        let found = |store, value| {
            let key = key.into();
            Ok(Some((SecretRef { store, key }, value)))
        };
        if self.keyring_available()
            && let Some(value) = self.keyring.get(key)?
        {
            return found(SecretStore::Keyring, value);
        }
        let vault = self.vault();
        if vault.state() == VaultState::None {
            return Ok(None);
        }
        match vault.get(key)? {
            Some(value) => found(SecretStore::Vault, value),
            None => Ok(None),
        }
    }
}

/// An in-memory keyring for tests, which can be made unavailable.
#[cfg(test)]
#[derive(Default)]
pub struct MemoryKeyring {
    pub entries: Mutex<std::collections::HashMap<String, String>>,
    pub unavailable: std::sync::atomic::AtomicBool,
}

#[cfg(test)]
impl MemoryKeyring {
    fn check(&self) -> Result<(), SecretError> {
        if self.unavailable.load(std::sync::atomic::Ordering::SeqCst) {
            Err(SecretError::Unavailable("no Secret Service".into()))
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
impl Keyring for MemoryKeyring {
    fn get(&self, key: &str) -> Result<Option<Zeroizing<String>>, SecretError> {
        self.check()?;
        Ok(self
            .entries
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .map(Zeroizing::new))
    }

    fn set(&self, key: &str, secret: &str) -> Result<(), SecretError> {
        self.check()?;
        self.entries
            .lock()
            .unwrap()
            .insert(key.into(), secret.into());
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        self.check()?;
        self.entries.lock().unwrap().remove(key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering::SeqCst;

    fn setup() -> (tempfile::TempDir, Arc<MemoryKeyring>, Secrets) {
        let dir = tempfile::tempdir().unwrap();
        let keyring = Arc::new(MemoryKeyring::default());
        let secrets = Secrets::new(keyring.clone(), dir.path().join("vault.json"));
        (dir, keyring, secrets)
    }

    #[test]
    fn keyring_is_used_and_entries_are_replaced_and_deleted() {
        let (dir, keyring, secrets) = setup();
        let reference = secrets.put("salokino/source/1", "first").unwrap();
        assert_eq!(reference.store, SecretStore::Keyring);
        secrets.put("salokino/source/1", "second").unwrap();
        assert_eq!(*secrets.get(&reference).unwrap().unwrap(), "second");
        assert_eq!(
            *secrets.lookup("salokino/source/1").unwrap().unwrap().1,
            "second"
        );
        secrets.delete(&reference).unwrap();
        secrets.delete(&reference).unwrap();
        assert!(secrets.get(&reference).unwrap().is_none());
        assert!(keyring.entries.lock().unwrap().is_empty());
        assert!(!dir.path().join("vault.json").exists());
    }

    #[test]
    fn an_unavailable_keyring_reports_the_missing_vault_then_uses_it() {
        let (dir, keyring, secrets) = setup();
        keyring.unavailable.store(true, SeqCst);
        assert_eq!(
            secrets.status(),
            SecretsStatus {
                keyring_available: false,
                vault: VaultState::None
            }
        );
        assert_eq!(secrets.put("a", "s3cret"), Err(SecretError::NoVault));
        assert_eq!(secrets.unlock("password1"), Err(SecretError::NoVault));
        assert_eq!(
            secrets.create_vault("short"),
            Err(SecretError::WeakPassword)
        );
        secrets.create_vault("password1").unwrap();
        assert_eq!(
            secrets.create_vault("password2"),
            Err(SecretError::VaultExists)
        );
        let reference = secrets.put("a", "s3cret").unwrap();
        assert_eq!(reference.store, SecretStore::Vault);
        assert_eq!(*secrets.get(&reference).unwrap().unwrap(), "s3cret");
        let file = std::fs::read_to_string(dir.path().join("vault.json")).unwrap();
        assert!(!file.contains("s3cret") && !file.contains("password1"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.path().join("vault.json"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn a_vault_is_locked_until_the_right_password_and_survives_restart() {
        let (dir, keyring, secrets) = setup();
        keyring.unavailable.store(true, SeqCst);
        secrets.create_vault("password1").unwrap();
        let reference = secrets.put("a", "one").unwrap();
        secrets.put("a", "two").unwrap();

        let restarted = Secrets::new(keyring.clone(), dir.path().join("vault.json"));
        assert_eq!(restarted.status().vault, VaultState::Locked);
        assert_eq!(restarted.get(&reference), Err(SecretError::Locked));
        assert_eq!(restarted.put("b", "x"), Err(SecretError::Locked));
        assert_eq!(restarted.delete(&reference), Err(SecretError::Locked));
        assert_eq!(restarted.lookup("a"), Err(SecretError::Locked));
        assert_eq!(
            restarted.unlock("password2"),
            Err(SecretError::WrongPassword)
        );
        assert_eq!(restarted.status().vault, VaultState::Locked);
        restarted.unlock("password1").unwrap();
        assert_eq!(*restarted.get(&reference).unwrap().unwrap(), "two");
        restarted.lock();
        assert_eq!(restarted.get(&reference), Err(SecretError::Locked));

        restarted.reset_vault().unwrap();
        assert_eq!(restarted.status().vault, VaultState::None);
        assert!(restarted.get(&reference).unwrap().is_none());
    }

    #[test]
    fn a_keyring_secret_is_unavailable_when_the_keyring_goes_away() {
        let (_dir, keyring, secrets) = setup();
        let reference = secrets.put("a", "one").unwrap();
        keyring.unavailable.store(true, SeqCst);
        let error = secrets.get(&reference).unwrap_err();
        assert_eq!(error.code(), "unavailable");
        assert_eq!(
            secrets.delete(&reference).unwrap_err().code(),
            "unavailable"
        );
    }

    #[test]
    fn a_damaged_vault_file_is_reported() {
        let (dir, _keyring, secrets) = setup();
        std::fs::write(dir.path().join("vault.json"), "not a vault").unwrap();
        assert_eq!(secrets.unlock("password1").unwrap_err().code(), "storage");
    }
}
