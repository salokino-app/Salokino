//! Video links and songs sent from a phone (ADR-016). A link is checked before
//! libmpv sees it; a song is written under a name chosen here into the
//! "received" folder, which has fixed limits and empties itself.

use std::{
    fs,
    io::Read,
    net::{IpAddr, ToSocketAddrs},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Multipart, State, multipart::MultipartRejection},
    http::{HeaderMap, StatusCode},
    routing::post,
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::{io::AsyncWriteExt, time};
use url::Url;

use super::{
    control::{blocking, published, restricted, selected_profile},
    error::{ApiError, Body, json_body},
    server::Api,
};
use crate::{
    library::podcasts::web_url,
    parental::{Access, Content},
};

/// Largest song accepted (api-reference.md).
pub const MAX_SONG: u64 = 100 * 1024 * 1024;
/// Songs kept in the received folder, and their total size.
const MAX_FILES: usize = 20;
const MAX_TOTAL: u64 = 500 * 1024 * 1024;
const EXPIRY: Duration = Duration::from_secs(24 * 60 * 60);
/// Longest silence in the middle of an upload.
const UPLOAD_IDLE: Duration = Duration::from_secs(15);
const PROBE_TIMEOUT: Duration = Duration::from_secs(8);
const MAX_REDIRECTS: usize = 5;
const MAX_URL: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Link,
    Upload,
}

impl Origin {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Link => "link",
            Self::Upload => "upload",
        }
    }
}

/// Something a phone sent, which is not part of the library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shared {
    pub origin: Origin,
    /// A display label, free of the address or path.
    pub title: String,
    /// What mpv opens.
    pub location: String,
}

/// The TV does not fetch from itself or from link-local addresses. Addresses of
/// the local network are allowed: media servers live there.
pub fn public_or_local(address: IpAddr) -> bool {
    match address.to_canonical() {
        IpAddr::V4(ip) => {
            !(ip.is_loopback()
                || ip.is_link_local()
                || ip.is_multicast()
                || ip.is_broadcast()
                || ip.octets()[0] == 0)
        }
        IpAddr::V6(ip) => {
            !(ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || ip.is_unicast_link_local())
        }
    }
}

/// Whether children may play what nobody rated: they may not.
fn may_share(api: &Api) -> Result<(), ApiError> {
    let profile = selected_profile(api)?;
    let conn = api.library.open().map_err(ApiError::internal)?;
    let access = Access::load(&conn, profile).map_err(ApiError::internal)?;
    if access.allows(Content::Video(None)) {
        Ok(())
    } else {
        Err(restricted("Playback is restricted for the active profile."))
    }
}

fn unsupported_link() -> ApiError {
    ApiError::invalid_argument("Provide a direct video file or stream URL.")
}

fn unreachable_link() -> ApiError {
    ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "source_unavailable",
        "The media host cannot be reached.",
    )
}

/// An HTTP or HTTPS address whose host resolves only to allowed addresses.
fn checked(address: &str, allowed: fn(IpAddr) -> bool) -> Result<Url, ApiError> {
    let url = (address.len() <= MAX_URL)
        .then(|| web_url(address))
        .flatten()
        .ok_or_else(unsupported_link)?;
    let host = url.host_str().ok_or_else(unsupported_link)?;
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let port = url.port_or_known_default().ok_or_else(unsupported_link)?;
    let mut addresses = (host, port)
        .to_socket_addrs()
        .map_err(|_| unreachable_link())?
        .peekable();
    if addresses.peek().is_none() {
        return Err(unreachable_link());
    }
    if !addresses.all(|a| allowed(a.ip())) {
        return Err(unsupported_link());
    }
    Ok(url)
}

fn is_media_type(value: &str) -> bool {
    let value = value.split(';').next().unwrap_or_default().trim();
    let value = value.to_ascii_lowercase();
    value.starts_with("video/")
        || matches!(
            value.as_str(),
            "application/vnd.apple.mpegurl"
                | "application/x-mpegurl"
                | "audio/mpegurl"
                | "audio/x-mpegurl"
                | "application/octet-stream"
                | "binary/octet-stream"
        )
}

/// Follows redirects itself, so every hop is checked, and returns the address
/// of the media. Its body is not read.
fn resolve_link(address: &str, allowed: fn(IpAddr) -> bool) -> Result<Url, ApiError> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(PROBE_TIMEOUT))
        .max_redirects(0)
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        // A proxy would resolve the name on its own.
        .proxy(None)
        .build()
        .into();
    let mut url = checked(address, allowed)?;
    for _ in 0..=MAX_REDIRECTS {
        let response = agent
            .get(url.as_str())
            .call()
            .map_err(|_| unreachable_link())?;
        let status = response.status();
        let header = |name: &str| response.headers().get(name)?.to_str().ok();
        if status.is_redirection() {
            let next = header("location")
                .and_then(|location| url.join(location).ok())
                .ok_or_else(unsupported_link)?;
            url = checked(next.as_str(), allowed)?;
        } else if !status.is_success() {
            return Err(unreachable_link());
        } else if header("content-type").is_some_and(is_media_type) {
            return Ok(url);
        } else {
            return Err(unsupported_link());
        }
    }
    Err(unsupported_link())
}

#[derive(Deserialize)]
struct Link {
    url: String,
}

async fn link(
    State(api): State<Api>,
    headers: HeaderMap,
    body: Body,
) -> Result<Json<Value>, ApiError> {
    let Link { url } = json_body(&headers, body)?;
    blocking(&api, move |api| {
        may_share(&api)?;
        let url = resolve_link(&url, api.link_policy)?;
        // The profile may have changed while the host answered.
        may_share(&api)?;
        api.tv
            .play_shared(Shared {
                origin: Origin::Link,
                title: format!("Link from {}", url.host_str().unwrap_or_default()),
                location: url.into(),
            })
            .map_err(ApiError::internal)?;
        published(&api);
        Ok(Json(json!({"state": "playing"})))
    })
    .await
}

fn too_large() -> ApiError {
    ApiError::new(
        StatusCode::PAYLOAD_TOO_LARGE,
        "upload_too_large",
        "The song is larger than 100 MiB.",
    )
}

fn unsupported_audio() -> ApiError {
    ApiError::new(
        StatusCode::UNSUPPORTED_MEDIA_TYPE,
        "unsupported_media_type",
        "Upload a supported audio file.",
    )
}

fn interrupted() -> ApiError {
    ApiError::new(
        StatusCode::BAD_REQUEST,
        "invalid_request",
        "The upload was interrupted.",
    )
}

/// The extension matching the content, for MP3, Ogg audio and PCM WAV.
fn audio_type(path: &Path) -> Option<&'static str> {
    let mut head = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(4096)
        .read_to_end(&mut head)
        .ok()?;
    let contains = |mark: &[u8]| head.windows(mark.len()).any(|w| w == mark);
    let extension = if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WAVE") {
        // Format 1 is PCM; 0xFFFE is its extensible form.
        let at = head.windows(4).position(|w| w == b"fmt ")? + 8;
        matches!(head.get(at..at + 2)?, [1, 0] | [0xFE, 0xFF]).then_some("wav")?
    } else if head.starts_with(b"OggS") {
        [b"vorbis".as_slice(), b"OpusHead", b"FLAC", b"Speex"]
            .into_iter()
            .any(contains)
            .then_some("ogg")?
    } else if head.starts_with(b"ID3")
        // An MPEG frame of layer III.
        || matches!(head.get(..2), Some([0xFF, b]) if b & 0xE6 == 0xE2)
    {
        "mp3"
    } else {
        return None;
    };
    Some(extension)
}

/// Removes partial and expired files, then the oldest until one more song of
/// the largest size fits.
pub fn clean(folder: &Path) {
    let mut kept: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let path = entry.path();
        let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        let expired = modified.elapsed().is_ok_and(|age| age >= EXPIRY);
        if expired || path.extension().is_some_and(|e| e == "part") {
            let _ = fs::remove_file(path);
        } else {
            kept.push((modified, metadata.len(), path));
        }
    }
    kept.sort();
    let mut total: u64 = kept.iter().map(|(_, size, _)| size).sum();
    let mut count = kept.len();
    for (_, size, path) in kept {
        if count < MAX_FILES && total + MAX_SONG <= MAX_TOTAL {
            break;
        }
        if fs::remove_file(path).is_ok() {
            total -= size;
            count -= 1;
        }
    }
}

/// Deletes the file unless it was kept: an upload can end at any await.
struct Partial(Option<PathBuf>);

impl Drop for Partial {
    fn drop(&mut self) {
        if let Some(path) = &self.0 {
            let _ = fs::remove_file(path);
        }
    }
}

/// The name shown for an upload, which never names a file on the TV.
fn label(name: Option<&str>) -> String {
    let name = name
        .and_then(|name| name.rsplit(['/', '\\']).next())
        .unwrap_or_default();
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let title: String = stem.chars().filter(|c| !c.is_control()).take(100).collect();
    if title.trim().is_empty() {
        "Song from a phone".into()
    } else {
        title
    }
}

/// Streams the `file` part into `partial` and returns its display name.
async fn receive(multipart: &mut Multipart, partial: &Path) -> Result<String, ApiError> {
    loop {
        let field = time::timeout(UPLOAD_IDLE, multipart.next_field())
            .await
            .map_err(|_| interrupted())?
            .map_err(|_| interrupted())?;
        let Some(mut field) = field else {
            return Err(ApiError::invalid_argument("Send the song as `file`."));
        };
        if field.name() != Some("file") {
            continue;
        }
        let title = label(field.file_name());
        let mut file = tokio::fs::File::create_new(partial)
            .await
            .map_err(ApiError::internal)?;
        let mut size = 0;
        loop {
            let chunk = time::timeout(UPLOAD_IDLE, field.chunk())
                .await
                .map_err(|_| interrupted())?
                .map_err(|_| interrupted())?;
            let Some(chunk) = chunk else { break };
            size += chunk.len() as u64;
            if size > MAX_SONG {
                return Err(too_large());
            }
            file.write_all(&chunk).await.map_err(ApiError::internal)?;
        }
        file.flush().await.map_err(ApiError::internal)?;
        return Ok(title);
    }
}

async fn song(
    State(api): State<Api>,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<Json<Value>, ApiError> {
    let mut multipart = multipart.map_err(|_| unsupported_audio())?;
    // Refused before the song is read.
    blocking(&api, |api| may_share(&api)).await?;
    let _one = api.upload.try_lock().map_err(|_| {
        ApiError::new(
            StatusCode::CONFLICT,
            "invalid_state",
            "Another song is being sent to the TV.",
        )
    })?;
    let folder = api.library.received_dir();
    let name = format!("{:032x}", rand::random::<u128>());
    let path = folder.join(format!("{name}.part"));
    blocking(&api, {
        let folder = folder.clone();
        move |_| {
            fs::create_dir_all(&folder).map_err(ApiError::internal)?;
            clean(&folder);
            Ok(())
        }
    })
    .await?;
    let partial = Partial(Some(path.clone()));
    let title = receive(&mut multipart, &path).await?;
    blocking(&api, move |api| {
        // The guard moves as a whole, not only the path inside it.
        let mut partial = partial;
        let extension = audio_type(&path).ok_or_else(unsupported_audio)?;
        let file = folder.join(format!("{name}.{extension}"));
        fs::rename(&path, &file).map_err(ApiError::internal)?;
        partial.0 = Some(file.clone());
        lofty::read_from_path(&file).map_err(|_| unsupported_audio())?;
        may_share(&api)?;
        api.tv
            .play_shared(Shared {
                origin: Origin::Upload,
                title,
                location: file.to_string_lossy().into_owned(),
            })
            .map_err(ApiError::internal)?;
        partial.0 = None;
        published(&api);
        Ok(Json(json!({"state": "playing"})))
    })
    .await
}

pub fn routes() -> Router<Api> {
    Router::new().route("/share/link", post(link)).route(
        "/share/song",
        // The size is checked while the song is written.
        post(song).layer(DefaultBodyLimit::disable()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_the_tv_itself_and_link_local_addresses() {
        for address in [
            "127.0.0.1",
            "::1",
            "0.0.0.0",
            "169.254.1.1",
            "fe80::1",
            "::ffff:127.0.0.1",
        ] {
            assert!(!public_or_local(address.parse().unwrap()), "{address}");
        }
        for address in ["192.168.1.20", "10.0.0.4", "93.184.216.34", "fd00::5"] {
            assert!(public_or_local(address.parse().unwrap()), "{address}");
        }
        for url in [
            "file:///etc/passwd",
            "smb://nas/film.mkv",
            "rtsp://host/x",
            "edl://a",
            "/etc/passwd",
            "http://user:secret@example.com/a.mp4",
            "http://localhost:8443/a.mp4",
        ] {
            assert!(checked(url, public_or_local).is_err(), "{url}");
        }
    }

    #[test]
    fn detects_the_three_formats_by_content() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("x");
        for (bytes, expected) in [
            (&b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0"[..], Some("wav")),
            (b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x55\0", None),
            (b"OggS....\x01vorbis", Some("ogg")),
            (b"OggS....\x80theora", None),
            (b"ID3\x04\0\0", Some("mp3")),
            (b"\xFF\xFB\x90\x00", Some("mp3")),
            (b"This is plain text.", None),
        ] {
            fs::write(&file, bytes).unwrap();
            assert_eq!(audio_type(&file), expected, "{bytes:?}");
        }
    }

    #[test]
    fn the_received_folder_stays_within_its_limits() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str, age: u64| {
            let file = fs::File::create(dir.path().join(name)).unwrap();
            file.set_modified(SystemTime::now() - Duration::from_secs(age))
                .unwrap();
            file
        };
        at("broken.part", 0);
        at("old.mp3", 25 * 60 * 60);
        // Sparse files: 450 MiB leave no room for one more song.
        at("first.mp3", 30).set_len(225 * 1024 * 1024).unwrap();
        at("second.mp3", 20).set_len(225 * 1024 * 1024).unwrap();
        clean(dir.path());
        let left: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left, ["second.mp3"]);
        for i in 0..30 {
            at(&format!("{i}.mp3"), 10);
        }
        clean(dir.path());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), MAX_FILES - 1);
    }

    #[test]
    fn labels_never_carry_a_path() {
        assert_eq!(label(Some("../../etc/My song.mp3")), "My song");
        assert_eq!(label(Some("C:\\x\\tune.ogg")), "tune");
        assert_eq!(label(None), "Song from a phone");
    }
}
