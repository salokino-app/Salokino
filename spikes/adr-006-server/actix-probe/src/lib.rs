//! actix-web HTTPS/WSS probe for ADR-006.

use std::{error::Error, net::SocketAddr, time::Duration};

use actix_web::{
    App, HttpRequest, HttpResponse, HttpServer,
    http::{StatusCode, header},
    web,
};
use actix_ws::{CloseCode, CloseReason, Message};
use futures_util::StreamExt;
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
    handle: actix_web::dev::ServerHandle,
    shutdown: broadcast::Sender<()>,
    join: tokio::task::JoinHandle<std::io::Result<()>>,
}

pub async fn start() -> Result<RunningServer, Box<dyn Error + Send + Sync>> {
    let tls = generate_tls();
    let config = (*server_config(&tls)).clone();
    let (shutdown, _) = broadcast::channel(8);
    let state = web::Data::new(AppState {
        shutdown: shutdown.clone(),
    });

    let server = HttpServer::new(move || {
        App::new()
            .app_data(state.clone())
            .route("/api/v1/navigation", web::post().to(navigation))
            .route("/api/v1/events", web::get().to(events))
    })
    .workers(1)
    .bind_rustls_0_23(("127.0.0.1", 0), config)?;

    let addr = server
        .addrs()
        .first()
        .copied()
        .ok_or_else(|| std::io::Error::other("actix-web did not bind"))?;
    let running = server.run();
    let handle = running.handle();
    let join = tokio::spawn(running);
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
        self.handle.stop(true).await;
        let _ = tokio::time::timeout(Duration::from_secs(5), self.join).await;
    }
}

async fn navigation(request: HttpRequest) -> HttpResponse {
    match authorize(request.headers()) {
        Ok(()) => HttpResponse::NoContent().finish(),
        Err(response) => response,
    }
}

async fn events(
    request: HttpRequest,
    payload: web::Payload,
    state: web::Data<AppState>,
) -> actix_web::Result<HttpResponse> {
    if let Err(response) = authorize(request.headers()) {
        return Ok(response);
    }
    let (response, mut session, mut stream) = actix_ws::handle(&request, payload)?;
    let mut shutdown = state.shutdown.subscribe();

    actix_web::rt::spawn(async move {
        let _ = session.text(EVENT).await;
        loop {
            tokio::select! {
                _ = shutdown.recv() => {
                    let reason = CloseReason {
                        code: CloseCode::Away,
                        description: Some("shutting down".into()),
                    };
                    let _ = session.close(Some(reason)).await;
                    break;
                }
                message = stream.next() => match message {
                    Some(Ok(Message::Ping(payload))) => {
                        let _ = session.pong(&payload).await;
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {}
                    Some(Err(_)) => break,
                }
            }
        }
    });

    Ok(response)
}

fn authorize(headers: &header::HeaderMap) -> Result<(), HttpResponse> {
    let valid = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .is_some_and(|value| value == TOKEN);
    if valid {
        Ok(())
    } else {
        Err(HttpResponse::build(StatusCode::UNAUTHORIZED)
            .insert_header((header::WWW_AUTHENTICATE, "Bearer"))
            .json(json!({
                "error": {
                    "code": "invalid_token",
                    "message": "Pair this device again to control the TV."
                }
            })))
    }
}
