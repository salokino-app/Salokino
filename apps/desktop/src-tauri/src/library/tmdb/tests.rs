use super::*;
use crate::library::{Library, insert_source, list_media, recognise_source, scan};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path, query_param, query_param_is_missing},
};

const POSTER: &str = "/t/p/w342/r1x5JGpyqZU8PYhbs4UcrO1Xb6x.jpg";
const SERIES_POSTER: &str = "/t/p/w342/7WUHnWGx5OO145IRxPDUkQSh4C7.jpg";

/// A real wiremock server. The blocking ureq calls run on the test thread
/// while the server answers from its own thread.
struct Api {
    rt: tokio::runtime::Runtime,
    server: MockServer,
    fixture: serde_json::Value,
}

impl Api {
    fn start() -> Self {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let server = rt.block_on(MockServer::start());
        let fixture =
            serde_json::from_str(include_str!("../../../tests/fixtures/tmdb.json")).unwrap();
        Self {
            rt,
            server,
            fixture,
        }
    }

    fn client(&self) -> Client {
        let uri = self.server.uri();
        Client::with_base_urls(
            Some("fixture-key"),
            &format!("{uri}/3"),
            &format!("{uri}/t/p/w342"),
        )
        .unwrap()
    }

    fn mount(&self, mock: Mock) {
        self.rt.block_on(mock.mount(&self.server));
    }

    /// Serves a recorded fixture for one GET, checking the API key and the call count.
    fn json(&self, route: &str, query: &[(&str, &str)], body: &str, calls: u64) {
        let mut mock = Mock::given(method("GET"))
            .and(path(format!("/3{route}")))
            .and(query_param("api_key", "fixture-key"));
        for (k, v) in query {
            mock = mock.and(query_param(*k, *v));
        }
        let body = self.fixture[body].clone();
        self.mount(
            mock.respond_with(ResponseTemplate::new(200).set_body_json(body))
                .expect(calls),
        );
    }

    fn empty_search(&self, route: &str, query: &[(&str, &str)], calls: u64) {
        let mut mock = Mock::given(method("GET")).and(path(format!("/3{route}")));
        for (k, v) in query {
            mock = mock.and(query_param(*k, *v));
        }
        self.mount(
            mock.respond_with(
                ResponseTemplate::new(200).set_body_raw(r#"{"results":[]}"#, "application/json"),
            )
            .expect(calls),
        );
    }

    fn image(&self, route: &str, response: ResponseTemplate, calls: u64) {
        self.mount(
            Mock::given(method("GET"))
                .and(path(route))
                .and(query_param_is_missing("api_key"))
                .respond_with(response)
                .expect(calls),
        );
    }

    /// Checks the expectations so far, then forgets the mocks.
    fn verify_and_reset(&self) {
        self.rt.block_on(async {
            self.server.verify().await;
            self.server.reset().await;
        });
    }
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
    let api = Api::start();
    // expect(1): the rescan after a restart must be served from the cache.
    api.json(
        "/search/movie",
        &[("query", "Aliens"), ("year", "1986")],
        "movie_search",
        1,
    );
    api.json(
        "/movie/679",
        &[("append_to_response", "release_dates")],
        "movie",
        1,
    );
    api.empty_search(
        "/search/movie",
        &[("query", "Unlisted"), ("year", "2003")],
        1,
    );
    api.json(
        "/search/tv",
        &[("query", "Game of Thrones")],
        "series_search",
        1,
    );
    api.json(
        "/tv/1399",
        &[("append_to_response", "content_ratings")],
        "series",
        1,
    );
    api.json("/tv/1399/season/1/episode/1", &[], "episode", 1);
    api.image(
        POSTER,
        ResponseTemplate::new(200).set_body_bytes("poster"),
        1,
    );
    api.image(
        SERIES_POSTER,
        ResponseTemplate::new(200).set_body_bytes("poster"),
        1,
    );
    let mut client = api.client();
    let (_dir, library, id) = scanned(&[
        "Aliens (1986).mkv",
        "Game.of.Thrones.S01E01.mkv",
        "Camcorder.mp4",
        "Unlisted (2003).mp4",
    ]);
    recognise_source(&library, id, "FR", &mut client).unwrap();
    let library = Library::new(library.db_path.as_ref().clone());
    scan::scan_source(&mut library.open().unwrap(), id, &mut |_| {}).unwrap();
    let mut restarted = api.client();
    recognise_source(&library, id, "FR", &mut restarted).unwrap();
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
    let api = Api::start();
    api.mount(
        Mock::given(method("GET"))
            .and(path("/3/search/movie"))
            .and(query_param("api_key", "fixture-key"))
            .and(query_param("query", "Arrival"))
            .and(query_param("year", "2016"))
            .respond_with(ResponseTemplate::new(429))
            .expect(1),
    );
    let mut client = api.client();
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

    api.verify_and_reset();
    api.empty_search(
        "/search/movie",
        &[("query", "Arrival"), ("year", "2016")],
        1,
    );
    let mut retry = api.client();
    recognise_source(&library, id, "US", &mut retry).unwrap();
}

#[test]
fn poster_timeout_preserves_text_and_retries_only_the_image() {
    let api = Api::start();
    api.json(
        "/search/movie",
        &[("query", "Aliens"), ("year", "1986")],
        "movie_search",
        1,
    );
    api.json(
        "/movie/679",
        &[("append_to_response", "release_dates")],
        "movie",
        1,
    );
    api.image(
        POSTER,
        ResponseTemplate::new(200)
            .set_body_bytes("late")
            .set_delay(Duration::from_secs(2)),
        1,
    );
    let mut client = api.client();
    client.agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_millis(300)))
        .build()
        .into();
    let (_dir, library, id) = scanned(&["Aliens (1986).mkv"]);
    assert!(recognise_source(&library, id, "US", &mut client).is_err());
    let movie = list_media(&library, None).unwrap().pop().unwrap();
    assert_eq!(movie.title, "Aliens");
    assert!(movie.poster_path.is_none());

    // The retry only asks for the image: the text responses are cached.
    api.verify_and_reset();
    api.image(
        POSTER,
        ResponseTemplate::new(200).set_body_bytes("poster"),
        1,
    );
    let mut retry = api.client();
    recognise_source(&library, id, "US", &mut retry).unwrap();
    let movie = list_media(&library, None).unwrap().pop().unwrap();
    assert_eq!(fs::read(movie.poster_path.unwrap()).unwrap(), b"poster");
}

#[test]
fn malformed_answers_and_no_network_keep_the_library_browsable() {
    let api = Api::start();
    api.mount(
        Mock::given(method("GET"))
            .and(path("/3/search/movie"))
            .respond_with(
                ResponseTemplate::new(200).set_body_string("<html>captive portal</html>"),
            ),
    );
    let (_dir, library, id) = scanned(&["Arrival (2016).mkv"]);
    assert!(recognise_source(&library, id, "US", &mut api.client()).is_err());

    // Nothing listens on this port: no internet.
    let mut offline = Client::with_base_urls(
        Some("fixture-key"),
        "http://127.0.0.1:9/3",
        "http://127.0.0.1:9/t",
    )
    .unwrap();
    assert!(recognise_source(&library, id, "US", &mut offline).is_err());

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
}
