//! Video playback: libmpv draws the video natively inside the main window,
//! beneath the transparent webview (ADR-015, option A). The interface drives
//! it through a few typed commands and follows it through `player-state`.

#[cfg(target_os = "linux")]
mod linux;
pub mod music;
mod playback;
pub mod queue;
pub mod remote;
mod subtitles;
pub mod tracks;

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    thread,
};

use crate::{library::Library, secrets::Secrets};
use libmpv2::{Format, Mpv, events::Event, events::PropertyData};
#[cfg(not(target_os = "linux"))]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde::Serialize;
pub use subtitles::SubtitleStyle;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tracks::{LoadState, RawTrack, TrackKind, TrackStatus, Tracks};

/// Event emitted when an observed playback property changes.
pub const PLAYER_STATE_EVENT: &str = "player-state";

/// Counts the loads and stops asked for, so that a slow one can tell that it
/// has been overtaken.
static LOAD_REQUESTS: AtomicU64 = AtomicU64::new(0);

/// Holds the libmpv instance once it has been attached to the main window.
#[derive(Default)]
pub struct Player(
    Mutex<Option<Arc<Mpv>>>,
    Mutex<playback::Playback>,
    Arc<Mutex<LoadState>>,
);

#[derive(Clone, Serialize)]
pub struct UpNext {
    session: i64,
    path: String,
    seconds: u64,
}

/// The playing item, for the extension host.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Current {
    pub session: i64,
    pub profile: i64,
    /// The name shown to extensions granted `playback.events`.
    pub title: Option<String>,
    pub paused: bool,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Control {
    Pause,
    Resume,
    Stop,
}

pub(crate) fn current_playback(app: &AppHandle) -> Option<Current> {
    with_playback(app, |p, lib, mpv| Ok(p.current_item(lib, mpv)))
        .ok()
        .flatten()
}

/// Acts only if `owner` accepts what is playing, checked under the same lock
/// as the command. `false` when it does not.
pub(crate) fn control_playback(
    app: &AppHandle,
    owner: impl FnOnce(&Current) -> bool,
    control: Control,
) -> Result<bool, String> {
    with_playback(app, |p, lib, mpv| {
        if !p
            .current_item(lib, mpv)
            .is_some_and(|current| owner(&current))
        {
            return Ok(false);
        }
        match control {
            Control::Pause => mpv.set_property("pause", true).map_err(|e| e.to_string())?,
            Control::Resume => mpv
                .set_property("pause", false)
                .map_err(|e| e.to_string())?,
            Control::Stop if p.shared().is_some() => {
                let stopped = PlayerState::Returned("Playback stopped by an extension.".into());
                p.end_shared(app, mpv, stopped)?
            }
            Control::Stop if p.queue_current() || p.playing_queued_video() => {
                let message = "Playback stopped by an extension.";
                p.stop_queue(app, lib, mpv, message)?;
                let _ = app.emit(music::QUEUE_NOTICE_EVENT, message);
            }
            Control::Stop => p.stop(app, lib, mpv, "Playback stopped by an extension.")?,
        }
        Ok(true)
    })
}

/// A playback property change sent to the frontend.
#[derive(Clone, Serialize)]
#[serde(tag = "name", content = "value", rename_all = "kebab-case")]
pub enum PlayerState {
    PlayingItem(String),
    UpNext(Option<UpNext>),
    Returned(String),
    Profile(i64),
    Pause(bool),
    TimePos(f64),
    Duration(f64),
    Filename(String),
    Idle(bool),
    /// The audio and subtitle tracks changed (the object of the remote API's
    /// `GET /playback/tracks`).
    Tracks(Tracks),
    /// mpv started a new file. Errors received before it belong to the
    /// previous file, so the interface ignores them until it sees this.
    Started,
    /// The file could not be opened or decoded; playback has stopped.
    Error(String),
}

/// Returns the native handle that mpv draws into, passed as its `wid` option.
#[cfg(not(target_os = "linux"))]
fn window_id(window: &WebviewWindow) -> Result<i64, String> {
    let handle = window.window_handle().map_err(|e| e.to_string())?;
    match handle.as_raw() {
        RawWindowHandle::Win32(h) => Ok(h.hwnd.get() as i64),
        other => Err(format!("unsupported window handle: {other:?}")),
    }
}

/// What mpv opens for a library path: files of a share go through the
/// `salokino-smb://` protocol.
fn mpv_target(path: &str) -> String {
    crate::smb::stream::mpv_url(path).unwrap_or_else(|| path.to_owned())
}

/// As [`mpv_target`], but the active profile's offline copy when it has one.
fn playback_target(library: &Library, path: &str) -> String {
    library
        .offline_copy(path)
        .unwrap_or_else(|| mpv_target(path))
}

/// Creates the libmpv instance, attaches it to the main window and starts
/// forwarding property changes to the frontend.
pub fn attach(app: &AppHandle, window: &WebviewWindow) -> Result<(), String> {
    #[cfg(not(target_os = "linux"))]
    let wid = window_id(window)?;
    // libmpv refuses to start unless numbers are formatted the C way, and GTK
    // has already applied the user's locale (for example fr_FR) at this point.
    #[cfg(unix)]
    // SAFETY: called on the main thread during setup, before any other thread
    // that could read the locale is started.
    unsafe {
        libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr());
    }
    let mpv = Mpv::with_initializer(|init| {
        // Windows: mpv draws into the window itself. Linux: the render API
        // draws into a GL area beneath the webview (see `linux.rs`).
        #[cfg(not(target_os = "linux"))]
        {
            init.set_option("wid", wid)?;
            init.set_option("vo", "gpu")?;
        }
        #[cfg(target_os = "linux")]
        init.set_option("vo", "libmpv")?;
        init.set_option("hwdec", "auto-safe")?;
        init.set_option("keep-open", "yes")?;
        // ADR-016: only direct media URLs. Without this, mpv hands web pages
        // to yt-dlp when it is installed.
        init.set_option("ytdl", "no")?;
        init.set_option("idle", "yes")?;
        // subtitle files next to the video are added by `add_subtitle_files`,
        // so they are listed once and named by their language.
        init.set_option("sub-auto", "no")?;
        // The React interface handles all input and on-screen controls.
        init.set_option("input-default-bindings", "no")?;
        init.set_option("input-vo-keyboard", "no")?;
        init.set_option("osc", "no")?;
        Ok(())
    })
    .map_err(|e| e.to_string())?;
    let library = Library::clone(&app.state::<Library>());
    let secrets = Secrets::clone(&app.state::<Secrets>());
    let failures = library.clone();
    crate::smb::stream::register(
        &mpv,
        crate::smb::stream::Hooks {
            login: Box::new(move |location| library.smb_login(&secrets, location)),
            failed: Box::new(move |location, error| {
                failures.report_stream_failure(location.file_url(), error);
            }),
        },
    )?;
    let mpv = Arc::new(mpv);

    for (id, (name, format)) in [
        ("pause", Format::Flag),
        ("time-pos", Format::Double),
        ("duration", Format::Double),
        ("filename", Format::String),
        ("idle-active", Format::Flag),
        // Any change to the tracks or to the selection refreshes the menu.
        ("track-list", Format::String),
        ("aid", Format::String),
        ("sid", Format::String),
    ]
    .into_iter()
    .enumerate()
    {
        mpv.observe_property(name, format, id as u64)
            .map_err(|e| e.to_string())?;
    }

    let events = Arc::clone(&mpv);
    let app_handle = app.clone();
    let shared = Arc::clone(&app.state::<Player>().2);
    thread::spawn(move || {
        // Tracks are only read once the file is loaded: before that mpv
        // reports the previous file's list or an empty one.
        let load = shared;
        loop {
            let event = events.wait_event(0.25);
            let player = app_handle.state::<Player>();
            let lib = app_handle.state::<Library>();
            let mut playback = player.1.lock().unwrap();
            // A share that stops answering looks like the end of the file to
            // mpv: handle it first, before progress or the next episode.
            match playback.fail(&app_handle, &lib, &events) {
                Ok(true) => continue,
                Ok(false) => {}
                Err(e) => eprintln!("stopping a failed playback: {e}"),
            }
            let force_save = matches!(
                event,
                Some(Ok(
                    Event::PlaybackRestart | Event::PropertyChange { name: "pause", .. }
                ))
            );
            match event {
                Some(Ok(Event::PropertyChange { name, change, .. })) => {
                    let state = match (name, change) {
                        ("pause", PropertyData::Flag(v)) => PlayerState::Pause(v),
                        ("time-pos", PropertyData::Double(v)) => PlayerState::TimePos(v),
                        ("duration", PropertyData::Double(v)) => PlayerState::Duration(v),
                        ("filename", PropertyData::Str(v)) => PlayerState::Filename(v.to_owned()),
                        ("idle-active", PropertyData::Flag(v)) => {
                            if v {
                                load.lock().unwrap().status = TrackStatus::Idle;
                                let _ = app_handle.emit(
                                    PLAYER_STATE_EVENT,
                                    PlayerState::Tracks(Tracks::empty(TrackStatus::Idle)),
                                );
                            }
                            PlayerState::Idle(v)
                        }
                        ("track-list" | "aid" | "sid", _) => {
                            if load.lock().unwrap().status == TrackStatus::Ready {
                                let _ = app_handle.emit(
                                    PLAYER_STATE_EVENT,
                                    PlayerState::Tracks(read_tracks(&events)),
                                );
                            }
                            continue;
                        }
                        _ => continue,
                    };
                    if playback.current() {
                        let _ = app_handle.emit(PLAYER_STATE_EVENT, state);
                    }
                }
                Some(Ok(Event::FileLoaded)) => {
                    // A late event of the previous file must not add its
                    // subtitles to the one being opened.
                    let loaded = events.get_property::<String>("path").unwrap_or_default();
                    let add = load.lock().unwrap().file_loaded(&loaded);
                    if let Some(add) = add {
                        if add {
                            add_subtitle_files(&events, &loaded);
                            load.lock().unwrap().subtitles_added(&loaded);
                        }
                        let _ = app_handle.emit(
                            PLAYER_STATE_EVENT,
                            PlayerState::Tracks(read_tracks(&events)),
                        );
                    }
                }
                // mpv sends start-file before anything else about a file,
                // including its error, and handles loadfile commands in order.
                Some(Ok(Event::StartFile)) => {
                    playback.started();
                    load.lock().unwrap().status = TrackStatus::Loading;
                    if playback.current() {
                        let _ = app_handle.emit(
                            PLAYER_STATE_EVENT,
                            PlayerState::Tracks(Tracks::empty(TrackStatus::Loading)),
                        );
                        let _ = app_handle.emit(PLAYER_STATE_EVENT, PlayerState::Started);
                    }
                }
                // mpv reports a file it cannot play as a failed end-file event.
                Some(Err(_)) if playback.queue_current() || playback.playing_queued_video() => {
                    if let Err(e) = playback.queue_failed(&app_handle, &lib, &events) {
                        let _ = app_handle.emit(PLAYER_STATE_EVENT, PlayerState::Error(e));
                    }
                }
                Some(Err(error)) if playback.current() => {
                    if let Err(e) = playback.finish(&app_handle, &lib, &events) {
                        eprintln!("saving playback: {e}");
                    }
                    let _ =
                        app_handle.emit(PLAYER_STATE_EVENT, PlayerState::Error(error.to_string()));
                }
                Some(Ok(Event::Shutdown)) => break,
                _ => {}
            }
            if let Err(e) = playback.tick(&app_handle, &lib, &events, force_save) {
                let _ = app_handle.emit(PLAYER_STATE_EVENT, PlayerState::Error(e));
            }
        }
    });

    // Past this point the event thread runs: on failure, quit mpv so it ends.
    let setup = || -> Result<(), String> {
        #[cfg(target_os = "linux")]
        linux::attach(window, Arc::clone(&mpv))?;

        // Plays a file at launch, to check playback without clicking:
        // SALOKINO_SPIKE_FILE=<path>. Same allow-list as `player_load`, so the
        // variable cannot make mpv open another path or a URL.
        if let Ok(path) = std::env::var("SALOKINO_SPIKE_FILE") {
            if is_playable(&path).unwrap_or(false) {
                // Progress needs an owner, and nobody has picked one yet.
                app.state::<Library>().select_remembered_profile()?;
                app.state::<Player>().1.lock().unwrap().load(
                    app,
                    &app.state::<Library>(),
                    &mpv,
                    &path,
                    false,
                )?;
            } else {
                eprintln!("SALOKINO_SPIKE_FILE is not in a videos folder: {path}");
            }
        }
        Ok(())
    };
    if let Err(error) = setup() {
        let _ = mpv.command("quit", &[]);
        return Err(error);
    }

    *app.state::<Player>().0.lock().unwrap() = Some(mpv);
    Ok(())
}

/// Shuts libmpv down before the window goes away.
pub fn detach(app: &AppHandle) {
    #[cfg(target_os = "linux")]
    linux::detach();
    if let Some(mpv) = app.state::<Player>().0.lock().unwrap().take() {
        if let Err(e) =
            app.state::<Player>()
                .1
                .lock()
                .unwrap()
                .finish(app, &app.state::<Library>(), &mpv)
        {
            eprintln!("saving playback on close: {e}");
        }
        let _ = mpv.command("quit", &[]);
    }
}

/// Opens an allowed video at its saved position or from the beginning.
///
/// Only files listed by [`player_videos`] or stored in the library are accepted, so the interface
/// cannot make mpv open an arbitrary path or URL.
// Synchronous on purpose: Tauri runs sync commands one after the other on the
// main thread, so `player_load` and `player_stop` are never reordered. The
// library check is a single indexed lookup, cheap enough for that thread.
#[tauri::command]
pub fn player_load(app: AppHandle, path: String, from_start: Option<bool>) -> Result<(), String> {
    LOAD_REQUESTS.fetch_add(1, Ordering::SeqCst);
    let shared = Arc::clone(&app.state::<Player>().2);
    with_playback(&app, |p, l, m| {
        // A choice made in the previous video must not carry over.
        let _ = m.set_property("aid", "auto");
        let _ = m.set_property("sid", "auto");
        let previous = shared
            .lock()
            .unwrap()
            .replace_with(&playback_target(&app.state::<Library>(), &path));
        let loaded = p.load(&app, l, m, &path, from_start.unwrap_or(false));
        if loaded.is_err() {
            *shared.lock().unwrap() = previous;
        }
        loaded
    })
}

/// Records that the viewer asked for something else to play.
pub(super) fn overtake() {
    LOAD_REQUESTS.fetch_add(1, Ordering::SeqCst);
}

pub(crate) fn load_request() -> u64 {
    LOAD_REQUESTS.load(Ordering::SeqCst)
}

/// Plays an address that a content source resolved and the extension host
/// checked, recorded under `key`. The item is not in the library, so parental
/// control judges it by the age level the source gave it.
pub(crate) fn load_remote(
    app: &AppHandle,
    key: &str,
    url: &str,
    age_rating: Option<u8>,
) -> Result<(), String> {
    let shared = Arc::clone(&app.state::<Player>().2);
    with_playback(app, |p, l, m| {
        let _ = m.set_property("aid", "auto");
        let _ = m.set_property("sid", "auto");
        let previous = shared.lock().unwrap().replace_with(url);
        let loaded = p.start(app, l, m, key, url, false, Some(age_rating));
        if loaded.is_err() {
            *shared.lock().unwrap() = previous;
        }
        loaded
    })
}

fn with_playback<T>(
    app: &AppHandle,
    f: impl FnOnce(&mut playback::Playback, &Library, &Mpv) -> Result<T, String>,
) -> Result<T, String> {
    let player = app.state::<Player>();
    let mpv = player.0.lock().unwrap();
    let mpv = mpv.as_ref().ok_or("player is not attached")?;
    f(&mut player.1.lock().unwrap(), &app.state::<Library>(), mpv)
}

// Off the main thread: an event emitted there overtakes those the player thread
// has queued, and a late countdown would bring a cancelled prompt back.
#[tauri::command(async)]
pub fn player_choose_next(app: AppHandle, session: i64, play: bool) -> Result<(), String> {
    with_playback(&app, |p, l, m| p.choose(&app, l, m, session, play))
}

/// Saves and stops playback, then makes `id` the active profile. The caller
/// has checked that the profile may be selected.
pub(crate) fn switch_active_profile(app: &AppHandle, id: i64) -> Result<(), String> {
    // Timers of the profile being left are cancelled, even if it comes back.
    if let Some(left) = app.state::<Library>().active_profile()
        && left != id
        && let Some(extensions) = app.try_state::<crate::extensions::Extensions>()
    {
        extensions.profile_left(left);
    }
    let player = app.state::<Player>();
    if player.0.lock().unwrap().is_none() {
        // Without libmpv there is no playback to stop.
        app.state::<Library>().profile.set(id);
        return Ok(());
    }
    with_playback(app, |p, l, m| p.switch_profile(app, l, m, id))
}

/// Reads mpv's `track-list` into the state sent to the interface.
fn read_tracks(mpv: &Mpv) -> Tracks {
    let count: i64 = mpv.get_property("track-list/count").unwrap_or(0);
    let raw: Vec<RawTrack> = (0..count)
        .filter_map(|i| {
            let field = |name: &str| mpv.get_property::<String>(&format!("track-list/{i}/{name}"));
            let flag = |name: &str| {
                mpv.get_property::<bool>(&format!("track-list/{i}/{name}"))
                    .unwrap_or(false)
            };
            Some(RawTrack {
                kind: field("type").ok()?,
                id: field("id").ok()?.parse().ok()?,
                lang: field("lang").ok(),
                title: field("title").ok(),
                selected: flag("selected"),
                visual_impaired: flag("visual-impaired"),
                hearing_impaired: flag("hearing-impaired"),
            })
        })
        .collect();
    tracks::parse_track_list(&raw)
}

/// Adds the subtitle files named like the playing video as subtitle tracks.
fn add_subtitle_files(mpv: &Mpv, video: &str) {
    for file in tracks::find_subtitle_files(Path::new(video)) {
        let path = file.path.display().to_string();
        // Named by its language and kind when the file name gives them, else
        // by the file name. mpv would otherwise title it with part of the name.
        let lang = file.lang.unwrap_or_default();
        let title = match file.marker {
            Some(marker) => marker,
            None if lang.is_empty() => &file.title,
            None => &lang,
        };
        if let Err(error) = mpv.command("sub-add", &[&path, "auto", title, &lang]) {
            eprintln!("subtitles {path} could not be added: {error}");
        }
    }
}

/// Pauses or resumes playback.
#[tauri::command]
pub fn player_toggle_pause(app: AppHandle) -> Result<(), String> {
    with_playback(&app, |_, _, mpv| {
        mpv.command("cycle", &["pause"]).map_err(|e| e.to_string())
    })
}

/// Moves the position by `seconds`, backwards when negative.
#[tauri::command]
pub fn player_seek(app: AppHandle, seconds: f64) -> Result<(), String> {
    if !seconds.is_finite() {
        return Err("the seek offset must be a number of seconds".into());
    }
    with_playback(&app, |_, _, mpv| {
        mpv.command("seek", &[&seconds.to_string(), "relative+exact"])
            .map_err(|e| e.to_string())
    })
}

fn with_mpv<T>(
    player: &State<Player>,
    f: impl FnOnce(&Mpv) -> libmpv2::Result<T>,
) -> Result<T, String> {
    let guard = player.0.lock().unwrap();
    let mpv = guard.as_ref().ok_or("player is not attached")?;
    f(mpv).map_err(|e| e.to_string())
}

/// Returns the audio and subtitle tracks of the current file.
#[tauri::command]
pub fn player_tracks(player: State<Player>) -> Result<Tracks, String> {
    with_mpv(&player, |mpv| Ok(current_tracks(&player, mpv)))
}

fn current_tracks(player: &Player, mpv: &Mpv) -> Tracks {
    let status = player.2.lock().unwrap().status;
    tracks::tracks_for(status, || read_tracks(mpv))
}

/// Switches the audio track without restarting playback.
#[tauri::command]
pub fn player_set_audio_track(player: State<Player>, track_id: String) -> Result<(), String> {
    let list = current_tracks_checked(&player)?.audio_tracks;
    let id = tracks::resolve(&list, TrackKind::Audio, &track_id)?;
    with_mpv(&player, |mpv| mpv.set_property("aid", id))
}

/// Switches the subtitles without restarting playback; `None` turns them off.
#[tauri::command]
pub fn player_set_subtitle_track(
    player: State<Player>,
    track_id: Option<String>,
) -> Result<(), String> {
    let list = current_tracks_checked(&player)?.subtitle_tracks;
    let Some(track_id) = track_id else {
        return with_mpv(&player, |mpv| mpv.set_property("sid", "no"));
    };
    let id = tracks::resolve(&list, TrackKind::Subtitle, &track_id)?;
    with_mpv(&player, |mpv| mpv.set_property("sid", id))
}

/// The subtitle appearance of the profile and the offset of the current file.
#[derive(Debug, Serialize)]
pub struct SubtitleSettings {
    #[serde(flatten)]
    style: SubtitleStyle,
    delay_ms: i64,
}

fn subtitle_settings(mpv: &Mpv, library: &Library) -> Result<SubtitleSettings, String> {
    let delay: f64 = mpv.get_property("sub-delay").unwrap_or(0.0);
    Ok(SubtitleSettings {
        style: library.subtitle_style(library.active_profile())?,
        delay_ms: (delay * 1000.0).round() as i64,
    })
}

#[tauri::command]
pub fn player_subtitle_settings(app: AppHandle) -> Result<SubtitleSettings, String> {
    with_playback(&app, |_, library, mpv| subtitle_settings(mpv, library))
}

/// Saves the style for the active profile and applies it without reloading.
#[tauri::command]
pub fn player_set_subtitle_style(
    app: AppHandle,
    style: SubtitleStyle,
) -> Result<SubtitleSettings, String> {
    with_playback(&app, |_, library, mpv| {
        let profile = library.active_profile().ok_or("Choose a profile first.")?;
        library.save_subtitle_style(profile, style)?;
        style.apply(mpv)?;
        subtitle_settings(mpv, library)
    })
}

/// Shows subtitles later (positive) or earlier (negative) in the current file.
#[tauri::command]
pub fn player_set_subtitle_delay(
    app: AppHandle,
    delay_ms: i64,
) -> Result<SubtitleSettings, String> {
    if delay_ms.abs() > subtitles::MAX_DELAY_MS {
        return Err("the subtitle offset is limited to one minute".into());
    }
    current_tracks_checked(&app.state::<Player>())?;
    with_playback(&app, |_, library, mpv| {
        mpv.set_property("sub-delay", delay_ms as f64 / 1000.0)
            .map_err(|e| e.to_string())?;
        subtitle_settings(mpv, library)
    })
}

/// The tracks, refused while no file is loaded (`invalid_state` in the API).
fn current_tracks_checked(player: &State<Player>) -> Result<Tracks, String> {
    let tracks = with_mpv(player, |mpv| Ok(current_tracks(player, mpv)))?;
    if tracks.status == TrackStatus::Ready {
        Ok(tracks)
    } else {
        Err("no file is loaded".into())
    }
}

/// Stops playback and unloads the file.
#[tauri::command]
pub fn player_stop(app: AppHandle) -> Result<(), String> {
    overtake();
    stop_playback(&app)
}

/// Saves progress and unloads; the upcoming queue entries stay.
fn stop_playback(app: &AppHandle) -> Result<(), String> {
    with_playback(app, |p, l, m| {
        p.finish(app, l, m)?;
        p.queue.stop();
        p.release_queue();
        p.publish_queue(app);
        m.command("stop", &[]).map_err(|e| e.to_string())?;
        app.emit(
            PLAYER_STATE_EVENT,
            PlayerState::Returned("Playback stopped.".into()),
        )
        .map_err(|e| e.to_string())?;
        app.emit(PLAYER_STATE_EVENT, PlayerState::Idle(true))
            .map_err(|e| e.to_string())
    })
}

/// Returns the current playback state, for an interface that starts listening
/// after playback has begun.
#[tauri::command]
pub fn player_snapshot(app: AppHandle) -> Result<Vec<PlayerState>, String> {
    with_playback(&app, |p, l, mpv| {
        let mut states: Vec<_> = l
            .active_profile()
            .map(PlayerState::Profile)
            .into_iter()
            .collect();
        states.extend(p.snapshot());
        states.push(PlayerState::Pause(
            mpv.get_property("pause").map_err(|e| e.to_string())?,
        ));
        states.push(PlayerState::Idle(
            mpv.get_property("idle-active").map_err(|e| e.to_string())?,
        ));
        if let Ok(v) = mpv.get_property("filename") {
            states.push(PlayerState::Filename(v));
        }
        if let Ok(v) = mpv.get_property("duration") {
            states.push(PlayerState::Duration(v));
        }
        if let Ok(v) = mpv.get_property("time-pos") {
            states.push(PlayerState::TimePos(v));
        }
        states.push(PlayerState::Tracks(current_tracks(
            &app.state::<Player>(),
            mpv,
        )));
        Ok(states)
    })
}

/// Name of the folder, next to the installed app, where testers drop videos.
const VIDEOS_DIR_NAME: &str = "videos";

/// Returns the videos folder: next to the AppImage file on Linux, next to
/// `Salokino.exe` (the install folder) on Windows.
pub fn videos_dir() -> Result<PathBuf, String> {
    // Inside an AppImage the executable sits in a read-only mount, so the
    // folder goes next to the `.AppImage` file itself.
    // `APPIMAGE` is inherited by child processes, so it is trusted only when
    // this executable really runs from the AppImage mount (`APPDIR`).
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let anchor = match (std::env::var_os("APPIMAGE"), std::env::var_os("APPDIR")) {
        (Some(appimage), Some(appdir)) if exe.starts_with(&appdir) => PathBuf::from(appimage),
        _ => exe,
    };
    let parent = anchor
        .parent()
        .ok_or("the executable has no parent folder")?;
    Ok(parent.join(VIDEOS_DIR_NAME))
}

/// Creates the videos folder if it is missing. The app does it on every
/// launch, since Linux has no installer; on Windows the installer also creates
/// it, so it exists before the first launch.
pub fn ensure_videos_dir() -> Result<PathBuf, String> {
    let dir = videos_dir()?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(dir)
}

/// Returns the user's own videos folder, as the system names it: `Vidéos` on
/// a French Windows, a folder moved to OneDrive, `XDG_VIDEOS_DIR` on Linux.
/// The system resolves it, so the folder's name and language do not matter.
fn system_videos_dir() -> Option<PathBuf> {
    dirs::video_dir().filter(|dir| dir.is_dir())
}

/// Folders shown to the user: the videos folder next to the app, then the
/// user's own videos folder when the system has one.
fn user_video_dirs() -> Result<Vec<PathBuf>, String> {
    combine_video_dirs(ensure_videos_dir(), system_videos_dir())
}

/// A folder next to the app that cannot be created (an AppImage in a
/// read-only folder) must not hide the user's own videos folder: the error
/// is only returned when no folder is left.
fn combine_video_dirs(
    app: Result<PathBuf, String>,
    system: Option<PathBuf>,
) -> Result<Vec<PathBuf>, String> {
    let mut dirs = Vec::new();
    let app_error = match app {
        Ok(dir) => {
            dirs.push(dir);
            None
        }
        // Already logged at launch by `lib.rs`.
        Err(error) => Some(error),
    };
    if let Some(system) = system
        && !dirs.contains(&system)
    {
        dirs.push(system);
    }
    match app_error {
        Some(error) if dirs.is_empty() => Err(error),
        _ => Ok(dirs),
    }
}

/// Folders whose files can be played: [`user_video_dirs`], plus the fixtures
/// produced by `scripts/make-video-fixtures.sh` in debug builds.
pub(crate) fn video_dirs() -> Result<Vec<PathBuf>, String> {
    #[allow(unused_mut)]
    let mut dirs = user_video_dirs()?;
    #[cfg(debug_assertions)]
    dirs.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures"));
    Ok(dirs)
}

/// File extensions listed as videos. The user's videos folder also holds
/// other files (`desktop.ini` on Windows, pictures, subtitles) that mpv
/// should not be asked to open.
const VIDEO_EXTENSIONS: &[&str] = &[
    "3gp", "avi", "flv", "m2ts", "m4v", "mkv", "mov", "mp4", "mpeg", "mpg", "mts", "ogv", "ts",
    "webm", "wmv",
];

/// Tells whether `path` has one of the [`VIDEO_EXTENSIONS`], in any case.
pub(crate) fn is_video(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            VIDEO_EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(ext))
        })
}

/// A file listed in a videos folder or stored in the library may be opened. A
/// videos folder that cannot be resolved must not block library files.
fn may_load(listed: Result<bool, String>, in_library: impl FnOnce() -> bool) -> bool {
    listed.unwrap_or(false) || in_library()
}

/// Tells whether `path` is a file the player may open: one listed in a
/// videos folder.
fn is_playable(path: &str) -> Result<bool, String> {
    Ok(video_dirs()?
        .iter()
        .any(|dir| is_listed_in(dir, Path::new(path))))
}

/// Tells whether `path` is one of the files [`list_files`] returns for `dir`.
fn is_listed_in(dir: &Path, path: &Path) -> bool {
    list_files(dir)
        .iter()
        .any(|listed| Path::new(listed) == path)
}

/// Lists the regular, non-hidden video files of a folder, sorted by path.
pub(crate) fn list_files(dir: &Path) -> Vec<String> {
    let mut files: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_file())
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .filter(|entry| is_video(&entry.path()))
        .map(|entry| entry.path().display().to_string())
        .collect();
    files.sort();
    files
}

/// The videos the player can open, and the folders they come from.
#[derive(Serialize)]
pub struct VideoLibrary {
    pub dirs: Vec<String>,
    pub files: Vec<String>,
}

/// Lists the videos in the videos folder next to the app and in the user's
/// own videos folder. Debug builds also list the fixtures produced by
/// `scripts/make-video-fixtures.sh`.
#[tauri::command]
pub async fn player_videos(library: State<'_, Library>) -> Result<VideoLibrary, String> {
    let dirs = user_video_dirs()?
        .iter()
        .map(|dir| dir.display().to_string())
        .collect();
    let mut files: Vec<String> = video_dirs()?
        .iter()
        .flat_map(|dir| list_files(dir))
        .collect();
    let (conn, access) = library.access()?;
    files.retain(|path| access.allows_path(&conn, path).unwrap_or(false));
    Ok(VideoLibrary { dirs, files })
}

#[cfg(test)]
mod tests {
    #[test]
    fn library_files_load_even_when_the_videos_folders_fail() {
        assert!(super::may_load(Err("no folder".into()), || true));
        assert!(!super::may_load(Err("no folder".into()), || false));
        assert!(super::may_load(Ok(true), || false));
        assert!(!super::may_load(Ok(false), || false));
    }

    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("salokino-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn lists_visible_files_sorted() {
        let dir = temp_dir("list");
        for name in ["b.mkv", "a.mp4", ".hidden.mp4", "desktop.ini", "cover.jpg"] {
            std::fs::write(dir.join(name), b"").unwrap();
        }
        std::fs::create_dir(dir.join("folder")).unwrap();
        let names: Vec<String> = list_files(&dir)
            .iter()
            .map(|p| {
                Path::new(p)
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(names, ["a.mp4", "b.mkv"]);
    }

    #[test]
    fn keeps_the_system_folder_when_the_app_folder_fails() {
        let system = PathBuf::from("/home/user/Videos");
        assert_eq!(
            combine_video_dirs(Err("read-only".into()), Some(system.clone())),
            Ok(vec![system.clone()])
        );
        assert_eq!(
            combine_video_dirs(Err("read-only".into()), None),
            Err("read-only".to_string())
        );
        let app = PathBuf::from("/opt/salokino/videos");
        assert_eq!(
            combine_video_dirs(Ok(app.clone()), Some(app.clone())),
            Ok(vec![app])
        );
    }

    #[test]
    fn recognises_video_extensions_in_any_case() {
        assert!(is_video(Path::new("Vidéos/Film.MKV")));
        assert!(is_video(Path::new("clip.mp4")));
        assert!(!is_video(Path::new("desktop.ini")));
        assert!(!is_video(Path::new("film.srt")));
        assert!(!is_video(Path::new("mp4")));
    }

    #[test]
    fn accepts_only_listed_files() {
        let dir = temp_dir("listed");
        std::fs::write(dir.join("film.mp4"), b"").unwrap();
        std::fs::write(dir.join(".hidden.mp4"), b"").unwrap();
        assert!(is_listed_in(&dir, &dir.join("film.mp4")));
        assert!(!is_listed_in(&dir, &dir.join(".hidden.mp4")));
        assert!(!is_listed_in(&dir, &dir.join("missing.mp4")));
        assert!(!is_listed_in(&dir, &dir.join("../film.mp4")));
        assert!(!is_listed_in(
            &dir,
            Path::new("https://example.com/film.mp4")
        ));
    }
}
