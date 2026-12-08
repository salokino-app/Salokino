//! axum + axum-server HTTPS/WSS probe for ADR-006.

use std::{error::Error, net::SocketAddr, time::Duration};

use axum::{
    Json, Router,
    extract::{
        State,
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use axum_server::{Handle, tls_rustls::RustlsConfig};
use probe_support::{EVENT, TlsMaterial, TOKEN, generate_tls, server_config};
use serde_json::json;
use tokio::sync::broadcast;

#[derive(Clone)]
struct AppState {
    shutdown: broadcast::Sender<()>,
}

pub struct RunningServer {
    pub addr: SocketAddr,
    pub tls: TlsMaterial,
    handle: Handle<SocketAddr>,
    shutdown: broadcast::Sender<()>,
    join: tokio::task::JoinHandle<()>,
}

pub async fn start() -> Result<RunningServer, Box<dyn Error + Send + Sync>> {
    let tls = generate_tls();
    let config = RustlsConfig::from_config(server_config(&tls));
    let handle = Handle::new();
    let (shutdown, _) = broadcast::channel(8);
    let state = AppState {
        shutdown: shutdown.clone(),
    };
    let app = Router::new()
        .route("/api/v1/navigation", post(navigation))
        .route("/api/v1/events", get(events))
        .with_state(state);

    let requested = SocketAddr::from(([127, 0, 0, 1], 0));
    let server_handle = handle.clone();
    let join = tokio::spawn(async move {
        axum_server::bind_rustls(requested, config)
            .handle(server_handle)
            .serve(app.into_make_service())
            .await
            .expect("axum server stopped with an error");
    });

    let addr = tokio::time::timeout(Duration::from_secs(5), handle.listening())
        .await?
        .ok_or_else(|| std::io::Error::other("axum-server failed to bind"))?;
    println!("listening on https://{addr}");
    Ok(RunningServer {
        addr,
        tls,
        handle,
        shutdown,
        join,
    })
}

impl RunningServer {
    /// Close WSS sessions with 1001, stop accepting and drain the listener.
    pub async fn shutdown(self) {
        let _ = self.shutdown.send(());
        tokio::time::sleep(Duration::from_millis(50)).await;
        self.handle
            .graceful_shutdown(Some(Duration::from_secs(2)));
        let _ = tokio::time::timeout(Duration::from_secs(5), self.join).await;
    }
}

async fn navigation(headers: HeaderMap) -> Response {
    match authorize(&headers) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(response) => response,
    }
}

async fn events(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    match authorize(&headers) {
        Ok(()) => ws.on_upgrade(move |socket| events_socket(socket, state)),
        Err(response) => response,
    }
}

async fn events_socket(mut socket: WebSocket, state: AppState) {
    let mut shutdown = state.shutdown.subscribe();
    if socket
        .send(Message::Text(EVENT.to_owned().into()))
        .await
        .is_err()
    {
        return;
    }

    loop {
        tokio::select! {
            _ = shutdown.recv() => {
                let close = CloseFrame { code: 1001, reason: "shutting down".into() };
                let _ = socket.send(Message::Close(Some(close))).await;
                break;
            }
            message = socket.recv() => match message {
                Some(Ok(Message::Ping(payload))) => {
                    let _ = socket.send(Message::Pong(payload)).await;
                }
                Some(Ok(Message::Close(_))) | None => break,
                Some(Ok(_)) => {}
                Some(Err(_)) => break,
            }
        }
    }
}

fn authorize(headers: &HeaderMap) -> Result<(), Response> {
    let valid = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .is_some_and(|value| value == TOKEN);
    if valid {
        Ok(())
    } else {
        Err(unauthorized())
    }
}

fn unauthorized() -> Response {
    let body = Json(json!({
        "error": {
            "code": "invalid_token",
            "message": "Pair this device again to control the TV."
        }
    }));
    (
        StatusCode::UNAUTHORIZED,
        [(header::WWW_AUTHENTICATE, "Bearer")],
        body,
    )
        .into_response()
}
