//! Integration tests against a real HTTPS and WSS server on an ephemeral
//! local port, with a client that trusts only the certificate of the TV.

use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum_server::Handle;
use futures_util::{SinkExt, StreamExt};
use http_body_util::{BodyExt, Full};
use hyper::{Request, body::Bytes, header};
use hyper_util::rt::TokioIo;
use rustls::{RootCertStore, pki_types::ServerName};
use serde_json::{Value, json};
use tokio::{io::AsyncWriteExt, net::TcpStream, time};
use tokio_rustls::{TlsConnector, client::TlsStream};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{
        self, Message,
        client::IntoClientRequest,
        protocol::{CloseFrame, frame::coding::CloseCode},
    },
};
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::path};

use super::{
    control::{self, Key, Loaded, Media, Playback, Transport, Tv as Screen},
    identity::Identity,
    pairing,
    server::{self, Api, Heartbeat},
    share::Shared,
};
use crate::{
    auth::{Auth, Client},
    library::Library,
    lists,
    parental::audio_tests::audio_library,
    player::{
        queue::{EditError, Entry, MediaKind, Queue},
        tracks::{Track, TrackStatus, Tracks},
    },
    profiles::{self, Role},
};

/// A player in memory, recording what it was asked.
pub(crate) struct FakeTv {
    pub playback: Mutex<Playback>,
    pub keys: Mutex<Vec<Key>>,
    pub answers: Mutex<bool>,
    pub queue: Mutex<Queue>,
    pub shared: Mutex<Vec<Shared>>,
}

impl Default for FakeTv {
    fn default() -> Self {
        Self {
            playback: Mutex::new(Playback::idle(100)),
            keys: Mutex::default(),
            answers: Mutex::new(true),
            queue: Mutex::default(),
            shared: Mutex::default(),
        }
    }
}

impl FakeTv {
    fn play(&self) {
        let track = |id: &str| Track {
            id: id.into(),
            label: "English".into(),
        };
        *self.playback.lock().unwrap() = Playback {
            state: Transport::Playing,
            volume: 100,
            position_ms: 1000,
            duration_ms: Some(120_000),
            seekable: true,
            loaded: Some(Loaded::Video("/videos/film.mkv".into())),
            media: Some(Media {
                origin: "library",
                media_kind: Some("film"),
                media_id: Some("42".into()),
                title: "Film".into(),
            }),
            tracks: Tracks {
                status: TrackStatus::Ready,
                audio_tracks: vec![track("aud_1"), track("aud_2")],
                subtitle_tracks: vec![track("sub_1")],
                audio_track_id: Some("aud_1".into()),
                subtitle_track_id: None,
            },
        };
    }

    fn change(&self, change: impl FnOnce(&mut Playback)) -> Result<(), String> {
        change(&mut self.playback.lock().unwrap());
        Ok(())
    }
}

impl Screen for FakeTv {
    fn playback(&self) -> Result<Playback, String> {
        Ok(self.playback.lock().unwrap().clone())
    }
    fn set_paused(&self, paused: bool) -> Result<(), String> {
        self.change(|p| {
            p.state = if paused {
                Transport::Paused
            } else {
                Transport::Playing
            }
        })
    }
    fn seek(&self, position_ms: u64) -> Result<u64, String> {
        self.change(|p| p.position_ms = position_ms)?;
        Ok(position_ms)
    }
    fn set_volume(&self, volume: u8) -> Result<(), String> {
        self.change(|p| p.volume = volume)
    }
    fn set_audio_track(&self, id: i64) -> Result<(), String> {
        self.change(|p| p.tracks.audio_track_id = Some(format!("aud_{id}")))
    }
    fn set_subtitle_track(&self, id: Option<i64>) -> Result<(), String> {
        self.change(|p| p.tracks.subtitle_track_id = id.map(|id| format!("sub_{id}")))
    }
    fn queue(&self) -> Vec<Entry> {
        self.queue.lock().unwrap().snapshot().entries
    }
    fn stop(&self) -> Result<(), String> {
        self.queue.lock().unwrap().stop();
        self.change(|p| *p = Playback::idle(p.volume))
    }
    fn start_queue(&self) -> Result<bool, String> {
        let Some(entry) = self.queue.lock().unwrap().next(false, |_| true).0 else {
            return Ok(false);
        };
        self.change(|p| {
            *p = Playback {
                state: Transport::Playing,
                loaded: Some(Loaded::Queued(entry.media_kind, entry.media_id)),
                media: Some(Media {
                    origin: "library",
                    media_kind: Some("track"),
                    media_id: Some(entry.media_id.to_string()),
                    title: "Track".into(),
                }),
                ..Playback::idle(p.volume)
            }
        })?;
        Ok(true)
    }
    fn queue_append(&self, kind: MediaKind, id: i64) -> Result<Result<Entry, EditError>, String> {
        Ok(self.queue.lock().unwrap().append(kind, id))
    }
    fn queue_move(&self, entry_id: &str, position: usize) -> Result<Result<(), EditError>, String> {
        Ok(self.queue.lock().unwrap().move_to(entry_id, position))
    }
    fn queue_remove(&self, entry_id: &str) -> Result<Result<(), EditError>, String> {
        Ok(self.queue.lock().unwrap().remove(entry_id))
    }
    fn play_now(&self, kind: MediaKind, id: i64) -> Result<(), String> {
        let mut queue = self.queue.lock().unwrap();
        queue.insert_next(kind, id).map_err(|e| e.to_string())?;
        drop(queue);
        self.start_queue().map(|_| ())
    }
    fn play_shared(&self, shared: Shared) -> Result<(), String> {
        self.shared.lock().unwrap().push(shared.clone());
        self.change(|p| {
            *p = Playback {
                state: Transport::Playing,
                loaded: Some(Loaded::Shared),
                media: Some(Media {
                    origin: shared.origin.as_str(),
                    media_kind: None,
                    media_id: None,
                    title: shared.title,
                }),
                ..Playback::idle(p.volume)
            }
        })
    }
    fn press(&self, key: Key) -> bool {
        self.keys.lock().unwrap().push(key);
        *self.answers.lock().unwrap()
    }
}

pub struct Tv {
    pub dir: tempfile::TempDir,
    pub api: Api,
    pub identity: Identity,
    pub screen: Arc<FakeTv>,
    pub address: SocketAddr,
    handle: Handle<SocketAddr>,
}

impl Tv {
    pub async fn start(configure: impl FnOnce(&mut Api)) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let screen = Arc::new(FakeTv::default());
        let library = Library::new(dir.path().join("library.db"));
        let mut api = Api::new(library, Auth::default(), screen.clone());
        configure(&mut api);
        api.library.open().unwrap();
        let identity = Identity::load_or_create(&dir.path().join("identity.json")).unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = server::serve(api.clone(), control::routes(), &identity, listener).unwrap();
        tokio::spawn(control::watch(api.clone(), Duration::from_millis(20)));
        Self {
            screen,
            dir,
            api,
            identity,
            address,
            handle,
        }
    }

    async fn connect(&self) -> TlsStream<TcpStream> {
        let mut roots = RootCertStore::empty();
        roots.add(self.identity.certificate.clone()).unwrap();
        let config = rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
        let name = ServerName::try_from(self.identity.name.clone()).unwrap();
        TlsConnector::from(Arc::new(config))
            .connect(name, TcpStream::connect(self.address).await.unwrap())
            .await
            .unwrap()
    }

    /// Sends one request and returns the status, headers and JSON body.
    pub async fn send(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        content_type: &str,
        body: impl AsRef<[u8]>,
    ) -> (u16, header::HeaderMap, Value) {
        let (mut sender, connection) =
            hyper::client::conn::http1::handshake(TokioIo::new(self.connect().await))
                .await
                .unwrap();
        tokio::spawn(connection);
        let mut request = Request::builder()
            .method(method)
            .uri(format!("/api/v1{path}"))
            .header(header::HOST, &self.identity.name);
        if let Some(token) = token {
            request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        if !content_type.is_empty() {
            request = request.header(header::CONTENT_TYPE, content_type);
        }
        let request = request
            .body(Full::new(Bytes::copy_from_slice(body.as_ref())))
            .unwrap();
        let response = sender.send_request(request).await.unwrap();
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let json = serde_json::from_slice(&body).unwrap_or(Value::Null);
        (status, headers, json)
    }

    pub async fn get(&self, path: &str, token: &str) -> (u16, Value) {
        let (status, _, body) = self.send("GET", path, Some(token), "", "").await;
        (status, body)
    }

    pub async fn post_json(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Value,
    ) -> (u16, Value) {
        let (status, _, body) = self
            .send(method, path, token, "application/json", &body.to_string())
            .await;
        (status, body)
    }

    pub async fn pair(&self) -> String {
        let proofs = self.api.pairing.open();
        let (status, headers, body) = self
            .send(
                "POST",
                "/pair",
                None,
                "application/json",
                &json!({"name": "Pixel 8", "platform": "android", "code": proofs.code}).to_string(),
            )
            .await;
        assert_eq!(status, 201, "{body}");
        assert_eq!(headers[header::CACHE_CONTROL], "no-store");
        body["device_token"].as_str().unwrap().to_owned()
    }

    pub fn revoke(&self, device: i64) {
        let conn = self.api.library.open().unwrap();
        assert!(pairing::revoke(&conn, device).unwrap());
        self.api.hub.revoke(device);
    }

    pub async fn socket(
        &self,
        token: Option<&str>,
    ) -> Result<WebSocketStream<TlsStream<TcpStream>>, u16> {
        let mut request = format!("wss://{}/api/v1/events", self.identity.name)
            .into_client_request()
            .unwrap();
        if let Some(token) = token {
            request.headers_mut().insert(
                header::AUTHORIZATION,
                format!("Bearer {token}").parse().unwrap(),
            );
        }
        match tokio_tungstenite::client_async(request, self.connect().await).await {
            Ok((socket, _)) => Ok(socket),
            Err(tungstenite::Error::Http(response)) => Err(response.status().as_u16()),
            Err(error) => panic!("{error}"),
        }
    }

    pub fn shutdown(&self) {
        self.api.hub.shutdown();
        self.handle.graceful_shutdown(Some(Duration::from_secs(1)));
    }
}

/// The next message that is not a ping.
pub async fn next(socket: &mut WebSocketStream<TlsStream<TcpStream>>) -> Message {
    loop {
        let message = time::timeout(Duration::from_secs(5), socket.next())
            .await
            .expect("no message")
            .expect("socket ended")
            .expect("socket failed");
        if !message.is_ping() {
            return message;
        }
    }
}

pub async fn close_code(socket: &mut WebSocketStream<TlsStream<TcpStream>>) -> CloseCode {
    match next(socket).await {
        Message::Close(Some(CloseFrame { code, .. })) => code,
        other => panic!("not closed: {other:?}"),
    }
}

#[tokio::test]
async fn protected_requests_need_the_token_of_a_paired_device() {
    let tv = Tv::start(|_| {}).await;
    for token in [None, Some("wrong")] {
        for path in ["/events", "/state", "/library/items"] {
            let (status, headers, body) = tv.send("GET", path, token, "", "").await;
            assert_eq!(status, 401, "{path}");
            assert_eq!(headers[header::WWW_AUTHENTICATE], "Bearer");
            assert_eq!(body["error"]["code"], "invalid_token");
        }
        assert_eq!(tv.socket(token).await.err(), Some(401));
    }
    let token = tv.pair().await;
    assert_eq!(tv.get("/nothing", &token).await.0, 404);
    let (status, headers, body) = tv.send("GET", "/pair", Some(&token), "", "").await;
    assert_eq!(status, 405);
    assert_eq!(headers[header::ALLOW], "POST");
    assert_eq!(body["error"]["code"], "method_not_allowed");
    tv.socket(Some(&token)).await.unwrap();
}

#[tokio::test]
async fn pairing_checks_the_body_the_proof_and_the_window() {
    let tv = Tv::start(|_| {}).await;
    let post = async |content_type: &str, body: String| {
        let (status, _, body) = tv.send("POST", "/pair", None, content_type, &body).await;
        (status, body["error"]["code"].as_str().unwrap().to_owned())
    };
    let device = json!({"name": "Pixel", "platform": "android", "code": "000000"});
    assert_eq!(
        post("application/json", device.to_string()).await,
        (409, "pairing_closed".into())
    );
    assert_eq!(
        post("text/plain", device.to_string()).await,
        (415, "unsupported_media_type".into())
    );
    assert_eq!(
        post("application/json", "{".into()).await,
        (400, "invalid_request".into())
    );
    assert_eq!(
        post("application/json", "{}".into()).await,
        (422, "invalid_argument".into())
    );
    assert_eq!(post("application/json", "x".repeat(20_000)).await.0, 413);

    let proofs = tv.api.pairing.open();
    let wrong = if proofs.code == "000000" {
        "000001"
    } else {
        "000000"
    };
    let device = json!({"name": "Pixel", "platform": "android", "code": wrong});
    for _ in 0..4 {
        assert_eq!(
            post("application/json", device.to_string()).await,
            (403, "pairing_proof_incorrect".into())
        );
    }
    assert_eq!(
        post("application/json", device.to_string()).await,
        (409, "pairing_closed".into())
    );
    let right = json!({"name": "Pixel", "platform": "android", "qr_secret": proofs.qr_secret});
    assert_eq!(
        post("application/json", right.to_string()).await,
        (409, "pairing_closed".into())
    );
}

#[tokio::test]
async fn unauthenticated_requests_are_limited() {
    let tv = Tv::start(|_| {}).await;
    let token = tv.pair().await;
    let mut limited = 0;
    for _ in 0..25 {
        let (status, headers, body) = tv.send("GET", "/events", None, "", "").await;
        if status == 429 {
            assert_eq!(body["error"]["code"], "too_many_attempts");
            assert!(headers.contains_key(header::RETRY_AFTER));
            limited += 1;
        }
    }
    // The pairing above counted as one of the twenty.
    assert_eq!(limited, 6);
    // A paired phone is not affected.
    tv.socket(Some(&token)).await.unwrap();
}

#[tokio::test]
async fn revocation_closes_sockets_and_re_pairing_restores_access() {
    let tv = Tv::start(|_| {}).await;
    let first = tv.pair().await;
    let second = tv.pair().await;
    let mut revoked = tv.socket(Some(&first)).await.unwrap();
    let mut kept = tv.socket(Some(&second)).await.unwrap();
    tv.api.hub.publish("test", json!(1));
    for socket in [&mut revoked, &mut kept] {
        let text = next(socket).await.into_text().unwrap();
        assert!(text.ends_with('\n'));
        let event: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(event, json!({"event": "test", "revision": 1, "data": 1}));
    }

    tv.revoke(1);
    assert_eq!(close_code(&mut revoked).await, CloseCode::Policy);
    assert_eq!(tv.socket(Some(&first)).await.err(), Some(401));
    assert_eq!(tv.get("/events", &first).await.0, 401);
    tv.api.hub.publish("test", json!(2));
    assert!(next(&mut kept).await.is_text());

    let again = tv.pair().await;
    assert_ne!(again, first);
    tv.socket(Some(&again)).await.unwrap();
}

#[tokio::test]
async fn pairings_survive_a_restart_and_the_shutdown_closes_sockets() {
    let tv = Tv::start(|_| {}).await;
    let token = tv.pair().await;
    let mut socket = tv.socket(Some(&token)).await.unwrap();
    let proofs = tv.api.pairing.open();
    tv.shutdown();
    assert_eq!(close_code(&mut socket).await, CloseCode::Away);

    // The same database and identity, as after a restart of the application.
    let screen = Arc::new(FakeTv::default());
    let library = Library::new(tv.dir.path().join("library.db"));
    let api = Api::new(library, Auth::default(), screen.clone());
    let identity = Identity::load_or_create(&tv.dir.path().join("identity.json")).unwrap();
    assert_eq!(identity.fingerprint(), tv.identity.fingerprint());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let handle = server::serve(api.clone(), control::routes(), &identity, listener).unwrap();
    let restarted = Tv {
        screen,
        api,
        identity,
        address,
        handle,
        dir: tv.dir,
    };
    restarted.socket(Some(&token)).await.unwrap();
    // The pending window did not survive.
    let body = json!({"name": "Pixel", "platform": "android", "code": proofs.code});
    assert_eq!(
        restarted.post_json("POST", "/pair", None, body).await.0,
        409
    );
}

#[tokio::test]
async fn a_silent_or_slow_socket_is_closed() {
    let tv = Tv::start(|api| {
        api.heartbeat = Heartbeat {
            ping_every: Duration::from_millis(100),
            pong_within: Duration::from_millis(300),
        };
    })
    .await;
    let token = tv.pair().await;

    // A client that reads answers pings and stays.
    let mut socket = tv.socket(Some(&token)).await.unwrap();
    let listening = time::timeout(Duration::from_millis(900), async {
        while let Some(Ok(message)) = socket.next().await {
            assert!(!message.is_close());
            socket.flush().await.unwrap();
        }
    })
    .await;
    assert!(listening.is_err(), "the server dropped a healthy socket");

    // One that does not answer is dropped.
    let mut silent = tv.socket(Some(&token)).await.unwrap();
    time::sleep(Duration::from_millis(900)).await;
    let ended = time::timeout(Duration::from_secs(5), async {
        while let Some(Ok(_)) = silent.next().await {}
    })
    .await;
    assert!(ended.is_ok());

    // One that falls behind is told to reconnect.
    let mut slow = tv.socket(Some(&token)).await.unwrap();
    for _ in 0..500 {
        tv.api.hub.publish("test", json!("x".repeat(100)));
    }
    loop {
        match next(&mut slow).await {
            Message::Close(Some(frame)) => {
                assert_eq!(frame.code, CloseCode::Again);
                break;
            }
            message => assert!(message.is_text()),
        }
    }
}

/// A TV with an admin and a viewer, the viewer active and a film playing.
async fn playing() -> (Tv, String) {
    let tv = Tv::start(|_| {}).await;
    let mut conn = tv.api.library.open().unwrap();
    profiles::create(&mut conn, "Alex", Role::Admin, Some("1234")).unwrap();
    profiles::create(&mut conn, "Sam", Role::Viewer, None).unwrap();
    tv.api.library.profile.set(2);
    tv.screen.play();
    let token = tv.pair().await;
    (tv, token)
}

async fn event(socket: &mut WebSocketStream<TlsStream<TcpStream>>) -> Value {
    serde_json::from_str(&next(socket).await.into_text().unwrap()).unwrap()
}

/// Reads events until one with this name.
async fn until(socket: &mut WebSocketStream<TlsStream<TcpStream>>, name: &str) -> Value {
    loop {
        let message = event(socket).await;
        if message["event"] == name {
            return message;
        }
    }
}

#[tokio::test]
async fn commands_act_on_the_player_and_validate_their_input() {
    let (tv, token) = playing().await;
    let put = async |path: &str, body: Value| {
        let (status, body) = tv.post_json("PUT", path, Some(&token), body).await;
        (status, body)
    };
    let post = async |path: &str| {
        let (status, _, body) = tv.send("POST", path, Some(&token), "", "").await;
        (status, body)
    };
    assert_eq!(
        post("/playback/pause").await,
        (200, json!({"state": "paused"}))
    );
    assert_eq!(
        post("/playback/pause").await,
        (200, json!({"state": "paused"}))
    );
    assert_eq!(
        post("/playback/play").await,
        (200, json!({"state": "playing"}))
    );
    assert_eq!(
        put("/playback/position", json!({"position_ms": 30000})).await,
        (200, json!({"position_ms": 30000}))
    );
    assert_eq!(
        put("/volume", json!({"volume": 35})).await,
        (200, json!({"volume": 35}))
    );
    for (path, body) in [
        ("/playback/position", json!({"position_ms": -1})),
        ("/playback/position", json!({"position_ms": 1.5})),
        ("/playback/position", json!({"position_ms": 120_001})),
        ("/volume", json!({"volume": 101})),
        ("/volume", json!({"volume": "loud"})),
        ("/playback/subtitle-track", json!({})),
        ("/playback/audio-track", json!({"track_id": null})),
    ] {
        assert_eq!(put(path, body.clone()).await.0, 422, "{path} {body}");
    }

    let (status, body) = tv.get("/playback/tracks", &token).await;
    assert_eq!((status, &body["status"]), (200, &json!("ready")));
    assert_eq!(
        put("/playback/audio-track", json!({"track_id": "aud_2"})).await,
        (200, json!({"track_id": "aud_2"}))
    );
    assert_eq!(
        put("/playback/subtitle-track", json!({"track_id": "sub_1"}))
            .await
            .0,
        200
    );
    assert_eq!(
        put("/playback/subtitle-track", json!({"track_id": null})).await,
        (200, json!({"track_id": null}))
    );
    for id in ["sub_1", "aud_9"] {
        assert_eq!(
            put("/playback/audio-track", json!({"track_id": id}))
                .await
                .0,
            404
        );
    }

    let (_, state) = tv.get("/state", &token).await;
    assert_eq!(state["active_profile_id"], "2");
    assert_eq!(state["playback"], json!({"state": "playing", "volume": 35}));
    assert_eq!(
        state["progress"],
        json!({"position_ms": 30000, "duration_ms": 120000})
    );
    assert_eq!(
        state["media"],
        json!({"origin": "library", "media_kind": "film", "media_id": "42", "title": "Film"})
    );
    assert_eq!(state["tracks"]["audio_track_id"], "aud_2");
    assert!(!state.to_string().contains("/videos/"));

    // Idle: nothing to control but the volume.
    *tv.screen.playback.lock().unwrap() = Playback::idle(35);
    for path in ["/playback/play", "/playback/pause"] {
        assert_eq!(post(path).await.1["error"]["code"], "invalid_state");
    }
    assert_eq!(
        put("/playback/position", json!({"position_ms": 0})).await.0,
        409
    );
    assert_eq!(
        put("/playback/audio-track", json!({"track_id": "aud_1"}))
            .await
            .0,
        409
    );
    assert_eq!(tv.get("/playback/tracks", &token).await.0, 409);
    assert_eq!(put("/volume", json!({"volume": 10})).await.0, 200);

    // Nobody chose a profile.
    let locked = Tv::start(|_| {}).await;
    let token = locked.pair().await;
    let (status, _, body) = locked
        .send("POST", "/playback/play", Some(&token), "", "")
        .await;
    assert_eq!(
        (status, &body["error"]["code"]),
        (403, &json!("profile_restricted"))
    );
}

#[tokio::test]
async fn navigation_reaches_the_screen_but_not_the_open_admin_area() {
    let (tv, token) = playing().await;
    let press = async |key: &str| {
        tv.post_json("POST", "/navigation", Some(&token), json!({"key": key}))
            .await
            .0
    };
    for key in ["up", "down", "left", "right", "enter", "back"] {
        assert_eq!(press(key).await, 204);
    }
    assert_eq!(press("menu").await, 422);
    assert_eq!(tv.screen.keys.lock().unwrap().len(), 6);

    tv.api.library.profile.set(1);
    let conn = tv.api.library.open().unwrap();
    tv.api
        .auth
        .sign_in(&conn, Client::Tv, Some(1), "1234")
        .unwrap();
    assert_eq!(press("enter").await, 403);
    assert_eq!(tv.screen.keys.lock().unwrap().len(), 6);
    tv.api.auth.sign_out(Client::Tv);
    assert_eq!(press("back").await, 204);

    *tv.screen.answers.lock().unwrap() = false;
    assert_eq!(press("up").await, 409);
}

#[tokio::test]
async fn events_follow_the_tv_and_a_reconnecting_phone_gets_a_snapshot() {
    let (tv, token) = playing().await;
    let (_, before) = tv.get("/state", &token).await;
    let mut socket = tv.socket(Some(&token)).await.unwrap();

    // A change made at the TV, not by the phone.
    tv.screen.set_paused(true).unwrap();
    let paused = until(&mut socket, "playback.state").await;
    assert_eq!(paused["data"], json!({"state": "paused", "volume": 100}));
    assert!(paused["revision"].as_u64() > before["revision"].as_u64());

    tv.screen.seek(5000).unwrap();
    let progress = until(&mut socket, "playback.progress").await;
    assert_eq!(progress["data"]["position_ms"], 5000);

    *tv.screen.playback.lock().unwrap() = Playback::idle(100);
    let media = event(&mut socket).await;
    assert_eq!(
        (&media["event"], &media["data"]),
        (&json!("media.changed"), &json!({"media": null}))
    );
    assert_eq!(
        until(&mut socket, "playback.tracks").await["data"]["status"],
        "idle"
    );

    tv.screen.play();
    until(&mut socket, "media.changed").await;
    let loading = event(&mut socket).await;
    assert_eq!(loading["data"]["status"], "loading");
    assert_eq!(event(&mut socket).await["data"]["status"], "ready");

    tv.api.library.profile.set(1);
    let profile = until(&mut socket, "profile.changed").await;
    assert_eq!(profile["data"], json!({"active_profile_id": "1"}));

    // Events missed while away are in the snapshot, under a later revision.
    drop(socket);
    tv.screen.set_volume(20).unwrap();
    let mut socket = tv.socket(Some(&token)).await.unwrap();
    let (_, state) = tv.get("/state", &token).await;
    assert_eq!(state["playback"]["volume"], 20);
    assert_eq!(state["active_profile_id"], "1");
    assert!(state["revision"].as_u64() > profile["revision"].as_u64());
    tv.screen.set_volume(30).unwrap();
    // As the contract asks of a phone: only revisions after the snapshot.
    let change = loop {
        let change = until(&mut socket, "playback.state").await;
        if change["revision"].as_u64() > state["revision"].as_u64() {
            break change;
        }
    };
    assert_eq!(change["data"]["volume"], 30);
}

#[tokio::test]
async fn stop_unloads_keeps_the_queue_and_play_starts_it() {
    let tv = Tv::start(|_| {}).await;
    let token = tv.pair().await;
    let post = async |path: &str| {
        let (status, _, body) = tv.send("POST", path, Some(&token), "", "").await;
        (status, body)
    };
    audio_library(tv.dir.path());
    tv.api.library.profile.set(1);
    tv.screen.play();
    tv.screen
        .queue
        .lock()
        .unwrap()
        .append(MediaKind::Track, 1)
        .unwrap();
    let mut socket = tv.socket(Some(&token)).await.unwrap();
    let (_, state) = tv.get("/state", &token).await;
    assert_eq!(
        state["entries"],
        json!([{"entry_id": "entry_1", "media_kind": "track", "media_id": "1"}])
    );

    let idle = (200, json!({"state": "idle"}));
    assert_eq!(post("/playback/stop").await, idle);
    assert_eq!(
        until(&mut socket, "media.changed").await["data"]["media"],
        json!(null)
    );
    let (_, state) = tv.get("/state", &token).await;
    assert_eq!(state["playback"]["state"], "idle");
    assert_eq!(state["media"], json!(null));
    assert_eq!(
        state["progress"],
        json!({"position_ms": 0, "duration_ms": null})
    );
    assert_eq!(state["tracks"]["status"], "idle");
    assert_eq!(state["entries"].as_array().unwrap().len(), 1);
    // Idle: the same answer.
    assert_eq!(post("/playback/stop").await, idle);

    assert_eq!(
        post("/playback/play").await,
        (200, json!({"state": "playing"}))
    );
    assert_eq!(
        until(&mut socket, "queue.changed").await["data"],
        json!({"entries": []})
    );
    assert_eq!(tv.get("/state", &token).await.1["media"]["media_id"], "1");

    // Paused stops too; then nothing is left to play.
    assert_eq!(post("/playback/pause").await.0, 200);
    assert_eq!(post("/playback/stop").await, idle);
    assert_eq!(post("/playback/play").await.0, 409);
}

#[tokio::test]
async fn the_queue_and_media_follow_the_parental_rules() {
    let tv = Tv::start(|_| {}).await;
    // Profile 1 is an adult, 2 a child; track 2 is explicit.
    audio_library(tv.dir.path());
    let token = tv.pair().await;
    {
        let mut queue = tv.screen.queue.lock().unwrap();
        queue.append(MediaKind::Track, 1).unwrap();
        queue.append(MediaKind::Track, 2).unwrap();
    }
    *tv.screen.playback.lock().unwrap() = Playback {
        state: Transport::Playing,
        loaded: Some(Loaded::Queued(MediaKind::Track, 2)),
        media: Some(Media {
            origin: "library",
            media_kind: Some("track"),
            media_id: Some("2".into()),
            title: "Explicit".into(),
        }),
        ..Playback::idle(50)
    };
    tv.api.library.profile.set(1);
    let (_, state) = tv.get("/state", &token).await;
    assert_eq!(state["entries"].as_array().unwrap().len(), 2);
    assert_eq!(state["media"]["media_id"], "2");

    tv.api.library.profile.set(2);
    let (_, state) = tv.get("/state", &token).await;
    assert_eq!(state["media"], json!(null));
    assert_eq!(state["entries"][0]["media_id"], "1");
    assert_eq!(state["entries"].as_array().unwrap().len(), 1);
    let (status, _, body) = tv
        .send("POST", "/playback/pause", Some(&token), "", "")
        .await;
    assert_eq!(
        (status, &body["error"]["code"]),
        (403, &json!("profile_restricted"))
    );
}

/// Sends a request without a body.
async fn call(tv: &Tv, token: &str, method: &str, path: &str) -> (u16, Value) {
    let (status, _, body) = tv.send(method, path, Some(token), "", "").await;
    (status, body)
}

/// The fixture library (profile 1 an adult, 2 a child, track 2 explicit) with
/// two films, one rated above the child.
async fn browsing() -> (Tv, String) {
    let tv = Tv::start(|_| {}).await;
    audio_library(tv.dir.path());
    let conn = tv.api.library.open().unwrap();
    for (id, name, age) in [(10, "Alpha", 7), (11, "Bravo", 18)] {
        std::fs::write(tv.dir.path().join(format!("{name}.mkv")), []).unwrap();
        conn.execute(
            "INSERT INTO media_file (id, source_id, path, kind, size_bytes, modified_at)
             VALUES (?1, 1, ?2, 'video', 0, '')",
            rusqlite::params![id, format!("{name}.mkv")],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO media_metadata (file_id, tmdb_id, media_type, title, age_rating)
             VALUES (?1, ?1, 'movie', ?2, ?3)",
            rusqlite::params![id, name, age],
        )
        .unwrap();
    }
    conn.execute_batch(
        "INSERT INTO playback_item (id, path, file_id) VALUES (1, '/x', 10);
         INSERT INTO watch_progress VALUES (1, 'video', 1, 45000, 90000, 'in_progress', 'x');",
    )
    .unwrap();
    let token = tv.pair().await;
    tv.api.library.profile.set(1);
    (tv, token)
}

fn ids(items: &Value) -> Vec<String> {
    items
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            format!(
                "{}:{}",
                item["media_kind"].as_str().unwrap(),
                item["media_id"].as_str().unwrap()
            )
        })
        .collect()
}

#[tokio::test]
async fn browsing_pages_searches_and_follows_the_profile() {
    let (tv, token) = browsing().await;
    let get = async |path: &str| call(&tv, &token, "GET", path).await;

    let (status, films) = get("/library/items?media_kind=film&limit=1").await;
    assert_eq!(status, 200);
    assert_eq!(ids(&films["items"]), ["film:10"]);
    assert_eq!(films["next_offset"], 1);
    assert_eq!(
        films["items"][0]["saved_progress"],
        json!({"status": "in_progress", "position_ms": 45000, "duration_ms": 90000})
    );
    let (_, rest) = get("/library/items?media_kind=film&limit=1&offset=1").await;
    assert_eq!(ids(&rest["items"]), ["film:11"]);
    assert_eq!(rest["next_offset"], json!(null));
    assert_eq!(get("/library/items?offset=99").await.1["items"], json!([]));
    let (_, found) = get("/library/items?q=BRA").await;
    assert_eq!(ids(&found["items"]), ["film:11"]);
    for query in ["limit=0", "limit=101", "offset=-1", "media_kind=series"] {
        assert_eq!(
            get(&format!("/library/items?{query}")).await.0,
            422,
            "{query}"
        );
    }
    let (status, detail) = get("/library/items/film/11").await;
    assert_eq!((status, &detail["favourite"]), (200, &json!(false)));
    // The kind is part of the reference.
    assert_eq!(get("/library/items/episode/11").await.0, 404);
    assert!(!found.to_string().contains(tv.dir.path().to_str().unwrap()));

    // The child sees neither the restricted film nor the explicit track.
    tv.api.library.profile.set(2);
    let (_, all) = get("/library/items").await;
    assert_eq!(all["active_profile_id"], "2");
    let all = ids(&all["items"]);
    assert!(all.contains(&"film:10".into()) && all.contains(&"track:1".into()));
    assert!(!all.contains(&"film:11".into()) && !all.contains(&"track:2".into()));
    assert_eq!(get("/library/items/film/11").await.0, 403);
    assert_eq!(get("/library/items/film/99").await.0, 404);
}

#[tokio::test]
async fn the_phone_edits_the_queue_and_stale_selections_are_refused() {
    let (tv, token) = browsing().await;
    let post = async |path: &str, kind: &str, id: &str| {
        tv.post_json(
            "POST",
            path,
            Some(&token),
            json!({"media_kind": kind, "media_id": id}),
        )
        .await
    };
    let mut socket = tv.socket(Some(&token)).await.unwrap();
    tv.get("/state", &token).await;
    let (status, first) = post("/queue/entries", "film", "10").await;
    assert_eq!(
        (status, first),
        (
            201,
            json!({"entry_id": "entry_1", "media_kind": "film", "media_id": "10"})
        )
    );
    assert_eq!(
        until(&mut socket, "queue.changed").await["data"]["entries"][0]["entry_id"],
        "entry_1"
    );
    post("/queue/entries", "film", "11").await;
    post("/queue/entries", "track", "1").await;
    let (status, body) = tv
        .post_json(
            "PUT",
            "/queue/entries/entry_3/position",
            Some(&token),
            json!({"position": 0}),
        )
        .await;
    assert_eq!(
        (status, body),
        (200, json!({"entry_id": "entry_3", "position": 0}))
    );
    let (status, _) = tv
        .post_json(
            "PUT",
            "/queue/entries/entry_3/position",
            Some(&token),
            json!({"position": 3}),
        )
        .await;
    assert_eq!(status, 422);
    assert_eq!(
        call(&tv, &token, "DELETE", "/queue/entries/entry_2")
            .await
            .0,
        204
    );
    assert_eq!(
        call(&tv, &token, "DELETE", "/queue/entries/entry_2")
            .await
            .0,
        404
    );
    let (_, queue) = call(&tv, &token, "GET", "/queue").await;
    assert_eq!(ids(&queue["entries"]), ["track:1", "film:10"]);

    // Starting an item leaves the upcoming entries in place.
    assert_eq!(post("/playback/start", "film", "11").await.0, 200);
    let (_, queue) = call(&tv, &token, "GET", "/queue").await;
    assert_eq!(ids(&queue["entries"]), ["track:1", "film:10"]);
    call(&tv, &token, "POST", "/playback/stop").await;

    assert_eq!(post("/queue/entries", "film", "99").await.0, 404);
    std::fs::remove_file(tv.dir.path().join("Alpha.mkv")).unwrap();
    assert_eq!(
        post("/queue/entries", "film", "10").await.1["error"]["code"],
        "source_unavailable"
    );

    // A selection made before the profile changed is checked again.
    tv.api.library.profile.set(2);
    for path in ["/queue/entries", "/playback/start"] {
        assert_eq!(post(path, "film", "11").await.0, 403);
        assert_eq!(post(path, "track", "2").await.0, 403);
    }
}

#[tokio::test]
async fn lists_belong_to_the_profile_and_changes_are_announced() {
    let (tv, token) = browsing().await;
    let mut socket = tv.socket(Some(&token)).await.unwrap();
    let (_, state) = tv.get("/state", &token).await;
    assert_eq!(
        state["sources"],
        json!([{"source_id": "1", "status": "online"}])
    );

    let send = async |method: &str, path: &str| call(&tv, &token, method, path).await;
    assert_eq!(send("PUT", "/favourites/film/11").await.0, 204);
    until(&mut socket, "library.changed").await;
    assert_eq!(send("PUT", "/watchlist/film/10").await.0, 204);
    assert_eq!(send("PUT", "/watchlist/track/1").await.0, 422);
    assert_eq!(send("PUT", "/favourites/film/99").await.0, 404);
    assert_eq!(
        ids(&send("GET", "/favourites").await.1["items"]),
        ["film:11"]
    );
    assert_eq!(
        ids(&send("GET", "/watchlist").await.1["items"]),
        ["film:10"]
    );
    let conn = tv.api.library.open().unwrap();
    let playlist = lists::create_playlist(&conn, 1, "Mix").unwrap();
    let path = format!("/playlists/{playlist}");
    assert_eq!(
        send("GET", "/playlists").await.1["playlists"][0]["name"],
        "Mix"
    );
    assert_eq!(send("GET", &path).await.0, 200);

    // Nothing of the adult's lists reaches the child.
    tv.api.library.profile.set(2);
    assert_eq!(send("GET", "/favourites").await.1["items"], json!([]));
    assert_eq!(send("GET", "/playlists").await.1["playlists"], json!([]));
    assert_eq!(send("GET", &path).await.0, 404);
    assert_eq!(send("PUT", "/favourites/film/11").await.0, 403);
    assert_eq!(send("DELETE", "/watchlist/film/10").await.0, 204);
    tv.api.library.profile.set(1);
    assert_eq!(
        ids(&send("GET", "/watchlist").await.1["items"]),
        ["film:10"]
    );

    conn.execute("UPDATE source SET path = '/nowhere'", [])
        .unwrap();
    assert_eq!(
        until(&mut socket, "source.status").await["data"],
        json!({"source_id": "1", "status": "offline"})
    );
}

const SECRET_FILE: &str = "file:///etc/passwd";

/// A short mono PCM WAV.
fn wav() -> Vec<u8> {
    let samples = [0u8; 1600];
    let mut file = b"RIFF".to_vec();
    file.extend((36 + samples.len() as u32).to_le_bytes());
    file.extend(b"WAVEfmt ");
    for field in [16u32, 0x0001_0001, 8000, 16000, 0x0010_0002] {
        file.extend(field.to_le_bytes());
    }
    file.extend(b"data");
    file.extend((samples.len() as u32).to_le_bytes());
    file.extend(samples);
    file
}

fn form(part: &str, name: &str, content: &[u8]) -> Vec<u8> {
    let mut body = format!(
        "--x\r\nContent-Disposition: form-data; name=\"{part}\"; filename=\"{name}\"\r\nContent-Type: audio/wav\r\n\r\n"
    )
    .into_bytes();
    body.extend(content);
    body.extend(b"\r\n--x--\r\n");
    body
}

async fn upload(tv: &Tv, token: Option<&str>, body: Vec<u8>) -> (u16, Value) {
    let (status, _, body) = tv
        .send(
            "POST",
            "/share/song",
            token,
            "multipart/form-data; boundary=x",
            body,
        )
        .await;
    (status, body)
}

fn received(tv: &Tv) -> Vec<String> {
    std::fs::read_dir(tv.dir.path().join("received"))
        .into_iter()
        .flatten()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

/// An adult (1) and a child (2), the adult active.
async fn sharing(configure: impl FnOnce(&mut Api)) -> (Tv, String) {
    let tv = Tv::start(configure).await;
    audio_library(tv.dir.path());
    tv.api.library.profile.set(1);
    let token = tv.pair().await;
    (tv, token)
}

#[tokio::test]
async fn a_song_is_stored_under_a_safe_name_and_played() {
    let (tv, token) = sharing(|_| {}).await;
    let (status, body) = upload(&tv, Some(&token), form("file", "../../My song.wav", &wav())).await;
    assert_eq!((status, body), (200, json!({"state": "playing"})));
    let shared = tv.screen.shared.lock().unwrap()[0].clone();
    assert_eq!(
        (shared.origin.as_str(), shared.title.as_str()),
        ("upload", "My song")
    );
    let files = received(&tv);
    assert_eq!(files.len(), 1);
    assert!(files[0].ends_with(".wav") && !files[0].contains("song"));
    assert!(shared.location.ends_with(&files[0]));
    let (_, state) = tv.get("/state", &token).await;
    assert_eq!(
        state["media"],
        json!({"origin": "upload", "media_kind": null, "media_id": null, "title": "My song"})
    );
}

#[tokio::test]
async fn refused_uploads_leave_nothing_behind() {
    let (tv, token) = sharing(|_| {}).await;
    assert_eq!(
        upload(&tv, None, form("file", "a.wav", &wav())).await.0,
        401
    );
    for (body, expected) in [
        (form("file", "a.wav", b"This is plain text."), 415),
        (form("file", "a.mp3", b"ID3 but nothing else"), 415),
        (form("other", "a.wav", &wav()), 422),
        (form("file", "a.wav", &vec![0; (100 << 20) + 1]), 413),
    ] {
        let (status, body) = upload(&tv, Some(&token), body).await;
        assert_eq!(status, expected, "{body}");
    }
    assert_eq!(
        tv.post_json("POST", "/share/song", Some(&token), json!({}))
            .await
            .0,
        415
    );
    assert_eq!(received(&tv), Vec::<String>::new());
    assert!(tv.screen.shared.lock().unwrap().is_empty());

    tv.api.library.profile.set(2);
    let (status, body) = upload(&tv, Some(&token), form("file", "a.wav", &wav())).await;
    assert_eq!(
        (status, &body["error"]["code"]),
        (403, &json!("profile_restricted"))
    );
    assert_eq!(received(&tv), Vec::<String>::new());
}

#[tokio::test]
async fn an_interrupted_upload_is_discarded() {
    let (tv, token) = sharing(|_| {}).await;
    let mut socket = tv.connect().await;
    let head = format!(
        "POST /api/v1/share/song HTTP/1.1\r\nHost: {}\r\nAuthorization: Bearer {token}\r\n\
         Content-Type: multipart/form-data; boundary=x\r\nContent-Length: 100000\r\n\r\n",
        tv.identity.name
    );
    socket.write_all(head.as_bytes()).await.unwrap();
    let body = form("file", "a.wav", &wav());
    socket.write_all(&body[..body.len() - 20]).await.unwrap();
    socket.flush().await.unwrap();
    let wait = async |files: usize| {
        for _ in 0..200 {
            if received(&tv).len() == files {
                return;
            }
            time::sleep(Duration::from_millis(20)).await;
        }
        panic!("still {:?}", received(&tv));
    };
    wait(1).await;
    drop(socket);
    wait(0).await;
    assert!(tv.screen.shared.lock().unwrap().is_empty());
}

#[tokio::test]
async fn links_are_checked_hop_by_hop_before_the_player_gets_them() {
    let media = MockServer::start().await;
    let answer = async |route: &str, response: ResponseTemplate| {
        Mock::given(path(route))
            .respond_with(response)
            .mount(&media)
            .await;
    };
    let typed = |kind: &str| ResponseTemplate::new(200).set_body_raw(Vec::new(), kind);
    let to = |target: &str| ResponseTemplate::new(302).insert_header("location", target);
    answer("/film.mp4", typed("video/mp4")).await;
    answer("/page", typed("text/html; charset=utf-8")).await;
    answer("/moved", to("/film.mp4")).await;
    answer("/to-file", to(SECRET_FILE)).await;
    answer("/loop", to("/loop")).await;
    answer("/gone", ResponseTemplate::new(404)).await;

    // The test server is on the loopback, which the real policy refuses.
    let (tv, token) = sharing(|api| api.link_policy = |_| true).await;
    let send = async |url: String| {
        tv.post_json("POST", "/share/link", Some(&token), json!({"url": url}))
            .await
    };
    for (url, expected) in [
        (format!("{}/film.mp4", media.uri()), 200),
        (format!("{}/moved", media.uri()), 200),
        (format!("{}/page", media.uri()), 422),
        (format!("{}/to-file", media.uri()), 422),
        (format!("{}/loop", media.uri()), 422),
        (format!("{}/gone", media.uri()), 503),
        (SECRET_FILE.into(), 422),
        ("http://127.0.0.1:1/a.mp4".into(), 503),
    ] {
        let (status, body) = send(url.clone()).await;
        assert_eq!(status, expected, "{url} {body}");
    }
    let shared = tv.screen.shared.lock().unwrap().clone();
    assert_eq!(shared.len(), 2);
    assert!(shared[1].location.ends_with("/film.mp4"));
    assert_eq!(shared[1].title, "Link from 127.0.0.1");

    let (status, _, _) = tv
        .send("POST", "/share/link", None, "application/json", "{}")
        .await;
    assert_eq!(status, 401);
    tv.api.library.profile.set(2);
    assert_eq!(send(format!("{}/film.mp4", media.uri())).await.0, 403);

    // With the real policy the TV does not fetch from itself.
    let (strict, token) = sharing(|_| {}).await;
    let url = json!({"url": format!("{}/film.mp4", media.uri())});
    let (status, _) = strict
        .post_json("POST", "/share/link", Some(&token), url)
        .await;
    assert_eq!(status, 422);
}
