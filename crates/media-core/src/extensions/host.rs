//! Host calls. Every permission and acting-profile check of a guest is here.
use super::{
    ErrorCode, HostError, LibraryItem, Loaded, Permission, PlaybackState, Shared, lock, messages,
};
use serde_json::{Value, json};
use std::{sync::Arc, time::Instant};

/// The application's view of profiles. The active profile is the acting user of
/// interactive calls.
pub trait Profiles: Send + Sync {
    fn active(&self) -> i64;
    /// Parental control. `None` means unrated.
    fn allows_age(&self, profile: i64, age_rating: Option<u8>) -> bool;
    /// The same for music, by its explicit flag. Refuses unless implemented.
    fn allows_audio(&self, _profile: i64, _explicit: bool) -> bool {
        false
    }
}

pub trait Library: Send + Sync {
    /// Only entries that `profile` may see.
    fn list(
        &self,
        profile: i64,
        query: Option<&str>,
        offset: u64,
        limit: u32,
    ) -> Result<Vec<LibraryItem>, HostError>;
}

/// Implementations only reveal and control playback owned by `profile`: another
/// profile's playback is `idle`, and commands on it fail with `no-session`.
pub trait Playback: Send + Sync {
    fn state(&self, profile: i64) -> PlaybackState;
    /// With `session`, acts only if that session is still playing.
    fn pause(&self, profile: i64, session: Option<&str>) -> Result<(), HostError>;
    fn resume(&self, profile: i64, session: Option<&str>) -> Result<(), HostError>;
    fn stop(&self, profile: i64, session: Option<&str>) -> Result<(), HostError>;
}

/// Time source of extension timers.
pub trait Clock: Send + Sync {
    fn now(&self) -> Instant;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

pub struct Application {
    pub profiles: Arc<dyn Profiles>,
    pub library: Arc<dyn Library>,
    pub playback: Arc<dyn Playback>,
    pub clock: Arc<dyn Clock>,
}

/// What one guest call is allowed to reach.
pub(super) struct Context {
    shared: Arc<Shared>,
    extension: Arc<Loaded>,
    profile: i64,
    http_requests: u32,
}

impl Context {
    pub fn new(shared: Arc<Shared>, extension: Arc<Loaded>, profile: i64) -> Self {
        Self {
            shared,
            extension,
            profile,
            http_requests: 0,
        }
    }

    pub fn handle(&mut self, request: &[u8], deadline: Instant) -> Value {
        match self.dispatch(request, deadline) {
            Ok(result) => json!({"ok": result}),
            Err(error) => json!({"error": error}),
        }
    }

    fn require(&self, any: &[Permission]) -> Result<(), HostError> {
        if any.iter().any(|p| self.extension.granted.contains(p)) {
            Ok(())
        } else {
            Err(HostError::denied(format!("missing permission {}", any[0])))
        }
    }

    fn dispatch(&mut self, request: &[u8], deadline: Instant) -> Result<Value, HostError> {
        let request: Value = serde_json::from_slice(request)
            .map_err(|_| HostError::new(ErrorCode::InvalidRequest, "not JSON"))?;
        let op = request["op"].as_str().unwrap_or_default();
        if !messages::has_host_op(op) {
            return Err(HostError::new(ErrorCode::Unsupported, "unknown operation"));
        }
        if !messages::is_valid("hostRequest", &request) {
            return Err(HostError::new(
                ErrorCode::InvalidRequest,
                format!("invalid parameters for {op}"),
            ));
        }
        let params = &request["params"];
        // The schema has checked presence and types.
        let text = |key: &str| params[key].as_str().unwrap_or_default();
        let session = params["session"].as_str();
        let shared = self.shared.clone();
        let application = &shared.application;
        let id = self.extension.manifest.id.as_str();
        let profile = self.profile;
        Ok(match op {
            "http.get" => {
                self.http_requests += 1;
                if self.http_requests > shared.limits.http_requests {
                    return Err(HostError::new(
                        ErrorCode::LimitExceeded,
                        "too many requests in one call",
                    ));
                }
                // Leaves the guest time to report a slow provider.
                let deadline = deadline
                    .checked_sub(shared.limits.call_time / 10)
                    .unwrap_or(deadline);
                let response = shared.network.get(
                    &self.extension.granted,
                    text("url"),
                    deadline,
                    shared.limits.message_bytes,
                )?;
                let body = String::from_utf8(response.body).map_err(|_| {
                    HostError::new(ErrorCode::Unavailable, "the response is not text")
                })?;
                json!({
                    "status": response.status,
                    "url": response.url,
                    "content_type": response.content_type,
                    "body": body,
                })
            }
            "storage.get" => {
                self.require(&[Permission::Storage])?;
                json!({"value": shared.storage.get(id, profile, text("key"))?})
            }
            "storage.set" => {
                self.require(&[Permission::Storage])?;
                shared.storage.set(
                    id,
                    profile,
                    text("key"),
                    Some(text("value")),
                    shared.limits.storage_bytes,
                )?;
                Value::Null
            }
            "storage.remove" => {
                self.require(&[Permission::Storage])?;
                shared
                    .storage
                    .set(id, profile, text("key"), None, shared.limits.storage_bytes)?;
                Value::Null
            }
            "settings.get" => Value::Object(self.extension.settings.clone()),
            "library.list" => {
                self.require(&[Permission::LibraryRead])?;
                let limit = params["limit"].as_u64().unwrap_or(50) as u32;
                let mut items = application.library.list(
                    profile,
                    params["query"].as_str(),
                    params["offset"].as_u64().unwrap_or(0),
                    limit,
                )?;
                items.retain(|item| match item.explicit {
                    Some(explicit) => application.profiles.allows_audio(profile, explicit),
                    None => application.profiles.allows_age(profile, item.age_rating),
                });
                items.truncate(limit as usize);
                json!({"items": items})
            }
            "playback.state" => {
                self.require(&[Permission::PlaybackControl, Permission::PlaybackEvents])?;
                let mut state = application.playback.state(profile);
                if !self.extension.granted.contains(&Permission::PlaybackEvents) {
                    state.title = None;
                }
                serde_json::to_value(state)
                    .map_err(|e| HostError::new(ErrorCode::Unavailable, e.to_string()))?
            }
            "playback.pause" | "playback.resume" | "playback.stop" => {
                self.require(&[Permission::PlaybackControl])?;
                let playback = &application.playback;
                match op {
                    "playback.pause" => playback.pause(profile, session),
                    "playback.resume" => playback.resume(profile, session),
                    _ => playback.stop(profile, session),
                }?;
                Value::Null
            }
            "timer.set" => {
                let key = (id.to_owned(), profile, text("id").to_owned());
                let delay = params["delay_ms"].as_u64().unwrap_or_default();
                let at = application.clock.now() + std::time::Duration::from_millis(delay);
                let mut timers = lock(&shared.timers);
                // Checked under the lock: an unload must not leave a timer behind.
                if self
                    .extension
                    .cancelled
                    .load(std::sync::atomic::Ordering::SeqCst)
                {
                    return Err(HostError::denied("the extension is stopping"));
                }
                let count = timers
                    .keys()
                    .filter(|(e, p, _)| e == id && *p == profile)
                    .count();
                if count >= shared.limits.timers && !timers.contains_key(&key) {
                    return Err(HostError::new(ErrorCode::LimitExceeded, "too many timers"));
                }
                timers.insert(key, at);
                Value::Null
            }
            "timer.cancel" => {
                lock(&shared.timers).remove(&(id.to_owned(), profile, text("id").to_owned()));
                Value::Null
            }
            "timer.get" => {
                let now = application.clock.now();
                let remaining = lock(&shared.timers)
                    .get(&(id.to_owned(), profile, text("id").to_owned()))
                    .map(|at| at.saturating_duration_since(now).as_millis() as u64);
                json!({"remaining_ms": remaining})
            }
            _ => return Err(HostError::new(ErrorCode::Unsupported, "unknown operation")),
        })
    }
}
