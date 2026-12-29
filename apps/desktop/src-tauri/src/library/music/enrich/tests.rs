use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header, method, path, query_param},
};

use super::*;
use crate::library::migrations::migrate;

const MBID: &str = "9162580e-5df4-32de-80cc-f45a8d8a9b1d";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\ncover";

fn library() -> Connection {
    let mut conn = Connection::open_in_memory().unwrap();
    migrate(&mut conn).unwrap();
    conn.execute_batch(
        "INSERT INTO artist(id,name,sort_name) VALUES (1,'Singer','singer');
         INSERT INTO album(id,artist_id,title,sort_title) VALUES (1,1,'Record','record');",
    )
    .unwrap();
    conn
}

fn album(conn: &Connection) -> (Option<String>, Option<i32>, Option<String>) {
    conn.query_row(
        "SELECT metadata_external_id, year, cover_image_key FROM album WHERE id = 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .unwrap()
}

fn search_body() -> serde_json::Value {
    serde_json::json!({"release-groups": [{
        "id": MBID, "title": "record", "score": 100,
        "first-release-date": "1997-02-01", "artist-credit": [{"name": "Singer"}]
    }]})
}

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

    fn mount(&self, route: &str, response: ResponseTemplate, calls: u64) {
        self.rt.block_on(
            Mock::given(method("GET"))
                .and(path(route))
                .and(header("user-agent", USER_AGENT))
                .respond_with(response)
                .expect(calls)
                .mount(&self.server),
        );
    }

    fn client(&self) -> Client {
        Client::new(&self.server.uri(), &self.server.uri(), Duration::ZERO)
    }
}

#[test]
fn fills_year_and_cover_once_then_stays_offline() {
    let api = Api::start();
    let pictures = tempfile::tempdir().unwrap();
    api.rt.block_on(
        Mock::given(method("GET"))
            .and(path("/release-group"))
            .and(query_param(
                "query",
                "releasegroup:\"Record\" AND artist:\"Singer\"",
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(search_body()))
            .expect(1)
            .mount(&api.server),
    );
    api.mount(
        &format!("/release-group/{MBID}/front-500"),
        ResponseTemplate::new(200).set_body_bytes(PNG),
        1,
    );
    let conn = library();
    api.client().run(&conn, pictures.path()).unwrap();
    let (id, year, cover) = album(&conn);
    assert_eq!((id.as_deref(), year), (Some(MBID), Some(1997)));
    assert!(pictures.path().join(cover.unwrap()).is_file());
    api.client().run(&conn, pictures.path()).unwrap();
}

#[test]
fn keeps_tag_values_and_remembers_missing_artwork() {
    let api = Api::start();
    let pictures = tempfile::tempdir().unwrap();
    api.mount(
        "/release-group",
        ResponseTemplate::new(200).set_body_json(search_body()),
        1,
    );
    api.mount(
        &format!("/release-group/{MBID}/front-500"),
        ResponseTemplate::new(404),
        1,
    );
    let conn = library();
    conn.execute("UPDATE album SET year = 2001", []).unwrap();
    api.client().run(&conn, pictures.path()).unwrap();
    api.client().run(&conn, pictures.path()).unwrap();
    let (_, year, cover) = album(&conn);
    assert_eq!((year, cover), (Some(2001), None));
}

#[test]
fn a_provider_error_is_recorded_and_retried_later() {
    let api = Api::start();
    let pictures = tempfile::tempdir().unwrap();
    api.mount("/release-group", ResponseTemplate::new(503), 2);
    let conn = library();
    assert!(api.client().run(&conn, pictures.path()).is_err());
    assert!(api.client().run(&conn, pictures.path()).is_err());
    let error: String = conn
        .query_row("SELECT last_error FROM metadata_cache", [], |r| r.get(0))
        .unwrap();
    assert!(error.contains("503"), "{error}");
    assert_eq!(album(&conn), (None, None, None));
}
