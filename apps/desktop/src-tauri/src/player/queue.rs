//! The playback queue (docs/architecture/api-reference.md, "Manage the
//! queue"): upcoming entries in playback order. Starting an entry removes it
//! from the list; editing the list leaves the current item playing.

use std::collections::VecDeque;

use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize, Serializer};

/// Entries kept for `previous` and for repeating the whole queue.
const MAX_HISTORY: usize = 5000;
/// Longest queue accepted.
pub const MAX_ENTRIES: usize = 5000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Film,
    Episode,
    Track,
    PodcastEpisode,
}

impl MediaKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Film => "film",
            Self::Episode => "episode",
            Self::Track => "track",
            Self::PodcastEpisode => "podcast_episode",
        }
    }

    pub const fn is_video(self) -> bool {
        matches!(self, Self::Film | Self::Episode)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    #[default]
    Off,
    One,
    All,
}

fn decimal<S: Serializer>(id: &i64, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&id.to_string())
}

/// One occurrence in the queue, serialised as the remote API shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub entry_id: String,
    pub media_kind: MediaKind,
    #[serde(serialize_with = "decimal")]
    pub media_id: i64,
}

/// What subscribers are told after every change.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Snapshot {
    pub entries: Vec<Entry>,
    pub current: Option<Entry>,
    pub shuffle: bool,
    pub repeat: Repeat,
}

#[derive(Debug, PartialEq, Eq)]
pub enum EditError {
    NotFound,
    InvalidPosition,
    Full,
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NotFound => "That entry is no longer in the queue.",
            Self::InvalidPosition => "That position is outside the queue.",
            Self::Full => "The queue is full.",
        })
    }
}

#[derive(Default)]
pub struct Queue {
    upcoming: VecDeque<Entry>,
    current: Option<Entry>,
    history: Vec<Entry>,
    last_id: u64,
    shuffle: bool,
    /// Entry ids in the order they had when shuffle was turned on.
    unshuffled: Vec<String>,
    repeat: Repeat,
}

impl Queue {
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            entries: self.upcoming.iter().cloned().collect(),
            current: self.current.clone(),
            shuffle: self.shuffle,
            repeat: self.repeat,
        }
    }

    pub fn current(&self) -> Option<&Entry> {
        self.current.as_ref()
    }

    fn entry(&mut self, media_kind: MediaKind, media_id: i64) -> Entry {
        self.last_id += 1;
        Entry {
            entry_id: format!("entry_{}", self.last_id),
            media_kind,
            media_id,
        }
    }

    /// Puts an item ahead of the upcoming entries, to be played next.
    pub fn insert_next(&mut self, media_kind: MediaKind, media_id: i64) -> Result<(), EditError> {
        self.append(media_kind, media_id)?;
        self.upcoming.rotate_right(1);
        Ok(())
    }

    pub fn append(&mut self, media_kind: MediaKind, media_id: i64) -> Result<Entry, EditError> {
        if self.upcoming.len() >= MAX_ENTRIES {
            return Err(EditError::Full);
        }
        let entry = self.entry(media_kind, media_id);
        self.upcoming.push_back(entry.clone());
        Ok(entry)
    }

    /// Replaces the queue with a list of items, ready to start at `start`: the
    /// items before it can be reached with `previous`.
    pub fn replace(&mut self, items: &[(MediaKind, i64)], start: usize) -> Result<(), EditError> {
        if items.len() > MAX_ENTRIES {
            return Err(EditError::Full);
        }
        if start >= items.len() {
            return Err(EditError::InvalidPosition);
        }
        self.clear();
        let mut entries: Vec<Entry> = items
            .iter()
            .map(|&(kind, id)| self.entry(kind, id))
            .collect();
        if self.shuffle {
            self.unshuffled = entries.iter().map(|e| e.entry_id.clone()).collect();
            let first = entries.remove(start);
            entries.shuffle(&mut rand::rng());
            entries.insert(0, first);
        } else {
            self.history = entries.drain(..start).collect();
        }
        self.upcoming = entries.into();
        Ok(())
    }

    /// Moves an entry to a zero-based position of the resulting queue.
    pub fn move_to(&mut self, entry_id: &str, position: usize) -> Result<(), EditError> {
        let from = self.index(entry_id)?;
        if position >= self.upcoming.len() {
            return Err(EditError::InvalidPosition);
        }
        if let Some(entry) = self.upcoming.remove(from) {
            self.upcoming.insert(position, entry);
        }
        Ok(())
    }

    pub fn remove(&mut self, entry_id: &str) -> Result<(), EditError> {
        let index = self.index(entry_id)?;
        self.upcoming.remove(index);
        Ok(())
    }

    fn index(&self, entry_id: &str) -> Result<usize, EditError> {
        self.upcoming
            .iter()
            .position(|e| e.entry_id == entry_id)
            .ok_or(EditError::NotFound)
    }

    fn remember(&mut self, entry: Entry) {
        self.history.push(entry);
        if self.history.len() > MAX_HISTORY {
            self.history.remove(0);
        }
    }

    /// Makes the next playable entry current. `ended` is true when the current
    /// item reached its end, which is the only case `Repeat::One` replays it.
    /// Entries `playable` refuses are dropped and returned in the second value.
    pub fn next(
        &mut self,
        ended: bool,
        mut playable: impl FnMut(&Entry) -> bool,
    ) -> (Option<Entry>, Vec<Entry>) {
        let mut skipped = Vec::new();
        if ended
            && self.repeat == Repeat::One
            && let Some(current) = self.current.clone()
        {
            if playable(&current) {
                return (Some(current), skipped);
            }
            skipped.push(current);
            self.current = None;
        }
        if let Some(current) = self.current.take() {
            self.remember(current);
        }
        loop {
            if self.upcoming.is_empty() && self.repeat == Repeat::All {
                if self.shuffle {
                    self.history.shuffle(&mut rand::rng());
                }
                self.upcoming = std::mem::take(&mut self.history).into();
            }
            let Some(entry) = self.upcoming.pop_front() else {
                return (None, skipped);
            };
            if playable(&entry) {
                self.current = Some(entry.clone());
                return (Some(entry), skipped);
            }
            skipped.push(entry);
        }
    }

    /// Makes the latest playable entry of the history current and puts the
    /// current one back at the front. `None`, changing nothing, without one.
    pub fn previous(&mut self, mut playable: impl FnMut(&Entry) -> bool) -> Option<Entry> {
        let index = self.history.iter().rposition(&mut playable)?;
        let entry = self.history.remove(index);
        if let Some(current) = self.current.replace(entry.clone()) {
            self.upcoming.push_front(current);
        }
        Some(entry)
    }

    /// Playback was stopped: the current entry stays reachable with `previous`.
    pub fn stop(&mut self) {
        if let Some(current) = self.current.take() {
            self.remember(current);
        }
    }

    /// The current entry failed: it leaves the queue for good.
    pub fn discard_current(&mut self) -> Option<Entry> {
        self.current.take()
    }

    /// Empties the queue; shuffle and repeat stay.
    pub fn clear(&mut self) {
        self.upcoming.clear();
        self.history.clear();
        self.unshuffled.clear();
        self.current = None;
    }

    pub fn set_repeat(&mut self, repeat: Repeat) {
        self.repeat = repeat;
    }

    /// Turning shuffle on reorders the upcoming entries; turning it off puts
    /// them back in their earlier order, entries added since then last.
    pub fn set_shuffle(&mut self, shuffle: bool) {
        if shuffle == self.shuffle {
            return;
        }
        self.shuffle = shuffle;
        let upcoming = self.upcoming.make_contiguous();
        if shuffle {
            self.unshuffled = self
                .history
                .iter()
                .chain(&self.current)
                .chain(upcoming.iter())
                .map(|e| e.entry_id.clone())
                .collect();
            upcoming.shuffle(&mut rand::rng());
        } else {
            let order = std::mem::take(&mut self.unshuffled);
            upcoming.sort_by_key(|e| {
                order
                    .iter()
                    .position(|id| *id == e.entry_id)
                    .unwrap_or(order.len())
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queue(ids: &[i64]) -> Queue {
        let mut queue = Queue::default();
        for &id in ids {
            queue.append(MediaKind::Track, id).unwrap();
        }
        queue
    }

    fn upcoming(queue: &Queue) -> Vec<i64> {
        queue
            .snapshot()
            .entries
            .iter()
            .map(|e| e.media_id)
            .collect()
    }

    fn next(queue: &mut Queue, ended: bool) -> Option<i64> {
        queue.next(ended, |_| true).0.map(|e| e.media_id)
    }

    #[test]
    fn matches_the_api_shape_and_edits() {
        let mut q = queue(&[42, 42]);
        assert_eq!(
            serde_json::to_string(&q.snapshot().entries[0]).unwrap(),
            r#"{"entry_id":"entry_1","media_kind":"track","media_id":"42"}"#
        );
        q.move_to("entry_2", 0).unwrap();
        assert_eq!(q.snapshot().entries[0].entry_id, "entry_2");
        q.remove("entry_2").unwrap();
        assert_eq!(q.remove("entry_2"), Err(EditError::NotFound));
        assert_eq!(q.move_to("entry_1", 1), Err(EditError::InvalidPosition));
        assert_eq!(upcoming(&q), [42]);
    }

    #[test]
    fn plays_in_order_stops_at_the_end_and_goes_back() {
        let mut q = queue(&[1, 2]);
        assert_eq!(next(&mut q, false), Some(1));
        assert_eq!(upcoming(&q), [2]);
        assert_eq!(next(&mut q, true), Some(2));
        assert_eq!(next(&mut q, true), None);
        assert_eq!(q.previous(|_| true).unwrap().media_id, 2);
        assert_eq!(q.previous(|_| true).unwrap().media_id, 1);
        assert_eq!(upcoming(&q), [2]);
        assert!(q.previous(|_| true).is_none());
        assert_eq!(q.current().unwrap().media_id, 1);
    }

    #[test]
    fn repeats_one_or_all() {
        let mut q = queue(&[1, 2]);
        next(&mut q, false);
        q.set_repeat(Repeat::One);
        assert_eq!(next(&mut q, true), Some(1));
        assert_eq!(next(&mut q, false), Some(2));
        q.set_repeat(Repeat::All);
        assert_eq!(next(&mut q, true), Some(1));
        assert_eq!(upcoming(&q), [2]);
    }

    #[test]
    fn skips_unavailable_entries_without_looping() {
        let mut q = queue(&[1, 2, 3]);
        q.set_repeat(Repeat::All);
        let (entry, skipped) = q.next(false, |e| e.media_id == 3);
        assert_eq!((entry.unwrap().media_id, skipped.len()), (3, 2));
        let (entry, skipped) = q.next(true, |_| false);
        assert!(entry.is_none());
        assert_eq!(skipped.len(), 1);
        assert_eq!(q.snapshot().entries, []);
    }

    #[test]
    fn starts_inside_a_list_and_restores_the_order_after_shuffle() {
        let ids: Vec<i64> = (1..=30).collect();
        let tracks: Vec<_> = ids.iter().map(|&id| (MediaKind::Track, id)).collect();
        let mut q = Queue::default();
        q.replace(&tracks, 2).unwrap();
        assert_eq!(next(&mut q, false), Some(3));
        q.set_shuffle(true);
        assert_ne!(upcoming(&q), ids[3..]);
        q.append(MediaKind::Track, 99).unwrap();
        q.set_shuffle(false);
        assert_eq!(upcoming(&q), (4..=30).chain([99]).collect::<Vec<_>>());

        q.set_shuffle(true);
        q.replace(&tracks, 4).unwrap();
        assert_eq!(next(&mut q, false), Some(5));
        assert_eq!(upcoming(&q).len(), 29);
    }
}
