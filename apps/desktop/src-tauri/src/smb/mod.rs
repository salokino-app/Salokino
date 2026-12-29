//! SMB2/3 access to network shares (ADR-005). Rust owns the sessions; the
//! login is passed to the client separately, so it never appears in a URL.

pub mod discovery;
pub mod stream;

use std::{future::Future, sync::Arc, time::Duration};

use futures_util::StreamExt;
use smb::{
    Client, ClientConfig, ConnectionConfig, Directory, FileAccessMask, FileCreateArgs,
    FileIdBothDirectoryInformation, FileStandardInformation, Resource, Status, UncPath,
};

use crate::library::credentials::SourceCredential;

/// Prefix of the stored path of an SMB source: `smb://server[:port]/share`.
pub const URL_PREFIX: &str = "smb://";

/// ADR-020: connection, authentication and opening the share.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// ADR-020: any single request after that.
pub const READ_TIMEOUT: Duration = Duration::from_secs(15);
/// Stops a folder that links back to itself.
const MAX_DEPTH: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Refused,
    ShareNotFound,
    Offline,
    NotFound,
    Failed,
}

// Fixed texts: errors of the SMB library are never shown or logged.
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Refused => "The server refused the user name or password.",
            Self::ShareNotFound => "The server has no share with this name.",
            Self::Offline => "The server is unreachable or too slow.",
            Self::NotFound => "The file or folder is no longer on the share.",
            Self::Failed => "The share could not be read.",
        })
    }
}

impl From<smb::Error> for Error {
    fn from(error: smb::Error) -> Self {
        use smb::Error as E;
        match error {
            E::UnexpectedMessageStatus(status) | E::ReceivedErrorMessage(status, _) => {
                match Status::try_from(status) {
                    Ok(Status::LogonFailure | Status::AccessDenied) => Self::Refused,
                    Ok(Status::BadNetworkName) => Self::ShareNotFound,
                    Ok(Status::ObjectNameNotFound | Status::ObjectPathNotFound) => Self::NotFound,
                    Ok(Status::NetworkNameDeleted | Status::UserSessionDeleted) => Self::Offline,
                    _ => Self::Failed,
                }
            }
            E::SspiError(_) => Self::Refused,
            E::IoError(_)
            | E::TransportError(_)
            | E::ConnectionStopped
            | E::OperationTimeout(..)
            | E::Cancelled(_) => Self::Offline,
            _ => Self::Failed,
        }
    }
}

/// A share, and a path inside it with `/` separators (empty for its root).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Location {
    pub server: String,
    pub port: Option<u16>,
    pub share: String,
    pub path: String,
}

impl Location {
    /// Checks what the user typed. `server` is a name or address, optionally
    /// followed by `:port`.
    pub fn share(server: &str, share: &str) -> Result<Self, String> {
        let server = server.trim().to_lowercase();
        let share = share.trim();
        let (server, port) = match server.rsplit_once(':') {
            Some((host, port)) if !host.contains(':') => (
                host.to_owned(),
                Some(
                    port.parse::<u16>()
                        .ok()
                        .filter(|port| *port > 0)
                        .ok_or("The port after \":\" must be a number.")?,
                ),
            ),
            _ => (server, None),
        };
        let bad = |c: char| c.is_whitespace() || c.is_control() || "/\\@?#".contains(c);
        if server.is_empty() || server.contains(bad) || server.contains(':') {
            return Err("Enter the server's name or address, without slashes or spaces.".into());
        }
        if share.is_empty() || share.contains(['/', '\\']) || share.chars().any(char::is_control) {
            return Err("Enter the share name, without slashes.".into());
        }
        Ok(Self {
            server,
            port: port.filter(|port| *port != 445),
            share: share.to_owned(),
            path: String::new(),
        })
    }

    /// The stored path of the file.
    pub fn file_url(&self) -> String {
        format!("{}/{}", self.source_url(), self.path)
    }

    /// Reads a stored `smb://server[:port]/share[/path]`.
    pub fn parse(url: &str) -> Option<Self> {
        // Windows joins the source and file paths with a backslash.
        let rest = url.strip_prefix(URL_PREFIX)?.replace('\\', "/");
        let mut parts = rest.splitn(3, '/');
        let mut location = Self::share(parts.next()?, parts.next()?).ok()?;
        location.path = parts.next().unwrap_or_default().to_owned();
        Some(location)
    }

    /// The stored path of the share.
    pub fn source_url(&self) -> String {
        let port = self.port.map(|p| format!(":{p}")).unwrap_or_default();
        format!("{URL_PREFIX}{}{port}/{}", self.server, self.share)
    }

    fn unc(&self, path: &str) -> Result<UncPath, Error> {
        let unc = UncPath::new(&self.server)?.with_share(&self.share)?;
        Ok(if path.is_empty() {
            unc
        } else {
            unc.with_path(&path.replace('/', "\\"))
        })
    }
}

/// A file found on a share.
pub struct Entry {
    pub path: String,
    pub size: i64,
    /// Unix seconds.
    pub modified: i64,
}

/// An authenticated connection to one share. The client library panics when a
/// connection is dropped outside the async runtime: keep it inside.
pub struct Session {
    client: Client,
    location: Location,
}

async fn within<T>(
    limit: Duration,
    work: impl Future<Output = Result<T, smb::Error>>,
) -> Result<T, Error> {
    tokio::time::timeout(limit, work)
        .await
        .map_err(|_| Error::Offline)?
        .map_err(Error::from)
}

impl Session {
    /// Connects and opens the share; without a login, as a guest.
    pub async fn connect(
        location: &Location,
        login: Option<&SourceCredential>,
    ) -> Result<Self, Error> {
        // The client library now and then rejects a signed answer of a
        // healthy server; a new connection does not repeat it.
        match Self::connect_once(location, login).await {
            Err(Error::Failed) => Self::connect_once(location, login).await,
            result => result,
        }
    }

    async fn connect_once(
        location: &Location,
        login: Option<&SourceCredential>,
    ) -> Result<Self, Error> {
        let client = Client::new(ClientConfig {
            dfs: false,
            connection: ConnectionConfig {
                port: location.port,
                timeout: Some(READ_TIMEOUT),
                allow_unsigned_guest_access: login.is_none(),
                ..ConnectionConfig::default()
            },
            ..ClientConfig::default()
        });
        let (user, password) = match login {
            Some(login) => (
                match &login.domain {
                    Some(domain) => format!("{domain}\\{}", login.username),
                    None => login.username.clone(),
                },
                login.password.to_string(),
            ),
            None => ("guest".into(), String::new()),
        };
        let unc = location.unc("")?;
        within(CONNECT_TIMEOUT, client.share_connect(&unc, &user, password)).await?;
        Ok(Self {
            client,
            location: location.clone(),
        })
    }

    async fn open(&self, path: &str) -> Result<Resource, Error> {
        let access = FileAccessMask::new().with_generic_read(true);
        within(
            READ_TIMEOUT,
            self.client.create_file(
                &self.location.unc(path)?,
                &FileCreateArgs::make_open_existing(access),
            ),
        )
        .await
    }

    /// Lists the files of the share that `wanted` accepts, and counts the
    /// folders that could not be read. Hidden (dot) entries are left out.
    pub async fn list(
        &self,
        wanted: impl Fn(&str) -> bool,
        progress: &mut (dyn FnMut(usize) + Send),
    ) -> Result<(Vec<Entry>, usize), Error> {
        let mut found = Vec::new();
        let mut skipped = 0;
        let mut folders = vec![(String::new(), 0)];
        while let Some((folder, depth)) = folders.pop() {
            match self.list_folder(&folder).await {
                Ok(entries) => {
                    for (name, is_folder, size, modified) in entries {
                        if name.starts_with('.') || name.contains(['/', '\\']) {
                            continue;
                        }
                        let path = if folder.is_empty() {
                            name
                        } else {
                            format!("{folder}/{name}")
                        };
                        if is_folder {
                            if depth < MAX_DEPTH {
                                folders.push((path, depth + 1));
                            } else {
                                skipped += 1;
                            }
                        } else if wanted(&path) {
                            found.push(Entry {
                                path,
                                size,
                                modified,
                            });
                            progress(found.len());
                        }
                    }
                }
                // A forbidden or vanished sub-folder must not hide the rest.
                Err(Error::Refused | Error::NotFound | Error::Failed) if depth > 0 => skipped += 1,
                Err(error) => return Err(error),
            }
        }
        Ok((found, skipped))
    }

    async fn list_folder(&self, path: &str) -> Result<Vec<(String, bool, i64, i64)>, Error> {
        let Resource::Directory(directory) = self.open(path).await? else {
            return Err(Error::NotFound);
        };
        let directory = Arc::new(directory);
        let mut entries = Vec::new();
        {
            let mut stream = within(
                READ_TIMEOUT,
                Directory::query::<FileIdBothDirectoryInformation>(&directory, "*"),
            )
            .await?;
            while let Some(item) = tokio::time::timeout(READ_TIMEOUT, stream.next())
                .await
                .map_err(|_| Error::Offline)?
            {
                let item = item?;
                entries.push((
                    item.file_name.to_string(),
                    item.file_attributes.directory(),
                    item.end_of_file as i64,
                    item.last_write_time
                        .date_time()
                        .assume_utc()
                        .unix_timestamp(),
                ));
            }
        }
        let _ = within(READ_TIMEOUT, directory.close()).await;
        Ok(entries)
    }

    /// Opens a file of the share for reading; returns it with its size.
    pub async fn open_file(&self, path: &str) -> Result<(smb::File, u64), Error> {
        let Resource::File(file) = self.open(path).await? else {
            return Err(Error::NotFound);
        };
        let info = within(READ_TIMEOUT, file.query_info::<FileStandardInformation>()).await?;
        Ok((file, info.end_of_file))
    }

    pub async fn close(&self) {
        let _ = within(CONNECT_TIMEOUT, self.client.close()).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_the_server_and_share() {
        let location = Location::share(" NAS.local ", " media ").unwrap();
        assert_eq!(location.source_url(), "smb://nas.local/media");
        assert_eq!(
            Location::share("10.0.0.2:1445", "demo")
                .unwrap()
                .source_url(),
            "smb://10.0.0.2:1445/demo"
        );
        assert_eq!(
            Location::share("nas:445", "a").unwrap().source_url(),
            "smb://nas/a"
        );
        for (server, share) in [
            ("", "a"),
            ("user:secret@nas", "a"),
            ("nas/a", "a"),
            ("nas", ""),
            ("nas", "a/b"),
            ("nas:x", "a"),
        ] {
            assert!(Location::share(server, share).is_err(), "{server} {share}");
        }
    }

    #[test]
    fn parses_stored_paths_with_either_separator() {
        let location = Location::parse("smb://nas/media\\Films/a b#1.mkv").unwrap();
        assert_eq!((location.share.as_str(), location.port), ("media", None));
        assert_eq!(location.path, "Films/a b#1.mkv");
        assert!(Location::parse("/home/a.mkv").is_none());
    }

    #[test]
    fn errors_never_repeat_what_the_library_said() {
        let error = Error::from(smb::Error::InvalidArgument("secret".into()));
        assert!(!error.to_string().contains("secret"));
    }
}
