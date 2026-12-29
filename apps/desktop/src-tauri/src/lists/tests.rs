use std::path::PathBuf;

use super::*;
use crate::{
    library::Library,
    parental::{self, Rules},
    profiles::{self, Role},
};

/// An admin (1) and a viewer (2); files 1 (rated 7), 2 (rated 18) and the
/// series 5 with episode 3 (rated 12).
fn library() -> (tempfile::TempDir, Library) {
    let dir = tempfile::tempdir().unwrap();
    let library = Library::new(dir.path().join("library.db"));
    let mut conn = library.open().unwrap();
    for name in ["Alex", "Kim"] {
        profiles::create(&mut conn, name, Role::Viewer, Some("1234")).unwrap();
    }
    conn.execute(
        "INSERT INTO source (name, path) VALUES ('All', ?1)",
        [dir.path().to_str().unwrap()],
    )
    .unwrap();
    for (id, kind, age) in [(1, "movie", 7), (2, "movie", 18), (3, "episode", 12)] {
        let name = format!("{id}.mp4");
        std::fs::write(dir.path().join(&name), []).unwrap();
        conn.execute(
            "INSERT INTO media_file (id, source_id, path, kind, size_bytes, modified_at)
             VALUES (?1, 1, ?2, 'video', 0, '')",
            params![id, name],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO media_metadata (file_id, tmdb_id, media_type, title, age_rating)
             VALUES (?1, ?1, ?2, 'Title ' || ?1, ?3)",
            params![id, kind, age],
        )
        .unwrap();
    }
    conn.execute_batch(
        r#"INSERT INTO tmdb_response VALUES
           ('http://x/tv/5/season/1/episode/1', '{"id":3}'),
           ('http://x/tv/5?append_to_response=content_ratings', '{"name":"Atlas"}');"#,
    )
    .unwrap();
    (dir, library)
}

fn media(media_kind: MediaKind, media_id: i64) -> MediaRef {
    MediaRef {
        media_kind,
        media_id,
    }
}

fn film(id: i64) -> MediaRef {
    media(MediaKind::Film, id)
}

fn summary(items: &[Item]) -> Vec<(i64, Status, Option<&str>)> {
    items
        .iter()
        .map(|i| (i.media.media_id, i.status, i.title.as_deref()))
        .collect()
}

#[test]
fn favourites_are_kept_once_per_profile_across_restarts() {
    let (dir, library) = library();
    let conn = library.open().unwrap();
    set_favourite(&conn, 1, film(1), true).unwrap();
    set_favourite(&conn, 1, film(1), true).unwrap();
    set_favourite(&conn, 1, media(MediaKind::Series, 5), true).unwrap();
    assert!(set_favourite(&conn, 1, film(99), true).is_err());
    let conn = Library::new(dir.path().join("library.db")).open().unwrap();
    assert_eq!(
        summary(&favourites(&conn, 1).unwrap()),
        [
            (5, Status::Available, Some("Atlas")),
            (1, Status::Available, Some("Title 1"))
        ]
    );
    assert!(favourites(&conn, 2).unwrap().is_empty());
    set_favourite(&conn, 2, film(1), false).unwrap();
    assert_eq!(favourites(&conn, 1).unwrap().len(), 2);
    set_favourite(&conn, 1, film(1), false).unwrap();
    assert_eq!(favourites(&conn, 1).unwrap().len(), 1);
}

#[test]
fn playlists_keep_their_order_and_allow_duplicates() {
    let (dir, library) = library();
    let mut conn = library.open().unwrap();
    let list = create_playlist(&conn, 1, " Evening ").unwrap();
    assert!(create_playlist(&conn, 1, "evening").is_err());
    assert!(create_playlist(&conn, 1, " ").is_err());
    create_playlist(&conn, 2, "Evening").unwrap();
    for id in [1, 2, 1] {
        add_entry(&conn, 1, list, film(id)).unwrap();
    }
    assert!(add_entry(&conn, 1, list, media(MediaKind::Series, 5)).is_err());
    let ids = |conn: &Connection| -> Vec<(i64, i64)> {
        entries(conn, 1, list)
            .unwrap()
            .iter()
            .map(|e| (e.entry_id, e.item.media.media_id))
            .collect()
    };
    let [first, second, third] = ids(&conn)[..] else {
        panic!("three entries");
    };
    move_entry(&mut conn, 1, list, third.0, 0).unwrap();
    assert_eq!(ids(&conn), [third, first, second]);
    assert!(move_entry(&mut conn, 1, list, third.0, 3).is_err());
    remove_entry(&mut conn, 1, list, first.0).unwrap();
    add_entry(&conn, 1, list, film(2)).unwrap();
    let conn = Library::new(dir.path().join("library.db")).open().unwrap();
    assert_eq!(ids(&conn)[..2], [third, second]);
    rename_playlist(&conn, 1, list, "Night").unwrap();
    assert_eq!(playlists(&conn, 1).unwrap()[0].name, "Night");
    assert_eq!(playlists(&conn, 1).unwrap()[0].entries, 3);
    delete_playlist(&conn, 1, list).unwrap();
    assert!(entries(&conn, 1, list).is_err());
}

#[test]
fn another_profile_cannot_touch_a_playlist() {
    let (_dir, library) = library();
    let mut conn = library.open().unwrap();
    let list = create_playlist(&conn, 1, "Mine").unwrap();
    add_entry(&conn, 1, list, film(1)).unwrap();
    let entry = entries(&conn, 1, list).unwrap()[0].entry_id;
    assert!(playlists(&conn, 2).unwrap().is_empty());
    assert!(entries(&conn, 2, list).is_err());
    assert!(add_entry(&conn, 2, list, film(1)).is_err());
    assert!(remove_entry(&mut conn, 2, list, entry).is_err());
    assert!(rename_playlist(&conn, 2, list, "Theirs").is_err());
    assert!(delete_playlist(&conn, 2, list).is_err());
}

#[test]
fn restricted_and_missing_entries_are_shown_without_being_playable() {
    let (dir, library) = library();
    let mut conn = library.open().unwrap();
    let list = create_playlist(&conn, 2, "Mine").unwrap();
    for id in [1, 2] {
        add_entry(&conn, 2, list, film(id)).unwrap();
        set_favourite(&conn, 2, film(id), true).unwrap();
    }
    set_favourite(&conn, 2, media(MediaKind::Series, 5), true).unwrap();
    let rules = Rules {
        max_age_rating: 7,
        allow_explicit: false,
    };
    parental::set(&mut conn, 1, 2, rules, Some("2580")).unwrap();
    let items: Vec<Item> = entries(&conn, 2, list)
        .unwrap()
        .into_iter()
        .map(|e| e.item)
        .collect();
    assert_eq!(
        summary(&items),
        [
            (1, Status::Available, Some("Title 1")),
            (2, Status::Restricted, None)
        ]
    );
    assert_eq!(items[1].path, None);
    assert_eq!(favourites(&conn, 2).unwrap()[0].status, Status::Restricted);
    assert!(add_entry(&conn, 2, list, film(2)).is_err());
    assert!(set_favourite(&conn, 2, film(3), true).is_err());

    std::fs::remove_file(PathBuf::from(dir.path()).join("1.mp4")).unwrap();
    assert_eq!(
        entries(&conn, 2, list).unwrap()[0].item.status,
        Status::Unavailable
    );
    // A removed file takes its references along: ids can be given out again.
    conn.execute("DELETE FROM media_file WHERE id IN (1, 3)", [])
        .unwrap();
    assert_eq!(entries(&conn, 2, list).unwrap().len(), 1);
    let left = favourites(&conn, 2).unwrap();
    assert_eq!(
        summary(&left),
        [(5, Status::Missing, None), (2, Status::Restricted, None)]
    );
}

#[test]
fn the_watchlist_keeps_one_entry_per_profile_and_leaves_other_lists_alone() {
    let (dir, library) = library();
    let mut conn = library.open().unwrap();
    let series = media(MediaKind::Series, 5);
    for media in [film(1), film(1), series] {
        set_watchlisted(&conn, 2, media, true).unwrap();
    }
    assert!(set_watchlisted(&conn, 2, media(MediaKind::Episode, 3), true).is_err());
    set_favourite(&conn, 2, film(1), true).unwrap();
    let conn2 = Library::new(dir.path().join("library.db")).open().unwrap();
    assert_eq!(watchlist(&conn2, 2).unwrap().len(), 2);
    assert!(watchlist(&conn2, 1).unwrap().is_empty());
    set_watchlisted(&conn, 2, film(1), false).unwrap();
    assert_eq!(favourites(&conn, 2).unwrap().len(), 1);
    assert!(dir.path().join("1.mp4").is_file());

    std::fs::remove_file(dir.path().join("3.mp4")).unwrap();
    assert_eq!(watchlist(&conn, 2).unwrap()[0].status, Status::Unavailable);
    let rules = Rules {
        max_age_rating: 7,
        allow_explicit: false,
    };
    parental::set(&mut conn, 1, 2, rules, Some("2580")).unwrap();
    assert_eq!(watchlist(&conn, 2).unwrap()[0].status, Status::Restricted);
}
