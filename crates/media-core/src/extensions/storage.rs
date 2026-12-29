//! One JSON file per extension, holding a string map for each profile.
use super::{ErrorCode, HostError, lock};
use std::{collections::BTreeMap, fs, io, path::PathBuf, sync::Mutex};

type Data = BTreeMap<i64, BTreeMap<String, String>>;

pub(super) struct Storage {
    directory: PathBuf,
    /// Serialises read-modify-write between concurrent calls.
    access: Mutex<()>,
}

fn unavailable(error: impl std::fmt::Display) -> HostError {
    HostError::new(ErrorCode::Unavailable, format!("storage: {error}"))
}

impl Storage {
    pub fn new(directory: PathBuf) -> Self {
        Self {
            directory,
            access: Mutex::new(()),
        }
    }

    /// Identifiers come from validated manifests, so they are safe file names.
    fn path(&self, extension: &str) -> PathBuf {
        self.directory.join(format!("{extension}.json"))
    }

    fn read(&self, extension: &str) -> Result<Data, HostError> {
        match fs::read(self.path(extension)) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(unavailable),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Data::new()),
            Err(e) => Err(unavailable(e)),
        }
    }

    pub fn get(
        &self,
        extension: &str,
        profile: i64,
        key: &str,
    ) -> Result<Option<String>, HostError> {
        let _guard = lock(&self.access);
        Ok(self
            .read(extension)?
            .remove(&profile)
            .and_then(|mut values| values.remove(key)))
    }

    /// `None` removes the key.
    pub fn set(
        &self,
        extension: &str,
        profile: i64,
        key: &str,
        value: Option<&str>,
        quota: usize,
    ) -> Result<(), HostError> {
        let _guard = lock(&self.access);
        let mut data = self.read(extension)?;
        let values = data.entry(profile).or_default();
        match value {
            Some(value) => values.insert(key.to_owned(), value.to_owned()),
            None => values.remove(key),
        };
        let used: usize = data
            .values()
            .flatten()
            .map(|(key, value)| key.len() + value.len())
            .sum();
        // A removal is always possible, even when the quota has been lowered.
        if value.is_some() && used > quota {
            return Err(HostError::new(
                ErrorCode::LimitExceeded,
                "the storage quota is full",
            ));
        }
        fs::create_dir_all(&self.directory).map_err(unavailable)?;
        let path = self.path(extension);
        let temporary = path.with_extension("part");
        fs::write(&temporary, serde_json::to_vec(&data).map_err(unavailable)?)
            .and_then(|()| fs::rename(&temporary, &path))
            .map_err(unavailable)
    }

    pub fn remove_all(&self, extension: &str) -> Result<(), HostError> {
        let _guard = lock(&self.access);
        match fs::remove_file(self.path(extension)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(unavailable(e)),
            _ => Ok(()),
        }
    }
}
