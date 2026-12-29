//! What the phone remote does to the player (#54).

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use libmpv2::Mpv;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use super::{
    Player, current_tracks,
    music::{self, Feed},
    queue::{EditError, Entry, MediaKind},
    stop_playback, with_playback,
};
use crate::remote::{
    control::{Key, Loaded, Media, Playback, Transport, Tv},
    share::Shared,
};

/// Event asking the interface to act on a key of the phone.
const REMOTE_KEY_EVENT: &str = "remote-key";
/// How long the interface has to handle it.
const KEY_TIMEOUT: Duration = Duration::from_secs(2);

/// The keys sent to the interface and not yet answered.
#[derive(Clone, Default)]
pub struct PendingKeys(Arc<Mutex<HashMap<u64, mpsc::SyncSender<()>>>>);

#[derive(Clone, Serialize)]
struct RemoteKey {
    id: u64,
    key: Key,
}

#[tauri::command]
pub fn remote_key_handled(pending: State<'_, PendingKeys>, id: u64) {
    let sender = pending
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&id);
    if let Some(sender) = sender {
        let _ = sender.send(());
    }
}

pub struct RemotePlayer {
    app: AppHandle,
    pending: PendingKeys,
    next_key: AtomicU64,
}

impl RemotePlayer {
    pub fn new(app: AppHandle, pending: PendingKeys) -> Self {
        Self {
            app,
            pending,
            next_key: AtomicU64::new(0),
        }
    }

    fn with_mpv<T>(&self, work: impl FnOnce(&Mpv) -> libmpv2::Result<T>) -> Result<T, String> {
        with_playback(&self.app, |_, _, mpv| work(mpv).map_err(|e| e.to_string()))
    }
}

fn milliseconds(mpv: &Mpv, property: &str) -> Option<u64> {
    let seconds = mpv.get_property::<f64>(property).ok()?;
    Some((seconds.max(0.) * 1000.).round() as u64)
}

fn volume(mpv: &Mpv) -> u8 {
    mpv.get_property::<f64>("volume")
        .map_or(100, |volume| volume.round().clamp(0., 100.) as u8)
}

impl Tv for RemotePlayer {
    fn playback(&self) -> Result<Playback, String> {
        let player = self.app.state::<Player>();
        // Without libmpv nothing ever plays.
        if player.0.lock().unwrap().is_none() {
            return Ok(Playback::idle(100));
        }
        with_playback(&self.app, |session, library, mpv| {
            let volume = volume(mpv);
            let idle = mpv.get_property("idle-active").unwrap_or(true);
            let found = session
                .path()
                .map(|path| {
                    (
                        Loaded::Video(path.to_owned()),
                        Some(library.remote_media(path)),
                    )
                })
                .or_else(|| {
                    let shared = session.shared()?;
                    Some((
                        Loaded::Shared,
                        Some(Media {
                            origin: shared.origin.as_str(),
                            media_kind: None,
                            media_id: None,
                            title: shared.title.clone(),
                        }),
                    ))
                })
                .or_else(|| {
                    let entry = session.queue.current()?;
                    Some((
                        Loaded::Queued(entry.media_kind, entry.media_id),
                        music::remote_media(library, entry),
                    ))
                });
            let Some((loaded, media)) = found.filter(|_| !idle) else {
                return Ok(Playback::idle(volume));
            };
            let paused = mpv.get_property("pause").unwrap_or(false);
            Ok(Playback {
                state: if paused {
                    Transport::Paused
                } else {
                    Transport::Playing
                },
                volume,
                position_ms: milliseconds(mpv, "time-pos").unwrap_or(0),
                duration_ms: milliseconds(mpv, "duration").filter(|d| *d > 0),
                seekable: mpv.get_property("seekable").unwrap_or(false),
                media,
                loaded: Some(loaded),
                tracks: current_tracks(&player, mpv),
            })
        })
    }

    fn set_paused(&self, paused: bool) -> Result<(), String> {
        self.with_mpv(|mpv| mpv.set_property("pause", paused))
    }

    fn seek(&self, position_ms: u64) -> Result<u64, String> {
        let seconds = format!("{:.3}", position_ms as f64 / 1000.);
        self.with_mpv(|mpv| mpv.command("seek", &[&seconds, "absolute+exact"]))?;
        // The seek runs in mpv's own time: wait for it, within reason.
        let deadline = Instant::now() + Duration::from_secs(1);
        while Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
            if !self.with_mpv(|mpv| mpv.get_property::<bool>("seeking"))? {
                break;
            }
        }
        self.with_mpv(|mpv| Ok(milliseconds(mpv, "time-pos").unwrap_or(position_ms)))
    }

    fn set_volume(&self, volume: u8) -> Result<(), String> {
        self.with_mpv(|mpv| mpv.set_property("volume", i64::from(volume)))
    }

    fn set_audio_track(&self, id: i64) -> Result<(), String> {
        self.with_mpv(|mpv| mpv.set_property("aid", id))
    }

    fn set_subtitle_track(&self, id: Option<i64>) -> Result<(), String> {
        self.with_mpv(|mpv| match id {
            Some(id) => mpv.set_property("sid", id),
            None => mpv.set_property("sid", "no"),
        })
    }

    fn queue(&self) -> Vec<Entry> {
        self.app.state::<Feed>().latest().entries
    }

    fn stop(&self) -> Result<(), String> {
        stop_playback(&self.app)
    }

    fn start_queue(&self) -> Result<bool, String> {
        music::start(&self.app)
    }

    fn queue_append(&self, kind: MediaKind, id: i64) -> Result<Result<Entry, EditError>, String> {
        music::change(&self.app, |queue| queue.append(kind, id))
    }

    fn queue_move(&self, entry_id: &str, position: usize) -> Result<Result<(), EditError>, String> {
        music::change(&self.app, |queue| queue.move_to(entry_id, position))
    }

    fn queue_remove(&self, entry_id: &str) -> Result<Result<(), EditError>, String> {
        music::change(&self.app, |queue| queue.remove(entry_id))
    }

    fn play_now(&self, kind: MediaKind, id: i64) -> Result<(), String> {
        music::play_now(&self.app, kind, id)
    }

    fn play_shared(&self, shared: Shared) -> Result<(), String> {
        super::overtake();
        with_playback(&self.app, |p, library, mpv| {
            p.play_shared(&self.app, library, mpv, shared)
        })
    }

    fn press(&self, key: Key) -> bool {
        let id = self.next_key.fetch_add(1, Ordering::Relaxed);
        let (sender, handled) = mpsc::sync_channel(1);
        let keys = || {
            self.pending
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
        };
        keys().insert(id, sender);
        let done = self
            .app
            .emit(REMOTE_KEY_EVENT, RemoteKey { id, key })
            .is_ok()
            && handled.recv_timeout(KEY_TIMEOUT).is_ok();
        keys().remove(&id);
        done
    }
}
