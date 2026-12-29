//! Installed extensions (#89): installation from a package or the local
//! catalogue, consent, persistence and the calls made to them. The sandbox and
//! the package rules are in `media_core::extensions`.

pub mod adapters;
pub mod commands;
mod events;
mod series;
mod view;

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

use media_core::extensions::{
    Application, CallError, ErrorCode, Extension, Kind, Limits, Manifest, MediaLink, Permission,
    Runtime, SourcePage, SystemClock, TileBody,
    package::{self, CatalogEntry, Package, PackageError},
};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Map, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::{library::Library, player::Current};
use adapters::{AppPlayer, Playback, Player, Profiles};
pub use series::SeriesAnswer;
pub use view::{CatalogItem, Installed, Preview, Source, Widget};

/// Emitted when an extension is installed, changed or stopped; the payload is a
/// sentence to announce, or empty.
pub const CHANGED_EVENT: &str = "extensions-changed";
/// Emitted when a timer may have changed a tile.
pub const WIDGETS_EVENT: &str = "extension-widgets";
const TICK: Duration = Duration::from_millis(500);
const CATALOG_INDEX: &str = "index.json";
const MANIFEST: &str = "manifest.json";

const CHECKSUM: &str = "Couldn’t install this package. Its checksum differs from the catalogue.";
const INVALID: &str =
    "Couldn’t install this package. Choose a valid extension package compatible with this host.";

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn sql(error: rusqlite::Error) -> String {
    error.to_string()
}

fn disk(error: std::io::Error) -> String {
    format!("The extension files could not be written or read: {error}")
}

fn rejected(error: PackageError) -> String {
    eprintln!("extension package rejected: {error}");
    match error {
        PackageError::ChecksumMismatch => CHECKSUM.into(),
        PackageError::Invalid(_) => INVALID.into(),
    }
}

/// What a viewer is told when a call to an extension does not succeed.
fn explain(name: &str, error: &CallError) -> String {
    match error {
        CallError::Error(e) => match e.code {
            ErrorCode::PermissionDenied => format!("{name} is not allowed to do that."),
            ErrorCode::NotFound => format!("{name} found nothing."),
            ErrorCode::Network => format!("{name} could not reach its service."),
            ErrorCode::Unavailable => format!("The service of {name} is unavailable."),
            ErrorCode::LimitExceeded => format!("{name} reached a limit."),
            ErrorCode::NoSession => "Nothing is playing.".into(),
            ErrorCode::InvalidRequest | ErrorCode::Unsupported => {
                format!("{name} could not answer.")
            }
        },
        CallError::Disabled => stopped(name),
        CallError::NotLoaded => format!("{name} is not running."),
        CallError::Failed { .. } | CallError::Cancelled => format!("{name} failed."),
    }
}

fn stopped(name: &str) -> String {
    format!("{name} was disabled after repeated failures. You can keep using the media center.")
}

/// The database row of an installed extension.
struct Row {
    id: String,
    name: String,
    version: String,
    sha256: String,
    install_path: String,
    enabled: bool,
    disabled_reason: Option<String>,
    failures: u32,
    settings: Map<String, Value>,
}

const COLUMNS: &str = "id, name, version, package_sha256, install_path, is_enabled, \
                       disabled_reason, consecutive_failures, settings";

fn from_row(row: &rusqlite::Row) -> rusqlite::Result<Row> {
    Ok(Row {
        id: row.get(0)?,
        name: row.get(1)?,
        version: row.get(2)?,
        sha256: row.get(3)?,
        install_path: row.get(4)?,
        enabled: row.get(5)?,
        disabled_reason: row.get(6)?,
        failures: row.get(7)?,
        settings: serde_json::from_str(&row.get::<_, String>(8)?).unwrap_or_default(),
    })
}

fn rows(conn: &Connection) -> Result<Vec<Row>, String> {
    conn.prepare(&format!(
        "SELECT {COLUMNS} FROM installed_extension ORDER BY name COLLATE NOCASE, id"
    ))
    .and_then(|mut statement| statement.query_map([], from_row)?.collect())
    .map_err(sql)
}

fn find(conn: &Connection, id: &str) -> Result<Option<Row>, String> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM installed_extension WHERE id = ?1"),
        [id],
        from_row,
    )
    .optional()
    .map_err(sql)
}

fn existing(conn: &Connection, id: &str) -> Result<Row, String> {
    find(conn, id)?.ok_or_else(|| "This extension is no longer installed.".into())
}

/// The accepted permissions of an extension.
fn grants(conn: &Connection, id: &str) -> Result<HashSet<Permission>, String> {
    conn.prepare("SELECT permission, scope FROM extension_permission WHERE extension_id = ?1")
        .and_then(|mut statement| {
            statement
                .query_map([id], |r| {
                    let (permission, scope): (String, String) = (r.get(0)?, r.get(1)?);
                    Ok(if permission == "network" {
                        format!("network:{scope}")
                    } else {
                        permission
                    })
                })?
                .collect::<Result<Vec<_>, _>>()
        })
        .map_err(sql)?
        .iter()
        .map(|permission| permission.parse())
        .collect()
}

struct Inner {
    runtime: Runtime,
    library: Library,
    /// The application data folder; install paths are relative to it.
    root: PathBuf,
    player: Arc<dyn Player>,
    /// Serialises installations and other changes.
    changes: Mutex<()>,
    /// The package last inspected, waiting for the administrator's consent.
    pending: Mutex<Option<Package>>,
    /// Why an enabled extension could not be loaded.
    problems: Mutex<HashMap<String, String>>,
    pictures: Mutex<HashSet<(i64, String, String)>>,
    last_playback: Mutex<Option<Current>>,
}

/// Cloning shares the state.
#[derive(Clone)]
pub struct Extensions(Arc<Inner>);

/// What one [`Extensions::tick`] changed.
#[derive(Default)]
pub struct Tick {
    pub widgets_changed: bool,
    /// Sentences about extensions that were stopped.
    pub stopped: Vec<String>,
}

impl Extensions {
    pub fn new(library: Library, root: PathBuf, player: Arc<dyn Player>) -> Result<Self, String> {
        let profiles = Arc::new(Profiles(library.clone()));
        let runtime = Runtime::new(
            root.join("extension-data"),
            Application {
                profiles: profiles.clone(),
                library: profiles,
                playback: Arc::new(Playback(player.clone())),
                clock: Arc::new(SystemClock),
            },
            Limits::default(),
        )?;
        Ok(Self(Arc::new(Inner {
            runtime,
            library,
            root,
            player,
            changes: Mutex::default(),
            pending: Mutex::default(),
            problems: Mutex::default(),
            pictures: Mutex::default(),
            last_playback: Mutex::default(),
        })))
    }

    fn conn(&self) -> Result<Connection, String> {
        self.0.library.open()
    }

    /// Loads the enabled extensions, at launch. One that cannot be loaded stays
    /// installed and the manager says why.
    pub fn load_installed(&self) -> Result<(), String> {
        let conn = self.conn()?;
        for row in rows(&conn)?.into_iter().filter(|row| row.enabled) {
            if let Err(error) = self.load(&conn, &row) {
                lock(&self.0.problems).insert(row.id, error);
            }
        }
        Ok(())
    }

    fn read_installed(&self, install_path: &str) -> Result<(Manifest, Vec<u8>), String> {
        let folder = self.0.root.join(install_path);
        let manifest = Manifest::parse(&fs::read(folder.join(MANIFEST)).map_err(disk)?)?;
        let module = fs::read(folder.join(&manifest.entry)).map_err(disk)?;
        Ok((manifest, module))
    }

    fn load(&self, conn: &Connection, row: &Row) -> Result<(), String> {
        let (manifest, module) = self.read_installed(&row.install_path)?;
        self.0.runtime.load(Extension {
            granted: grants(conn, &row.id)?,
            manifest,
            module,
            settings: row.settings.clone(),
            consecutive_failures: row.failures,
        })?;
        lock(&self.0.problems).remove(&row.id);
        Ok(())
    }

    /// Reads a package the administrator selected, and keeps it until consent.
    pub fn inspect_file(&self, path: &Path) -> Result<Preview, String> {
        let zip = read_file(path, package::MAX_PACKAGE_BYTES)?;
        self.inspect(package::read(&zip).map_err(rejected)?)
    }

    fn catalog_entries(folder: &Path) -> Result<Vec<CatalogEntry>, String> {
        let index = read_file(&folder.join(CATALOG_INDEX), package::MAX_CATALOG_BYTES)?;
        package::read_catalog(&index).map_err(|error| {
            eprintln!("extension catalogue rejected: {error}");
            "This folder does not hold a valid extension catalogue.".into()
        })
    }

    /// The packages of the catalogue in `folder`.
    pub fn catalog(&self, folder: &Path) -> Result<Vec<CatalogItem>, String> {
        let conn = self.conn()?;
        Self::catalog_entries(folder)?
            .into_iter()
            .map(|entry| {
                let installed = find(&conn, &entry.id)?.map(|row| row.version);
                Ok(CatalogItem::new(entry, installed))
            })
            .collect()
    }

    /// Like [`Extensions::inspect_file`], checking the catalogue's digest.
    pub fn inspect_listed(&self, folder: &Path, file: &str) -> Result<Preview, String> {
        // Only a name read from the index is opened, never one of the caller's.
        let entry = Self::catalog_entries(folder)?
            .into_iter()
            .find(|entry| entry.file == file)
            .ok_or("The catalogue no longer lists this package.")?;
        let zip = read_file(&folder.join(&entry.file), package::MAX_PACKAGE_BYTES)?;
        self.inspect(package::read_listed(&zip, &entry).map_err(rejected)?)
    }

    fn inspect(&self, package: Package) -> Result<Preview, String> {
        let conn = self.conn()?;
        let installed = check_version(&conn, &package)?;
        self.0.runtime.check(&package.module).map_err(|error| {
            eprintln!("extension module rejected: {error}");
            INVALID.to_owned()
        })?;
        let granted = match &installed {
            Some(row) => grants(&conn, &row.id)?,
            None => HashSet::new(),
        };
        let preview = Preview::new(&package, installed.map(|row| row.version), &granted);
        *lock(&self.0.pending) = Some(package);
        Ok(preview)
    }

    /// Installs or updates the inspected package. `approved` is what the
    /// administrator was shown and accepted: it must be exactly what the
    /// package requests.
    pub fn install(&self, sha256: &str, approved: &[String], admin: i64) -> Result<String, String> {
        let _change = lock(&self.0.changes);
        let package = {
            let mut pending = lock(&self.0.pending);
            let matching = pending.as_ref().filter(|p| p.sha256 == sha256);
            let requested: HashSet<String> = matching
                .ok_or("Choose the package again.")?
                .manifest
                .permissions
                .iter()
                .map(ToString::to_string)
                .collect();
            if requested != approved.iter().cloned().collect() {
                return Err("The permissions were not accepted.".into());
            }
            pending.take().expect("checked above")
        };
        let mut conn = self.conn()?;
        let old = check_version(&conn, &package)?;
        let manifest = &package.manifest;
        let (id, name, version) = (&manifest.id, &manifest.name, &manifest.version);
        let install_path = format!("extensions/{id}/{version}");
        let folder = self.0.root.join(&install_path);
        self.write_files(&package, &folder)?;

        let enabled = old.as_ref().is_none_or(|row| row.enabled);
        // Values the new version still accepts are kept.
        let mut settings = old.as_ref().map(|r| r.settings.clone()).unwrap_or_default();
        settings.retain(|key, value| {
            let one = Map::from_iter([(key.clone(), value.clone())]);
            manifest.resolve_settings(&one).is_ok()
        });
        let result = self
            .activate(&package, enabled, old.as_ref(), &settings)
            .and_then(|()| {
                record_installation(
                    &mut conn,
                    &package,
                    &install_path,
                    enabled,
                    &settings,
                    admin,
                )
            });
        if let Err(error) = result {
            // Back to what was there before.
            self.0.runtime.unload(id);
            let _ = fs::remove_dir_all(&folder);
            match &old {
                Some(row) if row.enabled => {
                    if let Err(e) = self.load(&conn, row) {
                        lock(&self.0.problems).insert(row.id.clone(), e);
                    }
                }
                _ => {}
            }
            return Err(match old {
                Some(row) => format!(
                    "{error} Version {} of {name} is still installed.",
                    row.version
                ),
                None => format!("{error} {name} was not installed."),
            });
        }
        lock(&self.0.problems).remove(id);
        Ok(match old {
            Some(row) => {
                if row.install_path != install_path {
                    let _ = fs::remove_dir_all(self.0.root.join(row.install_path));
                }
                format!("Updated {name} to {version}.")
            }
            None => format!("Installed {name}."),
        })
    }

    /// Writes the two files aside, then moves them into place at once.
    fn write_files(&self, package: &Package, folder: &Path) -> Result<(), String> {
        let staging = self.0.root.join("extensions").join(".staging");
        let result = (|| {
            let _ = fs::remove_dir_all(&staging);
            fs::create_dir_all(&staging)?;
            fs::write(staging.join(MANIFEST), &package.manifest_json)?;
            fs::write(staging.join(&package.manifest.entry), &package.module)?;
            // Left over by an interrupted installation.
            let _ = fs::remove_dir_all(folder);
            if let Some(parent) = folder.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::rename(&staging, folder)
        })();
        let _ = fs::remove_dir_all(&staging);
        result.map_err(disk)
    }

    /// Swaps the running version for the new one. A disabled extension stays
    /// disabled; its new module has already been checked.
    fn activate(
        &self,
        package: &Package,
        enabled: bool,
        old: Option<&Row>,
        settings: &Map<String, Value>,
    ) -> Result<(), String> {
        if !enabled {
            return Ok(());
        }
        let manifest = package.manifest.clone();
        let id = manifest.id.clone();
        if old.is_some() {
            // A failure here must not stop the change.
            let _ = self.0.runtime.disabling(&id);
        }
        self.0.runtime.load(Extension {
            granted: manifest.permissions.iter().cloned().collect(),
            manifest,
            module: package.module.clone(),
            settings: settings.clone(),
            consecutive_failures: 0,
        })?;
        self.0.runtime.enabled(&id).map_err(|error| {
            eprintln!("extension {id} failed to start: {error}");
            "The extension failed to start.".into()
        })
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<String, String> {
        let _change = lock(&self.0.changes);
        let conn = self.conn()?;
        let row = existing(&conn, id)?;
        let name = &row.name;
        if enabled {
            let fresh = Row {
                failures: 0,
                settings: row.settings.clone(),
                id: row.id.clone(),
                name: row.name.clone(),
                version: row.version.clone(),
                sha256: row.sha256.clone(),
                install_path: row.install_path.clone(),
                disabled_reason: None,
                enabled: true,
            };
            self.load(&conn, &fresh)?;
            if let Err(error) = self.0.runtime.enabled(id) {
                self.0.runtime.unload(id);
                return Err(format!("{} It stays disabled.", explain(name, &error)));
            }
        } else {
            let _ = self.0.runtime.disabling(id);
            self.0.runtime.unload(id);
            lock(&self.0.problems).remove(id);
        }
        conn.execute(
            "UPDATE installed_extension SET is_enabled = ?2, disabled_reason = ?3,
             consecutive_failures = 0,
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
            params![id, enabled, (!enabled).then_some("user")],
        )
        .map_err(sql)?;
        Ok(format!(
            "{} {name}.",
            if enabled { "Enabled" } else { "Disabled" }
        ))
    }

    /// Saves the settings. A running extension restarts with them, which
    /// cancels its timers.
    pub fn configure(&self, id: &str, values: Map<String, Value>) -> Result<String, String> {
        let _change = lock(&self.0.changes);
        let conn = self.conn()?;
        let mut row = existing(&conn, id)?;
        let (manifest, _) = self.read_installed(&row.install_path)?;
        manifest.resolve_settings(&values)?;
        let json = serde_json::to_string(&values).map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE installed_extension SET settings = ?2,
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
            params![id, json],
        )
        .map_err(sql)?;
        row.settings = values;
        if row.enabled {
            self.load(&conn, &row)?;
        }
        Ok(format!("Saved settings for {}.", row.name))
    }

    /// Removes the extension with its files, grants and stored data.
    pub fn uninstall(&self, id: &str) -> Result<String, String> {
        let _change = lock(&self.0.changes);
        let conn = self.conn()?;
        let row = existing(&conn, id)?;
        let _ = self.0.runtime.disabling(id);
        self.0.runtime.unload(id);
        conn.execute("DELETE FROM installed_extension WHERE id = ?1", [id])
            .map_err(sql)?;
        lock(&self.0.problems).remove(id);
        // The identifier comes from the validated manifest of an installed row.
        let folder = self.0.root.join("extensions").join(&row.id);
        if let Err(error) = fs::remove_dir_all(folder) {
            eprintln!("files of extension {id} were not removed: {error}");
        }
        if let Err(error) = self.0.runtime.remove_data(&row.id) {
            eprintln!("data of extension {id} was not removed: {error:?}");
        }
        Ok(format!("Uninstalled {}.", row.name))
    }

    pub fn list(&self) -> Result<Vec<Installed>, String> {
        let conn = self.conn()?;
        let problems = lock(&self.0.problems).clone();
        rows(&conn)?
            .into_iter()
            .map(|row| {
                let manifest = self.read_installed(&row.install_path).map(|(m, _)| m);
                let granted = grants(&conn, &row.id)?;
                let problem = problems.get(&row.id).cloned();
                Ok(Installed::new(row, manifest, &granted, problem))
            })
            .collect()
    }

    /// The home tiles of the running widgets, for the active profile.
    pub fn widgets(&self) -> Result<Vec<Widget>, String> {
        let conn = self.conn()?;
        let mut widgets = Vec::new();
        for row in rows(&conn)?.into_iter().filter(|row| row.enabled) {
            if !grants(&conn, &row.id)?.contains(&Permission::HomeWidget) {
                continue;
            }
            let outcome = self.0.runtime.widget_render(&row.id);
            widgets.push(self.widget(row.id, row.name, outcome)?);
        }
        Ok(widgets)
    }

    pub fn widget_action(&self, id: &str, action: &str) -> Result<Widget, String> {
        let name = existing(&self.conn()?, id)?.name;
        let outcome = self.0.runtime.widget_action(id, action);
        self.widget(id.into(), name, outcome)
    }

    fn widget(
        &self,
        id: String,
        name: String,
        outcome: Result<media_core::extensions::Tile, CallError>,
    ) -> Result<Widget, String> {
        let stopped = self.account(&id)?;
        let (tile, error) = match outcome {
            Ok(tile) => (Some(tile), None),
            Err(error) => (
                None,
                Some(stopped.unwrap_or_else(|| explain(&name, &error))),
            ),
        };
        if let Some(TileBody::Image { url, .. }) = tile.as_ref().map(|t| &t.body) {
            self.shown(&id, url);
        }
        Ok(Widget {
            id,
            name,
            tile,
            error,
        })
    }

    /// The running content sources.
    pub fn sources(&self) -> Result<Vec<Source>, String> {
        let conn = self.conn()?;
        Ok(rows(&conn)?
            .into_iter()
            .filter(|row| row.enabled)
            .filter_map(|row| {
                let (manifest, _) = self.read_installed(&row.install_path).ok()?;
                (manifest.kind == Kind::ContentSource).then_some(Source {
                    id: row.id,
                    name: row.name,
                })
            })
            .collect())
    }

    /// The items of a content source that the active profile may see.
    pub fn source_list(
        &self,
        id: &str,
        query: Option<&str>,
        cursor: Option<&str>,
    ) -> Result<SourcePage, String> {
        let name = existing(&self.conn()?, id)?.name;
        let outcome = self.0.runtime.source_list(id, query, cursor);
        let stopped = self.account(id)?;
        let page = outcome.map_err(|error| stopped.unwrap_or_else(|| explain(&name, &error)))?;
        for url in page
            .items
            .iter()
            .filter_map(|item| item.artwork_url.as_ref())
        {
            self.shown(id, url);
        }
        Ok(page)
    }

    /// The media of an item, checked for the active profile.
    pub fn source_resolve(&self, id: &str, item: &str) -> Result<MediaLink, String> {
        let name = existing(&self.conn()?, id)?.name;
        let outcome = self.0.runtime.source_resolve(id, item);
        let stopped = self.account(id)?;
        outcome.map_err(|error| stopped.unwrap_or_else(|| explain(&name, &error)))
    }

    /// Downloads the picture of a tile, under the extension's grants.
    /// Only the picture of something already listed to the active profile, so
    /// that parental control covers pictures too.
    pub fn artwork(&self, id: &str, url: &str) -> Result<Vec<u8>, String> {
        let name = existing(&self.conn()?, id)?.name;
        let profile = self.0.library.active_profile().unwrap_or(0);
        if !lock(&self.0.pictures).contains(&(profile, id.to_owned(), url.to_owned())) {
            return Err(format!("{name} did not show that picture."));
        }
        self.0
            .runtime
            .fetch_artwork(id, url)
            .map_err(|error| explain(&name, &error))
    }

    /// Remembers a picture handed to the interface for the active profile.
    fn shown(&self, id: &str, url: &str) {
        let profile = self.0.library.active_profile().unwrap_or(0);
        lock(&self.0.pictures).insert((profile, id.to_owned(), url.to_owned()));
    }

    /// Persists the failure count, and records that the host stopped an
    /// extension, returning the sentence to tell the viewer.
    fn account(&self, id: &str) -> Result<Option<String>, String> {
        let Some(failures) = self.0.runtime.consecutive_failures(id) else {
            return Ok(None);
        };
        let conn = self.conn()?;
        conn.execute(
            "UPDATE installed_extension SET consecutive_failures = ?2
             WHERE id = ?1 AND consecutive_failures != ?2",
            params![id, failures],
        )
        .map_err(sql)?;
        if failures < Limits::default().failures {
            return Ok(None);
        }
        self.0.runtime.unload(id);
        conn.execute(
            "UPDATE installed_extension SET is_enabled = 0, disabled_reason = 'failures'
             WHERE id = ?1",
            [id],
        )
        .map_err(sql)?;
        Ok(find(&conn, id)?.map(|row| stopped(&row.name)))
    }

    /// Call when `profile` stops being the active one.
    pub fn profile_left(&self, profile: i64) {
        self.0.runtime.profile_left(profile);
    }

    /// Fires due timers and delivers playback events. Call it twice a second.
    pub fn tick(&self) -> Tick {
        let mut touched = HashSet::new();
        let fired = self.0.runtime.fire_due_timers();
        let widgets_changed = !fired.is_empty();
        for (id, result) in fired {
            if let Err(error) = result {
                eprintln!("extension {id}: {error}");
            }
            touched.insert(id);
        }
        let now = self.0.player.current();
        let before = std::mem::replace(&mut *lock(&self.0.last_playback), now.clone());
        for (profile, event) in events::between(before.as_ref(), now.as_ref()) {
            for (id, error) in self.0.runtime.playback_event(profile, &event) {
                eprintln!("extension {id}: {error}");
                touched.insert(id);
            }
        }
        let stopped = touched
            .iter()
            .filter_map(|id| self.account(id).ok().flatten())
            .collect();
        Tick {
            widgets_changed,
            stopped,
        }
    }
}

fn read_file(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let unreadable = |_| "The file could not be read.".to_owned();
    // Refuses devices and pipes, which would never end.
    if !fs::metadata(path).map_err(unreadable)?.is_file() {
        return Err("The file could not be read.".into());
    }
    let file = fs::File::open(path).map_err(unreadable)?;
    package::read_limited(file, limit).map_err(rejected)
}

/// The installed version, if the package may replace it.
fn check_version(conn: &Connection, package: &Package) -> Result<Option<Row>, String> {
    let Some(row) = find(conn, &package.manifest.id)? else {
        return Ok(None);
    };
    let parse = |version: &str| semver::Version::parse(version).map_err(|_| INVALID.to_owned());
    let (name, version) = (&row.name, &row.version);
    match parse(&package.manifest.version)?.cmp_precedence(&parse(version)?) {
        std::cmp::Ordering::Greater => Ok(Some(row)),
        std::cmp::Ordering::Equal if package.sha256 == row.sha256 => {
            Err(format!("{name} {version} is already installed."))
        }
        std::cmp::Ordering::Equal => Err(format!(
            "A different package of {name} {version} is already installed."
        )),
        std::cmp::Ordering::Less => Err(format!(
            "{name} {version} is installed, and an older version cannot replace it."
        )),
    }
}

fn record_installation(
    conn: &mut Connection,
    package: &Package,
    install_path: &str,
    enabled: bool,
    settings: &Map<String, Value>,
    admin: i64,
) -> Result<(), String> {
    let manifest = &package.manifest;
    let settings = serde_json::to_string(settings).map_err(|e| e.to_string())?;
    let tx = conn.transaction().map_err(sql)?;
    tx.execute(
        "INSERT INTO installed_extension (id, name, version, package_sha256, install_path,
         is_enabled, settings, installed_by_profile_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT (id) DO UPDATE SET name = excluded.name, version = excluded.version,
         package_sha256 = excluded.package_sha256, install_path = excluded.install_path,
         settings = excluded.settings, consecutive_failures = 0,
         updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')",
        params![
            manifest.id,
            manifest.name,
            manifest.version,
            package.sha256,
            install_path,
            enabled,
            settings,
            admin
        ],
    )
    .map_err(sql)?;
    tx.execute(
        "DELETE FROM extension_permission WHERE extension_id = ?1",
        [&manifest.id],
    )
    .map_err(sql)?;
    for permission in &manifest.permissions {
        let (permission, scope) = match permission {
            Permission::Network(domain) => ("network".to_owned(), domain.clone()),
            other => (other.to_string(), String::new()),
        };
        tx.execute(
            "INSERT OR IGNORE INTO extension_permission
             (extension_id, permission, scope, granted_by_profile_id) VALUES (?1, ?2, ?3, ?4)",
            params![manifest.id, permission, scope, admin],
        )
        .map_err(sql)?;
    }
    tx.commit().map_err(sql)
}

/// Creates the managed [`Extensions`] and starts its clock.
pub fn init(app: &AppHandle) -> Result<(), String> {
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let library = Library::clone(&app.state::<Library>());
    let extensions = Extensions::new(library, root, Arc::new(AppPlayer(app.clone())))?;
    app.manage(extensions.clone());
    let handle = app.clone();
    thread::Builder::new()
        .name("extension-events".into())
        .spawn(move || {
            if let Err(error) = extensions.load_installed() {
                eprintln!("extensions could not be loaded: {error}");
            }
            loop {
                thread::sleep(TICK);
                let tick = extensions.tick();
                for sentence in tick.stopped {
                    let _ = handle.emit(CHANGED_EVENT, sentence);
                }
                if tick.widgets_changed {
                    let _ = handle.emit(WIDGETS_EVENT, ());
                }
            }
        })
        .map(drop)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests;
