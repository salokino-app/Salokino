//! Navigation, playback commands and the live state (api-reference.md). The
//! routes validate and authorize; [`Tv`] is what they act on.

use std::{
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::{get, post, put},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    catalog,
    error::{ApiError, Body, json_body},
    server::Api,
    share::{self, Shared},
};
use crate::{
    auth::Client,
    library::Library,
    player::{
        music,
        queue::{EditError, Entry, MediaKind},
        tracks::{TrackKind, TrackStatus, Tracks, resolve},
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Transport {
    Idle,
    Playing,
    Paused,
}

/// The current media, without any path or URL.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Media {
    /// `library`, `link` or `upload`.
    pub origin: &'static str,
    pub media_kind: Option<&'static str>,
    pub media_id: Option<String>,
    pub title: String,
}

/// What is loaded, as the TV knows it, for the parental check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Loaded {
    Video(String),
    Queued(MediaKind, i64),
    /// Sent by a phone: nobody rated it.
    Shared,
}

impl Loaded {
    fn allowed(&self, library: &Library, profile: i64) -> bool {
        match self {
            Self::Video(path) => library.allows_video(profile, path),
            Self::Queued(kind, id) => music::allowed(library, profile, *kind, *id),
            Self::Shared => library.allows_unrated(profile),
        }
    }
}

/// What the player is doing right now.
#[derive(Clone, Debug, PartialEq)]
pub struct Playback {
    pub state: Transport,
    pub volume: u8,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    pub seekable: bool,
    /// Kept on the TV.
    pub loaded: Option<Loaded>,
    pub media: Option<Media>,
    pub tracks: Tracks,
}

impl Playback {
    pub fn idle(volume: u8) -> Self {
        Self {
            state: Transport::Idle,
            volume,
            position_ms: 0,
            duration_ms: None,
            seekable: false,
            loaded: None,
            media: None,
            tracks: Tracks::empty(TrackStatus::Idle),
        }
    }
}

/// A key of the phone remote, as `POST /navigation` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Back,
}

/// The TV as the remote control sees it. The calls block.
pub trait Tv: Send + Sync {
    fn playback(&self) -> Result<Playback, String>;
    fn set_paused(&self, paused: bool) -> Result<(), String>;
    /// Returns the position the player reached.
    fn seek(&self, position_ms: u64) -> Result<u64, String>;
    fn set_volume(&self, volume: u8) -> Result<(), String>;
    fn set_audio_track(&self, id: i64) -> Result<(), String>;
    fn set_subtitle_track(&self, id: Option<i64>) -> Result<(), String>;
    /// The upcoming entries of the queue.
    fn queue(&self) -> Vec<Entry>;
    /// Unloads the current item, saving its progress; the queue stays.
    fn stop(&self) -> Result<(), String>;
    /// Plays the first queue entry; `false` when there is none to play.
    fn start_queue(&self) -> Result<bool, String>;
    /// Adds an entry at the end of the queue.
    fn queue_append(&self, kind: MediaKind, id: i64) -> Result<Result<Entry, EditError>, String>;
    fn queue_move(&self, entry_id: &str, position: usize) -> Result<Result<(), EditError>, String>;
    fn queue_remove(&self, entry_id: &str) -> Result<Result<(), EditError>, String>;
    /// Plays an item now; the upcoming entries stay.
    fn play_now(&self, kind: MediaKind, id: i64) -> Result<(), String>;
    /// Plays something a phone sent; the upcoming entries stay.
    fn play_shared(&self, shared: Shared) -> Result<(), String>;
    /// Delivers a key to the focused screen; `false` when it does not answer.
    fn press(&self, key: Key) -> bool;
}

/// Everything a phone shows, as last published.
#[derive(Clone, PartialEq)]
struct Snapshot {
    profile: Option<i64>,
    playback: Playback,
    entries: Vec<Entry>,
    /// Counts the changes of titles and lists.
    library: u64,
    sources: Vec<(i64, &'static str)>,
}

fn source_json((id, status): &(i64, &str)) -> Value {
    json!({"source_id": id.to_string(), "status": status})
}

impl Snapshot {
    /// Hides what the active profile may not see.
    fn filtered(mut self, library: &Library) -> Self {
        let allowed = match (self.profile, &self.playback.loaded) {
            (_, None) => true,
            (Some(profile), Some(loaded)) => loaded.allowed(library, profile),
            (None, Some(_)) => false,
        };
        if !allowed {
            self.playback.media = None;
            self.playback.tracks = Tracks::empty(TrackStatus::Idle);
        }
        self.entries = match self.profile {
            Some(profile) => music::visible(library, profile, self.entries),
            None => Vec::new(),
        };
        self
    }

    fn profile_data(&self) -> Value {
        self.profile.map(|id| id.to_string()).into()
    }

    fn state_data(&self) -> Value {
        json!({"state": self.playback.state, "volume": self.playback.volume})
    }

    fn progress_data(&self) -> Value {
        json!({"position_ms": self.playback.position_ms, "duration_ms": self.playback.duration_ms})
    }
}

/// Publishes what changed since the last look at the TV.
#[derive(Default)]
pub struct Publisher(Mutex<Published>);

#[derive(Default)]
struct Published {
    snapshot: Option<Snapshot>,
    progress_at: Option<Instant>,
}

/// Reads the TV, publishes the differences and returns the state with the
/// revision that includes it.
fn refresh(api: &Api) -> Result<(Value, u64), String> {
    let mut published = api
        .publisher
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let next = Snapshot {
        profile: api.library.active_profile(),
        playback: api.tv.playback()?,
        entries: api.tv.queue(),
        library: api.library.revision(),
        sources: api.library.source_status(),
    }
    .filtered(&api.library);
    if let Some(old) = &published.snapshot {
        let media_changed = old.playback.media != next.playback.media;
        // First, so phones drop the outgoing profile's views.
        if old.profile != next.profile {
            api.hub.publish(
                "profile.changed",
                json!({"active_profile_id": next.profile_data()}),
            );
        }
        let mut tracks_changed = old.playback.tracks != next.playback.tracks;
        if media_changed {
            api.hub
                .publish("media.changed", json!({"media": next.playback.media}));
            // A new item goes through loading before its lists are offered.
            if next.playback.tracks.status != TrackStatus::Idle {
                api.hub.publish(
                    "playback.tracks",
                    json!(Tracks::empty(TrackStatus::Loading)),
                );
                tracks_changed = next.playback.tracks.status != TrackStatus::Loading;
            }
        }
        if tracks_changed {
            api.hub
                .publish("playback.tracks", json!(next.playback.tracks));
        }
        if old.entries != next.entries {
            api.hub
                .publish("queue.changed", json!({"entries": next.entries}));
        }
        if old.library != next.library {
            api.hub.publish("library.changed", json!({}));
        }
        for source in &next.sources {
            if !old.sources.contains(source) {
                api.hub.publish("source.status", source_json(source));
            }
        }
        if old.state_data() != next.state_data() {
            api.hub.publish("playback.state", next.state_data());
        }
    }
    let due = match &published.snapshot {
        None => false,
        Some(old) => {
            let moved = old.progress_data() != next.progress_data();
            // About once a second while playing, at once otherwise.
            let at_once = old.playback.media != next.playback.media
                || next.playback.state != Transport::Playing;
            let waited = published
                .progress_at
                .is_none_or(|at| at.elapsed() >= Duration::from_secs(1));
            moved && (at_once || waited)
        }
    };
    if due {
        api.hub.publish("playback.progress", next.progress_data());
        published.progress_at = Some(Instant::now());
    }
    let revision = api.hub.revision();
    let state = json!({
        "revision": revision,
        "active_profile_id": next.profile_data(),
        "playback": next.state_data(),
        "progress": next.progress_data(),
        "media": next.playback.media,
        "tracks": next.playback.tracks,
        "entries": next.entries,
        "sources": next.sources.iter().map(source_json).collect::<Vec<_>>(),
    });
    let mut stored = next;
    // A held back position is published at the next look.
    if let Some(old) = &published.snapshot
        && !due
    {
        stored.playback.position_ms = old.playback.position_ms;
        stored.playback.duration_ms = old.playback.duration_ms;
    }
    published.snapshot = Some(stored);
    Ok((state, revision))
}

/// Looks at the TV while phones are listening.
pub async fn watch(api: Api, every: Duration) {
    let mut tick = tokio::time::interval(every);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut profile = api.library.profile.subscribe();
    loop {
        tokio::select! {
            _ = tick.tick() => {}
            changed = profile.changed() => if changed.is_err() { return },
        }
        if api.hub.listeners() == 0 {
            continue;
        }
        let api = api.clone();
        let looked = tokio::task::spawn_blocking(move || refresh(&api).map(|_| ())).await;
        if let Ok(Err(error)) = looked {
            eprintln!("remote state: {error}");
        }
    }
}

/// Runs a command off the async threads.
pub(super) async fn blocking<T: Send + 'static>(
    api: &Api,
    work: impl FnOnce(Api) -> Result<T, ApiError> + Send + 'static,
) -> Result<T, ApiError> {
    let api = api.clone();
    tokio::task::spawn_blocking(move || work(api))
        .await
        .map_err(ApiError::internal)?
}

fn invalid_state(message: &'static str) -> ApiError {
    ApiError::new(StatusCode::CONFLICT, "invalid_state", message)
}

pub(super) fn restricted(message: &'static str) -> ApiError {
    ApiError::new(StatusCode::FORBIDDEN, "profile_restricted", message)
}

pub(super) fn selected_profile(api: &Api) -> Result<i64, ApiError> {
    api.library
        .active_profile()
        .ok_or_else(|| restricted("Choose a profile on the TV first."))
}

/// The playback a command may act on: a profile is selected, and it may see
/// what is loaded.
fn permitted(api: &Api) -> Result<Playback, ApiError> {
    let profile = selected_profile(api)?;
    let playback = api.tv.playback().map_err(ApiError::internal)?;
    if playback
        .loaded
        .as_ref()
        .is_some_and(|loaded| !loaded.allowed(&api.library, profile))
    {
        return Err(restricted("Playback is restricted for the active profile."));
    }
    Ok(playback)
}

/// Publishes the effect of a command without waiting for the next look.
pub(super) fn published(api: &Api) {
    if let Err(error) = refresh(api) {
        eprintln!("remote state: {error}");
    }
}

#[derive(Deserialize)]
struct Navigation {
    key: Key,
}

async fn navigation(
    State(api): State<Api>,
    headers: HeaderMap,
    body: Body,
) -> Result<StatusCode, ApiError> {
    let Navigation { key } = json_body(&headers, body)?;
    blocking(&api, move |api| {
        // The admin area was unlocked with a PIN by someone at the TV: a
        // phone must not act in it.
        if api.auth.signed_in(Client::Tv) {
            return Err(restricted(
                "The admin settings are open. Finish on the TV first.",
            ));
        }
        if !api.tv.press(key) {
            return Err(invalid_state("The TV screen is not ready."));
        }
        published(&api);
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

async fn set_paused(api: Api, paused: bool) -> Result<Json<Value>, ApiError> {
    blocking(&api, move |api| {
        if permitted(&api)?.state != Transport::Idle {
            api.tv.set_paused(paused).map_err(ApiError::internal)?;
        } else if paused || !api.tv.start_queue().map_err(ApiError::internal)? {
            return Err(invalid_state("Nothing is loaded."));
        }
        published(&api);
        let state = if paused {
            Transport::Paused
        } else {
            Transport::Playing
        };
        Ok(Json(json!({"state": state})))
    })
    .await
}

/// Stopping needs no right on the item: it only ends what is playing.
async fn stop(State(api): State<Api>) -> Result<Json<Value>, ApiError> {
    blocking(&api, |api| {
        selected_profile(&api)?;
        if api.tv.playback().map_err(ApiError::internal)?.state != Transport::Idle {
            api.tv.stop().map_err(ApiError::internal)?;
            published(&api);
        }
        Ok(Json(json!({"state": Transport::Idle})))
    })
    .await
}

#[derive(Deserialize)]
struct Position {
    position_ms: u64,
}

async fn position(
    State(api): State<Api>,
    headers: HeaderMap,
    body: Body,
) -> Result<Json<Value>, ApiError> {
    let Position { position_ms } = json_body(&headers, body)?;
    blocking(&api, move |api| {
        let playback = permitted(&api)?;
        if playback.state == Transport::Idle || !playback.seekable {
            return Err(invalid_state("Load media before seeking."));
        }
        if playback.duration_ms.is_some_and(|end| position_ms > end) {
            return Err(ApiError::invalid_argument("The position is past the end."));
        }
        let reached = api.tv.seek(position_ms).map_err(ApiError::internal)?;
        published(&api);
        Ok(Json(json!({"position_ms": reached})))
    })
    .await
}

#[derive(Deserialize)]
struct Volume {
    volume: u8,
}

async fn volume(
    State(api): State<Api>,
    headers: HeaderMap,
    body: Body,
) -> Result<Json<Value>, ApiError> {
    let Volume { volume } = json_body(&headers, body)?;
    if volume > 100 {
        return Err(ApiError::invalid_argument("The volume goes from 0 to 100."));
    }
    blocking(&api, move |api| {
        api.tv.set_volume(volume).map_err(ApiError::internal)?;
        published(&api);
        Ok(Json(json!({"volume": volume})))
    })
    .await
}

async fn tracks(State(api): State<Api>) -> Result<Json<Tracks>, ApiError> {
    blocking(&api, |api| {
        let playback = permitted(&api)?;
        if playback.tracks.status == TrackStatus::Idle {
            return Err(invalid_state("Nothing is loaded."));
        }
        Ok(Json(playback.tracks))
    })
    .await
}

#[derive(Deserialize)]
struct AudioTrack {
    track_id: String,
}

#[derive(Deserialize)]
struct SubtitleTrack {
    // Present even to disable: `null` is a choice, a missing field a mistake.
    #[serde(deserialize_with = "Option::deserialize")]
    track_id: Option<String>,
}

async fn select_track(
    api: Api,
    kind: TrackKind,
    track_id: Option<String>,
) -> Result<Json<Value>, ApiError> {
    blocking(&api, move |api| {
        let tracks = permitted(&api)?.tracks;
        if tracks.status != TrackStatus::Ready {
            return Err(invalid_state("The tracks are not ready."));
        }
        let list = match kind {
            TrackKind::Audio => &tracks.audio_tracks,
            TrackKind::Subtitle => &tracks.subtitle_tracks,
        };
        let id = track_id
            .as_deref()
            .map(|id| resolve(list, kind, id).map_err(|_| ApiError::not_found()))
            .transpose()?;
        match (kind, id) {
            (TrackKind::Audio, Some(id)) => api.tv.set_audio_track(id),
            (TrackKind::Audio, None) => return Err(ApiError::not_found()),
            (TrackKind::Subtitle, id) => api.tv.set_subtitle_track(id),
        }
        .map_err(ApiError::internal)?;
        published(&api);
        Ok(Json(json!({"track_id": track_id})))
    })
    .await
}

async fn state(State(api): State<Api>) -> Result<Json<Value>, ApiError> {
    blocking(&api, |api| {
        refresh(&api)
            .map(|(state, _)| Json(state))
            .map_err(ApiError::internal)
    })
    .await
}

pub fn routes() -> Router<Api> {
    Router::new()
        .route("/navigation", post(navigation))
        .route(
            "/playback/play",
            post(async |State(api): State<Api>| set_paused(api, false).await),
        )
        .route(
            "/playback/pause",
            post(async |State(api): State<Api>| set_paused(api, true).await),
        )
        .route("/playback/stop", post(stop))
        .route("/playback/position", put(position))
        .route("/volume", put(volume))
        .route("/playback/tracks", get(tracks))
        .route(
            "/playback/audio-track",
            put(
                async |State(api): State<Api>, headers: HeaderMap, body: Body| {
                    let request: AudioTrack = json_body(&headers, body)?;
                    select_track(api, TrackKind::Audio, Some(request.track_id)).await
                },
            ),
        )
        .route(
            "/playback/subtitle-track",
            put(
                async |State(api): State<Api>, headers: HeaderMap, body: Body| {
                    let request: SubtitleTrack = json_body(&headers, body)?;
                    select_track(api, TrackKind::Subtitle, request.track_id).await
                },
            ),
        )
        .route("/state", get(state))
        .merge(catalog::routes())
        .merge(share::routes())
}

/// The publisher shared by the watcher and the routes.
pub type SharedPublisher = Arc<Publisher>;
