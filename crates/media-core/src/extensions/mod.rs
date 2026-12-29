//! Extension host for ABI version 1 (`docs/architecture/extension-api.md`).
//!
//! Calls block the current thread for up to [`Limits::call_time`]; run them off
//! the UI thread.
mod engine;
mod host;
mod manifest;
mod messages;
mod net;
pub mod package;
mod storage;

pub use host::{Application, Clock, Library, Playback, Profiles, SystemClock};
pub use manifest::{Kind, Manifest, Permission, Setting, SettingKind};
pub use messages::*;

use engine::{Engine, Module};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, AtomicU32, Ordering::SeqCst},
    },
    time::{Duration, Instant},
};

/// The limits of ADR-018.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub call_time: Duration,
    pub memory_bytes: usize,
    pub storage_bytes: usize,
    /// Each message between guest and host, and each HTTP body.
    pub message_bytes: usize,
    pub http_requests: u32,
    pub timers: usize,
    pub failures: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            call_time: Duration::from_secs(5),
            memory_bytes: 64 << 20,
            storage_bytes: 10 << 20,
            message_bytes: 8 << 20,
            http_requests: 16,
            timers: 8,
            failures: 3,
        }
    }
}

/// An installed extension, as recorded by the application.
pub struct Extension {
    pub manifest: Manifest,
    pub module: Vec<u8>,
    /// What an admin accepted. Anything also absent from the manifest is ignored.
    pub granted: HashSet<Permission>,
    /// Configured values; missing keys take the manifest default.
    pub settings: Map<String, Value>,
    pub consecutive_failures: u32,
}

#[derive(Debug, PartialEq)]
pub enum CallError {
    NotLoaded,
    /// Disabled after repeated failures.
    Disabled,
    /// A refusal by the host, or an error response of the guest.
    Error(HostError),
    /// Counts towards disabling. `disabled` is set when this failure reached the limit.
    Failed {
        failure: Failure,
        disabled: bool,
    },
    /// The extension was unloaded or replaced during the call.
    Cancelled,
}

#[derive(Debug, PartialEq)]
pub enum Failure {
    Trap(String),
    Timeout,
    Memory,
    /// The module or its response does not follow the contract.
    Abi(String),
}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotLoaded => f.write_str("the extension is not loaded"),
            Self::Disabled => f.write_str("the extension was disabled after repeated failures"),
            Self::Error(e) => write!(f, "{:?}: {}", e.code, e.message),
            Self::Failed { failure, .. } => write!(f, "the extension failed: {failure:?}"),
            Self::Cancelled => f.write_str("the call was cancelled"),
        }
    }
}

impl std::error::Error for CallError {}

impl From<HostError> for CallError {
    fn from(error: HostError) -> Self {
        Self::Error(error)
    }
}

struct Loaded {
    manifest: Manifest,
    module: Module,
    granted: HashSet<Permission>,
    settings: Map<String, Value>,
    failures: AtomicU32,
    disabled: AtomicBool,
    cancelled: Arc<AtomicBool>,
}

/// Timers are keyed by extension, profile and guest-chosen identifier.
type Timers = HashMap<(String, i64, String), Instant>;

struct Shared {
    application: Application,
    limits: Limits,
    network: net::Network,
    storage: storage::Storage,
    timers: Mutex<Timers>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // Every critical section leaves the data consistent.
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub struct Runtime {
    engine: Engine,
    shared: Arc<Shared>,
    extensions: Mutex<HashMap<String, Arc<Loaded>>>,
}

impl Runtime {
    /// `data_dir` holds extension storage.
    pub fn new(
        data_dir: PathBuf,
        application: Application,
        limits: Limits,
    ) -> Result<Self, String> {
        Ok(Self {
            engine: Engine::new()?,
            shared: Arc::new(Shared {
                application,
                limits,
                network: net::Network::new(),
                storage: storage::Storage::new(data_dir),
                timers: Mutex::default(),
            }),
            extensions: Mutex::default(),
        })
    }

    /// Whether `module` can be loaded by this host.
    pub fn check(&self, module: &[u8]) -> Result<(), String> {
        self.engine.compile(module, &self.shared.limits).map(drop)
    }

    /// Makes an enabled extension callable, replacing any loaded version. On
    /// error the loaded version stays.
    pub fn load(&self, extension: Extension) -> Result<(), String> {
        let settings = extension.manifest.resolve_settings(&extension.settings)?;
        let module = self
            .engine
            .compile(&extension.module, &self.shared.limits)?;
        let mut granted = extension.granted;
        granted.retain(|p| extension.manifest.permissions.contains(p));
        let id = extension.manifest.id.clone();
        let loaded = Arc::new(Loaded {
            manifest: extension.manifest,
            module,
            granted,
            settings,
            disabled: AtomicBool::new(
                extension.consecutive_failures >= self.shared.limits.failures,
            ),
            failures: AtomicU32::new(extension.consecutive_failures),
            cancelled: Arc::default(),
        });
        let previous = lock(&self.extensions).insert(id.clone(), loaded);
        if let Some(previous) = previous {
            self.stop(&id, &previous);
        }
        Ok(())
    }

    /// Cancels running calls and timers. Storage is kept.
    pub fn unload(&self, id: &str) {
        let previous = lock(&self.extensions).remove(id);
        if let Some(previous) = previous {
            self.stop(id, &previous);
        }
    }

    /// Deletes the storage of an uninstalled extension.
    pub fn remove_data(&self, id: &str) -> Result<(), HostError> {
        self.shared.storage.remove_all(id)
    }

    pub fn consecutive_failures(&self, id: &str) -> Option<u32> {
        lock(&self.extensions)
            .get(id)
            .map(|e| e.failures.load(SeqCst))
    }

    fn stop(&self, id: &str, extension: &Loaded) {
        extension.cancelled.store(true, SeqCst);
        lock(&self.shared.timers).retain(|(owner, ..), _| owner != id);
    }

    /// Call when `profile` stops being the active one.
    pub fn profile_left(&self, profile: i64) {
        lock(&self.shared.timers).retain(|(_, owner, _), _| *owner != profile);
    }

    fn get(&self, id: &str) -> Result<Arc<Loaded>, CallError> {
        let extension = lock(&self.extensions)
            .get(id)
            .cloned()
            .ok_or(CallError::NotLoaded)?;
        if extension.disabled.load(SeqCst) {
            return Err(CallError::Disabled);
        }
        Ok(extension)
    }

    fn active(&self) -> i64 {
        self.shared.application.profiles.active()
    }

    /// Runs one guest operation and accounts for its outcome.
    fn call<T: DeserializeOwned>(
        &self,
        extension: &Arc<Loaded>,
        profile: i64,
        op: &str,
        params: Value,
    ) -> Result<T, CallError> {
        let request = json!({"op": op, "params": params});
        if !messages::is_valid("guestRequest", &request) {
            return Err(HostError::new(ErrorCode::InvalidRequest, "invalid arguments").into());
        }
        let outcome = self
            .engine
            .run(&self.shared, extension, profile, &request)
            .and_then(|response| messages::read_response(op, response));
        match outcome {
            Ok(response) => {
                extension.failures.store(0, SeqCst);
                Ok(response?)
            }
            Err(None) => Err(CallError::Cancelled),
            Err(Some(failure)) => {
                let count = extension.failures.fetch_add(1, SeqCst) + 1;
                let disabled = count >= self.shared.limits.failures;
                if disabled {
                    extension.disabled.store(true, SeqCst);
                    self.stop(&extension.manifest.id, extension);
                }
                Err(CallError::Failed { failure, disabled })
            }
        }
    }

    fn require(extension: &Loaded, allowed: bool) -> Result<(), CallError> {
        if allowed {
            Ok(())
        } else {
            Err(HostError::denied(format!(
                "{} may not handle this operation",
                extension.manifest.id
            ))
            .into())
        }
    }

    fn lifecycle(&self, id: &str, op: &str) -> Result<(), CallError> {
        let extension = self.get(id)?;
        match self.call::<()>(&extension, self.active(), op, json!({})) {
            Err(CallError::Error(e)) if e.code == ErrorCode::Unsupported => Ok(()),
            other => other,
        }
    }

    pub fn enabled(&self, id: &str) -> Result<(), CallError> {
        self.lifecycle(id, "lifecycle.enable")
    }

    /// Call before [`Runtime::unload`]; a failure must not stop the change.
    pub fn disabling(&self, id: &str) -> Result<(), CallError> {
        self.lifecycle(id, "lifecycle.disable")
    }

    pub fn source_list(
        &self,
        id: &str,
        query: Option<&str>,
        cursor: Option<&str>,
    ) -> Result<SourcePage, CallError> {
        let extension = self.get(id)?;
        Self::require(&extension, extension.manifest.kind == Kind::ContentSource)?;
        let mut params = Map::new();
        for (key, value) in [("query", query), ("cursor", cursor)] {
            if let Some(value) = value {
                params.insert(key.into(), value.into());
            }
        }
        let profile = self.active();
        let mut page: SourcePage = self.call(&extension, profile, "source.list", params.into())?;
        let profiles = &self.shared.application.profiles;
        page.items
            .retain(|item| profiles.allows_age(profile, item.age_rating));
        Ok(page)
    }

    /// Resolves an item to a media URL whose redirects have been checked.
    pub fn source_resolve(&self, id: &str, item: &str) -> Result<MediaLink, CallError> {
        let extension = self.get(id)?;
        Self::require(&extension, extension.manifest.kind == Kind::ContentSource)?;
        let profile = self.active();
        let mut link: MediaLink =
            self.call(&extension, profile, "source.resolve", json!({"id": item}))?;
        if !self
            .shared
            .application
            .profiles
            .allows_age(profile, link.age_rating)
        {
            return Err(HostError::denied("not allowed for this profile").into());
        }
        link.url = self.shared.network.check_media(
            &extension.granted,
            &link.url,
            Instant::now() + self.shared.limits.call_time,
        )?;
        Ok(link)
    }

    /// Downloads artwork named by an extension, under that extension's grants.
    pub fn fetch_artwork(&self, id: &str, url: &str) -> Result<Vec<u8>, CallError> {
        let extension = self.get(id)?;
        let response = self.shared.network.get(
            &extension.granted,
            url,
            Instant::now() + self.shared.limits.call_time,
            self.shared.limits.message_bytes,
        )?;
        if response.status != 200 {
            return Err(HostError::new(ErrorCode::Unavailable, "artwork not available").into());
        }
        Ok(response.body)
    }

    pub fn metadata_series(
        &self,
        id: &str,
        title: &str,
        year: Option<u16>,
    ) -> Result<Option<Series>, CallError> {
        let extension = self.get(id)?;
        Self::require(
            &extension,
            extension.manifest.kind == Kind::InformationProvider,
        )?;
        let mut params = json!({"title": title});
        if let Some(year) = year {
            params["year"] = year.into();
        }
        self.call(&extension, self.active(), "metadata.series", params)
    }

    fn widget(&self, id: &str, op: &str, params: Value) -> Result<Tile, CallError> {
        let extension = self.get(id)?;
        Self::require(
            &extension,
            extension.granted.contains(&Permission::HomeWidget),
        )?;
        self.call(&extension, self.active(), op, params)
    }

    pub fn widget_render(&self, id: &str) -> Result<Tile, CallError> {
        self.widget(id, "widget.render", json!({}))
    }

    pub fn widget_action(&self, id: &str, action: &str) -> Result<Tile, CallError> {
        self.widget(id, "widget.action", json!({"action": action}))
    }

    /// Delivers one event of `profile`'s playback to every subscribed extension
    /// and returns the calls that did not succeed.
    pub fn playback_event(&self, profile: i64, event: &PlaybackEvent) -> Vec<(String, CallError)> {
        let subscribers: Vec<_> = lock(&self.extensions)
            .values()
            .filter(|e| !e.disabled.load(SeqCst) && e.granted.contains(&Permission::PlaybackEvents))
            .cloned()
            .collect();
        let params = serde_json::to_value(event).unwrap_or_default();
        subscribers
            .iter()
            .filter_map(|extension| {
                self.call::<()>(extension, profile, "playback.event", params.clone())
                    .err()
                    .map(|error| (extension.manifest.id.clone(), error))
            })
            .collect()
    }

    /// Fires the timers that are due. Call it about twice a second.
    pub fn fire_due_timers(&self) -> Vec<(String, Result<(), CallError>)> {
        let now = self.shared.application.clock.now();
        let active = self.active();
        let mut due = Vec::new();
        lock(&self.shared.timers).retain(|(id, profile, timer), at| {
            // A timer never acts for a profile that is no longer selected.
            if *profile != active {
                return false;
            }
            if *at <= now {
                due.push((id.clone(), *profile, timer.clone()));
                return false;
            }
            true
        });
        due.into_iter()
            .map(|(id, profile, timer)| {
                let result = self.get(&id).and_then(|extension| {
                    self.call(&extension, profile, "timer.fired", json!({"id": timer}))
                });
                (id, result)
            })
            .collect()
    }

    /// Sends requests for `host` to a local mock server over plain HTTP. Grants
    /// are still checked against `host`.
    #[cfg(any(test, feature = "test-support"))]
    pub fn route_for_tests(&self, host: &str, address: std::net::SocketAddr) {
        self.shared.network.route(host, address);
    }
}

#[cfg(test)]
mod tests;
