//! Reads the audio tags of a file with `lofty` (ADR-010). Missing or unreadable
//! tags never hide a file: the caller always gets a title, album and artist.

use std::path::Path;

use lofty::{
    file::{AudioFile, TaggedFileExt},
    tag::{Accessor, ItemKey, Tag},
};

pub const UNKNOWN_ARTIST: &str = "Unknown artist";
pub const UNKNOWN_ALBUM: &str = "Unknown album";

/// Longest embedded lyrics kept in the database.
const MAX_LYRICS_BYTES: usize = 256 * 1024;

#[derive(Debug, Default, PartialEq)]
pub struct Tags {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub year: Option<i32>,
    pub disc: u32,
    pub track: Option<u32>,
    pub duration_ms: Option<i64>,
    pub explicit: bool,
    pub lyrics: Option<String>,
    pub cover: Option<Vec<u8>>,
}

pub fn read(path: &Path) -> Tags {
    let mut tags = Tags {
        disc: 1,
        ..Tags::default()
    };
    if let Ok(file) = lofty::read_from_path(path) {
        let millis = file.properties().duration().as_millis();
        tags.duration_ms = (millis > 0).then_some(millis as i64);
        if let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) {
            fill(&mut tags, tag);
        }
    }
    if tags.title.is_empty() {
        tags.title = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
    }
    if tags.artist.is_empty() {
        tags.artist = if tags.album_artist.is_empty() {
            UNKNOWN_ARTIST.into()
        } else {
            tags.album_artist.clone()
        };
    }
    if tags.album_artist.is_empty() {
        tags.album_artist = tags.artist.clone();
    }
    if tags.album.is_empty() {
        tags.album = UNKNOWN_ALBUM.into();
    }
    tags
}

fn fill(tags: &mut Tags, tag: &Tag) {
    let text = |value: Option<&str>| value.map(str::trim).unwrap_or_default().to_owned();
    tags.title = text(tag.title().as_deref());
    tags.artist = text(tag.artist().as_deref());
    tags.album = text(tag.album().as_deref());
    tags.album_artist = text(tag.get_string(ItemKey::AlbumArtist));
    tags.track = tag.track().filter(|&n| n > 0);
    tags.disc = tag.disk().filter(|&n| n > 0).unwrap_or(1);
    tags.year = tag
        .get_string(ItemKey::RecordingDate)
        .or_else(|| tag.get_string(ItemKey::Year))
        .and_then(|date| date.get(..4))
        .and_then(|year| year.parse().ok())
        .filter(|&year| year > 0);
    // iTunes advisory: 1 (formerly 4) is explicit, 2 is a clean version.
    tags.explicit = matches!(
        tag.get_string(ItemKey::ParentalAdvisory).map(str::trim),
        Some("1" | "4")
    );
    tags.lyrics = tag
        .get_string(ItemKey::UnsyncLyrics)
        .or_else(|| tag.get_string(ItemKey::Lyrics))
        .filter(|l| !l.trim().is_empty() && l.len() <= MAX_LYRICS_BYTES)
        .map(str::to_owned);
    tags.cover = tag.pictures().first().map(|p| p.data().to_vec());
}

#[cfg(test)]
pub(crate) mod fixtures {
    use std::path::Path;

    use lofty::{
        config::WriteOptions,
        tag::{Accessor, ItemKey, Tag, TagExt, TagType},
    };

    /// Writes half a second of silence as a WAV file.
    pub fn wav(path: &Path) {
        let data = [0u8; 8000];
        let mut bytes = b"RIFF".to_vec();
        bytes.extend((36 + data.len() as u32).to_le_bytes());
        bytes.extend(b"WAVEfmt ");
        for value in [16u32, 0x0001_0001, 8000, 16000, 0x0010_0002] {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend(b"data");
        bytes.extend((data.len() as u32).to_le_bytes());
        bytes.extend(data);
        std::fs::write(path, bytes).unwrap();
    }

    /// A WAV file with ID3v2 tags.
    pub fn tagged(path: &Path, fields: &[(ItemKey, &str)]) {
        wav(path);
        let mut tag = Tag::new(TagType::Id3v2);
        for (key, value) in fields {
            assert!(tag.insert_text(*key, (*value).to_owned()));
        }
        tag.set_track(tag.track().unwrap_or(1));
        tag.save_to_path(path, WriteOptions::default()).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::{fixtures::*, *};

    #[test]
    fn reads_tags() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.wav");
        tagged(
            &path,
            &[
                (ItemKey::TrackTitle, "Song"),
                (ItemKey::TrackArtist, "Singer"),
                (ItemKey::AlbumTitle, "Record"),
                (ItemKey::AlbumArtist, "Band"),
                (ItemKey::TrackNumber, "3"),
                (ItemKey::DiscNumber, "2"),
                (ItemKey::RecordingDate, "1999-05-01"),
                (ItemKey::ParentalAdvisory, "1"),
                (ItemKey::UnsyncLyrics, "la la"),
            ],
        );
        let tags = read(&path);
        assert_eq!(
            (tags.title.as_str(), tags.artist.as_str()),
            ("Song", "Singer")
        );
        assert_eq!(
            (tags.album.as_str(), tags.album_artist.as_str()),
            ("Record", "Band")
        );
        assert_eq!((tags.track, tags.disc, tags.year), (Some(3), 2, Some(1999)));
        assert!(tags.explicit);
        assert_eq!(tags.lyrics.as_deref(), Some("la la"));
        assert_eq!(tags.duration_ms, Some(500));
    }

    #[test]
    fn falls_back_for_untagged_and_broken_files() {
        let dir = tempfile::tempdir().unwrap();
        for (name, content) in [("01 broken.mp3", &b"not audio"[..]), ("empty.flac", b"")] {
            let path = dir.path().join(name);
            std::fs::write(&path, content).unwrap();
            let tags = read(&path);
            assert_eq!(tags.title, path.file_stem().unwrap().to_str().unwrap());
            assert_eq!(tags.artist, UNKNOWN_ARTIST);
            assert_eq!(tags.album, UNKNOWN_ALBUM);
            assert_eq!(tags.track, None);
        }
    }
}
