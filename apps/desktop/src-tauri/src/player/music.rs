//! Playing the queue: each start goes through the library lookup and the
//! parental check, and every change is published to the interface and to
//! subscribers (the future remote API).

use libmpv2::Mpv;
use rusqlite::Connection;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::watch;

use super::queue::{EditError, Entry, MediaKind, Queue, Repeat, Snapshot};
use super::{Player, PlayerState, mpv_target, playback::Playback, with_playback};
use crate::{
    downloads,
    library::{Library, music, podcasts},
    lists::{self, media},
    parental::Access,
    remote::control::Media,
};

/// Emitted after every queue change; the interface reads `queue_state`.
pub const QUEUE_CHANGED_EVENT: &str = "queue-changed";
/// A short message about entries that could not be played.
pub const QUEUE_NOTICE_EVENT: &str = "queue-notice";

/// Latest queue, for subscribers outside the interface.
pub struct Feed(watch::Sender<Snapshot>);

impl Default for Feed {
    fn default() -> Self {
        Self(watch::Sender::new(Snapshot::default()))
    }
}

impl Feed {
    /// The queue as last published, for the remote API.
    pub fn latest(&self) -> Snapshot {
        self.0.borrow().clone()
    }
}

/// What an entry refers to, for one profile.
struct Item {
    title: String,
    subtitle: String,
    /// The library path or address, which progress is kept under.
    location: String,
    /// The profile's offline copy, read in its place.
    copy: Option<String>,
    available: bool,
    allowed: bool,
}

fn item(lib: &Library, profile: i64, kind: MediaKind, id: i64) -> Result<Option<Item>, String> {
    let found = original(lib, profile, kind, id)?;
    let conn = lib.open()?;
    // A complete copy of one's own stands in for the original.
    Ok(found.map(|mut item| {
        item.copy = downloads::offline_copy(&conn, profile, &item.location);
        item.available |= item.copy.is_some();
        item
    }))
}

fn original(lib: &Library, profile: i64, kind: MediaKind, id: i64) -> Result<Option<Item>, String> {
    let conn = lib.open()?;
    let access = Access::load(&conn, profile).map_err(|e| e.to_string())?;
    item_in(&conn, access, kind, id)
}

fn item_in(
    conn: &Connection,
    access: Access,
    kind: MediaKind,
    id: i64,
) -> Result<Option<Item>, String> {
    Ok(match kind {
        MediaKind::Film | MediaKind::Episode => {
            let media = media::MediaRef {
                media_kind: match kind {
                    MediaKind::Film => media::MediaKind::Film,
                    _ => media::MediaKind::Episode,
                },
                media_id: id,
            };
            let found = media::resolve(conn, access, media).map_err(|e| e.to_string())?;
            (found.status != media::Status::Missing).then(|| Item {
                allowed: found.status != media::Status::Restricted,
                available: found.status == media::Status::Available,
                title: found.title.unwrap_or_default(),
                subtitle: String::new(),
                location: found.path.unwrap_or_default(),
                copy: None,
            })
        }
        MediaKind::Track => music::track(conn, id)?.map(|track| Item {
            allowed: access.allows(track.content()),
            location: track.path.to_string_lossy().into_owned(),
            copy: None,
            title: track.title,
            subtitle: track.artist,
            available: track.available,
        }),
        MediaKind::PodcastEpisode => podcasts::episode(conn, id)?.map(|episode| Item {
            allowed: access.allows(episode.content()),
            title: episode.title,
            subtitle: episode.podcast,
            available: episode.available,
            location: episode.url,
            copy: None,
        }),
    })
}

/// Whether `profile` may see this item.
pub(crate) fn allowed(lib: &Library, profile: i64, kind: MediaKind, id: i64) -> bool {
    item(lib, profile, kind, id).is_ok_and(|item| item.is_some_and(|item| item.allowed))
}

/// The entries `profile` may see.
pub(crate) fn visible(lib: &Library, profile: i64, mut entries: Vec<Entry>) -> Vec<Entry> {
    let Ok(conn) = lib.open() else {
        return Vec::new();
    };
    let Ok(access) = Access::load(&conn, profile) else {
        return Vec::new();
    };
    entries.retain(|entry| {
        item_in(&conn, access, entry.media_kind, entry.media_id)
            .is_ok_and(|item| item.is_some_and(|item| item.allowed))
    });
    entries
}

/// How the remote API names the playing queue entry.
pub(crate) fn remote_media(lib: &Library, entry: &Entry) -> Option<Media> {
    let item = item(lib, lib.active_profile()?, entry.media_kind, entry.media_id).ok()??;
    Some(Media {
        origin: "library",
        media_kind: Some(entry.media_kind.as_str()),
        media_id: Some(entry.media_id.to_string()),
        title: item.title,
    })
}

fn playable(lib: &Library, entry: &Entry) -> bool {
    lib.active_profile().is_some_and(|profile| {
        item(lib, profile, entry.media_kind, entry.media_id)
            .ok()
            .flatten()
            .is_some_and(|item| item.available && item.allowed)
    })
}

/// Refuses items that are unknown or hidden from the active profile.
fn check_visible(lib: &Library, kind: MediaKind, id: i64) -> Result<(), String> {
    let profile = lib.active_profile().ok_or("Choose a profile first.")?;
    match item(lib, profile, kind, id)? {
        None => Err("That item is not in the library.".into()),
        Some(item) if !item.allowed => Err("This profile may not play that item.".into()),
        Some(_) => Ok(()),
    }
}

impl Playback {
    pub(super) fn publish_queue(&self, app: &AppHandle) {
        app.state::<Feed>().0.send_replace(self.queue.snapshot());
        let _ = app.emit(QUEUE_CHANGED_EVENT, ());
    }

    fn notify_skipped(&self, app: &AppHandle, count: usize) {
        if count > 0 {
            let message = format!(
                "{count} unavailable {} skipped.",
                if count == 1 { "item" } else { "items" }
            );
            let _ = app.emit(QUEUE_NOTICE_EVENT, message);
        }
    }

    /// Opens the current queue entry in mpv.
    fn start_current(&mut self, app: &AppHandle, lib: &Library, mpv: &Mpv) -> Result<(), String> {
        let Some(entry) = self.queue.current().cloned() else {
            return Ok(());
        };
        let profile = lib.active_profile().ok_or("Choose a profile first.")?;
        // Checked again here: the entry may have changed since it was picked.
        let item = item(lib, profile, entry.media_kind, entry.media_id)?
            .filter(|item| item.available && item.allowed)
            .ok_or("This item is unavailable.")?;
        let video = entry.media_kind.is_video();
        if video {
            lib.ensure_playable(&item.location)?;
            // A choice made in the previous video must not carry over.
            let _ = mpv.set_property("aid", "auto");
            let _ = mpv.set_property("sid", "auto");
        } else if self.has_video() {
            self.finish(app, lib, mpv)?;
            self.publish(app, PlayerState::Returned("Playing audio.".into()));
        }
        let media = item.copy.unwrap_or_else(|| mpv_target(&item.location));
        app.state::<Player>().2.lock().unwrap().begin(&media);
        if video {
            self.finish(app, lib, mpv)?;
            self.release_queue();
            self.open_queued_video(app, lib, mpv, &item.location)?;
            return Ok(());
        }
        // Music never draws over the interface, even with embedded artwork.
        mpv.set_property("vid", "no").map_err(|e| e.to_string())?;
        mpv.set_property("demuxer-lavf-o", "")
            .and_then(|_| mpv.set_property("start", "none"))
            .and_then(|_| mpv.command("loadfile", &[&media, "replace"]))
            .map_err(|e| e.to_string())?;
        self.expect_queue_file();
        mpv.set_property("pause", false).map_err(|e| e.to_string())
    }

    /// Moves to the next entry, or stops at the end of the queue.
    pub(super) fn queue_next(
        &mut self,
        app: &AppHandle,
        lib: &Library,
        mpv: &Mpv,
        ended: bool,
    ) -> Result<(), String> {
        let was_playing = self.queue.current().is_some();
        let (entry, skipped) = self.queue.next(ended, |e| playable(lib, e));
        self.notify_skipped(app, skipped.len());
        let result = if entry.is_some() {
            self.start_current(app, lib, mpv)
        } else {
            if was_playing {
                self.unload(app, lib, mpv)?;
            }
            Ok(())
        };
        self.publish_queue(app);
        result
    }

    fn queue_previous(&mut self, app: &AppHandle, lib: &Library, mpv: &Mpv) -> Result<(), String> {
        // Past the first seconds, "previous" restarts the current item.
        let position = mpv.get_property::<f64>("time-pos").unwrap_or(0.);
        if self.queue.current().is_some() {
            if position <= 3. && self.queue.previous(|e| playable(lib, e)).is_some() {
                let result = self.start_current(app, lib, mpv);
                self.publish_queue(app);
                return result;
            }
            return mpv
                .command("seek", &["0", "absolute"])
                .map_err(|e| e.to_string());
        }
        if self.queue.previous(|e| playable(lib, e)).is_some() {
            let result = self.start_current(app, lib, mpv);
            self.publish_queue(app);
            return result;
        }
        Err("There is no previous item.".into())
    }

    /// Music, a podcast or what a phone sent, as extensions may see it.
    /// Its session is the negative token of the loaded entry.
    pub(super) fn current_queued(&self, lib: &Library, mpv: &Mpv) -> Option<super::Current> {
        let session = self.queued?;
        let profile = lib.active_profile()?;
        let title = match self.shared() {
            Some(shared) => shared.title.clone(),
            None => {
                let entry = self.queue.current()?;
                item(lib, profile, entry.media_kind, entry.media_id)
                    .ok()
                    .flatten()?
                    .title
            }
        };
        let milliseconds = |name: &str| {
            mpv.get_property::<f64>(name)
                .ok()
                .map(|seconds| (seconds.max(0.) * 1000.).round() as u64)
        };
        Some(super::Current {
            session,
            profile,
            title: Some(title.chars().take(500).collect()),
            paused: mpv.get_property::<bool>("pause").unwrap_or(false),
            position_ms: milliseconds("time-pos").unwrap_or(0),
            duration_ms: milliseconds("duration"),
        })
    }

    /// Stops the queue and says why; the upcoming entries stay.
    pub(super) fn stop_queue(
        &mut self,
        app: &AppHandle,
        lib: &Library,
        mpv: &Mpv,
        message: &str,
    ) -> Result<(), String> {
        self.queue.stop();
        let result = if self.has_video() {
            self.release_queue();
            self.return_to_library(app, lib, mpv, message.into())
        } else {
            self.unload(app, lib, mpv)
                .map(|()| self.publish(app, PlayerState::Returned(message.into())))
        };
        self.publish_queue(app);
        result
    }

    /// Saves and closes a video before the queue goes on without it.
    fn close_video(&mut self, app: &AppHandle, lib: &Library, mpv: &Mpv) -> Result<(), String> {
        if self.has_video() {
            self.finish(app, lib, mpv)?;
            self.publish(app, PlayerState::Returned("Playback finished.".into()));
        }
        Ok(())
    }

    /// Stops mpv after the queue ran out or its current entry left.
    fn unload(&mut self, app: &AppHandle, lib: &Library, mpv: &Mpv) -> Result<(), String> {
        self.close_video(app, lib, mpv)?;
        self.release_queue();
        mpv.command("stop", &[]).map_err(|e| e.to_string())?;
        self.publish(app, PlayerState::Idle(true));
        Ok(())
    }

    /// Where the queued file being played comes from.
    pub(super) fn queued_path(&self, lib: &Library) -> Option<String> {
        let entry = self.queue.current().filter(|_| self.queue_current())?;
        let profile = lib.active_profile()?;
        item(lib, profile, entry.media_kind, entry.media_id)
            .ok()?
            .map(|item| item.location)
    }

    /// mpv could not play the current entry: drop it and go on.
    pub(super) fn queue_failed(
        &mut self,
        app: &AppHandle,
        lib: &Library,
        mpv: &Mpv,
    ) -> Result<(), String> {
        if self.shared().is_some() {
            let error = PlayerState::Error("The shared media could not be played.".into());
            return self.end_shared(app, mpv, error);
        }
        if self.queue.discard_current().is_some() {
            self.notify_skipped(app, 1);
        }
        self.close_video(app, lib, mpv)?;
        self.release_queue();
        self.queue_next(app, lib, mpv, false)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryView {
    entry_id: String,
    media_kind: MediaKind,
    media_id: i64,
    title: String,
    subtitle: String,
    available: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueView {
    current: Option<EntryView>,
    entries: Vec<EntryView>,
    shuffle: bool,
    repeat: Repeat,
}

fn view(lib: &Library, snapshot: Snapshot) -> Result<QueueView, String> {
    let profile = lib.active_profile().ok_or("Choose a profile first.")?;
    let describe = |entry: Entry| -> Result<EntryView, String> {
        let found = item(lib, profile, entry.media_kind, entry.media_id)?.filter(|i| i.allowed);
        Ok(match found {
            Some(item) => EntryView {
                entry_id: entry.entry_id,
                media_kind: entry.media_kind,
                media_id: entry.media_id,
                title: item.title,
                subtitle: item.subtitle,
                available: item.available,
            },
            None => EntryView {
                entry_id: entry.entry_id,
                media_kind: entry.media_kind,
                media_id: entry.media_id,
                title: "Unavailable item".into(),
                subtitle: String::new(),
                available: false,
            },
        })
    };
    Ok(QueueView {
        current: snapshot.current.map(describe).transpose()?,
        entries: snapshot
            .entries
            .into_iter()
            .map(describe)
            .collect::<Result<_, _>>()?,
        shuffle: snapshot.shuffle,
        repeat: snapshot.repeat,
    })
}

#[tauri::command]
pub fn queue_state(
    library: State<'_, Library>,
    feed: State<'_, Feed>,
) -> Result<QueueView, String> {
    view(&library, feed.0.borrow().clone())
}

// The commands that publish run off the main thread: an event emitted there
// overtakes those the player thread has queued, leaving a stale queue shown.

/// Replaces the queue with `media_ids` and plays the one at `start`.
#[tauri::command(async)]
pub fn queue_play_items(
    app: AppHandle,
    media_kind: MediaKind,
    media_ids: Vec<i64>,
    start: usize,
) -> Result<(), String> {
    super::overtake();
    with_playback(&app, |p, lib, mpv| {
        let first = *media_ids.get(start).ok_or("Nothing to play.")?;
        check_visible(lib, media_kind, first)?;
        let items: Vec<_> = media_ids.iter().map(|&id| (media_kind, id)).collect();
        p.queue.replace(&items, start).map_err(|e| e.to_string())?;
        p.queue_next(&app, lib, mpv, false)
    })
}

/// What playing a list queued, and what it left out.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Selection {
    #[serde(skip)]
    items: Vec<(MediaKind, i64)>,
    queued: usize,
    /// Missing, restricted or unreachable entries.
    skipped: usize,
    /// Films and episodes, which play from their page and not from the queue.
    videos: usize,
}

impl Selection {
    fn push(&mut self, kind: MediaKind, id: i64) {
        self.items.push((kind, id));
        self.queued += 1;
    }
}

fn playlist_items(lib: &Library, playlist: i64) -> Result<Selection, String> {
    let profile = lib.active_profile().ok_or("Choose a profile first.")?;
    let mut selection = Selection::default();
    for entry in lists::entries(&lib.open()?, profile, playlist)? {
        let kind = match entry.item.media.media_kind {
            media::MediaKind::Track => MediaKind::Track,
            media::MediaKind::PodcastEpisode => MediaKind::PodcastEpisode,
            _ => {
                selection.videos += 1;
                continue;
            }
        };
        if entry.item.status == media::Status::Available {
            selection.push(kind, entry.item.media.media_id);
        } else {
            selection.skipped += 1;
        }
    }
    Ok(selection)
}

/// The playable items behind a track, album, artist, podcast or episode.
fn media_items(lib: &Library, media: media::MediaRef) -> Result<Selection, String> {
    use media::MediaKind as Kind;
    let profile = lib.active_profile().ok_or("Choose a profile first.")?;
    let conn = lib.open()?;
    let mut selection = Selection::default();
    let id = media.media_id;
    match media.media_kind {
        Kind::Track => {
            check_visible(lib, MediaKind::Track, id)?;
            selection.push(MediaKind::Track, id);
        }
        Kind::PodcastEpisode => {
            check_visible(lib, MediaKind::PodcastEpisode, id)?;
            selection.push(MediaKind::PodcastEpisode, id);
        }
        Kind::Album | Kind::Artist => {
            for track in music::list(&conn, profile, "")? {
                let found = if media.media_kind == Kind::Album {
                    track.album_id == id
                } else {
                    track.album_artist_id == id
                };
                if found && track.available {
                    selection.push(MediaKind::Track, track.id);
                } else if found {
                    selection.skipped += 1;
                }
            }
        }
        Kind::Podcast => {
            for episode in podcasts::episodes(&conn, profile, id)? {
                if episode.available {
                    selection.push(MediaKind::PodcastEpisode, episode.id);
                } else {
                    selection.skipped += 1;
                }
            }
        }
        Kind::Film | Kind::Series | Kind::Episode => return Err("Videos are not queued.".into()),
    }
    Ok(selection)
}

/// Replaces the queue with `selection` and plays it from its first item.
fn play(app: &AppHandle, selection: Selection) -> Result<Selection, String> {
    if selection.items.is_empty() {
        return Err("Nothing in this list can be played from the queue.".into());
    }
    super::overtake();
    with_playback(app, |p, lib, mpv| {
        p.queue
            .replace(&selection.items, 0)
            .map_err(|e| e.to_string())?;
        p.queue_next(app, lib, mpv, false)?;
        Ok(selection)
    })
}

#[tauri::command(async)]
pub fn queue_play_playlist(app: AppHandle, playlist_id: i64) -> Result<Selection, String> {
    let selection = playlist_items(&app.state::<Library>(), playlist_id)?;
    play(&app, selection)
}

#[tauri::command(async)]
pub fn queue_play_media(app: AppHandle, media: media::MediaRef) -> Result<Selection, String> {
    let selection = media_items(&app.state::<Library>(), media)?;
    play(&app, selection)
}

#[tauri::command(async)]
pub fn queue_add(app: AppHandle, media_kind: MediaKind, media_id: i64) -> Result<(), String> {
    with_playback(&app, |p, lib, _| {
        check_visible(lib, media_kind, media_id)?;
        p.queue
            .append(media_kind, media_id)
            .map_err(|e| e.to_string())?;
        p.publish_queue(&app);
        Ok(())
    })
}

/// Plays an item now, ahead of the upcoming entries, which stay.
pub(crate) fn play_now(app: &AppHandle, kind: MediaKind, id: i64) -> Result<(), String> {
    super::overtake();
    with_playback(app, |p, lib, mpv| {
        p.queue.insert_next(kind, id).map_err(|e| e.to_string())?;
        p.queue_next(app, lib, mpv, false)
    })
}

/// Applies a change to the queue and publishes it.
pub(crate) fn change<T>(
    app: &AppHandle,
    edit: impl FnOnce(&mut Queue) -> Result<T, EditError>,
) -> Result<Result<T, EditError>, String> {
    with_playback(app, |p, _, _| {
        let result = edit(&mut p.queue);
        p.publish_queue(app);
        Ok(result)
    })
}

/// Starts the first queue entry when nothing from the queue is playing;
/// `false` when there is nothing to play.
pub(crate) fn start(app: &AppHandle) -> Result<bool, String> {
    super::overtake();
    with_playback(app, |p, lib, mpv| {
        if p.queue.current().is_some() {
            mpv.set_property("pause", false)
                .map_err(|e| e.to_string())?;
        } else {
            p.queue_next(app, lib, mpv, false)?;
        }
        Ok(p.queue.current().is_some())
    })
}

#[tauri::command(async)]
pub fn queue_start(app: AppHandle) -> Result<(), String> {
    if start(&app)? {
        Ok(())
    } else {
        Err("The queue has nothing to play.".into())
    }
}

#[tauri::command(async)]
pub fn queue_next_item(app: AppHandle) -> Result<(), String> {
    super::overtake();
    with_playback(&app, |p, lib, mpv| p.queue_next(&app, lib, mpv, false))
}

#[tauri::command(async)]
pub fn queue_previous_item(app: AppHandle) -> Result<(), String> {
    super::overtake();
    with_playback(&app, |p, lib, mpv| p.queue_previous(&app, lib, mpv))
}

fn edit(
    app: &AppHandle,
    change: impl FnOnce(&mut Playback) -> Result<(), String>,
) -> Result<(), String> {
    with_playback(app, |p, _, _| {
        change(p)?;
        p.publish_queue(app);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn queue_move(app: AppHandle, entry_id: String, position: usize) -> Result<(), String> {
    edit(&app, |p| {
        p.queue
            .move_to(&entry_id, position)
            .map_err(|e| e.to_string())
    })
}

#[tauri::command(async)]
pub fn queue_remove(app: AppHandle, entry_id: String) -> Result<(), String> {
    edit(&app, |p| {
        p.queue.remove(&entry_id).map_err(|e| e.to_string())
    })
}

#[tauri::command(async)]
pub fn queue_set_shuffle(app: AppHandle, shuffle: bool) -> Result<(), String> {
    edit(&app, |p| {
        p.queue.set_shuffle(shuffle);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn queue_set_repeat(app: AppHandle, repeat: Repeat) -> Result<(), String> {
    edit(&app, |p| {
        p.queue.set_repeat(repeat);
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parental::audio_tests::audio_library;

    fn media(media_kind: media::MediaKind, media_id: i64) -> media::MediaRef {
        media::MediaRef {
            media_kind,
            media_id,
        }
    }

    #[test]
    fn favourites_and_playlists_follow_parental_rules_and_deletions() {
        use media::{MediaKind as Kind, Status};
        let dir = tempfile::tempdir().unwrap();
        let lib = audio_library(dir.path());
        let conn = lib.open().unwrap();
        let playlist = lists::create_playlist(&conn, 1, "Mix").unwrap();
        let kinds = [
            (Kind::Track, 1),
            (Kind::Track, 2),
            (Kind::PodcastEpisode, 1),
            (Kind::PodcastEpisode, 3),
        ];
        lib.profile.set(1);
        for (kind, id) in kinds {
            lists::add_entry(&conn, 1, playlist, media(kind, id)).unwrap();
        }
        for (kind, id) in
            kinds
                .into_iter()
                .chain([(Kind::Album, 2), (Kind::Artist, 2), (Kind::Podcast, 2)])
        {
            lists::set_favourite(&conn, 1, media(kind, id), true).unwrap();
        }
        assert!(lists::add_entry(&conn, 1, playlist, media(Kind::Album, 1)).is_err());
        assert_eq!(playlist_items(&lib, playlist).unwrap().queued, 4);
        assert_eq!(
            media_items(&lib, media(Kind::Podcast, 1)).unwrap().queued,
            2
        );

        // The same rows, seen by the child.
        conn.execute("UPDATE playlist SET profile_id = 2", [])
            .unwrap();
        conn.execute("UPDATE favorite SET profile_id = 2", [])
            .unwrap();
        assert!(playlist_items(&lib, playlist).is_err());
        lib.profile.set(2);
        let selection = playlist_items(&lib, playlist).unwrap();
        assert_eq!(
            selection.items,
            [(MediaKind::Track, 1), (MediaKind::PodcastEpisode, 1)]
        );
        assert_eq!(selection.skipped, 2);
        for item in lists::favourites(&conn, 2).unwrap() {
            let clean = matches!(
                (item.media.media_kind, item.media.media_id),
                (Kind::Track | Kind::PodcastEpisode, 1)
            );
            assert_eq!(item.status == Status::Available, clean, "{item:?}");
            assert_eq!(item.title.is_some(), clean);
        }
        assert!(media_items(&lib, media(Kind::Track, 2)).is_err());
        assert_eq!(media_items(&lib, media(Kind::Album, 2)).unwrap().queued, 0);
        assert_eq!(media_items(&lib, media(Kind::Artist, 2)).unwrap().queued, 0);
        assert_eq!(
            media_items(&lib, media(Kind::Podcast, 2)).unwrap().queued,
            0
        );

        // Deleting the items takes their references with them.
        conn.execute_batch("DELETE FROM media_file; DELETE FROM podcast;")
            .unwrap();
        let left: i64 = conn
            .query_row(
                "SELECT (SELECT count(*) FROM favorite) + (SELECT count(*) FROM playlist_entry)",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(left, 0);
    }

    /// The gate of every queue command, with ids forged by the caller.
    #[test]
    fn a_child_cannot_queue_show_or_reach_explicit_items() {
        let dir = tempfile::tempdir().unwrap();
        let lib = audio_library(dir.path());
        let explicit = [
            (MediaKind::Track, 2),
            (MediaKind::PodcastEpisode, 2),
            (MediaKind::PodcastEpisode, 3),
        ];
        let mut queue = Queue::default();
        lib.profile.set(1);
        queue.append(MediaKind::Track, 1).unwrap();
        for (kind, id) in explicit {
            check_visible(&lib, kind, id).unwrap();
            queue.append(kind, id).unwrap();
        }
        queue.append(MediaKind::PodcastEpisode, 1).unwrap();

        // The same entries, once the child is the active profile.
        lib.profile.set(2);
        for (kind, id) in explicit {
            assert!(check_visible(&lib, kind, id).is_err());
        }
        let shown = view(&lib, queue.snapshot()).unwrap();
        for entry in &shown.entries[1..4] {
            assert_eq!(
                (entry.title.as_str(), entry.available),
                ("Unavailable item", false)
            );
        }
        let (first, _) = queue.next(false, |e| playable(&lib, e));
        assert_eq!(first.unwrap().media_id, 1);
        let (second, skipped) = queue.next(true, |e| playable(&lib, e));
        let second = second.unwrap();
        assert_eq!(
            (second.media_kind, second.media_id, skipped.len()),
            (MediaKind::PodcastEpisode, 1, 3)
        );
    }
}
