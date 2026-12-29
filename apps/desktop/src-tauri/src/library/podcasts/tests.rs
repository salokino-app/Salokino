use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header, method, path},
};

use super::*;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nshow";

fn feed(base: &str, items: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"><channel>
<title>Show</title><link>{base}</link><description>About</description>
<itunes:author>Host</itunes:author><itunes:image href="{base}/art.png"/>
{items}</channel></rss>"#
    )
}

const ITEMS: &str = r#"
<item><title>Two</title><guid>g2</guid><pubDate>Sun, 29 Nov 2026 10:00:00 +0100</pubDate>
<itunes:duration>1:02:03</itunes:duration><itunes:explicit>yes</itunes:explicit>
<enclosure url="https://example.org/2.mp3" length="1" type="audio/mpeg"/></item>
<item><title>One</title><pubDate>Sat, 28 Nov 2026 10:00:00 +0000</pubDate>
<enclosure url="https://example.org/1.mp3" length="1" type="audio/mpeg"/></item>
<item><guid>g0</guid><enclosure url="file:///etc/passwd" length="1" type="audio/mpeg"/></item>
<item></item>"#;

struct Api {
    rt: tokio::runtime::Runtime,
    server: MockServer,
    library: Library,
    _data: tempfile::TempDir,
}

impl Api {
    fn start() -> Self {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let server = rt.block_on(MockServer::start());
        let data = tempfile::tempdir().unwrap();
        let library = Library::new(data.path().join("library.db"));
        let mut conn = library.open().unwrap();
        crate::profiles::create(
            &mut conn,
            "Alex",
            crate::profiles::Role::Admin,
            Some("1234"),
        )
        .unwrap();
        Self {
            rt,
            server,
            library,
            _data: data,
        }
    }

    fn mount(&self, mock: Mock) {
        self.rt.block_on(mock.mount(&self.server));
    }

    fn url(&self) -> String {
        format!("{}/feed.xml", self.server.uri())
    }

    fn serve(&self, body: String) {
        self.rt.block_on(self.server.reset());
        self.mount(
            Mock::given(method("GET"))
                .and(path("/feed.xml"))
                .respond_with(ResponseTemplate::new(200).set_body_string(body)),
        );
        self.mount(
            Mock::given(method("GET"))
                .and(path("/art.png"))
                .respond_with(ResponseTemplate::new(200).set_body_bytes(PNG)),
        );
    }
}

#[test]
fn subscribes_refreshes_without_duplicates_and_browses_offline() {
    let api = Api::start();
    api.serve(feed(&api.server.uri(), ITEMS));
    let id = subscribe(&api.library, &api.url()).unwrap();
    assert!(subscribe(&api.library, &api.url()).is_err());
    refresh(&api.library, id).unwrap();

    let conn = api.library.open().unwrap();
    let shows = list(&conn, 1).unwrap();
    assert_eq!(shows[0].title, "Show");
    assert_eq!(shows[0].author.as_deref(), Some("Host"));
    assert!(shows[0].cover_key.is_some());
    let found = episodes(&conn, 1, id).unwrap();
    let titles: Vec<_> = found.iter().map(|e| e.title.as_str()).collect();
    assert_eq!(titles, ["Two", "One", "Untitled episode"]);
    assert_eq!(
        found[0].published_at.as_deref(),
        Some("2026-11-29T09:00:00Z")
    );
    assert_eq!(found[0].duration_ms, Some(3_723_000));
    assert!(found[0].explicit && !found[1].explicit);
    assert!(!found[2].available, "only web addresses are played");

    // Provider failure: the listing stays and the error is shown.
    api.rt.block_on(api.server.reset());
    api.mount(Mock::given(method("GET")).respond_with(ResponseTemplate::new(500)));
    assert!(refresh(&api.library, id).is_err());
    assert_eq!(episodes(&conn, 1, id).unwrap().len(), 3);
    assert!(list(&conn, 1).unwrap()[0].last_error.is_some());

    unsubscribe(&conn, id).unwrap();
    let left: i64 = conn
        .query_row(
            "SELECT (SELECT count(*) FROM podcast_episode) + (SELECT count(*) FROM metadata_cache)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn unchanged_feeds_are_not_read_again() {
    let api = Api::start();
    api.mount(
        Mock::given(method("GET"))
            .and(header("if-none-match", "\"v1\""))
            .respond_with(ResponseTemplate::new(304))
            .expect(1),
    );
    api.mount(
        Mock::given(method("GET"))
            .and(path("/feed.xml"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("etag", "\"v1\"")
                    .set_body_string(feed(&api.server.uri(), ITEMS)),
            ),
    );
    let id = subscribe(&api.library, &api.url()).unwrap();
    refresh(&api.library, id).unwrap();
    assert_eq!(
        episodes(&api.library.open().unwrap(), 1, id).unwrap().len(),
        3
    );
}

#[test]
fn refuses_malformed_oversized_and_non_web_feeds() {
    let api = Api::start();
    for body in [
        "<html>not a feed</html>".to_owned(),
        "<rss><channel><title>cut".to_owned(),
        feed("x", &" ".repeat(MAX_FEED_BYTES as usize)),
    ] {
        api.serve(body);
        assert!(subscribe(&api.library, &api.url()).is_err());
    }
    for address in ["file:///etc/passwd", "ftp://x/y", "http://me:pw@x/feed", ""] {
        assert!(subscribe(&api.library, address).is_err(), "{address}");
    }
    assert!(list(&api.library.open().unwrap(), 1).unwrap().is_empty());
}
