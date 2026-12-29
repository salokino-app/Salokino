//! Lyrics from a sidecar `.lrc` file or the audio tags, never from a service
//! (ADR-021). The sidecar wins when it holds any text; else the tags are used.

use std::{fs::File, io::Read, path::Path};

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use tauri::State;

use super::track;
use crate::{
    library::{Library, blocking},
    parental::Access,
};

const MAX_BYTES: u64 = 256 * 1024;

#[derive(Debug, PartialEq, Serialize)]
pub struct Line {
    pub ms: i64,
    pub text: String,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", content = "lines", rename_all = "lowercase")]
pub enum Lyrics {
    Synced(Vec<Line>),
    Plain(Vec<String>),
}

/// Milliseconds of an LRC time tag such as `01:02.50`.
fn timestamp(tag: &str) -> Option<i64> {
    let (minutes, seconds) = tag.split_once(':')?;
    let minutes: i64 = minutes.parse().ok().filter(|m| (0..1000).contains(m))?;
    let seconds: f64 = seconds.parse().ok().filter(|s| (0.0..60.0).contains(s))?;
    Some(minutes * 60_000 + (seconds * 1000.).round() as i64)
}

/// Parses LRC or plain text; `None` when there is nothing to show.
pub fn parse(text: &str) -> Option<Lyrics> {
    let mut synced = Vec::new();
    let mut plain = Vec::new();
    let mut offset = 0;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let mut rest = line.trim();
        let mut times = Vec::new();
        let mut header = false;
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            if let Some(ms) = timestamp(tag) {
                times.push(ms);
            } else if let Some((name, value)) = tag.split_once(':') {
                header = true;
                if name == "offset" {
                    offset = value.trim().parse().unwrap_or(0);
                }
            } else {
                // Not a tag: a section name such as "[Chorus]".
                break;
            }
            rest = after.trim_start();
        }
        if !times.is_empty() {
            synced.extend(times.into_iter().map(|ms| Line {
                ms,
                text: rest.to_owned(),
            }));
        } else if !header || !rest.is_empty() {
            plain.push(rest.to_owned());
        }
    }
    if synced.iter().any(|line| !line.text.is_empty()) {
        // A positive offset shows the lines sooner.
        for line in &mut synced {
            line.ms = line.ms.saturating_sub(offset).max(0);
        }
        synced.sort_by_key(|line| line.ms);
        return Some(Lyrics::Synced(synced));
    }
    plain
        .iter()
        .any(|line| !line.is_empty())
        .then_some(Lyrics::Plain(plain))
}

fn sidecar(audio: &Path) -> Option<Lyrics> {
    let mut bytes = Vec::new();
    File::open(audio.with_extension("lrc"))
        .ok()?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    parse(&String::from_utf8_lossy(&bytes))
}

fn lyrics(conn: &Connection, profile: i64, id: i64) -> Result<Option<Lyrics>, String> {
    let Some(found) = track(conn, id)? else {
        return Ok(None);
    };
    let access = Access::load(conn, profile).map_err(|e| e.to_string())?;
    if !access.allows(found.content()) {
        return Ok(None);
    }
    if let Some(lyrics) = sidecar(&found.path) {
        return Ok(Some(lyrics));
    }
    let embedded: Option<String> = conn
        .query_row("SELECT lyrics FROM track WHERE id = ?1", [id], |r| r.get(0))
        .optional()
        .map_err(|e| e.to_string())?
        .flatten();
    Ok(embedded.as_deref().and_then(parse))
}

/// The lyrics of a track, or `null`: missing or unreadable ones are not errors.
#[tauri::command]
pub async fn music_lyrics(
    library: State<'_, Library>,
    track_id: i64,
) -> Result<Option<Lyrics>, String> {
    let profile = library.active_profile().ok_or("Choose a profile first.")?;
    blocking(&library, move |library| {
        lyrics(&library.open()?, profile, track_id)
    })
    .await
}

#[cfg(test)]
mod tests {
    use lofty::tag::ItemKey;

    use super::*;
    use crate::library::music::{tags::fixtures, tests::scan_folder};

    const DEMO: &str = include_str!(
        "../../../../../../scripts/demo-library/lyrics/Twinkle Twinkle Little Star.lrc"
    );

    fn synced(text: &str) -> Vec<Line> {
        match parse(text) {
            Some(Lyrics::Synced(lines)) => lines,
            other => panic!("not synced: {other:?}"),
        }
    }

    #[test]
    fn parses_the_demo_lyrics() {
        let lines = synced(DEMO);
        assert_eq!(lines.len(), 27);
        assert_eq!(lines[0].ms, 390);
        let at_28s = lines.iter().rfind(|l| l.ms <= 28_000).unwrap();
        assert_eq!(at_28s.text, "Then you show your little light,");
    }

    #[test]
    fn handles_repeats_offsets_plain_and_malformed_text() {
        let lines = synced("[offset:500]\n[00:10.00][00:02]again\nstray");
        assert_eq!(lines.iter().map(|l| l.ms).collect::<Vec<_>>(), [1500, 9500]);
        assert_eq!(
            parse("[ar:x]\n[Chorus]\nla [la]\n[99:99]oh"),
            Some(Lyrics::Plain(vec![
                "[Chorus]".into(),
                "la [la]".into(),
                "oh".into()
            ]))
        );
        for empty in ["", "[ti:x]\n\n", "[00:01.00]"] {
            assert_eq!(parse(empty), None, "{empty:?}");
        }
    }

    #[test]
    fn the_sidecar_wins_over_the_tags() {
        let music = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let path = music.path().join("song.wav");
        fixtures::tagged(&path, &[(ItemKey::UnsyncLyrics, "from the tag")]);
        let (library, _) = scan_folder(music.path(), &data.path().join("library.db"));
        let conn = library.open().unwrap();
        let id = conn
            .query_row("SELECT id FROM track", [], |r| r.get(0))
            .unwrap();
        let embedded = Some(Lyrics::Plain(vec!["from the tag".into()]));
        assert_eq!(lyrics(&conn, 1, id).unwrap(), embedded);
        // A sidecar without any text does not hide the tag.
        std::fs::write(path.with_extension("lrc"), "[ti:Song]").unwrap();
        assert_eq!(lyrics(&conn, 1, id).unwrap(), embedded);
        std::fs::write(path.with_extension("lrc"), "[00:01]from the file").unwrap();
        assert!(matches!(lyrics(&conn, 1, id), Ok(Some(Lyrics::Synced(_)))));
    }
}
