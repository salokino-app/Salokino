use std::path::Path;

use super::*;
use crate::{
    auth::{Auth, AuthError},
    library::{Library, watch},
    profiles::{self, Role},
};

/// An admin (1) and a viewer (2), with a rated, a restricted, an unrated and a
/// never recognised video in one source.
fn library() -> (tempfile::TempDir, Library) {
    let dir = tempfile::tempdir().unwrap();
    let library = Library::new(dir.path().join("library.db"));
    let mut conn = library.open().unwrap();
    profiles::create(&mut conn, "Alex", Role::Admin, Some("1234")).unwrap();
    profiles::create(&mut conn, "Kim", Role::Viewer, None).unwrap();
    conn.execute(
        "INSERT INTO source (name, path) VALUES ('Films', ?1)",
        [dir.path().to_str().unwrap()],
    )
    .unwrap();
    for (id, (name, age)) in [
        ("Kids.mp4", Some(Some(7))),
        ("Adults.mp4", Some(Some(16))),
        ("Unrated.mp4", Some(None::<u8>)),
        ("Unknown.mp4", None),
    ]
    .into_iter()
    .enumerate()
    {
        std::fs::write(dir.path().join(name), []).unwrap();
        conn.execute(
            "INSERT INTO media_file (id, source_id, path, kind, size_bytes, modified_at)
             VALUES (?1, 1, ?2, 'video', 0, '')",
            params![id as i64 + 1, name],
        )
        .unwrap();
        if let Some(age) = age {
            conn.execute(
                "INSERT INTO media_metadata (file_id, tmdb_id, media_type, title, age_rating)
                 VALUES (?1, ?1, 'movie', ?2, ?3)",
                params![id as i64 + 1, name, age],
            )
            .unwrap();
        }
    }
    (dir, library)
}

fn child(library: &Library, max_age_rating: u8) {
    let rules = Rules {
        max_age_rating,
        allow_explicit: false,
    };
    set(&mut library.open().unwrap(), 1, 2, rules, Some("2580")).unwrap();
}

fn path(dir: &Path, name: &str) -> String {
    dir.join(name).display().to_string()
}

#[test]
fn a_child_gets_only_rated_content_up_to_its_level() {
    let (dir, library) = library();
    child(&library, 12);
    let conn = library.open().unwrap();
    let access = Access::load(&conn, 2).unwrap();
    for (name, allowed) in [
        ("Kids.mp4", true),
        ("Adults.mp4", false),
        ("Unrated.mp4", false),
        ("Unknown.mp4", false),
        ("../elsewhere.mp4", false),
    ] {
        let path = path(dir.path(), name);
        assert_eq!(access.allows_path(&conn, &path).unwrap(), allowed, "{name}");
    }
    assert!(!access.allows(Content::Audio { explicit: true }));
    assert!(access.allows(Content::Audio { explicit: false }));
    let adult = Access::load(&conn, 1).unwrap();
    assert!(adult.allows(Content::Video(None)));
    let nobody = Access::load(&conn, 99).unwrap();
    assert!(!nobody.allows(Content::Audio { explicit: false }));
}

#[test]
fn direct_playback_of_restricted_media_is_refused_until_the_rules_change() {
    let (dir, library) = library();
    child(&library, 12);
    library.profile.set(2);
    for name in ["Adults.mp4", "Unrated.mp4", "Unknown.mp4", "/etc/passwd"] {
        let path = path(dir.path(), name);
        assert!(library.ensure_playable(&path).is_err(), "{name}");
        assert!(watch::Session::begin(&library, &path, false).is_err());
    }
    let adults = path(dir.path(), "Adults.mp4");
    // Read again at each request: a change of rules or profile applies at once.
    child(&library, 16);
    assert!(library.ensure_playable(&adults).is_ok());
    child(&library, 0);
    assert!(library.ensure_playable(&adults).is_err());
    remove(&mut library.open().unwrap(), 2).unwrap();
    assert!(library.ensure_playable(&adults).is_ok());
    child(&library, 0);
    library.profile.set(1);
    assert!(library.ensure_playable(&adults).is_ok());
}

#[test]
fn leaving_child_mode_needs_the_parental_pin_and_limits_wrong_tries() {
    let (_dir, library) = library();
    child(&library, 7);
    let conn = library.open().unwrap();
    let auth = Auth::default();
    assert_eq!(profiles::guard(&conn, Some(2)).unwrap(), Some(2));
    assert_eq!(profiles::guard(&conn, Some(1)).unwrap(), None);
    // Restarting does not leave child mode.
    profiles::remember_active(&conn, 2).unwrap();
    assert_eq!(profiles::guard(&conn, None).unwrap(), Some(2));

    let exit = |pin| auth.check_exit(&conn, 2, pin);
    let wrapped = |error| Err(AuthError::Exit(Box::new(error)));
    assert_eq!(exit(None), wrapped(AuthError::PinRequired));
    // The admin PIN is not the parental PIN.
    assert_eq!(exit(Some("1234")), wrapped(AuthError::PinIncorrect));
    for _ in 0..3 {
        assert_eq!(exit(Some("0000")), wrapped(AuthError::PinIncorrect));
    }
    assert_eq!(exit(Some("0000")), wrapped(AuthError::TooManyAttempts(60)));
    assert!(matches!(exit(Some("2580")), Err(AuthError::Exit(_))));
    assert_eq!(Auth::default().check_exit(&conn, 2, Some("2580")), Ok(()));
}

#[test]
fn rules_need_a_viewer_a_level_and_a_pin() {
    let (_dir, library) = library();
    let mut conn = library.open().unwrap();
    let rules = |max_age_rating| Rules {
        max_age_rating,
        allow_explicit: false,
    };
    assert!(set(&mut conn, 1, 1, rules(7), Some("2580")).is_err());
    assert!(set(&mut conn, 1, 2, rules(10), Some("2580")).is_err());
    assert!(set(&mut conn, 1, 2, rules(7), None).is_err());
    assert!(set(&mut conn, 1, 2, rules(7), Some("12")).is_err());
    set(&mut conn, 1, 2, rules(7), Some("2580")).unwrap();
    set(&mut conn, 1, 2, rules(12), None).unwrap();
    assert_eq!(
        profiles::find(&conn, 2).unwrap().unwrap().parental,
        Some(rules(12))
    );
    assert!(Auth::default().check_exit(&conn, 2, Some("2580")).is_ok());
}

#[test]
fn explicit_tracks_are_restricted_once_the_music_tables_exist() {
    let (dir, library) = library();
    child(&library, 7);
    let conn = library.open().unwrap();
    conn.execute_batch(
        "INSERT INTO media_file (id, source_id, path, kind, size_bytes, modified_at)
         VALUES (9, 1, 'song.mp3', 'audio', 0, '');
         CREATE TABLE IF NOT EXISTS album (id INTEGER PRIMARY KEY, is_explicit INTEGER);
         CREATE TABLE IF NOT EXISTS track
             (file_id INTEGER, album_id INTEGER, is_explicit INTEGER);
         INSERT INTO album VALUES (1, 0);
         INSERT INTO track VALUES (9, 1, 1);",
    )
    .unwrap();
    let access = Access::load(&conn, 2).unwrap();
    let song = path(dir.path(), "song.mp3");
    assert!(!access.allows_path(&conn, &song).unwrap());
    conn.execute("UPDATE track SET is_explicit = 0", [])
        .unwrap();
    assert!(access.allows_path(&conn, &song).unwrap());
}
