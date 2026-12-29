//! Audio and subtitle tracks of the current file.
//!
//! The types follow the remote API (`GET /playback/tracks`, see
//! `docs/architecture/api-reference.md`): ids are strings, `status` says when
//! a choice can be offered, and one object carries both lists and both
//! selections. The remote API can serialize [`Tracks`] as is.

use std::path::{Path, PathBuf};

use serde::Serialize;

/// What is known about the tracks of the current media.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackStatus {
    /// No media is loaded: both lists are empty.
    #[default]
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
    /// Container flags: audio description, and subtitles for the hard of hearing.
    pub visual_impaired: bool,
    pub hearing_impaired: bool,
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
        number_duplicates(&mut list);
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

/// Numbers tracks that share a label (`English 1`, `English 2`) so that the
/// menu can tell them apart.
fn number_duplicates(list: &mut [Track]) {
    let original: Vec<String> = list.iter().map(|t| t.label.clone()).collect();
    for (i, track) in list.iter_mut().enumerate() {
        if original.iter().filter(|l| **l == original[i]).count() > 1 {
            let rank = original[..=i].iter().filter(|l| **l == original[i]).count();
            track.label = format!("{} {rank}", original[i]);
        }
    }
}

/// Names the track by its language and title, for example `French` or
/// `English - Commentary`. A `forced`, `SDH` or `CC` title becomes a marker:
/// `English (forced)`.
fn label(track: &RawTrack, fallback: &str) -> String {
    let language = track
        .lang
        .as_deref()
        .filter(|l| !l.is_empty())
        .map(language_label);
    let title = track
        .title
        .as_deref()
        .filter(|t| !t.is_empty() && Some(*t) != track.lang.as_deref());
    if track.kind == "audio" && (track.visual_impaired || title.is_some_and(describes_audio)) {
        // A title that only says "audio description" adds nothing to the marker.
        let base = match (language, title.filter(|t| !describes_audio(t))) {
            (Some(language), Some(title)) if !language.eq_ignore_ascii_case(title) => {
                format!("{language} - {title}")
            }
            (Some(language), _) => language,
            (None, Some(title)) => title.to_owned(),
            (None, None) => format!("{fallback} {}", track.id),
        };
        return format!("{base} (audio description)");
    }
    let flag = (track.kind == "sub" && track.hearing_impaired).then_some("SDH");
    if let Some(marker) = title
        .and_then(marker_of)
        .or(flag.filter(|_| title.is_none()))
    {
        let base = language.unwrap_or_else(|| format!("{fallback} {}", track.id));
        return format!("{base} ({marker})");
    }
    match (language, title) {
        (Some(language), Some(title)) if !language.eq_ignore_ascii_case(title) => {
            format!("{language} - {title}")
        }
        (Some(language), _) => language,
        (None, Some(title)) => title.to_owned(),
        (None, None) => format!("{fallback} {}", track.id),
    }
}

/// Whether a track title announces an audio description, for files whose
/// container does not flag it.
fn describes_audio(title: &str) -> bool {
    let lower = title.to_lowercase();
    [
        "audio description",
        "audio-description",
        "audiodescription",
        "descriptive audio",
        "visual impaired",
        "visually impaired",
    ]
    .iter()
    .any(|words| lower.contains(words))
        // Upper case only: "ad" is a word of several languages.
        || title.split(|c: char| !c.is_alphanumeric()).any(|word| word == "AD")
}

/// The marker a title stands for, if it is only that.
fn marker_of(title: &str) -> Option<&'static str> {
    match title.to_ascii_lowercase().as_str() {
        "forced" => Some("forced"),
        "sdh" => Some("SDH"),
        "cc" => Some("CC"),
        _ => None,
    }
}

/// `English` for `en`, `Portuguese (BR)` for `pt-BR`; an unknown code stays as is.
fn language_label(code: &str) -> String {
    let (primary, region) = match code.split_once('-') {
        Some((primary, region)) => (primary, Some(region)),
        None => (code, None),
    };
    match (language_name(primary), region) {
        (Some(name), Some(region)) => format!("{name} ({})", region.to_ascii_uppercase()),
        (Some(name), None) => name.to_owned(),
        (None, _) => code.to_owned(),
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
    /// The file name, shown when nothing better names the track.
    pub title: String,
    /// Language from `film.fr.srt` or `film.pt-BR.srt`, if any.
    pub lang: Option<String>,
    /// `forced`, `SDH` or `CC` from `film.en.forced.srt`, if any.
    pub marker: Option<&'static str>,
}

const SUBTITLE_EXTENSIONS: [&str; 4] = ["srt", "ass", "ssa", "vtt"];

/// Lists the subtitle files named like the video (`film.srt`, `film.fr.srt`,
/// `film.en.forced.ass`), sorted by name. Names and extensions are compared
/// ignoring case.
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
            let (lang, marker) = parse_subtitle_name(&name, stem)?;
            Some(SubtitleFile {
                path: entry.path(),
                title: name,
                lang,
                marker,
            })
        })
        .collect();
    found.sort_by(|a, b| a.title.cmp(&b.title));
    found
}

/// Reads `<stem>.<ext>` or `<stem>.<lang>[-REGION][.forced|.sdh|.cc].<ext>`
/// and returns the language and marker, or `None` for any other name.
fn parse_subtitle_name(name: &str, stem: &str) -> Option<(Option<String>, Option<&'static str>)> {
    let (base, extension) = name.rsplit_once('.')?;
    if !SUBTITLE_EXTENSIONS.contains(&extension.to_lowercase().as_str()) {
        return None;
    }
    let base = base.to_lowercase();
    let rest = base.strip_prefix(&stem.to_lowercase())?;
    if rest.is_empty() {
        return Some((None, None));
    }
    let mut parts = rest.strip_prefix('.')?.split('.');
    let lang = language_code(parts.next()?)?;
    let marker = match parts.next() {
        None => None,
        Some(flag) => Some(marker_of(flag)?),
    };
    parts.next().is_none().then_some((Some(lang), marker))
}

/// `en` or `pt-br` (2 or 3 letters, then an optional region of 2 letters or
/// 3 digits), returned as `en` or `pt-BR`.
fn language_code(code: &str) -> Option<String> {
    let (primary, region) = match code.split_once('-') {
        Some((primary, region)) => (primary, Some(region)),
        None => (code, None),
    };
    if !(2..=3).contains(&primary.len()) || !primary.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    match region {
        None => Some(primary.to_owned()),
        Some(r)
            if (r.len() == 2 && r.chars().all(|c| c.is_ascii_alphabetic()))
                || (r.len() == 3 && r.chars().all(|c| c.is_ascii_digit())) =>
        {
            Some(format!("{primary}-{}", r.to_ascii_uppercase()))
        }
        Some(_) => None,
    }
}

/// What the event thread and the commands both need to know about the file
/// being opened, so that they agree on the track status.
#[derive(Debug, Default)]
pub struct LoadState {
    pub status: TrackStatus,
    /// The path asked of mpv by the last `player_load`.
    path: Option<String>,
    subtitles_added: bool,
}

impl LoadState {
    /// Starts a new file and returns the previous state, to restore it when
    /// the file could not be requested.
    pub fn replace_with(&mut self, path: &str) -> LoadState {
        let previous = LoadState {
            status: self.status,
            path: self.path.clone(),
            subtitles_added: self.subtitles_added,
        };
        self.begin(path);
        previous
    }

    /// A new file is requested: its tracks are unknown until it is loaded.
    pub fn begin(&mut self, path: &str) {
        self.status = TrackStatus::Loading;
        self.path = Some(path.to_owned());
        self.subtitles_added = false;
    }

    /// mpv reports a loaded file. Returns `None` when it is not the requested
    /// one (a late event of the previous file), else whether the external
    /// subtitles still have to be added. The state stays `Loading` until
    /// [`LoadState::subtitles_added`] when they do, so that no one reads a
    /// list that lacks them.
    pub fn file_loaded(&mut self, loaded: &str) -> Option<bool> {
        if self
            .path
            .as_deref()
            .is_some_and(|expected| expected != loaded)
        {
            return None;
        }
        let add = !std::mem::replace(&mut self.subtitles_added, true);
        if !add {
            self.status = TrackStatus::Ready;
        }
        Some(add)
    }

    /// The external subtitles of `loaded` are added: the lists are complete,
    /// unless another file was requested meanwhile.
    pub fn subtitles_added(&mut self, loaded: &str) {
        if self.status == TrackStatus::Loading && self.path.as_deref().is_none_or(|p| p == loaded) {
            self.status = TrackStatus::Ready;
        }
    }
}

/// The tracks to report: only a loaded file has any, read with `read`.
pub fn tracks_for(status: TrackStatus, read: impl FnOnce() -> Tracks) -> Tracks {
    match status {
        TrackStatus::Ready => read(),
        other => Tracks::empty(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::request_file;
    use libmpv2::{Mpv, events::Event};
    use std::sync::Mutex;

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
            ..RawTrack::default()
        }
    }

    #[test]
    fn marks_audio_description_from_the_flag_or_the_title() {
        let audio = |lang, title, visual_impaired| {
            let track = RawTrack {
                visual_impaired,
                ..raw("audio", 2, lang, title, false)
            };
            label(&track, "Audio")
        };
        assert_eq!(audio(Some("en"), None, true), "English (audio description)");
        assert_eq!(
            audio(Some("fr"), Some("Audiodescription"), false),
            "French (audio description)"
        );
        assert_eq!(
            audio(Some("en"), Some("Stereo AD"), false),
            "English (audio description)"
        );
        assert_eq!(audio(None, None, true), "Audio 2 (audio description)");
        assert_eq!(
            audio(None, Some("Descriptive audio"), false),
            "Audio 2 (audio description)"
        );
        assert_eq!(
            audio(Some("en"), Some("Ad lib mix"), false),
            "English - Ad lib mix"
        );
    }

    #[test]
    fn marks_subtitles_for_the_hard_of_hearing_from_the_flag() {
        let track = RawTrack {
            hearing_impaired: true,
            ..raw("sub", 1, Some("en"), None, false)
        };
        assert_eq!(label(&track, "Subtitles"), "English (SDH)");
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
    fn finds_subtitle_files_next_to_the_video() {
        let dir = std::env::temp_dir().join(format!("salokino-srt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in [
            "film.mkv",
            "film.srt",
            "film.fr.srt",
            "FILM.EN.SRT",
            "film.en.forced.ass",
            "film.txt",
            "film.french.srt",
            "film2.srt",
            "other.srt",
        ] {
            std::fs::write(dir.join(name), b"").unwrap();
        }
        let found = find_subtitle_files(&dir.join("film.mkv"));
        let summary: Vec<(&str, Option<&str>, Option<&str>)> = found
            .iter()
            .map(|f| (f.title.as_str(), f.lang.as_deref(), f.marker))
            .collect();
        assert_eq!(
            summary,
            [
                ("FILM.EN.SRT", Some("en"), None),
                ("film.en.forced.ass", Some("en"), Some("forced")),
                ("film.fr.srt", Some("fr"), None),
                ("film.srt", None, None)
            ]
        );
        assert!(find_subtitle_files(&dir.join("missing").join("x.mkv")).is_empty());
    }

    #[test]
    fn parses_subtitle_names() {
        let parse = |name| parse_subtitle_name(name, "My Film");
        assert_eq!(parse("My Film.srt"), Some((None, None)));
        assert_eq!(parse("My Film.vtt"), Some((None, None)));
        assert_eq!(parse("my film.SSA"), Some((None, None)));
        assert_eq!(parse("My Film.en.srt"), Some((Some("en".into()), None)));
        assert_eq!(
            parse("My Film.pt-br.ass"),
            Some((Some("pt-BR".into()), None))
        );
        assert_eq!(
            parse("My Film.es-419.srt"),
            Some((Some("es-419".into()), None))
        );
        assert_eq!(
            parse("My Film.en.forced.srt"),
            Some((Some("en".into()), Some("forced")))
        );
        assert_eq!(
            parse("My Film.fr.SDH.vtt"),
            Some((Some("fr".into()), Some("SDH")))
        );
        assert_eq!(
            parse("My Film.en.cc.srt"),
            Some((Some("en".into()), Some("CC")))
        );
        for rejected in [
            "My Film.french.srt",
            "My Film.en.commentary.srt",
            "My Film.en.forced.sdh.srt",
            "My Film 2.srt",
            "My Film.en.txt",
            "My Film.en",
            "Other.en.srt",
            "My Film.e-US.srt",
            "My Film.en-U.srt",
        ] {
            assert_eq!(parse(rejected), None, "{rejected}");
        }
    }

    #[test]
    fn matches_the_stem_with_unicode_case_folding() {
        assert!(parse_subtitle_name("ÉTÉ.fr.srt", "Été").is_some());
        assert!(parse_subtitle_name("été.srt", "ÉTÉ").is_some());
        assert!(parse_subtitle_name("été2.srt", "Été").is_none());
    }

    #[test]
    fn labels_forced_and_regional_subtitles() {
        let sub = |lang, title| label(&raw("sub", 1, lang, title, false), "Subtitles");
        assert_eq!(sub(Some("en"), Some("forced")), "English (forced)");
        assert_eq!(sub(Some("fr"), Some("SDH")), "French (SDH)");
        assert_eq!(sub(Some("en"), Some("CC")), "English (CC)");
        assert_eq!(sub(Some("pt-BR"), None), "Portuguese (BR)");
        assert_eq!(sub(None, Some("Forced")), "Subtitles 1 (forced)");
    }

    #[test]
    fn numbers_tracks_with_the_same_label() {
        let tracks = parse_track_list(&[
            raw("audio", 1, Some("eng"), None, true),
            raw("audio", 2, Some("fre"), None, false),
            raw("audio", 3, Some("eng"), None, false),
            raw("sub", 1, Some("en"), None, false),
        ]);
        let labels: Vec<&str> = tracks
            .audio_tracks
            .iter()
            .map(|t| t.label.as_str())
            .collect();
        assert_eq!(labels, ["English 1", "French", "English 2"]);
        assert_eq!(tracks.subtitle_tracks[0].label, "English");
    }

    #[test]
    fn reports_loading_until_the_requested_file_is_loaded() {
        let mut state = LoadState::default();
        assert_eq!(state.status, TrackStatus::Idle);
        state.begin("/videos/b.mkv");
        assert_eq!(state.status, TrackStatus::Loading);
        let read = || Tracks::empty(TrackStatus::Ready);
        assert_eq!(tracks_for(state.status, read).status, TrackStatus::Loading);
        // A late event of the previous file changes nothing.
        assert_eq!(state.file_loaded("/videos/a.mkv"), None);
        assert_eq!(state.status, TrackStatus::Loading);
        // The requested file adds its subtitles once.
        assert_eq!(state.file_loaded("/videos/b.mkv"), Some(true));
        assert_eq!(state.status, TrackStatus::Loading);
        state.subtitles_added("/videos/b.mkv");
        assert_eq!(state.status, TrackStatus::Ready);
        assert_eq!(state.file_loaded("/videos/b.mkv"), Some(false));
        assert_eq!(tracks_for(state.status, read).status, TrackStatus::Ready);
        state.begin("/videos/c.mkv");
        assert_eq!(state.file_loaded("/videos/c.mkv"), Some(true));
        // Another file requested while the subtitles were added stays loading.
        state.begin("/videos/d.mkv");
        state.subtitles_added("/videos/c.mkv");
        assert_eq!(state.status, TrackStatus::Loading);
    }

    /// What autoplay does: a second file requested while one is loaded. Its
    /// tracks are reported again, subtitle file included.
    #[test]
    fn the_next_file_reports_its_tracks() {
        let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/subtitled.mkv");
        let dir = tempfile::tempdir().unwrap();
        let mpv = Mpv::with_initializer(|init| {
            init.set_option("vo", "null")?;
            init.set_option("ao", "null")?;
            init.set_option("pause", "yes")?;
            init.set_option("keep-open", "yes")
        })
        .unwrap();
        let load = Mutex::new(LoadState::default());
        for name in ["episode 1.mkv", "episode 2.mkv"] {
            let file = dir.path().join(name).display().to_string();
            std::fs::copy(fixture, &file).unwrap();
            request_file(&mpv, &load, &file).unwrap();
            assert_eq!(load.lock().unwrap().status, TrackStatus::Loading);
            loop {
                match mpv.wait_event(10.) {
                    Some(Ok(Event::FileLoaded)) => break,
                    Some(_) => {}
                    None => panic!("{name} was not loaded"),
                }
            }
            let loaded = mpv.get_property::<String>("path").unwrap();
            assert_eq!(load.lock().unwrap().file_loaded(&loaded), Some(true));
            load.lock().unwrap().subtitles_added(&loaded);
            assert_eq!(load.lock().unwrap().status, TrackStatus::Ready);
        }
    }
}
