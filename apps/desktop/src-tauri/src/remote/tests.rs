//! Integration tests against a real HTTPS and WSS server on an ephemeral
//! local port, with a client that trusts only the certificate of the TV.

use std::{net::SocketAddr, sync::Arc, time::Duration};

use axum::Router;
use axum_server::Handle;
use futures_util::{SinkExt, StreamExt};
use http_body_util::{BodyExt, Full};
use hyper::{Request, body::Bytes, header};
use hyper_util::rt::TokioIo;
use rustls::{RootCertStore, pki_types::ServerName};
use serde_json::{Value, json};
use tokio::{net::TcpStream, time};
use tokio_rustls::{TlsConnector, client::TlsStream};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{
        self, Message,
        client::IntoClientRequest,
        protocol::{CloseFrame, frame::coding::CloseCode},
    },
};

use super::{
    identity::Identity,
    pairing,
    server::{self, Api, Heartbeat},
};
use crate::library::Library;

pub struct Tv {
    pub dir: tempfile::TempDir,
    pub api: Api,
    pub identity: Identity,
    pub address: SocketAddr,
    handle: Handle<SocketAddr>,
}

impl Tv {
    pub async fn start(configure: impl FnOnce(&mut Api), extra: Router<Api>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut api = Api::new(Library::new(dir.path().join("library.db")));
        configure(&mut api);
        api.library.open().unwrap();
        let identity = Identity::load_or_create(&dir.path().join("identity.json")).unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = server::serve(api.clone(), extra, &identity, listener).unwrap();
        Self {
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
        body: &str,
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
            .body(Full::new(Bytes::from(body.to_owned())))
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
    let tv = Tv::start(|_| {}, Router::new()).await;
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
    let tv = Tv::start(|_| {}, Router::new()).await;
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
    let tv = Tv::start(|_| {}, Router::new()).await;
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
    let tv = Tv::start(|_| {}, Router::new()).await;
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
    let tv = Tv::start(|_| {}, Router::new()).await;
    let token = tv.pair().await;
    let mut socket = tv.socket(Some(&token)).await.unwrap();
    let proofs = tv.api.pairing.open();
    tv.shutdown();
    assert_eq!(close_code(&mut socket).await, CloseCode::Away);

    // The same database and identity, as after a restart of the application.
    let api = Api::new(Library::new(tv.dir.path().join("library.db")));
    let identity = Identity::load_or_create(&tv.dir.path().join("identity.json")).unwrap();
    assert_eq!(identity.fingerprint(), tv.identity.fingerprint());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let handle = server::serve(api.clone(), Router::new(), &identity, listener).unwrap();
    let restarted = Tv {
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
    let tv = Tv::start(
        |api| {
            api.heartbeat = Heartbeat {
                ping_every: Duration::from_millis(100),
                pong_within: Duration::from_millis(300),
            };
        },
        Router::new(),
    )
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
