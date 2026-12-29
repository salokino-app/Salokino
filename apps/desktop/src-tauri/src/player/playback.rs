//! Serializes mpv commands, session writes and the up-next decision.
use super::{
    PLAYER_STATE_EVENT, Player, PlayerState, is_playable, may_load, mpv_target, playback_target,
    queue::Queue, request_file,
};
use crate::{
    library::{
        Library,
        watch::{self, Session},
    },
    remote::share::{Origin, Shared},
    smb::Error,
};
use libmpv2::Mpv;
use std::{
    collections::VecDeque,
    path::Path,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Default)]
pub(super) struct Playback {
    session: Option<Session>,
    // StartFile / EndFile can already be queued when a command replaces the file.
    starts: VecDeque<i64>,
    observing: Option<i64>,
    last_save: Option<Instant>,
    offered: bool,
    next: Option<Countdown>,
    end_message: Option<String>,
    pub(super) queue: Queue,
    /// Token of the queue item loaded in mpv; negative, unlike session ids.
    pub(super) queued: Option<i64>,
    /// The video session was started by the queue, which goes on after it.
    queued_video: bool,
    /// What a phone sent, loaded in mpv like a queue item without an entry.
    shared: Option<Shared>,
    last_token: i64,
}
const WEB_PROTOCOLS: &str = "protocol_whitelist=[http,https,tls,tcp,crypto]";

/// The profile's subtitle style, and no offset left from another file.
/// Playback goes on without them if mpv refuses.
fn apply_subtitle_style(lib: &Library, mpv: &Mpv) {
    if let Err(e) = lib
        .subtitle_style(lib.active_profile())
        .and_then(|style| style.apply(mpv))
        .and_then(|()| {
            mpv.set_property("sub-delay", 0.0)
                .map_err(|e| e.to_string())
        })
    {
        eprintln!("subtitle appearance: {e}");
    }
}

struct Countdown {
    path: String,
    deadline: Instant,
    shown: u64,
}

impl Playback {
    pub fn load(
        &mut self,
        app: &AppHandle,
        lib: &Library,
        mpv: &Mpv,
        path: &str,
        from_start: bool,
    ) -> Result<(), String> {
        // A complete copy of one's own plays whatever happened to the original.
        if lib.offline_copy(path).is_none() {
            if !may_load(is_playable(path), || lib.contains_file(path)) {
                return Err(format!("Not in the videos folder or the library: {path}"));
            }
            if let Some(why) = lib.unplayable(app, path) {
                return Err(why);
            }
        }
        lib.ensure_playable(path)?;
        let media = playback_target(lib, path);
        self.start(app, lib, mpv, path, &media, from_start, None)
    }

    /// Plays `media`, kept in progress and history under `key`. The caller has
    /// checked that `media` may be opened. `remote` is the age level of an item
    /// that is not in the library.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        &mut self,
        app: &AppHandle,
        lib: &Library,
        mpv: &Mpv,
        key: &str,
        media: &str,
        from_start: bool,
        remote: Option<Option<u8>>,
    ) -> Result<(), String> {
        self.finish(app, lib, mpv)?;
        // A failure of an earlier attempt says nothing about this one.
        let _ = lib.take_stream_failure();
        // A video replaces the music; the upcoming entries stay.
        if self.queue.current().is_some() {
            self.queue.stop();
            self.release_queue();
            self.publish_queue(app);
        }
        self.open(app, lib, mpv, key, media, from_start, remote)
    }

    /// Opens the video of the current queue entry; the caller has finished
    /// the previous one and checked the profile.
    pub(super) fn open_queued_video(
        &mut self,
        app: &AppHandle,
        lib: &Library,
        mpv: &Mpv,
        path: &str,
    ) -> Result<(), String> {
        if lib.offline_copy(path).is_none()
            && let Some(why) = lib.unplayable(app, path)
        {
            return Err(why);
        }
        let media = playback_target(lib, path);
        self.open(app, lib, mpv, path, &media, false, None)?;
        self.queued_video = true;
        Ok(())
    }

    pub fn playing_queued_video(&self) -> bool {
        self.queued_video && self.video_current()
    }

    #[allow(clippy::too_many_arguments)]
    fn open(
        &mut self,
        app: &AppHandle,
        lib: &Library,
        mpv: &Mpv,
        key: &str,
        media: &str,
        from_start: bool,
        remote: Option<Option<u8>>,
    ) -> Result<(), String> {
        self.release_queue();
        // A playlist at a remote address must not reach other protocols.
        let protocols = if remote.is_some() { WEB_PROTOCOLS } else { "" };
        mpv.set_property("demuxer-lavf-o", protocols)
            .map_err(|e| e.to_string())?;
        let _ = mpv.set_property("vid", "auto");
        // A choice made in the previous video must not carry over.
        let _ = mpv.set_property("aid", "auto");
        let _ = mpv.set_property("sid", "auto");
        let mut session = match remote {
            None => Session::begin(lib, key, from_start)?,
            Some(age_rating) => Session::begin_remote(lib, key, age_rating)?,
        };
        // start is a time in seconds, applied on opening the file, before decoding.
        let start = format!("{:.3}", session.position as f64 / 1000.);
        apply_subtitle_style(lib, mpv);
        if let Err(e) = mpv
            .set_property("start", start.as_str())
            .and_then(|_| request_file(mpv, &app.state::<Player>().2, media))
        {
            session.save(lib, true)?;
            return Err(e.to_string());
        }
        self.starts.push_back(session.id);
        self.session = Some(session);
        self.last_save = Some(Instant::now());
        self.offered = false;
        self.end_message = None;
        self.publish(app, PlayerState::PlayingItem(key.into()));
        mpv.set_property("pause", false).map_err(|e| e.to_string())
    }

    pub(super) fn publish(&self, app: &AppHandle, state: PlayerState) {
        let _ = app.emit(PLAYER_STATE_EVENT, state);
    }

    /// The file of the current playback.
    pub fn path(&self) -> Option<&str> {
        self.session.as_ref().map(|s| s.path.as_str())
    }

    pub fn started(&mut self) {
        self.observing = self.starts.pop_front();
    }
    /// Whether mpv's events are about the video or the queue item in charge.
    pub fn current(&self) -> bool {
        self.video_current() || self.queue_current()
    }
    fn video_current(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(|s| Some(s.id) == self.observing)
    }
    pub fn queue_current(&self) -> bool {
        self.queued.is_some() && self.queued == self.observing
    }
    pub(super) fn has_video(&self) -> bool {
        self.session.is_some()
    }
    pub(super) fn expect_queue_file(&mut self) {
        self.last_token -= 1;
        self.queued = Some(self.last_token);
        self.starts.push_back(self.last_token);
        self.shared = None;
    }
    pub(super) fn release_queue(&mut self) {
        self.queued = None;
        self.shared = None;
    }
    pub(super) fn shared(&self) -> Option<&Shared> {
        self.shared.as_ref()
    }

    /// Replaces the playback with what a phone sent; the upcoming entries
    /// stay. The caller checked the profile and the address.
    pub(super) fn play_shared(
        &mut self,
        app: &AppHandle,
        lib: &Library,
        mpv: &Mpv,
        shared: Shared,
    ) -> Result<(), String> {
        self.finish(app, lib, mpv)?;
        self.queue.stop();
        self.release_queue();
        self.publish_queue(app);
        let video = shared.origin == Origin::Link;
        // A playlist of a link must not reach other protocols, such as files.
        let protocols = if video { WEB_PROTOCOLS } else { "" };
        mpv.set_property("demuxer-lavf-o", protocols)
            .and_then(|_| mpv.set_property("vid", if video { "auto" } else { "no" }))
            .and_then(|_| mpv.set_property("aid", "auto"))
            .and_then(|_| mpv.set_property("sid", "auto"))
            .and_then(|_| mpv.set_property("start", "none"))
            .map_err(|e| e.to_string())?;
        apply_subtitle_style(lib, mpv);
        request_file(mpv, &app.state::<Player>().2, &shared.location).map_err(|e| e.to_string())?;
        self.expect_queue_file();
        self.publish(app, PlayerState::PlayingItem(shared.title.clone()));
        self.shared = Some(shared);
        mpv.set_property("pause", false).map_err(|e| e.to_string())
    }

    /// Unloads what a phone sent: the queue waits for Play.
    pub(super) fn end_shared(
        &mut self,
        app: &AppHandle,
        mpv: &Mpv,
        state: PlayerState,
    ) -> Result<(), String> {
        self.release_queue();
        mpv.command("stop", &[]).map_err(|e| e.to_string())?;
        self.publish(app, state);
        Ok(())
    }

    fn sample(&mut self, mpv: &Mpv) {
        if !self.video_current() {
            return;
        }
        let s = self.session.as_mut().unwrap();
        if let Ok(p) = mpv.get_property::<f64>("time-pos") {
            s.position = (p * 1000.).round() as i64;
            s.sampled = true;
        }
        if let Ok(d) = mpv.get_property::<f64>("duration")
            && d > 0.
        {
            s.duration = Some((d * 1000.).round() as i64);
        }
    }

    fn save(&mut self, app: &AppHandle, lib: &Library, end: bool) -> Result<(), String> {
        if let Some(s) = self.session.as_mut() {
            s.save(lib, end)?;
            self.last_save = Some(Instant::now());
            let _ = app.emit("watch-changed", s.profile);
        }
        Ok(())
    }
    pub fn finish(&mut self, app: &AppHandle, lib: &Library, mpv: &Mpv) -> Result<(), String> {
        self.sample(mpv);
        self.save(app, lib, true)?;
        self.session = None;
        self.next = None;
        self.queued_video = false;
        Ok(())
    }

    pub fn tick(
        &mut self,
        app: &AppHandle,
        lib: &Library,
        mpv: &Mpv,
        force_save: bool,
    ) -> Result<(), String> {
        if self.queue_current() {
            if mpv.get_property::<bool>("eof-reached").unwrap_or(false) {
                // Ignore further ticks until the next file has started.
                self.observing = None;
                if self.shared.is_some() {
                    let finished = PlayerState::Returned("Playback finished.".into());
                    return self.end_shared(app, mpv, finished);
                }
                return self.queue_next(app, lib, mpv, true);
            }
            return Ok(());
        }
        if !self.video_current() {
            return Ok(());
        }
        self.sample(mpv);
        let eof = mpv.get_property::<bool>("eof-reached").unwrap_or(false);
        let paused = mpv.get_property::<bool>("pause").unwrap_or(false);
        if force_save
            || (!paused
                && self
                    .last_save
                    .is_some_and(|t| t.elapsed() >= Duration::from_secs(10)))
        {
            self.save(app, lib, false)?;
        }
        if self.queued_video {
            if eof {
                // Ignore further ticks until the next file has started.
                self.observing = None;
                return self.queue_next(app, lib, mpv, true);
            }
            return Ok(());
        }
        let s = self.session.as_ref().unwrap();
        let near_end = s
            .duration
            .is_some_and(|d| s.position > 0 && d - s.position <= 10_000);
        if !near_end && !eof && self.offered {
            self.offered = false;
            self.end_message = None;
            self.next = None;
            self.publish(app, PlayerState::UpNext(None));
        }
        if !self.offered && (eof || (near_end && !paused)) {
            self.offered = true;
            match watch::autoplay_candidate(lib, s.profile, &s.path) {
                Ok(Some(path)) => {
                    self.next = Some(Countdown {
                        path,
                        deadline: Instant::now() + Duration::from_secs(10),
                        shown: 0,
                    })
                }
                Ok(None) => {}
                Err(reason) => self.end_message = Some(reason),
            }
        }
        if let Some(next) = self.next.as_mut() {
            let seconds = next
                .deadline
                .saturating_duration_since(Instant::now())
                .as_secs_f64()
                .ceil() as u64;
            if seconds == 0 {
                return self.advance(app, lib, mpv);
            }
            if next.shown != seconds {
                next.shown = seconds;
                self.publish(app, self.up_next());
            }
        } else if eof {
            let reason = self
                .end_message
                .take()
                .unwrap_or_else(|| "Playback finished.".into());
            self.return_to_library(app, lib, mpv, reason)?;
        }
        Ok(())
    }
    /// Stops and returns to the library when the file being played can no
    /// longer be read from its share. Tells whether it did.
    pub fn fail(&mut self, app: &AppHandle, lib: &Library, mpv: &Mpv) -> Result<bool, String> {
        if !self.current() {
            return Ok(false);
        }
        let Some((failed, error)) = lib.take_stream_failure() else {
            return Ok(false);
        };
        let queued = self.queued_path(lib);
        let playing = queued
            .as_deref()
            .or(self.session.as_ref().map(|s| s.path.as_str()))
            .map(mpv_target);
        if playing != Some(mpv_target(&failed)) {
            return Ok(false);
        }
        let source = lib.source_of(&failed);
        let message = match (error, &source) {
            (Error::NotFound, Some((id, ..))) => {
                lib.rescan(app, *id);
                error.to_string()
            }
            (_, Some((id, name, _))) => {
                lib.set_source_state(app, *id, error.into());
                format!("Playback of \"{name}\" stopped. {error}")
            }
            (_, None) => error.to_string(),
        };
        if queued.is_some() || self.playing_queued_video() {
            self.stop_queue(app, lib, mpv, &message)?;
        } else {
            self.return_to_library(app, lib, mpv, message)?;
        }
        Ok(true)
    }

    pub(super) fn return_to_library(
        &mut self,
        app: &AppHandle,
        lib: &Library,
        mpv: &Mpv,
        message: String,
    ) -> Result<(), String> {
        self.finish(app, lib, mpv)?;
        mpv.command("stop", &[]).map_err(|e| e.to_string())?;
        self.publish(app, PlayerState::Returned(message));
        Ok(())
    }
    fn up_next(&self) -> PlayerState {
        PlayerState::UpNext(self.next.as_ref().zip(self.session.as_ref()).map(|(n, s)| {
            super::UpNext {
                session: s.id,
                path: n.path.clone(),
                seconds: n.shown,
            }
        }))
    }
    /// What is playing, as extensions may see it.
    pub(super) fn current_item(&self, lib: &Library, mpv: &Mpv) -> Option<super::Current> {
        let Some(s) = self.session.as_ref() else {
            return self.current_queued(lib, mpv);
        };
        Some(super::Current {
            session: s.id,
            profile: s.profile,
            title: Path::new(&s.path)
                .file_stem()
                .map(|name| name.to_string_lossy().chars().take(500).collect()),
            paused: mpv.get_property::<bool>("pause").unwrap_or(false),
            position_ms: u64::try_from(s.position).unwrap_or(0),
            duration_ms: s.duration.and_then(|d| u64::try_from(d).ok()),
        })
    }
    /// Saves, stops and leaves the player screen with `message`.
    pub(super) fn stop(
        &mut self,
        app: &AppHandle,
        lib: &Library,
        mpv: &Mpv,
        message: &str,
    ) -> Result<(), String> {
        self.return_to_library(app, lib, mpv, message.into())
    }

    pub fn snapshot(&self) -> Vec<PlayerState> {
        let mut states = Vec::new();
        if let Some(shared) = &self.shared {
            states.push(PlayerState::PlayingItem(shared.title.clone()));
        }
        if let Some(s) = &self.session {
            states.push(PlayerState::PlayingItem(s.path.clone()));
        }
        states.push(self.up_next());
        states
    }
    pub fn choose(
        &mut self,
        app: &AppHandle,
        lib: &Library,
        mpv: &Mpv,
        id: i64,
        play: bool,
    ) -> Result<(), String> {
        if self.session.as_ref().map(|s| s.id) != Some(id) || self.next.is_none() {
            return Ok(());
        }
        if play {
            return self.advance(app, lib, mpv);
        }
        self.next = None;
        self.publish(app, PlayerState::UpNext(None));
        Ok(())
    }
    fn advance(&mut self, app: &AppHandle, lib: &Library, mpv: &Mpv) -> Result<(), String> {
        let Some(expected) = self.next.take() else {
            return Ok(());
        };
        let s = self.session.as_ref().unwrap();
        // Recheck identity, availability, autoplay and parental control at dispatch.
        let result = match watch::autoplay_candidate(lib, s.profile, &s.path) {
            Ok(Some(path)) if path == expected.path => self.load(app, lib, mpv, &path, false),
            Ok(_) => Err("The next episode is no longer available for autoplay.".into()),
            Err(e) => Err(e),
        };
        if let Err(e) = result {
            self.return_to_library(app, lib, mpv, e)?;
        }
        Ok(())
    }
    pub fn switch_profile(
        &mut self,
        app: &AppHandle,
        lib: &Library,
        mpv: &Mpv,
        id: i64,
    ) -> Result<(), String> {
        if lib.active_profile() == Some(id) {
            return Ok(());
        }
        self.finish(app, lib, mpv)?;
        mpv.command("stop", &[]).map_err(|e| e.to_string())?;
        // Nothing queued by one profile keeps playing for another.
        self.release_queue();
        self.queue.clear();
        lib.profile.set(id);
        self.publish_queue(app);
        self.publish(app, PlayerState::Profile(id));
        self.publish(app, PlayerState::Returned("Profile changed.".into()));
        let _ = app.emit("watch-changed", id);
        Ok(())
    }
}
