//! The fallback vault: a map of secrets encrypted with ChaCha20-Poly1305 under
//! a key derived from the master password with Argon2id (ADR-008).

use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{ChaCha20Poly1305, KeyInit, Nonce, aead::Aead};
use serde::{Deserialize, Serialize};

use super::{SecretError, VaultState, Zeroizing};

const FORMAT: u32 = 1;
/// Upper bounds of the parameters read back from the file, so a damaged file
/// cannot make the app allocate or compute without end.
const MAX_MEMORY_KIB: u32 = 1024 * 1024;
const MAX_ITERATIONS: u32 = 16;

type Entries = BTreeMap<String, String>;

/// Argon2id parameters: the recommended defaults, and the cheapest ones in tests.
pub(crate) fn argon2_params() -> Params {
    if cfg!(test) {
        Params::new(Params::MIN_M_COST, 1, 1, None).expect("valid test parameters")
    } else {
        Params::default()
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Header {
    format: u32,
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
    salt: [u8; 16],
}

#[derive(Serialize, Deserialize)]
struct File {
    header: Header,
    nonce: [u8; 12],
    data: Vec<u8>,
}

struct Unlocked {
    header: Header,
    key: Zeroizing<[u8; 32]>,
}

pub(super) struct Vault {
    path: PathBuf,
    unlocked: Option<Unlocked>,
}

impl Vault {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            unlocked: None,
        }
    }

    pub fn state(&self) -> VaultState {
        if !self.path.exists() {
            VaultState::None
        } else if self.unlocked.is_some() {
            VaultState::Unlocked
        } else {
            VaultState::Locked
        }
    }

    pub fn create(&mut self, password: &str) -> Result<(), SecretError> {
        if self.path.exists() {
            return Err(SecretError::VaultExists);
        }
        let params = argon2_params();
        let header = Header {
            format: FORMAT,
            memory_kib: params.m_cost(),
            iterations: params.t_cost(),
            parallelism: params.p_cost(),
            salt: rand::random(),
        };
        let key = derive(password, &header)?;
        let unlocked = Unlocked { header, key };
        write(&self.path, &unlocked, &Entries::new())?;
        self.unlocked = Some(unlocked);
        Ok(())
    }

    pub fn unlock(&mut self, password: &str) -> Result<(), SecretError> {
        let file = read(&self.path)?.ok_or(SecretError::NoVault)?;
        let key = derive(password, &file.header)?;
        let unlocked = Unlocked {
            header: file.header.clone(),
            key,
        };
        decrypt(&unlocked, &file)?;
        self.unlocked = Some(unlocked);
        Ok(())
    }

    pub fn lock(&mut self) {
        self.unlocked = None;
    }

    pub fn reset(&mut self) -> Result<(), SecretError> {
        self.unlocked = None;
        match fs::remove_file(&self.path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(storage(error)),
            _ => Ok(()),
        }
    }

    pub fn get(&self, key: &str) -> Result<Option<Zeroizing<String>>, SecretError> {
        if !self.path.exists() {
            return Ok(None);
        }
        Ok(self.entries()?.1.remove(key).map(Zeroizing::new))
    }

    pub fn set(&mut self, key: &str, secret: &str) -> Result<(), SecretError> {
        if !self.path.exists() {
            return Err(SecretError::NoVault);
        }
        let (unlocked, mut entries) = self.entries()?;
        entries.insert(key.into(), secret.into());
        write(&self.path, unlocked, &entries)
    }

    pub fn delete(&mut self, key: &str) -> Result<(), SecretError> {
        if !self.path.exists() {
            return Ok(());
        }
        let (unlocked, mut entries) = self.entries()?;
        if entries.remove(key).is_none() {
            return Ok(());
        }
        write(&self.path, unlocked, &entries)
    }

    fn entries(&self) -> Result<(&Unlocked, Entries), SecretError> {
        let unlocked = self.unlocked.as_ref().ok_or(SecretError::Locked)?;
        let file = read(&self.path)?.ok_or(SecretError::NoVault)?;
        Ok((unlocked, decrypt(unlocked, &file)?))
    }
}

fn storage(error: impl std::fmt::Display) -> SecretError {
    SecretError::Storage(format!("The credential vault could not be used: {error}"))
}

fn derive(password: &str, header: &Header) -> Result<Zeroizing<[u8; 32]>, SecretError> {
    if header.format != FORMAT
        || header.memory_kib > MAX_MEMORY_KIB
        || header.iterations > MAX_ITERATIONS
    {
        return Err(storage("unsupported file"));
    }
    let params = Params::new(
        header.memory_kib,
        header.iterations,
        header.parallelism,
        Some(32),
    )
    .map_err(storage)?;
    let mut key = Zeroizing::new([0; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), &header.salt, key.as_mut())
        .map_err(storage)?;
    Ok(key)
}

fn read(path: &Path) -> Result<Option<File>, SecretError> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(storage),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(storage(error)),
    }
}

fn decrypt(unlocked: &Unlocked, file: &File) -> Result<Entries, SecretError> {
    let cipher = ChaCha20Poly1305::new_from_slice(unlocked.key.as_ref()).map_err(storage)?;
    let plain = Zeroizing::new(
        cipher
            .decrypt(&Nonce::from(file.nonce), file.data.as_slice())
            .map_err(|_| SecretError::WrongPassword)?,
    );
    serde_json::from_slice(&plain).map_err(storage)
}

/// Encrypts `entries` under a fresh nonce and replaces the file in one rename.
fn write(path: &Path, unlocked: &Unlocked, entries: &Entries) -> Result<(), SecretError> {
    let cipher = ChaCha20Poly1305::new_from_slice(unlocked.key.as_ref()).map_err(storage)?;
    let nonce: [u8; 12] = rand::random();
    let plain = Zeroizing::new(serde_json::to_vec(entries).map_err(storage)?);
    let file = File {
        header: unlocked.header.clone(),
        nonce,
        data: cipher
            .encrypt(&Nonce::from(nonce), plain.as_slice())
            .map_err(storage)?,
    };
    let temporary = path.with_extension("tmp");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut output = options.open(&temporary).map_err(storage)?;
    output
        .write_all(&serde_json::to_vec(&file).map_err(storage)?)
        .and_then(|()| output.sync_all())
        .and_then(|()| fs::rename(&temporary, path))
        .map_err(storage)
}
