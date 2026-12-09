use super::*;
use crate::library::{Library, insert_source, list_media, recognise_source, scan};
use std::collections::HashSet;
use std::sync::Mutex;
use ureq::{
    Body, SendBody,
    http::{Request, Response},
    middleware::MiddlewareNext,
};
use wiremock::{
    Match,
    matchers::{method, path, query_param},
};

// Match the actual outgoing requests in the HTTP middleware, before opening a socket.
fn fixture_client(
    reply: impl Fn(&wiremock::Request) -> std::result::Result<Vec<u8>, ureq::Error>
    + Send
    + Sync
    + 'static,
) -> Client {
    let mut client = Client::with_key(Some("fixture-key")).unwrap();
    client.agent = ureq::Agent::config_builder()
        .middleware(move |request: Request<SendBody>, _: MiddlewareNext| {
            let (parts, _) = request.into_parts();
            let request = wiremock::Request {
                url: Url::parse(&parts.uri.to_string()).unwrap(),
                method: parts.method,
                headers: parts.headers,
                body: vec![],
            };
            assert!(method("GET").matches(&request));
            if request.url.host_str() == Some("api.themoviedb.org") {
                assert!(query_param("api_key", "fixture-key").matches(&request));
            } else {
                assert_eq!(request.url.host_str(), Some("image.tmdb.org"));
                assert!(request.url.query().is_none());
            }
            Ok(Response::new(Body::builder().data(reply(&request)?)))
        })
        .build()
        .into();
    client
}

#[test]
fn missing_or_blank_key_skips_recognition() {
    assert!(Client::with_key(None).is_none());
    assert!(Client::with_key(Some("  ")).is_none());
}

#[test]
fn maps_age_bands_and_leaves_unknown_certifications_unrated() {
    for (country, label, expected) in [
        ("US", "G", Some(0)),
        ("US", "PG", Some(7)),
        ("US", "PG-13", Some(12)),
        ("US", "R", Some(16)),
        ("US", "NC-17", Some(18)),
        ("DE", "6", Some(7)),
        ("US", "NR", None),
        ("GB", "R", None),
    ] {
        assert_eq!(age_rating(country, label), expected);
    }
}

fn scanned(names: &[&str]) -> (tempfile::TempDir, Library, i64) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("videos");
    fs::create_dir(&root).unwrap();
    for name in names {
        fs::write(root.join(name), b"video").unwrap();
    }
    let library = Library::new(dir.path().join("library.db"));
    let mut conn = library.open().unwrap();
    let id = insert_source(&conn, "Videos", root.to_str().unwrap()).unwrap();
    scan::scan_source(&mut conn, id, &mut |_| {}).unwrap();
    (dir, library, id)
}

#[test]
fn recognises_movies_and_episodes_and_reuses_the_cache_on_rescan() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/tmdb.json")).unwrap();
    let seen = Mutex::new(HashSet::new());
    let mut client = fixture_client(move |req| {
        assert!(
            seen.lock().unwrap().insert(req.url.clone()),
            "duplicate download"
        );
        let body = if path("/3/search/movie").matches(req) {
            if query_param("query", "Unlisted").matches(req) {
                return Ok(br#"{"results":[]}"#.to_vec());
            }
            assert!(
                query_param("year", "1986").matches(req)
                    && query_param("query", "Aliens").matches(req)
            );
            "movie_search"
        } else if path("/3/movie/679").matches(req) {
            assert!(query_param("append_to_response", "release_dates").matches(req));
            "movie"
        } else if path("/3/search/tv").matches(req) {
            assert!(query_param("query", "Game of Thrones").matches(req));
            "series_search"
        } else if path("/3/tv/1399").matches(req) {
            assert!(query_param("append_to_response", "content_ratings").matches(req));
            "series"
        } else if path("/3/tv/1399/season/1/episode/1").matches(req) {
            "episode"
        } else {
            assert!(matches!(
                req.url.path(),
                "/t/p/w342/r1x5JGpyqZU8PYhbs4UcrO1Xb6x.jpg"
                    | "/t/p/w342/7WUHnWGx5OO145IRxPDUkQSh4C7.jpg"
            ));
            return Ok(b"poster".to_vec());
        };
        Ok(serde_json::to_vec(&fixture[body]).unwrap())
    });
    let (_dir, library, id) = scanned(&[
        "Aliens (1986).mkv",
        "Game.of.Thrones.S01E01.mkv",
        "Camcorder.mp4",
        "Unlisted (2003).mp4",
    ]);
    recognise_source(&library, id, "FR", &mut client).unwrap();
    let library = Library::new(library.db_path.as_ref().clone());
    scan::scan_source(&mut library.open().unwrap(), id, &mut |_| {}).unwrap();
    let mut offline = fixture_client(|_| panic!("unexpected download after restart"));
    recognise_source(&library, id, "FR", &mut offline).unwrap();
    let items = list_media(&library, Some("video".into())).unwrap();
    assert_eq!(items.len(), 4);
    assert_eq!(items[3].title, "Unlisted (2003).mp4");
    assert_eq!(items[0].title, "Aliens");
    assert_eq!(items[0].age_rating, Some(12));
    assert_eq!(items[2].age_rating, Some(18));
    assert_eq!(items[0].year, Some(1986));
    assert_eq!(items[0].certification.as_deref(), Some("12"));
    assert_eq!(items[0].certification_region.as_deref(), Some("FR"));
    assert_eq!(
        fs::read(items[0].poster_path.as_ref().unwrap()).unwrap(),
        b"poster"
    );
    assert_eq!(items[1].title, "Camcorder.mp4");
    assert!(items[1].summary.is_none());
    assert_eq!(items[2].title, "Game of Thrones S01E01 · Winter Is Coming");
    assert_eq!(items[2].year, Some(2011));
    assert_eq!(items[2].certification_region.as_deref(), Some("US"));
    assert_eq!(items[2].certification.as_deref(), Some("TV-MA"));
    assert_eq!(
        items[2].summary.as_deref(),
        Some("Jon Arryn, the Hand of the King, is dead.")
    );
    let conn = library.open().unwrap();
    let leaked: i64 = conn
        .query_row(
            "SELECT count(*) FROM tmdb_response WHERE request LIKE '%fixture-key%'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(leaked, 0);
}

#[test]
fn service_failure_keeps_the_scanned_file_and_can_be_retried() {
    let mut client = fixture_client(|_| Err(ureq::Error::StatusCode(429)));
    let (_dir, library, id) = scanned(&["Arrival (2016).mkv"]);
    assert!(recognise_source(&library, id, "US", &mut client).is_err());
    assert_eq!(
        list_media(&library, None).unwrap()[0].title,
        "Arrival (2016).mkv"
    );
    let cached: i64 = library
        .open()
        .unwrap()
        .query_row("SELECT count(*) FROM tmdb_response", [], |r| r.get(0))
        .unwrap();
    assert_eq!(cached, 0);

    let mut retry = fixture_client(|_| Ok(br#"{"results":[]}"#.to_vec()));
    recognise_source(&library, id, "US", &mut retry).unwrap();
}

#[test]
fn poster_timeout_preserves_text_and_retries_only_the_image() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/tmdb.json")).unwrap();
    let mut client = fixture_client(move |req| {
        let body = match req.url.path() {
            "/3/search/movie" => &fixture["movie_search"],
            "/3/movie/679" => &fixture["movie"],
            "/t/p/w342/r1x5JGpyqZU8PYhbs4UcrO1Xb6x.jpg" => {
                return Err(ureq::Error::Timeout(ureq::Timeout::Global));
            }
            path => panic!("unexpected request: {path}"),
        };
        Ok(serde_json::to_vec(body).unwrap())
    });
    let (_dir, library, id) = scanned(&["Aliens (1986).mkv"]);
    assert!(recognise_source(&library, id, "US", &mut client).is_err());
    let movie = list_media(&library, None).unwrap().pop().unwrap();
    assert_eq!(movie.title, "Aliens");
    assert!(movie.poster_path.is_none());
    let mut retry = fixture_client(|req| {
        assert!(path("/t/p/w342/r1x5JGpyqZU8PYhbs4UcrO1Xb6x.jpg").matches(req));
        Ok(b"poster".to_vec())
    });
    recognise_source(&library, id, "US", &mut retry).unwrap();
    let movie = list_media(&library, None).unwrap().pop().unwrap();
    assert_eq!(fs::read(movie.poster_path.unwrap()).unwrap(), b"poster");
}
