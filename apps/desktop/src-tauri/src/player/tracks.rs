//! Audio and subtitle tracks of the current file.
//!
//! The types follow the remote API (`GET /playback/tracks`, see
//! `docs/architecture/api-reference.md`): ids are strings, `status` says when
//! a choice can be offered, and one object carries both lists and both
//! selections. The remote API can serialize [`Tracks`] as is.

use std::path::{Path, PathBuf};

use serde::Serialize;

/// What is known about the tracks of the current media.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackStatus {
    /// No media is loaded: both lists are empty.
    Idle,
    /// A file is opening and its tracks are not known yet.
    Loading,
    /// The lists are complete.
    Ready,
}

/// One selectable track.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Track {
    /// `aud_<n>` or `sub_<n>`, where `n` is the mpv track id.
    pub id: String,
    pub label: String,
}

/// The track state sent to the interface, shaped like the remote API object.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Tracks {
    pub status: TrackStatus,
    pub audio_tracks: Vec<Track>,
    pub subtitle_tracks: Vec<Track>,
    pub audio_track_id: Option<String>,
    pub subtitle_track_id: Option<String>,
}

impl Tracks {
    /// A state without any track, for `idle` and `loading`.
    pub fn empty(status: TrackStatus) -> Self {
        Self {
            status,
            audio_tracks: Vec::new(),
            subtitle_tracks: Vec::new(),
            audio_track_id: None,
            subtitle_track_id: None,
        }
    }
}

const AUDIO_PREFIX: &str = "aud_";
const SUBTITLE_PREFIX: &str = "sub_";

/// A track as mpv reports it in `track-list`, before any filtering.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RawTrack {
    pub kind: String,
    pub id: i64,
    pub lang: Option<String>,
    pub title: Option<String>,
    pub selected: bool,
}

/// Builds the ready state from mpv's `track-list`. Video tracks are ignored.
pub fn parse_track_list(raw: &[RawTrack]) -> Tracks {
    let mut tracks = Tracks::empty(TrackStatus::Ready);
    for (kind, prefix, fallback) in [
        ("audio", AUDIO_PREFIX, "Audio"),
        ("sub", SUBTITLE_PREFIX, "Subtitles"),
    ] {
        let mut list = Vec::new();
        let mut selected = None;
        for track in raw.iter().filter(|t| t.kind == kind) {
            let id = format!("{prefix}{}", track.id);
            if track.selected {
                selected = Some(id.clone());
            }
            list.push(Track {
                id,
                label: label(track, fallback),
            });
        }
        if kind == "audio" {
            tracks.audio_tracks = list;
            tracks.audio_track_id = selected;
        } else {
            tracks.subtitle_tracks = list;
            tracks.subtitle_track_id = selected;
        }
    }
    tracks
}

/// Names the track by its language and title, for example `French` or
/// `English - Commentary`.
fn label(track: &RawTrack, fallback: &str) -> String {
    let language = track
        .lang
        .as_deref()
        .filter(|l| !l.is_empty())
        .map(|code| language_name(code).map_or_else(|| code.to_owned(), str::to_owned));
    let title = track
        .title
        .as_deref()
        .filter(|t| !t.is_empty() && Some(*t) != track.lang.as_deref());
    match (language, title) {
        (Some(language), Some(title)) if !language.eq_ignore_ascii_case(title) => {
            format!("{language} - {title}")
        }
        (Some(language), _) => language,
        (None, Some(title)) => title.to_owned(),
        (None, None) => format!("{fallback} {}", track.id),
    }
}

/// English names of the usual ISO 639-1 and 639-2 language codes.
fn language_name(code: &str) -> Option<&'static str> {
    Some(match code.to_ascii_lowercase().as_str() {
        "en" | "eng" => "English",
        "fr" | "fre" | "fra" => "French",
        "de" | "ger" | "deu" => "German",
        "es" | "spa" => "Spanish",
        "it" | "ita" => "Italian",
        "pt" | "por" => "Portuguese",
        "nl" | "dut" | "nld" => "Dutch",
        "ru" | "rus" => "Russian",
        "ja" | "jpn" => "Japanese",
        "ko" | "kor" => "Korean",
        "zh" | "chi" | "zho" => "Chinese",
        "ar" | "ara" => "Arabic",
        "pl" | "pol" => "Polish",
        "tr" | "tur" => "Turkish",
        "sv" | "swe" => "Swedish",
        _ => return None,
    })
}

/// The two kinds of track the interface can select.
#[derive(Clone, Copy)]
pub enum TrackKind {
    Audio,
    Subtitle,
}

impl TrackKind {
    fn prefix(self) -> &'static str {
        match self {
            TrackKind::Audio => AUDIO_PREFIX,
            TrackKind::Subtitle => SUBTITLE_PREFIX,
        }
    }
}

/// Finds the mpv id behind an interface id (`aud_<n>` or `sub_<n>`), only
/// when it is in the current list of that kind.
pub fn resolve(list: &[Track], kind: TrackKind, track_id: &str) -> Result<i64, String> {
    let number = track_id
        .strip_prefix(kind.prefix())
        .and_then(|n| n.parse::<i64>().ok());
    match number {
        Some(number) if list.iter().any(|t| t.id == track_id) => Ok(number),
        _ => Err(format!("unknown track: {track_id}")),
    }
}

/// A subtitle file found next to the video.
#[derive(Debug, PartialEq, Eq)]
pub struct SubtitleFile {
    pub path: PathBuf,
    /// The file name, shown when the language is unknown.
    pub title: String,
    /// Language code from `film.fr.srt`, if any.
    pub lang: Option<String>,
}

/// Lists the `.srt` files named like the video (`film.srt`, `film.fr.srt`),
/// sorted by name. Names and extensions are compared ignoring case.
pub fn find_subtitle_files(video: &Path) -> Vec<SubtitleFile> {
    let (Some(dir), Some(stem)) = (video.parent(), video.file_stem().and_then(|s| s.to_str()))
    else {
        return Vec::new();
    };
    let mut found: Vec<SubtitleFile> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_file())
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_owned();
            let lang = subtitle_language(&name, stem)?;
            Some(SubtitleFile {
                path: entry.path(),
                title: name,
                lang,
            })
        })
        .collect();
    found.sort_by(|a, b| a.title.cmp(&b.title));
    found
}

/// For `name` equal to `<stem>.srt` returns `Some(None)`, for
/// `<stem>.<code>.srt` returns the code, otherwise `None`.
fn subtitle_language(name: &str, stem: &str) -> Option<Option<String>> {
    let base_len = name.len().checked_sub(".srt".len())?;
    if !name.is_char_boundary(base_len) || !name[base_len..].eq_ignore_ascii_case(".srt") {
        return None;
    }
    let base = &name[..base_len];
    if base.eq_ignore_ascii_case(stem) {
        return Some(None);
    }
    let start = base.get(..stem.len())?;
    if !start.eq_ignore_ascii_case(stem) {
        return None;
    }
    let code = base[stem.len()..].strip_prefix('.')?;
    let is_code = (2..=3).contains(&code.len()) && code.chars().all(|c| c.is_ascii_alphabetic());
    is_code.then(|| Some(code.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(
        kind: &str,
        id: i64,
        lang: Option<&str>,
        title: Option<&str>,
        selected: bool,
    ) -> RawTrack {
        RawTrack {
            kind: kind.into(),
            id,
            lang: lang.map(Into::into),
            title: title.map(Into::into),
            selected,
        }
    }

    #[test]
    fn splits_audio_and_subtitles_and_skips_video() {
        let tracks = parse_track_list(&[
            raw("video", 1, None, None, true),
            raw("audio", 1, Some("eng"), None, true),
            raw("audio", 2, Some("fre"), Some("Commentary"), false),
            raw("sub", 1, Some("fr"), None, false),
        ]);
        assert_eq!(tracks.status, TrackStatus::Ready);
        assert_eq!(tracks.audio_tracks.len(), 2);
        assert_eq!(tracks.audio_tracks[0].id, "aud_1");
        assert_eq!(tracks.audio_tracks[0].label, "English");
        assert_eq!(tracks.audio_tracks[1].label, "French - Commentary");
        assert_eq!(tracks.audio_track_id.as_deref(), Some("aud_1"));
        assert_eq!(tracks.subtitle_tracks[0].id, "sub_1");
        assert_eq!(tracks.subtitle_track_id, None);
    }

    #[test]
    fn labels_fall_back_to_title_code_then_number() {
        let audio = |lang, title| label(&raw("audio", 3, lang, title, false), "Audio");
        assert_eq!(audio(None, Some("Director")), "Director");
        assert_eq!(audio(Some("xx"), None), "xx");
        assert_eq!(audio(None, None), "Audio 3");
        assert_eq!(
            label(
                &raw("sub", 2, Some("fr"), Some("French"), false),
                "Subtitles"
            ),
            "French"
        );
    }

    #[test]
    fn serializes_like_the_remote_api() {
        let json = serde_json::to_value(Tracks::empty(TrackStatus::Idle)).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "status": "idle",
                "audio_tracks": [],
                "subtitle_tracks": [],
                "audio_track_id": null,
                "subtitle_track_id": null
            })
        );
    }

    #[test]
    fn resolves_only_listed_ids_of_the_right_kind() {
        let tracks = parse_track_list(&[
            raw("audio", 2, None, None, false),
            raw("sub", 2, None, None, false),
        ]);
        let audio = &tracks.audio_tracks;
        assert_eq!(resolve(audio, TrackKind::Audio, "aud_2"), Ok(2));
        assert!(resolve(audio, TrackKind::Audio, "aud_3").is_err());
        assert!(resolve(audio, TrackKind::Audio, "sub_2").is_err());
        assert!(resolve(&tracks.subtitle_tracks, TrackKind::Subtitle, "2").is_err());
    }

    #[test]
    fn finds_srt_files_next_to_the_video() {
        let dir = std::env::temp_dir().join(format!("salokino-srt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in [
            "film.mkv",
            "film.srt",
            "film.fr.srt",
            "FILM.EN.SRT",
            "film.txt",
            "film.french.srt",
            "film2.srt",
            "other.srt",
        ] {
            std::fs::write(dir.join(name), b"").unwrap();
        }
        let found = find_subtitle_files(&dir.join("film.mkv"));
        let summary: Vec<(&str, Option<&str>)> = found
            .iter()
            .map(|f| (f.title.as_str(), f.lang.as_deref()))
            .collect();
        assert_eq!(
            summary,
            [
                ("FILM.EN.SRT", Some("EN")),
                ("film.fr.srt", Some("fr")),
                ("film.srt", None)
            ]
        );
        assert!(find_subtitle_files(&dir.join("missing").join("x.mkv")).is_empty());
    }
}
