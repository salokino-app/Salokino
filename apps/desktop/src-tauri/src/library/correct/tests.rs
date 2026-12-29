//! Ambiguous names, no result and persisted corrections, against a mock TMDB.
//! The file names come from the demo library's odd names.

use std::fs;

use serde_json::{Value, json};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path, query_param},
};

use super::*;
use crate::{
    library::{insert_source, list_media, recognise_source, scan},
    profiles::{self, Role},
};

const AMBIGUOUS: &str = "Big.Buck.Bunny.2008.1080p.mp4";
const NO_RESULT: &str = "VID_20240101_123456.mp4";
const EPISODE: &str = "Caminandes - 1x02 - again.mp4";

struct Api {
    rt: tokio::runtime::Runtime,
    server: MockServer,
}

impl Api {
    fn start() -> Self {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let server = rt.block_on(MockServer::start());
        Self { rt, server }
    }

    fn get(&self, route: &str, query: &[(&str, &str)], body: Value) {
        let mut mock = Mock::given(method("GET")).and(path(format!("/3{route}")));
        for (key, value) in query {
            mock = mock.and(query_param(*key, *value));
        }
        let mock = mock.respond_with(ResponseTemplate::new(200).set_body_json(body));
        self.rt.block_on(mock.mount(&self.server));
    }

    fn client(&self) -> tmdb::Client {
        let uri = self.server.uri();
        tmdb::Client::with_base_urls(Some("key"), &format!("{uri}/3"), &uri).unwrap()
    }
}

fn movie(id: i64, title: &str, year: &str, certification: &str) -> Value {
    json!({"id": id, "title": title, "release_date": year, "overview": "A rabbit.",
           "release_dates": {"results": [{"iso_3166_1": "US",
               "release_dates": [{"certification": certification}]}]}})
}

/// A scanned source holding the three odd names, and an admin (id 1).
fn library() -> (tempfile::TempDir, Library, i64) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("videos");
    fs::create_dir(&root).unwrap();
    for name in [AMBIGUOUS, NO_RESULT, EPISODE] {
        fs::write(root.join(name), b"video").unwrap();
    }
    let library = Library::new(dir.path().join("library.db"));
    let mut conn = library.open().unwrap();
    profiles::create(&mut conn, "Alex", Role::Admin, Some("1234")).unwrap();
    let source = insert_source(&conn, "Videos", root.to_str().unwrap()).unwrap();
    scan::scan_source(&mut conn, source, &mut |_| {}).unwrap();
    (dir, library, source)
}

fn id(conn: &Connection, name: &str) -> i64 {
    conn.query_row("SELECT id FROM media_file WHERE path = ?1", [name], |r| {
        r.get(0)
    })
    .unwrap()
}

fn title(library: &Library, id: i64) -> String {
    list_media(library, None)
        .unwrap()
        .into_iter()
        .find(|m| m.id == id)
        .unwrap()
        .title
}

#[test]
fn a_search_returns_every_candidate_or_none() {
    let api = Api::start();
    api.get(
        "/search/movie",
        &[("query", "Big Buck Bunny")],
        json!({"results": [
            {"id": 1, "title": "Big Buck Bunny", "release_date": "2008-04-10"},
            {"id": 2, "title": "Big Buck Bunny", "release_date": ""}]}),
    );
    api.get(
        "/search/movie",
        &[("query", "VID 20240101 123456")],
        json!({"results": []}),
    );
    let (_dir, library, _) = library();
    let conn = library.open().unwrap();
    let file = id(&conn, AMBIGUOUS);
    assert_eq!(get(&conn, file, true).unwrap().provenance, None);
    let mut client = api.client();
    let found = client
        .candidates(&conn, Catalogue::Movie, "Big Buck Bunny", None)
        .unwrap();
    assert_eq!(
        found
            .iter()
            .map(|c| (c.tmdb_id, c.year))
            .collect::<Vec<_>>(),
        [(1, Some(2008)), (2, None)]
    );
    let guess = get(&conn, id(&conn, NO_RESULT), true).unwrap().search_title;
    assert!(
        client
            .candidates(&conn, Catalogue::Movie, &guess, None)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_chosen_match_and_typed_values_survive_restart_rescan_and_refresh() {
    let api = Api::start();
    api.get("/movie/2", &[], movie(2, "Bunny", "2008-04-10", "G"));
    api.get(
        "/tv/7",
        &[],
        json!({"id": 7, "name": "Caminandes",
               "content_ratings": {"results": [{"iso_3166_1": "US", "rating": "TV-G"}]}}),
    );
    api.get(
        "/tv/7/season/1/episode/3",
        &[],
        json!({"id": 73, "name": "Llamigos"}),
    );
    // What recognition would find for the episode's file name.
    api.get(
        "/search/tv",
        &[],
        json!({"results": [{"id": 9, "name": "Caminandes"}]}),
    );
    let (dir, library, source) = library();
    let mut conn = library.open().unwrap();
    let posters = dir.path().join("posters");
    let mut client = api.client();
    let (film, episode, clip) = (
        id(&conn, AMBIGUOUS),
        id(&conn, EPISODE),
        id(&conn, NO_RESULT),
    );
    choose(&conn, &mut client, &posters, 1, film, 2, None, "US").unwrap();
    choose(
        &conn,
        &mut client,
        &posters,
        1,
        episode,
        7,
        Some((1, 3)),
        "US",
    )
    .unwrap();
    let typed = |title: &str, age_rating| Edit {
        title: title.into(),
        year: Some(2008),
        summary: Some("A rabbit.".into()),
        age_rating,
    };
    save(&mut conn, 1, film, typed("Bunny", Some(12))).unwrap();
    save(&mut conn, 1, clip, typed("Holiday", None)).unwrap();
    assert!(save(&mut conn, 1, clip, typed(" ", None)).is_err());
    assert!(save(&mut conn, 1, clip, typed("x", Some(10))).is_err());

    // Restart, rescan, and a provider refresh with an empty cache.
    let library = Library::new(dir.path().join("library.db"));
    let mut conn = library.open().unwrap();
    scan::scan_source(&mut conn, source, &mut |_| {}).unwrap();
    conn.execute(
        "DELETE FROM tmdb_response WHERE request LIKE '%/search/%'",
        [],
    )
    .unwrap();
    recognise_source(&library, source, "US", &mut client).unwrap();

    assert_eq!(title(&library, film), "Bunny");
    assert_eq!(title(&library, clip), "Holiday");
    assert_eq!(title(&library, episode), "Caminandes S01E03 · Llamigos");
    let film_info = get(&conn, film, true).unwrap();
    assert_eq!(film_info.age_rating, Some(12));
    assert_eq!(film_info.certification, None);
    assert_eq!(film_info.edited, ["age rating"]);
    assert_eq!(
        film_info.provenance,
        Some("Information from TMDB, edited by an admin")
    );
    assert_eq!(
        get(&conn, clip, true).unwrap().provenance,
        Some("Information entered by an admin")
    );
    assert_eq!(
        get(&conn, episode, true).unwrap().provenance,
        Some("Information from TMDB, match chosen by an admin")
    );

    // Giving the correction up brings recognition back.
    reset(&conn, Some(&mut client), &posters, clip, "US").unwrap();
    assert!(!get(&conn, clip, true).unwrap().corrected);
    assert_eq!(title(&library, clip), NO_RESULT);
}

#[test]
fn an_unknown_episode_is_reported_and_nothing_is_recorded() {
    let api = Api::start();
    api.get("/tv/7", &[], json!({"id": 7, "name": "Caminandes"}));
    let (dir, library, _) = library();
    let conn = library.open().unwrap();
    let file = id(&conn, EPISODE);
    let error = choose(
        &conn,
        &mut api.client(),
        &dir.path().join("posters"),
        1,
        file,
        7,
        Some((9, 9)),
        "US",
    )
    .unwrap_err();
    assert_eq!(error, "TMDB has no such title or episode.");
    assert!(!get(&conn, file, true).unwrap().corrected);
}
