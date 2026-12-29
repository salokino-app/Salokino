//! Forged commands for music and podcasts: a child profile without explicit
//! content calls them directly, then the profile is switched.

use std::path::Path;

use rusqlite::params;
use serde_json::{Value, json};
use tauri::{
    Manager, WebviewWindow,
    ipc::{CallbackFn, InvokeBody, InvokeResponseBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets},
    webview::InvokeRequest,
};

use super::{Rules, set};
use crate::{
    library::{self, Library},
    lists,
    profiles::{self, Role},
};

const CLEAN_COVER: &str = "c000000000000000000000000000000000000000000000000000000000000000";
const EXPLICIT_COVER: &str = "e000000000000000000000000000000000000000000000000000000000000000";
const SHOW_COVER: &str = "a000000000000000000000000000000000000000000000000000000000000000";

/// An admin (1) and a child (2). Track 1 is clean, track 2 explicit; podcast 1
/// is clean with a clean (1) and an explicit (2) episode, podcast 2 is explicit
/// with an unflagged episode (3).
pub(crate) fn audio_library(dir: &Path) -> Library {
    let library = Library::new(dir.join("library.db"));
    let mut conn = library.open().unwrap();
    profiles::create(&mut conn, "Alex", Role::Admin, Some("1234")).unwrap();
    profiles::create(&mut conn, "Kim", Role::Viewer, None).unwrap();
    let rules = Rules {
        max_age_rating: 12,
        allow_explicit: false,
    };
    set(&mut conn, 1, 2, rules, Some("2580")).unwrap();
    conn.execute(
        "INSERT INTO source (name, path) VALUES ('Music', ?1)",
        [dir.to_str().unwrap()],
    )
    .unwrap();
    std::fs::create_dir(dir.join("images")).unwrap();
    for key in [CLEAN_COVER, EXPLICIT_COVER, SHOW_COVER] {
        std::fs::write(dir.join("images").join(key), b"picture").unwrap();
        conn.execute(
            "INSERT INTO image_cache VALUES (?1, ?1, 'image/png', 7, '', 'embedded', '')",
            [key],
        )
        .unwrap();
    }
    for (id, name, cover, explicit) in [
        (1, "clean", CLEAN_COVER, false),
        (2, "rude", EXPLICIT_COVER, true),
    ] {
        let file = format!("{name}.wav");
        std::fs::write(dir.join(&file), []).unwrap();
        std::fs::write(dir.join(format!("{name}.lrc")), "words").unwrap();
        conn.execute(
            "INSERT INTO media_file (id, source_id, path, kind, size_bytes, modified_at)
             VALUES (?1, 1, ?2, 'audio', 0, '')",
            params![id, file],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO artist (id, name, sort_name) VALUES (?1, ?2, ?2)",
            params![id, name],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO album (id, artist_id, title, sort_title, is_explicit, cover_image_key)
             VALUES (?1, ?1, ?2, ?2, ?3, ?4)",
            params![id, name, explicit, cover],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO track (id, file_id, album_id, artist_id, title, sort_title,
                 is_explicit, file_modified_at)
             VALUES (?1, ?1, ?1, ?1, ?2, ?2, ?3, '')",
            params![id, name, explicit],
        )
        .unwrap();
    }
    for (id, explicit) in [(1, false), (2, true)] {
        conn.execute(
            "INSERT INTO podcast (id, title, sort_title, feed_url, is_explicit, cover_image_key)
             VALUES (?1, 'Show ' || ?1, ?1, 'https://example.org/' || ?1, ?2, ?3)",
            params![id, explicit, (id == 1).then_some(SHOW_COVER)],
        )
        .unwrap();
    }
    for (id, podcast, explicit) in [(1, 1, false), (2, 1, true), (3, 2, false)] {
        conn.execute(
            "INSERT INTO podcast_episode (id, podcast_id, guid, title, sort_title,
                 enclosure_url, is_explicit)
             VALUES (?1, ?2, ?1, 'Episode ' || ?1, ?1, 'https://example.org/e.mp3', ?3)",
            params![id, podcast, explicit],
        )
        .unwrap();
    }
    library
}

fn invoke(
    window: &WebviewWindow<MockRuntime>,
    cmd: &str,
    body: Value,
) -> Result<InvokeResponseBody, Value> {
    let url = if cfg!(windows) {
        "http://tauri.localhost"
    } else {
        "tauri://localhost"
    };
    get_ipc_response(
        window,
        InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: url.parse().unwrap(),
            body: InvokeBody::Json(body),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    )
}

fn ids(window: &WebviewWindow<MockRuntime>, cmd: &str, body: Value) -> Vec<i64> {
    let response: Value = invoke(window, cmd, body).unwrap().deserialize().unwrap();
    response
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_i64().unwrap())
        .collect()
}

#[test]
fn a_child_gets_no_explicit_music_or_podcasts_until_the_profile_changes() {
    let dir = tempfile::tempdir().unwrap();
    let library = audio_library(dir.path());
    let app = mock_builder()
        .manage(library.clone())
        .invoke_handler(tauri::generate_handler![
            library::music::music_tracks,
            library::music::lyrics::music_lyrics,
            library::images::library_image,
            library::podcasts::podcast_list,
            library::podcasts::podcast_episodes,
            lists::commands::favourite_set,
        ])
        .build(mock_context(noop_assets()))
        .unwrap();
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let lyrics = |track: i64| -> Value {
        invoke(&window, "music_lyrics", json!({"trackId": track}))
            .unwrap()
            .deserialize()
            .unwrap()
    };
    let cover = |key: &str| invoke(&window, "library_image", json!({"key": key})).is_ok();
    let keep = |kind: &str, id: i64| {
        let body = json!({"media": {"mediaKind": kind, "mediaId": id}, "favourite": true});
        invoke(&window, "favourite_set", body).is_ok()
    };
    assert!(invoke(&window, "music_tracks", json!({})).is_err());

    app.state::<Library>().profile.set(2);
    assert_eq!(ids(&window, "music_tracks", json!({})), [1]);
    assert_eq!(
        ids(&window, "music_tracks", json!({"text": "rude"})),
        [0i64; 0]
    );
    assert!(lyrics(2).is_null());
    assert!(!lyrics(1).is_null());
    assert!(cover(CLEAN_COVER) && cover(SHOW_COVER));
    assert!(!cover(EXPLICIT_COVER));
    assert_eq!(ids(&window, "podcast_list", json!({})), [1]);
    assert_eq!(
        ids(&window, "podcast_episodes", json!({"podcastId": 1})),
        [1]
    );
    assert_eq!(
        ids(&window, "podcast_episodes", json!({"podcastId": 2})),
        [0i64; 0]
    );
    assert!(keep("track", 1) && !keep("track", 2));

    app.state::<Library>().profile.set(1);
    assert_eq!(ids(&window, "music_tracks", json!({})), [1, 2]);
    assert!(!lyrics(2).is_null());
    assert!(cover(EXPLICIT_COVER));
    assert_eq!(ids(&window, "podcast_list", json!({})), [1, 2]);
    assert_eq!(
        ids(&window, "podcast_episodes", json!({"podcastId": 2})),
        [3]
    );
}
