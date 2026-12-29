//! Playback notifications, derived by comparing two looks at the player.
use media_core::extensions::{PlaybackEvent, PlaybackEventKind};

use super::adapters::title;
use crate::player::Current;

/// Closer than this to the end, a playback that goes away has ended.
const END_MARGIN_MS: u64 = 2000;

fn event(kind: PlaybackEventKind, current: &Current) -> (i64, PlaybackEvent) {
    let event = PlaybackEvent {
        event: kind,
        session: current.session.to_string(),
        title: title(&current.path),
    };
    (current.profile, event)
}

/// What happened between `before` and `now`, each event for the profile that
/// owned the playback.
pub fn between(before: Option<&Current>, now: Option<&Current>) -> Vec<(i64, PlaybackEvent)> {
    use PlaybackEventKind::{Ended, Paused, Resumed, Started, Stopped};
    let same = before.zip(now).filter(|(a, b)| a.session == b.session);
    if let Some((before, now)) = same {
        return match (before.paused, now.paused) {
            (false, true) => vec![event(Paused, now)],
            (true, false) => vec![event(Resumed, now)],
            _ => Vec::new(),
        };
    }
    let left = before.map(|current| {
        let ended = current
            .duration_ms
            .is_some_and(|d| current.position_ms + END_MARGIN_MS >= d);
        event(if ended { Ended } else { Stopped }, current)
    });
    left.into_iter()
        .chain(now.map(|current| event(Started, current)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn current(session: i64, paused: bool, position_ms: u64) -> Current {
        Current {
            session,
            profile: 1,
            path: "/films/a.mkv".into(),
            paused,
            position_ms,
            duration_ms: Some(100_000),
        }
    }

    fn kinds(before: Option<Current>, now: Option<Current>) -> Vec<PlaybackEventKind> {
        between(before.as_ref(), now.as_ref())
            .into_iter()
            .map(|(_, e)| e.event)
            .collect()
    }

    #[test]
    fn names_each_change_of_the_player() {
        use PlaybackEventKind::{Ended, Paused, Resumed, Started, Stopped};
        let playing = || Some(current(1, false, 10));
        let paused = || Some(current(1, true, 10));
        assert_eq!(kinds(None, playing()), [Started]);
        assert_eq!(kinds(playing(), paused()), [Paused]);
        assert_eq!(kinds(paused(), playing()), [Resumed]);
        assert_eq!(kinds(playing(), playing()), []);
        assert_eq!(kinds(playing(), None), [Stopped]);
        assert_eq!(
            kinds(Some(current(1, false, 99_000)), Some(current(2, false, 0))),
            [Ended, Started]
        );
    }
}
